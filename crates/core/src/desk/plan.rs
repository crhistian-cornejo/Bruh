//! A short task planned by a small model: the conversation shows it at work, and no client runs for it.
use super::*;

impl Desk {
    /// An order Bruh obeyed by himself: what was asked and what he answered, without a turn of any model.
    pub fn exchange(&self, chat: &str, words: &str, said: &str, failed: bool) {
        self.change(|s| {
            let Some(c) = s.chat_mut(chat) else { return };
            if c.title.is_empty() { c.title = title(words); }
            c.items.push(Item::mine(words));
            c.items.push(Item::note(said, failed));
            (c.updated, c.news) = (now(), false);
        });
    }
    /// Writes what was asked and shows the conversation busy. It gives the turn, or nothing when something already runs there.
    pub fn planning(&self, chat: &str, words: &str) -> Option<(String, Arc<Hand>)> {
        let (turn, hand) = (id(), Arc::new(Hand::default()));
        self.change(|s| {
            if s.live.contains_key(chat) { return None; }
            let c = s.chat_mut(chat)?;
            if c.title.is_empty() { c.title = title(words); }
            c.items.push(Item { id: turn.clone(), ..Item::mine(words) });
            (c.updated, c.news) = (now(), false);
            let live = Live { turn: turn.clone(), started: now(), draft: String::new(), steps: vec![], sketches: vec![], found: vec![], phase: t!("Planificando…").into(), hand: hand.clone(), folder: PathBuf::new(), writes: false, writable: false, edits: false, engine: c.engine.clone(), repair: false, mixed: false, met: false, compacting: false, summed: None, trying: String::new(), flown: Default::default() };
            s.live.insert(chat.into(), live);
            s.todos.remove(chat);
            s.handed.remove(chat);
            Some((turn.clone(), hand.clone()))
        })
    }
    /// What it says it is going to do.
    pub fn planned(&self, chat: &str, turn: &str, phase: &str) { self.during(chat, turn, |l| l.phase = phase.into()); }
    /// The task is done, or there was only something to say.
    pub fn answered(&self, chat: &str, turn: &str, words: &str) {
        let kept = self.change(|s| {
            if s.live.get(chat).is_none_or(|l| l.turn != turn) { return false; }
            s.live.remove(chat);
            if let Some(c) = s.chat_mut(chat) { c.items.push(Item::note(words, false)); (c.updated, c.news) = (now(), true); }
            true
        });
        if kept { self.say(chat, t!("Terminé.")); }
    }
    /// It could not: what was asked is taken back, for the full agent to get it as always. `false` when it was no longer running.
    pub fn unplanned(&self, chat: &str, turn: &str) -> bool {
        self.change(|s| {
            if s.live.get(chat).is_none_or(|l| l.turn != turn) { return false; }
            s.live.remove(chat);
            if let Some(c) = s.chat_mut(chat) { c.items.retain(|i| i.id != turn); }
            true
        })
    }
    /// Stopped by hand: nothing else waits for it.
    pub fn dropped(&self, chat: &str, turn: &str) { self.change(|s| if s.live.get(chat).is_some_and(|l| l.turn == turn) { s.live.remove(chat); }); }
}

#[cfg(test)]
mod tests {
    use crate::desk::{Desk, New};
    #[test]
    fn an_order_obeyed_without_a_model() {
        let desk = Desk::open(std::env::temp_dir().join(format!("bruh-order-{}", crate::model::id())), Default::default());
        let chat = desk.start(New::default());
        desk.exchange(&chat, "sube el volumen", "Más volumen.", false);
        desk.read(|s| { let c = s.chat(&chat).unwrap(); assert_eq!((c.title.as_str(), c.items.len(), c.items[0].mine, c.items[1].text.as_str()), ("Sube el volumen", 2, true, "Más volumen.")); assert!(s.live.is_empty()); });
    }
    #[test]
    fn a_plan_is_shown_and_can_be_taken_back() {
        let home = std::env::temp_dir().join(format!("bruh-plan-{}", crate::model::id()));
        let desk = Desk::open(home.clone(), Default::default());
        let chat = desk.start(New::default());
        let (turn, _) = desk.planning(&chat, "abre notas").unwrap();
        assert!(desk.planning(&chat, "otra").is_none() && desk.read(|s| s.live[&chat].phase == "Planificando…"));
        assert!(desk.unplanned(&chat, &turn) && desk.read(|s| s.chat(&chat).unwrap().items.is_empty() && s.live.is_empty()));
        let (turn, _) = desk.planning(&chat, "abre notas").unwrap();
        desk.answered(&chat, &turn, "Abrí Notas.");
        assert!(desk.read(|s| s.chat(&chat).unwrap().items.len() == 2 && s.live.is_empty()) && !desk.unplanned(&chat, &turn));
        let _ = std::fs::remove_dir_all(home);
    }
}
