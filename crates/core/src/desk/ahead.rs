//! While the user writes, the program that will answer is started. Claude takes longer to start than to say its first word.
//!
//! What it is started with is worked out as `work` does. Where both do not agree the message starts another, as it always did: a
//! mistake here costs a little time and never changes what is answered.
use super::*;

impl Desk {
    /// The user is writing `words` in that conversation. It only gets ready, and tells nobody. Never from the thread of a window.
    pub fn foresee(&self, id: &str, words: &str, files: &[String]) -> bool {
        self.read(|s| s.chat(id).cloned()).is_some_and(|chat| self.foresee_in(&chat, words, files))
    }
    /// The same for a conversation that its first message will open: its name is kept for it, since what is started knows it by that.
    pub fn foresee_new(&self, new: &New, words: &str, files: &[String]) -> bool {
        let name = { let mut next = self.next.lock().unwrap(); let name = next.take().map_or_else(id, |n| n.1); *next = Some((new.clone(), name.clone())); name };
        self.foresee_in(&new.clone().chat(name), words, files)
    }
    fn foresee_in(&self, chat: &Chat, words: &str, files: &[String]) -> bool {
        let id = chat.id.as_str();
        let quiet = || !self.closed() && self.read(|s| !s.live.contains_key(id));
        if !quiet() { return false; }
        // An automation answers once, and a copy that is not made yet is made by the message.
        if chat.automation.is_some() || chat.aside.is_some() || chat.apart && chat.copy.is_none() && !chat.access.looks() { return false; }
        // Another client for this message, or a long request that is shared out among several.
        if command(words).0.is_some() || chat.engine.automatic() && intent::needs_plan(words) { return false; }
        let engine = self.expected(&chat.engine);
        if engine.client != Client::Claude || !self.usable(engine.client) { return false; }
        let Ok(folder) = self.place(chat) else { return false };
        let session = chat.sessions.iter().find(|s| s.client == engine.client && s.account == self.account_now(engine.client) && s.folder == folder.to_string_lossy() && chat.items.iter().any(|i| i.id == s.last)).cloned();
        if session.as_ref().is_some_and(|s| s.fork) { return false; }
        // Under the lock that gives the passes: a turn that begins now writes its own over this one, and never the other way round.
        let door = {
            let door = self.door.lock().unwrap();
            if !quiet() { return false; }
            door.as_ref().and_then(|d| d.sketch(id).ok())
        };
        let ask = Ask { files: files.to_vec(), keep: true, ..self.as_it_goes(chat, engine, folder, session.as_ref(), words, door) };
        clients::ahead(&ask, &quiet)
    }
    /// What the client of a conversation is started with when `words` are the message, as `work` works it out. The same rules, tools
    /// and permissions are the same beginning, which is what a client finds in its cache.
    pub(super) fn as_it_goes(&self, chat: &Chat, engine: Engine, folder: PathBuf, session: Option<&Session>, words: &str, door: Option<PathBuf>) -> Ask {
        let skilled = !self.named_skills(&chat.id, words).is_empty();
        let before = chat.aside.is_none() && self.edited.lock().unwrap().contains(&folder);
        let writable = !chat.access.looks() && (chat.access == Access::Full || skilled || intent::edits(words, before));
        let tooled = clients::tooled(engine.client, chat.project.is_some(), writable);
        Ask {
            rules: if crate::charter::takes(engine.client) { crate::charter::talk(engine.client, door.is_some() && tooled) } else { String::new() },
            apps: Some(reach(chat, engine.client, None, &self.connections.claude_ready(), &self.connections.codex_ready(), words)),
            window: self.holds(chat, session.is_some(), &engine), sums: self.read(|s| s.prefs.sums()),
            program: self.programs.get(&engine.client).cloned(), engine, folder, access: chat.access, writable, door,
            resume: session.map(|s| s.id.clone()), ..self.blank()
        }
    }
}
