//! What goes beside each conversation is its own: its page, its terminals, its files. A group is a conversation, an agent has what
//! is beside its chat, and the new conversation has its own until it gets an id.
use crate::room::Room;
use bruh_core::crew::{self, ASKS};
use std::{collections::HashMap, ops::{Deref, DerefMut}};

/// The conversation that has no id yet.
pub const NEW: &str = "";
const AGENT: &str = "agent ";
pub fn of_agent(id: &str) -> String { format!("{AGENT}{id}") }

/// One thing for each of them. Used as it is, it is the one in front.
#[derive(Default)]
pub struct Owned<T> { whose: String, front: T, rest: HashMap<String, T> }
impl<T> Deref for Owned<T> { type Target = T; fn deref(&self) -> &T { &self.front } }
impl<T> DerefMut for Owned<T> { fn deref_mut(&mut self) -> &mut T { &mut self.front } }
impl<T> Owned<T> {
    pub fn new(front: T) -> Owned<T> { Owned { whose: NEW.into(), front, rest: HashMap::new() } }
    pub fn whose(&self) -> &str { &self.whose }
    pub fn of(&self, who: &str) -> Option<&T> { if who == self.whose { Some(&self.front) } else { self.rest.get(who) } }
    /// The one of `who`, in front or not. `fresh` makes it, seeing the one in front.
    pub fn of_mut(&mut self, who: &str, fresh: impl FnOnce(&T) -> T) -> &mut T {
        if who == self.whose { return &mut self.front; }
        let front = &self.front;
        self.rest.entry(who.to_owned()).or_insert_with(|| fresh(front))
    }
    pub fn all_mut(&mut self) -> impl Iterator<Item = &mut T> { std::iter::once(&mut self.front).chain(self.rest.values_mut()) }
    /// The ones that are not in front, by whose they are.
    pub fn others(&self) -> impl Iterator<Item = (&String, &T)> { self.rest.iter() }
    /// Another one comes to the front, and the one that was there waits.
    pub fn turn(&mut self, who: &str, fresh: impl FnOnce(&T) -> T) {
        if who == self.whose { return; }
        let next = self.rest.remove(who).unwrap_or_else(|| fresh(&self.front));
        let (old, from) = (std::mem::replace(&mut self.front, next), std::mem::replace(&mut self.whose, who.to_owned()));
        self.rest.insert(from, old);
    }
    /// The one in front has its id now: what was of it still is.
    pub fn born(&mut self, id: &str) { self.whose = id.to_owned(); }
    /// Lets go of the ones out of sight that nobody will come back to.
    pub fn keep(&mut self, stays: impl Fn(&str, &T) -> bool) -> Vec<T> {
        let gone: Vec<String> = self.rest.iter().filter(|(who, one)| !stays(who, one)).map(|(who, _)| who.clone()).collect();
        gone.iter().filter_map(|who| self.rest.remove(who)).collect()
    }
}

impl Room {
    /// Whose is what goes beside the chat.
    pub(crate) fn whose(&self) -> String { self.parts.sides.agent.as_deref().map_or_else(|| self.chat.clone().unwrap_or_default(), of_agent) }
    /// Whose are the tools a model uses. A subagent works for its conversation, and so does an agent called from one.
    pub(crate) fn whose_tools(&self, chat: &str) -> String {
        let chat = bruh_core::crew::helpers::owner_of(chat);
        let Some(agent) = chat.strip_prefix(ASKS) else { return chat.to_owned() };
        self.desk.read(|s| s.crew.live.get(agent).and_then(|r| r.task.talk.clone())).unwrap_or_else(|| of_agent(crew::owner(agent)))
    }
    /// What is beside goes with what is in front, however it came there. A new conversation that was just sent keeps what it had.
    pub(crate) fn settle_own(&mut self) {
        let who = self.whose();
        if self.web.whose() == who { return; }
        if self.web.whose() == NEW && self.parts.sides.agent.is_none() {
            self.web.born(&who);
            self.parts.terminal.tabs.born(&who);
            self.parts.explorer.born(&who);
            self.parts.sides.marks.born(&who);
            self.parts.sides.deck.born(&who);
            if let Some(side) = self.parts.sides.panels.remove(NEW) {
                self.parts.sides.panels.insert(who, side);
            }
            self.parts.sides.keep();
            return;
        }
        self.turn_own();
    }
    /// Another conversation, agent or group comes to the front, with its own.
    pub(crate) fn turn_own(&mut self) {
        let (from, who) = (self.web.whose().to_owned(), self.whose());
        if from == who { return; }
        crate::web::turn(self, &who);
        crate::terminal::turn(self, &who);
        crate::explorer::hand_over(self, &who);
        crate::library::turn(self);
        crate::computer::turn(self);
        crate::review::turn(self, &from);
        // The next new conversation starts clean; only what is still running in it waits. In a divided chat it is still in sight.
        if from == NEW && !self.divided() {
            self.web.keep(|who, _| who != NEW);
            self.parts.explorer.keep(|who, _| who != NEW);
            crate::terminal::drop(self, |who, busy| who != NEW || busy);
        }
        self.parts.sides.marks.turned(&who);
        self.parts.sides.keep();
        self.parts.sides.turned = true;
    }
    /// What was beside a conversation or an agent that was erased goes with it.
    pub(crate) fn forget_own(&mut self) {
        let gone: Vec<String> = {
            let all = self.web.others().map(|o| o.0)
                .chain(self.parts.terminal.tabs.others().map(|o| o.0))
                .chain(self.parts.explorer.others().map(|o| o.0))
                .chain(&self.parts.sides.marks.around)
                .chain(self.parts.sides.marks.workspaces.keys())
                .chain(self.parts.sides.deck.workspaces.keys());
            self.desk.read(|s| all.filter(|who| who.as_str() != NEW && match who.strip_prefix(AGENT) {
                Some(agent) => s.crew.member(agent).is_none(),
                None => s.chat(who).is_none() && !s.archived.iter().any(|a| a.id == **who),
            }).cloned().collect())
        };
        if gone.is_empty() { return; }
        let stays = |who: &str| !gone.iter().any(|g| g == who);
        self.web.keep(|who, _| stays(who));
        self.parts.explorer.keep(|who, _| stays(who));
        crate::terminal::drop(self, |who, _| stays(who));
        self.parts.sides.panels.retain(|who, _| stays(who));
        self.parts.sides.deck.retain(stays);
        let before_ws = self.parts.sides.marks.workspaces.len();
        self.parts.sides.marks.workspaces.retain(|who, _| stays(who));
        self.parts.sides.marks.around.retain(|who| stays(who));
        if self.parts.sides.marks.workspaces.len() != before_ws {
            self.parts.sides.keep();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NEW, Owned};

    #[test]
    fn each_one_finds_what_it_left_and_nothing_of_the_others() {
        let mut page = Owned::new(String::new());
        page.push_str("borrador");
        page.turn("a", |_| String::new());
        assert_eq!(*page, "", "a conversation starts with nothing of the one before");
        page.push_str("web de a");
        page.turn("agent ana", |_| String::new());
        assert_eq!(*page, "");
        page.turn("a", |_| String::new());
        assert_eq!((page.whose(), page.as_str()), ("a", "web de a"));
        assert_eq!(page.of("agent ana").map(String::as_str), Some(""));
        assert_eq!(page.of(NEW).map(String::as_str), Some("borrador"));
    }

    #[test]
    fn a_model_out_of_sight_touches_only_its_own() {
        let mut page = Owned::new(String::new());
        page.turn("a", |_| String::new());
        page.of_mut("b", |_| String::new()).push_str("web de b");
        assert_eq!((page.as_str(), page.of("b").map(String::as_str)), ("", Some("web de b")));
        page.of_mut("a", |_| unreachable!()).push_str("web de a");
        assert_eq!(*page, "web de a");
    }

    #[test]
    fn a_new_conversation_keeps_what_it_had_when_it_gets_its_id_and_the_next_one_starts_clean() {
        let mut page = Owned::new("abierta".to_owned());
        page.born("a");
        page.turn(NEW, |_| String::new());
        assert_eq!((page.as_str(), page.of("a").map(String::as_str)), ("", Some("abierta")));
        assert_eq!(page.keep(|who, _| who != "a"), ["abierta"]);
        assert!(page.of("a").is_none());
    }
}
