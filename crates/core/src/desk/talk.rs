//! What is said in a conversation, and what goes with it.
use super::*;

impl Desk {
    pub fn start(self: &Arc<Self>, new: New) -> String {
        // The one that was being written has a program waiting for it by its name.
        let name = self.next.lock().unwrap().take_if(|n| n.0 == new).map_or_else(id, |n| n.1);
        let chat = new.chat(name);
        let key = chat.id.clone();
        // Its folder stays in the bar when its conversations are archived.
        if let Some(project) = chat.project.as_deref().filter(|_| chat.automation.is_none()) { self.keep_space(project); }
        self.change(|s| { s.touched += 1; s.bump_rev(&key); s.chats.insert(0, chat); });
        key
    }
    pub fn edit(&self, chat: &str, make: impl FnOnce(&mut Chat)) { self.change(|s| if let Some(c) = s.chat_mut(chat) { make(c) }); }
    /// For what a turn counts as it goes (`State::count_mut`).
    pub(super) fn tally(&self, chat: &str, make: impl FnOnce(&mut Chat)) { self.change(|s| if let Some(c) = s.count_mut(chat) { make(c) }); }
    /// The user's emoji on a message, of a conversation or of an agent: the same again takes it off.
    pub fn react(&self, item: &str, emoji: &str) {
        self.change(|s| {
            let chats: Vec<String> = s.chats.iter().filter(|c| c.items.iter().any(|i| i.id == item)).map(|c| c.id.clone()).collect();
            for id in chats { if let Some(i) = s.chat_mut(&id).and_then(|c| c.items.iter_mut().find(|i| i.id == item)) { reply::react(i, "", emoji, true); } }
            let agents: Vec<String> = s.crew.members.iter().filter(|m| m.everything().any(|i| i.id == item)).map(|m| m.profile.id.clone()).collect();
            for id in agents { if let Some(m) = s.crew.member_mut(&id) { for i in m.everything_mut().filter(|i| i.id == item) { reply::react(i, "", emoji, true); } } }
        });
    }
    pub fn seen(&self, chat: &str) { if self.read(|s| s.chat(chat).is_some_and(|c| c.news)) { self.edit(chat, |c| c.news = false); } }

    /// Sends a message. While it works, it goes into the task if the client can take it, and waits its turn if not.
    pub fn send(self: &Arc<Self>, chat: &str, words: &str) { self.send_with(chat, words, vec![]); }
    /// Keeps its own copy of a file, so that the conversation still has it when the user moves it.
    pub fn attach(&self, file: &Path) -> Done<String> { let to = self.spot(file)?; self.attach_to(file, &crate::coming::Coming::new(to)) }
    /// Where the copy of a file will be, or why it cannot be attached. It does not read it, so it answers at once.
    pub fn spot(&self, file: &Path) -> Done<PathBuf> {
        let size = std::fs::metadata(file).map_err(|_| t!("No pude leer ese archivo."))?;
        let to = self.home.join("adjuntos").join(id()).join(file.file_name().ok_or(t!("No pude leer ese archivo."))?);
        // A thesis or a manual weighs more than a picture, and it is read by parts.
        let most = if files::document(&file.to_string_lossy()) { 100 } else { 32 };
        if !size.is_dir() && size.len() > most << 20 { return Err(tf!("Ese archivo pasa de {most} MB.", most = most)); }
        Ok(to)
    }
    /// Copies it there, saying how much has come. With a file of another disk or of the cloud it takes what it takes.
    pub fn attach_to(&self, file: &Path, coming: &crate::coming::Coming) -> Done<String> {
        let to = coming.path();
        let own = to.parent().unwrap_or(to);
        let done = if file.is_dir() { files::gather(file, to) } else {
            std::fs::create_dir_all(own).and_then(|_| files::copy(file, to, coming)).map_err(|e| tf!("No pude guardar el archivo: {e}", e = e))
        };
        if let Err(why) = done { let _ = std::fs::remove_dir_all(own); return Err(why); }
        Ok(to.to_string_lossy().into())
    }
    /// The user no longer wants what was being copied: nothing of it stays.
    pub fn unattach(&self, coming: &crate::coming::Coming) { if let Some(own) = coming.path().parent().filter(|p| p.parent() == Some(&self.home.join("adjuntos"))) { let _ = std::fs::remove_dir_all(own); } }
    /// Whether copying it takes no time that is noticed.
    pub fn near(&self, file: &Path) -> bool { files::near(file, &self.home) }
    /// These are on their way to a conversation.
    pub fn expect(&self, chat: &str, all: &[crate::coming::Coming]) { self.change(|s| s.coming.entry(chat.into()).or_default().extend(all.iter().cloned())); }
    /// One of them came, or did not.
    pub fn came(&self, chat: &str, one: &crate::coming::Coming, how: &Done<PathBuf>) {
        self.change(|s| {
            if let Some(all) = s.coming.get_mut(chat) { all.retain(|c| !c.is(one)); if all.is_empty() { s.coming.remove(chat); } }
            match how {
                Ok(path) => { let (list, file) = (s.handed.entry(chat.into()).or_default(), path.to_string_lossy().into_owned()); if !list.contains(&file) { list.push(file); } }
                Err(why) => s.missed.entry(chat.into()).or_default().push((one.path().file_stem().unwrap_or_default().to_string_lossy().into_owned(), crate::coming::reason(why))),
            }
        });
    }
    /// What did not come to a conversation, with its reason, told once.
    pub fn missed(&self, chat: &str) -> Option<Vec<(String, String)>> {
        if self.read(|s| !s.missed.contains_key(chat)) { return None; }
        self.state.lock().unwrap().missed.remove(chat)
    }
    /// Files Bruh itself got for a conversation, which show under its answer.
    pub fn hand_over(&self, chat: &str, files: Vec<String>) {
        self.change(|s| { let list = s.handed.entry(chat.into()).or_default(); for file in files { if !list.contains(&file) { list.push(file); } } });
    }
    /// Asks the model of the last conversation one thing, outside of any: what a window shows, for the hands. It takes seconds.
    pub fn glance(&self, question: &str, picture: Option<Vec<u8>>) -> Option<String> {
        let client = self.read(|s| s.talks().next().map(|c| c.engine.client)).unwrap_or(Client::Claude);
        let folder = self.home.join("miradas");
        std::fs::create_dir_all(&folder).ok()?;
        let file = folder.join(format!("{}.jpg", id()));
        if let Some(bytes) = &picture { store::write(&file, bytes).ok()?; }
        let engine = if client == Client::Claude { Engine::new(client, "claude-haiku-5-5", "") } else { Engine::new(client, "", "low") };
        let ask = Ask { engine, prompt: question.into(), folder, access: Access::Read, program: self.programs.get(&client).cloned(), files: if picture.is_some() { vec![file.to_string_lossy().into()] } else { vec![] }, ..Ask::default() };
        let hand = Arc::new(Hand::default());
        // Nobody waits more than this for a look.
        let stop = hand.clone();
        std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(45)); stop.stop(); });
        let end = clients::run(&ask, &hand, &mut |_| {});
        let _ = std::fs::remove_file(&file);
        (end.ok && !end.text.is_empty()).then_some(end.text)
    }
    /// Who remembers the commands allowed for good.
    pub fn keeper(&self, kept: Arc<dyn Kept>) { *self.kept.lock().unwrap() = Some(kept); }
    /// How much Bruh may do by himself, everywhere at once, also in the middle of a task. Automations keep their own.
    pub fn set_access(&self, access: Access) {
        self.change(|s| {
            s.prefs.access = access;
            let busy: Vec<String> = s.chats.iter().filter(|c| c.automation.is_none() && s.live.contains_key(&c.id)).map(|c| c.id.clone()).collect();
            let all: Vec<String> = s.chats.iter().filter(|c| c.automation.is_none() && c.access != access).map(|c| c.id.clone()).collect();
            for id in all { if let Some(c) = s.chat_mut(&id) { c.access = access; } }
            for id in busy { if let Some(l) = s.live.get(&id) { l.hand.full(access == Access::Full); } }
            s.agents_access(None);
        });
    }
    /// The user accepts the plan of that answer: it may change files now.
    pub fn apply(self: &Arc<Self>, chat: &str, item: &str, level: Access) {
        if self.read(|s| s.live.contains_key(chat) || !s.chat(chat).is_some_and(|c| c.items.iter().any(|i| i.id == item && i.plan))) { return; }
        self.edit(chat, |c| if let Some(i) = c.items.iter_mut().find(|i| i.id == item) { i.plan = false; });
        // The plan is off, and the level chosen is the one that was there.
        let level = if level.looks() { Access::Auto } else { level };
        self.set_access(level);
        self.edit(chat, |c| c.access = level);
        self.begin(chat, t!("Aplica el plan."), false, false);
    }
    /// The message about to be sent names that app (`Brain+Mentions.swift`).
    pub fn name_app(&self, chat: &str, words: &str, path: &Path) { self.named_apps.lock().unwrap().insert((chat.into(), words.into()), path.to_string_lossy().into_owned()); }
    /// The message about to be sent carries what the user does not see: how to do what it asks for.
    pub fn brief(&self, chat: &str, words: &str, brief: String) { 
        // It may carry more than one.
        self.briefs.lock().unwrap().entry((chat.into(), words.trim().into())).and_modify(|b| if !b.contains(&brief) { *b = format!("{b}\n\n{brief}") }).or_insert(brief);
    }
    pub(crate) fn briefed(&self, chat: &str, words: &str) -> Option<String> { self.briefs.lock().unwrap().remove(&(chat.into(), words.trim().into())) }
    pub fn send_with(self: &Arc<Self>, chat: &str, words: &str, files: Vec<String>) { self.send_to(chat, words, files, None) }
    /// A message that goes with a connector of the user.
    pub fn send_to(self: &Arc<Self>, chat: &str, words: &str, files: Vec<String>, source: Option<Connector>) {
        self.send_posts(chat, words, files, vec![], source, false);
    }
    /// The same, for the end of what it is doing: it does not go into the task.
    pub fn send_after(self: &Arc<Self>, chat: &str, words: &str, files: Vec<String>, source: Option<Connector>) {
        self.send_posts(chat, words, files, vec![], source, true);
    }
    /// Sends a user message that may also carry social post cards (X, Instagram, Facebook).
    pub fn send_posts(self: &Arc<Self>, chat: &str, words: &str, files: Vec<String>, posts: Vec<crate::social::Post>, source: Option<Connector>, after: bool) {
        let words = words.trim();
        if words.is_empty() && files.is_empty() && posts.is_empty() { return; }
        let stored = if words.is_empty() && posts.is_empty() { t!("Mira lo que adjunto.") } else { words };
        if !stored.is_empty() { bruh_lang::heard(stored); }
        let threads = self.threads_brought(chat, words);
        if after {
            let one = Extra { source: source.clone(), posts: posts.clone(), threads: threads.clone(), ..Extra::new(stored, files.clone()) };
            if self.add(chat, one, false).is_none() { return; }
        }
        self.answered_in_words(chat);
        // Read in the middle of a task, what it is told of them goes with its words.
        let note = if threads.is_empty() { String::new() } else { self.links_told(chat, &threads, true) };
        let one = Extra { source, posts, threads, note, ..Extra::new(stored, files) };
        // While a turn is working, fast mid-turn replies answer read-only questions without interrupting the main agent,
        // and immediately acknowledge steered requests in parallel (0 ms delay on steering).
        let live_turn = self.read(|s| s.live.get(chat).filter(|l| l.turn != "pretend").map(|l| l.turn.clone()));
        let plain_mid = live_turn.is_some() && one.source.is_none() && self.named_skills(chat, &one.text).is_empty() && command(&one.text).0.is_none();
        if plain_mid {
            let turn = live_turn.unwrap();
            if self.may_inspect(chat, &one) {
                self.launch_quick(chat, &turn, one, crate::quick::MidMode::Inspect);
                return;
            }
            let added_copy = one.clone();
            let Some(left) = self.add(chat, one, true) else {
                // Only spawn an ack if the message is still waiting to be read (not already consumed by `Heard::Took`).
                let mode = self.read(|s| {
                    if s.adding.get(chat).is_some_and(|all| all.iter().any(|e| e.id == added_copy.id)) {
                        Some(crate::quick::MidMode::AckSteered)
                    } else if s.queue.get(chat).is_some_and(|all| all.iter().any(|e| e.id == added_copy.id)) {
                        Some(crate::quick::MidMode::AckQueued)
                    } else {
                        None
                    }
                });
                if let Some(mode) = mode { self.launch_quick(chat, &turn, added_copy, mode); }
                return;
            };
            // Turn finished right before `add`: proceed with a normal new turn.
            let one = self.change(|s| match s.queue.get_mut(chat) { Some(q) if !q.is_empty() => { q.push(left); q.remove(0) } _ => left });
            self.edit(chat, |c| { c.wake = None; if let Some(g) = &mut c.goal { if g.state != goal::State::Done { g.revive(); } } });
            self.start_turn(chat, one, false, false);
            return;
        }
        let Some(one) = self.add(chat, one, true) else { return };
        // What was kept waiting by a client with no quota was said before this.
        let one = self.change(|s| match s.queue.get_mut(chat) { Some(q) if !q.is_empty() => { q.push(one); q.remove(0) } _ => one });
        // What the user writes himself starts the count of the goal again.
        self.edit(chat, |c| { c.wake = None; if let Some(g) = &mut c.goal { if g.state != goal::State::Done { g.revive(); } } });
        self.start_turn(chat, one, false, false);
    }
    /// Updates resolved metadata of an attached social post in an already-sent or queued message.
    pub fn update_post(&self, chat: &str, resolved: &crate::social::Post) {
        let key = resolved.key();
        self.change(|s| {
            if let Some(c) = s.chat_mut(chat) {
                let mut touched = false;
                for item in c.items.iter_mut().filter(|i| i.mine) {
                    for p in &mut item.posts {
                        if p.key() == key {
                            *p = resolved.clone();
                            touched = true;
                        }
                    }
                }
                if touched { s.dirty.insert(chat.into()); }
            }
            for list in [s.queue.get_mut(chat), s.adding.get_mut(chat)].into_iter().flatten() {
                for extra in list {
                    for p in &mut extra.posts {
                        if p.key() == key { *p = resolved.clone(); }
                    }
                }
            }
        });
    }
    /// Puts it into the turn at work, or behind it when it cannot go in or `now` is false. Gives it back when nothing is at work.
    pub(super) fn add(&self, chat: &str, one: Extra, now: bool) -> Option<Extra> {
        let Some(live) = self.read(|s| s.live.get(chat).cloned()) else { return Some(one) };
        if now && self.may_go(chat, &one) {
            // It is seen waiting before the client has it: the model may read it at once.
            self.change(|s| s.adding.entry(chat.into()).or_default().push(one.clone()));
            if live.hand.add(one.clone()) { return None; }
            // Too late. If it is no longer there, the end of the turn took it with it.
            self.change(|s| s.read_one(chat, &one.id))?;
        }
        self.change(|s| { if !s.live.contains_key(chat) { return Some(one); } s.queue.entry(chat.into()).or_default().push(one); None })
    }
    /// One that waits for the end goes into the task now. Out of a turn, it starts one.
    pub fn send_now(self: &Arc<Self>, chat: &str, id: &str) {
        let Some(one) = self.unqueue(chat, id) else { return };
        if let Some(one) = self.add(chat, one, true) { self.start_turn(chat, one, false, false); }
    }
    /// Launches a fast mid-turn snapshot reply on a background thread, bound strictly to `(chat, turn)`.
    pub(super) fn launch_quick(self: &Arc<Self>, chat: &str, turn: &str, one: Extra, mode: crate::quick::MidMode) {
        let Some(snap) = self.read(|s| {
            s.live.get(chat).filter(|l| l.turn == turn)?;
            crate::quick::Snapshot::capture(s, chat)
        }) else { return };
        let qid = id();
        let hand = Arc::new(Hand::default());
        let kind = match mode {
            crate::quick::MidMode::Inspect => crate::quick::QuickKind::Answer,
            crate::quick::MidMode::AckSteered | crate::quick::MidMode::AckQueued => crate::quick::QuickKind::Ack,
        };
        let entry = crate::quick::QuickReply {
            id: qid.clone(),
            turn: turn.to_owned(),
            extra_id: one.id.clone(),
            question: one.text.clone(),
            answer: String::new(),
            client: None,
            model: String::new(),
            kind,
            pending: true,
            created: now(),
            hand: hand.clone(),
        };
        let inserted = self.change(|s| {
            if !s.live.get(chat).is_some_and(|l| l.turn == turn) { return false; }
            let list = s.quick.entry(chat.into()).or_default();
            // Keep live area compact if many quick checks happen during one long turn.
            if list.len() >= 12 {
                let drop = list.remove(0);
                drop.hand.stop();
            }
            list.push(entry);
            true
        });
        if !inserted { return; }
        let (desk, chat, turn) = (self.clone(), chat.to_owned(), turn.to_owned());
        std::thread::spawn(move || {
            let prompt = snap.prompt(&one.text, mode);
            let result = desk.fast_snapshot(&prompt, &hand, &mut |client, model, raw| {
                let (_, visible) = crate::quick::parse_mode(&raw, mode, true);
                if visible.is_empty() { return; }
                desk.change(|s| {
                    if !s.live.get(&chat).is_some_and(|l| l.turn == turn) { return; }
                    if let Some(q) = s.quick.get_mut(&chat).and_then(|all| all.iter_mut().find(|q| q.id == qid)) {
                        q.answer = visible;
                        q.client = Some(client);
                        q.model = model.to_owned();
                    }
                });
            });
            if hand.stopped() || desk.leaving() { return; }
            let (client, model, steer, text) = match result {
                Some((client, model, raw)) => {
                    let (decision, visible) = crate::quick::parse_mode(&raw, mode, false);
                    let steer = mode == crate::quick::MidMode::Inspect && decision == Some(true);
                    let text = if visible.is_empty() {
                        snap.local_answer(&one.text, if steer { crate::quick::MidMode::AckSteered } else { mode })
                    } else { visible };
                    (Some(client), model, steer, text)
                }
                None => (None, String::new(), false, snap.local_answer(&one.text, mode)),
            };
            if steer {
                desk.forward_quick(&chat, &turn, &qid, one, client, model, text);
                return;
            }
            desk.change(|s| {
                if !s.live.get(&chat).is_some_and(|l| l.turn == turn) { return; }
                // For an ack, if the message was already read (`Heard::Took`) or removed from the queue (`unqueue`), drop it cleanly.
                if matches!(mode, crate::quick::MidMode::AckSteered | crate::quick::MidMode::AckQueued)
                    && !s.adding.get(&chat).is_some_and(|all| all.iter().any(|e| e.id == one.id))
                    && !s.queue.get(&chat).is_some_and(|all| all.iter().any(|e| e.id == one.id))
                {
                    if let Some(all) = s.quick.get_mut(&chat) {
                        all.retain(|q| q.id != qid);
                        if all.is_empty() { s.quick.remove(&chat); }
                    }
                    return;
                }
                if let Some(q) = s.quick.get_mut(&chat).and_then(|all| all.iter_mut().find(|q| q.id == qid)) {
                    q.answer = text;
                    q.client = client;
                    q.model = model;
                    q.pending = false;
                }
            });
        });
    }
    /// Promotes a quick-inspected message into the active task (either automatically via `MODO: REENVIAR` or manually by user click).
    pub(super) fn forward_quick(self: &Arc<Self>, chat: &str, turn: &str, qid: &str, mut one: Extra, client: Option<Client>, model: String, ack: String) {
        let still_same = self.read(|s| s.live.get(chat).is_some_and(|l| l.turn == turn));
        if !still_same { return; }
        // Attach the quick confirmation on the wire only (never inside the user's bubble and never as a second turn)
        // so the main agent knows what was already told to the user without contradicting it.
        if !ack.trim().is_empty() {
            one.note = format!("[Nota breve de Bruh: mientras trabajabas ya se confirmó al usuario: «{}». Atiéndelo de forma coherente.]", ack.chars().take(240).collect::<String>());
        }
        let extra_id = one.id.clone();
        if let Some(left) = self.add(chat, one, true) {
            // Main turn finished just before promotion: run it as the next turn so nothing is dropped.
            self.start_turn(chat, left, false, false);
            return;
        }
        let mut stop = None;
        self.change(|s| {
            if !s.live.get(chat).is_some_and(|l| l.turn == turn) { return; }
            let still_waiting = s.adding.get(chat).is_some_and(|all| all.iter().any(|e| e.id == extra_id))
                || s.queue.get(chat).is_some_and(|all| all.iter().any(|e| e.id == extra_id));
            if !still_waiting {
                // `Heard::Took` already delivered the steered message before we updated the quick card: drop it cleanly.
                if let Some(all) = s.quick.get_mut(chat) {
                    if let Some(at) = all.iter().position(|q| q.id == qid) {
                        stop = Some(all.remove(at).hand);
                    }
                    if all.is_empty() { s.quick.remove(chat); }
                }
                return;
            }
            if let Some(q) = s.quick.get_mut(chat).and_then(|all| all.iter_mut().find(|q| q.id == qid)) {
                q.extra_id = extra_id;
                q.answer = ack;
                q.client = client;
                q.model = model;
                q.kind = crate::quick::QuickKind::Forwarded;
                q.pending = false;
            }
        });
        if let Some(h) = stop { h.stop(); }
    }
    /// User explicitly asks to pass a read-only quick question into the active task.
    pub fn promote_quick(self: &Arc<Self>, chat: &str, qid: &str) {
        let found = self.read(|s| {
            let turn = s.live.get(chat)?.turn.clone();
            let q = s.quick.get(chat)?.iter().find(|q| q.id == qid && !q.pending && q.kind == crate::quick::QuickKind::Answer)?;
            Some((turn, q.question.clone(), q.client, q.model.clone()))
        });
        let Some((turn, question, client, model)) = found else { return };
        let one = Extra::new(&question, vec![]);
        self.forward_quick(chat, &turn, qid, one, client, model, t!("Enviado a la tarea en curso.").into());
    }
    /// Stops and clears every in-flight quick reply for `chat`.
    pub(super) fn cancel_quick(&self, chat: &str) {
        let removed = self.change(|s| s.quick.remove(chat).unwrap_or_default());
        for q in removed { q.hand.stop(); }
    }
    /// Whether this mid-turn message will be answered by the fast read-only responder without interrupting the active turn.
    pub fn may_inspect(&self, chat: &str, one: &Extra) -> bool {
        self.read(|s| s.live.get(chat).is_some_and(|l| l.turn != "pretend"))
            && one.source.is_none()
            && one.files.is_empty()
            && one.posts.is_empty()
            && one.threads.is_empty()
            && self.named_skills(chat, &one.text).is_empty()
            && command(&one.text).0.is_none()
            && crate::quick::classify(&one.text, false) == crate::quick::MidRoute::Inspect
    }
    /// Whether that one could go into the task. A skill, an order or a connector cannot go in the middle of it: they only wait.
    pub fn may_go(&self, chat: &str, one: &Extra) -> bool {
        self.read(|s| s.live.get(chat).is_some_and(|l| l.engine.client.steers() && !l.compacting && l.hand.can_steer() && (l.phase.is_empty() || l.phase == t!("Preparando…") || l.phase == t!("Espera a sus agentes…")))) && one.source.is_none() && self.named_skills(chat, &one.text).is_empty() && command(&one.text).0.is_none()
    }
    /// What went back to the user when he stopped it, once.
    pub fn take_back(&self, place: &str) -> Vec<Extra> { if self.read(|s| s.back.contains_key(place)) { self.change(|s| s.back.remove(place)).unwrap_or_default() } else { vec![] } }
    /// The same for a request that must not change anything, as a review of what changed.
    pub fn send_reading(self: &Arc<Self>, chat: &str, words: &str, files: Vec<String>) {
        if self.read(|s| s.live.contains_key(chat)) { return; }
        self.change(|s| s.only_look.insert(chat.into()));
        // What was held back behind a failure stays there: sent before this, it would take the mark of this one.
        if self.read(|s| s.queue.get(chat).is_some_and(|q| !q.is_empty())) { self.start_turn(chat, Extra::new(words.trim(), files), false, false); return; }
        self.send_with(chat, words, files);
    }
    /// What the user said in a call that the chat answers. Its permissions are those of any message.
    /// `known` is what goes on in the app, which the one who answers aloud has to know.
    pub fn send_voice(self: &Arc<Self>, chat: &str, words: &str, known: &str) {
        self.change(|s| s.said.insert(chat.into(), known.into()));
        self.send_with(chat, words, vec![]);
    }
    /// Who answers aloud: the model of the conversation, or a quick one when nobody chose.
    pub fn voice_engine(&self, chat: &str) -> Engine {
        let own = self.read(|s| s.chat(chat).map(|c| c.engine.clone())).unwrap_or_default();
        if own.automatic() && self.usable(Client::Claude) { return Engine::new(Client::Claude, VOICE_MODEL, "low"); }
        self.expected(&own)
    }
    /// Who thinks of the music: whoever was chosen for it, and by itself Sonnet with some thought, which knows songs and does not take long.
    pub fn music_engine(&self, chosen: Option<Engine>) -> Engine {
        if let Some(own) = chosen.filter(|e| !e.automatic() && self.usable(e.client)) { return own }
        if self.usable(Client::Claude) { Engine::new(Client::Claude, VOICE_MODEL, "medium") } else { self.expected(&Engine::default()) }
    }
    /// A conversation is at work in that folder: undoing there now would mix both.
    pub fn working_in(&self, folder: &Path) -> bool { self.read(|s| s.live.values().any(|l| l.folder == folder) || s.crew.live.values().any(|r| r.writes_in(folder))) }
    /// A message that waits, put there by hand: only for the scripts that photograph the window.
    #[doc(hidden)]
    /// As if it had been added and not read yet, for the script that looks at it.
    pub fn adding(&self, chat: &str, words: &str) { self.change(|s| s.adding.entry(chat.into()).or_default().push(Extra::new(words, vec![]))); }
    pub fn hold(&self, chat: &str, words: &str) { self.change(|s| s.queue.entry(chat.into()).or_default().push(Extra::new(words, vec![]))); }
    /// Takes one that waits for the end out of its place. None when it already went.
    pub fn unqueue(&self, chat: &str, id: &str) -> Option<Extra> {
        let mut stop_quick = vec![];
        let removed = self.change(|s| {
            let q = s.queue.get_mut(chat)?;
            let at = q.iter().position(|e| e.id == id)?;
            let one = q.remove(at);
            if q.is_empty() { s.queue.remove(chat); }
            // Held with nothing at work, it is kept with its conversation.
            s.dirty.insert(chat.into());
            if let Some(all) = s.quick.get_mut(chat) {
                let mut kept = Vec::with_capacity(all.len());
                for item in all.drain(..) {
                    if item.extra_id == id && matches!(item.kind, crate::quick::QuickKind::Ack | crate::quick::QuickKind::Forwarded) {
                        stop_quick.push(item.hand);
                    } else {
                        kept.push(item);
                    }
                }
                if kept.is_empty() { s.quick.remove(chat); } else { *all = kept; }
            }
            Some(one)
        });
        for qh in stop_quick { qh.stop(); }
        removed
    }
    /// Moves one that waits for the end a place towards the front, or back. False when there is nowhere to go, or it already went.
    pub fn move_queued(&self, chat: &str, id: &str, up: bool) -> bool {
        self.change(|s| {
            let Some(q) = s.queue.get_mut(chat) else { return false };
            let Some(at) = q.iter().position(|e| e.id == id) else { return false };
            let Some(to) = (if up { at.checked_sub(1) } else { Some(at + 1).filter(|&to| to < q.len()) }) else { return false };
            q.swap(at, to);
            s.dirty.insert(chat.into());
            true
        })
    }
    /// Another model was chosen: if the one before could not go on, this one takes what it left, without the user saying it again.
    /// Nothing happens when nothing is owed, or when the new one cannot go on either.
    pub fn carry_on(self: &Arc<Self>, chat: &str) { self.carry_with(chat, false) }
    /// `other`: the same model with another account.
    pub(super) fn carry_with(self: &Arc<Self>, chat: &str, other: bool) {
        let Some(c) = self.read(|s| (!s.live.contains_key(chat)).then(|| s.chat(chat).cloned()).flatten()) else { return };
        // What Bruh cut by closing goes on when the user says so, and not because he looks at another model.
        if c.items.last().is_some_and(|i| i.cut) { return; }
        let Some(first) = crate::relay::left(&c.items).and_then(|l| l.first().cloned()) else { return };
        let (engine, by) = (self.expected(&c.engine), c.items.last().map(|i| (i.client, i.model.clone())).unwrap_or_default());
        if !other && by == (Some(engine.client), engine.model.clone()) || self.spent(engine.client) { return; }
        self.edit(chat, |c| { c.wake = None; if let Some(g) = c.goal.as_mut().filter(|g| g.state == goal::State::Waiting) { g.state = goal::State::Active; g.note.clear(); g.until = None; } });
        self.start_turn(chat, Extra { source: first.source, ..Extra::new(bruh_lang::tr(crate::relay::GO), vec![]) }, true, false);
    }
    pub(super) fn begin(self: &Arc<Self>, chat: &str, words: &str, auto: bool, repair: bool) -> bool { self.start_turn(chat, Extra::new(words, vec![]), auto, repair) }
    /// Whether it began. What the user wrote waits for the turn that is at it; a repair does not, or it would come later as one more
    /// message, that nobody sends up.
    pub(super) fn start_turn(self: &Arc<Self>, chat: &str, one: Extra, auto: bool, repair: bool) -> bool {
        let turn = id();
        let hand = Arc::new(Hand::default());
        let ready = self.change(|s| {
            // What Bruh starts because a job ended never waits among what the user wrote, and is told once: if it cannot start
            // now, the job is still unheard and is looked at again.
            let notice = noticed(&one.id).map(str::to_owned);
            if let Some(job) = &notice { if s.live.contains_key(chat) || s.chat(chat).is_none() || !s.heard_job(job) { return false; } }
            let thread_review = one.id.starts_with(threads::REVIEW_ID);
            if thread_review && (s.live.contains_key(chat) || s.queue.get(chat).is_some_and(|q| !q.is_empty())) { return false; }
            let back = one.id.starts_with(wait::BACK_ID);
            if back && !s.chat(chat).is_some_and(|c| c.awaits.iter().any(|a| one.threads.iter().any(|t| t.id == a.id))) { return false; }
            if back && (s.live.contains_key(chat) || s.queue.get(chat).is_some_and(|q| !q.is_empty())) { return false; }
            // It may have waited its turn in the queue, that knows nothing of who wrote it.
            let auto = auto || one.threads.iter().any(|t| matches!(t.role, Role::From | Role::Back));
            if s.live.contains_key(chat) { if !repair { s.queue.entry(chat.into()).or_default().push(one); } return false; }
            s.arm(chat, &one.threads);
            let Some(c) = s.chat_mut(chat) else { return false };
            if back { c.awaits.retain(|a| !one.threads.iter().any(|t| t.id == a.id)); }
            if c.title.is_empty() {
                c.title = if !one.text.is_empty() { title(&one.text) } else { crate::social::short_title(&one.posts) };
            }
            c.items.push(Item { threads: one.threads, id: if notice.is_some() || thread_review || back { self::id() } else { one.id }, auto, files: one.files, posts: one.posts, source: one.source, ..Item::mine(&one.text) });
            (c.updated, c.news) = (now(), false);
            let mut live = Live { turn: turn.clone(), started: now(), draft: String::new(), steps: vec![], sketches: vec![], found: vec![], phase: t!("Preparando…").into(), hand: hand.clone(), folder: PathBuf::new(), writes: !c.access.looks() && c.aside.is_none(), writable: false, edits: false, engine: c.engine.clone(), repair, mixed: false, met: false, compacting: false, summed: None, trying: String::new(), flown: Default::default() };
            // Told by the user, it is another turn; gone on with, it remembers how many times it was cut.
            if let Some(c) = s.cuts.remove(chat).filter(|_| auto) { (live.flown.tries, live.flown.by) = (c.tries, c.by()); }
            s.crew.asked_again(chat, auto.then_some(turn.as_str()));
            s.live.insert(chat.into(), live);
            s.todos.remove(chat);
            s.handed.remove(chat);
            true
        });
        if !ready { return false; }
        self.clear_prompts(chat);
        self.unpeek(chat);
        let (desk, chat) = (self.clone(), chat.to_owned());
        std::thread::spawn(move || desk.work(&chat, &turn, hand));
        true
    }
    /// Changes the turn only while it is still the same one.
    pub(super) fn during(&self, chat: &str, turn: &str, make: impl FnOnce(&mut Live)) -> bool {
        self.change(|s| s.live.get_mut(chat).filter(|l| l.turn == turn).map(make).is_some())
    }
}
