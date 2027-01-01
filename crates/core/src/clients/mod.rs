//! The clients the user already has an account in: Claude, Codex, Devin, Cursor, Grok, Antigravity and OpenCode.
//! The programs do the work; this starts each one as Bruh for Mac does and reads what it says.
mod acp;
mod asks;
mod claude;
mod codex;
mod edits;
mod flags;
mod glance;
mod opencode;
mod read;
mod rewrites;
pub mod bring;
pub mod perplexity;
mod steps;
mod trust;
mod warm;

use crate::{hand::{Delivery, Extra, Hand}, model::*, process};
use read::Read;
use serde_json::{Value, json};
use std::{io::{BufRead, BufReader, Read as _}, path::PathBuf, process::Stdio, sync::{Arc, atomic::Ordering}, time::Duration};
pub use flags::tooled;
pub use warm::{ahead, retire, waiting};
pub(crate) use warm::{clear, forget};
#[cfg(windows)]
pub(crate) use warm::empty;
pub(crate) use glance::split;
pub(crate) use flags::{acp_content, attached, pictures, unkeyed, with as pictured};
pub use read::when;
pub use asks::used;
pub use edits::between;
pub use steps::{said_quota, said_title};

/// What the user allowed for good, kept by whoever has the screen.
pub trait Kept: Send + Sync {
    /// The yes for good of that command was already given.
    fn command(&self, command: &str) -> bool;
    /// Whether a yes for good means something.
    fn lasting(&self, command: &str) -> bool;
    fn keep(&self, command: &str);
    /// What a dangerous command would do, in plain words.
    fn consequence(&self, command: &str) -> String;
    /// What is known of the user, the oldest first.
    fn facts(&self) -> Vec<crate::recall::Fact> { vec![] }
    fn remember(&self, _fact: &str) {}
}

/// What is asked of a client.
#[derive(Clone, Default)]
pub struct Ask {
    /// It may make pictures and video with its own tools, and nothing else that it could not do.
    pub draws: bool,
    /// The orders of the house (`charter`), for the clients that take them apart from the message.
    pub rules: String,
    pub engine: Engine, pub prompt: String, pub folder: PathBuf, pub access: Access, pub resume: Option<String>,
    /// It may change what is in its folder.
    pub writable: bool,
    /// Goes on from that session in a new one, and leaves the old as it is.
    pub fork: bool,
    /// The ones of Codex the message names.
    pub skills: Vec<crate::skills::Skill>,
    /// Leaves room in its head instead of answering.
    pub compact: bool,
    /// It does its part by itself: its client has no way to launch others, which nobody would see and would spend quota.
    pub alone: bool,
    /// Only says what fills the head of the session it goes on with: nothing is asked of the model, and nothing is spent.
    pub peek: bool,
    /// Ultra-fast text-only snapshot mode: disables tools, hooks, skills and session persistence so replies arrive in ~1s without side effects.
    pub fast: bool,
    /// The tools of the browser: a file only this user can read, with where to call and the pass.
    pub door: Option<PathBuf>,
    /// What it may use of the user's connectors.
    pub apps: Option<crate::connectors::Apps>,
    /// Servers of the user that are not to be used from here, as its client names them: InstaBox while Bruh shares it out.
    pub shut: Vec<(Client, String)>,
    /// What the user attached. The pictures go as pictures, the rest as a path.
    pub files: Vec<String>,
    /// Where what the tools of a connector give back is left whole, for who wants it as it came and not as a model tells it:
    /// `asked` is what the tool was given and `gave` what it returned.
    pub raw: Option<Arc<std::sync::Mutex<Vec<serde_json::Value>>>>,
    /// Perplexity works in the folder, on this computer, and not in its cloud.
    pub here: bool,
    /// The program. The tests put theirs.
    pub program: Option<PathBuf>,
    pub kept: Option<Arc<dyn Kept>>,
    /// Where Bruh keeps its own files, which are always read.
    pub home: PathBuf,
    /// It is a conversation: the program that answers it may be started while the message is written.
    pub keep: bool,
    /// SumUp it leaves room by itself, and how much its head holds, if it is known.
    pub sums: crate::compact::SumUp, pub window: u64,
    /// Told when its client asks its service again because it does not answer: which try it is and of how many, 0 when it does not
    /// say. Nothing once it answers.
    pub tries: Option<Tries>,
}
pub type Tries = Arc<dyn Fn(Option<(u64, u64)>) + Send + Sync>;
pub enum Heard { Draft(String), Todos(Vec<crate::todo::Todo>), Step(Step), Asks(Approval), Withdrawn(String), Context(Head), Makeup(crate::makeup::Makeup), Compacting(bool),
    /// What of the count that comes next was only read again from the cache, from who says it.
    Again(u64),
    /// The conversation was just read into its cache, and whether that lasts an hour.
    Cached(bool),
    /// Its client left room by itself: what filled its head before and after, 0 when it does not say.
    Summed(u64, u64), Plan(Plan),
    /// The session it works in, as soon as it is known: with it, what is cut half way can go on.
    Opened(String),
    /// What it is writing for the canvas, and whether it is whole already.
    Sketch(crate::sketch::Sketch, bool),
    /// The model has just read what the user added, by its id. What it said and did until here goes before it.
    Took(String) }
#[derive(Clone, Debug, Default)]
pub struct End {
    /// The plan it handed in with a tool of its own.
    pub proposal: String,
    pub ok: bool, pub text: String, pub model: String, pub session: Option<String>, pub steps: Vec<Step>,
    /// The session it had to go on with is gone.
    pub lost: bool, pub stopped: bool,
    /// Its session cannot be gone on with: it is not there, or no longer fits in the model.
    pub stale: bool,
    /// It failed for something that passes by itself, as a busy service or the net, before it said or did anything: it can be asked again.
    pub fleeting: bool,
    /// The underlying provider compacted the session during this turn (e.g. Claude `compact_boundary` or Codex `contextCompaction`).
    pub compacted: bool,
    /// Out of quota, and when it comes back if it says it.
    pub quota: Option<Option<f64>>,
    /// It has no session.
    pub signed_out: bool,
    /// Messages that arrived too late to get in.
    pub missed: Vec<Extra>,
    /// What it made and brought from its cloud, to be shown under its answer.
    pub files: Vec<String>,
    /// What each model of the run spent, when the client counts it.
    pub used: Bill,
}
impl End {
    /// The bill of all its models together.
    pub fn spent(&self) -> [u64; 3] { self.used.values().fold([0; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]) }
    /// The client itself could not go on, whatever the task was: another one can.
    pub fn halted(&self) -> bool { !self.ok && !self.stopped && (self.quota.is_some() || self.signed_out) }
}
/// By model: tokens sent, read from the cache and written.
pub type Bill = std::collections::BTreeMap<String, [u64; 3]>;

/// Whether that client can go on in a session it left. The others begin again, with what was done told to them.
pub(crate) fn resumes(client: Client) -> bool { matches!(client, Client::Claude | Client::Codex | Client::Grok) }

/// With no answer for this long, something is stuck.
const IDLE: u64 = 1_800;

pub fn run(ask: &Ask, hand: &Arc<Hand>, hear: &mut dyn FnMut(Heard)) -> End {
    run_with(ask, hand, hear, None)
}

/// The same for a chat, which hears its draft as it grows: the whole of it, and where the new part begins. It is only lent.
pub(crate) fn chat(ask: &Ask, hand: &Arc<Hand>, hear: &mut dyn FnMut(Heard), draft: &mut dyn FnMut(&str, usize)) -> End {
    run_with(ask, hand, hear, Some(draft))
}

fn run_with<'a>(ask: &'a Ask, hand: &'a Arc<Hand>, hear: &mut dyn FnMut(Heard), chat: Option<&'a mut dyn FnMut(&str, usize)>) -> End {
    let fail = |text: String| End { text, stopped: hand.stopped(), ..End::default() };
    let client = ask.engine.client;
    if let (Client::Perplexity, Some(program)) = (client, &ask.program) { if let Some(draft) = chat { return perplexity::run(ask, program, hand, hear, draft); } }
    if client == Client::Perplexity { return End { missed: hand.missed(), ..fail(t!("Perplexity solo responde en una conversación. Elige otro modelo para esto.").into()) }; }
    let Some(program) = ask.program.clone().or_else(|| client.find()) else { return fail(tf!("Falta instalar el cliente de {}.", client.name())) };
    if !ask.folder.as_os_str().is_empty() && !ask.folder.is_dir() { return fail(tf!("La carpeta de esta conversación ya no está donde estaba: {}. Elige otra y vuelve a pedirlo.", ask.folder.display())); }
    // Grok has no way to go on in a copy of a session: it starts another, with what was said as text.
    if client == Client::Grok && ask.fork && ask.resume.is_some() { return End { lost: true, missed: hand.missed(), ..End::default() }; }
    let acp = matches!(client, Client::Antigravity | Client::Grok | Client::Devin);
    let talks = acp || matches!(client, Client::Claude | Client::Codex);
    // The program may have been started while the message was written, if nothing of what it was started with has changed.
    let key = warm::key(ask, &program);
    let kept = match (&ask.resume, &key) {
        (Some(s), key) => warm::take(&ask.folder, s, key.as_deref().filter(|_| !ask.fork)),
        // The first message finds the one that was started while it was written.
        (None, Some(key)) => warm::take(&ask.folder, &warm::unborn(key), Some(key)),
        (None, None) => None,
    };
    let mode = kept.as_ref().map(|k| k.mode);
    let holds = |id: u32, input| { *hand.input.lock().unwrap() = input; *hand.child.lock().unwrap() = Some(id); if hand.stopped() { hand.stop(); } };
    let start = |args: Vec<String>| {
        let mut order = process::order(&program);
        order.args(args).current_dir(&ask.folder);
        flags::env(ask, &mut order);
        order.stdin(if talks { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(unix)]
        { use std::os::unix::process::CommandExt; order.process_group(0); }
        let mut child = order.spawn()?;
        crate::leash::hold(&ask.home, child.id());
        holds(child.id(), child.stdin.take());
        let out = child.stdout.take().expect("piped");
        Ok::<_, std::io::Error>((child, BufReader::new(out)))
    };
    let mut warmed = kept.is_some();
    let (mut child, mut lines) = match kept {
        Some(k) => { holds(k.child.id(), Some(k.input)); (k.child, k.lines) }
        None => match start(flags::args(ask)) { Ok(both) => both, Err(e) => return End { missed: hand.missed(), ..fail(tf!("No pude abrir {}: {e}", client.name(), e = e)) } },
    };
    hand.touch();
    let watched = hand.clone();
    let (over, ended) = std::sync::mpsc::channel::<()>();
    // It looks now and then, and leaves as soon as the run ends: many at work do not wake the computer for nothing.
    std::thread::spawn(move || while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = ended.recv_timeout(Duration::from_secs(10)) {
        // While the user decides, the clock does not run.
        if watched.waits() { watched.touch(); }
        if now() as u64 > watched.heard.load(Ordering::Relaxed) + IDLE { return watched.stop(); }
    });
    let mut read = Read::new(ask, hand);
    read.stream = chat;
    let open = |read: &mut Read, warmed: bool| {
        let closed = ask.compact || ask.peek || ask.fast;
        if closed { hand.listen(Delivery::Closed); }
        match client {
            // It has no program to start nor to read.
            Client::Perplexity => {}
            Client::Claude => {
                if !closed { hand.listen(Delivery::Stream); }
                // It waits with the permission it was started with, and changes it without being started again.
                if warmed && mode.is_some_and(|m| m != flags::mode(ask)) { claude::turn_mode(read, flags::mode(ask)); }
                if ask.peek { return claude::usage(read); }
                hand.write(&if ask.compact { crate::hand::said("/compact", &id()) } else { flags::with(crate::hand::said(&flags::words(ask), &id()), &ask.files) });
                hand.ready();
            }
            Client::Codex => { if !closed { hand.listen(Delivery::TurnRpc); } hand.write(&json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "bruh_native", "title": "Bruh", "version": env!("CARGO_PKG_VERSION")}, "capabilities": {"experimentalApi": true}}})); }
            Client::Antigravity | Client::Grok | Client::Devin => {
                if !closed { hand.listen(if client == Client::Grok { Delivery::Interject } else { Delivery::SessionPrompt }); }
                hand.write(&acp::message(acp::OPENING, "initialize", json!({"protocolVersion": 1, "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false}})));
            }
            Client::Opencode | Client::Cursor => {
                if !closed { hand.listen(Delivery::Checkpoint); hand.ready(); }
            }
        }
    };
    open(&mut read, warmed);
    if client != Client::Cursor {
        let mut line = Vec::new();
        loop {
            line.clear();
            // Between two steps it is not waited for: what was added goes in now.
            let resting = client == Client::Opencode && read.rest && hand.has_followup();
            let ended = !resting && matches!(lines.read_until(b'\n', &mut line), Ok(0) | Err(_));
            if resting && (read.failed || hand.stopped()) { read.rest = false; continue; }
            // Checkpoint steering for OpenCode: at the end of a step nothing is half done, so it continues in the same session.
            if client == Client::Opencode && (ended || resting) && !read.failed && !hand.stopped() && hand.has_followup() && !read.main.is_empty() {
                read.rest = false;
                crate::hand::end(child.id());
                let _ = child.wait();
                crate::leash::release(&ask.home, child.id());
                let added = hand.drain_followup();
                let words: Vec<String> = added.iter().map(|w| w.words(false)).collect();
                let files: Vec<String> = added.iter().flat_map(|w| w.files.iter().cloned()).collect();
                child = match start(flags::again(ask, &read.main, &words.join("\n\n"), &files)) { Ok(both) => { lines = both.1; both.0 } Err(e) => return End { missed: added, ..fail(tf!("No pude abrir {}: {e}", client.name(), e = e)) } };
                read.took(added, hear);
                continue;
            }
            // The one that waited had gone without saying so, and heard nothing: another is started, as if it had never been there.
            if ended && std::mem::take(&mut warmed) && !hand.stopped() {
                if child.wait().is_ok() { crate::leash::release(&ask.home, child.id()); }
                hand.again(hand.missed());
                (child, lines) = match start(flags::args(ask)) { Ok(both) => both, Err(e) => return End { missed: hand.missed(), ..fail(tf!("No pude abrir {}: {e}", client.name(), e = e)) } };
                read = Read { stream: read.stream.take(), ..Read::new(ask, hand) };
                open(&mut read, false);
                continue;
            }
            // The last look and the end are one: what comes after waits for its turn.
            if ended { if client == Client::Opencode && !read.failed && !hand.stopped() && !read.main.is_empty() && !hand.over() { continue; } break; }
            hand.touch();
            let Ok(event) = serde_json::from_slice::<Value>(&line) else { continue };
            warmed = false;
            let known = read.out.session.clone();
            read.event(&event, hear);
            if let Some(session) = read.out.session.clone().filter(|_| read.out.session != known && !ask.peek) { hear(Heard::Opened(session)); }
            if read.done { break; }
        }
    } else {
        // Plain text with unified checkpoint steering: if the user adds words while it runs, it continues seamlessly in the same turn.
        loop {
            let (mut all, mut part) = (Vec::new(), [0u8; 4096]);
            loop {
                let n = match lines.read(&mut part) { Ok(0) | Err(_) => break, Ok(n) => n };
                hand.touch();
                if all.len() < 512_000 { all.extend_from_slice(&part[..n]); hear(Heard::Draft(String::from_utf8_lossy(&all).trim().to_owned())); }
            }
            read.out.text = String::from_utf8_lossy(&all).trim().to_owned();
            if hand.stopped() || hand.over() { break; }
            let ok = child.wait().is_ok_and(|s| s.success());
            crate::leash::release(&ask.home, child.id());
            *hand.child.lock().unwrap() = None;
            if !ok || hand.stopped() { read.ended(ok); break; }
            let prior = read.out.text.clone();
            let added = hand.drain_followup();
            if added.is_empty() { break; }
            let words: Vec<String> = added.iter().map(|w| w.words(false)).collect();
            read.took(added.clone(), hear);
            (child, lines) = match start(flags::cursor_again(ask, &prior, &words.join("\n\n"))) {
                Ok(both) => both,
                Err(e) => return End { missed: added, ..fail(tf!("No pude abrir {}: {e}", client.name(), e = e)) },
            };
        }
    }
    // Whoever talks says itself when it has finished. The answer is ready then: the program leaves on its own time and not on the
    // user's, and nobody stays asleep. Its session is on the disk, and the next message goes on with it.
    let mut quiet = false;
    let rests = read.done && talks && { let mut id = hand.child.lock().unwrap(); if hand.stopped() { false } else { *id = None; true } };
    if rests {
        let session = read.out.session.clone();
        let input = hand.input.lock().unwrap().take();
        warm::leave(ask.home.clone(), child, input, Some(lines), session.map(|s| (ask.folder.clone(), s)));
    } else {
        hand.close();
        // Claude saves the session as it leaves; Codex waits for its input to end.
        for _ in 0..200 { if matches!(child.try_wait(), Ok(Some(_))) { break; } std::thread::sleep(Duration::from_millis(15)); }
        quiet = now() as u64 > hand.heard.load(Ordering::Relaxed) + IDLE;
        if matches!(child.try_wait(), Ok(None)) { crate::hand::end(child.id()); }
        let status = child.wait();
        crate::leash::release(&ask.home, child.id());
        *hand.child.lock().unwrap() = None;
        read.ended(status.is_ok_and(|s| s.success()));
    }
    drop(over);
    let done = read.done;
    // What it could not do is told in the user's words, in place of the answer.
    if !(done && read.out.ok) && !hand.stopped() {
        read.out.fleeting = read.passing && !read.did && !read.before && !read.out.halted();
        if !done || !matches!(client, Client::Claude) || !ask.compact { read.out.text = read.verdict(); }
        read.out.ok = false;
    }
    let mut out = read.out;
    out.steps = read.steps;
    for step in &mut out.steps { step.running = false; if step.ended == 0.0 { step.ended = now(); } }
    // The last note is the answer itself.
    if out.steps.last().is_some_and(|s| s.kind == Kind::Note && s.detail.trim() == out.text.trim()) { out.steps.pop(); }
    out.missed = hand.missed();
    if hand.stopped() && !done {
        out.ok = false; out.stopped = !quiet;
        if quiet { out.text = tf!("{}{} dejó de responder y detuve la tarea. Puedes volver a intentarlo.", if out.text.is_empty() { String::new() } else { format!("{}\n\n", out.text) }, client.name()); }
    }
    out
}
