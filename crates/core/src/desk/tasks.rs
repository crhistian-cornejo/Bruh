//! The list of tasks of each conversation at work, as `Brain` keeps it for the field.
use super::*;
use crate::{door::Part, todo::{self, Stage, Todo}};

impl Desk {
    /// The turn at work keeps another list.
    pub(super) fn listed(&self, chat: &str, turn: &str, list: Vec<Todo>) {
        let new = self.read(|s| s.live.get(chat).is_some_and(|l| l.turn == turn) && s.todos.get(chat).map_or(!list.is_empty(), |old| !todo::same(old, &list)));
        if new { self.change(|s| { let list = todo::timed(s.todos.get(chat).map_or(&[], Vec::as_slice), list, (now() * 1000.0) as u64); s.todos.insert(chat.into(), list); }); }
    }
    /// The `tasks` tool of Bruh. Only the one of a conversation at work moves a list: a helper's does not.
    pub(super) fn tasks(&self, who: &str, input: &Value) -> Done<Vec<Part>> {
        let list = todo::given(&input["items"]);
        if list.is_empty() { return Err("Falta items, con text y status en cada uno.".into()); }
        let said = format!("Lista actualizada: {} de {} hechas.", list.iter().filter(|t| t.state == Stage::Done).count(), list.len());
        if let Some(turn) = self.read(|s| s.live.get(who).map(|l| l.turn.clone())) { self.listed(who, &turn, list); }
        Ok(vec![Part::Text(said)])
    }
    /// A list that was completed stays a moment, so its end is seen. One left halfway goes with the task, unless it `broke`: then it
    /// stays, saying where, until something else is asked.
    pub(super) fn end_todos(self: &Arc<Self>, chat: &str, broke: bool) {
        let Some(seen) = self.read(|s| s.todos.get(chat).cloned()) else { return };
        if broke && let Some(at) = todo::current(&seen).map(|t| t.id) {
            return self.change(|s| for t in s.todos.get_mut(chat).into_iter().flatten().filter(|t| t.id == at) { t.state = Stage::Broken; });
        }
        if todo::share(&seen) < 1.0 { return self.change(|s| { s.todos.remove(chat); }); }
        let (desk, chat) = (self.clone(), chat.to_owned());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(2_200));
            if desk.read(|s| !s.live.contains_key(&chat) && s.todos.get(&chat) == Some(&seen)) { desk.change(|s| { s.todos.remove(&chat); }); }
        });
    }
    /// Goes on with a list that broke, because the user says so: with the same connector, if it had one.
    pub fn go_on(self: &Arc<Self>, chat: &str) {
        let Some(source) = self.read(|s| {
            let broke = !s.live.contains_key(chat) && s.todos.get(chat).is_some_and(|l| l.iter().any(|t| t.state == Stage::Broken));
            s.chat(chat).filter(|_| broke).map(|c| c.items.iter().rev().find(|i| i.mine).and_then(|i| i.source.clone()))
        }) else { return };
        self.start_turn(chat, Extra { source, ..Extra::new(bruh_lang::tr(crate::relay::GO), vec![]) }, true, false);
    }
}

#[cfg(test)]
mod tests {
    use crate::desk::{Desk, New};
    use serde_json::json;
    #[test]
    fn a_list_lives_with_its_turn() {
        let home = std::env::temp_dir().join(format!("bruh-tasks-{}", crate::model::id()));
        let desk = Desk::open(home.clone(), Default::default());
        let chat = desk.start(New::default());
        let items = |last: &str| json!({"items": [{"text": "a", "status": "completed"}, {"text": "b", "status": last}]});
        // With nothing at work there is no list, and an empty one is refused.
        assert!(desk.tasks(&chat, &items("pending")).is_ok() && desk.read(|s| s.todos.is_empty()) && desk.tasks(&chat, &json!({})).is_err());
        let (turn, _) = desk.planning(&chat, "abre notas").unwrap();
        desk.tasks(&chat, &items("in_progress")).unwrap();
        assert!(desk.read(|s| s.todos[&chat].len() == 2));
        // Left halfway, it goes with the task.
        desk.answered(&chat, &turn, "Hecho.");
        desk.end_todos(&chat, false);
        assert!(desk.read(|s| s.todos.is_empty()));
        let (turn, _) = desk.planning(&chat, "abre notas").unwrap();
        desk.tasks(&chat, &items("completed")).unwrap();
        desk.answered(&chat, &turn, "Hecho.");
        desk.end_todos(&chat, false);
        assert!(desk.read(|s| s.todos.len() == 1));
        // One that broke stays, and says where.
        let (turn, _) = desk.planning(&chat, "abre notas").unwrap();
        desk.tasks(&chat, &items("in_progress")).unwrap();
        desk.answered(&chat, &turn, "No pude.");
        desk.end_todos(&chat, true);
        assert!(desk.read(|s| s.todos[&chat].iter().map(|t| t.state).eq([super::Stage::Done, super::Stage::Broken])));
        let _ = std::fs::remove_dir_all(home);
    }
}
