//! A turn at work: how it starts, what it says while it goes on and how it ends.
use super::*;
use crate::clients::perplexity::here;

/// Only the appended bytes can introduce a new mark. A replacement or a steer starts over.
#[derive(Default)]
pub(crate) struct Draft { tags: bool, /** It ends in a `<` nobody knows yet what it opens. */ open: bool, tasks: bool }

impl Draft {
    pub(crate) fn scan(&mut self, text: &str, from: usize) {
        if from == 0 { *self = Self::default(); }
        // Only what may open a mark of Bruh (<reacciona>, <responde>, <automatiza>, <alma>, <memoria>, <gif>). For any other, as in a `Vec<T>`,
        // the whole draft was read again with every few letters that came, until the end of the answer.
        let (bytes, since) = (text.as_bytes(), from.saturating_sub(1));
        self.open = bytes.last() == Some(&b'<');
        self.tags = self.tags || bytes[since..].windows(2).any(|w| matches!(w, b"<r" | b"<a" | b"<g" | b"<m"));
        // A checkbox can straddle two chunks, including at a UTF-8 boundary.
        self.tasks = self.tasks || text.as_bytes()[from.saturating_sub(2)..].windows(3)
            .any(|w| matches!(w, b"[ ]" | b"[x]" | b"[X]"));
    }
    /// Whether it has to be cleaned before it is shown.
    pub(crate) fn marked(&self) -> bool { self.tags || self.open }
    pub(crate) fn append(to: &mut String, text: &str, from: usize) {
        if from != to.len() { to.clear(); }
        to.push_str(&text[to.len()..]);
    }
}

fn sized(engine: &Engine) -> String { format!("{}/{}", engine.client.name(), engine.model) }

/// How long to wait before asking again after a failure that passes by itself: the same as the agents.
const FALLS: [u64; 3] = [2, 20, 90];
/// Which try it is, for who looks at it. Not every client says how many there will be.
fn trying(client: Client, n: u64, of: u64) -> String {
    let name = client.name();
    if n > 0 && of > 0 { tf!("{name} no responde. Reintento {n} de {of}…", name = name, n = n, of = of) } else { tf!("{name} no responde. Reintentando…", name = name) }
}

impl Desk {
    /// Waits before the turn is asked again, saying which try it is. False when the user stops it meanwhile.
    fn hold_on(&self, id: &str, turn: &str, client: Client, falls: usize, hand: &Hand) -> bool {
        // What it had thought goes: it will think again, and nothing else had been done.
        self.during(id, turn, |l| { l.trying = trying(client, falls as u64 + 1, FALLS.len() as u64); l.steps.clear(); l.draft.clear(); });
        let until = std::time::Instant::now() + std::time::Duration::from_secs(FALLS[falls]);
        while std::time::Instant::now() < until && !hand.stopped() { std::thread::sleep(std::time::Duration::from_millis(100)); }
        // The number stays until its client answers: it is still that try.
        !hand.stopped()
    }
    pub fn stop(self: &Arc<Self>, chat: &str) {
        // In a group the ones at work are its agents.
        for who in self.read(|s| s.crew.at(chat).filter(|_| s.chat(chat).is_some_and(|c| c.band.is_some())).map(|r| r.0.clone()).collect::<Vec<_>>()) { self.cancel_agent(&who); }
        let (hand, quick_hands) = self.change(|s| {
            let behind = s.queue.remove(chat).unwrap_or_default();
            s.give_back(chat, behind);
            s.cut_in.remove(chat);
            let quick_hands: Vec<Arc<Hand>> = s.quick.remove(chat).unwrap_or_default().into_iter().map(|q| q.hand).collect();
            if let Some(g) = s.chat_mut(chat).and_then(|c| c.goal.as_mut()) { if g.state == goal::State::Active { g.state = goal::State::Paused; g.note = t!("Lo detuviste.").into(); } }
            (s.live.get(chat).map(|l| l.hand.clone()), quick_hands)
        });
        for qh in quick_hands { qh.stop(); }
        if let Some(hand) = hand { hand.stop(); }
    }

    /// Stops what is at work to go on at once with the last thing left waiting. What else waits stays, and so do its goal and
    /// its alarms: the task is not given up, it is told something that cannot wait for its end. Nothing if that turn is over.
    pub fn cut_in(&self, chat: &str, turn: &str) {
        let hand = self.change(|s| {
            let hand = s.live.get(chat).filter(|l| l.turn == turn)?.hand.clone();
            let queue = s.queue.get_mut(chat)?;
            let last = queue.pop()?;
            queue.insert(0, last);
            s.cut_in.insert(chat.into());
            Some(hand)
        });
        if let Some(hand) = hand { hand.stop(); }
    }

    /// Where it works, making its copy when it asked for one.
    pub(super) fn place(&self, chat: &Chat) -> Done<PathBuf> {
        if let Some(copy) = &chat.copy {
            if Path::new(&copy.path).is_dir() { self.rouse(&chat.id, copy); return Ok(copy.path.clone().into()); }
            return Err(t!("La copia donde trabajaba esta conversación ya no está.").into());
        }
        let Some(project) = &chat.project else {
            let own = self.home.join("trabajo").join(&chat.id);
            std::fs::create_dir_all(&own).map_err(|e| e.to_string())?;
            return Ok(own);
        };
        if !Path::new(project).is_dir() { return Err(tf!("No encuentro la carpeta «{project}».", project = project)); }
        if !chat.apart || chat.access.looks() { return Ok(project.into()); }
        if worktree::answer("can", &json!({"folder": project}))? != true { return Ok(project.into()); }
        let made = worktree::answer("create", &json!({"folder": project, "name": chat.title, "prefix": self.read(|s| s.prefs.git.prefix.clone()), "carry": chat.base.is_empty(), "fresh": self.read(|s| s.prefs.git.fresh), "base": chat.base, "home": std::env::var("BRUH_NATIVE_COPIES").unwrap_or_default()}))?;
        let copy: Copy = serde_json::from_value(made).map_err(|e| e.to_string())?;
        let path = copy.path.clone().into();
        let (root, at) = (crate::git::root(Path::new(project)).unwrap_or_else(|_| project.into()), PathBuf::from(&copy.root));
        self.edit(&chat.id, |c| c.copy = Some(copy));
        let foreign = chat.base.starts_with(crate::git::PULLS);
        if let Some(live) = self.read(|s| s.live.get(&chat.id).map(|l| (l.turn.clone(), l.hand.clone()))) {
            self.during(&chat.id, &live.0, |l| l.phase = t!("Preparando la copia…").into());
            if let Some(why) = if foreign { Some("La copia trae el código de una pull request: Bruh no ejecutó su preparación, porque esos scripts pueden ser de otra persona. Léelos antes de ejecutar nada de ella.".into()) } else { self.prepare(&chat.id, &root, &at, &live.1, chat.access == Access::Full) } { self.change(|s| { s.unready.insert(chat.id.clone(), why); }); }
            // What the script wrote is not work of the conversation.
            if let Ok(now) = worktree::tree(&at) { self.edit(&chat.id, |c| if let Some(c) = &mut c.copy { c.from = now; }); }
            self.during(&chat.id, &live.0, |l| l.phase.clear());
        }
        Ok(path)
    }
    pub(super) fn album(&self, folder: &Path) -> Option<Album> { Album::open(&self.home, folder).ok() }

    pub(super) fn work(self: &Arc<Self>, id: &str, turn: &str, hand: Arc<Hand>) {
        // Its copy has the marks of a union in it: they are gone in a moment, and until then nothing is written there.
        while !hand.stopped() && self.read(|s| s.joining.contains(id)) { std::thread::sleep(std::time::Duration::from_millis(50)); }
        let Some(chat) = self.read(|s| s.chat(id).cloned()) else { return };
        // It may ask for a folder, though it began with none.
        let chat = self.settle(&chat).unwrap_or(chat);
        let felt = self.change(|s| s.chat_mut(id).and_then(|c| reply::news(&mut c.items)));
        let (asked, files, posts, source) = chat.items.last().map(|i| (i.text.clone(), i.files.clone(), i.posts.clone(), i.source.clone())).unwrap_or_default();
        // What another turn left owed goes with this one: its words, its files and what they allow.
        let owed = owed(&chat);
        let files: Vec<String> = owed.iter().flat_map(|l| l.files()).chain(files).collect();
        let links = wait::fresh(&chat);
        let wish = owed.as_ref().map_or_else(|| asked.clone(), |l| format!("{}\n\n{asked}", l.words()));
        // What it goes on with is what the user asked before it had to wait.
        let wish = if links.iter().any(|t| t.role == Role::Back) { chat.items.iter().rev().find(|i| i.mine && !i.auto).map_or(wish.clone(), |i| format!("{}\n\n{wish}", i.text)) } else { wish };
        let app = self.named_apps.lock().unwrap().remove(&(id.to_owned(), asked.clone()));
        let brief = self.briefed(id, &asked);
        let chat = self.elbow_room(&chat, &asked, &wish);
        let folder = match self.place(&chat) { Ok(f) => f, Err(why) => return self.finish(id, turn, chat.engine.client, End { text: why, ..End::default() }, None, false, String::new()) };
        let Some(chat) = self.read(|s| s.chat(id).cloned()) else { return };
        let look = self.change(|s| s.only_look.remove(id));
        self.during(id, turn, |l| l.flown.look = look);
        let access = if look { Access::Read } else { chat.access };
        // A turn with a connector neither plans nor edits its folder: it asks before it changes something.
        let access = if source.is_some() && access == Access::Plan { Access::Auto } else { access };
        let skill_named = !self.named_skills(id, &asked).is_empty();
        // A question beside another only counts as one that writes when it is asked to: if not, what the other changes would no longer be known as its own.
        let writes = !access.looks() && (chat.aside.is_none() || skill_named || intent::edits(&asked, false));
        // It may change its folder when the message asks for it, or follows one that did.
        let changes = skill_named || intent::edits(&wish, chat.aside.is_none() && self.edited.lock().unwrap().contains(&folder));
        let writable = writes && source.is_none() && (access == Access::Full || asked.starts_with(threads::REVIEW_HEAD) || changes);
        if writable { self.edited.lock().unwrap().insert(folder.clone()); }
        let album = writes.then(|| self.album(&folder)).flatten();
        let before = album.as_ref().and_then(|a| a.before(&|| hand.stopped()).ok());
        self.during(id, turn, |l| l.flown.before = before.clone());
        let mixed = self.change(|s| {
            let mixed = writes && s.live.iter().any(|(other, l)| other != id && l.writes && l.folder == folder);
            if mixed { for l in s.live.values_mut().filter(|l| l.folder == folder) { l.phase.clear(); l.mixed = true; } }
            if let Some(l) = s.live.get_mut(id).filter(|l| l.turn == turn) { (l.folder, l.writes, l.writable, l.edits) = (folder.clone(), writes, writable, writable && changes); l.phase.clear(); }
            if writes { s.meet(id, &folder); }
            mixed
        });
        let pass = self.door.lock().unwrap().as_ref().and_then(|d| d.pass_again(id).ok());
        let voice = self.change(|s| s.said.remove(id));
        // «/claude …» answers this one message with that client.
        let (named, asked) = command(&asked);
        let mut skills = self.named_skills(id, asked);
        if skills.is_empty() { skills = owed.as_ref().and_then(|l| l.said().map(|i| self.named_skills(id, &i.text)).find(|s| !s.is_empty())).unwrap_or_default(); }
        self.connections.refresh(false);
        let claude = self.connections.claude_ready();
        let mut engine = match named {
            Some(client) if client != chat.engine.client || chat.engine.automatic() => crate::auto::generation(client, &self.accounts.lock().unwrap().lists),
            _ => self.expected(&chat.engine),
        };
        // It goes on with who was at it, whoever Bruh would take now.
        if named.is_none() && chat.engine.automatic() { if let Some((by, model)) = self.read(|s| s.live.get(id).and_then(|l| l.flown.by.clone())) { engine = Engine::new(by, &model, &crate::auto::generation(by, &Default::default()).effort); } }
        // Only the Claude account has that connector, so Claude answers what nobody chose a model for.
        if named.is_none() && chat.engine.automatic() && source.as_ref().is_some_and(|c| c.claude_only()) && self.usable(Client::Claude) { engine = crate::auto::relief(); }
        // Spoken, the first words matter more than the deepest thought.
        if voice.is_some() && named.is_none() && source.is_none() && chat.engine.automatic() { engine = self.voice_engine(id); }
        // What a connector reads is not mixed with a session that goes on.
        let session_of = |client: Client| chat.sessions.iter().find(|s| source.is_none() && s.client == client && s.account == self.account_now(client) && s.folder == folder.to_string_lossy() && chat.items.iter().any(|i| i.id == s.last)).cloned();
        let mut session = session_of(engine.client);
        self.during(id, turn, |l| l.engine = engine.clone());
        // A long request with several parts, that nobody chose a model for, is shared out and checked.
        let began = now();
        let shared = named.is_none() && chat.engine.automatic() && source.is_none() && links.is_empty() && skills.is_empty() && owed.is_none() && chat.aside.is_none() && !access.looks()
            && chat.items.last().is_some_and(|i| i.mine && !i.auto) && intent::needs_plan(asked) && self.leads();
        // Several work in one that is shared out: what was written before waits for all of them to end.
        if shared { hand.missed(); self.change(|s| if let Some(early) = s.adding.remove(id) { s.queue.entry(id.into()).or_default().splice(0..0, early); }); }
        let organized = shared.then(|| {
            if writes { self.edited.lock().unwrap().insert(folder.clone()); }
            self.organize(&organize::Request { chat: &chat, turn, hand: &hand, asked, files: &files, folder: &folder, access })
        });
        if let Some((by, _)) = &organized { engine.client = *by; }
        // Told once, also when another client takes the turn over.
        let running = if organized.is_none() && pass.is_some() && clients::tooled(engine.client, chat.project.is_some(), writable) { self.job_news(id) } else { None };
        // What is owed already says it. What Bruh had asked himself is only said again, and has to know that it is not new.
        let cut = chat.items.iter().rev().nth(1).filter(|i| i.cut && owed.is_none()).map(|_| crate::relay::CUT.to_owned());
        let (reports, reported) = if organized.is_none() && source.is_none() { self.thread_news(id) } else { Default::default() };
        let unready = self.change(|s| s.unready.remove(id));
        let renamed = self.new_branch(id);
        let stayed = self.left_behind(id);
        let mut switched = false;
        // What it is told when it goes on in its own session after waiting for the ones it put to work.
        let mut follow: Option<String> = None;
        let mut falls = 0;
        let end = if let Some((_, end)) = organized { end } else { loop {
            // Only Claude and Codex ask before they change something.
            // Perplexity is another company's cloud: it is told nothing of the user, and has none of the tools that would.
            let out = engine.client == Client::Perplexity;
            let cloud = self.connections.perplexity_line().filter(|_| out);
            let here = out && cfg!(unix) && access == Access::Full && writable && chat.automation.is_none() && cloud.as_ref().is_some_and(|l| l.program().is_some());
            let lent = here.then(|| self.door.lock().unwrap().as_ref().and_then(|d| d.pass_out(id).ok())).flatten();
            // One that began in its cloud has never seen this computer: it begins again, with what was said as text.
            if out && session.as_ref().is_some_and(|s| here::is(&s.id) != here) { session = None; }
            let tooled = !out && clients::tooled(engine.client, chat.project.is_some(), writable);
            let helps = matches!(engine.client, Client::Claude | Client::Codex);
            let own = source.as_ref().and_then(|c| c.own(engine.client, &claude));
            // The model answers also with a connector it lacks: it asks for it with use_connector.
            let borrows = own.is_none() && tooled && pass.is_some();
            let way = source.as_ref().map(|c| connectors::orders(&c.name, access.looks() || !borrows && !helps, access == Access::Full, borrows));
            let app = app.as_ref().map(|path| format!("Aplicación mencionada: {path}"));
            let science = (pass.is_some() && tooled).then(|| self.read(|s| s.prefs.science.clone())).filter(|s| s.fits(asked) || s.on && files.iter().any(|f| files::document(f))).map(|s| s.hint());
            let git_hint = if writable && chat.project.is_some() { self.read(|s| s.prefs.git.hint(id)) } else { None };
            let linked = (!links.is_empty() || !chat.awaits.is_empty()).then(|| self.links_told(id, &links, pass.is_some() && tooled));
            let pending = Some(self.read(|s| s.pace_told(id))).filter(|p| !p.is_empty());
            let swarm_hint = self.read(|s| {
                let sw = s.chat(id)?.swarm.as_ref().filter(|sw| sw.active)?;
                let (running, queued, _, _) = s.crew.helpers.counts(id);
                let (open, claimed, done) = s.pace.queue_counts(&crate::pace::list_of(id));
                Some(sw.hint(running, queued, open, claimed, done))
            });
            let way = [git_hint, linked, cut.clone(), self.beside(&chat), self.born_told(&chat), way, app, running.clone(), reported.clone(), renamed.clone(), stayed.clone(), unready.clone(), science, pending, swarm_hint, brief.clone()].into_iter().flatten().collect::<Vec<_>>().join("\n");
            // What is known of the user goes in every conversation. A session that goes on only hears what is new.
            let known = if out { None } else { self.known(session.as_ref().map(|s| chat.items.iter().find(|i| i.id == s.last).map_or(0.0, |i| i.created - i.seconds)), pass.is_some() && tooled, asked) };
            let way = Some(way).filter(|w| !w.is_empty()).into_iter().chain(known).reduce(|a, b| a + "\n\n" + &b);
            let apps = reach(&chat, engine.client, own, &claude, &self.connections.codex_ready(), asked);
            let team = pass.as_ref().filter(|_| source.is_none() && tooled).and_then(|_| [self.team_hint(engine.client), self.mates_hint(None)].into_iter().flatten().reduce(|a, b| format!("{a}\n\n{b}")));
            let skills_hint = (pass.is_some() && tooled).then(|| craft::hint(&self.installed_skills_for(id)));
            let connectors_hint = (pass.is_some() && tooled).then(|| connectors::hint(&self.connections.connectors(), access == Access::Full));
            // Another client that takes the turn over has not read what was added to it.
            let added = self.read(|s| s.chat(id).map(|c| c.items.iter().skip(chat.items.len()).filter(|i| i.steered).cloned().collect::<Vec<_>>())).unwrap_or_default();
            let all_posts: Vec<crate::social::Post> = posts.iter().cloned().chain(added.iter().flat_map(|i| i.posts.clone())).collect();
            let base_asked = added.iter().fold(asked.to_owned(), |all, i| if i.text.is_empty() { all } else if all.is_empty() { i.text.clone() } else { format!("{all}\n\n{}", i.text) });
            let post_block = crate::social::prompt_block(&all_posts);
            let asked_full = match (post_block.is_empty(), base_asked.trim().is_empty()) {
                (true, _) => base_asked,
                (false, true) => post_block,
                (false, false) => format!("{post_block}\n\n{base_asked}"),
            };
            let asked = &asked_full;
            let files: Vec<String> = files.iter().cloned().chain(added.into_iter().flat_map(|i| i.files)).collect();
            let way = if here { Some(self.house(session.is_none(), lent.as_ref(), way)) } else { way };
            let rules = if crate::charter::takes(engine.client) { crate::charter::talk(engine.client, pass.is_some() && tooled) } else { String::new() };
            let mut ask = Ask {
                engine: engine.clone(), rules: rules.clone(), prompt: if let Some(words) = &follow { words.clone() } else { let text = told(&chat, asked, session.as_ref().map(|s| s.last.as_str()), pass.is_some() && tooled || lent.is_some(), writable, &skills.iter().filter(|s| s.scope == "external" || engine.client != Client::Codex).collect::<Vec<_>>(), way.as_deref(), team, felt.as_deref(), skills_hint.as_deref(), connectors_hint.as_deref(), here || !rules.is_empty()); match &voice { Some(_) if here => format!("{SPOKEN}\n\n{text}"), Some(known) => format!("{SPOKEN}\n\n{known}\n\n{text}"), None => text } }, skills: skills.clone(), folder: folder.clone(), access, writable, apps: Some(apps),
                kept: self.kept.lock().unwrap().clone(), home: self.home.clone(), shut: self.shut(),
                resume: session.as_ref().map(|s| s.id.clone()), fork: session.as_ref().is_some_and(|s| s.fork), compact: false, peek: false, fast: false, alone: false, draws: false, door: pass.as_ref().map(|p| p.path.clone()), files: if follow.is_some() { vec![] } else { files.clone() }, raw: None, here, program: self.programs.get(&engine.client).cloned(), keep: source.is_none() && chat.automation.is_none(), sums: self.read(|s| s.prefs.sums()),
                window: self.holds(&chat, session.is_some(), &engine),
                tries: Some({
                    let (desk, id, turn, client) = (Arc::downgrade(self), id.to_owned(), turn.to_owned(), engine.client);
                    Arc::new(move |now| if let Some(desk) = desk.upgrade() { desk.during(&id, &turn, |l| l.trying = now.map(|(n, of)| trying(client, n, of)).unwrap_or_default()); })
                }),
            };
            let mut held = None;
            if out {
                // In its cloud, only the words of this conversation go there, with none of the orders of the house.
                if !here { ask.prompt = brief::plain(&chat, asked, session.as_ref().map(|s| s.last.as_str())); }
                ask.program = cloud.as_ref().and_then(|l| l.program());
                ask.engine = crate::catalog::sent(&Engine { effort: self.offered(&engine), ..engine.clone() });
                // Its session keeps the model it began with.
                ask.fork |= session.is_some() && chat.items.iter().rev().find(|i| i.client == Some(Client::Perplexity)).is_some_and(|i| i.model != ask.engine.model);
                if let (true, Some(program)) = (here, &ask.program) {
                    match here::hold(program, &folder, &hand, &connectors::open, &|| { self.during(id, turn, |l| l.phase = t!("Acepta en el navegador que Perplexity trabaje en este equipo…").into()); }) {
                        Ok(line) => held = Some(line),
                        Err(why) => break End { text: why, model: ask.engine.model.clone(), stopped: hand.stopped(), missed: hand.missed(), ..End::default() },
                    }
                }
                self.during(id, turn, |l| l.phase = if here { t!("Perplexity trabaja en este equipo…") } else { t!("Perplexity trabaja en su nube…") }.into());
            }
            let account = self.account_now(engine.client);
            self.during(id, turn, |l| l.flown.account = account);
            let mut draft = Draft::default();
            let end = if engine.client == Client::Perplexity && ask.program.is_none() { self.researched(id, turn, &ask.engine, &ask.prompt, &files, session.as_ref().map(|s| s.id.as_str()), access, &hand) } else { clients::chat(&ask, &hand, &mut |heard| self.hear(id, turn, engine.client, heard), &mut |text, from| {
                draft.scan(text, from);
                if draft.tasks {
                    let list = crate::todo::parse(text);
                    if !list.is_empty() { self.listed(id, turn, list); }
                }
                if draft.marked() || self.read(|s| s.chat(id).is_some_and(|c| c.access == Access::Plan)) {
                    let clean = self.unmark(id, engine.client, text);
                    self.during(id, turn, |l| l.draft = clean);
                } else {
                    self.during(id, turn, |l| Draft::append(&mut l.draft, text, from));
                }
            }) };
            drop((held, lent));
            let mut end = end;
            // It cannot start or change anything of the user from there, and they have to know why.
            if out && !here && end.ok && source.is_none() && chat.automation.is_none() && (brief::web(asked) || chat.project.is_some()) && intent::edits(asked, false) {
                end.text += &format!("\n\n{}", if cfg!(unix) && cloud.as_ref().is_some_and(|l| l.program().is_some()) { t!("Perplexity lo hizo en su nube, no en este equipo. Para que instale, arranque y cambie cosas aquí, elige «Acceso total» y vuelve a pedirlo.") } else { t!("Perplexity lo hizo en su nube, no en este equipo. Para trabajar aquí, elige otro modelo.") });
            }
            if !end.files.is_empty() { self.hand_over(id, end.files.clone()); }
            if let Some(line) = &cloud { line.spent(); }
            // The session it remembered is gone: it starts another, with what was said as text.
            if end.lost && session.is_some() && !hand.stopped() { (session, follow) = (None, None); hand.again(end.missed); continue; }
            // The service was busy or the net fell before it did anything: it is asked the same again, a little later each time.
            if end.fleeting && falls < FALLS.len() && !hand.stopped() {
                self.count(engine.client, &end, false);
                hand.again(std::mem::take(&mut end.missed));
                if !self.hold_on(id, turn, engine.client, falls, &hand) { break End { stopped: true, model: end.model, missed: hand.missed(), ..End::default() }; }
                falls += 1;
                continue;
            }
            if let Some(back) = end.quota { self.accounts.lock().unwrap().out.insert(engine.client, back.unwrap_or_else(|| now() + 3_600.0)); }
            // Another account of the same client goes before another client. What was already done is told to it, as when the user
            // changes the model himself, so this turn ends here.
            if let Some(back) = end.quota { if !hand.stopped() && self.next_account(engine.client, back.unwrap_or_else(|| now() + 3_600.0)) { switched = true; break end; } }
            // ChatGPT ran out half way through a turn nobody chose it for: Claude takes it over.
            if named.is_none() && chat.engine.automatic() && engine.client == Client::Codex && !end.ok && end.quota.is_some() && self.usable(Client::Claude) && !hand.stopped() {
                if let Some(c) = source.as_ref().filter(|c| !claude.is_empty() && !c.is_own() && c.in_claude(&claude).is_none()) {
                    let mut end = end;
                    end.text += &tf!(" Claude tampoco tiene conectado {}. Puedes conectarlo en claude.ai → Ajustes → Conectores.", c.name);
                    break end;
                }
                engine = crate::auto::relief();
                (session, follow) = (session_of(engine.client), None);
                let phase = source.as_ref().map_or_else(|| t!("Claude Fable · ChatGPT sin cupo").to_owned(), |c| tf!("Claude Fable · consultando {}", c.name));
                self.during(id, turn, |l| { l.phase = phase; l.draft.clear(); l.engine = engine.clone(); });
                hand.again(end.missed);
                continue;
            }
            // It closed its answer with others still at work for it. They are not stopped: it waits for them, however long they
            // take, and goes on in the same session with what they found.
            if end.ok && end.proposal.is_empty() && source.is_none() && !hand.stopped() && clients::resumes(engine.client) && end.session.is_some() && (self.owes_crew(id) || self.owes_asked(turn)) {
                let mut end = end;
                self.count(engine.client, &end, true);
                hand.again(std::mem::take(&mut end.missed));
                self.change(|s| {
                    let Some(live) = s.live.get_mut(id).filter(|l| l.turn == turn) else { return };
                    live.phase = t!("Espera a sus agentes…").into();
                    let said = part(&mut live.steps, &mut live.draft, engine.client, &end.model);
                    if let Some(c) = s.chat_mut(id) {
                        c.items.extend(said.map(|mut p| { p.text = crate::figures::filled(&self.home, &p.text, true); if c.goal.is_some() { p.text = goal::clean(&p.text); } p }));
                        c.updated = now();
                    }
                });
                match if self.owes_asked(turn) { self.await_asked(id, turn) } else { self.await_crew(id, turn, &hand) } {
                    Some(words) => {
                        self.during(id, turn, |l| l.phase.clear());
                        session = end.session.take().map(|id| Session { client: engine.client, id, last: String::new(), folder: folder.to_string_lossy().into(), fork: false, account: self.account_now(engine.client) });
                        follow = Some(words);
                        continue;
                    }
                    // What it had said is already in the conversation.
                    None => break End { stopped: true, model: end.model, ..End::default() },
                }
            }
            break end;
        } };
        drop(pass);
        if end.ok { self.heard_threads(&reports); }
        for said in self.read(|s| s.chat(id).map(|c| c.items.iter().skip(chat.items.len()).filter(|i| i.steered).map(|i| i.text.clone()).collect::<Vec<_>>())).unwrap_or_default().iter().map(String::as_str).chain([asked]) { self.retain(said, began); }
        let changes = album.zip(before).and_then(|(album, before)| {
            let after = album.take().ok()?;
            let mut files = album.between(&before, &after).ok()?;
            files.extend(album.grown());
            // Also when the other began and ended while this one worked.
            let shared = mixed || self.read(|s| s.live.get(id).is_some_and(|l| l.mixed) || s.live.iter().any(|(o, l)| o != id && l.writes && l.folder == folder));
            let made = self.own(id, &folder, &files, &end.text);
            (!files.is_empty()).then(|| Changes { folder: folder.to_string_lossy().into(), before, after, files, mixed: shared, made, ..Changes::default() })
        });
        let halted = end.halted();
        self.finish(id, turn, engine.client, end, changes, true, folder.to_string_lossy().into());
        // Another model was chosen while this one worked, for what came next: this is what comes next.
        if halted && switched { self.carry_with(id, true); }
        else if halted && self.read(|s| s.chat(id).is_some_and(|c| c.engine != chat.engine)) { self.carry_on(id); }
    }
    /// What Perplexity is told to work here: how to use the tools each time, as their file ends with each turn, and the rest once.
    fn house(&self, first: bool, lent: Option<&Pass>, way: Option<String>) -> String {
        let tools = lent.map(|p| here::hint(&std::env::current_exe().unwrap_or_default(), &p.path));
        let rules = if first { vec![crate::charter::WORK, files::HINT, crate::ui::HINT] } else { vec![] };
        rules.into_iter().map(str::to_owned).chain(tools).chain(way).collect::<Vec<_>>().join("\n\n")
    }
    pub(super) fn hear(&self, id: &str, turn: &str, client: Client, heard: Heard) {
        match heard {
            Heard::Draft(text) => {
                let list = crate::todo::parse(&text);
                if !list.is_empty() { self.listed(id, turn, list); }
                let text = self.unmark(id, client, &text);
                self.during(id, turn, |l| l.draft = text);
            }
            Heard::Todos(list) => self.listed(id, turn, list),
            Heard::Step(mut step) => { if step.kind == Kind::Note { step.title = self.unmark(id, client, &step.title); step.detail = self.unmark(id, client, &step.detail); } self.during(id, turn, |l| step.join(&mut l.steps)); }
            Heard::Asks(mut item) => {
                item.chat = id.into();
                let title = item.title.clone();
                self.change(|s| s.approvals.push(item));
                self.say(id, &title);
            }
            Heard::Withdrawn(ask) => self.change(|s| s.approvals.retain(|a| a.id != ask)),
            // Some tell it with every piece, nearly always the same.
            Heard::Context(c) if self.read(|s| s.chat(id).is_some_and(|chat| {
                let old = chat.context.unwrap_or_default();
                chat.context.is_some() && (c.window == 0 || c.window == old.window) && (c.used == 0 || c.used == old.used) && chat.makeup.as_ref().is_none_or(|m| m.client == client)
            })) => {}
            Heard::Summed(before, after) => {
                // Who does not say it is known by the last it counted.
                let counted = self.read(|s| s.chat(id).and_then(|c| c.context)).unwrap_or_default().clamped_used();
                self.during(id, turn, |l| l.summed = Some((if before > 0 { before } else { counted }, after)));
            }
            Heard::Context(c) => {
                if c.window > 0 && let Some(engine) = self.read(|s| s.live.get(id).map(|l| l.engine.clone())).filter(|e| e.client == client) { self.measured(&engine, c.window); }
                if c.used > 0 { self.during(id, turn, |l| if let Some((_, after @ 0)) = &mut l.summed { *after = c.used; }); }
                self.tally(id, |chat| {
                let old = chat.context.unwrap_or_default();
                let window = if c.window > 0 { c.window } else { old.window };
                let used = if c.used > 0 { c.used } else { old.used };
                chat.context = Some(Head { used, window });
                // What another client counted is not of this one.
                if chat.makeup.as_ref().is_some_and(|m| m.client != client) { chat.makeup = None; }
                });
            }
            Heard::Makeup(all) => self.tally(id, |chat| chat.makeup = Some(all)),
            Heard::Again(_) => {}
            Heard::Cached(hour) => self.tally(id, |chat| chat.warm = hour.then(now)),
            Heard::Compacting(on) => {
                self.during(id, turn, |l| {
                    l.compacting = on;
                    if on { l.phase = t!("Compactando el contexto…").into(); }
                    else if l.phase == t!("Compactando el contexto…") { l.phase.clear(); }
                });
            }
            Heard::Plan(plan) => self.change(|s| { s.plans.insert(client, plan); }),
            Heard::Sketch(sketch, over) => { self.during(id, turn, |l| l.sketched(sketch, over)); }
            Heard::Opened(session) => { self.during(id, turn, |l| l.flown.session = Some(session)); }
            Heard::Took(added) => {
                let mut stop_quick = vec![];
                self.change(|s| {
                    if let Some(job) = noticed(&added) { s.heard_job(job); return; }
                    let Some(live) = s.live.get_mut(id).filter(|l| l.turn == turn) else { return };
                    let part = part(&mut live.steps, &mut live.draft, client, &live.engine.model).map(|mut p| { p.text = crate::figures::filled(&self.home, &p.text, true); p });
                    let Some(one) = s.read_one(id, &added) else { return };
                    if let Some(all) = s.quick.get_mut(id) {
                        let mut kept = Vec::with_capacity(all.len());
                        for q in all.drain(..) {
                            if q.extra_id == added && matches!(q.kind, crate::quick::QuickKind::Ack | crate::quick::QuickKind::Forwarded) {
                                stop_quick.push(q.hand);
                            } else {
                                kept.push(q);
                            }
                        }
                        if kept.is_empty() { s.quick.remove(id); } else { *all = kept; }
                    }
                    s.arm(id, &one.threads);
                    if let Some(c) = s.chat_mut(id) { c.items.extend(part); c.items.push(steered(one)); c.updated = now(); }
                });
                for qh in stop_quick { qh.stop(); }
            }
        }
    }
    /// Whether what fills the head of this conversation is being counted now.
    pub fn peeking(&self, chat: &str) -> bool { self.peeks.lock().unwrap().get(chat).is_some_and(|p| p.1.is_some()) }
    /// A turn begins: its own client counts, and two programs are never in the same session.
    pub(super) fn unpeek(&self, chat: &str) { if let Some((_, Some(hand))) = self.peeks.lock().unwrap().remove(chat) { hand.stop(); } }
    /// What fills the head is only heard while a turn lasts. One from before that, or that was cut, is counted by opening its
    /// session without a word: it spends nothing and leaves it as it was. Once for each count, so it can be called on every draw.
    pub fn peek_head(self: &Arc<Self>, chat: &Chat) {
        let used = chat.context.unwrap_or_default().clamped_used();
        if used == 0 || !crate::makeup::of(chat).is_empty() { return; }
        let Some(by) = chat.items.iter().rev().find_map(|i| i.client).filter(|c| matches!(c, Client::Claude | Client::Codex | Client::Grok)) else { return };
        let Some(session) = chat.sessions.iter().find(|s| s.client == by && !s.fork && chat.items.iter().any(|i| i.id == s.last)).cloned() else { return };
        if self.read(|s| s.live.contains_key(&chat.id)) { return; }
        let hand = Arc::new(Hand::default());
        {
            let mut all = self.peeks.lock().unwrap();
            if all.get(&chat.id).is_some_and(|p| p.0 == used) { return; }
            all.insert(chat.id.clone(), (used, Some(hand.clone())));
        }
        let (desk, chat) = (self.clone(), chat.clone());
        std::thread::spawn(move || {
            // One that says nothing is not waited for.
            let late = Arc::downgrade(&hand);
            std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(30)); if let Some(hand) = late.upgrade() { hand.stop(); } });
            let (claude, sums) = (desk.connections.claude_ready(), desk.read(|s| s.prefs.sums()));
            let pass = desk.pass(&chat.id).filter(|_| clients::tooled(by, chat.project.is_some(), false));
            // Its head is as big as its model makes it. The others keep theirs with the session.
            let model = if by != Client::Claude { String::new() } else if chat.engine.client == by { chat.engine.model.clone() } else { chat.items.iter().rev().find(|i| i.client == Some(by)).map(|i| i.model.clone()).unwrap_or_default() };
            let ask = Ask { engine: Engine::new(by, &model, ""), folder: session.folder.clone().into(), access: chat.access, resume: Some(session.id.clone()), peek: true, sums, program: desk.programs.get(&by).cloned(),
                door: pass.as_ref().map(|p| p.path.clone()), apps: Some(reach(&chat, by, None, &claude, &desk.connections.codex_ready(), "")), ..desk.blank() };
            clients::run(&ask, &hand, &mut |heard| if let Heard::Makeup(mut all) = heard { desk.change(|s| {
                if hand.stopped() || s.live.contains_key(&chat.id) { return; }
                let window = chat.context.unwrap_or_default().window;
                // It only says where it sums up once it has answered: another conversation with a head as big already heard it.
                if all.limit == 0 && by == Client::Claude { all.limit = s.chats.iter().filter(|c| c.context.is_some_and(|h| h.window == window)).filter_map(|c| c.makeup.as_ref()).find(|m| m.client == by && m.limit > 0).map_or(0, |m| m.limit); }
                if let Some(c) = s.chat_mut(&chat.id) { c.makeup = Some(all); }
            }) });
            drop(pass);
            if let Some(p) = desk.peeks.lock().unwrap().get_mut(&chat.id).filter(|p| p.1.as_ref().is_some_and(|h| Arc::ptr_eq(h, &hand))) { p.1 = None; }
            desk.change(|_| {});
        });
    }
    /// What the run spent, for the panel of usage: the agents and the helpers count too.
    pub(crate) fn count(&self, by: Client, end: &End, ran: bool) {
        let mut used = end.used.clone();
        // Clients that do not count tokens still count answers.
        if used.is_empty() && end.ok && ran { used.insert(if end.model.is_empty() { by.command().into() } else { end.model.clone() }, [0; 3]); }
        if !used.is_empty() { self.bills.lock().unwrap().push((by, used)); }
    }
    /// What a run is told of the user. `since` is when the session it goes on with last spoke.
    pub(crate) fn known(&self, since: Option<f64>, tooled: bool, asked: &str) -> Option<String> { crate::recall::told(&self.facts(), since, tooled, asked) }
    pub(super) fn facts(&self) -> Vec<crate::recall::Fact> { self.kept.lock().unwrap().clone().map(|k| k.facts()).unwrap_or_default() }
    /// Keeps what the user plainly asked to remember, if the model has kept nothing by itself since `began`.
    pub(crate) fn retain(&self, asked: &str, began: f64) {
        let Some(fact) = crate::recall::wanted(asked) else { return };
        if self.facts().iter().any(|f| f.0 >= began) { return; }
        if let Some(kept) = self.kept.lock().unwrap().clone() { kept.remember(&fact); }
    }
    /// How much the head of who is going to answer holds, for it to sum up where the user chose. Only what this same client counted:
    /// another one's head is of another size. Its first message has counted nothing yet, and what the same model said of its own in
    /// another conversation is as good. Without it the client goes by its own limit during that whole turn, that may be hours long.
    pub(super) fn holds(&self, chat: &Chat, goes_on: bool, engine: &Engine) -> u64 {
        if goes_on && let Some(head) = chat.context.filter(|c| c.window > 0) { return head.window; }
        self.head_of(engine)
    }
    /// The same for who looks at it: 0 when nobody has said it.
    pub fn room_of(&self, engine: &Engine) -> u64 { self.head_of(engine) }
    /// What a conversation with that model said of its head, or whoever used it last. An agent and a helper go by it too: they work for
    /// longer than anybody.
    pub(crate) fn head_of(&self, engine: &Engine) -> u64 {
        self.read(|s| s.chats.iter().filter(|c| c.engine.client == engine.client && c.engine.model == engine.model && c.items.iter().rev().find_map(|i| i.client) == Some(engine.client))
            .filter_map(|c| Some((c.updated, c.context.filter(|h| h.window > 0)?.window))).max_by(|a, b| a.0.total_cmp(&b.0)).map(|c| c.1)
            .or_else(|| s.prefs.heads.get(&sized(engine)).copied()).unwrap_or(if engine.model.ends_with("[1m]") { 1_000_000 } else { 0 }))
    }
    /// It says it when it ends, so it is for the next one that uses that model.
    pub(crate) fn measured(&self, engine: &Engine, window: u64) {
        if window == 0 || self.read(|s| s.prefs.heads.get(&sized(engine)) == Some(&window)) { return; }
        self.quietly(|s| { s.prefs.heads.insert(sized(engine), window); s.settings = true; });
    }
    /// A request with what every run takes from Bruh: its own folder and the keys that were kept.
    pub(crate) fn blank(&self) -> Ask { Ask { kept: self.kept.lock().unwrap().clone(), home: self.home.clone(), shut: self.shut(), ..Ask::default() } }
    /// The words without the marks at their start (or at the start of a later paragraph). A reaction is seen as soon as it is written.
    pub(super) fn unmark(&self, id: &str, by: Client, text: &str) -> String {
        let (marks, rest) = reply::strip(&automate::lift(text, true).1, true);
        if !marks.emoji.is_empty() && self.read(|s| s.chat(id).and_then(|c| c.items.iter().rev().find(|i| i.mine && !i.auto)).is_some_and(|i| !i.reactions.iter().any(|r| r.by == by.name() && r.emoji == marks.emoji))) {
            self.edit(id, |c| { reply::settle(&mut c.items, &reply::Marks { cite: String::new(), ..marks.clone() }, by.name()); });
        }
        if self.read(|s| s.chat(id).is_some_and(|c| c.access == Access::Plan)) { crate::proposal::open(&rest) } else { rest }
    }
    pub(super) fn finish(self: &Arc<Self>, id: &str, turn: &str, by: Client, mut end: End, changes: Option<Changes>, ran: bool, folder: String) {
        // Bruh is leaving and took it down half way: it is not an answer, and it goes on the next time (`flight`).
        if !end.ok && self.closed.load(Ordering::SeqCst) { return; }
        let planned = automated(&mut end);
        let (marks, halt) = (lifted(&mut end), end.stopped);
        let proposal = if end.ok && ran && self.read(|s| s.chat(id).is_some_and(|c| c.access == Access::Plan)) { proposed(&mut end) } else { String::new() };
        // It said all it had to say before it read the last thing the user added.
        let before = end.ok && end.text.is_empty() && proposal.is_empty() && self.read(|s| s.chat(id).and_then(|c| c.items.last()).is_some_and(|i| i.steered));
        let text = if before { t!("Hecho.").into() } else if proposal.is_empty() { said(&end.text, end.stopped, changes.is_some()) } else { crate::proposal::joined(&end.text, &proposal) };
        let text = crate::figures::filled(&self.home, &text, true);
        // Without quota, and with no other account that took its place: it comes back by itself if the user wants that. A goal has its own way.
        let wakes = end.quota.is_some() && ran && !end.stopped && self.read(|s| s.prefs.await_quota && s.chat(id).is_some_and(|c| c.automation.is_none() && c.goal.as_ref().is_none_or(|g| g.state != goal::State::Active)) && s.live.get(id).is_some_and(|l| l.flown.account == s.prefs.account(by)));
        // Another account took its place (`next_account`), and goes on from here.
        let moved = end.quota.is_some() && !end.stopped && self.read(|s| s.prefs.lent.contains_key(&by) && s.live.get(id).is_some_and(|l| l.flown.account != s.prefs.account(by)));
        // It is said that nothing has to be written again.
        let text = if end.halted() && ran && self.read(|s| s.chat(id).is_some_and(|c| c.goal.is_none() && c.automation.is_none())) { format!("{text}\n\n{}", if moved { t!("Se acabó la cuota de esta cuenta. Sigo con la otra.") } else if wakes { t!("Sigo por mi cuenta cuando vuelva la cuota. Si no quieres esperar, elige otro modelo.") } else { t!("Elige otro modelo y sigo donde quedó, sin que repitas nada.") }) } else { text };
        let answer = Item {
            id: self::id(), created: now(), client: None, model: end.model.clone(), steps: crate::change::put_down(end.steps.clone()), changes, failed: !end.ok, halted: end.halted(), stopped: end.stopped,
            plan: !proposal.is_empty(), proposal, text, spent: end.spent(), ..Item::default()
        };
        let key = answer.id.clone();
        let wandered = if end.ok { self.wandered(id, &end.steps) } else { None };
        self.count(by, &end, ran);
        let since = self.read(|s| s.live.get(id).map_or(f64::MAX, |l| l.started));
        let linked = self.linked(&end.text, since);
        // As it was left now: the next answer may write over it.
        let left = self.read(|s| s.live.get(id).is_some_and(|l| l.turn == turn).then(|| s.handed.get(id).cloned().unwrap_or_default()));
        let copies = left.map(|handed| self.keep_versions(id, &Item { files: files::joined(handed, linked.clone()), changes: answer.changes.clone(), steps: answer.steps.clone(), text: answer.text.clone(), ..Item::default() })).unwrap_or_default();
        let (mut stop_quick, mut lost) = (vec![], vec![]);
        let kept = self.change(|s| {
            let Some(live) = s.live.get(id).filter(|l| l.turn == turn).cloned() else { return None };
            // What it asked and did not wait for can still be answered, unless he stopped it.
            s.approvals.retain(|a| a.chat != id || !halt && a.id.starts_with(question::KEY));
            // The turn is over, so the ones it put to work are too.
            lost = s.crew.helpers.copies(id);
            let active_names: Vec<String> = s.crew.helpers.of(id).iter().filter(|h| h.working()).map(|h| h.name.clone()).collect();
            let put = s.crew.helpers.dismiss(id);
            if !active_names.is_empty() {
                let list = crate::pace::list_of(id);
                let t = now();
                for name in &active_names {
                    s.pace.release_owner(&list, name, &format!("Liberado: el turno terminó antes de que «{name}» acabara"), t);
                }
            }
            let handed = s.handed.remove(id).unwrap_or_default();
            let offers = s.offers.remove(id).unwrap_or_default();
            // Cancel any in-flight quick replies so nothing races past the final answer; preserve completed read-only Q&As on `answer.quick`.
            let mut unasked: Vec<Extra> = vec![];
            let quick_notes: Vec<QuickNote> = s.quick.remove(id).unwrap_or_default().into_iter().filter_map(|q| {
                if q.pending {
                    // Nobody answered it: it is asked like any other, or goes back to the field when the user stopped everything.
                    if q.turn == turn && q.kind == crate::quick::QuickKind::Answer { unasked.push(Extra { id: q.extra_id.clone(), ..Extra::new(&q.question, vec![]) }); }
                    stop_quick.push(q.hand);
                    return None;
                }
                (q.turn == turn && q.kind == crate::quick::QuickKind::Answer && !q.answer.trim().is_empty()).then(|| q.note())
            }).collect();
            if !unasked.is_empty() { s.queue.entry(id.into()).or_default().extend(unasked); }
            let unread: Vec<Item> = if answer.halted { s.adding.remove(id).unwrap_or_default().into_iter().map(steered).collect() } else { vec![] };
            let c = s.chat_mut(id)?;
            let mut answer = answer;
            answer.files = files::joined(handed, linked);
            answer.kept = copies;
            answer.helpers = put;
            answer.offers = offers;
            answer.quick = quick_notes;
            answer.seconds = now() - live.started;
            answer.client = Some(by);
            // One that did not get to start still says which one was asked.
            if answer.model.is_empty() && live.engine.client == by { answer.model = live.engine.model.clone(); }
            answer.source = c.items.iter().rev().find(|i| i.mine && !i.steered).and_then(|i| i.source.clone());
            let private = answer.source.is_some();
            // Read before what follows is added: a message it took says that it was already at work.
            let worked = !live.steps.iter().all(|s| s.kind == Kind::Thinking) || !live.draft.is_empty() || c.items.last().is_some_and(|i| i.steered);
            let fell = |i: &Item| i.failed && !i.stopped && !i.halted;
            // Failing once says little of its session; failing twice in a row, that it may be what fails.
            let broken = end.lost || end.stale || fell(&answer) && c.items.iter().rev().find(|i| !i.mine && !i.part && !i.auto).is_some_and(|i| i.client == Some(by) && fell(i));
            // The ones already kept with a part of this answer are not told twice.
            let found = live.found.iter().filter(|f| !c.items.iter().rev().take(60).any(|i| i.steps.iter().any(|s| s.id == f.id))).cloned().collect();
            crate::crew::deep::with_found(&mut answer.steps, found);
            if c.goal.is_some() { answer.text = goal::clean(&answer.text); if answer.text.is_empty() { answer.text = "Hecho.".into(); } }
            answer.reply = reply::settle(&mut c.items, &marks, by.name());
            // What it did not get to read was for this same task: it is kept with it, owed like the rest, and not given to a
            // client that cannot answer.
            if answer.halted { c.items.extend(unread); }
            // Its client left room in the middle of the work: the line where it did says how much, now that it is known.
            let head = c.context.unwrap_or_default().clamped_used();
            let summed = end.compacted.then(|| live.summed.map_or((0, head), |(before, after)| (before, if after > 0 { after } else { head })));
            if let (Some((before, after)), Some(line)) = (summed, answer.steps.iter_mut().rev().find(|s| s.is_compacted())) { line.detail = crate::compact::told(before, after); line.title = line.detail.clone(); }
            c.items.push(answer);
            c.updated = now();
            // One that says it is back and is not would be asked without rest: never before five minutes.
            if wakes { c.wake = Some((end.quota.flatten().unwrap_or_else(|| now() + 3_600.0) + 30.0).max(now() + 300.0)); }
            if let Some(path) = wandered { let no = c.space.take().map(|s| s.no).unwrap_or_default(); c.space = Some(Space { path, item: key.clone(), how: Found::Offer, fresh: false, no }); }
            // One the user stopped goes on too, as when Bruh closes half way: its client wrote down all it did until then, and reading
            // that from its cache is a fraction of what telling it again as text costs. What cannot be opened again starts anew (`lost`).
            // One that failed goes on for the same reason. If it did nothing, its session stays as it was, and what was asked is told again.
            let goes_on = end.ok || clients::resumes(by) && worked && !broken;
            if !private && (goes_on || broken || !clients::resumes(by)) { c.sessions.retain(|s| s.client != by); }
            if let (true, false, Some(session)) = (ran && goes_on, private, &end.session) { c.sessions.push(Session { client: by, id: session.clone(), last: key.clone(), folder: folder.clone(), fork: false, account: live.flown.account.clone() }); }
            if let Some((before, after)) = summed { c.compaction = Some(Compaction { up_to: key.clone(), summary: String::new(), before, after, at: now(), auto: true }); }
            Some((live, c.goal.clone()))
        });
        for qh in stop_quick { qh.stop(); }
        self.rest_helpers(id, lost);
        if end.compacted { self.change(|s| { s.compact_fails.remove(id); }); }
        let Some((live, goal)) = kept else { return };
        // Stopping it is stopping all of it, also what it would do by itself later. Given to another model, it goes on.
        // Nor is it stopped for good when something cut in.
        let cut = self.read(|s| s.cut_in.contains(id));
        let halt = halt && !cut;
        if halt && self.read(|s| !s.passing.contains_key(id)) { self.silence(id); }
        if halt && self.read(|s| !s.passing.contains_key(id) && s.chat(id).is_some_and(|c| !c.awaits.is_empty())) { self.edit(id, |c| c.awaits.clear()); }
        let waits = self.read(|s| s.chat(id).and_then(|c| c.awaits.first()).map(|a| a.title.clone()));
        // One that set itself an alarm has nothing to do until then.
        let (waits, whom) = (waits.is_some() || self.read(|s| s.pace.wakes.iter().any(|w| w.who == id)), waits.unwrap_or_default());
        // The goal is checked before the turn is over: its command may take a while, and it can be stopped too.
        let mut next = None;
        // Without quota the goal notes when to come back, also while it waits for another.
        if let Some(mut goal) = goal.filter(|g| g.state == goal::State::Active && (!waits || end.quota.is_some())) {
            if !goal.check.is_empty() { self.during(id, turn, |l| { l.phase = t!("Comprobando el objetivo…").into(); l.draft.clear(); }); }
            let until = end.quota.map(|t| t.unwrap_or_else(|| now() + 3_600.0));
            let ask = json!({"answer": end.text, "clean": end.ok, "folder": folder, "until": until});
            next = goal::step(&mut goal, &ask, &|| live.hand.stopped());
            if live.hand.stopped() { next = None; if !cut && goal.state == goal::State::Active { goal.state = goal::State::Paused; goal.note = t!("Lo detuviste.").into(); } }
            self.edit(id, |c| c.goal = Some(goal));
        }
        // Cut by the quota or the net, that commit was never tried: it is looked at again. The tries are counted just the same.
        if live.repair && !end.ok && !live.hand.stopped() { self.edit(id, |c| c.ship.seen.clear()); }
        if live.repair { self.mended(id, &key, end.ok && !live.hand.stopped(), end.used.values().map(|u| u[0] + u[2]).sum()); }
        self.close_asked(turn);
        let (waiting, auto_compact) = self.change(|s| {
            let first_cut = s.queue.get(id).and_then(|q| q.first()).map(|e| e.id.clone());
            s.live.remove(id);
            s.between.insert(id.into());
            // What did not get in goes first, all of it as one message: it was for the same task.
            let mut queue: Vec<Extra> = Extra::joined(s.adding.remove(id).unwrap_or_default()).into_iter().chain(s.queue.remove(id).unwrap_or_default()).collect();
            // What cut in goes before all of it. Taken off the queue meanwhile, the next one takes its place.
            let cut = s.cut_in.remove(id) && !queue.is_empty();
            if let Some(at) = first_cut.as_ref().filter(|_| cut).and_then(|f| queue.iter().position(|e| e.id == *f)) { let one = queue.remove(at); queue.insert(0, one); }
            if end.stopped && !cut { let left = std::mem::take(&mut queue); s.give_back(id, left); }
            // Check whether automatic compaction should trigger before the next turn or in background.
            let when = s.prefs.sums();
            let fails = s.compact_fails.get(id).copied().unwrap_or(0);
            let should_compact = end.ok && !end.stopped && !end.compacted && next.is_none()
                && s.chat(id).is_some_and(|c| crate::compact::should_autocompact(c, when, fails));
            // If autocompacting, keep queued messages waiting so they run in the fresh compacted context.
            // What waits behind one that failed was written counting on its answer: it stays until the user sends it or writes again.
            let first = (!should_compact && !queue.is_empty() && (end.ok || cut)).then(|| queue.remove(0));
            if !queue.is_empty() { s.queue.insert(id.into(), queue); }
            if first.is_none() && next.is_none() && !end.stopped { if let Some(c) = s.chat_mut(id) { c.news = true; } }
            (first, should_compact)
        });
        self.end_todos(id, !end.ok && !end.stopped);
        self.christen(id);
        if let Some(wanted) = planned.filter(|_| self.read(|s| s.chat(id).is_some_and(|c| c.automation.is_none()))) { self.automate_written(id, wanted); }
        let wakes = wakes || self.read(|s| s.pace.wakes.iter().any(|w| w.who == id));
        if waiting.is_none() && next.is_none() && !wakes { self.report_back(id, &end); }
        if end.ok && !end.stopped { self.cleanup_merged_threads(id); }
        if auto_compact && self.compact_as(id, super::forks::Sums::Full).is_ok() {
            if ran { self.look(id); }
            self.change(|s| s.between.remove(id));
            self.settle_waits();
            return;
        }
        // What the user wrote goes before what Bruh would say by himself.
        match (waiting, next) {
            (Some(one), _) => { self.start_turn(id, one, false, false); }
            (_, Some(words)) => { self.begin(id, &words, true, false); }
            _ if !end.stopped => {
                let goal = self.read(|s| s.chat(id).and_then(|c| c.goal.clone()));
                let whom_said = tf!("Espera a «{name}».", name = whom);
                self.say(id, match goal.map(|g| g.state) { Some(goal::State::Done) => t!("Objetivo cumplido."), Some(goal::State::Waiting) => t!("Sigo cuando vuelva la cuota."), Some(goal::State::Blocked | goal::State::Paused) => t!("El objetivo te necesita."), _ if wakes => t!("Sigo cuando vuelva la cuota."), _ if end.ok && waits && !whom.is_empty() => &whom_said, _ if end.ok => t!("Terminé."), _ => t!("No pude terminar.") });
                // If all child branches finished while this parent was busy on its own turn, start the review & merge now.
                if end.ok { self.maybe_review_threads(id); }
            }
            _ => {}
        }
        self.change(|s| s.between.remove(id));
        // Somebody may be waiting for this one, or this one for others that ended meanwhile.
        self.settle_waits();
        // It may have sent something up itself: its pull request is not left for a quarter of an hour.
        if ran { self.look(id); self.hurry(id); }
    }

    /// The user's answer, given here or from a paired phone: both ends are theirs, so the phone answers all of them.
    pub fn decide(&self, ask: &str, answer: Answer, _phone: bool) -> Done<()> {
        let item = self.read(|s| s.approvals.iter().find(|a| a.id == ask).cloned()).ok_or(t!("Eso ya no espera respuesta."))?;
        // The notch, a call or a phone only know how to say yes: what is secret is written in its card, or refused.
        if !item.secrets.is_empty() && !matches!(answer, Answer::Secret(_) | Answer::Deny) { return Err(t!("Escríbelo en la tarjeta del chat, en este equipo.").into()); }
        if let Some(say) = self.own.lock().unwrap().remove(ask) { let _ = say.send(answer); return Ok(()); }
        let for_good = answer == Answer::Always && item.lasting;
        let kept = self.kept.lock().unwrap().clone().filter(|_| for_good);
        if let Some(kept) = &kept { kept.keep(&item.detail); }
        self.reply_to(&item, &answer);
        // The same yes covers what was already waiting for it, here or in another conversation.
        if let Some(kept) = kept {
            let same = |a: &Approval| a.lasting && !a.delicate && a.questions.is_empty() && kept.command(&a.detail);
            for other in self.read(|s| s.approvals.iter().filter(|a| same(a)).cloned().collect::<Vec<_>>()) {
                // One of the hands of Bruh waits in its own channel. It may be gone by now, and then there is nothing to say.
                if let Some(say) = self.own.lock().unwrap().remove(&other.id) { let _ = say.send(Answer::Allow); continue; }
                self.reply_to(&other, &Answer::Allow);
            }
        }
        Ok(())
    }
    pub(super) fn reply_to(&self, item: &Approval, answer: &Answer) {
        let hand = self.change(|s| { s.approvals.retain(|a| a.id != item.id); s.live.get(&item.chat).map(|l| l.hand.clone()) });
        if let Some(hand) = hand { hand.answer(&item.id, answer); }
    }
}

#[cfg(test)]
mod draft_tests {
    use super::Draft;

    #[test]
    fn code_with_angles_is_not_read_again_whole() {
        let mut draft = Draft::default();
        let (mut text, mut again) = (String::new(), 0);
        for piece in ["let v: Vec<", "u8> = vec![];\n", "if a < b { ", "x::<T>() }", " <div>", " fin"] {
            let from = text.len();
            text.push_str(piece);
            draft.scan(&text, from);
            again += usize::from(draft.marked());
        }
        assert_eq!(again, 1, "solo mientras no se sabe qué abre");
        draft.scan("hola <", 0);
        assert!(draft.marked());
        draft.scan("hola <gif>", 6);
        assert!(draft.marked());
    }
    #[test]
    fn fragments_match_whole_drafts_even_across_marks_and_replacements() {
        let mut draft = Draft::default();
        let mut shown = String::new();
        for input in ["😀 café", "otro", "中🫶 - [ ] uno\n- [X] dos", "<reacciona>👍</reacciona>", "fin"] {
            let mut text = String::new();
            for ch in input.chars() {
                let from = text.len();
                text.push(ch);
                draft.scan(&text, from);
                assert_eq!((draft.tags, draft.open), (text.contains("<r"), text.ends_with('<')));
                assert_eq!(draft.tasks, ["[ ]", "[x]", "[X]"].iter().any(|m| text.contains(m)));
                Draft::append(&mut shown, &text, from);
                assert_eq!(shown, text);
            }
        }
    }
}
