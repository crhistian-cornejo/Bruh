//! Everything Bruh has in hand: the conversations, the ones at work, what waits for the user and what starts by itself.
//! The window only shows it. Each turn has a thread of its own, and nothing slow happens while the state is held.
use crate::{Done, archive::{self, Archived}, crew::ASKS, clients::{self, Ask, Bill, End, Heard, Kept}, connectors::{self, Connections, Connector}, crew::{Crew, helpers}, door::{Door, Page, Pass, Part}, events, git, goal::{self, Goal}, hand::{Extra, Hand, noticed}, intent, model::*, pull, reply, routine::{Autos, Routine, When, cloud::CARD}, snapshot::{self, Album}, store, text, worktree};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
mod acts;
mod ahead;
mod aside;
mod autofix;
pub(crate) mod automate;
pub(crate) mod brief;
mod canvas;
pub mod claims;
mod company;
mod copies;
pub(crate) mod craft;
mod files;
pub(crate) mod flight;
mod forks;
mod light;
pub mod jobs;
mod organize;
pub(crate) mod console;
pub(crate) mod pace;
pub mod pass;
mod people;
mod plan;
mod prepare;
mod prompts;
mod question;
mod secret;
mod instabox;
mod researched;
mod ship;
pub mod sites;
mod spaces;
mod starts;
mod talk;
mod tasks;
#[cfg(test)]
mod tests;
mod threads;
mod turn;
mod versions;
mod results;
pub use results::{Erased, Fate};
mod wait;
pub use files::Sieve;
pub(crate) use files::{ARTIFACT, HINT as FILES, PAPERS, joined, paged};
pub(crate) use turn::Draft;
use crate::{compact::SumUp, skills::Skill};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}, time::Duration};
pub use brief::title;
use brief::*;

/// Who asks through the door when it is the terminal of the user.
pub(crate) const CONSOLE: &str = "terminal:";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub git: git::Options,
    pub projects: Vec<String>, pub engine: Engine, pub access: Access, pub apart: bool, pub project: Option<String>, pub quiet: bool,
    /// Auto-compact threshold as a percentage of the context window (0 = disabled, default 85%). See `sums`.
    pub autocompact: u8,
    /// That percentage was chosen: the one it is born with leaves it to each client.
    pub autocompact_set: bool,
    /// What was cut because Bruh closed or fell goes on by itself when it opens.
    pub revive: bool,
    /// What stopped for lack of quota goes on by itself when it comes back, also with no goal.
    pub await_quota: bool,
    /// The user speaks with the agents from a terminal too.
    pub terminal: bool,
    /// What leaves a copy of each project ready, as the user wrote it, and the scripts of repositories he let run, whole: with
    /// another word in them they are asked again.
    pub setup: HashMap<String, String>, pub scripts: HashMap<String, String>,
    /// Thousands of tokens that the agents of one task may spend among them all. 0 is no limit.
    pub crew_cap: u64,
    /// Other accounts of Claude and ChatGPT, and whether one without quota gives way to the next by itself.
    pub people: Vec<crate::people::Account>, pub take_turns: bool,
    /// The account the user chose, while another has its turn because it ran out, and when it has quota again.
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub lent: HashMap<Client, (String, f64)>,
    pub science: crate::science::Science,
    /// How much the head of each model holds, as its client last said it. See `Desk::head_of`.
    pub heads: HashMap<String, u64>,
    /// The folders kept as workspaces though they have no conversation, and where a new one is made.
    pub spaces: Vec<String>, pub nest: String,
}
impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { git: Default::default(), projects: vec![], engine: Engine::default(), access: Access::Auto, apart: true, project: None, quiet: false, autocompact: crate::compact::DEFAULT_THRESHOLD_PCT, autocompact_set: false, revive: true, await_quota: false, terminal: false, setup: HashMap::new(), scripts: HashMap::new(), crew_cap: 0, people: vec![], take_turns: false, lent: HashMap::new(), science: Default::default(), heads: HashMap::new(), spaces: vec![], nest: String::new() }
    }
}
impl Prefs {
    /// The account of that client that answers now: nothing for the usual one.
    pub fn account(&self, client: Client) -> String { self.people.iter().find(|a| a.client == client && a.on).map(|a| a.id.clone()).unwrap_or_default() }
    pub fn sums(&self) -> SumUp {
        match self.autocompact { 0 => SumUp::Never, crate::compact::DEFAULT_THRESHOLD_PCT if !self.autocompact_set => SumUp::Auto, part => SumUp::At(part) }
    }
    pub fn sum_at(&mut self, when: SumUp) {
        (self.autocompact, self.autocompact_set) = match when { SumUp::Never => (0, true), SumUp::Auto => (crate::compact::DEFAULT_THRESHOLD_PCT, false), SumUp::At(part) => (part, true) };
    }
}

/// A conversation at work.
#[derive(Clone)]
pub struct Live {
    pub turn: String, pub started: f64, pub draft: String, pub steps: Vec<Step>, pub phase: String,
    /// Its client does not answer and is asked again: which try it is, in words. It goes before anything else it could be doing.
    pub trying: String,
    pub hand: Arc<Hand>, pub(crate) folder: PathBuf, writes: bool,
    /// It may change its folder in this turn.
    writable: bool,
    /// Its message asks to change files, or follows one that did: not only that it could.
    edits: bool,
    /// Another conversation has worked in its folder since it began, though it may be over by now.
    mixed: bool,
    /// The same of anyone, agents too: not all that is new there came out of this turn.
    met: bool,
    /// Who is answering this one.
    pub engine: Engine,
    /// It repairs the checks of its pull request, so what it changes goes up when it ends.
    repair: bool,
    /// True while manual, automatic, or provider-native context compaction is running.
    pub compacting: bool,
    /// Its client summed up in this turn: what filled its head before and after the last time.
    pub(crate) summed: Option<(u64, u64)>,
    /// What it takes to go on with it if Bruh closes.
    pub(crate) flown: flight::Flown,
    /// What it and its helpers are putting on the canvas, before each is whole.
    pub sketches: Vec<crate::sketch::Sketch>,
    /// The searches another did for this turn, which its client does not tell when it ends.
    pub(crate) found: Vec<Step>,
}
impl Live {
    pub(crate) fn sketched(&mut self, sketch: crate::sketch::Sketch, over: bool) {
        self.sketches.retain(|s| s.id != sketch.id);
        // Whole, it is still what is drawn until its tool does it.
        self.sketches.push(sketch);
        if over && self.sketches.len() > 6 { self.sketches.remove(0); }
    }
    /// What it does, in words, when it is not one of its steps: asking again goes first.
    pub fn doing(&self) -> &str { if self.trying.is_empty() { &self.phase } else { &self.trying } }
    /// The session its client opened, once it says it.
    pub fn flown_session(&self) -> Option<&str> { self.flown.session.as_deref() }
    /// A turn that no client runs, for the screenshots.
    pub fn pretend(draft: &str, steps: Vec<Step>) -> Live { Live { turn: "pretend".into(), started: now() - 3.0, draft: draft.into(), steps, sketches: vec![], found: vec![], phase: String::new(), hand: Arc::default(), folder: PathBuf::new(), writes: false, writable: false, edits: false, engine: Engine::default(), repair: false, mixed: false, met: false, compacting: false, summed: None, trying: String::new(), flown: Default::default() } }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Status { Working, Waiting, Ready, Failed, Idle }

#[derive(Default)]
pub struct State {
    pub chats: Vec<Chat>, pub live: HashMap<String, Live>, pub approvals: Vec<Approval>, pub routines: Vec<Routine>, pub plans: HashMap<Client, Plan>,
    pub queue: HashMap<String, Vec<Extra>>, pub prefs: Prefs, dirty: HashSet<String>, settings: bool, gone: Vec<String>,
    /// What the user added to a turn at work and the model has not read yet, by conversation, or by agent with `ASKS`.
    pub adding: HashMap<String, Vec<Extra>>,
    /// Ephemeral quick replies answered while a turn is working (by conversation id; never pollutes `Chat::items`).
    pub quick: HashMap<String, Vec<crate::quick::QuickReply>>,
    /// Ephemeral contextual prompt suggestions cached per idle conversation (by conversation id).
    pub prompts: HashMap<String, crate::prompts::ThreadPrompts>,
    /// What was waiting when the user stopped the turn. It goes back to where he writes.
    pub back: HashMap<String, Vec<Extra>>,
    /// The agents of the user and the helpers at work.
    pub crew: Crew,
    /// The alarms, what is pending and the rounds (`pace`).
    pub pace: crate::pace::Pace,
    /// Who has the one computer of the cloud, who waits for it and who asked to go first (`instabox`).
    pub instabox: crate::instabox::Turns,
    /// What the automations are doing.
    pub(crate) autos: Autos,
    /// Conversations whose next turn only looks, whatever their access.
    only_look: HashSet<String>,
    /// Conversations driven by a remote peer link (`linkFence`): blocked from pivoting into outbound peer links.
    fenced: HashSet<String>,
    /// Conversations whose next turn was said aloud in a call, and its answer is read back.
    said: HashMap<String, String>,
    /// The list of steps of each conversation, while it works and a moment after it ends.
    pub todos: HashMap<String, Vec<crate::todo::Todo>>,
    /// What each conversation or agent at work has handed over, to be seen while it works.
    pub handed: HashMap<String, Vec<String>>,
    /// What is being downloaded for each one, and what did not come, with why, until it is told.
    pub coming: HashMap<String, Vec<crate::coming::Coming>>,
    missed: HashMap<String, Vec<(String, String)>>,
    /// The turns that were cut the last time and have not gone on, by conversation, or by agent with `ASKS`.
    pub(crate) cuts: HashMap<String, flight::Cut>,
    /// The conversations, or agents with `ASKS`, that are leaving what they had in hand, and the name of who takes it.
    pub passing: HashMap<String, String>,
    /// What went wrong as a copy was made ready, until its model is told.
    unready: HashMap<String, String>,
    /// Who the user already said may work beside whom in the same folder.
    beside: HashSet<(String, String)>,
    /// The threads proposed by the answer being written.
    pub offers: HashMap<String, Vec<Offer>>,
    /// The commands that go on by themselves, and the last ones that ended.
    pub jobs: Vec<jobs::Job>,
    /// Which of them are written down as owed, each with whether it was at work; and that what comes after is only Bruh closing.
    pub(crate) jobs_kept: Vec<(String, bool)>, pub(crate) jobs_shut: bool,
    /// Compressed conversations kept out of active memory (`archivadas/`).
    pub archived: Arc<Vec<Archived>>,
    /// Monotonically increasing version bumped whenever `archived` changes.
    pub archived_version: u64,
    /// Consecutive auto-compact failures per conversation (circuit breaker).
    compact_fails: HashMap<String, u8>,
    /// Conversations whose turn was stopped to go on at once with the first thing that waits.
    cut_in: HashSet<String>,
    /// When each pull request is looked at again, and how long it waited the last time.
    paces: HashMap<String, (f64, f64)>,
    /// Somebody is already looking at them.
    following: bool,
    /// Where each project was the last time its copies were looked at, and whether somebody is at it.
    trunks: HashMap<String, String>, tidying: bool,
    /// The same for the worktrees that no conversation made.
    strays: HashMap<PathBuf, String>,
    /// The conversations between the end of a turn and what follows it: they are not over yet.
    between: HashSet<String>,
    /// The conversations whose copy is being joined with the main branch. A turn that begins meanwhile waits for it to be over.
    joining: HashSet<String>,
    /// Monotonic persistence revision bumped on chat mutations, archive, unarchive and delete.
    pub(crate) persist_rev: u64,
    /// Per-chat revision counter so archiving detects concurrent edits before committing.
    chat_rev: HashMap<String, u64>,
    /// It goes up with every change to a conversation, and not with the pieces of an answer: who keeps a copy of one knows when it is old.
    pub touched: u64,
}
impl State {
    pub fn chat(&self, id: &str) -> Option<&Chat> { self.chats.iter().find(|c| c.id == id) }
    pub(crate) fn rev_of(&self, id: &str) -> u64 { self.chat_rev.get(id).copied().unwrap_or(0) }
    pub(crate) fn bump_rev(&mut self, id: &str) -> u64 {
        self.persist_rev += 1;
        let next = self.chat_rev.entry(id.into()).or_default();
        *next += 1;
        *next
    }
    /// A turn begins to work in that folder: it and the ones that may be changing it know they are not alone.
    pub(crate) fn meet(&mut self, who: &str, folder: &Path) {
        let mut met = false;
        for (id, l) in &mut self.live { if id != who && l.writes && l.folder == folder { (l.met, met) = (true, true); } }
        for (id, r) in &mut self.crew.live { if id != who && r.writes_in(folder) { (r.met, met) = (true, true); } }
        if met {
            if let Some(l) = self.live.get_mut(who) { l.met = true; }
            if let Some(r) = self.crew.live.get_mut(who) { r.met = true; }
        }
    }
    /// How much an agent does without asking in that place: what its card says, or else what the one that calls it may do.
    pub fn agent_access(&self, who: &str) -> Access {
        let Some(m) = self.crew.member(who).filter(|m| m.profile.can_edit) else { return Access::Read };
        let there = crate::crew::talk_of(who).and_then(|t| self.chat(t)).map(|c| c.access);
        match m.profile.access.or(there) {
            Some(access) if access.looks() => Access::Read,
            Some(access) => access,
            // In its own chat a plan of the others is not its business: its card says it may change things.
            None if self.prefs.access.looks() => Access::Auto,
            None => self.prefs.access,
        }
    }
    /// The level changed for one, or for all: the ones at work take it at once.
    pub(crate) fn agents_access(&mut self, agent: Option<&str>) {
        let now: Vec<(String, Access)> = self.crew.live.keys().filter(|who| agent.is_none_or(|a| crate::crew::owner(who) == a)).map(|who| (who.clone(), self.agent_access(who))).collect();
        for (who, access) in now { if let Some(r) = self.crew.live.get_mut(&who) { let cap = r.task.from.as_ref().map_or(access, |f| f.cap); r.settle(crate::crew::ask::least(access, cap)); } }
    }
    /// The conversations of the lists: with something said, and not the questions beside another.
    pub fn talks(&self) -> impl Iterator<Item = &Chat> { self.chats.iter().filter(|c| c.aside.is_none() && !c.items.is_empty()) }
    pub(crate) fn chat_mut(&mut self, id: &str) -> Option<&mut Chat> { self.touched += 1; self.bump_rev(id); self.dirty.insert(id.into()); self.chats.iter_mut().find(|c| c.id == id) }
    /// The same for what is only counted while a turn works, many times a minute. A conversation is written whole, so these numbers alone
    /// do not send it to disk: they go with the answer, or when Bruh closes.
    pub(crate) fn count_mut(&mut self, id: &str) -> Option<&mut Chat> {
        if !self.live.contains_key(id) { return self.chat_mut(id); }
        self.touched += 1;
        self.chats.iter_mut().find(|c| c.id == id)
    }
    /// Whether this conversation (or any of its asides) has live background jobs or pending continuations
    /// that must never be interrupted by automatic inactivity archiving.
    pub fn has_pending_activity(&self, chat: &str) -> bool {
        let busy_one = |c: &Chat| {
            if matches!(self.status_of(c), Status::Working | Status::Waiting) { return true; }
            if self.crew.helpers.of(&c.id).iter().any(|h| h.working()) { return true; }
            if self.jobs.iter().any(|j| j.chat == c.id && !j.removable()) { return true; }
            if self.queue.get(&c.id).is_some_and(|q| !q.is_empty()) { return true; }
            if self.adding.get(&c.id).is_some_and(|a| !a.is_empty()) { return true; }
            if self.quick.get(&c.id).is_some_and(|q| q.iter().any(|r| r.pending)) { return true; }
            if self.coming.get(&c.id).is_some_and(|l| !l.is_empty()) { return true; }
            if self.cuts.contains_key(&c.id) { return true; }
            if c.wake.is_some() || !c.awaits.is_empty() || self.pace.wakes.iter().any(|w| crate::pace::list_of(&w.who) == c.id) || self.pace.left(&c.id).iter().any(|d| d.needs_user()) { return true; }
            if c.goal.as_ref().is_some_and(|g| matches!(g.state, goal::State::Active | goal::State::Waiting)) { return true; }
            if c.swarm.as_ref().is_some_and(|sw| sw.active) { return true; }
            if !c.ship.busy.is_empty() || (c.ship.pull["state"] == "OPEN" && (c.ship.fix || c.ship.pull["verdict"] == "running")) { return true; }
            false
        };
        let Some(main) = self.chat(chat) else { return false };
        busy_one(main) || self.asides(chat).any(busy_one)
    }
    /// Whether this conversation is safe to auto-archive for inactivity.
    pub fn can_auto_archive(&self, chat: &str) -> bool {
        let Some(c) = self.chat(chat) else { return false };
        c.aside.is_none() && c.band.is_none() && !c.items.is_empty() && !self.has_pending_activity(chat)
    }
    pub fn status(&self, id: &str) -> Status { self.at_work(id).unwrap_or_else(|| self.chat(id).map_or(Status::Idle, rested)) }
    /// The same with the conversation in hand: who goes through all of them must not look for each one again.
    pub fn status_of(&self, chat: &Chat) -> Status { self.at_work(&chat.id).unwrap_or_else(|| rested(chat)) }
    /// How each conversation is, to see later what changed.
    pub fn statuses(&self) -> Vec<(String, Status)> { self.chats.iter().map(|c| (c.id.clone(), self.status_of(c))).collect() }
    /// Whether all are as they were: asked at every piece of an answer, when they nearly always are.
    pub fn unmoved(&self, was: &[(String, Status)]) -> bool { self.chats.len() == was.len() && self.chats.iter().zip(was).all(|(c, (id, s))| c.id == *id && self.status_of(c) == *s) }
    fn at_work(&self, id: &str) -> Option<Status> {
        if self.approvals.iter().any(|a| a.chat == id) { return Some(Status::Waiting); }
        (self.live.contains_key(id) || self.crew.works(id)).then_some(Status::Working)
    }
    /// The model read something the user added: it is told with its words, and no longer waits.
    pub(crate) fn read_one(&mut self, place: &str, id: &str) -> Option<Extra> {
        let all = self.adding.get_mut(place)?;
        let at = all.iter().position(|e| e.id == id)?;
        let one = all.remove(at);
        if all.is_empty() { self.adding.remove(place); }
        Some(one)
    }
    /// The user stopped it: what had not been read is his again.
    pub(crate) fn give_back(&mut self, place: &str, behind: Vec<Extra>) {
        let all: Vec<Extra> = self.adding.remove(place).unwrap_or_default().into_iter().chain(behind).collect();
        if !all.is_empty() { self.back.entry(place.into()).or_default().extend(all); }
    }
}

fn rested(chat: &Chat) -> Status { if chat.awaits.iter().any(|a| a.end == Some(crate::model::Ended::Stopped) && !a.skip) { Status::Waiting } else if chat.news { if chat.items.last().is_some_and(|i| i.failed) { Status::Failed } else { Status::Ready } } else { Status::Idle } }

/// How what the voice said in a call is signed.
pub const VOICE: &str = "Bruh, de voz";
/// What answers a call when the conversation has no model chosen.
const VOICE_MODEL: &str = "claude-sonnet-5-6";
const SPOKEN: &str = "Esto lo dijo en voz alta, en una llamada, y tu respuesta se leerá en voz alta: contesta en una o dos frases naturales, sin listas, símbolos, código, rutas ni direcciones. Si tienes que hacer algo, hazlo con tus herramientas y di en una frase cómo quedó.";

type Bell = Arc<dyn Fn() + Send + Sync>;
/// Something the user should know even with the window behind: the conversation, a title and a line.
type Tell = Arc<dyn Fn(&str, &str, &str) + Send + Sync>;
#[derive(Default)]
struct Accounts { lists: crate::catalog::Lists, signed_out: std::collections::HashSet<Client>, missing: std::collections::HashSet<Client>, /// Without quota, and until when.
    out: HashMap<Client, f64>, /** The same of each account that is not answering. */ out_of: HashMap<(Client, String), f64>, skills: Vec<Skill> }
pub struct Desk { pub home: PathBuf, state: Mutex<State>, bells: Mutex<Vec<Bell>>, tell: Mutex<Option<Tell>>, door: Mutex<Option<Door>>, /** The pass of the terminal of the user. */ console: Mutex<Option<crate::door::Pass>>, programs: HashMap<Client, PathBuf>, accounts: Mutex<Accounts>, closed: AtomicBool, /** What a model asked and is still without an answer, by conversation. */ queries: Mutex<HashMap<String, Arc<question::Query>>>, /** What is secret that one asked for, until its turn ends. */ wanted: Mutex<HashMap<String, Arc<secret::Wanted>>>, /** Who talks to InstaBox, and what is known of its plan. */ instabox: instabox::Known, turned: std::sync::atomic::AtomicU64, kept: Mutex<Option<Arc<dyn Kept>>>, edited: Mutex<std::collections::HashSet<PathBuf>>,
    /// What is written down of the turns at work.
    flights: Mutex<flight::Logbook>,
    /// One save at a time: leaving waits for the one that is half written.
    saving: Mutex<()>,
    /// The skills of the last project that was asked for, and when its folder was read.
    beside_skills: Mutex<Option<(std::time::Instant, PathBuf, Vec<Skill>)>>,
    /// One copy is taken away at a time: what looks at all of them and the end of a turn may find the same one over.
    clearing: Mutex<()>,
    /// What Bruh's own tools ask, and who waits for it.
    own: Mutex<HashMap<String, std::sync::mpsc::Sender<Answer>>>,
    /// The conversations whose head was counted without a message, with how full it was then, and who counts while it does.
    peeks: Mutex<HashMap<String, (u64, Option<Arc<Hand>>)>>,
    /// The apps the user connected in their clients.
    pub connections: Connections,
    /// The connector picked for the next message of a chat.
    /// The app of this computer each message names, until its turn starts.
    named_apps: Mutex<HashMap<(String, String), String>>,
    /// What goes with a message about to be sent, by its conversation and its words, for the model alone.
    briefs: Mutex<HashMap<(String, String), String>>,
    /// The conversations that go with a message about to be sent.
    links: Mutex<HashMap<(String, String), Vec<Linked>>>,
    /// What the turns that ended spent, until the app writes it down.
    bills: Mutex<Vec<(Client, Bill)>>,
    /// The conversation being written that does not exist yet, and the name it will have.
    next: Mutex<Option<(New, String)>>,
    /// Which files may be handed over in the chat.
    sieve: std::sync::OnceLock<Sieve> }

/// What a new conversation starts with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct New { pub project: Option<String>, pub engine: Engine, pub access: Access, pub apart: bool, pub group: Option<String>, pub automation: Option<String>, pub base: String, pub title: String,
    /// A worktree that is already there, chosen before the first message.
    pub copy: Option<Copy>,
    /// It begins on this canvas.
    pub canvas: Option<String> }
impl New {
    fn chat(self, id: String) -> Chat {
        let copy = self.there().cloned();
        Chat { copy, id, title: self.title, project: self.project, engine: self.engine, access: self.access, apart: self.apart, base: self.base, group: self.group, automation: self.automation, canvas: self.canvas.map(|board| crate::model::Canvas::new(board, true)), created: now(), updated: now(), ..Chat::default() }
    }
    /// The worktree it begins in, if it is of its project.
    pub fn there(&self) -> Option<&Copy> { self.copy.as_ref().filter(|c| self.project.as_ref() == Some(&c.project)) }
    pub fn folder(&self) -> Option<String> { self.there().map(|c| c.path.clone()).or_else(|| self.project.clone()) }
}
/// Where a conversation works.
#[derive(Clone, Debug, PartialEq)]
pub enum Spot { Folder, Branch(String), Remote(String), Tree(String) }
/// What goes up: the message of the commit, and the pull request when it is wanted.
#[derive(Clone, Debug, Default)]
pub struct Shipment { pub message: String, pub pull: Option<(String, String)>, pub draft: bool }

/// The one of the project goes before another of the same name: whoever wrote it there wrote it for this.
fn merged(mut all: Vec<Skill>, own: Vec<Skill>) -> Vec<Skill> {
    if own.is_empty() { return all; }
    for one in own {
        if all.iter().any(|s| s.path == one.path) { continue; }
        all.retain(|s| !s.short().eq_ignore_ascii_case(one.short()));
        all.push(one);
    }
    all.sort_by_key(|s| s.short().to_lowercase());
    all
}

impl Desk {
    pub fn bills(&self) -> Vec<(Client, Bill)> { std::mem::take(&mut self.bills.lock().unwrap()) }
    /// The skills «/» offers.
    pub fn skills(&self) -> Vec<Skill> { self.accounts.lock().unwrap().skills.clone() }
    /// Those of a project, for whoever asks with every letter: its folder is read again when a while has gone by.
    pub fn skills_of(&self, folder: &Path) -> Vec<Skill> {
        let mut kept = self.beside_skills.lock().unwrap_or_else(|e| e.into_inner());
        if kept.as_ref().is_none_or(|(at, f, _)| f != folder || at.elapsed().as_secs() > 15) { *kept = Some((std::time::Instant::now(), folder.to_path_buf(), crate::skills::in_folder(folder))); }
        let own = kept.as_ref().map(|k| k.2.clone()).unwrap_or_default();
        drop(kept);
        merged(self.skills(), own)
    }
    /// The same, reading the folders if the window has not done it yet, without starting any program.
    pub fn installed_skills(&self) -> Vec<Skill> {
        let all = self.skills();
        if !all.is_empty() || self.own_programs() { return all; }
        let all = crate::skills::available("[]", &crate::process::home());
        self.know_skills(all.clone());
        all
    }
    /// Installed skills plus any project-local skills inside the folder of `who` (a chat or agent id).
    pub fn installed_skills_for(&self, who: &str) -> Vec<Skill> {
        let mut all = self.installed_skills();
        let folder = self.read(|s| match who.strip_prefix(ASKS) {
            Some(agent) => s.crew.live.get(agent).map(|r| r.folder().to_path_buf()).or_else(|| s.crew.member(agent).and_then(|m| m.profile.folder.as_deref().map(PathBuf::from))),
            None => s.live.get(who).map(|l| l.folder.clone()).or_else(|| s.chat(who).and_then(|c| c.copy.as_ref().map(|k| PathBuf::from(&k.path)).or_else(|| c.project.as_deref().map(PathBuf::from)))),
        });
        if let Some(folder) = folder.filter(|p| !p.as_os_str().is_empty()) {
            all = merged(all, crate::skills::in_folder(&folder));
        }
        all
    }
    pub fn know_skills(&self, all: Vec<Skill>) { self.accounts.lock().unwrap().skills = all; }
    /// The models each client said it has, and the clients that are not here.
    pub fn lists(&self) -> (crate::catalog::Lists, std::collections::HashSet<Client>) { let a = self.accounts.lock().unwrap(); (a.lists.clone(), a.missing.clone()) }
    /// The ones a message names, with those of the project of that conversation.
    fn named_skills(&self, who: &str, words: &str) -> Vec<Skill> { if words.contains('/') || words.contains('$') { crate::skills::mentioned(words, &self.installed_skills_for(who)).into_iter().cloned().collect() } else { vec![] } }
    /// What the app learnt of the clients, to choose one when the user did not.
    pub fn accounts(&self, lists: crate::catalog::Lists, signed_out: std::collections::HashSet<Client>, missing: std::collections::HashSet<Client>) {
        crate::model::learn(&lists.perplexity);
        let mut a = self.accounts.lock().unwrap();
        (a.lists, a.signed_out, a.missing) = (lists, signed_out, missing);
    }
    /// Its program is there and it has a session. With programs of their own, only those count.
    pub(crate) fn usable(&self, client: Client) -> bool {
        if !self.programs.is_empty() { return self.programs.contains_key(&client); }
        let a = self.accounts.lock().unwrap();
        !a.signed_out.contains(&client) && !a.missing.contains(&client)
    }
    pub(crate) fn mark_spent(&self, client: Client, until: f64) { self.accounts.lock().unwrap().out.insert(client, until); }
    pub(crate) fn leaving(&self) -> bool { self.closed.load(Ordering::SeqCst) }
    pub(crate) fn own_programs(&self) -> bool { !self.programs.is_empty() }
    /// Whether that client has no quota left now.
    pub fn spent(&self, client: Client) -> bool {
        let full = self.read(|s| s.plans.get(&client).is_some_and(|p| p.windows.iter().any(|w| w.1 >= 1.0 && (w.2 <= 0.0 || w.2 > now()))));
        full || self.accounts.lock().unwrap().out.get(&client).is_some_and(|back| *back > now())
    }
    /// Who answers the next message: what was chosen, or what Bruh takes by himself.
    pub fn expected(&self, engine: &Engine) -> Engine {
        if !engine.automatic() { return engine.clone(); }
        let client = crate::auto::client(|c| self.usable(c), |c| self.spent(c));
        crate::auto::generation(client, &self.accounts.lock().unwrap().lists)
    }
    /// `programs` changes where the clients are, for the tests.
    pub fn open(home: PathBuf, programs: HashMap<Client, PathBuf>) -> Arc<Desk> {
        let mut state = State { chats: store::chats(&home), archived: Arc::new(archive::load_index(&home)), archived_version: 1, prefs: store::load(&home.join("ajustes.json")).unwrap_or_default(), routines: store::load(&home.join("automatizaciones.json")).unwrap_or_default(), crew: Crew::load(&home), pace: store::load(&home.join("ritmo.json")).unwrap_or_default(), ..State::default() };
        secret::sweep(&home);
        jobs::mend(&home, &mut state);
        let flights = flight::mend(&home, &mut state);
        for c in &mut state.chats {
            for one in std::mem::take(&mut c.held) {
                // It may have been sent just before Bruh fell.
                if c.items.iter().any(|i| i.id == one.id) || state.queue.get(&c.id).is_some_and(|q| q.iter().any(|e| e.id == one.id)) { continue; }
                state.queue.entry(c.id.clone()).or_default().push(one);
            }
        }
        crate::leash::sweep(&home);
        // Its helpers went with the app: what they had in hand is free again.
        let lost: Vec<(String, String)> = state.pace.duties.iter().filter(|d| d.state == crate::pace::Stage::Claimed && (d.owner != "captain" || !d.review.is_empty()) && state.chats.iter().any(|c| c.id == d.list)).map(|d| (d.list.clone(), d.owner.clone())).collect();
        for (list, owner) in lost { state.pace.release_owner(&list, &owner, "Liberado: Bruh se cerró antes de que acabara", now()); }
        let connections = Connections::at(Some(home.join("conectores.json")));
        let desk = Arc::new(Desk { home, next: Mutex::default(), state: Mutex::new(state), bells: Mutex::default(), tell: Mutex::default(), door: Mutex::default(), console: Mutex::default(), programs, closed: AtomicBool::new(false), queries: Mutex::default(), wanted: Mutex::default(), instabox: Default::default(), turned: Default::default(), saving: Mutex::default(), beside_skills: Mutex::default(), clearing: Mutex::default(), flights: Mutex::new(flights), own: Mutex::default(), peeks: Mutex::default(), kept: Mutex::default(), edited: Mutex::default(), accounts: Mutex::default(), bills: Mutex::default(), connections, named_apps: Mutex::default(), briefs: Mutex::default(), links: Mutex::default(), sieve: Default::default() });
        desk.settle_accounts();
        let ringing = Arc::downgrade(&desk);
        desk.connections.listen(move || if let Some(desk) = ringing.upgrade() { desk.change(|_| {}) });
        let weak = Arc::downgrade(&desk);
        std::thread::spawn(move || {
            let mut beat = 0u64;
            while let Some(desk) = weak.upgrade() {
                if desk.closed.load(Ordering::SeqCst) { return; }
                desk.save();
                if beat % 40 == 20 { desk.tick(now()); }
                if beat % 60 == 30 { desk.follow(); }
                beat += 1;
                drop(desk);
                std::thread::sleep(Duration::from_millis(500));
            }
        });
        desk
    }
    pub fn read<R>(&self, look: impl FnOnce(&State) -> R) -> R { look(&self.state.lock().unwrap()) }
    /// Reads and changes what nobody has to be told about.
    /// Puts sample data in place, for the screenshots: nothing is sent to any model.
    pub fn stand(&self, make: impl FnOnce(&mut State)) { self.change(|s| { s.touched += 1; make(s) }) }
    pub(crate) fn peek<R>(&self, make: impl FnOnce(&mut State) -> R) -> R { let out = make(&mut self.state.lock().unwrap()); self.turned.fetch_add(1, Ordering::SeqCst); out }
    /// The marks of what is saved, which nothing on the screen shows: counting them would work everything out again twice a second.
    pub(crate) fn quietly<R>(&self, make: impl FnOnce(&mut State) -> R) -> R { make(&mut self.state.lock().unwrap()) }
    /// It counts every change, so what is worked out from the state is worked out once.
    pub fn turn(&self) -> u64 { self.turned.load(Ordering::SeqCst) }
    /// A pass to the tools for one that is at work.
    pub(crate) fn pass(&self, who: &str) -> Option<Pass> { self.door.lock().unwrap().as_ref().and_then(|d| d.pass(who).ok()) }
    pub(crate) fn change<R>(&self, make: impl FnOnce(&mut State) -> R) -> R {
        let out = make(&mut self.state.lock().unwrap());
        self.turned.fetch_add(1, Ordering::SeqCst);
        let bells = self.bells.lock().unwrap().clone();
        for bell in bells { bell(); }
        out
    }
    /// Rings with every change. It has to be quick: the window only marks that it must draw again.
    pub fn listen(&self, bell: impl Fn() + Send + Sync + 'static) { self.bells.lock().unwrap().push(Arc::new(bell)); }
    pub fn announce(&self, tell: impl Fn(&str, &str, &str) + Send + Sync + 'static) { *self.tell.lock().unwrap() = Some(Arc::new(tell)); }
    pub(crate) fn say(&self, chat: &str, line: &str) {
        // What an automation asks or tells has no conversation of its own.
        let title = if chat == CARD { "Bruh".into() } else { self.read(|s| s.chat(chat).map(|c| c.title.clone()).unwrap_or_default()) };
        let tell = self.tell.lock().unwrap().clone();
        if let Some(tell) = tell { tell(chat, &title, line); }
    }
    /// A card of another run that works for this chat. With «Acceso total» it is already a yes.
    pub(crate) fn allowed(&self, chat: &str, item: Approval) -> Answer {
        if item.questions.is_empty() && self.read(|s| match chat.strip_prefix(ASKS) { Some(who) => s.crew.live.get(who).is_some_and(|r| r.access() == Access::Full), None => s.chat(chat).is_some_and(|c| c.access == Access::Full) }) { return Answer::Allow; }
        self.ask(item)
    }
    pub(crate) fn program(&self, client: Client) -> Option<PathBuf> { if self.own_programs() { self.programs.get(&client).cloned() } else { client.find() } }
    /// The browser of the window, for the agents.
    /// `more` are the tools of the computer.
    pub fn browser(self: &Arc<Self>, more: &Value, page: Page) -> Done<()> {
        let mut more = more.as_array().cloned().unwrap_or_default();
        more.push(helpers::tool());
        more.push(crate::crew::ask::tool());
        more.push(connectors::tool());
        more.push(crate::todo::offered());
        more.push(files::offered());
        more.push(craft::offered());
        more.push(craft::propose_offered());
        more.push(jobs::offered());
        more.push(question::offered());
        more.push(secret::offered());
        more.push(instabox::offered());
        more.push(crate::crew::deep::tool());
        more.push(threads::offered());
        more.push(threads::merge_offered());
        more.push(wait::read_offered());
        more.push(wait::tell_offered());
        more.push(claims::adopt_offered());
        more.push(claims::release_offered());
        more.push(automate::offered());
        more.extend(pace::offered());
        // Putting others to work is of the engine; the rest, of the window. A helper asks in the name of its conversation.
        let me = Arc::downgrade(self);
        let all: Page = Arc::new(move |who, tool, input| {
            if who == CONSOLE { return me.upgrade().ok_or("Bruh se está cerrando.")?.console_tool(tool, input).map(|said| vec![Part::Text(said)]); }
            if tool == "tasks" { return me.upgrade().ok_or("Bruh se está cerrando.")?.tasks(who, input); }
            if tool == "show_files" { return me.upgrade().ok_or("Bruh se está cerrando.")?.show_files(who, input); }
            if tool == "use_skill" { return me.upgrade().ok_or("Bruh se está cerrando.")?.use_skill(helpers::owner_of(who), input).map(|said| vec![Part::Text(said)]); }
            if tool == "propose_skill" { return me.upgrade().ok_or("Bruh se está cerrando.")?.propose_skill(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == "background" { return me.upgrade().ok_or("Bruh se está cerrando.")?.background(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == crate::crew::deep::TOOL { return me.upgrade().ok_or("Bruh se está cerrando.")?.deep_research(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == "ask_user" { return me.upgrade().ok_or("Bruh se está cerrando.")?.ask_user(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == "request_secret" { return me.upgrade().ok_or("Bruh se está cerrando.")?.request_secret(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == instabox::TOOL { return me.upgrade().ok_or("Bruh se está cerrando.")?.use_instabox(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == "suggest_thread" { return me.upgrade().ok_or("Bruh se está cerrando.")?.suggest_thread(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == "merge_thread" { return me.upgrade().ok_or("Bruh se está cerrando.")?.merge_thread(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == "read_thread" { return me.upgrade().ok_or("Bruh se está cerrando.")?.read_thread(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == "tell_thread" { return me.upgrade().ok_or("Bruh se está cerrando.")?.tell_thread(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == "adopt_thread" { return me.upgrade().ok_or("Bruh se está cerrando.")?.adopt_thread_tool(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == "release_thread" { return me.upgrade().ok_or("Bruh se está cerrando.")?.release_thread_tool(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == "automations" { return me.upgrade().ok_or("Bruh se está cerrando.")?.automations(who, input).map(|said| vec![Part::Text(said)]); }
            if pace::TOOLS.contains(&tool) { return me.upgrade().ok_or("Bruh se está cerrando.")?.pace_tool(who, tool, input).map(|said| vec![Part::Text(said)]); }
            if tool == "run_agents" { return me.upgrade().ok_or("Bruh se está cerrando.")?.run_agents(who, input).map(|said| vec![Part::Text(said)]); }
            if tool == "ask_agent" { return me.upgrade().ok_or("Bruh se está cerrando.")?.ask_agent(who, input).map(|said| vec![Part::Text(said)]); }
            page(helpers::owner_of(who), tool, input)
        });
        *self.door.lock().unwrap() = Some(Door::open(self.home.join("puertas"), &json!(more), all)?);
        self.open_console()
    }

    /// Asks the user something that a tool of Bruh needs, and waits for the answer. Without one it is a no.
    pub fn ask(&self, mut item: Approval) -> Answer {
        let (say, hear) = std::sync::mpsc::channel();
        if item.id.is_empty() { item.id = id(); }
        let (key, chat, title) = (item.id.clone(), item.chat.clone(), item.title.clone());
        self.own.lock().unwrap().insert(key.clone(), say);
        let hand = self.change(|s| { s.approvals.push(item); s.live.get(&chat).map(|l| l.hand.clone()) });
        if let Some(hand) = &hand { hand.asked(&key, Value::Null); }
        self.say(&chat, &title);
        let yes = loop {
            match hear.recv_timeout(Duration::from_millis(400)) {
                Ok(yes) => break yes,
                Err(_) if hand.as_ref().is_some_and(|h| h.stopped()) || self.closed.load(Ordering::SeqCst) => break Answer::Deny,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break Answer::Deny,
                // Its card is gone without an answer: the task or the call ended. The yes may still be on its way.
                Err(_) if !self.read(|s| s.approvals.iter().any(|a| a.id == key)) => break hear.recv_timeout(Duration::from_millis(400)).unwrap_or(Answer::Deny),
                Err(_) => {}
            }
        };
        if let Some(hand) = &hand { hand.withdraw(&key); }
        self.own.lock().unwrap().remove(&key);
        self.change(|s| s.approvals.retain(|a| a.id != key));
        yes
    }

    /// Takes away the cards whose name begins so: what a call asked, when it ends.
    pub fn withdraw(&self, start: &str) { self.change(|s| s.approvals.retain(|a| !a.id.starts_with(start))); }

    /// What was said in a call goes in the conversation. It may come again with the same id, longer or shorter.
    pub fn spoken(&self, chat: &str, id: &str, mine: bool, text: &str) {
        self.edit(chat, |c| match c.items.iter_mut().find(|i| i.id == id) {
            Some(i) => i.text = text.into(),
            None => { let mut item = if mine { Item::mine(text) } else { Item::note(text, false) }; item.id = id.into(); if !mine { item.model = VOICE.into(); } if c.title.is_empty() && mine { c.title = title(text); } c.items.push(item); }
        });
    }

    /// Marks a conversation as driven via a remote peer link (`linkFence`) so it cannot pivot through outbound links.
    pub fn fence(&self, chat: &str) {
        self.change(|s| { s.fenced.insert(chat.into()); });
    }
    /// Whether this conversation arrived via a remote peer link and must not access outbound peer links.
    pub fn is_fenced(&self, chat: &str) -> bool {
        self.read(|s| {
            s.fenced.contains(chat)
                || s.chat(chat).is_some_and(|c| c.claim.as_ref().is_some_and(|cl| cl.peer.is_some()))
        })
    }

    pub fn save(&self) {
        let _turn = self.saving.lock().unwrap_or_else(|e| e.into_inner());
        let (chats, settings, gone) = {
            let mut s = self.state.lock().unwrap();
            let dirty = std::mem::take(&mut s.dirty);
            let chats: Vec<(Chat, u64)> = s.chats.iter()
                .filter(|c| dirty.contains(&c.id) && (!c.items.is_empty() || c.band.is_some()) && !s.archived.iter().any(|a| a.id == c.id))
                // What a turn at work has behind is in its flight; held with nothing at work, it is only here.
                .map(|c| (Chat { held: s.queue.get(&c.id).filter(|_| !s.live.contains_key(&c.id)).cloned().unwrap_or_default(), ..c.clone() }, s.rev_of(&c.id)))
                .collect();
            let settings = std::mem::take(&mut s.settings).then(|| (s.prefs.clone(), s.routines.clone()));
            (chats, settings, std::mem::take(&mut s.gone))
        };
        self.save_crew();
        self.save_pace();
        self.save_jobs(false);
        let closed = self.closed.load(Ordering::SeqCst);
        for id in gone {
            if store::remove(&self.home.join("chats").join(format!("{id}.json"))).is_err() {
                self.quietly(|s| if !s.gone.contains(&id) { s.gone.push(id); });
            }
        }
        for (chat, rev) in chats {
            let still_active = self.quietly(|s| s.chat(&chat.id).is_some() && !s.archived.iter().any(|a| a.id == chat.id) && !s.gone.contains(&chat.id));
            if !still_active { continue; }
            let path = self.home.join("chats").join(format!("{}.json", chat.id));
            if store::keep(&path, &chat).is_err() {
                self.quietly(|s| if s.chat(&chat.id).is_some() && !s.archived.iter().any(|a| a.id == chat.id) { s.dirty.insert(chat.id); });
                continue;
            }
            // If the chat was archived or deleted concurrently while saving, remove what we wrote so it is never resurrected.
            let (vanished, changed) = self.quietly(|s| {
                let vanished = s.chat(&chat.id).is_none() || s.archived.iter().any(|a| a.id == chat.id) || s.gone.contains(&chat.id);
                let changed = !vanished && s.rev_of(&chat.id) != rev;
                if changed { s.dirty.insert(chat.id.clone()); }
                (vanished, changed)
            });
            let _ = changed;
            if vanished { let _ = store::remove(&path); }
        }
        if let Some((prefs, routines)) = settings {
            let ok = store::keep(&self.home.join("ajustes.json"), &prefs).is_ok() && store::keep(&self.home.join("automatizaciones.json"), &routines).is_ok();
            if !ok { self.state.lock().unwrap().settings = true; }
        }
        // After the conversations: what a turn left there is not forgotten before it is kept.
        self.log(closed);
    }
    /// Before leaving: ends what is at work and saves.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        self.console.lock().unwrap().take();
        // Before anything is ended, while what each one was doing is still whole, with what was only counted.
        self.quietly(|s| { let working: Vec<String> = s.live.keys().cloned().collect(); s.dirty.extend(working); });
        self.save();
        self.save_jobs(true);
        for hand in self.read(|s| s.live.values().map(|l| l.hand.clone()).chain(s.crew.live.values().map(|r| r.hand.clone())).chain(s.quick.values().flatten().map(|q| q.hand.clone())).collect::<Vec<_>>()) { hand.stop(); }
        self.peek(|s| for chat in s.crew.helpers.working.keys().cloned().collect::<Vec<_>>() { s.crew.helpers.dismiss(&chat); });
        clients::clear(|_| true);
        self.end_jobs();
        secret::sweep(&self.home);
        crate::builds::close();
        self.save();
    }
    pub(crate) fn closed(&self) -> bool { self.closed.load(Ordering::SeqCst) }
    pub fn prefer(&self, make: impl FnOnce(&mut Prefs)) { self.change(|s| { make(&mut s.prefs); s.settings = true; }); }
    pub fn add_project(&self, path: &Path) {
        let path = path.to_string_lossy().into_owned();
        self.prefer(|p| { if !p.projects.contains(&path) { p.projects.push(path.clone()); } p.project = Some(path); });
    }

    /// Off the list of Bruh. The folder and what is in it stay where they are, and so do its conversations.
    pub fn drop_project(&self, path: &str) {
        self.prefer(|p| { p.projects.retain(|known| known != path); p.spaces.retain(|known| known != path); p.project.take_if(|open| open == path); });
    }
}

/// Takes the marks off what a run said, also from what it said before its last words. A reaction alone is an answer.
/// The automation an answer asks for, taken out of its words.
pub(crate) fn automated(end: &mut End) -> Option<Value> {
    let (wanted, rest) = automate::lift(&end.text, false);
    if rest != end.text { end.text = if rest.is_empty() && wanted.is_some() { t!("Te la dejo lista para que la apruebes.").into() } else { rest }; }
    for step in end.steps.iter_mut().filter(|s| s.kind == Kind::Note) { for text in [&mut step.title, &mut step.detail] { *text = automate::lift(text, false).1; } }
    wanted.filter(|_| end.ok)
}
pub(crate) fn lifted(end: &mut End) -> reply::Marks {
    let (mut marks, rest) = reply::strip(&end.text, false);
    for step in end.steps.iter_mut().filter(|s| s.kind == Kind::Note) {
        for text in [&mut step.title, &mut step.detail] {
            let (more, rest) = reply::strip(text, false);
            if !more.is_empty() || rest != *text { *text = rest; marks = marks.or(more); }
        }
    }
    end.text = if rest.is_empty() { marks.emoji.clone() } else { rest };
    marks
}
/// The plan of an answer: the one handed in, the one between marks or, with neither, an answer that is a list of steps.
fn proposed(end: &mut End) -> String {
    for step in end.steps.iter_mut().filter(|s| s.kind == Kind::Note) { for text in [&mut step.title, &mut step.detail] { *text = crate::proposal::cut(text).0; } }
    let (mut rest, plan) = crate::proposal::cut(&end.text);
    let mut given = std::mem::take(&mut end.proposal);
    if given.is_empty() { given = plan; }
    if given.is_empty() {
        if !crate::proposal::looks(&end.text) { return String::new(); }
        given = std::mem::take(&mut rest).trim().to_owned();
        // What it said on the way is already among its notes, and the plan is only what came after.
        for note in end.steps.iter().filter(|s| s.kind == Kind::Note) { if let Some(r) = given.strip_prefix(note.detail.trim()).filter(|r| crate::proposal::looks(r)) { rest = crate::proposal::joined(&rest, note.detail.trim()); given = r.trim().to_owned(); } }
    }
    end.text = rest;
    end.steps.retain(|s| s.kind != Kind::Note || s.detail.trim().is_empty() || !given.contains(s.detail.trim()));
    given
}
/// What a stopped task says when it had already changed something (`Brain.stopped`).
pub const STOPPED: &str = mark!("Detuve la tarea. Estos cambios ya estaban hechos.");
/// What the answer of a turn says when the client left no words, or when it was stopped with changes made.
fn said(words: &str, stopped: bool, changed: bool) -> String {
    match (stopped, changed, words.is_empty()) {
        (true, true, true) => bruh_lang::tr(STOPPED).into(),
        (true, true, false) => format!("{words}\n\n{}", bruh_lang::tr(STOPPED)),
        (true, false, true) => t!("Detenido.").into(),
        (false, _, true) => t!("No devolvió una respuesta.").into(),
        _ => words.into(),
    }
}
pub fn counted(files: usize) -> String { if files == 1 { t!("1 archivo").into() } else { tf!("{files} archivos", files = files) } }
/// What a turn had said and done until the model read something new, as a message of its own, and leaves the turn as if it began
/// there. What still runs stays in it. None when there was nothing yet.
pub(crate) fn part(steps: &mut Vec<Step>, draft: &mut String, client: Client, model: &str) -> Option<Item> {
    let (running, done): (Vec<Step>, Vec<Step>) = std::mem::take(steps).into_iter().partition(|s| s.running);
    *steps = running;
    let text = std::mem::take(draft).trim().to_owned();
    (!text.is_empty() || !done.is_empty()).then(|| Item { id: id(), created: now(), client: Some(client), model: model.into(), steps: crate::change::put_down(done), text, part: true, ..Item::default() })
}
/// What the user added, now that the model has read it.
pub(crate) fn steered(one: Extra) -> Item { Item { id: one.id, steered: true, files: one.files, posts: one.posts, threads: one.threads, ..Item::mine(&one.text) } }
