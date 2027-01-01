//! Who is at work, as the notch tells it: the conversations with a turn, the agents of the user and the helpers they launched. A
//! round begins with the first of them and lasts until the last one ends, so that what ends stays in its row with a tick.
use crate::{room::Room, speech::matrix::Shape};
use bruh_core::{crew::{ASKS, helpers::State as Ended}, desk::{State, Status}, model::{Client, Step}, todo};
use bruh_link::words;
use std::collections::HashSet;

/// How long a round that is over stays in sight, and how long one that ended keeps its row while others go on.
pub const LINGER: f64 = 9.0;
const KEPT: f64 = 900.0;
/// The most a phone is told of: it shows fewer, and counts.
const TOLD: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage { Working, /** It cannot go on until someone answers. */ Waiting, Done, Failed }
impl Stage { pub fn busy(self) -> bool { matches!(self, Stage::Working | Stage::Waiting) } }

/// Where a click on a row leads.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Place { Chat(String), Agent(String), /** Its conversation, and the helper. */ Helper(String, String) }

/// What one is at in a single word, short enough for the wing beside the camera, and the form of its matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Act { pub shape: Shape, pub word: &'static str }
impl Act {
    /// `writes` is that it writes its answer and not a file.
    pub fn new(shape: Shape, writes: bool) -> Act {
        Act { shape, word: match shape {
            Shape::Thinking => t!("Pensando"), Shape::Reading => t!("Leyendo"), Shape::Searching => t!("Buscando"), Shape::Running => t!("Ejecutando"),
            Shape::Making if writes => t!("Escribiendo"), Shape::Making => t!("Editando"),
            Shape::Helping => t!("Trabajando"), Shape::Waiting => t!("Te toca"), Shape::Packing => t!("Resumiendo"),
        } }
    }
    fn of(steps: &[Step], draft: &str, doing: &str, asking: bool) -> Act { Act::new(Shape::from_activity(steps, draft, doing, false, asking), !runs(steps)) }
}
impl Default for Act { fn default() -> Act { Act::new(Shape::Thinking, false) } }
fn runs(steps: &[Step]) -> bool { steps.iter().any(|s| s.running) }

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub place: Place, pub title: String,
    /// «Claude · tienda-web».
    pub who: String, pub client: Client, pub stage: Stage,
    /// How much of its list of steps is done; nothing for who keeps no list.
    pub share: Option<f32>,
    /// What it is at now, in a few words, and whether it can be stopped from here.
    pub doing: String, pub stops: bool, pub act: Act,
    /// Seconds since 1970.
    pub began: f64, pub ended: f64,
    /// Once it is over, what it came to in a sentence, with nothing private in it. Empty when it said nothing worth a line.
    pub gist: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Round {
    pub jobs: Vec<Job>,
    /// When the last one ended; 0 while someone works.
    pub over: f64,
}
impl Round {
    pub fn is_empty(&self) -> bool { self.jobs.is_empty() }
    /// The ones that ended, well or badly.
    pub fn done(&self) -> usize { self.jobs.iter().filter(|j| !j.stage.busy()).count() }
    pub fn count(&self, stage: Stage) -> usize { self.jobs.iter().filter(|j| j.stage == stage).count() }
    pub fn began(&self) -> f64 { self.jobs.iter().map(|j| j.began).fold(f64::MAX, f64::min) }
    /// The time of the round, which stops with it.
    pub fn seconds(&self, now: f64) -> f64 { if self.is_empty() { 0.0 } else { (if self.over > 0.0 { self.over } else { now } - self.began()).max(0.0) } }
    pub fn spent(&self, now: f64) -> bool { self.over > 0.0 && now - self.over > LINGER }
    /// The one to look at once all are over: the last conversation or agent to fail, or else the last to end. A helper answers to
    /// its conversation.
    pub fn last(&self) -> Option<&Job> { self.last_of(|_| true) }
    /// The same among some of them.
    pub fn last_of(&self, among: impl Fn(&Job) -> bool) -> Option<&Job> {
        if self.over <= 0.0 { return None; }
        let failed = |j: &Job| j.stage == Stage::Failed;
        self.jobs.iter().filter(|j| !matches!(j.place, Place::Helper(..)) && among(j)).max_by(|a, b| failed(a).cmp(&failed(b)).then(a.ended.total_cmp(&b.ended)))
    }
    /// Whether it is told as failed once over, as the card tells it: a helper that failed has its row, and its conversation may have
    /// ended well without it.
    pub fn failed(&self) -> bool { self.last().is_some_and(|j| j.stage == Stage::Failed) }
    /// What the closed island says is being done: who waits for the user first, and else the first that began. A helper only speaks when
    /// nobody else is at work, as it answers to its conversation.
    pub fn act(&self) -> Option<Act> {
        let busy = || self.jobs.iter().filter(|j| j.stage.busy());
        busy().find(|j| j.stage == Stage::Waiting).or_else(|| busy().find(|j| !matches!(j.place, Place::Helper(..)))).or_else(|| busy().next()).map(|j| j.act)
    }
    /// What is at work now. `outcome` says how one that is no longer there ended, or nothing when it is gone or was stopped.
    pub fn take(&mut self, busy: Vec<Job>, now: f64, outcome: impl Fn(&Place) -> Option<Stage>) {
        // What begins after a round is over begins another.
        if self.over > 0.0 && !busy.is_empty() { *self = Round::default(); }
        self.jobs.retain_mut(|job| {
            if let Some(new) = busy.iter().find(|b| b.place == job.place) { *job = new.clone(); return true; }
            if job.stage.busy() {
                let Some(stage) = outcome(&job.place) else { return false };
                (job.stage, job.ended, job.share, job.stops) = (stage, now, None, false);
                job.doing.clear();
            }
            self.over > 0.0 || now - job.ended < KEPT
        });
        for job in busy { if !self.jobs.iter().any(|j| j.place == job.place) { self.jobs.push(job); } }
        if self.jobs.iter().any(|j| j.stage.busy()) { self.over = 0.0; }
        else if self.over <= 0.0 { self.over = self.jobs.iter().map(|j| j.ended).fold(0.0, f64::max); }
    }
}

/// «1:07», and with hours «1:02:33».
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
/// The marks that go on the closed island, each client once and in the order they came, and how many more there are.
pub fn marks(round: &Round) -> (Vec<Client>, usize) {
    let busy: Vec<&Job> = if round.over > 0.0 { round.jobs.iter().collect() } else { round.jobs.iter().filter(|j| j.stage.busy()).collect() };
    let mut all: Vec<Client> = vec![];
    for job in &busy { if all.len() < 2 && !all.contains(&job.client) { all.push(job.client); } }
    let more = busy.len() - all.len();
    (all, more)
}
/// The letters both lines begin with and the ones both end with: what stays still when one takes the place of the other. When
/// they are not as long, the end would have to slide, so only the beginning counts.
pub fn alike(old: &[char], new: &[char]) -> (usize, usize) {
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    if old.len() != new.len() { return (head, 0); }
    (head, old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| a == b).count())
}

/// What a turn is at: its last step while it runs, or that it writes or thinks.
pub(crate) fn at(steps: &[Step], draft: &str) -> String {
    match steps.iter().rev().find(|s| s.running) {
        Some(step) if step.title.trim().is_empty() => bruh_lang::tr(step.doing()).into(),
        Some(step) => crate::speech::shown(&step.title),
        None if draft.is_empty() => t!("Pensando").into(),
        None => t!("Escribiendo").into(),
    }
}
/// All that works now, the first to begin first.
fn busy(s: &State) -> Vec<Job> {
    let mut all = vec![];
    let asked = |id: &str| s.approvals.iter().any(|a| a.chat == id);
    let place = |project: Option<&str>, who: &str| match project.map(crate::remote::name_of).filter(|n| !n.is_empty()) { Some(name) => format!("{who} · {name}"), None => who.to_owned() };
    // A conversation also works while an agent it asked does.
    let chats: HashSet<&str> = s.live.keys().map(String::as_str).chain(s.crew.live.values().filter_map(|r| r.task.talk.as_deref())).collect();
    for id in chats {
        let Some(chat) = s.chat(id).filter(|c| c.aside.is_none()) else { continue };
        let live = s.live.get(id);
        let client = live.map_or(chat.engine.client, |l| l.engine.client);
        let began = live.map(|l| l.started).or_else(|| s.crew.live.values().filter(|r| r.task.talk.as_deref() == Some(id)).map(|r| r.started).min_by(f64::total_cmp)).unwrap_or_default();
        let title = if chat.title.trim().is_empty() { t!("Conversación nueva").to_owned() } else { chat.title.clone() };
        all.push(Job { place: Place::Chat(id.into()), title, who: place(chat.project.as_deref(), client.brand()), client, stage: if asked(id) { Stage::Waiting } else { Stage::Working }, share: s.todos.get(id).filter(|l| !l.is_empty()).map(|l| todo::share(l) as f32), doing: if asked(id) { t!("Te espera").into() } else { live.map(|l| at(&l.steps, &l.draft)).unwrap_or_default() }, stops: live.is_some(), act: Act::new(Shape::from_chat(s, id), !live.is_some_and(|l| runs(&l.steps))), began, ended: 0.0, gist: String::new() });
        for h in s.crew.helpers.of(id).iter().filter(|h| h.working()) {
            all.push(Job { place: Place::Helper(id.into(), h.id.clone()), title: h.name.clone(), who: place(None, &h.engine.name()), client: h.engine.client, stage: Stage::Working, share: None, doing: crate::speech::shown(&h.doing()), stops: true, act: Act::of(&h.steps, &h.draft, &h.doing(), false), began: h.started, ended: 0.0, gist: String::new() });
        }
    }
    for (id, run) in &s.crew.live {
        let Some(m) = s.crew.member(id) else { continue };
        all.push(Job { place: Place::Agent(id.clone()), title: m.profile.name.clone(), who: place(run.task.folder.as_deref(), m.profile.client.brand()), client: m.profile.client, stage: if asked(&format!("{ASKS}{id}")) { Stage::Waiting } else { Stage::Working }, share: None, doing: if asked(&format!("{ASKS}{id}")) { t!("Te espera").into() } else { at(&run.steps, &run.draft) }, stops: true, act: Act::of(&run.steps, &run.draft, run.activity(), asked(&format!("{ASKS}{id}"))), began: run.started, ended: 0.0, gist: String::new() });
        // The ones it asked for help are listed as those of a conversation are.
        let who = format!("{ASKS}{id}");
        for h in s.crew.helpers.of(&who).iter().filter(|h| h.working()) {
            all.push(Job { place: Place::Helper(who.clone(), h.id.clone()), title: h.name.clone(), who: place(None, &h.engine.name()), client: h.engine.client, stage: Stage::Working, share: None, doing: crate::speech::shown(&h.doing()), stops: true, act: Act::of(&h.steps, &h.draft, &h.doing(), false), began: h.started, ended: 0.0, gist: String::new() });
        }
    }
    // Two that begin together keep one order, whatever the map says.
    all.sort_by(|a, b| a.began.total_cmp(&b.began).then_with(|| a.title.cmp(&b.title)));
    all
}
fn outcome(s: &State, place: &Place) -> Option<Stage> {
    match place {
        Place::Chat(id) => { let chat = s.chat(id)?; Some(if s.status_of(chat) == Status::Failed || chat.items.last().is_some_and(|i| i.failed) { Stage::Failed } else { Stage::Done }) }
        Place::Agent(id) => Some(if s.crew.member(id)?.ended(id).is_some_and(|i| i.failed) { Stage::Failed } else { Stage::Done }),
        Place::Helper(_, id) => match s.crew.helpers.find(id)?.1.state { Ended::Done => Some(Stage::Done), Ended::Failed => Some(Stage::Failed), Ended::Stopped | Ended::Working => None },
    }
}
/// What it came to. Why one failed can hold paths, commands or keys, so that is only told in its conversation.
fn gist(s: &State, job: &Job) -> String {
    if job.stage == Stage::Failed { return t!("Mira qué pasó en el chat.").into(); }
    let last = match &job.place { Place::Chat(id) => s.chat(id).and_then(|c| c.items.last()), Place::Agent(id) => s.crew.member(id).and_then(|m| m.ended(id)), Place::Helper(..) => None };
    last.filter(|i| !i.mine && !i.failed && !i.stopped).map(|i| discreet(&i.text)).unwrap_or_default()
}
/// The first sentence of an answer for whoever looks at the screen: no code, keys, cards or addresses of mail, and of a link or a
/// path only where it goes. It is covered before it is cut, as half a key would no longer look like one.
pub(crate) fn discreet(answer: &str) -> String {
    use regex::Regex;
    use std::sync::LazyLock;
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)\b[a-z][a-z0-9+.\-]*://(?:[^/\s@)>"']*@)?([^/\s?#)>"'`]*)[^\s)>"'`]*"#).expect("a fixed pattern"));
    static MAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\w.+\-]+@[\w\-]+(?:\.[\w\-]+)+").expect("a fixed pattern"));
    static PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(^|[\s(`"'])(?:~|[A-Za-z]:)?(?:[/\\][^/\\\s)`"']+)+[/\\]([^/\\\s)`"']+)"#).expect("a fixed pattern"));
    let mut code = false;
    let words: Vec<&str> = answer.lines().filter(|l| { let fence = l.trim_start().starts_with("```"); code ^= fence; !fence && !code }).collect();
    let safe = bruh_hands::discretion::clean(&bruh_core::review::veiled(&words.join("\n")));
    let safe = MAIL.replace_all(&safe, "•••");
    let safe = LINK.replace_all(&safe, "$1");
    let short = crate::float::gist(&PATH.replace_all(&safe, "$1$2"));
    // A line that is all covered, or only marks, tells nothing.
    if short.chars().any(char::is_alphanumeric) { short } else { String::new() }
}
/// Brings the round up to date. The window hears of every piece of an answer, so what is asked here is little.
pub fn follow(room: &Room, round: &mut Round) {
    let now = bruh_core::model::now();
    room.desk.read(|s| {
        let busy = busy(s);
        if busy.is_empty() && round.is_empty() { return; }
        round.take(busy, now, |place| outcome(s, place));
        // Only the card tells it, and there is none until all are over.
        if round.over > 0.0 { for job in round.jobs.iter_mut().filter(|j| j.gist.is_empty()) { job.gist = gist(s, job); } }
    });
    if round.spent(now) { *round = Round::default(); }
}
/// Whether the user has it in front already, and so needs nobody to say it ended.
pub fn seen(room: &Room, place: &Place) -> bool {
    match place {
        Place::Chat(id) => room.desk.read(|s| s.chat(id).is_none_or(|c| !c.news)) || crate::callcard::chat_open(room) && room.chat.as_ref() == Some(id),
        Place::Agent(id) => crate::callcard::chat_open(room) && room.parts.crew.at == crate::crew::At::Chat(crate::crew::front(id)),
        Place::Helper(..) => true,
    }
}
/// The same for the phone, with a share it can tell apart.
pub fn told(round: &Round) -> Option<words::Round> {
    if round.is_empty() { return None; }
    Some(words::Round {
        began: round.began() as u64, over: round.over as u64,
        jobs: round.jobs.iter().take(TOLD).map(|j| {
            let (id, talk) = match &j.place { Place::Chat(id) => (id.clone(), id.clone()), Place::Agent(id) => { let id = format!("{ASKS}{id}"); (id.clone(), id) } Place::Helper(chat, id) => (id.clone(), chat.clone()) };
            words::Job { id, talk, title: j.title.clone(), place: j.who.clone(), client: j.client.command().into(), share: j.share.map(|s| (s * 100.0).round() / 100.0), failed: j.stage == Stage::Failed,
                status: match j.stage { Stage::Working => words::Status::Working, Stage::Waiting => words::Status::Needs, _ => words::Status::Ready } }
        }).collect(),
    })
}
