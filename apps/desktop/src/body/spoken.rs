//! A call that the chat answers: what was said goes to the conversation, and its answer comes back to be read.
use super::Body;
use std::{collections::HashSet, sync::{Arc, atomic::Ordering::SeqCst}, time::Duration};

impl Body {
    pub(super) fn spoke(self: &Arc<Self>, chat: &str, words: &str) {
        let turn = self.turns.fetch_add(1, SeqCst) + 1;
        let (me, chat, words) = (self.clone(), chat.to_owned(), words.trim().to_owned());
        std::thread::spawn(move || me.follow(&chat, &words, turn));
    }
    /// The user talked over it, or hung up: the turn on its way is stopped.
    pub(super) fn talked_over(&self, chat: &str) {
        self.turns.fetch_add(1, SeqCst);
        if self.pending.swap(false, SeqCst) { self.desk.stop(chat); }
    }
    fn say_to_call(&self, give: impl FnOnce(&bruh_voice::Call)) {
        if let Some((_, call)) = &*self.call.lock().unwrap() { give(call); }
    }
    /// Sends the words and hands the answer over as it is written, so that the first sentence sounds at once.
    fn follow(&self, chat: &str, words: &str, turn: u64) {
        // A turn that was just stopped drops what is queued behind it: the words go when it has let go.
        while self.desk.read(|s| s.live.contains_key(chat)) {
            std::thread::sleep(Duration::from_millis(40));
            if self.turns.load(SeqCst) != turn { return; }
        }
        self.pending.store(true, SeqCst);
        let before = self.desk.read(|s| s.chat(chat).map_or(0, |c| c.items.len()));
        self.desk.send_voice(chat, words, &format!("{}\n{}", crate::aide::role(), self.brief()));
        let (mut sent, mut asked) = (String::new(), HashSet::new());
        loop {
            std::thread::sleep(Duration::from_millis(50));
            if self.turns.load(SeqCst) != turn { return; }
            let (text, done, waiting) = self.desk.read(|s| {
                let Some(c) = s.chat(chat) else { return (String::new(), true, vec![]) };
                let waiting: Vec<String> = s.approvals.iter().filter(|a| a.chat == chat).map(|a| a.id.clone()).collect();
                // The message is not there until the turn begins.
                let Some(at) = c.items.iter().rposition(|i| i.mine && i.text == words).filter(|at| *at >= before) else { return (String::new(), false, waiting) };
                match s.live.get(chat) {
                    Some(l) => (l.draft.clone(), false, waiting),
                    None => (c.items[at + 1..].iter().rev().find(|i| !i.mine).map(|i| i.text.clone()).unwrap_or_default(), true, waiting),
                }
            });
            for id in waiting {
                if asked.insert(id) { self.say_to_call(|call| call.announce(t!("Necesito tu permiso. Te dejé el botón en pantalla."))); }
            }
            if done {
                self.pending.store(false, SeqCst);
                return self.say_to_call(|call| call.answer(if text.is_empty() { t!("No pude contestar.") } else { &text }, true));
            }
            if text != sent {
                sent = text;
                self.say_to_call(|call| call.answer(sent.as_str(), false));
            }
        }
    }
}
