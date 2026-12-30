//! A question beside a conversation: it knows what was said there, has the same tools and leaves nothing in it, while that one
//! goes on with its task.
use super::*;

/// The steps of the other one that are told: enough to say how it goes.
const STEPS: usize = 12;

impl Desk {
    /// Starts one beside that conversation. Nothing is asked until something is sent to it.
    pub fn aside(&self, chat: &str) -> Done<String> {
        let c = self.read(|s| s.chat(chat).cloned()).ok_or(t!("Esa conversación ya no está."))?;
        // One beside another is beside the same conversation, not one deeper.
        if let Some(aside) = &c.aside { return self.aside(&aside.of.clone()); }
        if c.items.is_empty() { return Err(t!("Primero empieza la conversación.").into()); }
        let mut new = Chat { id: id(), title: String::new(), named: false, aside: Some(Aside { of: c.id.clone(), from: c.items.len() }), parent: None, created: now(), updated: now(), news: false, group: None, automation: None, goal: None, ship: Ship::default(), wake: None, awaits: vec![], left: vec![], born: None, ..c };
        // What was changed there is taken back there.
        for i in &mut new.items { i.changes = None; i.offers.clear(); }
        // It works in the same place, copy included, from the head of each client as it is now.
        for s in &mut new.sessions { s.fork = true; }
        let key = new.id.clone();
        self.change(|s| { s.touched += 1; s.bump_rev(&key); s.chats.insert(0, new); });
        Ok(key)
    }
    /// It goes on by itself, among the others and with all it knew.
    pub fn promote(&self, chat: &str) -> Done<()> {
        let c = self.still(chat)?;
        if c.aside.is_none() { return Ok(()); }
        self.edit(chat, |c| {
            c.aside = None;
            // The copy is of the other one: this one makes its own from there.
            if let Some(old) = c.copy.take() { (c.apart, c.base) = (true, old.branch); }
        });
        Ok(())
    }
    /// They end with the conversation they are beside. One at work is waited for, as the conversation is.
    pub(super) fn drop_asides(&self, chat: &str) -> Done<()> {
        let all: Vec<String> = self.read(|s| s.asides(chat).map(|c| c.id.clone()).collect());
        for id in &all { self.still(id)?; }
        for id in all { self.delete(&id, true)?; }
        Ok(())
    }
    /// What the model is told each time: what this is, and how the other one goes right now.
    pub(super) fn beside(&self, chat: &Chat) -> Option<String> {
        let of = &chat.aside.as_ref()?.of;
        let mut say = "Esto es una pregunta al margen de otra conversación, que sigue su curso aparte. Contesta solo a lo que se pregunta aquí, corto y directo. No sigas la tarea de la otra ni la repitas, y no cambies archivos salvo que aquí te lo pidan: podría estar tocándolos ella.".to_owned();
        let now = self.read(|s| {
            let live = s.live.get(of)?;
            let asked = s.chat(of)?.items.iter().rev().find(|i| i.mine).map(|i| i.text.chars().take(1_500).collect::<String>()).unwrap_or_default();
            let steps: Vec<String> = live.steps[live.steps.len().saturating_sub(STEPS)..].iter().filter(|s| !s.title.is_empty()).map(|s| format!("- {}{}", s.title.chars().take(200).collect::<String>(), if s.running { " (en curso)" } else if s.failed { " (falló)" } else { "" })).collect();
            let draft: String = { let all: Vec<char> = live.draft.chars().collect(); all[all.len().saturating_sub(1_500)..].iter().collect() };
            Some(format!("La otra conversación está trabajando ahora mismo en: {asked}\nSus últimos pasos:\n{}\nLo que lleva escrito:\n{draft}", steps.join("\n")))
        });
        say += "\n\n";
        say += &now.unwrap_or_else(|| "La otra conversación no está trabajando en este momento.".into());
        Some(say)
    }
}
impl State {
    /// The questions beside that conversation, the newest first.
    pub fn asides<'a>(&'a self, chat: &'a str) -> impl Iterator<Item = &'a Chat> { self.chats.iter().filter(move |c| c.aside.as_ref().is_some_and(|a| a.of == chat)) }
}
