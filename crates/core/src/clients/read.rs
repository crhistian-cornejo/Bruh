//! What one run has read so far, and what every reader shares.
use super::{Ask, End, Heard, asks, claude, codex, opencode, steps, trust};
use crate::{change::{Code, Coming}, hand::{Extra, Hand}, model::*, todo::Todo};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};

/// How often a change being written is told: with less between two drawings of a column, what moves by itself in it would not leave it.
const WRITING: std::time::Duration = std::time::Duration::from_millis(50);

pub(super) struct Read<'a> {
    pub stream: Option<&'a mut dyn FnMut(&str, usize)>,
    pub delivered: usize,
    pub ask: &'a Ask, pub hand: &'a Arc<Hand>, pub out: End, pub done: bool,
    /// The model of the conversation, or the thread of Codex.
    pub main: String,
    /// It is in the middle of a message, so the next one starts another paragraph.
    pub block: bool,
    pub steps: Vec<Step>, pub places: HashMap<String, usize>, pub plan: Option<Plan>, pub said: String, pub current: String,
    pub until: Option<f64>,
    /// Something written by other people was read: mail, shared documents, calendars. It could carry orders.
    pub foreign: bool,
    pub touched: bool,
    /// The client said it could not, and why.
    pub failed: bool,
    pub reason: String,
    /// It said something of the task or used a tool: asked again from the start, it could do it twice.
    pub did: bool,
    /// What it failed for passes by itself.
    pub passing: bool,
    /// It is being asked again, by its client or by Bruh, and has not answered yet.
    pub trying: bool,
    /// Between two steps: nothing is half done.
    pub rest: bool,
    pub gemini: super::acp::Gemini,
    /// What each tool still at work was given, when what they give back is wanted.
    pub asked: HashMap<String, Value>,
    /// The last list of steps it gave.
    pub todos: Vec<Todo>,
    /// It has already said something in this turn, before what the user added.
    pub before: bool,
    /// The message of Codex that was cut there: its whole text comes later, and was already told.
    pub cut: String,
    /// What fills its head was asked and has not been said, and what of it stays after summing up.
    pub asking: bool, pub fixed: u64,
    /// Where it sums up was said before it had decided it.
    pub unsure: bool,
    /// Times it was asked again, while its tools came in.
    pub peeks: u8,
    /// What it is thinking, as it comes; how much of it was told; and its name, for the whole of it to take its place.
    pub thought: Option<Step>, pub told: usize, pub thinker: String,
    /// The change it is writing, before it is whole.
    pub coming: Option<Coming>,
    /// The same of what goes to the canvas.
    pub sketch: Option<crate::sketch::Coming>,
    /// The files its commands rewrite.
    pub rewrites: super::rewrites::Rewrites,
    /// The patch of Codex that is being written: its name, and its files in the order they came.
    pub patch: (String, Vec<String>),
}

impl<'a> Read<'a> {
    pub fn new(ask: &'a Ask, hand: &'a Arc<Hand>) -> Read<'a> {
        Read { ask, hand, stream: None, delivered: 0, out: End { model: ask.engine.model.clone(), ..End::default() }, done: false, main: String::new(), block: false, steps: vec![], places: HashMap::new(), plan: None, said: String::new(), current: String::new(), until: None, foreign: false, touched: false, failed: false, reason: String::new(), did: false, passing: false, trying: ask.tries.is_some(), rest: false, gemini: Default::default(), todos: vec![], asked: HashMap::new(), before: false, cut: String::new(), asking: false, fixed: 0, unsure: false, thought: None, told: 0, thinker: String::new(), coming: None, sketch: None, rewrites: super::rewrites::Rewrites::new(matches!(ask.engine.client, Client::Codex | Client::Opencode)), patch: Default::default(), peeks: 0 }
    }
    pub fn event(&mut self, event: &Value, hear: &mut dyn FnMut(Heard)) {
        match self.ask.engine.client {
            // It has no program to start nor to read.
            Client::Perplexity => {}
            Client::Claude => claude::read(self, event, hear),
            Client::Codex => codex::read(self, event, hear),
            Client::Antigravity | Client::Grok | Client::Devin => super::acp::read(self, event, hear),
            Client::Opencode => opencode::read(self, event, hear),
            Client::Cursor => {}
        }
    }
    /// What can only be said once the program left.
    pub fn ended(&mut self, ok: bool) {
        match self.ask.engine.client {
            Client::Opencode => { self.done = true; self.out.ok = !self.failed && ok && (self.before || !self.out.text.is_empty()); }
            Client::Cursor => { self.done = true; self.out.ok = ok && !self.out.text.is_empty(); }
            _ => {}
        }
    }
    /// Its service does not answer, and its client asks again by itself.
    pub fn retries(&mut self, now: u64, of: u64) { self.trying = true; if let Some(tell) = &self.ask.tries { tell(Some((now, of))); } }
    pub fn answers(&mut self) { if std::mem::take(&mut self.trying) && let Some(tell) = &self.ask.tries { tell(None); } }
    pub fn put(&mut self, mut step: Step, hear: &mut dyn FnMut(Heard)) {
        self.answers();
        self.did |= !matches!(step.kind, Kind::Thinking | Kind::Note);
        let old = self.places.get(&step.id).map(|&i| (self.steps[i].began, self.steps[i].ended)).unwrap_or_default();
        step.began = if old.0 > 0.0 { old.0 } else { now() };
        if step.kind == Kind::Command && step.code.is_none() { step.code = self.rewrites.of(&step, &self.ask.folder).or_else(|| Code::looked(&step.detail)).map(Arc::new); }
        if let Some(code) = &mut step.code && std::path::Path::new(&code.path).is_relative() { *code = Arc::new(code.as_ref().clone().within(&self.ask.folder)); }
        if let Some(code) = step.code.as_ref().filter(|_| !step.running && step.kind != Kind::Command) { self.rewrites.saw(std::path::Path::new(&code.path), code.changes()); }
        // Told again once it is over, what it changed is not looked for twice.
        else if let Some(was) = self.places.get(&step.id).and_then(|&i| self.steps[i].code.as_ref()).filter(|c| c.changes() && step.kind == Kind::Command && step.code.as_ref().is_none_or(|n| !n.changes())) { step.code = Some(was.clone()); }
        step.ended = if step.running { 0.0 } else if old.1 > 0.0 { old.1 } else { now() };
        match self.places.get(&step.id) {
            Some(&i) => self.steps[i] = step.clone(),
            None => { self.places.insert(step.id.clone(), self.steps.len()); self.steps.push(step.clone()); }
        }
        hear(Heard::Step(step));
    }
    /// The model has read what the user added. What it had said and done goes before that, so from here on it is counted anew;
    /// only what is still running stays, to be seen ending.
    pub fn took(&mut self, all: impl IntoIterator<Item = Extra>, hear: &mut dyn FnMut(Heard)) {
        // A word to a helper has no message of its own, and its work is told whole.
        for one in all.into_iter().filter(|e| !e.id.is_empty()) {
            // A notice of Bruh cuts nothing: the user said nothing there. Only that it was read is told.
            if crate::hand::noticed(&one.id).is_some() { hear(Heard::Took(one.id)); continue; }
            self.did = true;
            self.before |= !self.out.text.trim().is_empty();
            self.steps.retain(|s| s.running);
            self.places = self.steps.iter().enumerate().map(|(i, s)| (s.id.clone(), i)).collect();
            if !self.current.is_empty() { self.cut = std::mem::take(&mut self.current); }
            (self.block, self.said, self.out.text) = (false, String::new(), String::new());
            self.delivered = 0;
            self.out.proposal.clear();
            hear(Heard::Took(one.id));
        }
    }
    /// What a tool gave back, before it is shortened to be shown.
    pub fn gave(&self, asked: Value, gave: &Value) { if let Some(raw) = &self.ask.raw && !gave.is_null() { raw.lock().unwrap().push(json!({"asked": asked, "gave": gave})); } }
    pub fn listed(&mut self, list: Vec<Todo>, hear: &mut dyn FnMut(Heard)) {
        if list == self.todos { return; }
        (self.todos, self.did) = (list.clone(), true);
        hear(Heard::Todos(list));
    }
    /// It thinks: told from its first moment, for some never say what, only that they do.
    pub fn thinks(&mut self, hear: &mut dyn FnMut(Heard)) {
        self.thought_over(hear);
        let step = Step { id: id(), kind: Kind::Thinking, title: "Pensó".into(), running: true, ..Step::default() };
        (self.thinker, self.told, self.thought) = (step.id.clone(), 0, Some(step.clone()));
        self.put(step, hear);
    }
    pub fn thinking(&mut self, more: &str, hear: &mut dyn FnMut(Heard)) {
        let Some(step) = &mut self.thought else { return };
        step.detail += more;
        // It comes in crumbs, and each one told draws the conversation again.
        if step.detail.len() < self.told + 24 && !more.contains('\n') { return; }
        self.told = step.detail.len();
        let step = step.clone();
        self.put(step, hear);
    }
    pub fn thought_over(&mut self, hear: &mut dyn FnMut(Heard)) { if let Some(mut step) = self.thought.take() { step.running = false; self.put(step, hear); } }
    /// A tool that changes code begins to be written.
    pub fn writes(&mut self, id: &str, name: &str) { self.coming = Coming::new(id, name); self.sketch = crate::sketch::Coming::new(id, name); }
    /// What it wrote for the canvas is whole, or never will be.
    pub fn sketched(&mut self, hear: &mut dyn FnMut(Heard)) { if let Some(c) = self.sketch.take().filter(crate::sketch::Coming::told) { hear(Heard::Sketch(c.sketch, true)); } }
    pub fn writing(&mut self, crumb: &str, hear: &mut dyn FnMut(Heard)) {
        if let Some(c) = &mut self.sketch { if c.heard(crumb) { hear(Heard::Sketch(c.sketch.clone(), false)); } return; }
        let Some(coming) = &mut self.coming else { return };
        coming.heard(crumb);
        // Each one told draws the conversation again: what comes in a moment goes together.
        if !coming.ready() || !std::mem::take(&mut coming.news) && coming.told.is_some() { return; }
        if coming.told.is_some_and(|t| t.elapsed() < WRITING) { coming.news = true; return; }
        coming.told = Some(std::time::Instant::now());
        let input = serde_json::json!({"file_path": coming.code.path});
        if steps::planning(&coming.tool, &input) { self.coming = None; return; }
        let mut step = steps::tool(&coming.id, &coming.tool, &input);
        step.code = Some(Arc::new(coming.code.clone()));
        self.put(step, hear);
    }
    /// It is whole, and its client tells it; or it never will be, for the answer was cut and begins again.
    pub fn written(&mut self, whole: bool, hear: &mut dyn FnMut(Heard)) {
        let Some(coming) = self.coming.take().filter(|c| !whole && c.told.is_some()) else { return };
        let Some(mut step) = self.places.get(&coming.id).map(|&i| self.steps[i].clone()).filter(|s| s.running) else { return };
        (step.running, step.failed) = (false, true);
        self.put(step, hear);
    }
    pub fn note(&mut self, key: String, said: &str, hear: &mut dyn FnMut(Heard)) { self.put(Step { id: key, kind: Kind::Note, title: "Nota".into(), detail: said.into(), ..Step::default() }, hear) }
    /// Its client left room by itself, here. Some say it twice, and it is one.
    pub fn compacted(&mut self, before: u64, after: u64, hear: &mut dyn FnMut(Heard)) {
        self.out.compacted = true;
        if !self.steps.last().is_some_and(Step::is_compacted) { self.put(Step::compacted(crate::compact::told(before, after)), hear); }
        hear(Heard::Summed(before, after));
        hear(Heard::Compacting(false));
    }
    pub fn draft(&mut self, hear: &mut dyn FnMut(Heard)) {
        self.did = true;
        self.answers();
        if let Some(stream) = &mut self.stream {
            stream(&self.out.text, self.delivered);
            self.delivered = self.out.text.len();
        } else {
            hear(Heard::Draft(self.out.text.clone()));
        }
    }
    /// What it read, to know how much it may do by itself from now on.
    pub fn notice(&mut self, name: &str) {
        self.did = true;
        let bruh = name.strip_prefix("mcp__bruh__");
        let seen = bruh.is_some_and(|n| n == "look_at_screen" || n == "read_screen" || n == "clipboard");
        let outside = name.starts_with("mcp__") && bruh.is_none();
        if outside || seen { self.foreign = true; self.hand.read_others(); }
        if outside || seen || matches!(name, "Read" | "Grep") || bruh.is_some_and(|n| n == "read_file" || n == "search_files" || n.starts_with("doc_")) { self.touched = true; }
    }
    /// Full access is read each time, so choosing it in the middle of a task stops the questions at once.
    pub fn opened(&self) -> bool { !self.ask.access.looks() && self.hand.opened(self.ask.access == Access::Full) }
    /// A request of the client: it is allowed at once, asked to the user or refused. `tool` is what it wants to use, when that
    /// is enough to decide.
    pub fn asks(&mut self, item: Approval, how: Value, tool: Option<(&str, &Value)>, hear: &mut dyn FnMut(Heard)) {
        self.did = true;
        let (id, question) = (item.id.clone(), !item.questions.is_empty());
        let opened = self.opened();
        let settled = match tool {
            Some((name, input)) => trust::settled(self.ask, opened, self.foreign, self.touched, name, input),
            None => opened && !question,
        };
        let mut item = item;
        if let Some(kept) = &self.ask.kept {
            if item.delicate && tool.is_some_and(|t| t.0 == "Bash") { item.reason = kept.consequence(&item.detail); }
            item.lasting = tool.is_some_and(|t| t.0 == "Bash") && !item.delicate && kept.lasting(&item.detail);
        }
        self.hand.asked(&id, how);
        if settled { return self.hand.answer(&id, &Answer::Allow); }
        // Without permission to edit, only its questions reach the user.
        // A guarded run, as the one that reads the mail, is the exception: who started it looks at each tool and says which only read.
        let guarded = self.ask.apps.as_ref().is_some_and(|a| a.guard != crate::connectors::Guard::Open);
        if self.ask.access.looks() && !question && !guarded { return self.hand.answer(&id, &Answer::Deny); }
        hear(Heard::Asks(item));
    }
    /// The client failed, and this is what it said. Its links hold account details, so they stay out.
    pub fn wrong(&mut self, said: &str) {
        self.failed = true;
        let low = said.to_lowercase();
        if self.until.is_some() || ["usagelimitexceeded", "usage limit", "hit your limit", "limit reached", "quota", "out of credits", "credit balance", "insufficient credits"].iter().any(|w| low.contains(w)) {
            self.out.quota = Some(self.until.or_else(|| asks::renewal(said)));
        } else if ["not logged in", "/login", "unauthorized", "authentication", "oauth token", "please sign in", "login required"].iter().any(|w| low.contains(w)) {
            self.out.signed_out = true;
        }
        self.out.stale = ["no conversation found", "session not found", "thread not found", "no rollout found", "prompt is too long", "context window", "context_length", "context length"].iter().any(|w| low.contains(w));
        self.passing = !self.out.stale && fleeting(&low);
        let clean = said.split_whitespace().filter(|w| !w.contains("http://") && !w.contains("https://")).collect::<Vec<_>>().join(" ");
        if !clean.is_empty() { self.reason = clean.chars().take(300).collect(); }
    }
    /// What the user reads when it could not: in his words when there is nothing wrong with the task itself.
    pub fn verdict(&self) -> String {
        let name = self.ask.engine.client.name();
        match self.out.quota {
            Some(Some(until)) => tf!("{name} agotó su cuota. Se renueva el {}.", when(until), name = name),
            Some(None) => tf!("{name} agotó su cuota.", name = name),
            None if self.out.signed_out => tf!("{name} no tiene una sesión iniciada. Revísala en Ajustes → Cuentas.", name = name),
            None if self.reason.is_empty() => tf!("No se completó la respuesta de {name}. Revisa la sesión, la red y la cuota.", name = name),
            None => tf!("{name} devolvió un error: {}", self.reason, name = name),
        }
    }
    pub fn control(&self, id: &str, why: &str) { self.hand.write(&json!({"type": "control_response", "response": {"subtype": "error", "request_id": id, "error": why}})); }
}
/// Whether that error, in small letters, is of the service or of the net, and not of what was asked.
fn fleeting(low: &str) -> bool {
    let number = || low.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "408" | "429" | "500" | "502" | "503" | "504" | "520" | "522" | "524" | "529"));
    ["overloaded", "rate limit", "rate_limit", "too many requests", "internal server error", "bad gateway", "service unavailable", "gateway timeout", "at capacity", "timed out", "timeout", "connection error", "connection reset", "connection refused", "connection closed", "unable to connect", "network error", "fetch failed", "socket hang up", "econnreset", "econnrefused", "etimedout", "enotfound", "stream disconnected", "temporarily unavailable"].iter().any(|w| low.contains(w))
        || (low.contains("error") || low.contains("status")) && number()
}
/// A date for a person: «18 de diciembre, 23:27».
pub fn when(time: f64) -> String {
    use chrono::{Datelike, TimeZone, Timelike};
    let Some(date) = chrono::Local.timestamp_opt(time as i64, 0).single() else { return String::new() };
    tf!("{date}, {time}", date = bruh_lang::day_month_long(date.day(), date.month()), time = format!("{:02}:{:02}", date.hour(), date.minute()))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Only what passes by itself is asked again, and only when nothing had been said or done.
    #[test]
    fn knows_what_passes_by_itself() {
        let ask = Ask { engine: Engine::new(Client::Claude, "", ""), ..Ask::default() };
        let hand = Arc::new(Hand::default());
        let said = |words: &str| { let mut r = Read::new(&ask, &hand); r.wrong(words); (r.passing, r.out.stale, r.out.halted()) };
        for one in ["API Error: 529 {\"type\":\"overloaded_error\"}", "API Error: Connection error.", "stream disconnected before completion", "API Error: 500 Internal server error", "Request timed out"] { assert_eq!(said(one), (true, false, false), "{one}"); }
        for one in ["No conversation found with session ID: x", "Prompt is too long"] { assert_eq!(said(one), (false, true, false), "{one}"); }
        for one in ["API Error: 400 invalid request", "Falló la línea 500", ""] { assert_eq!(said(one), (false, false, false), "{one}"); }
        assert!(said("You've hit your limit").2 && said("Not logged in").2);
    }
    /// Each client says that it asks again in its own way, and that it answers by going on.
    #[test]
    fn tells_the_tries_of_its_client() {
        let tries = |client, main: &str, events: Vec<Value>| {
            let told = Arc::new(std::sync::Mutex::new(vec![]));
            let kept = told.clone();
            let ask = Ask { engine: Engine::new(client, "", ""), tries: Some(Arc::new(move |t| kept.lock().unwrap().push(t))), ..Ask::default() };
            let hand = Arc::new(Hand::default());
            let mut read = Read::new(&ask, &hand);
            read.main = main.into();
            for event in events { read.event(&event, &mut |_| {}); }
            assert!(!read.failed, "asking again is not a failure");
            told.lock().unwrap().clone()
        };
        let again = |n: u64| json!({"type": "system", "subtype": "api_retry", "attempt": n, "max_retries": 10, "retry_delay_ms": 500, "error_status": 529, "error": "overloaded"});
        let start = json!({"type": "stream_event", "event": {"type": "message_start", "message": {}}});
        assert_eq!(tries(Client::Claude, "", vec![start.clone(), again(1), again(2), json!({"type": "rate_limit_event", "rate_limit_info": {}}), start.clone(), start]), [None, Some((1, 10)), Some((2, 10)), None]);
        let error = |said: &str| json!({"method": "error", "params": {"threadId": "a", "turnId": "t", "willRetry": true, "error": {"message": said}}});
        let word = json!({"method": "item/agentMessage/delta", "params": {"threadId": "a", "itemId": "i", "delta": "Hola"}});
        assert_eq!(tries(Client::Codex, "a", vec![error("Reconnecting... 2/5"), error("Reconnecting"), word]), [Some((2, 5)), Some((0, 0)), None]);
    }
    /// Only looking, a tool is refused by itself. The run that reads the mail is the exception: who started it must hear of each
    /// one, or the mail comes empty without a word.
    #[test]
    fn the_reader_of_the_mail_hears_of_each_tool() {
        let apps = |guard| Some(crate::connectors::Apps { guard, ..Default::default() });
        for (apps, asked) in [(None, 0), (apps(crate::connectors::Guard::Open), 0), (apps(crate::connectors::Guard::ReadOnly), 1), (apps(crate::connectors::Guard::Private), 1)] {
            let ask = Ask { engine: Engine::new(Client::Claude, "", ""), access: Access::Read, apps, ..Ask::default() };
            let (hand, mut heard) = (Arc::new(Hand::default()), vec![]);
            Read::new(&ask, &hand).asks(Approval { id: "r".into(), ..Approval::default() }, json!({}), Some(("mcp__claude_ai_Gmail__search_threads", &json!({}))), &mut |h| heard.push(h));
            assert_eq!(heard.iter().filter(|h| matches!(h, Heard::Asks(_))).count(), asked);
        }
    }
    /// A long search keeps the end of what it said and every page it gave; what it opens is known before it answers.
    #[test]
    fn the_pages_of_a_search_reach_the_step() {
        let ask = Ask { engine: Engine::new(Client::Claude, "", ""), ..Ask::default() };
        let (hand, mut hear) = (Arc::new(Hand::default()), |_: Heard| {});
        let mut read = Read::new(&ask, &hand);
        let said = format!("Web search results for query: \"pan\"\n\nLinks: [{{\"title\":\"Pan\",\"url\":\"https://pan.example/a\"}}]\n\n{}", "largo ".repeat(3_000));
        for event in [
            json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "s", "name": "WebSearch", "input": {"query": "pan"}}, {"type": "tool_use", "id": "f", "name": "WebFetch", "input": {"url": "https://pan.example/a", "prompt": "x"}}]}}),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "s", "content": said}]}}),
        ] { crate::clients::claude::read(&mut read, &event, &mut hear); }
        assert!(!read.steps[0].output.contains("Links:") && !read.steps[0].running && read.steps[1].running);
        assert_eq!(crate::webs::consulted(&read.steps), [crate::webs::Web::new("Pan", "https://pan.example/a")]);
        assert_eq!(read.steps[1].webs[0].url, "https://pan.example/a");
    }
    /// What each of the others really sends when it searches and opens a page, cut short.
    #[test]
    fn every_client_tells_its_pages() {
        const PAGE: &str = "https://blog.rust-lang.org/2015/05/15/Rust-1.0/";
        let codex = |method: &str, item: Value| json!({"method": format!("item/{method}"), "params": {"threadId": "a", "item": item}});
        let acp = |update: Value| json!({"method": "session/update", "params": {"update": update}});
        let run = |client, events: Vec<Value>| {
            let ask = Ask { engine: Engine::new(client, "", ""), ..Ask::default() };
            let hand = Arc::new(Hand::default());
            let mut read = Read::new(&ask, &hand);
            read.main = "a".into();
            read.gemini.start();
            for event in events { read.event(&event, &mut |_| {}); }
            read.steps
        };
        let told = |steps: &[Step]| steps.iter().map(|s| (s.tool.clone(), s.title.clone(), s.detail.clone(), s.webs.iter().map(|w| w.url.clone()).collect::<Vec<_>>())).collect::<Vec<_>>();
        let search = |found: &[&str]| ("websearch".to_owned(), "Buscó en internet".to_owned(), "rust 1.0".to_owned(), found.iter().map(|u| u.to_string()).collect::<Vec<_>>());
        let opened = || ("webfetch".to_owned(), "Leyó una página".to_owned(), PAGE.to_owned(), vec![PAGE.to_owned()]);

        let all = run(Client::Codex, vec![
            codex("started", json!({"type": "webSearch", "id": "1", "query": "", "action": {"type": "other"}})),
            codex("completed", json!({"type": "webSearch", "id": "1", "query": "", "action": {"type": "search", "query": null, "queries": ["rust 1.0", "rust"]}, "results": null})),
            codex("completed", json!({"type": "webSearch", "id": "2", "query": PAGE, "action": {"type": "openPage", "url": PAGE}})),
            codex("completed", json!({"type": "webSearch", "id": "3", "query": "rust 1.0", "action": {"type": "search"}, "results": [{"title": "A", "url": "https://a.com"}]})),
            codex("started", json!({"type": "webSearch", "id": "4", "query": "", "action": null, "results": null})),
            codex("completed", json!({"type": "webSearch", "id": "4", "query": "", "action": {"type": "other"}, "results": [{"type": "text_result", "ref_id": "turn1view0", "snippet": "Total lines: 1", "title": "Redirect", "url": PAGE}]})),
        ]);
        assert_eq!(told(&all), [search(&[]), opened(), search(&["https://a.com"]), opened()]);
        // What it calls a page it opened may be only how it got there.
        assert!(all[3].webs[0].title.is_empty());
        assert!(crate::webs::behind(&all, "Sí. [B](https://b.com/x)").iter().any(|w| w.named && w.url == "https://b.com/x"));

        let all = run(Client::Grok, vec![
            acp(json!({"sessionUpdate": "tool_call", "toolCallId": "0", "title": "Web search:", "kind": "search", "status": "in_progress", "rawInput": {"variant": "WebSearch", "backend": true}})),
            acp(json!({"sessionUpdate": "tool_call_update", "toolCallId": "0", "status": "completed", "title": "Web search:", "rawOutput": {"action": {"type": "search", "query": "rust 1.0", "sources": [{"type": "url", "url": "https://a.com"}, {"type": "url", "url": "https://b.com"}]}, "status": "completed"}})),
            acp(json!({"sessionUpdate": "tool_call_update", "toolCallId": "1", "status": "completed", "title": "Web search:", "rawOutput": {"action": {"type": "open_page", "url": PAGE}}})),
        ]);
        assert_eq!(told(&all), [search(&["https://a.com", "https://b.com"]), opened()]);
        assert!(all[0].output.is_empty());

        let devin = |tool: &str| json!({"cognition.ai/inferenceToolName": tool});
        let all = run(Client::Devin, vec![
            acp(json!({"sessionUpdate": "tool_call", "toolCallId": "0", "title": "Searched web for rust 1.0", "kind": "fetch", "rawInput": {"query": "rust 1.0"}, "_meta": devin("web_search")})),
            acp(json!({"sessionUpdate": "tool_call_update", "toolCallId": "0", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "Found 1 results"}}], "_meta": {"cognition.ai/inferenceToolName": "web_search", "cognition.ai/resultUrls": ["https://a.com"]}})),
            acp(json!({"sessionUpdate": "tool_call", "toolCallId": "1", "title": "Fetched", "kind": "fetch", "rawInput": {"url": PAGE}, "_meta": devin("webfetch")})),
            acp(json!({"sessionUpdate": "tool_call_update", "toolCallId": "1", "status": "completed", "_meta": devin("webfetch")})),
            acp(json!({"sessionUpdate": "tool_call_update", "toolCallId": "2", "title": "Fetched", "kind": "fetch", "rawInput": {"url": PAGE}, "status": "failed"})),
        ]);
        assert_eq!(told(&all[..2]), [search(&["https://a.com"]), opened()]);
        // Refused, it was not looked at, and Bruh does not open it on its own.
        assert!(all[2].failed && all[2].webs.is_empty());

        let all = run(Client::Antigravity, vec![
            acp(json!({"sessionUpdate": "tool_call_update", "toolCallId": "0", "name": "search_web", "args": {"query": "rust 1.0"}, "status": "completed", "kind": "search"})),
            acp(json!({"sessionUpdate": "tool_call_update", "toolCallId": "1", "name": "read_url_content", "args": {"Url": PAGE}, "status": "completed"})),
        ]);
        assert_eq!(told(&all), [search(&[]), opened()]);

        let used = |tool: &str, input: Value, output: &str| json!({"type": "tool_use", "part": {"id": tool, "tool": tool, "state": {"status": "completed", "input": input, "output": output}}});
        let all = run(Client::Opencode, vec![
            used("websearch", json!({"query": "rust 1.0"}), "## [Rust 1.0 | Uno](https://a.com)\n\nSalió en mayo."),
            used("webfetch", json!({"url": PAGE, "format": "markdown"}), "# Rust"),
            used("execute", json!({"code": "return await tools.websearch({ query: 'rust 1.0' })"}), "Title: B\nURL: https://b.com"),
        ]);
        assert_eq!(told(&all), [search(&["https://a.com"]), opened(), search(&["https://b.com"])]);
        assert_eq!(all[0].webs[0].title, "Rust 1.0 | Uno");
    }
    /// Each client's way of keeping a list reaches the window, and is not one of its steps. No program runs.
    #[test]
    fn every_client_gives_its_list() {
        let input = json!({"todos": [{"content": "Mirar", "status": "in_progress"}]});
        let items = json!({"items": [{"text": "Mirar", "status": "pending"}]});
        let cases = [
            (Client::Claude, json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t", "name": "TodoWrite", "input": input}]}}), 1),
            (Client::Claude, json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t", "name": "mcp__bruh__tasks", "input": items}]}}), 0),
            (Client::Codex, json!({"method": "turn/plan/updated", "params": {"threadId": "a", "plan": [{"step": "Mirar", "status": "inProgress"}]}}), 1),
            (Client::Codex, json!({"method": "item/completed", "params": {"threadId": "a", "item": {"type": "mcpToolCall", "server": "bruh", "tool": "tasks", "id": "t"}}}), 0),
            (Client::Opencode, json!({"type": "tool_use", "part": {"callID": "t", "tool": "todowrite", "state": {"input": input}}}), 1),
        ];
        for (client, event, lists) in cases {
            let ask = Ask { engine: Engine::new(client, "", ""), ..Ask::default() };
            let (hand, mut heard) = (Arc::new(Hand::default()), vec![]);
            let mut read = Read::new(&ask, &hand);
            read.main = "a".into();
            for _ in 0..2 { read.event(&event, &mut |h| heard.push(h)); }
            // The same list is told once, and nothing of this is a step.
            assert_eq!(heard.iter().filter(|h| matches!(h, Heard::Todos(_))).count(), lists, "{client:?} {event}");
            assert!(read.steps.is_empty(), "{client:?} {event}");
        }
    }
    #[test]
    fn a_script_of_opencode_says_what_it_did() {
        let title = |code: &str| {
            let ask = Ask { engine: Engine::new(Client::Opencode, "", ""), ..Ask::default() };
            let hand = Arc::new(Hand::default());
            let mut read = Read::new(&ask, &hand);
            read.event(&json!({"type": "tool_use", "part": {"callID": "t", "tool": "execute", "state": {"input": {"code": code}}}}), &mut |_| {});
            read.steps[0].title.clone()
        };
        assert_eq!(title(r#"return await tools.bruh["places_search"]({ query: "pan" })"#), "Buscó sitios");
        assert_eq!(title("const a = await tools.websearch({ query: 'pan' }); return a"), "Buscó en internet");
        assert_eq!(title("return Object.keys(tools)"), "Miró sus herramientas");
    }
}
