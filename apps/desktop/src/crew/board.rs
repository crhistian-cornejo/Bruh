//! Who is at work, in one list: the conversations, the agents of the user and the helpers of each, with what waits its turn, what
//! was left half way and what ended without being seen. It only reads and puts in order; the drawing is in `board_view`.
use super::rail::first_line;
use crate::{notch::work::at, speech::shown};
use bruh_core::{crew::{self, ASKS, helpers::{Helper, PASS, State as Ended}}, desk::{Desk, State, pass::Half}, goal, hand::Extra, model::*};

/// What needs the user, or ended with nobody looking, is told for this long; what he stopped himself, for less.
const KEPT: f64 = 24.0 * 3_600.0;
const STOPPED: f64 = 3_600.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group { Needs, Working, Waiting, Done }
impl Group {
    pub const ALL: [Group; 4] = [Group::Needs, Group::Working, Group::Waiting, Group::Done];
    pub fn title(self) -> &'static str { match self { Group::Needs => t!("Te necesita"), Group::Working => t!("Trabajando"), Group::Waiting => t!("En espera"), Group::Done => t!("Listo") } }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand { /** It asked something. */ Asks, /** It could not go on. */ Broken, Working, /** It is leaving what it has to another. */ Passing, Waiting, /** By the user. */ Stopped, Done }
impl Stand {
    fn group(self) -> Group { match self { Stand::Asks | Stand::Broken => Group::Needs, Stand::Working | Stand::Passing => Group::Working, Stand::Waiting | Stand::Stopped => Group::Waiting, Stand::Done => Group::Done } }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Who { Chat(String), Agent(String), /** And who put it to work: a conversation, or an agent with `ASKS`. */ Helper(String, String) }
impl Who {
    /// How the desk calls it.
    pub fn key(&self) -> String { match self { Who::Chat(id) | Who::Helper(_, id) => id.clone(), Who::Agent(id) => format!("{ASKS}{id}") } }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clock { None, /** At work since then. */ Since(f64), /** It took so long. */ Took(f64), /** It was then. */ Ago(f64) }
/// What can be done with it now. What cannot be done has no button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Can { pub stop: bool, pub tell: bool, pub go_on: bool, /** Give it to another model. */ pub models: bool, /** Or to an agent. */ pub agents: bool, /** Take it out of the queue. */ pub drop: bool }
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub who: Who,
    /// One that waits its turn behind `who`, by its id.
    pub queued: Option<String>,
    pub name: String, pub engine: Engine,
    /// What it was asked, in a line, unless the name says it already; and what it does now, or how it ended.
    pub task: String, pub doing: String,
    pub place: String, pub clock: Clock, pub tokens: u64, pub stand: Stand, pub can: Can,
}
/// One with the helpers it put to work.
#[derive(Clone, Debug, PartialEq)]
pub struct Block { pub group: Group, pub head: Row, pub under: Vec<Row> }

/// How many are at work, and whether any of them needs the user: for the bar, which has room for no more.
pub fn count(s: &State) -> (usize, bool) {
    let chats = s.live.keys().filter(|id| s.chat(id).is_some_and(|c| c.aside.is_none())).count();
    let helpers = s.crew.helpers.working.values().flatten().filter(|h| h.working()).count();
    (chats + s.crew.live.len() + helpers, s.approvals.iter().any(|a| of_agent(a).is_some() || s.chat(&a.chat).is_some()))
}
/// The ones that can be stopped at once. What stops a conversation stops its helpers too.
pub fn running(all: &[Block]) -> usize { all.iter().flat_map(|b| std::iter::once(&b.head).chain(&b.under)).filter(|r| r.can.stop).count() }

/// All of them, in the order they are shown. `spent` are the clients with no quota left.
pub fn gather(s: &State, now: f64, spent: &[Client]) -> Vec<Block> {
    let mut all: Vec<Block> = vec![];
    for c in s.chats.iter().filter(|c| c.aside.is_none() && !c.items.is_empty()) {
        if let Some(head) = chat(s, c, now, spent) { let under = helpers(s, &c.id); all.push(block(head, under)); }
        for e in s.queue.get(&c.id).into_iter().flatten().filter(|e| !e.id.is_empty()) { all.push(block(message(c, e), vec![])); }
    }
    // Each agent in its own chat, in each conversation that called it, and at its automations, behind both.
    for (m, spot) in s.crew.members.iter().flat_map(|m| {
        let mut behind: Vec<String> = s.crew.runs(&m.profile.id).map(|r| r.0).filter(|who| crew::routine_of(who).is_some()).cloned().collect();
        behind.sort();
        std::iter::once(m.profile.id.clone()).chain(m.seats.iter().map(|t| crew::seat(&m.profile.id, &t.talk))).chain(behind).map(move |p| (m, p))
    }) {
        let who = format!("{ASKS}{spot}");
        if let Some(head) = agent(s, m, &spot, &who, now, spent) { let under = helpers(s, &who); all.push(block(head, under)); }
        for t in s.crew.waiting.get(&spot).into_iter().flatten() {
            all.push(block(Row {
                queued: Some(t.id.clone()), task: line(t.about()), doing: t!("En cola").into(), place: place(t.folder.as_deref().or(m.profile.folder.as_deref())),
                clock: Clock::None, tokens: 0, stand: Stand::Waiting, can: Can { drop: !t.id.is_empty(), agents: !t.id.is_empty() && t.routine.is_none() && s.crew.members.len() > 1, ..Can::default() }, ..named(m, &spot)
            }, vec![]));
        }
    }
    let when = |b: &Block| match b.head.clock { Clock::Since(at) | Clock::Ago(at) => at, _ => 0.0 };
    // The sort keeps what waits in the order it will go.
    all.sort_by(|a, b| a.group.cmp(&b.group).then_with(|| match a.group {
        Group::Needs => (a.head.stand == Stand::Broken).cmp(&(b.head.stand == Stand::Broken)).then(when(b).total_cmp(&when(a))),
        Group::Working => when(a).total_cmp(&when(b)),
        Group::Waiting => (a.head.stand == Stand::Stopped).cmp(&(b.head.stand == Stand::Stopped)),
        Group::Done => when(b).total_cmp(&when(a)),
    }));
    all
}

fn block(head: Row, under: Vec<Row>) -> Block {
    // A helper that asks holds up whoever waits for it, and it is that one who is looked for.
    let group = if under.iter().any(|r| r.stand == Stand::Asks) { Group::Needs } else { head.stand.group() };
    Block { group, head, under }
}
fn of_agent(a: &Approval) -> Option<&str> { a.chat.strip_prefix(ASKS).and_then(|w| w.split('/').next()) }
fn place(folder: Option<&str>) -> String { folder.map(crate::remote::name_of).unwrap_or_default() }
fn line(text: &str) -> String { first_line(text).split_whitespace().collect::<Vec<_>>().join(" ") }
fn wants(a: &Approval) -> String {
    let words = if a.title.trim().is_empty() { a.questions.first().map(|q| q.text.clone()).unwrap_or_default() } else { a.title.clone() };
    if words.trim().is_empty() { t!("Te espera").into() } else { line(&words) }
}

/// What tells the state of one that is not at work, from the last thing said there. Nothing when there is nothing to do with it.
struct Rest { stand: Stand, doing: String, go_on: bool }
fn rest(half: Option<Half>, last: &Item, news: bool, now: f64, spent: bool) -> Option<Rest> {
    let age = now - last.created;
    if age > KEPT { return None; }
    match half {
        Some(Half::Cut) => Some(Rest { stand: Stand::Broken, doing: t!("Bruh se cerró a mitad").into(), go_on: true }),
        // With no quota the same one cannot go on, but another can.
        Some(Half::Halted) => Some(Rest { stand: Stand::Broken, doing: t!("Se quedó sin cuota o sin sesión").into(), go_on: !spent }),
        Some(Half::Stopped) => (age < STOPPED).then(|| Rest { stand: Stand::Stopped, doing: t!("Detenido").into(), go_on: true }),
        None if !news || last.mine => None,
        None if last.failed => Some(Rest { stand: Stand::Broken, doing: line(&last.text), go_on: false }),
        None => Some(Rest { stand: Stand::Done, doing: line(&last.text), go_on: false }),
    }
}

fn chat(s: &State, c: &Chat, now: f64, spent: &[Client]) -> Option<Row> {
    let live = s.live.get(&c.id);
    let last = c.items.last()?;
    let engine = match live { Some(l) if l.engine != Engine::default() => l.engine.clone(), _ if c.engine.automatic() => Engine::new(last.client.unwrap_or(c.engine.client), &last.model, ""), _ => c.engine.clone() };
    let asks = s.approvals.iter().find(|a| a.chat == c.id && !a.id.starts_with(PASS));
    let title = if c.title.trim().is_empty() { t!("Conversación nueva").to_owned() } else { c.title.clone() };
    let task = c.items.iter().rev().find(|i| i.mine && !i.auto).map(|i| line(&i.text)).unwrap_or_default();
    let base = Row {
        who: Who::Chat(c.id.clone()), queued: None, task: if told(&title, &task) { String::new() } else { task }, name: title, place: place(c.project.as_deref()), tokens: 0,
        clock: live.map_or(Clock::Ago(last.created), |l| Clock::Since(l.started)), stand: Stand::Working, doing: String::new(),
        can: Can { stop: live.is_some(), tell: true, go_on: false, models: s.may_give(&c.id, false), agents: s.may_give(&c.id, true) && !s.crew.members.is_empty(), drop: false }, engine,
    };
    if let Some(to) = s.passing.get(&c.id) { return Some(passing(base, to)); }
    if let Some(a) = asks { return Some(Row { stand: Stand::Asks, doing: wants(a), ..base }); }
    if let Some(l) = live { return Some(Row { doing: if l.phase.is_empty() { at(&l.steps, &l.draft) } else { shown(&l.phase) }, ..base }); }
    // It goes on by itself when there is quota again: nobody is needed.
    if c.wake.is_some() || c.goal.as_ref().is_some_and(|g| g.state == goal::State::Waiting) {
        return Some(Row { stand: Stand::Waiting, doing: t!("Sigue cuando vuelva la cuota").into(), ..base });
    }
    if let Some(d) = s.awaits_user(&c.id) { return Some(Row { stand: Stand::Asks, doing: line(&d.title), ..base }); }
    let half = s.half_way(&c.id);
    let how = rest(half, last, c.news, now, half == Some(Half::Halted) && spent.contains(&base.engine.client))?;
    Some(Row { stand: how.stand, doing: how.doing, can: Can { go_on: how.go_on, ..base.can }, ..base })
}
/// Whether the title of a conversation is its first message, cut: saying both would be saying it twice.
fn told(title: &str, task: &str) -> bool {
    let plain = |t: &str| t.trim_end_matches(['…', '.', ' ']).to_lowercase();
    let (title, task) = (plain(title), plain(task));
    !title.is_empty() && task.starts_with(&title) && task.chars().count() < title.chars().count() + 24
}
fn message(c: &Chat, e: &Extra) -> Row {
    let title = if c.title.trim().is_empty() { t!("Conversación nueva").to_owned() } else { c.title.clone() };
    let words = if e.text.trim().is_empty() { t!("Mira lo que adjunto.").to_owned() } else { line(&e.text) };
    Row { who: Who::Chat(c.id.clone()), queued: Some(e.id.clone()), name: title, engine: c.engine.clone(), task: words, doing: t!("En cola").into(), place: place(c.project.as_deref()), clock: Clock::None, tokens: 0, stand: Stand::Waiting, can: Can { drop: true, ..Can::default() } }
}

fn named(m: &bruh_core::crew::Member, who: &str) -> Row {
    let p = &m.profile;
    Row { who: Who::Agent(who.to_owned()), queued: None, name: p.name.clone(), engine: Engine::new(p.client, &p.model, &p.effort), task: String::new(), doing: String::new(), place: place(p.folder.as_deref()), clock: Clock::None, tokens: 0, stand: Stand::Working, can: Can::default() }
}
fn agent(s: &State, m: &bruh_core::crew::Member, at_place: &str, who: &str, now: f64, spent: &[Client]) -> Option<Row> {
    let run = s.crew.live.get(at_place);
    let items = m.log(at_place);
    let last = items.last();
    let asks = s.approvals.iter().find(|a| of_agent(a) == Some(at_place) && !a.id.starts_with(PASS));
    // What it goes on with is not told by the words it goes on with.
    let task = run.map(|r| r.task.about().to_owned()).filter(|t| !bruh_core::handed(t)).or_else(|| items.iter().rev().find(|i| i.mine && !bruh_core::handed(&i.text)).map(|i| i.text.clone())).unwrap_or_default();
    let base = Row {
        task: line(&task), clock: run.map(|r| Clock::Since(r.started)).or(last.map(|i| Clock::Ago(i.created))).unwrap_or(Clock::None), tokens: run.map_or(0, |r| r.tokens),
        place: place(run.and_then(|r| r.task.folder.as_deref()).or(m.profile.folder.as_deref())),
        can: Can { stop: run.is_some(), tell: crew::routine_of(at_place).is_none(), go_on: false, models: s.may_give(who, false), agents: s.may_give(who, true) && s.crew.members.len() > 1, drop: false }, ..named(m, at_place)
    };
    if let Some(to) = s.passing.get(who) { return Some(passing(base, to)); }
    if let Some(a) = asks { return Some(Row { stand: Stand::Asks, doing: wants(a), ..base }); }
    if let Some(r) = run { return Some(Row { doing: at(&r.steps, &r.draft), ..base }); }
    if let Some(d) = s.awaits_user(who) { return Some(Row { stand: Stand::Asks, doing: line(&d.title), ..base }); }
    let half = s.half_way(who);
    let how = rest(half, last?, m.news > 0 && crew::talk_of(at_place).is_none(), now, half == Some(Half::Halted) && spent.contains(&m.profile.client))?;
    let tokens = if how.stand == Stand::Done { m.spent.last().map_or(0, |t| t.total()) } else { 0 };
    Some(Row { stand: how.stand, doing: how.doing, tokens, can: Can { go_on: how.go_on, ..base.can }, ..base })
}
/// Nothing can be done with one that is leaving what it had, until whoever takes it begins.
fn passing(row: Row, to: &str) -> Row { Row { stand: Stand::Passing, doing: tf!("Pasando a {name}…", name = to), can: Can::default(), ..row } }

fn helpers(s: &State, of: &str) -> Vec<Row> {
    let mut all: Vec<Row> = s.crew.helpers.of(of).iter().map(|h| helper(s, of, h)).collect();
    all.sort_by_key(|r| r.stand.group());
    all
}
fn helper(s: &State, of: &str, h: &Helper) -> Row {
    let asks = s.approvals.iter().find(|a| a.id.strip_prefix(PASS).is_some_and(|rest| rest.split('/').next() == Some(&h.id)));
    let again = Desk::may_restart(s, of, h);
    let stand = match h.state { _ if asks.is_some() => Stand::Asks, Ended::Working if h.waits.is_empty() => Stand::Working, Ended::Working => Stand::Waiting, Ended::Done => Stand::Done, Ended::Failed => Stand::Broken, Ended::Stopped => Stand::Stopped };
    // Its time is said apart: how it ended is what it answered.
    let ended = if h.working() || h.state == Ended::Stopped || !h.short.is_empty() { String::new() } else { line(&h.answer) };
    Row {
        who: Who::Helper(of.into(), h.id.clone()), queued: None, name: h.name.clone(), engine: h.engine.clone(), task: line(&h.task), doing: asks.map_or_else(|| if ended.is_empty() { shown(&h.doing()) } else { ended }, wants), place: String::new(),
        clock: if h.working() { if h.waits.is_empty() { Clock::Since(h.started) } else { Clock::None } } else { Clock::Took(h.seconds()) }, tokens: h.spent, stand,
        can: Can { stop: h.working(), tell: h.hears(), go_on: again, models: again || h.working(), agents: false, drop: false },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bruh_core::{crew::{Member, Profile, Run, Task}, desk::Live};

    const NOW: f64 = 2_000_000_000.0;
    fn said(text: &str, ago: f64) -> Item { Item { created: NOW - ago, text: text.into(), client: Some(Client::Claude), ..Item::default() } }
    fn mine(text: &str, ago: f64) -> Item { Item { mine: true, ..said(text, ago) } }
    fn talk(id: &str, items: Vec<Item>) -> Chat { Chat { id: id.into(), title: format!("Conversación {id}"), project: Some("/a/tienda".into()), engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), items, ..Chat::default() } }
    fn member(id: &str, items: Vec<Item>) -> Member { Member { profile: Profile { id: id.into(), name: id.into(), ..Profile::default() }, items, ..Member::default() } }
    fn live(ago: f64) -> Live { let mut l = Live::pretend("", vec![]); l.started = NOW - ago; l }
    fn run(text: &str, ago: f64) -> Run { let mut r = Run::pretend(Task { text: text.into(), folder: Some("/a/web".into()), ..Task::default() }, "", vec![]); r.started = NOW - ago; r }
    fn with(chats: Vec<Chat>) -> State { let mut s = State::default(); s.chats = chats; s }
    fn order(s: &State) -> Vec<(Group, String)> { gather(s, NOW, &[]).iter().map(|b| (b.group, match &b.head.queued { Some(q) => format!("{}+{q}", b.head.who.key()), None => b.head.who.key() })).collect() }

    #[test]
    fn nothing_at_work_is_nothing() {
        let s = with(vec![talk("a", vec![mine("hola", 9.0), said("Hola", 5.0)])]);
        assert!(gather(&s, NOW, &[]).is_empty() && count(&s) == (0, false));
    }
    #[test]
    fn what_needs_you_goes_first_and_then_who_began_before() {
        let mut s = State::default();
        s.chats = vec![talk("nueva", vec![mine("a", 20.0)]), talk("vieja", vec![mine("b", 90.0)]), talk("pide", vec![mine("c", 50.0)]),
            Chat { news: true, ..talk("lista", vec![mine("d", 300.0), said("Hecho.", 200.0)]) }, Chat { news: true, ..talk("fallo", vec![mine("e", 300.0), Item { failed: true, ..said("Sin red.", 100.0) }]) }];
        for (id, ago) in [("nueva", 20.0), ("vieja", 90.0), ("pide", 50.0)] { s.live.insert(id.into(), live(ago)); }
        s.approvals = vec![Approval { id: "x".into(), chat: "pide".into(), title: "¿Ejecutar cargo test?".into(), ..Approval::default() }];
        s.queue.insert("nueva".into(), vec![Extra { id: "q1".into(), text: "y luego esto".into(), ..Extra::default() }]);
        s.crew.members = vec![member("ana", vec![mine("Busca el fallo", 60.0)])];
        s.crew.live.insert("ana".into(), run("Busca el fallo", 60.0));
        s.crew.waiting.insert("ana".into(), [Task { id: "t1".into(), text: "Y después sube".into(), ..Task::default() }].into());
        use Group::*;
        assert_eq!(order(&s), [(Needs, "pide"), (Needs, "fallo"), (Working, "vieja"), (Working, "agente:ana"), (Working, "nueva"), (Waiting, "nueva+q1"), (Waiting, "agente:ana+t1"), (Done, "lista")].map(|(g, w)| (g, w.to_owned())));
        let all = gather(&s, NOW, &[]);
        assert_eq!((all[0].head.doing.as_str(), all[1].head.doing.as_str(), all[1].head.can.stop), ("¿Ejecutar cargo test?", "Sin red.", false));
        assert_eq!((all[3].head.place.as_str(), all[2].head.place.as_str(), all[3].head.clock), ("web", "tienda", Clock::Since(NOW - 60.0)));
        assert_eq!((count(&s), running(&all)), ((4, true), 4));
    }
    #[test]
    fn what_was_left_for_the_user_needs_them_until_it_is_settled() {
        use bruh_core::pace::{Duty, On, Stage};
        // Said long ago and already read: it still waits.
        let mut s = with(vec![talk("a", vec![mine("hola", 900_000.0), said("Falta tu sí.", 890_000.0)])]);
        s.pace.duties = vec![Duty { id: "d".into(), list: "a".into(), title: "Aprobar el texto".into(), state: Stage::Waiting, on: On::User, ..Duty::default() }];
        let all = gather(&s, NOW, &[]);
        assert_eq!((all[0].group, all[0].head.doing.as_str()), (Group::Needs, "Aprobar el texto"));
        s.pace.duties[0].state = Stage::Done;
        assert!(gather(&s, NOW, &[]).is_empty());
    }
    #[test]
    fn an_automation_is_told_by_its_name_beside_what_its_agent_does() {
        let mut s = State::default();
        s.crew.members = vec![member("ana", vec![mine("Busca el fallo", 60.0)])];
        s.crew.live.insert("ana".into(), run("Busca el fallo", 60.0));
        let mut one = run("Revisa Gmail en busca de gastos. Pasos obligatorios: 1.", 30.0);
        (one.task.title, one.task.routine) = ("Gastos".into(), Some("r".into()));
        s.crew.live.insert(crew::spot("ana", "r"), one);
        let all = gather(&s, NOW, &[]);
        assert_eq!(all.iter().map(|b| (b.head.task.as_str(), b.head.can.stop, b.head.can.tell)).collect::<Vec<_>>(), [("Busca el fallo", true, true), ("Gastos", true, false)]);
    }
    #[test]
    fn a_helper_goes_under_who_put_it_to_work_and_its_question_brings_both_up() {
        let mut s = with(vec![talk("a", vec![mine("reparte esto", 9.0)])]);
        s.live.insert("a".into(), live(9.0));
        let engine = Engine::new(Client::Codex, "gpt-6.2-sol", "");
        let (one, mut two) = (Helper::pretend("Pruebas", "Corre las pruebas", engine.clone()), Helper::pretend("Guía", "Revisa la guía", engine));
        (two.state, two.ended) = (Ended::Done, Some(two.started + 4.0));
        let id = one.id.clone();
        s.crew.helpers.working.insert("a".into(), vec![two, one]);
        let all = gather(&s, NOW, &[]);
        assert_eq!((all.len(), all[0].group), (1, Group::Working));
        assert_eq!(all[0].under.iter().map(|r| (r.name.as_str(), r.stand, r.can.stop, r.can.models)).collect::<Vec<_>>(), [("Pruebas", Stand::Working, true, true), ("Guía", Stand::Done, false, false)]);
        s.approvals = vec![Approval { id: format!("{PASS}{id}/7"), chat: "a".into(), title: "¿Instalar?".into(), ..Approval::default() }];
        let all = gather(&s, NOW, &[]);
        assert_eq!((all[0].group, all[0].head.stand, all[0].under[0].stand, all[0].under[0].doing.as_str()), (Group::Needs, Stand::Working, Stand::Asks, "¿Instalar?"));
    }
    #[test]
    fn what_was_left_half_way_offers_only_what_works() {
        let mut s = State::default();
        s.chats = vec![talk("cortada", vec![mine("a", 60.0), Item { cut: true, ..said("Bruh se cerró", 50.0) }]), talk("sin cuota", vec![mine("b", 60.0), Item { halted: true, failed: true, ..said("Sin cuota", 40.0) }]),
            talk("parada", vec![mine("c", 60.0), Item { stopped: true, ..said("Detenido.", 30.0) }]), talk("de ayer", vec![mine("d", 9_000.0), Item { stopped: true, ..said("Detenido.", 8_000.0) }])];
        let all = gather(&s, NOW, &[Client::Claude]);
        let seen: Vec<_> = all.iter().map(|b| (b.head.who.key(), b.group, b.head.can.go_on, b.head.can.models, b.head.can.agents, b.head.can.stop)).collect();
        // Nobody to give it to but another model; and the one with no quota only goes on with another.
        assert_eq!(seen, [("sin cuota".into(), Group::Needs, false, true, false, false), ("cortada".into(), Group::Needs, true, true, false, false), ("parada".into(), Group::Waiting, true, true, false, false)]);
        assert!(gather(&s, NOW, &[])[0].head.can.go_on);
        s.passing.insert("parada".into(), "Sonnet 5.6".into());
        let all = gather(&s, NOW, &[]);
        let one = all.iter().find(|b| b.head.who.key() == "parada").unwrap();
        assert_eq!((one.group, one.head.doing.as_str(), one.head.can), (Group::Working, "Pasando a Sonnet 5.6…", Can::default()));
    }
    #[test]
    fn a_title_that_is_the_task_is_said_once() {
        assert!(told("Revisa el proyecto…", "Revisa el proyecto con dos agentes") && told("Hola", "hola."));
        assert!(!told("Pagos", "Arregla el cobro doble") && !told("Revisa", "Revisa todo lo que cambió ayer en la tienda y cuéntame"));
    }
    #[test]
    fn the_question_beside_another_is_not_here() {
        let mut s = with(vec![Chat { aside: Some(Default::default()), ..talk("al lado", vec![mine("a", 1.0)]) }]);
        s.live.insert("al lado".into(), live(1.0));
        assert!(gather(&s, NOW, &[]).is_empty() && count(&s) == (0, false));
    }
}
