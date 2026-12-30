//! The clients Bruh thinks with: whether each is installed and signed in and what models it offers (`Brain+Accounts`), how
//! free they are left (`AccessButton`), and the page «Cuentas» (`AccountSettings`). Looking only: nothing is signed in from here
//! and no key is read.
mod access;
pub mod fresh;
#[cfg(feature = "puppet")]
mod puppet;

use crate::room::Room;
use bruh_core::{catalog::Lists, model::Client, process, skills};
use gpui::*;
use std::collections::{HashMap, HashSet};

/// What a row of the settings is asking for.
#[derive(Clone)]
pub enum Writing { GitPrefix, Account(Client), Setup(String) }
#[derive(Default)]
pub struct State {
    /// What each client said it offers.
    pub lists: Lists,
    /// The ones whose program is not on this computer.
    pub missing: HashSet<Client>,
    /// The words of «Cuentas» for each: none until it is looked at.
    pub accounts: HashMap<Client, String>,
    /// What is being written in a row of the settings: the name of a new account, or the command that prepares the copies.
    pub writing: Option<(Writing, gpui::Entity<gpui_component::input::InputState>)>,
    /// The account that is about to be taken off, until he says yes.
    pub dropping: Option<Client>,
    checking: HashSet<Client>,
    /// When the skills were last asked for, and whether they are being.
    skills_at: Option<std::time::Instant>,
    loading: bool,
    /// Codex did not answer the last time.
    failed: bool,
    /// The explanation of full access is up, over the field.
    pub warning: bool,
    /// Newer versions of their programs.
    pub fresh: fresh::Fresh,
}

pub fn start(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) {
    fresh::start(cx);
    // Apart from the settings, which are small and written each time one changes: these take more than a million letters.
    let file = room.desk.home.join("modelos.json");
    room.parts.clients.lists = match std::fs::read(&file).ok().and_then(|d| serde_json::from_slice(&d).ok()) {
        Some(lists) => lists,
        None => {
            // They were kept with them until now.
            let lists: Lists = room.body.prefs.get("clients.lists").unwrap_or_default();
            if lists != Lists::default() && serde_json::to_vec(&lists).is_ok_and(|d| bruh_core::store::write(&file, &d).is_ok()) { room.body.prefs.forget("clients.lists"); }
            lists
        }
    };
    // Scripts only look at the window: they start nobody.
    let looks = cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some();
    cx.spawn(async move |this, cx| {
        // Only files: whether each program is there, and the list Codex keeps.
        let (codex, missing) = cx.background_executor().spawn(async { (std::fs::read_to_string(bruh_core::catalog::codex_home().join("models_cache.json")).unwrap_or_default(), Client::ALL.into_iter().filter(|c| c.find().is_none()).collect::<HashSet<_>>()) }).await;
        let _ = this.update(cx, |room, cx| {
            if !codex.is_empty() { room.parts.clients.lists.codex = codex; }
            room.parts.clients.missing = missing;
            learn_perplexity(room, cx);
            tell_desk(room);
            if !looks { room.body.perplexity.refresh(300.0); refresh(room, cx); load_skills(room, false, cx); }
            cx.notify();
        });
    }).detach();
}
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool { puppet::order(room, what, rest, window, cx) }

impl State {
    pub fn loading_skills(&self) -> bool { self.loading }
    pub fn skills_failed(&self) -> bool { self.failed }
    pub fn lists(&self) -> &Lists { &self.lists }
    pub fn installed(&self, client: Client) -> bool { !self.missing.contains(&client) }
    /// Claude says what it calls its models when its limits are asked.
    pub fn learn_claude(&mut self, models: &[serde_json::Value]) { bruh_core::catalog::learn_claude(&mut self.lists, models); }
}

/// The skills of «/» (`loadContext`): the folders, and those Codex reports. Asked again after two minutes.
pub fn load_skills(room: &mut Room, force: bool, cx: &mut Context<Room>) {
    // A script brings its own.
    if cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some() { return; }
    let state = &mut room.parts.clients;
    if state.loading || !force && state.skills_at.is_some_and(|at| at.elapsed().as_secs() <= 120) { return; }
    state.loading = true;
    let (tell, told) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let home = process::home();
        let codex = Client::Codex.find().and_then(|p| skills::codex(&p.to_string_lossy(), &home));
        let _ = tell.send((skills::available(codex.as_deref().unwrap_or("[]"), &home), codex.is_some()));
    });
    cx.spawn(async move |this, cx| {
        let Ok((found, answered)) = told.await else { return };
        let _ = this.update(cx, |room, cx| {
            let state = &mut room.parts.clients;
            (state.loading, state.failed) = (false, !answered);
            if answered { state.skills_at = Some(std::time::Instant::now()); }
            // With no answer, what was already there is not lost.
            if answered || room.desk.skills().is_empty() { room.desk.know_skills(found); }
            cx.notify();
        });
    }).detach();
}

/// What one client says about itself. It runs away from the thread of the interface.
struct Seen { words: &'static str, list: Option<String> }
fn look(client: Client) -> Seen {
    let Some(program) = client.find() else { return Seen { words: mark!("Sin instalar"), list: None } };
    let program = program.to_string_lossy().into_owned();
    let ran = process::run(&program, &client.status(), &process::home(), 12);
    let ready = ran.as_ref().is_ok_and(|r| signed(r.ok, &format!("{}\n{}", r.text(), r.err)));
    let mut list = ran.ok().filter(|r| r.ok).map(|r| r.text());
    // Devin says its models apart, and only with a session.
    if client == Client::Devin { list = ready.then(|| process::run(&program, &["models", "list", "--format", "json"], &process::home(), 12).ok().filter(|r| r.ok).map(|r| r.text())).flatten(); }
    Seen { words: if ready { mark!("Disponible") } else { mark!("Revisar sesión") }, list }
}
/// The answer of a client that is signed in.
pub fn signed(ok: bool, said: &str) -> bool {
    let said = said.to_lowercase();
    ok && !["no credentials", "0 credentials", "not logged", "not authenticated", "please sign in", "not signed", "authentication required", "api key", "api_key"].iter().any(|bad| said.contains(bad))
}

/// Asks every client again (`refreshAccounts`).
pub fn refresh(room: &mut Room, cx: &mut Context<Room>) { for client in Client::ALL { ask(room, client, cx); } }
/// Asks one: whether it is there, signed in, and its models.
pub fn ask(room: &mut Room, client: Client, cx: &mut Context<Room>) {
    {
        let state = &mut room.parts.clients;
        if !state.checking.insert(client) { return; }
        state.accounts.insert(client, mark!("Verificando sesión").into());
        let (tell, told) = futures::channel::oneshot::channel();
        std::thread::spawn(move || { let _ = tell.send(look(client)); });
        cx.spawn(async move |this, cx| {
            let Ok(seen) = told.await else { return };
            let _ = this.update(cx, |room, cx| {
                let state = &mut room.parts.clients;
                state.checking.remove(&client);
                state.accounts.insert(client, seen.words.into());
                if seen.words == "Sin instalar" { state.missing.insert(client); } else { state.missing.remove(&client); }
                if let Some(list) = seen.list {
                    let lists = &mut state.lists;
                    let kept = match client { Client::Grok => Some(&mut lists.grok), Client::Opencode => Some(&mut lists.opencode), Client::Antigravity => Some(&mut lists.antigravity), Client::Devin => Some(&mut lists.devin), _ => None };
                    if let Some(kept) = kept.filter(|k| **k != list) { *kept = list; let (lists, file) = (state.lists.clone(), room.desk.home.join("modelos.json")); std::thread::spawn(move || { if let Ok(d) = serde_json::to_vec(&lists) { let _ = bruh_core::store::write(&file, &d); } }); }
                }
                tell_desk(room);
                cx.notify();
            });
        }).detach();
    }
}
/// What Perplexity offers is of the session of the user and not of a program: it comes and goes with it.
pub fn learn_perplexity(room: &mut Room, cx: &mut Context<Room>) {
    let account = &room.body.perplexity;
    let on = account.connected();
    let standing = account.standing();
    let state = &mut room.parts.clients;
    let gone = if on { state.missing.remove(&Client::Perplexity) } else { state.missing.insert(Client::Perplexity) };
    // Signed in and not read yet: the list of the last time serves meanwhile.
    let list = if !on { String::new() } else if standing.read == 0.0 { state.lists.perplexity.clone() } else {
        bruh_core::connectors::perplexity::listed(&standing.modes.iter().map(|m| m.0.clone()).collect::<Vec<_>>(), &standing.models.iter().map(|m| (m.id.clone(), m.label.clone(), m.efforts.clone())).collect::<Vec<_>>())
    };
    let news = list != state.lists.perplexity;
    if !news && !gone { return; }
    state.lists.perplexity = list;
    if news { let (lists, file) = (state.lists.clone(), room.desk.home.join("modelos.json")); std::thread::spawn(move || { if let Ok(d) = serde_json::to_vec(&lists) { let _ = bruh_core::store::write(&file, &d); } }); }
    tell_desk(room);
    cx.notify();
}
/// The engine of the conversations learns who is there, to choose when the user did not.
pub fn tell_desk(room: &Room) {
    let state = &room.parts.clients;
    room.desk.accounts(state.lists.clone(), state.accounts.iter().filter(|(_, w)| *w == "Revisar sesión").map(|(c, _)| *c).collect(), state.missing.clone());
}

/// Opens a terminal where the client signs the user in: their own session, never their password here.
pub fn open_sign_in(client: Client) -> bool {
    let Some(program) = client.find() else { return false };
    // Who waits for the next message goes on with the account of before.
    std::thread::spawn(move || bruh_core::clients::retire(client));
    terminal(client, &program.to_string_lossy()).is_ok()
}
pub fn sign_in(room: &mut Room, client: Client, _: &mut Context<Room>) { if !open_sign_in(client) { room.body.chimes.play(bruh_system::chime::Chime::Fail); } }
/// The terminal is not of Bruh: it is told there which account signs in.
#[cfg(target_os = "macos")]
fn account(client: Client) -> String {
    match (bruh_core::people::variable(client), bruh_core::people::folder(client)) { (Some(name), Some(at)) => format!("export {name}='{}'\n", at.display().to_string().replace('\'', "'\\''")), _ => String::new() }
}
#[cfg(target_os = "macos")]
fn terminal(client: Client, program: &str) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let script = std::env::temp_dir().join(tf!("Sesión de {name}.command", name = client.name()));
    std::fs::write(&script, format!("#!/bin/bash\nclear\n{}'{}' {}\n", account(client), program.replace('\'', "'\\''"), client.sign_in().join(" ")))?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700))?;
    process::order("/usr/bin/open").arg(&script).spawn().map(|_| ())
}
#[cfg(windows)]
fn terminal(client: Client, program: &str) -> std::io::Result<()> {
    // `start` opens the console; the first quoted word is its title.
    let mut order = process::order("cmd");
    bruh_core::people::wear(client, &mut order);
    order.args(["/c", "start", "Bruh", "cmd", "/k", program]).args(client.sign_in()).spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_session_is_one_that_answers_well() {
        assert!(super::signed(true, "Logged in using ChatGPT"));
        assert!(!super::signed(true, "Not logged in") && !super::signed(false, "Logged in") && !super::signed(true, "Using an API key"));
    }
}
