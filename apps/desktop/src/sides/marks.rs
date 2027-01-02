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

/// How threads are grouped in the left sidebar (Capy's `Group by`: None / Projects / Folders).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GroupBy { None, #[default] Projects, Folders }
impl<'de> Deserialize<'de> for GroupBy {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<GroupBy, D::Error> {
        Ok(match serde_json::Value::deserialize(from)?.as_str() {
            Some("none") => GroupBy::None,
            Some("folders") => GroupBy::Folders,
            _ => GroupBy::Projects,
        })
    }
}
impl GroupBy {
    pub fn name(self) -> &'static str {
        match self {
            GroupBy::None => t!("Ninguno"),
            GroupBy::Projects => t!("Proyectos"),
            GroupBy::Folders => t!("Carpetas"),
        }
    }
}

/// Visual density of thread rows in the left sidebar (`Compact` single line vs `Detailed` two-line card).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Density { Compact, #[default] Detailed }
impl<'de> Deserialize<'de> for Density {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Density, D::Error> {
        Ok(match serde_json::Value::deserialize(from)?.as_str() {
            Some("compact") => Density::Compact,
            _ => Density::Detailed,
        })
    }
}
impl Density {
    pub fn name(self) -> &'static str {
        match self {
            Density::Compact => t!("Compacta"),
            Density::Detailed => t!("Detallada"),
        }
    }
}

/// A user-created custom folder for organizing threads in the left sidebar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarFolder {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chats: Vec<String>,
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
    /// Capy-style grouping mode (`None` / `Projects` / `Folders`). `None` falls back to legacy `flat`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_by: Option<GroupBy>,
    /// Capy-style sidebar thread density (`Compact` vs `Detailed`).
    pub density: Density,
    /// User-created sidebar folders for organizing threads.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<SidebarFolder>,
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
    /// Independent persisted right-sidebar workspace state per conversation, group, or Captain/agent.
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub workspaces: HashMap<String, crate::room::panel::deck::SavedWorkspace>,
}
impl Default for Marks {
    fn default() -> Marks {
        Marks {
            pins: vec![], closed: HashMap::new(), kept: HashMap::new(), used: HashMap::new(), folded: HashSet::new(),
            pins_folded: false, done_folded: false, flat: false, recent: false,
            group_by: None, density: Density::Detailed, folders: vec![],
            by: By::Recent, since: Since::All, rail: true, around: HashSet::new(), place: false,
            order: HashMap::new(), widths: HashMap::new(), projects: vec![], workspaces: HashMap::new(),
        }
    }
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
    pub fn born(&mut self, who: &str) {
        self.around.remove(crate::own::NEW);
        if self.place { self.around.insert(who.to_owned()); }
        if let Some(ws) = self.workspaces.remove(crate::own::NEW) {
            self.workspaces.insert(who.to_owned(), ws);
        }
    }
    /// Effective sidebar grouping mode, staying backward-compatible with older `flat`-only files.
    pub fn grouping(&self) -> GroupBy {
        self.group_by.unwrap_or(if self.flat { GroupBy::None } else { GroupBy::Projects })
    }
    pub fn set_grouping(&mut self, to: GroupBy) {
        self.group_by = Some(to);
        self.flat = to == GroupBy::None;
        self.recent = self.flat;
    }
    /// Create a new custom sidebar folder and return its generated id.
    pub fn create_folder(&mut self, name: &str) -> Option<String> {
        let trimmed = name.trim();
        if trimmed.is_empty() { return None; }
        let id = format!("folder-{}", bruh_core::model::now().to_bits());
        self.folders.push(SidebarFolder { id: id.clone(), name: trimmed.chars().take(60).collect(), chats: Vec::new() });
        Some(id)
    }
    pub fn rename_folder(&mut self, folder_id: &str, name: &str) {
        let trimmed = name.trim();
        if trimmed.is_empty() { return; }
        if let Some(f) = self.folders.iter_mut().find(|f| f.id == folder_id) {
            f.name = trimmed.chars().take(60).collect();
        }
    }
    pub fn delete_folder(&mut self, folder_id: &str) {
        self.folders.retain(|f| f.id != folder_id);
        self.folded.remove(&format!("folder:{folder_id}"));
    }
    /// Assign a chat to a custom folder (`None` removes it from all folders).
    pub fn set_folder(&mut self, chat_id: &str, folder_id: Option<&str>) {
        for f in &mut self.folders {
            f.chats.retain(|c| c != chat_id);
        }
        if let Some(target) = folder_id {
            if let Some(f) = self.folders.iter_mut().find(|f| f.id == target) {
                if !f.chats.iter().any(|c| c == chat_id) {
                    f.chats.push(chat_id.to_owned());
                }
            }
        }
    }
    pub fn folder_of(&self, chat_id: &str) -> Option<&str> {
        self.folders.iter().find(|f| f.chats.iter().any(|c| c == chat_id)).map(|f| f.id.as_str())
    }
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
        // One that nobody has read yet is not done.
        let delivered = !chat.news && !matches!(status, Status::Failed) && last < chat.items.len() && chat.items[last..].iter().all(|i| !i.failed);
        self.done(&chat.id, chat.updated, delivered, now)
    }
    pub fn forget(&mut self, id: &str) {
        self.pins.retain(|p| p != id);
        self.closed.remove(id);
        self.kept.remove(id);
        self.used.remove(id);
        self.workspaces.remove(id);
        for o in self.order.values_mut() { o.retain(|p| p != id); }
        for f in &mut self.folders { f.chats.retain(|c| c != id); }
    }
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
    #[cfg_attr(not(feature = "puppet"), allow(dead_code))]
    pub fn gather(&mut self, flat: bool) { self.set_grouping(if flat { GroupBy::None } else { GroupBy::Projects }); }
    pub fn flip(&mut self, key: &str) { if !self.folded.remove(key) { self.folded.insert(key.into()); } }
}

/// As `Marks::rank`, for who has only the two lists at hand.
pub fn rank(pins: &[String], order: &HashMap<String, Vec<String>>, id: &str, place: &str) -> (u8, usize) {
    if let Some(pin) = pins.iter().position(|p| p == id) { return (0, pin); }
    match order.get(place).and_then(|o| o.iter().position(|p| p == id)) { Some(at) => (2, at), None => (1, 0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_barra_json_loads_without_losing_grouping_or_pins() {
        let legacy = r#"{"pins":["c1"],"flat":true,"rail":false}"#;
        let marks: Marks = serde_json::from_str(legacy).expect("legacy barra.json");
        assert_eq!(marks.pins, vec!["c1"]);
        assert_eq!(marks.grouping(), GroupBy::None);
        assert_eq!(marks.density, Density::Detailed);
        assert!(marks.folders.is_empty());
        assert!(marks.workspaces.is_empty());
        assert!(!marks.rail);
    }

    #[test]
    fn folders_and_independent_workspaces_persist_and_cleanup_on_forget() {
        let mut marks = Marks::default();
        let fid = marks.create_folder("Sprint").expect("folder id");
        marks.set_folder("chat-a", Some(&fid));
        assert_eq!(marks.folder_of("chat-a"), Some(fid.as_str()));

        marks.workspaces.insert("chat-a".into(), crate::room::panel::deck::SavedWorkspace {
            open: true,
            width: Some(480.0),
            ..Default::default()
        });
        marks.workspaces.insert("agent ops".into(), crate::room::panel::deck::SavedWorkspace {
            open: false,
            ..Default::default()
        });

        let json = serde_json::to_string(&marks).expect("serialize");
        let back: Marks = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, marks);

        let mut cleaned = back;
        cleaned.forget("chat-a");
        assert_eq!(cleaned.folder_of("chat-a"), None);
        assert!(!cleaned.workspaces.contains_key("chat-a"));
        assert!(cleaned.workspaces.contains_key("agent ops"));
    }
}
