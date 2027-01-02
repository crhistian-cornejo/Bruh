//! Going back, forks and the head of a conversation.
use super::*;

/// Why a conversation is summed up.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Sums { Asked, Full, Idle }

impl Desk {
    pub(super) fn still(&self, chat: &str) -> Done<Chat> {
        self.read(|s| if s.live.contains_key(chat) { Err(t!("Espera a que termine o detén la tarea.").into()) } else { s.chat(chat).cloned().ok_or_else(|| t!("Esa conversación ya no está.").into()) })
    }
    /// Takes the conversation back to just before that message, with the files as they were if they are wanted. It gives the
    /// message back, to write it another way.
    pub fn rewind(&self, chat: &str, item: &str, files: bool) -> Done<(String, usize)> {
        let c = self.still(chat)?;
        let at = c.items.iter().position(|i| i.id == item && i.mine).ok_or(t!("Ese mensaje ya no está."))?;
        let mut undone = 0;
        if files {
            let turns: Vec<&Changes> = c.items[at..].iter().rev().filter_map(|i| i.changes.as_ref()).filter(|c| !c.undone).collect();
            if turns.iter().any(|t| t.mixed) { return Err(t!("Otra conversación trabajó a la vez en esa carpeta: no sé de quién es cada cambio. Puedes volver sin tocar los archivos.").into()); }
            if let Some(first) = turns.first() {
                if turns.iter().any(|t| t.folder != first.folder) { return Err(t!("Después de ese punto trajiste cambios al proyecto. Deshaz eso primero.").into()); }
                undone = Album::open(&self.home, Path::new(&first.folder))?.undo(&turns)?;
            }
        }
        let words = c.items[at].text.clone();
        // Without this the model finds the work done and takes it for somebody else's.
        let mut stayed: Vec<String> = if files { vec![] } else { c.items[at..].iter().filter_map(|i| i.changes.as_ref()).filter(|c| !c.undone).flat_map(|c| c.files.iter().map(|f| f.path.clone())).chain(c.stayed.iter().cloned()).collect() };
        stayed.sort();
        stayed.dedup();
        // Undoing files may have taken a while, and something could have been said meanwhile: that is not thrown away.
        let mut same = true;
        self.edit(chat, |cur| { same = cur.items.len() == c.items.len(); if same { cur.items.truncate(at); cur.awaits.clear(); cur.sessions.clear(); (cur.context, cur.makeup) = (None, None); cur.news = false; cur.updated = now(); cur.stayed = std::mem::take(&mut stayed); } });
        if same { clients::forget(&c.sessions); self.clear_prompts(chat); }
        if !same { return Err(t!("Llegó un mensaje mientras volvía. Los archivos ya están como antes; la conversación no la toqué.").into()); }
        Ok((words, undone))
    }
    /// Another conversation with everything up to that message.
    pub fn fork(&self, chat: &str, item: &str, apart: bool) -> Done<String> {
        let c = self.read(|s| s.chat(chat).cloned()).ok_or(t!("Esa conversación ya no está."))?;
        let at = c.items.iter().position(|i| i.id == item).ok_or(t!("Ese mensaje ya no está."))?;
        let mut new = Chat { id: id(), title: tf!("{} (otra vía)", c.title), items: c.items[..=at].to_vec(), parent: Some(c.id.clone()), born: None, created: now(), updated: now(), news: false, group: None, automation: None, goal: None, ship: Ship::default(), wake: None, awaits: vec![], claim: None, ..c };
        // The copy belongs to the first one. This one makes its own from it, or works where the project is.
        if new.copy.is_some() || apart { new.apart = true; new.base = String::new(); }
        new.left.clear();
        let old = new.copy.take();
        if let Some(old) = &old { new.base = old.branch.clone(); }
        // What was undone or brought there is a matter of the other one.
        for i in &mut new.items { i.changes = None; }
        new.sessions.retain(|s| s.last == item);
        for s in &mut new.sessions { s.fork = true; }
        let key = new.id.clone();
        self.change(|s| { s.touched += 1; s.bump_rev(&key); s.dirty.insert(key.clone()); s.chats.insert(0, new); });
        Ok(key)
    }
    /// What an answer changed, ready to be taken back: of a conversation or, with the agents' key, of an agent.
    pub(super) fn changed_by(&self, chat: &str, item: &str) -> Done<Changes> {
        let items = match chat.strip_prefix(ASKS) {
            Some(agent) => self.read(|s| s.crew.items(agent).map(<[Item]>::to_vec)).ok_or(t!("Ese agente ya no está."))?,
            None => self.still(chat)?.items,
        };
        let turn = items.into_iter().find(|i| i.id == item).and_then(|i| i.changes).ok_or(t!("Esa respuesta no cambió archivos."))?;
        if turn.mixed { return Err(t!("Otra conversación trabajó a la vez en esa carpeta: no sé de quién es cada cambio.").into()); }
        // An agent at work in that folder may be writing over what would be taken back.
        if chat.starts_with(ASKS) && self.working_in(Path::new(&turn.folder)) { return Err(t!("Espera a que termine o detén la tarea.").into()); }
        Ok(turn)
    }
    /// The same answer is kept by the agent and by the conversation that asked for it: every copy says the same.
    pub(super) fn mark_changes(&self, item: &str, make: impl Fn(&mut Changes)) {
        self.change(|s| {
            let mine = |i: &&mut Item| i.id == item;
            let chats: Vec<String> = s.chats.iter().filter(|c| c.items.iter().any(|i| i.id == item && i.changes.is_some())).map(|c| c.id.clone()).collect();
            for id in chats { if let Some(t) = s.chat_mut(&id).and_then(|c| c.items.iter_mut().find(mine)).and_then(|i| i.changes.as_mut()) { make(t); } }
            let agents: Vec<String> = s.crew.members.iter().filter(|m| m.everything().any(|i| i.id == item && i.changes.is_some())).map(|m| m.profile.id.clone()).collect();
            for id in agents { if let Some(m) = s.crew.member_mut(&id) { for t in m.everything_mut().filter(|i| i.id == item).filter_map(|i| i.changes.as_mut()) { make(t); } } }
        });
    }
    /// Undoes what one answer changed, or does it again.
    pub fn undo(&self, chat: &str, item: &str) -> Done<usize> {
        let mut turn = self.changed_by(chat, item)?;
        let undone = turn.undone;
        if undone { std::mem::swap(&mut turn.before, &mut turn.after); }
        let files = Album::open(&self.home, Path::new(&turn.folder))?.undo(&[&turn])?;
        self.mark_changes(item, |t| t.undone = !undone);
        Ok(files)
    }
    /// Takes back one file of what an answer changed.
    pub fn undo_file(&self, chat: &str, item: &str, path: &str) -> Done<usize> {
        let turn = self.changed_by(chat, item)?;
        if turn.undone || turn.back.iter().any(|b| b == path) { return Ok(0); }
        let files = Album::open(&self.home, Path::new(&turn.folder))?.undo_only(&[&turn], &[path])?;
        self.mark_changes(item, |t| {
            if !t.back.iter().any(|b| b == path) { t.back.push(path.into()); }
            t.undone = t.files.iter().all(|f| t.back.contains(&f.path));
        });
        Ok(files)
    }
    pub fn patch(&self, changes: &Changes, path: Option<&str>) -> Done<String> { Album::open(&self.home, Path::new(&changes.folder))?.patch(&changes.before, &changes.after, path) }
    /// Cleans the copies kept to undo. A picture lasts while something saved names it, so what is open is saved first, and
    /// what could not be saved is named from here (including snapshots referenced by archived conversations).
    pub fn tidy(&self) -> Done<snapshot::Tidied> {
        self.save();
        let held: Vec<String> = self.read(|s| {
            s.chats.iter().flat_map(|c| &c.items)
                .chain(s.crew.members.iter().flat_map(|m| m.everything()))
                .filter_map(|i| i.changes.as_ref())
                .flat_map(|c| [c.before.clone(), c.after.clone()])
                .chain(s.archived.iter().flat_map(|a| a.snapshots.iter().cloned()))
                .collect()
        });
        let done = snapshot::tidy(&self.home, &held);
        // The pictures the agents saw go the same way. Without knowing all that is named, none does.
        if let Ok(mut named) = snapshot::named(&self.home) {
            self.read(|s| named.extend(
                s.chats.iter().flat_map(|c| &c.items).chain(s.crew.members.iter().flat_map(|m| m.everything())).flat_map(|i| &i.steps)
                    .chain(s.live.values().flat_map(|l| &l.steps)).chain(s.crew.live.values().flat_map(|r| &r.steps))
                    .flat_map(|s| &s.pictures).filter_map(|p| crate::pictures::mark(&p.path))));
            if let Err(why) = crate::pictures::tidy(&self.home, &named) { eprintln!("capturas sin limpiar: {why}"); }
        }
        done
    }
    /// Sums up what was said, to leave room. The conversation on the screen stays whole.
    pub fn compact(self: &Arc<Self>, chat: &str) -> Done<()> { self.compact_as(chat, Sums::Asked) }
    /// Sums up what has been left alone and is about to go out of its cache.
    pub(super) fn sum_idle(self: &Arc<Self>, time: f64) {
        let due: Vec<String> = self.read(|s| {
            let when = s.prefs.sums();
            let free = |c: &&Chat| !s.live.contains_key(&c.id) && s.queue.get(&c.id).is_none_or(|q| q.is_empty());
            s.chats.iter().filter(free).filter(|c| crate::compact::should_sum_idle(c, when, s.compact_fails.get(&c.id).copied().unwrap_or(0), time)).map(|c| c.id.clone()).collect()
        });
        for chat in due { let _ = self.compact_as(&chat, Sums::Idle); }
    }

    /// Runs manual or automatic compaction.
    /// Uses native session compaction on Claude/Codex when a live session exists, and structured harness-level
    /// compaction with a persisted summary boundary on every other client (Antigravity, Grok, Devin, OpenCode, Cursor).
    pub(super) fn compact_as(self: &Arc<Self>, chat: &str, why: Sums) -> Done<()> {
        let auto = why != Sums::Asked;
        let c = self.still(chat)?;
        if !crate::compact::can_compact(&c) { return Err(t!("Todavía no hay nada que resumir.").into()); }
        let by = crate::compact::voice(&c);
        let native_session = crate::compact::has_native(&c, by).then(|| c.sessions.iter().find(|s| s.client == by && !s.fork).cloned()).flatten();
        let harness_input = if native_session.is_none() {
            Some(crate::compact::summary_prompt(&c).ok_or(t!("Todavía no hay nada que resumir."))?)
        } else { None };
        let folder: PathBuf = native_session.as_ref().map(|s| PathBuf::from(&s.folder))
            .or_else(|| c.copy.as_ref().map(|k| PathBuf::from(&k.root)))
            .or_else(|| c.project.as_deref().map(PathBuf::from))
            .unwrap_or_else(crate::process::home);
        let (turn, hand) = (id(), Arc::new(Hand::default()));
        let phase = if auto { t!("Compactando el contexto automáticamente…") } else { t!("Compactando el contexto…") };
        self.change(|s| {
            if !auto { s.compact_fails.remove(chat); }
            s.live.insert(chat.into(), Live { turn: turn.clone(), started: now(), draft: String::new(), steps: vec![], sketches: vec![], found: vec![], phase: phase.into(), hand: hand.clone(), folder: folder.clone(), writes: false, writable: false, edits: false, engine: c.engine.clone(), repair: false, mixed: false, met: false, compacting: true, summed: None, trying: String::new(), flown: Default::default() });
        });
        self.unpeek(chat);
        let (desk, chat) = (self.clone(), chat.to_owned());
        std::thread::spawn(move || {
            let engine = if c.engine.automatic() { crate::auto::generation(by, &desk.accounts.lock().unwrap().lists) } else { c.engine.clone() };
            let before = c.context.unwrap_or_default().clamped_used();
            let window = c.context.unwrap_or_default().window;
            let (end, up_to, harness_summary) = if let Some(session) = native_session {
                // Its client writes the summary reading the whole conversation again. With the rules, the tools and the model it has
                // been going on with, nearly all of that is in the cache; with any other, all of it is paid anew.
                let relieved = c.engine.automatic() && by == Client::Claude && c.items.iter().rev().find(|i| i.client == Some(by)).is_some_and(|i| i.model.contains("fable"));
                let engine = if relieved { crate::auto::relief() } else { engine };
                let pass = desk.door.lock().unwrap().as_ref().and_then(|d| d.pass_again(&chat).ok());
                let words = c.items.iter().rev().find(|i| i.mine && !i.auto).map(|i| i.text.clone()).unwrap_or_default();
                let ask = Ask { compact: true, ..desk.as_it_goes(&c, engine, folder.clone(), Some(&session), &words, pass.as_ref().map(|p| p.path.clone())) };
                let end = clients::run(&ask, &hand, &mut |heard| if !matches!(heard, Heard::Draft(_) | Heard::Step(_)) { desk.hear(&chat, &turn, by, heard) });
                let up_to = crate::compact::latest_item_id(&c).unwrap_or_default();
                (end, up_to, None)
            } else {
                let (up_to, prompt) = harness_input.expect("checked above");
                let ask = Ask { engine, prompt, folder: folder.clone(), access: Access::Read, resume: None, compact: false, program: desk.programs.get(&by).cloned(), ..desk.blank() };
                // Suppress intermediate context events from the summarization call itself so we set the post-compact count cleanly.
                let end = clients::run(&ask, &hand, &mut |heard| if !matches!(heard, Heard::Draft(_) | Heard::Step(_) | Heard::Context(_) | Heard::Makeup(_)) { desk.hear(&chat, &turn, by, heard) });
                let text = end.text.trim().to_owned();
                let summary = (end.ok && !text.is_empty()).then_some(text);
                (end, up_to, summary)
            };
            let succeeded = end.ok && (harness_summary.is_some() || !matches!(by, Client::Antigravity | Client::Grok | Client::Devin | Client::Opencode | Client::Cursor));
            desk.change(|s| {
                s.live.remove(&chat);
                if succeeded { s.compact_fails.remove(&chat); } else if auto && !end.stopped { *s.compact_fails.entry(chat.clone()).or_default() += 1; }
                let Some(c) = s.chat_mut(&chat) else { return };
                let after = if let Some(summary) = &harness_summary {
                    let est = (crate::compact::estimate_tokens(summary) + 1_500).min(before.saturating_sub(1).max(1_500));
                    c.sessions.retain(|s| s.client != by);
                    (c.context, c.makeup) = (Some(Head { used: est, window }), None);
                    c.compaction = Some(Compaction { up_to: up_to.clone(), summary: summary.clone(), before, after: est, at: now(), auto });
                    est
                } else {
                    if end.ok {
                        if let (Some(id), Some(s)) = (&end.session, c.sessions.iter_mut().find(|s| s.client == by)) { s.id = id.clone(); }
                        let reported = c.context.unwrap_or_default().clamped_used();
                        c.compaction = Some(Compaction { up_to: up_to.clone(), summary: String::new(), before, after: reported, at: now(), auto });
                    }
                    c.context.unwrap_or_default().clamped_used()
                };
                // Avoid spamming an error bubble when a background auto-compact fails silently.
                if auto && !succeeded && !end.stopped { return; }
                let text = if end.stopped { t!("Resumen detenido.").into() }
                    else if !succeeded { tf!("No pude resumirla: {}", end.text) }
                    else if why == Sums::Idle { crate::compact::told_idle(before, after) }
                    else { crate::compact::told(before, after) };
                // A note, not an answer: the session still ends where it did.
                let note = Item { auto: true, compacted: succeeded, ..Item::note(&text, !succeeded) };
                for s in &mut c.sessions { if succeeded { s.last = note.id.clone(); } }
                c.items.push(note);
            });
            // It leaves room, but what was held behind one that failed is still for the user to send.
            let waiting = desk.change(|s| if s.holds_back(&chat) { None } else { s.queue.get_mut(&chat).filter(|q| !q.is_empty()).map(|q| q.remove(0)) });
            if let Some(one) = waiting { desk.start_turn(&chat, one, false, false); }
        });
        Ok(())
    }
}
