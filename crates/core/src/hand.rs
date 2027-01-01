//! What holds a run while it works: stops it, answers what it asks and hands it what the user adds.
use crate::model::Answer;
use serde_json::{Value, json};
use std::{collections::HashMap, io::Write, process::ChildStdin, sync::{Mutex, atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering}}};

#[derive(Default)]
pub struct Hand {
    pub(crate) input: Mutex<Option<ChildStdin>>,
    pub(crate) child: Mutex<Option<u32>>,
    stopped: AtomicBool,
    /// Requests that wait, with what each one needs to be answered.
    asks: Mutex<HashMap<String, Value>>,
    pub(crate) steer: Mutex<Steer>,
    /// The last time it said something.
    pub(crate) heard: AtomicU64,
    /// Full access chosen or left in the middle of the task: 0 unchanged, 1 full, 2 not.
    opened: AtomicU8,
    /// Something written by other people was read in this run.
    foreign: AtomicBool,
}
/// How each client delivers a steered message while it works. All providers share the same global queue, lifecycle,
/// formatting and fallback rules in `Steer`; only the wire encoding differs here.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) enum Delivery {
    /// Non-steerable internal runs (compaction, head peek, fast snapshot replies).
    #[default]
    Closed,
    /// Claude `stream-json`: live `user` packet on stdin with base64 images, confirmed by `isReplay`.
    Stream,
    /// Codex `app-server`: live `turn/steer` JSON-RPC with local images, confirmed by `userMessage`, with seamless same-thread continuation on race.
    TurnRpc,
    /// ACP (`Antigravity`, `Devin`): live `session/prompt` with base64 images; rejected concurrent prompts defer cleanly to prompt end.
    SessionPrompt,
    /// Grok ACP: live `_x.ai/interject` during an active prompt, deferring cleanly to `session/prompt` on rejection or turn end.
    Interject,
    /// Step/run checkpoint providers (`OpenCode`, `Cursor`): buffered and continued inside the same turn at the next safe boundary.
    Checkpoint,
}
/// What the user adds: words and files, known by its id from the moment it is written until the model reads it.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Extra {
    /// The one its message will have in the conversation. Empty for a word to a helper, which has none.
    pub id: String,
    pub text: String, pub files: Vec<String>,
    /// Social posts attached to this message.
    pub posts: Vec<crate::social::Post>,
    /// The connector the user chose with it. It waits for a turn of its own.
    pub source: Option<crate::connectors::Connector>,
    /// Internal brief context passed to the model on the wire only (never displayed in the user's bubble).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Other conversations that go with it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<crate::model::Linked>,
}
impl Extra {
    pub fn new(text: &str, files: Vec<String>) -> Extra { Extra { id: crate::model::id(), text: text.into(), files, ..Extra::default() } }
    /// Something Bruh tells the model by himself: that a job of his ended. Its id says which one, so that it is known when the
    /// model reads it, and it is never a message of the conversation.
    pub(crate) fn notice(job: &str, text: String) -> Extra { Extra { id: format!("{NOTICE}{job}"), text, ..Extra::default() } }
    /// Several said as one, in their order. None when there are none.
    pub fn joined(all: Vec<Extra>) -> Option<Extra> {
        let mut all = all.into_iter();
        let mut one = all.next()?;
        for more in all {
            if !more.text.is_empty() {
                if !one.text.is_empty() { one.text += "\n\n"; }
                one.text += &more.text;
            }
            if !more.note.is_empty() {
                if !one.note.is_empty() { one.note += "\n"; }
                one.note += &more.note;
            }
            one.files.extend(more.files);
            one.posts.extend(more.posts);
            one.threads.extend(more.threads);
            one.source = one.source.or(more.source);
        }
        Some(one)
    }
    /// Its words, with any attached social posts, wire-only note and the path of each file that does not go as a picture.
    pub(crate) fn words(&self, sees: bool) -> String {
        let posts = crate::social::prompt_block(&self.posts);
        let mut text = match (posts.is_empty(), self.text.trim().is_empty()) {
            (true, _) => self.text.clone(),
            (false, true) => posts,
            (false, false) => format!("{posts}\n\n{}", self.text),
        };
        if !self.note.trim().is_empty() {
            if !text.is_empty() { text += "\n\n"; }
            text += self.note.trim();
        }
        crate::clients::attached(&text, &self.files, sees)
    }
}
const NOTICE: &str = "aviso:";
/// The job that id tells of, when it is of a notice and not of something the user added.
pub(crate) fn noticed(id: &str) -> Option<&str> { id.strip_prefix(NOTICE) }
#[derive(Default)]
pub(crate) struct Steer {
    pub open: bool,
    /// Nothing else goes in: it is over, or this run takes no steering (`Delivery::Closed`).
    pub shut: bool,
    /// What came before the client could hear it. It goes in as soon as it can.
    pub early: Vec<Extra>,
    /// Given to the client (or buffered for a checkpoint), which has not confirmed reading it yet, by packet id.
    pub waiting: Vec<(String, Extra)>,
    /// Live steering RPC rejected while the provider was busy; sent automatically in the same session at the next boundary.
    pub deferred: Vec<Extra>,
    /// The client said no to these and cannot continue in this turn: they are for after the turn.
    pub refused: Vec<Extra>,
    pub thread: String, pub turn: String, pub delivery: Delivery, pub count: u64, pub newest: Option<u64>,
}

impl Hand {
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        if let Some(id) = *self.child.lock().unwrap() { end(id); }
    }
    pub fn stopped(&self) -> bool { self.stopped.load(Ordering::SeqCst) }
    /// Waits for the program of a run that was told to stop, which takes a moment to leave. False when it is still there: whoever
    /// takes its work must not begin, or two would change the same files.
    pub(crate) fn gone(&self) -> bool {
        for _ in 0..400 { if self.child.lock().unwrap().is_none() { return true; } std::thread::sleep(std::time::Duration::from_millis(25)); }
        false
    }
    pub fn write(&self, value: &Value) -> bool {
        let mut line = value.to_string();
        line.push('\n');
        self.input.lock().unwrap().as_mut().is_some_and(|i| i.write_all(line.as_bytes()).and_then(|_| i.flush()).is_ok())
    }
    pub(crate) fn close(&self) { self.input.lock().unwrap().take(); }
    pub(crate) fn asked(&self, id: &str, how: Value) { self.asks.lock().unwrap().insert(id.into(), how); }
    pub(crate) fn withdraw(&self, id: &str) { self.asks.lock().unwrap().remove(id); }
    pub fn waits(&self) -> bool { !self.asks.lock().unwrap().is_empty() }
    pub fn answer(&self, id: &str, answer: &Answer) {
        let Some(how) = self.asks.lock().unwrap().remove(id) else { return };
        self.touch();
        self.write(&reply(&how, answer));
    }
    pub(crate) fn touch(&self) { self.heard.store(crate::model::now() as u64, Ordering::Relaxed); }
    /// Whether this run still accepts steered messages (either live or buffered until ready).
    pub fn can_steer(&self) -> bool { !self.steer.lock().unwrap().shut }
    /// A program starts, and takes messages this way once it is ready. What came before waits for it.
    pub(crate) fn listen(&self, delivery: Delivery) {
        let mut steer = self.steer.lock().unwrap();
        let early = std::mem::take(&mut steer.early);
        *steer = Steer { delivery, early, shut: delivery == Delivery::Closed, count: 1_000, ..Steer::default() };
    }
    /// What came before it started, to go with the task.
    pub(crate) fn early(&self) -> Vec<Extra> { std::mem::take(&mut self.steer.lock().unwrap().early) }
    /// It hears from now on.
    pub(crate) fn ready(&self) {
        let early = { let mut s = self.steer.lock().unwrap(); if s.shut { return; } s.open = true; std::mem::take(&mut s.early) };
        for one in early { if !self.add(one.clone()) { self.steer.lock().unwrap().refused.push(one); } }
    }
    /// It is started again for the same turn, with what did not get in.
    pub(crate) fn again(&self, missed: Vec<Extra>) { let mut s = self.steer.lock().unwrap(); s.shut = false; s.early.splice(0..0, missed); }
    /// From now on it asks nothing, or asks again: the access changed while it worked.
    pub fn full(&self, on: bool) { self.opened.store(if on { 1 } else { 2 }, Ordering::SeqCst); }
    pub(crate) fn opened(&self, at_start: bool) -> bool { match self.opened.load(Ordering::SeqCst) { 1 => true, 2 => false, _ => at_start } }
    /// What it read could carry orders, so what it wants to run is asked.
    pub(crate) fn read_others(&self) { self.foreign.store(true, Ordering::SeqCst); }
    pub(crate) fn foreign(&self) -> bool { self.foreign.load(Ordering::SeqCst) }
    /// Gives it a message while it works. False when it is too late or this run cannot take steering. True is only that it has it:
    /// `Heard::Took` says when the model reads it.
    pub fn add(&self, one: Extra) -> bool {
        let mut steer = self.steer.lock().unwrap();
        if steer.shut { return false; }
        if !steer.open { steer.early.push(one); return true; }
        let mut id = crate::model::id();
        let packet = match steer.delivery {
            Delivery::Stream => crate::clients::pictured(said(&one.words(true), &id), &one.files),
            Delivery::TurnRpc if !steer.thread.is_empty() && !steer.turn.is_empty() => {
                let mut input = vec![json!({"type": "text", "text": one.words(true)})];
                input.extend(crate::clients::pictures(&one.files).map(|f| json!({"type": "localImage", "path": f})));
                json!({"id": id, "method": "turn/steer", "params": {"threadId": steer.thread, "expectedTurnId": steer.turn, "clientUserMessageId": id, "input": input}})
            }
            // Another prompt in the same ACP session goes into the turn in progress, carrying text, posts and images.
            Delivery::SessionPrompt if !steer.thread.is_empty() => {
                steer.count += 1;
                (id, steer.newest) = (steer.count.to_string(), Some(steer.count));
                json!({"jsonrpc": "2.0", "id": steer.count, "method": "session/prompt", "params": {"sessionId": steer.thread, "prompt": crate::clients::acp_content(&one.words(true), &one.files)}})
            }
            Delivery::Interject if !steer.thread.is_empty() => {
                steer.count += 1;
                id = steer.count.to_string();
                json!({"jsonrpc": "2.0", "id": steer.count, "method": "_x.ai/interject", "params": {"sessionId": steer.thread, "text": one.words(false), "interjectionId": id}})
            }
            Delivery::Checkpoint => { steer.waiting.push((id, one)); return true; }
            _ => return false,
        };
        let sent = self.write(&packet);
        if sent { steer.waiting.push((id, one)); }
        sent
    }
    /// The model has read it: what was on its way with that id, if anything was.
    pub(crate) fn took(&self, id: &str) -> Option<Extra> { let mut s = self.steer.lock().unwrap(); let at = s.waiting.iter().position(|(i, _)| i == id)?; Some(s.waiting.remove(at).1) }
    /// The oldest on its way, when these are its words: for a client that does not say the id.
    pub(crate) fn took_words(&self, text: &str) -> Option<Extra> { let mut s = self.steer.lock().unwrap(); let at = s.waiting.iter().position(|(_, w)| w.words(true) == text)?; Some(s.waiting.remove(at).1) }
    /// A live steering RPC was rejected while the provider was busy; defer it so the same session delivers it at the next boundary.
    pub(crate) fn defer(&self, id: &str) -> bool {
        let mut s = self.steer.lock().unwrap();
        let Some(at) = s.waiting.iter().position(|(i, _)| i == id) else { return false };
        let one = s.waiting.remove(at).1;
        s.deferred.push(one);
        if s.newest == id.parse::<u64>().ok() {
            s.newest = s.waiting.iter().filter_map(|(i, _)| i.parse::<u64>().ok()).max();
        }
        true
    }
    /// The client will not take it in this turn.
    pub(crate) fn refuse(&self, id: &str) { let mut s = self.steer.lock().unwrap(); if let Some(at) = s.waiting.iter().position(|(i, _)| i == id) { let one = s.waiting.remove(at).1; s.refused.push(one); } }
    /// Nothing is on its way: from here on nothing else goes in. A closed run (`Delivery::Closed`) is always over.
    pub(crate) fn over(&self) -> bool {
        let mut s = self.steer.lock().unwrap();
        if s.shut { return true; }
        if s.waiting.is_empty() && s.deferred.is_empty() && s.early.is_empty() { (s.open, s.shut) = (false, true); true } else { false }
    }
    /// What waits for the end of a step or active prompt (deferred first, then waiting, then early).
    pub(crate) fn drain_followup(&self) -> Vec<Extra> {
        let mut s = self.steer.lock().unwrap();
        if s.shut { return vec![]; }
        let mut all = std::mem::take(&mut s.deferred);
        all.extend(s.waiting.drain(..).map(|(_, t)| t));
        all.extend(std::mem::take(&mut s.early));
        all
    }
    /// Only what was explicitly deferred after a busy/rejected live steer RPC.
    pub(crate) fn drain_deferred(&self) -> Vec<Extra> {
        let mut s = self.steer.lock().unwrap();
        if s.shut { return vec![]; }
        std::mem::take(&mut s.deferred)
    }
    /// What waits in the in-flight queue.
    pub(crate) fn pending(&self) -> Vec<Extra> { self.steer.lock().unwrap().waiting.drain(..).map(|(_, t)| t).collect() }
    pub(crate) fn has_followup(&self) -> bool {
        let s = self.steer.lock().unwrap();
        !s.shut && (!s.waiting.is_empty() || !s.deferred.is_empty() || !s.early.is_empty())
    }
    /// The user said something that waits for the next program to start.
    pub(crate) fn queued(&self) -> bool { !self.steer.lock().unwrap().early.is_empty() }
    /// What never got in.
    pub(crate) fn missed(&self) -> Vec<Extra> {
        let mut s = self.steer.lock().unwrap();
        (s.open, s.shut) = (false, true);
        let (mut all, deferred, waiting, early) = (std::mem::take(&mut s.refused), std::mem::take(&mut s.deferred), std::mem::take(&mut s.waiting), std::mem::take(&mut s.early));
        all.extend(deferred.into_iter().chain(waiting.into_iter().map(|w| w.1)).chain(early));
        all
    }
}
/// A message in the way Claude reads them.
pub(crate) fn said(text: &str, id: &str) -> Value { json!({"type": "user", "uuid": id, "message": {"role": "user", "content": [{"type": "text", "text": text}]}, "parent_tool_use_id": null}) }

/// Ends a program and what it started.
pub(crate) fn end(id: u32) {
    #[cfg(unix)]
    unsafe {
        libc::kill(-(id as i32), libc::SIGTERM);
        std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(2)); libc::kill(-(id as i32), libc::SIGKILL); });
    }
    #[cfg(windows)]
    { let _ = crate::process::order("taskkill").args(["/T", "/F", "/PID", &id.to_string()]).status(); }
}

pub(crate) fn reply(how: &Value, answer: &Answer) -> Value {
    let id = &how["id"];
    let picks = |a: &Answer| -> Vec<(String, Vec<String>)> { if let Answer::Chosen(p) = a { p.clone() } else { vec![] } };
    match how["kind"].as_str().unwrap_or("") {
        "claude" => {
            let body = match answer {
                Answer::Allow | Answer::Always => json!({"behavior": "allow", "updatedInput": how["input"]}),
                // What is secret never goes to a client by here.
                Answer::Deny | Answer::Secret(_) => json!({"behavior": "deny", "message": "El usuario no lo permitió. Sigue sin eso o explica qué falta."}),
                Answer::Chosen(all) => {
                    let mut input = how["input"].clone();
                    input["answers"] = all.iter().map(|(q, a)| (q.clone(), json!(a.join(", ")))).collect::<serde_json::Map<_, _>>().into();
                    json!({"behavior": "allow", "updatedInput": input})
                }
            };
            json!({"type": "control_response", "response": {"subtype": "success", "request_id": id, "response": body}})
        }
        "decision" => json!({"id": id, "result": {"decision": if matches!(answer, Answer::Allow | Answer::Always) { "accept" } else { "decline" }}}),
        "permissions" => json!({"id": id, "result": {"permissions": if matches!(answer, Answer::Allow | Answer::Always) { how["wanted"].clone() } else { json!({}) }, "scope": "turn"}}),
        "elicitation" => json!({"id": id, "result": if matches!(answer, Answer::Allow | Answer::Always) { json!({"action": "accept", "content": {}}) } else { json!({"action": "decline"}) }}),
        "grok" => json!({"jsonrpc": "2.0", "id": id, "result": match answer {
            Answer::Chosen(all) => json!({"outcome": "accepted", "answers": all.iter().cloned().collect::<HashMap<_, _>>()}),
            // While it plans, leaving them out is to decide by itself.
            _ => json!({"outcome": if how["mode"] == "plan" { "skip_interview" } else { "cancelled" }}),
        }}),
        "questions" => json!({"id": id, "result": {"answers": picks(answer).into_iter().map(|(q, a)| (q, json!({"answers": a}))).collect::<serde_json::Map<_, _>>()}}),
        _ => json!({"id": id, "error": {"code": -32601, "message": "Not available"}}),
    }
}
