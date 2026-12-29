//! The accounts of Claude and ChatGPT the user has, and which one answers (`crate::people`).
use super::*;
use crate::people::{self, Account};

impl Desk {
    pub fn people(&self, client: Client) -> Vec<Account> { self.read(|s| s.prefs.people.iter().filter(|a| a.client == client).cloned().collect()) }
    pub(crate) fn account_now(&self, client: Client) -> String { self.read(|s| s.prefs.account(client)) }
    /// Every client starts with its account from here on. Said when Bruh opens and when one is chosen.
    pub(super) fn settle_accounts(&self) {
        for client in [Client::Claude, Client::Codex] {
            let at = self.read(|s| s.prefs.people.iter().find(|a| a.client == client && a.on).map(|a| people::place(&self.home, a)));
            people::choose(client, at.filter(|p| p.is_dir()));
        }
    }
    /// A new one, without a session yet, that answers from now on: signing in is what comes next.
    pub fn add_account(&self, client: Client, name: &str) -> Done<String> {
        let name = name.trim();
        if people::variable(client).is_none() { return Err(tf!("{} solo admite una cuenta.", client.name())); }
        if name.is_empty() { return Err(t!("Ponle un nombre.").into()); }
        if self.people(client).iter().any(|a| crate::crew::key(&a.name) == crate::crew::key(name)) { return Err(t!("Ya tienes una cuenta con ese nombre.").into()); }
        let account = Account { client, id: id().chars().take(8).collect(), name: name.chars().take(40).collect(), on: false };
        people::make(&self.home, &account)?;
        let key = account.id.clone();
        self.prefer(|p| p.people.push(account));
        self.choose_account(client, &key);
        Ok(key)
    }
    /// The one that answers from now on: nothing for the usual one. A turn at work ends with the one it began.
    pub fn choose_account(&self, client: Client, account: &str) {
        let before = self.account_now(client);
        if before == account { return; }
        self.prefer(|p| for a in p.people.iter_mut().filter(|a| a.client == client) { a.on = a.id == account; });
        self.settle_accounts();
        // What is known of the quota is of the account and not of the client.
        {
            let mut a = self.accounts.lock().unwrap();
            if let Some(back) = a.out.remove(&client) { a.out_of.insert((client, before), back); }
            if let Some(back) = a.out_of.remove(&(client, account.to_owned())).filter(|b| *b > now()) { a.out.insert(client, back); }
        }
        self.change(|s| { s.plans.remove(&client); });
        std::thread::spawn(move || crate::clients::retire(client));
    }
    /// Takes one off the list, with its session. Only what Bruh made for it goes: what it shared are links.
    pub fn drop_account(&self, client: Client, account: &str) -> Done<()> {
        let one = self.people(client).into_iter().find(|a| a.id == account).ok_or(t!("Esa cuenta ya no está."))?;
        if self.read(|s| s.live.values().any(|l| l.engine.client == client) || s.crew.live.keys().any(|a| s.crew.member(a).is_some_and(|m| m.profile.client == client))) { return Err(t!("Espera a que termine o detén la tarea.").into()); }
        if one.on { self.choose_account(client, ""); }
        self.prefer(|p| p.people.retain(|a| a.client != client || a.id != account));
        let at = people::place(&self.home, &one);
        if at.is_dir() { std::fs::remove_dir_all(&at).map_err(|e| e.to_string())?; }
        Ok(())
    }
    /// Without quota, the next one with some takes over, if the user lets them take turns.
    pub(super) fn next_account(&self, client: Client, back: f64) -> bool {
        if !self.read(|s| s.prefs.take_turns) { return false; }
        let now_ = self.account_now(client);
        let others: Vec<String> = std::iter::once(String::new()).chain(self.people(client).into_iter().map(|a| a.id)).filter(|a| *a != now_).collect();
        let next = { let a = self.accounts.lock().unwrap(); others.into_iter().find(|o| a.out_of.get(&(client, o.clone())).is_none_or(|b| *b <= now())) };
        self.accounts.lock().unwrap().out.insert(client, back);
        let Some(next) = next else { return false };
        self.choose_account(client, &next);
        true
    }
}
