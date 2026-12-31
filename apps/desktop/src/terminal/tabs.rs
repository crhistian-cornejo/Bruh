//! The terminals of one conversation, one beside the other. There is always one (`Terminals.swift`).
use super::session::Session;
use std::{path::Path, sync::atomic::{AtomicU64, Ordering::Relaxed}};

pub const MOST: usize = 8;

/// No two terminals of the window have the same one: what a shell says finds its own, whoever is in front.
fn number() -> u64 { static NEXT: AtomicU64 = AtomicU64::new(1); NEXT.fetch_add(1, Relaxed) }

pub struct Tabs { pub all: Vec<Session>, now: u64 }
impl Default for Tabs { fn default() -> Tabs { let one = Session::new(number()); Tabs { now: one.id, all: vec![one] } } }
impl Tabs {
    fn at(&self, id: u64) -> Option<usize> { self.all.iter().position(|t| t.id == id) }
    pub fn now(&self) -> &Session { &self.all[self.at(self.now).unwrap_or(0)] }
    pub fn now_mut(&mut self) -> &mut Session { let at = self.at(self.now).unwrap_or(0); &mut self.all[at] }
    pub fn get(&mut self, id: u64) -> Option<&mut Session> { self.all.iter_mut().find(|t| t.id == id) }
    /// Whether something is running in any of them.
    pub fn busy(&self) -> bool { self.all.iter().any(|t| t.working || t.busy()) }
    pub fn full(&self) -> bool { self.all.len() >= MOST }
    /// Another one comes to the front, at its end again.
    pub fn pick(&mut self, id: u64) {
        if self.at(id).is_none() || self.now == id { return; }
        self.now = id;
        let now = self.now_mut();
        (now.back, now.pick, now.rest) = (0, None, 0.0);
    }
    pub fn add(&mut self) -> Option<u64> {
        if self.full() { return None; }
        // With several, each one stays where it was opened: coming back to it cannot start it again.
        for one in &mut self.all { one.stays = true; }
        let mut one = Session::new(number());
        one.stays = true;
        // Its place is already measured: its shell starts with that size.
        let (columns, rows) = (self.now().grid.columns, self.now().grid.rows);
        one.grid.resize(columns, rows);
        let id = one.id;
        self.all.push(one);
        self.pick(id);
        Some(id)
    }
    /// Closes it with what was running in it. The one beside it takes its place. Answers how its command ended, if it had one.
    pub fn close(&mut self, id: u64) -> Vec<(String, i32)> {
        let Some(i) = self.at(id).filter(|_| self.all.len() > 1) else { return vec![] };
        let mut gone = self.all.remove(i);
        gone.close();
        if self.now == id { let next = self.all[i.min(self.all.len() - 1)].id; self.now = 0; self.pick(next); }
        gone.ended
    }
    /// Opening the panel with only one left: it goes back to following the project.
    pub fn settle(&mut self) { if self.all.len() == 1 { self.all[0].stays = false; } }
    /// The one for a command of the chat: free and in its folder, or another one. `None` when they are all busy.
    pub fn ready(&mut self, place: &Path) -> Option<u64> {
        let suits = |t: &Session| !t.busy() && (!t.stays || t.folder.as_deref().is_none_or(|f| f == place));
        let found = if suits(self.now()) { Some(self.now) } else { self.all.iter().find(|t| suits(t)).map(|t| t.id) };
        let Some(id) = found else { return self.add() };
        self.pick(id);
        Some(id)
    }
    /// The name of its folder, with a number when another one has the same.
    pub fn name(&self, id: u64) -> String {
        let Some(one) = self.at(id).map(|i| &self.all[i]) else { return String::new() };
        let place = one.place();
        let same: Vec<u64> = self.all.iter().filter(|t| t.place() == place).map(|t| t.id).collect();
        match same.iter().position(|&s| s == id) { Some(i) if i > 0 => format!("{place} {}", i + 1), _ => place }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn what_a_shell_says_never_lands_in_the_terminal_of_another_conversation() {
        let (mut one, mut other) = (Tabs::default(), Tabs::default());
        let (mine, more) = (one.now().id, one.add().unwrap());
        assert!(other.get(mine).is_none() && other.get(more).is_none() && one.get(other.now().id).is_none());
    }

    #[test]
    fn each_one_has_its_folder_and_a_command_goes_to_a_free_one() {
        let (place, other) = (PathBuf::from("/tmp/proyecto"), PathBuf::from("/tmp/otro"));
        let mut all = Tabs::default();
        let first = all.now().id;
        all.now_mut().begin(&place);
        all.settle();
        assert!(all.ready(&other) == Some(first) && all.all.len() == 1 && all.name(first) == "proyecto");
        let second = all.add().unwrap();
        all.now_mut().begin(&place);
        assert!(all.now().id == second && all.name(second) == "proyecto 2");
        assert!(!all.get(first).unwrap().wants(&other), "with several, each one stays where it was opened");
        all.get(second).unwrap().ask("sleep 30", "a");
        assert!(all.ready(&place) == Some(first) && all.now().id == first);
        let third = all.ready(&other).unwrap();
        assert!(all.all.len() == 3 && all.now().id == third);
        assert_eq!(all.close(second), [("a".to_owned(), -1)]);
        assert!(all.now().id == third);
        all.close(third);
        assert!(all.now().id == first);
        all.close(first);
        assert!(all.all.len() == 1);
        for _ in 1..MOST { assert!(all.add().is_some()); }
        assert!(all.full() && all.add().is_none());
    }
}
