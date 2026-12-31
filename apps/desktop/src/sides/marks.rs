//! What the bar remembers of the conversations and of itself: the pinned and the done ones, what is folded and how wide the user
//! left the panel. The names are those of `ChatMarks.swift`. It is read and written off the thread of the window.
use bruh_core::{desk::Status, model::Chat, store};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, path::Path};

/// How the conversations go in one list, when they are not under their projects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum By { #[default] Recent, Date, State }
/// A way of a later Bruh is read as the usual one: failing here would lose the pins and everything else of the file.
impl<'de> Deserialize<'de> for By {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<By, D::Error> {
        Ok(match serde_json::Value::deserialize(from)?.as_str() { Some("date") => By::Date, Some("state") => By::State, _ => By::Recent })
    }
}

/// How far back the chats of the bar go. The ones left out are not touched: another choice brings them back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Since { Hours, Day, Week, #[default] All }
/// Read with the same care as `By`.
impl<'de> Deserialize<'de> for Since {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Since, D::Error> {
        Ok(match serde_json::Value::deserialize(from)?.as_str() { Some("hours") => Since::Hours, Some("day") => Since::Day, Some("week") => Since::Week, _ => Since::All })
    }
}
impl Since {
    pub const EVERY: [Since; 4] = [Since::Hours, Since::Day, Since::Week, Since::All];
    /// The seconds it goes back, or nothing for all of them.
    pub fn reach(self) -> Option<f64> { match self { Since::Hours => Some(3.0 * 3600.0), Since::Day => Some(86_400.0), Since::Week => Some(7.0 * 86_400.0), Since::All => None } }
    pub fn name(self) -> &'static str { match self { Since::Hours => t!("Últimas 3 horas"), Since::Day => t!("Último día"), Since::Week => t!("Última semana"), Since::All => t!("Todo el tiempo") } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    /// Always at the top, in the order they were pinned.
    pub pins: Vec<String>,
    /// The ones marked as done by hand, and when. Anything said later brings them back.
    pub closed: HashMap<String, f64>,
    /// Brought back by hand, and when: it does not go alone until something new happens.
    pub kept: HashMap<String, f64>,
    /// The last time each one was opened.
    pub used: HashMap<String, f64>,
    pub folded: HashSet<String>,
    pub pins_folded: bool, pub done_folded: bool,
    /// Everything in one list. Without it, the workspaces go over the chats with no folder.
    pub flat: bool,
    /// What an older Bruh reads for the same: one list, or under the projects.
    pub recent: bool,
    /// The order they go in, in one list and in the two halves.
    pub by: By,
    /// How far back the chats go.
    pub since: Since,
    pub rail: bool,
    /// The surroundings are on: they show beside the chat while nothing is in the panel.
    pub place: bool,
    /// Whose surroundings are on: each conversation, agent and group has its own. `place` is that of the one in front.
    pub around: HashSet<String>,
    /// The order the user dragged them into, for each project by its folder. A new one goes on top of it.
    pub order: HashMap<String, Vec<String>>,
    pub widths: HashMap<String, f32>,
    /// The projects in the place each one holds in the list, by their folder («» is no project). Only the user moves them.
    pub projects: Vec<String>,
}
impl Default for Marks {
    fn default() -> Marks { Marks { pins: vec![], closed: HashMap::new(), kept: HashMap::new(), used: HashMap::new(), folded: HashSet::new(), pins_folded: false, done_folded: false, flat: false, recent: false, by: By::Recent, since: Since::All, rail: true, around: HashSet::new(), place: false, order: HashMap::new(), widths: HashMap::new(), projects: vec![] } }
}
/// With nobody opening it nor writing in it for this long, one that was answered is done.
pub const REST: f64 = 3600.0;
impl Marks {
    /// The surroundings of `who`, who is in front, on or off.
    pub fn surround(&mut self, who: &str, on: bool) {
        self.place = on;
        if on { self.around.insert(who.to_owned()); } else { self.around.remove(who); }
    }
    /// Another one comes to the front: the surroundings are as it left them, and away the first time.
    pub fn turned(&mut self, who: &str) { self.place = self.around.contains(who); }
    /// A new conversation has just got its name, and keeps what it had.
    pub fn born(&mut self, who: &str) { self.around.remove(crate::own::NEW); if self.place { self.around.insert(who.to_owned()); } }
    pub fn read(file: &Path) -> Marks { store::load(file).unwrap_or_default() }
    pub fn write(&self, file: &Path) { let _ = store::keep(file, self); }
    /// One that is pinned is at hand, so it is active again. `true` when it is now pinned.
    pub fn pin(&mut self, id: &str) -> bool {
        if let Some(i) = self.pins.iter().position(|p| p == id) { self.pins.remove(i); return false; }
        self.pins.push(id.into()); self.closed.remove(id); true
    }
    pub fn close(&mut self, id: &str, at: f64) { self.closed.insert(id.into(), at); self.kept.remove(id); self.pins.retain(|p| p != id); }
    pub fn reopen(&mut self, id: &str, at: f64) { self.closed.remove(id); self.kept.insert(id.into(), at); }
    /// When one that was `delivered` goes by itself: an hour after it was last written in, opened or brought back. Never while it is pinned.
    pub fn due(&self, id: &str, updated: f64) -> Option<f64> {
        let last = [&self.used, &self.kept].iter().filter_map(|m| m.get(id)).fold(updated, |a, b| a.max(*b));
        (!self.pins.iter().any(|p| p == id)).then_some(last + REST)
    }
    /// It is open: its hour starts again. One that is already done stays where it is; only writing in it brings it back.
    pub fn touch(&mut self, id: &str, now: f64) { self.used.insert(id.into(), now); }
    /// Since when it is done, or nothing if it is active.
    pub fn done(&self, id: &str, updated: f64, delivered: bool, now: f64) -> Option<f64> {
        if let Some(&at) = self.closed.get(id) { if at >= updated { return Some(at); } }
        self.due(id, updated).filter(|due| delivered && *due <= now)
    }
    /// The one rule of «Hechas», for the list here and for the phone: an answer that arrived whole, nothing at work, and the
    /// hour gone by; or closed by hand with nothing said since.
    pub fn done_since(&self, chat: &Chat, status: &Status, now: f64) -> Option<f64> {
        if matches!(status, Status::Working | Status::Waiting) { return None; }
        let last = chat.items.iter().rposition(|i| i.mine).map_or(0, |i| i + 1);
        let delivered = !matches!(status, Status::Failed) && last < chat.items.len() && chat.items[last..].iter().all(|i| !i.failed);
        self.done(&chat.id, chat.updated, delivered, now)
    }
    pub fn forget(&mut self, id: &str) { self.pins.retain(|p| p != id); self.closed.remove(id); self.kept.remove(id); self.used.remove(id); for o in self.order.values_mut() { o.retain(|p| p != id); } }
    /// Where one of a project goes: pinned first, then the ones never placed, then the order left by hand. To be used with a stable
    /// sort over the newest first.
    pub fn rank(&self, id: &str, place: &str) -> (u8, usize) { rank(&self.pins, &self.order, id, place) }
    /// Dropped on a pinned one, it is pinned before it.
    pub fn pin_before(&mut self, id: &str, target: &str) {
        if id == target || !self.pins.iter().any(|p| p == target) { return; }
        self.pins.retain(|p| p != id);
        self.closed.remove(id);
        let at = self.pins.iter().position(|p| p == target).unwrap_or(self.pins.len());
        self.pins.insert(at, id.into());
    }
    /// `id` goes just before `target`, or last without one. `shown` is the order the project has on screen.
    pub fn move_to(&mut self, id: &str, target: Option<&str>, shown: &[String], place: &str) {
        if target == Some(id) { return; }
        // Dropped among the pinned ones, it is pinned there.
        if let Some(target) = target.filter(|t| self.pins.iter().any(|p| p == t)) {
            self.pin_before(id, target);
            if let Some(o) = self.order.get_mut(place) { o.retain(|p| p != id); }
            return;
        }
        self.pins.retain(|p| p != id);
        let mut list: Vec<String> = shown.iter().filter(|p| *p != id && !self.pins.contains(p)).cloned().collect();
        let at = target.and_then(|t| list.iter().position(|p| p == t)).unwrap_or(list.len());
        list.insert(at, id.into());
        self.order.insert(place.into(), list);
    }
    /// Gives a place to the projects that have none: on top, or in the order given when none has one yet. `true` if any did.
    pub fn seat(&mut self, shown: &[String]) -> bool {
        let new: Vec<String> = shown.iter().filter(|p| !self.projects.contains(p)).cloned().collect();
        if new.is_empty() { return false; }
        self.projects.splice(0..0, new);
        true
    }
    /// Puts a project where another one is: that one and those between move over by one.
    pub fn put(&mut self, project: &str, onto: &str) {
        let place = |key: &str| self.projects.iter().position(|p| p == key);
        let (Some(from), Some(to)) = (place(project), place(onto)) else { return };
        let moved = self.projects.remove(from);
        self.projects.insert(to, moved);
    }
    pub fn gather(&mut self, flat: bool) { (self.flat, self.recent) = (flat, flat); }
    pub fn flip(&mut self, key: &str) { if !self.folded.remove(key) { self.folded.insert(key.into()); } }
}

/// As `Marks::rank`, for who has only the two lists at hand.
pub fn rank(pins: &[String], order: &HashMap<String, Vec<String>>, id: &str, place: &str) -> (u8, usize) {
    if let Some(pin) = pins.iter().position(|p| p == id) { return (0, pin); }
    match order.get(place).and_then(|o| o.iter().position(|p| p == id)) { Some(at) => (2, at), None => (1, 0) }
}
