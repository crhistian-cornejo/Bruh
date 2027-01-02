//! What is needed to go on with a task when Bruh closes, or falls, half way through it. While a turn lasts, a small file of its own
//! says which session its client opened, what it had done and what was waiting behind; it is gone when the turn ends. The next time
//! Bruh opens, what is still there was cut: its conversation keeps the work that was seen, and the turn goes on by itself.
//!
//! It never goes on alone with what could do harm twice: what a connector was asked, what the user had stopped, what is old, or a
//! turn that has already been cut several times, which may be what makes Bruh fall. Those wait for the user, with a button.
use super::*;
use crate::{crew::{Task, ask::Asked, member_task, routine_of, seat}, process};

/// The chat keeps the times a turn was cut in a row: with more, it is not begun again without the user.
const TRIES: u32 = 3;
/// What was left longer ago than this may no longer be wanted.
const OLD: f64 = 24.0 * 3_600.0;
/// How often what a turn does is written down, and how often when it is already long.
const PACE: (f64, f64) = (2.0, 8.0);
/// What each step gave back is only kept to be seen: its end is enough.
const OUTPUT: usize = 1_500;
const FOLDER: &str = "en-curso";
/// The note of a goal that was at work when Bruh closed: it is not one that the user paused.
const PAUSED: &str = mark!("Se interrumpió al cerrar Bruh.");

/// What a turn at work carries for this.
#[derive(Clone, Debug, Default)]
pub(crate) struct Flown {
    /// The session its client opened, as soon as it says it.
    pub session: Option<String>,
    /// How many times it has been cut before.
    pub tries: u32,
    /// It could only look, whatever the access of its conversation.
    pub look: bool,
    /// Who was at it, for a conversation where nobody chose: its session is of that one.
    pub by: Option<(Client, String)>,
    /// How its folder was before it touched it, to take back what it did.
    pub before: Option<String>,
    /// The account it began with: another may be chosen meanwhile, and its session stays in this one.
    pub account: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Flight {
    /// The conversation, or the agent with `ASKS`.
    who: String,
    seen: f64, tries: u32,
    /// Bruh was closed, and did not fall: that says nothing against this turn.
    quit: bool,
    stopped: bool, look: bool, repair: bool,
    client: Client, model: String, session: Option<String>, folder: String, pid: Option<u32>, before: Option<String>,
    steps: Vec<Step>, draft: String,
    /// What the user had written and nobody had read, in its order.
    queue: Vec<Extra>,
    /// Of an agent: what it was doing and what it had behind.
    task: Option<Task>, waiting: Vec<Task>,
    /// What it had asked other agents, with what they had said and it had not read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    asked: Vec<Asked>,
}
/// A turn that was cut and has not gone on yet.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cut { pub tries: u32, pub(super) auto: bool, look: bool, repair: bool, pid: Option<u32>, client: Client, model: String, task: Option<Task>, folder: String, before: Option<String>, seen: f64 }
impl Cut {
    pub(super) fn task(&self) -> Option<&Task> { self.task.as_ref() }
    pub fn by(&self) -> Option<(Client, String)> { (!self.model.is_empty()).then(|| (self.client, self.model.clone())) }
}

/// What was last written of each one: what tells one turn from another, how much it had done, when, and how much it took.
#[derive(Default)]
pub(super) struct Logbook(HashMap<String, (String, (usize, usize, usize), f64, usize)>, /** Bruh is leaving: what comes after is only the end of what he stopped. */ bool);

fn file(home: &Path, who: &str) -> PathBuf { home.join(FOLDER).join(format!("{}.json", who.replace([':', '/', '\\'], "-"))) }

/// Before anything is shown: what was cut is told where it was, and what can go on is noted for `revive`.
pub(super) fn mend(home: &Path, s: &mut State) -> Logbook {
    let found: Vec<Flight> = std::fs::read_dir(home.join(FOLDER)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).filter_map(|p| store::load(&p)).collect();
    // All of them are looked at when saving: the ones nobody waits for are thrown away then.
    let log = Logbook(found.iter().map(|f| (f.who.clone(), Default::default())).collect(), false);
    let mut flights: HashMap<String, Flight> = found.into_iter().map(|f| (f.who.clone(), f)).collect();
    let mut asked: HashSet<String> = HashSet::new();
    let requests: Vec<Asked> = flights.values_mut().flat_map(|f| std::mem::take(&mut f.asked)).collect();
    // Its own chat, and its place in each conversation that called it.
    for m in &mut s.crew.members { for place in std::iter::once(m.profile.id.clone()).chain(m.seats.iter().map(|t| seat(&m.profile.id, &t.talk))).collect::<Vec<_>>() {
        let who = format!("{ASKS}{place}");
        let flight = flights.remove(&who);
        let (name, client) = (m.profile.name.clone(), m.profile.client);
        let Some(fresh) = cut(m.log_mut(&place), flight.as_ref(), &name, client) else { continue };
        s.crew.dirty |= fresh;
        let Some(f) = flight else { continue };
        let task = f.task.clone().unwrap_or_default();
        // An automation has its next time, and nobody was there.
        let auto = s.prefs.revive && f.fits() && task.routine.is_none();
        if let Some(id) = f.session.clone().filter(|_| task.routine.is_none()) { let session = known(m.log(&place)).map(|last| Session { client: f.client, id, last, folder: f.folder.clone(), fork: false, account: s.prefs.account(f.client) }); m.keep_session(&place, session); }
        if auto {
            asked.extend(task.talk.clone());
            // Those of an earlier Bruh have nothing to be known by.
            let mut behind: Vec<Task> = f.waiting.iter().map(|t| Task { id: if t.id.is_empty() { id() } else { t.id.clone() }, ..t.clone() }).collect();
            if let Some(one) = Extra::joined(f.queue.clone()) { behind.insert(0, Task { text: one.text, files: one.files, folder: task.folder.clone(), id: id(), ..Task::default() }); }
            if !behind.is_empty() { s.crew.waiting.insert(place.clone(), behind.into()); }
        } else {
            let his: Vec<Extra> = f.queue.iter().cloned().chain(f.waiting.iter().filter(|t| t.talk.is_none() && t.routine.is_none()).map(|t| Extra::new(&t.text, t.files.clone()))).collect();
            if !his.is_empty() { s.back.insert(who.clone(), his); }
        }
        s.cuts.insert(who, f.cut(auto));
    } }
    // An automation has no log of its own: it is said in the chat of its agent, once, and it has its next time.
    for who in flights.keys().filter(|w| w.strip_prefix(ASKS).is_some_and(|a| routine_of(a).is_some())).cloned().collect::<Vec<_>>() {
        let (Some(f), Some(key)) = (flights.remove(&who), routine_of(&who).map(str::to_owned)) else { continue };
        let Some(m) = s.crew.member_mut(&who[ASKS.len()..]) else { continue };
        let ran = Ran { id: key, name: f.task.as_ref().map(|t| t.title.clone()).unwrap_or_default(), quiet: 0 };
        if !m.items.iter().chain(&m.held).any(|i| i.created > f.seen && i.ran.as_ref().is_some_and(|r| r.id == ran.id)) {
            m.held.push(Item { client: Some(f.client), agent: m.profile.name.clone(), ran: Some(ran), ..Item::note(t!("Bruh se cerró a mitad de esta tarea."), true) });
        }
        s.cuts.insert(who, f.cut(false));
    }
    let State { crew, routines, .. } = s;
    for m in &mut crew.members { crew.dirty |= !m.held.is_empty(); m.release(); crew.dirty |= m.tidy(routines); }
    for chat in &mut s.chats {
        let flight = flights.remove(&chat.id);
        // An agent has it in hand, and answers here when it ends.
        if flight.is_none() && asked.contains(&chat.id) { continue; }
        let by = chat.engine.client;
        let Some(fresh) = cut(&mut chat.items, flight.as_ref(), "", by) else { continue };
        let source = chat.items.iter().rev().find(|i| i.mine).is_some_and(|i| i.source.is_some());
        let auto = s.prefs.revive && !source && flight.as_ref().is_some_and(Flight::fits);
        if fresh { chat.news = !auto; s.dirty.insert(chat.id.clone()); }
        if let Some(goal) = chat.goal.as_mut().filter(|g| !auto && g.state == goal::State::Active) { goal.state = goal::State::Paused; goal.note = bruh_lang::tr(PAUSED).into(); s.dirty.insert(chat.id.clone()); }
        let Some(f) = flight else { continue };
        if let Some(id) = f.session.clone().filter(|_| !source) {
            if let Some(last) = known(&chat.items) {
                chat.sessions.retain(|s| s.client != f.client);
                chat.sessions.push(Session { client: f.client, id, last, folder: f.folder.clone(), fork: false, account: s.prefs.account(f.client) });
                s.dirty.insert(chat.id.clone());
            }
        }
        if !f.queue.is_empty() { if auto { s.queue.insert(chat.id.clone(), f.queue.clone()); } else { s.back.insert(chat.id.clone(), f.queue.clone()); } }
        s.cuts.insert(chat.id.clone(), f.cut(auto));
    }
    if !requests.is_empty() {
        let given: HashSet<String> = s.cuts.values().filter(|c| c.auto).filter_map(Cut::task).chain(s.crew.waiting.values().flatten()).filter_map(|t| t.from.as_ref()).map(|f| f.id.clone()).collect();
        s.crew.asked_before(requests, |one| given.contains(one));
    }
    log
}
/// Says in these items that their last turn was cut, with what it had done until then. None when it was not, and false when it
/// was already said: Bruh opened and closed again before it could go on.
fn cut(items: &mut Vec<Item>, flight: Option<&Flight>, agent: &str, client: Client) -> Option<bool> {
    let last = items.last()?;
    if last.cut { return Some(false); }
    if !last.mine { return None; }
    let (client, model) = flight.map_or((client, String::new()), |f| (f.client, f.model.clone()));
    if let Some(f) = flight {
        let mut steps = f.steps.clone();
        for step in &mut steps { if std::mem::take(&mut step.running) { step.failed = true; } }
        // The last thing it said is also among its notes.
        if steps.last().is_some_and(|s| s.kind == Kind::Note && s.detail.trim() == f.draft.trim()) { steps.pop(); }
        if let Some(part) = part(&mut steps, &mut f.draft.clone(), client, &model) { items.push(Item { agent: agent.into(), created: f.seen, ..part }); }
    }
    items.push(Item { client: Some(client), model, agent: agent.into(), cut: true, ..Item::note(t!("Bruh se cerró a mitad de esta tarea."), false) });
    Some(true)
}
/// The last thing before what is owed: a session that was cut has all of that, and what is owed is told apart (`relay`).
fn known(items: &[Item]) -> Option<String> {
    let from = crate::relay::left(items).map_or(items.len(), |l| l.from);
    items.get(from.saturating_sub(1)).map(|i| i.id.clone())
}
impl Flight {
    fn fits(&self) -> bool { !self.stopped && self.again() <= TRIES && now() - self.seen < OLD }
    fn again(&self) -> u32 { self.tries + u32::from(!self.quit) }
    fn cut(&self, auto: bool) -> Cut { Cut { tries: self.again(), auto, look: self.look, repair: self.repair, pid: self.pid, client: self.client, model: self.model.clone(), task: self.task.clone(), folder: self.folder.clone(), before: self.before.clone(), seen: self.seen } }
}

/// The program of a turn that was cut may still be at work with nobody to hear it: two must not be in the same session, nor
/// changing the same folder. Only one that was left alone and is of that client: its number may be of another program by now.
#[cfg(unix)]
fn end_orphan(pid: u32, client: Client) {
    let mine = || process::run("ps", &["-o", "ppid=,pgid=,command=", "-p", &pid.to_string()], Path::new("/"), 5).ok().is_some_and(|r| {
        let all = r.text();
        let mut words = all.split_whitespace();
        words.next() == Some("1") && words.next() == Some(pid.to_string().as_str()) && words.any(|w| w.contains(client.command()))
    });
    if !mine() { return; }
    crate::hand::end(pid);
    for _ in 0..30 { std::thread::sleep(Duration::from_millis(100)); if !mine() { return; } }
}
#[cfg(not(unix))]
fn end_orphan(_: u32, _: Client) {}

impl Desk {
    /// Goes on with what was cut the last time. Called once, when the tools of the window are ready.
    pub fn revive(self: &Arc<Self>) {
        let cuts: Vec<(String, Cut)> = self.read(|s| s.cuts.iter().map(|(who, c)| (who.clone(), c.clone())).collect());
        if cuts.is_empty() { return; }
        let desk = self.clone();
        std::thread::spawn(move || {
            for (_, c) in &cuts { if let Some(pid) = c.pid { end_orphan(pid, c.client); } }
            // Once nobody writes there, and before the one that goes on does.
            for (who, c) in &cuts { desk.changed_before_the_cut(who, c); }
            for (who, _) in cuts.iter().filter(|(_, c)| c.auto) {
                if desk.closed.load(Ordering::SeqCst) { return; }
                desk.pick_up(who);
            }
        });
    }
    /// What a turn had changed when it was cut goes with the note that says so, as with any answer: it can be seen and undone.
    fn changed_before_the_cut(&self, who: &str, c: &Cut) {
        let Some(before) = c.before.as_ref().filter(|_| !c.folder.is_empty()) else { return };
        let folder = Path::new(&c.folder);
        let agent = who.strip_prefix(ASKS);
        let note = |items: &[Item]| items.last().filter(|i| i.cut && i.changes.is_none()).map(|i| i.id.clone());
        let Some(item) = self.read(|s| match agent { Some(a) => s.crew.items(a).and_then(note), None => s.chat(who).and_then(|c| note(&c.items)) }) else { return };
        let Ok(album) = Album::open(&self.home, folder) else { return };
        let found = album.take().and_then(|after| album.between(before, &after).map(|files| (after, files)));
        let Ok((after, files)) = found else { return };
        if files.is_empty() { return; }
        // What was written well after the last thing known of it may be of the user, who kept working with Bruh closed: then it is
        // seen, and not taken back as if all of it were of the model.
        let late = |f: &Changed| folder.join(&f.path).metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).is_some_and(|t| t.as_secs_f64() > c.seen + 30.0);
        let changes = Changes { folder: c.folder.clone(), before: before.clone(), after, mixed: files.iter().any(late), files, ..Changes::default() };
        self.change(|s| {
            let items = match agent { Some(a) => s.crew.member_mut(a).map(|m| m.log_mut(a)), None => s.chat_mut(who).map(|c| &mut c.items) };
            let Some(items) = items else { return };
            if let Some(i) = items.iter_mut().find(|i| i.id == item) { i.changes = Some(changes); }
            if agent.is_some() { crate::outputs::settle(items); }
        });
    }
    /// Whether that conversation, or agent with `ASKS`, was cut and waits to go on.
    pub fn was_cut(&self, who: &str) -> bool {
        self.read(|s| s.half_way(who) == Some(pass::Half::Cut))
    }
    /// Goes on with a turn that was cut, by itself or because the user says so. Nothing happens if it was not.
    pub fn pick_up(self: &Arc<Self>, who: &str) {
        if self.was_cut(who) { self.take_up(who); }
    }
    /// The same with one that was left half way in any manner, once what it left is owed (`relay`).
    pub(super) fn take_up(self: &Arc<Self>, who: &str) {
        if let Some(agent) = who.strip_prefix(ASKS) {
            let (task, hint, left) = self.read(|s| {
                let halted = s.crew.halted.get(agent);
                let hint = halted.filter(|h| !h.1.trim().is_empty()).map(|h| format!("Lo último que se había escrito antes de parar:\n{}", process::tail(h.1.trim(), OUTPUT))).unwrap_or_default();
                (member_task(s.crew.member(agent), s.cuts.get(who).and_then(|c| c.task.clone()).or_else(|| halted.map(|h| h.0.clone()))), hint, s.crew.asked_left(who))
            });
            // Of when a conversation had no place of its own: there nothing is owed yet, so it is asked again as it was.
            let text = if task.talk.is_some() && crate::crew::talk_of(agent).is_none() { task.text.clone() } else { bruh_lang::tr(crate::relay::GO).into() };
            let hint = [Some(hint).filter(|h| !h.is_empty()), left].into_iter().flatten().collect::<Vec<_>>().join("\n\n");
            return self.agent_send(agent, Task { text, hint, ..task });
        }
        let found = self.change(|s| {
            let c = s.chat(who)?;
            let asked = c.items.iter().rev().find(|i| i.mine)?;
            // What Bruh asked himself is not owed to anybody: it is said again as it was.
            let owed = crate::relay::left(&c.items).and_then(|l| l.first().map(|f| f.source.clone()));
            let words = if owed.is_some() { bruh_lang::tr(crate::relay::GO).to_owned() } else { asked.text.clone() };
            let one = Extra { source: owed.unwrap_or_else(|| asked.source.clone()), ..Extra::new(&words, vec![]) };
            let (look, repair) = s.cuts.get(who).map_or((false, false), |c| (c.look, c.repair));
            if look { s.only_look.insert(who.into()); }
            if let Some(g) = s.chat_mut(who).and_then(|c| c.goal.as_mut()).filter(|g| g.state == goal::State::Paused && crate::said_as(&g.note, PAUSED)) { g.state = goal::State::Active; g.note.clear(); }
            Some((one, repair, s.crew.asked_left(who)))
        });
        if let Some((one, repair, left)) = found {
            if let Some(left) = left { self.brief(who, &one.text, left); }
            self.start_turn(who, one, true, repair);
        }
    }

    /// Writes down the turns at work, if there is something new to say of them, and forgets the ones that ended. A new turn, its
    /// session and what waits behind it are written at once; what it goes doing, now and then.
    pub(super) fn log(&self, quit: bool) {
        let mut book = self.flights.lock().unwrap_or_else(|e| e.into_inner());
        let time = now();
        let sealed = std::mem::replace(&mut book.1, quit);
        let due = |who: &str, key: &str, done: (usize, usize, usize)| book.0.get(who).is_none_or(|(was, had, at, size)| {
            !sealed && (quit || was != key || *had != done && time - at >= if *size > 200_000 { PACE.1 } else { PACE.0 })
        });
        let (fresh, keep) = self.quietly(|s| {
            let mut fresh: Vec<(Flight, String, (usize, usize, usize))> = vec![];
            let mut keep: HashSet<String> = HashSet::new();
            let done = |steps: &[Step], draft: &str| (steps.len(), steps.iter().filter(|s| s.running).count(), draft.len());
            // What it asked counts as new when it asks, when it is answered and when it reads it.
            let of = |turn: &str| { let all = s.crew.asked_in(turn); let sign = all.iter().map(|a| a.sign()).collect::<String>(); (all, sign) };
            let short = |steps: &[Step]| steps.iter().map(|s| Step { output: process::tail(&s.output, OUTPUT), ..s.clone() }).collect::<Vec<_>>();
            for (id, l) in &s.live {
                // Something that goes on after the answer, as leaving room in the head, is not a turn.
                let Some(c) = s.chat(id).filter(|c| l.turn != "pretend" && c.items.last().is_some_and(|i| i.mine)) else { continue };
                keep.insert(id.clone());
                let queue: Vec<&Extra> = s.adding.get(id).into_iter().chain(s.queue.get(id)).flatten().filter(|e| noticed(&e.id).is_none()).collect();
                let (pid, stopped) = (*l.hand.child.lock().unwrap(), l.hand.stopped());
                let (asked, sign) = of(&l.turn);
                let key = format!("{} {:?} {pid:?} {stopped} {} {:?}{sign}", l.turn, l.flown.session, c.items.len(), queue.iter().map(|e| &e.id).collect::<Vec<_>>());
                let did = done(&l.steps, &l.draft);
                if !due(id, &key, did) { continue; }
                let flight = Flight { who: id.clone(), seen: time, tries: l.flown.tries, quit, stopped, look: l.flown.look, repair: l.repair, client: l.engine.client, model: l.engine.model.clone(), session: l.flown.session.clone(), before: l.flown.before.clone(), folder: l.folder.to_string_lossy().into(), pid,
                    steps: short(&l.steps), draft: l.draft.clone(), queue: queue.into_iter().cloned().collect(), task: None, waiting: vec![], asked };
                fresh.push((flight, key, did));
            }
            for (agent, r) in &s.crew.live {
                let who = format!("{ASKS}{agent}");
                let Some(m) = s.crew.member(agent).filter(|_| r.turn != "pretend") else { continue };
                keep.insert(who.clone());
                let queue = s.adding.get(&who).cloned().unwrap_or_default();
                let waiting: Vec<Task> = s.crew.waiting.get(agent).into_iter().flatten().cloned().collect();
                let (pid, stopped) = (*r.hand.child.lock().unwrap(), r.hand.stopped());
                let (asked, sign) = of(&r.turn);
                let key = format!("{} {:?} {pid:?} {stopped} {} {:?} {}{sign}", r.turn, r.flown.session, m.log(agent).len(), queue.iter().map(|e| &e.id).collect::<Vec<_>>(), waiting.len());
                let did = done(&r.steps, &r.draft);
                if !due(&who, &key, did) { continue; }
                let flight = Flight { who, seen: time, tries: r.flown.tries, quit, stopped, look: false, repair: false, client: m.profile.client, model: m.profile.model.clone(), session: r.flown.session.clone(), before: r.flown.before.clone(), folder: r.folder().to_string_lossy().into(), pid,
                    steps: short(&r.steps), draft: r.draft.clone(), queue, task: Some(r.task.clone()), waiting, asked };
                fresh.push((flight, key, did));
            }
            // What was cut and has not gone on is kept as it was, while it is still there to go on with.
            keep.extend(s.cuts.keys().filter(|who| who.strip_prefix(ASKS).map_or_else(|| s.chat(who).is_some(), |a| s.crew.member(a).is_some())).cloned());
            (fresh, keep)
        });
        for (flight, key, did) in fresh {
            let Ok(bytes) = serde_json::to_vec(&flight) else { continue };
            if store::write(&file(&self.home, &flight.who), &bytes).is_ok() { book.0.insert(flight.who, (key, did, time, bytes.len())); }
        }
        book.0.retain(|who, _| keep.contains(who) || std::fs::remove_file(file(&self.home, who)).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound));
    }
}
