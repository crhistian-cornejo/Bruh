//! Perplexity through its own program, which signs in with the account of the user and spends what the plan gives to programs. It works
//! in its cloud, where it neither sees a folder nor runs anything here, or on this computer when the conversation allows it (`here`).
pub mod here;

use super::{Ask, End, Heard};
use crate::{connectors::{Errand, Found}, hand::{Delivery, Hand}, model::{Client, Engine, Kind, Step, id}, process, webs::Web};
use serde_json::Value;
use std::{io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::Stdio};

/// Where the program is, when the user has it.
pub fn program() -> Option<PathBuf> { process::find("perplexity") }
/// Asks the program one thing that spends nothing, as it tells it to other programs.
pub fn look(program: &Path, args: &[&str]) -> crate::Done<Value> {
    let ran = process::run(&program.to_string_lossy(), args, &std::env::temp_dir(), 40)?;
    serde_json::from_slice(&ran.out).map_err(|_| t!("Perplexity no respondió bien.").into())
}

/// What another model asks of it, waited for until it ends. Its thread goes on with `resume`.
pub fn errand(program: &Path, errand: &Errand, hand: &Hand) -> crate::Done<Found> {
    let ask = Ask { engine: Engine::new(Client::Perplexity, &errand.model, &errand.effort), prompt: errand.task.clone(), resume: Some(errand.thread.clone()).filter(|t| !t.is_empty()), ..Ask::default() };
    // The hand of who asks holds his own program: this one has another, that stops with it.
    let own = Hand::default();
    let over = std::sync::atomic::AtomicBool::new(false);
    let end = std::thread::scope(|all| {
        all.spawn(|| while !over.load(std::sync::atomic::Ordering::SeqCst) {
            if hand.stopped() { return own.stop(); }
            hand.touch();
            std::thread::sleep(std::time::Duration::from_millis(150));
        });
        let end = turn(&ask, program, &errand.folder, &own, &mut |_| {}, &mut |_, _| {});
        over.store(true, std::sync::atomic::Ordering::SeqCst);
        end
    });
    if !end.ok { return Err(end.text) }
    let sources = end.steps.iter().flat_map(|s| &s.webs).map(|w| (w.title.clone(), w.url.clone())).collect();
    Ok(Found { text: end.text, thread: end.session.unwrap_or_default(), files: end.files.into_iter().map(PathBuf::from).collect(), sources, ..Found::default() })
}

/// One turn. `draft` hears the answer as it grows: the whole of it, and where the new part begins.
pub(super) fn run(ask: &Ask, program: &Path, hand: &Hand, hear: &mut dyn FnMut(Heard), draft: &mut dyn FnMut(&str, usize)) -> End {
    turn(ask, program, &ask.home.join("conectores-trabajo/perplexity"), hand, hear, draft)
}
fn turn(ask: &Ask, program: &Path, folder: &Path, hand: &Hand, hear: &mut dyn FnMut(Heard), draft: &mut dyn FnMut(&str, usize)) -> End {
    // It takes nothing in the middle of a turn: what is added waits for the next one.
    hand.listen(Delivery::Closed);
    let fail = |text: String| End { text, model: ask.engine.model.clone(), stopped: hand.stopped(), session: ask.resume.clone(), missed: hand.missed(), ..End::default() };
    if let Err(e) = std::fs::create_dir_all(folder) { return fail(e.to_string()) }
    let mut order = process::order(program);
    order.args(args(ask, folder)).current_dir(folder).env("PATH", process::path()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; order.process_group(0); }
    let mut child = match order.spawn() { Ok(child) => child, Err(e) => return fail(tf!("No pude abrir {}: {e}", "Perplexity", e = e)) };
    crate::leash::hold(&ask.home, child.id());
    *hand.child.lock().unwrap() = Some(child.id());
    if hand.stopped() { hand.stop(); }
    // The message goes in by its input: it may begin with a dash, or be longer than an order can be.
    if let Some(mut pipe) = child.stdin.take() { let words = ask.prompt.clone(); std::thread::spawn(move || { let _ = pipe.write_all(words.as_bytes()); }); }
    let mut read = Read { here: ask.here, ..Read::default() };
    let mut lines = BufReader::new(child.stdout.take().expect("piped"));
    let mut line = vec![];
    loop {
        line.clear();
        if matches!(lines.read_until(b'\n', &mut line), Ok(0) | Err(_)) { break }
        hand.touch();
        if let Ok(event) = serde_json::from_slice::<Value>(&line) { read.event(&event, hear, draft) }
    }
    let _ = child.wait();
    *hand.child.lock().unwrap() = None;
    crate::leash::release(&ask.home, child.id());
    // The program is gone and the turn is not: over there it would go on, and spend.
    if hand.stopped() && !read.over && !read.thread.is_empty() {
        let (program, thread) = (program.to_owned(), read.thread.clone());
        std::thread::spawn(move || look(&program, &["computer", "session", "stop", &thread, "--json"]));
    }
    let mut end = read.end(ask);
    (end.stopped, end.missed) = (hand.stopped(), hand.missed());
    end
}
fn args(ask: &Ask, folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = ["computer", "exec", "--json", "--verbose=2", "--timeout", "2h", "--on-interaction", "fail"].map(str::to_owned).to_vec();
    all.push(format!("--save-assets={}", folder.display()));
    let mut put = |flag: &str, value: &str| all.extend([flag.to_owned(), value.to_owned()]);
    match &ask.resume {
        // A session keeps the model it began with: with another, it goes on in a copy.
        Some(old) if !ask.fork => put("--resume", here::bare(old)),
        old => {
            if let Some(old) = old { put("--fork", here::bare(old)) }
            if ask.here { put("--device", "here"); put("--cwd", &ask.folder.to_string_lossy()) } else if old.is_none() { put("--device", "cloud") }
            if !ask.engine.model.is_empty() { put("--model", &ask.engine.model) }
            if !ask.engine.effort.is_empty() { put("--effort", &ask.engine.effort) }
        }
    }
    for file in &ask.files { put("--attach", file) }
    all.push("-".into());
    all
}

/// Its steps come told in the language of its account, whatever the one of the app is: the ones Bruh has words for are said with them.
fn named(tool: &str, title: String) -> (Kind, String, String) {
    let bare = |starts: &[&str]| starts.iter().find_map(|s| title.strip_prefix(s)).unwrap_or(&title).trim().to_owned();
    match tool {
        // With no tool it is what it thinks, and not something it used.
        "" => (Kind::Thinking, "Pensó".into(), title),
        "bash" | "shell" => (Kind::Command, "Ejecutó un comando".into(), bare(&["Se ejecutó ", "Ejecutando ", "Ejecutó ", "Running ", "Ran "])),
        "read" => (Kind::Tool, format!("Leyó {}", bare(&["Se leyó ", "Leyendo ", "Leyó ", "Reading ", "Read "])), String::new()),
        "memory_search" | "memory_read" => (Kind::Tool, "Consultó la memoria".into(), String::new()),
        _ => (Kind::Tool, title, String::new()),
    }
}

/// The tools that are no step of the answer.
const APART: [&str; 2] = ["tasks", "suggest_thread"];
/// One of Bruh's tools, which it uses from the terminal: its name and what it was given. The last one, when it used several at once.
/// It may have given the command a shorter name of its own first, so the tool is looked for in all that follows.
fn own(command: &str) -> Option<(&str, &str)> {
    let rest = command.split_once(crate::door::OUT)?.1;
    rest.lines().rev().find_map(|line| {
        let name = line.split_whitespace().rev().find(|w| here::TOOLS.contains(w) && !APART.contains(w))?;
        // The words are pieces of the line, so where one is says what comes after it.
        let after = &line[name.as_ptr() as usize - line.as_ptr() as usize + name.len()..];
        Some((name, after.trim().trim_matches('\'')))
    })
}
/// What says most of what it was given.
fn given(input: &str) -> String {
    let all: Value = serde_json::from_str(input).unwrap_or_default();
    ["url", "text", "query", "command", "path", "ref", "id"].iter().find_map(|k| all[k].as_str()).unwrap_or("").into()
}

#[derive(Default)]
struct Read { /** It works on this computer. */ here: bool, thread: String, page: String, answers: Vec<(String, String)>, said: String, /** The page behind each number of its citations. */ cites: Vec<(u64, String)>, steps: Vec<Step>, files: Vec<String>, wants: String, over: bool, good: bool, code: String, why: String }
impl Read {
    /// Its thread, as the conversation remembers it.
    fn session(&self) -> Option<String> { (!self.thread.is_empty()).then(|| if self.here { here::marked(&self.thread) } else { self.thread.clone() }) }
    fn event(&mut self, event: &Value, hear: &mut dyn FnMut(Heard), draft: &mut dyn FnMut(&str, usize)) {
        let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
        match event["type"].as_str().unwrap_or("") {
            "session.started" => {
                (self.thread, self.page) = (text(&event["thread_id"]), text(&event["web_url"]));
                if let Some(session) = self.session() { hear(Heard::Opened(session)) }
            }
            "item.started" | "item.updated" | "item.completed" => self.item(&event["item"], hear, draft),
            "interaction.requested" => self.wants = asked(event),
            "interaction.resolved" => self.wants.clear(),
            "assets.saved" => for file in event["files"].as_array().into_iter().flatten().filter(|f| f["saved"] == true) {
                if let Some(path) = file["path"].as_str() {
                    // The path may be told from the folder it was saved in.
                    let path = Path::new(event["folder"].as_str().unwrap_or("")).join(path).to_string_lossy().into_owned();
                    if !self.files.contains(&path) { self.files.push(path) }
                }
            },
            "turn.completed" | "turn.awaiting_reply" => (self.over, self.good) = (true, true),
            "turn.cancelled" => self.over = true,
            "turn.failed" => {
                self.over = true;
                (self.code, self.why) = (text(&event["error"]["code"]), text(&event["error"]["message"]));
                if event["status"] == "exhausted" { self.code = "credits_exhausted".into() }
            }
            // An error that follows one already told is only its echo.
            "error" if self.code.is_empty() => (self.code, self.why) = (text(&event["code"]), text(&event["error"])),
            // Before there is a turn, a failure comes with no type.
            "" if !event["code"].is_null() => (self.code, self.why) = (text(&event["code"]), text(&event["error"])),
            _ => {}
        }
    }
    fn tell(&mut self, draft: &mut dyn FnMut(&str, usize)) {
        let all = cited(&self.answers.iter().map(|a| a.1.as_str()).filter(|a| !a.is_empty()).collect::<Vec<_>>().join("\n\n"), &self.cites);
        if all == self.said { return }
        // What is the same is not told again, from the start of a letter.
        let from = all.char_indices().zip(self.said.chars()).find(|((_, a), b)| a != b).map_or(all.len().min(self.said.len()), |((at, _), _)| at);
        self.said = all;
        draft(&self.said, from);
    }
    fn item(&mut self, item: &Value, hear: &mut dyn FnMut(Heard), draft: &mut dyn FnMut(&str, usize)) {
        let text = |name: &str| item[name].as_str().unwrap_or("").to_owned();
        let key = text("id");
        let step = match item["kind"].as_str().unwrap_or("") {
            "answer_markdown" => {
                let words = text("markdown");
                match self.answers.iter_mut().find(|a| a.0 == key) { Some(old) => old.1 = words, None => self.answers.push((key, words)) }
                return self.tell(draft);
            }
            "step" => {
                let status = text("status");
                // Its title is cut to a line: what it ran, what came out and what it thought come whole beside it.
                let whole = |kind: &str| item["detail"].as_array().into_iter().flatten().find(|d| d["kind"] == kind).and_then(|d| d["text"].as_str()).map(str::to_owned);
                let tool = text("tool_name").to_lowercase();
                let title = match tool.as_str() { "" => whole("note"), "bash" | "shell" => whole("command"), _ => None }.unwrap_or_else(|| text("title"));
                let output = whole("output").map(|o| process::tail(&o, 8_000)).unwrap_or_default();
                // Those have their own place in the conversation, as with the others.
                if title.contains(crate::door::OUT) && title.lines().count() == 1 && own(&title).is_none() && title.split_whitespace().any(|w| APART.contains(&w)) { return }
                let (kind, title, detail, tool) = match own(&title) { Some((name, input)) => (Kind::Tool, super::steps::web(name).to_owned(), given(input), name.to_owned()), None => { let (kind, title, detail) = named(&tool, title); (kind, title, detail, tool) } };
                Step { kind, title, detail, tool, output, running: matches!(status.as_str(), "pending" | "running" | "waiting" | "parked"), failed: matches!(status.as_str(), "failed" | "cancelled"), ..Step::default() }
            }
            "note" | "update" => Step { kind: Kind::Note, title: "Nota".into(), detail: text("markdown"), ..Step::default() },
            "subagent" => Step { title: text("title"), detail: text("url"), ..Step::default() },
            "diff" => {
                let count = |kind: &str| item["lines"].as_array().into_iter().flatten().filter(|l| l["kind"] == kind).count() as u32;
                Step { kind: Kind::Edit, title: text("path"), detail: text("path"), added: count("add"), removed: count("delete"), ..Step::default() }
            }
            "sources" => {
                let webs: Vec<Web> = item["sources"].as_array().into_iter().flatten().filter_map(|s| s["url"].as_str().filter(|u| u.starts_with("http")).map(|u| Web::new(s["title"].as_str().or(s["host"].as_str()).unwrap_or(u), u))).collect();
                if webs.is_empty() { return }
                for one in item["sources"].as_array().into_iter().flatten() {
                    let (Some(n), Some(url)) = (one["number"].as_u64(), one["url"].as_str().filter(|u| u.starts_with("http"))) else { continue };
                    match self.cites.iter_mut().find(|c| c.0 == n) { Some(old) => old.1 = url.into(), None => self.cites.push((n, url.into())) }
                }
                // What it had already said may name them.
                if !self.said.is_empty() { self.tell(draft) }
                Step { title: t!("Buscó en la web").into(), tool: "websearch".into(), brought: webs.len() as u32, webs, ..Step::default() }
            }
            "notice" if item["level"] == "error" => { if self.why.is_empty() { self.why = text("message") } return }
            _ => return,
        };
        let mut step = Step { id: if key.is_empty() { id() } else { key }, ..step };
        let old = self.steps.iter().find(|s| s.id == step.id);
        step.began = old.map_or_else(crate::model::now, |s| s.began);
        if !step.running { step.ended = old.map(|s| s.ended).filter(|e| *e > 0.0).unwrap_or_else(crate::model::now) }
        match self.steps.iter_mut().find(|s| s.id == step.id) { Some(old) => *old = step.clone(), None => self.steps.push(step.clone()) }
        hear(Heard::Step(step));
    }
    fn end(mut self, ask: &Ask) -> End {
        for step in &mut self.steps { step.running = false }
        let mut end = End { model: ask.engine.model.clone(), session: self.session().or(ask.resume.clone()), files: self.files, ..End::default() };
        // What it wants is said as its answer: the next message of the user goes back to that same session.
        let waits = !self.wants.is_empty() || self.code == "interaction_required";
        if self.good || waits {
            if waits {
                if !self.wants.is_empty() { self.said += &format!("\n\n{}", self.wants) }
                if !self.page.is_empty() { self.said += &format!("\n\n{}", tf!("Contéstale aquí o en su página: {url}", url = self.page)) }
            }
            end.ok = true;
            end.text = self.said.trim().into();
        } else {
            end.signed_out = matches!(self.code.as_str(), "sign_in_required" | "credentials_rejected");
            // It never got to open it, so nothing was spent: it begins again, with what was said as text.
            end.lost = ask.resume.is_some() && self.thread.is_empty() && matches!(self.code.as_str(), "invalid_request" | "invalid_arguments");
            let why = match self.code.as_str() {
                "sign_in_required" | "credentials_rejected" => t!("Inicia sesión en Perplexity en Ajustes → Conectores.").to_owned(),
                "credits_exhausted" => format!("{} {}", t!("Perplexity dice que no te quedan créditos para tareas."), tf!("Revisa tu saldo y tu límite de gasto en {url}, o prueba con otro modelo.", url = "https://www.perplexity.ai/account/usage")),
                "update_required" => t!("Tu programa de Perplexity es antiguo. Actualízalo con «perplexity update».").to_owned(),
                _ if self.why.is_empty() => t!("Perplexity no respondió bien.").to_owned(),
                _ => self.why,
            };
            end.text = [self.said.trim(), &why].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n");
        }
        end.steps = self.steps;
        end
    }
}
/// Its citations come as a number between brackets, «[2]», and the pages apart: each becomes a link to its page. What is code, a link
/// already or a number of no page stays as it is.
fn cited(text: &str, pages: &[(u64, String)]) -> String {
    if pages.is_empty() || !text.contains('[') { return text.into() }
    let (mut out, mut fenced) = (String::with_capacity(text.len()), false);
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("```") { fenced = !fenced; out += line; continue }
        if fenced { out += line; continue }
        let (mut rest, mut code) = (line, false);
        while let Some(at) = rest.find(['[', '`']) {
            out += &rest[..at];
            rest = &rest[at..];
            if rest.starts_with('`') { code = !code; out.push('`'); rest = &rest[1..]; continue }
            let inner = rest[1..].find(']').map(|end| &rest[1..=end]);
            let links = inner.filter(|i| !code && !i.is_empty() && !rest[i.len() + 2..].starts_with(['(', ':']))
                .and_then(|i| i.split(',').map(|n| { let n: u64 = n.trim().parse().ok()?; pages.iter().find(|p| p.0 == n).map(|p| format!("[{n}]({})", p.1)) }).collect::<Option<String>>());
            match (links, inner) { (Some(links), Some(i)) => { out += &links; rest = &rest[i.len() + 2..] } _ => { out.push('['); rest = &rest[1..] } }
        }
        out += rest;
    }
    out
}
/// What it stopped to ask, as a person reads it.
fn asked(event: &Value) -> String {
    let mut all = vec![format!("**{}** {}", t!("Perplexity pregunta:"), event["title"].as_str().unwrap_or("")).trim().to_owned()];
    all.extend(event["detail"].as_str().filter(|d| !d.is_empty()).map(str::to_owned));
    for one in event["questions"].as_array().into_iter().flatten() {
        all.extend(one["prompt"].as_str().map(str::to_owned));
        let options: Vec<String> = one["options"].as_array().into_iter().flatten().filter_map(|o| o["label"].as_str()).map(|o| format!("- {o}")).collect();
        if !options.is_empty() { all.push(options.join("\n")) }
    }
    all.join("\n\n")
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::model::{Client, Engine};
    use serde_json::json;

    /// A program that says those lines, and leaves what it was asked in a file beside it.
    fn pretend(lines: &[Value]) -> (PathBuf, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let at = std::env::temp_dir().join(format!("bruh-perplexity-{}", id()));
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("dice"), lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
        let program = at.join("perplexity");
        std::fs::write(&program, "#!/bin/sh\nhere=$(dirname \"$0\")\nprintf '%s\\n' \"$@\" > \"$here/args\"\ncat > \"$here/entra\"\ncat \"$here/dice\"\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        (at, program)
    }
    fn go(at: &Path, program: &Path, resume: Option<&str>, fork: bool) -> (End, Vec<Heard>, String) {
        let ask = Ask { engine: Engine::new(Client::Perplexity, "m1", "low"), prompt: "-hola".into(), home: at.into(), resume: resume.map(str::to_owned), fork, files: vec!["/x/a.png".into()], ..Ask::default() };
        let (mut all, mut last) = (vec![], String::new());
        let end = run(&ask, program, &Hand::default(), &mut |h| all.push(h), &mut |text, from| { assert!(text.is_char_boundary(from) && last.as_bytes()[..from] == text.as_bytes()[..from]); last = text.into(); });
        (end, all, last)
    }
    fn item(kind: &str, of: Value) -> Value { let mut item = of; item["kind"] = json!(kind); json!({"type": "item.updated", "item": item}) }

    #[test]
    fn a_whole_turn() {
        let (at, program) = pretend(&[
            json!({"type": "session.started", "thread_id": "t1", "web_url": "https://www.perplexity.ai/x"}),
            item("step", json!({"id": "s1", "title": "Busca", "tool_name": "Web", "status": "running"})),
            item("step", json!({"id": "s1", "title": "Busca", "tool_name": "Web", "status": "completed"})),
            item("answer_markdown", json!({"id": "a1", "markdown": "Aquí está"})),
            item("answer_markdown", json!({"id": "a1", "markdown": "Aquí estás"})),
            item("sources", json!({"id": "f1", "sources": [{"number": 1, "title": "Uno", "host": "a.com", "url": "https://a.com"}]})),
            json!({"type": "assets.saved", "folder": "/tmp/x", "files": [{"name": "a.pdf", "path": "/tmp/x/a.pdf", "saved": true}, {"name": "b", "path": "/tmp/x/b", "saved": false}]}),
            json!({"type": "turn.completed", "status": "completed"}),
        ]);
        let (end, all, last) = go(&at, &program, None, false);
        assert!(end.ok && end.text == "Aquí estás" && last == end.text && end.session.as_deref() == Some("t1") && end.files == ["/tmp/x/a.pdf"], "{end:?}");
        assert_eq!(end.steps.iter().map(|s| (s.id.as_str(), s.running, s.webs.len())).collect::<Vec<_>>(), [("s1", false, 0), ("f1", false, 1)]);
        assert!(all.iter().any(|h| matches!(h, Heard::Step(s) if s.running)) && all.iter().any(|h| matches!(h, Heard::Opened(s) if s == "t1")));
        let args = std::fs::read_to_string(at.join("args")).unwrap();
        // Not on this computer unless it is told so, and the message by the input.
        assert!(args.contains("--device\ncloud\n--model\nm1\n--effort\nlow\n--attach\n/x/a.png\n-\n") && std::fs::read_to_string(at.join("entra")).unwrap() == "-hola", "{args}");
        go(&at, &program, Some("t1"), false);
        let args = std::fs::read_to_string(at.join("args")).unwrap();
        assert!(args.contains("--resume\nt1") && !args.contains("--model") && !args.contains("--device"), "{args}");
        go(&at, &program, Some("t1"), true);
        let args = std::fs::read_to_string(at.join("args")).unwrap();
        assert!(args.contains("--fork\nt1\n--model\nm1") && !args.contains("--resume"), "{args}");
        let _ = std::fs::remove_dir_all(at);
    }
    #[test]
    fn a_turn_on_this_computer() {
        let (at, program) = pretend(&[
            json!({"type": "session.started", "thread_id": "t1"}),
            item("step", json!({"id": "s1", "title": "Se ejecutó '/A b/bruh-native' tool '/c/afuera-1.json' web_open '{\"url\":\"http://localhost:1\"}'", "tool_name": "bash", "status": "completed"})),
            // Its title says nothing of a command of several lines.
            item("step", json!({"id": "s2", "title": "Se ejecutó un comando", "tool_name": "bash", "status": "completed", "detail": [{"kind": "command", "text": "cd web\nnpm install"}, {"kind": "output", "text": "listo"}]})),
            item("step", json!({"id": "s4", "title": "Se ejecutó un comando", "tool_name": "bash", "status": "completed", "detail": [{"kind": "command", "text": "b(){ '/A b/bruh-native' tool '/c/afuera-1.json' \"$@\"; }\nb web_read\nb web_look '{\"width\":390}'; b tasks '{}'"}]})),
            item("step", json!({"id": "s3", "title": "Se ejecutó un comando", "tool_name": "bash", "status": "completed", "detail": [{"kind": "command", "text": "'/A b/bruh-native' tool '/c/afuera-1.json' tasks '{}'"}]})),
            json!({"type": "turn.completed"}),
        ]);
        let ask = |resume: Option<&str>, fork: bool| Ask { engine: Engine::new(Client::Perplexity, "m1", ""), home: at.clone(), folder: "/mi web".into(), here: true, resume: resume.map(str::to_owned), fork, ..Ask::default() };
        let go = |ask: &Ask| { let end = run(ask, &program, &Hand::default(), &mut |_| {}, &mut |_, _| {}); (end, std::fs::read_to_string(at.join("args")).unwrap()) };
        let (end, args) = go(&ask(None, false));
        assert!(args.contains("--device\nhere\n--cwd\n/mi web\n--model\nm1") && end.session.as_deref() == Some("aqui:t1"), "{args}");
        // A tool of Bruh is said as such, and not as a command.
        assert_eq!((end.steps[0].tool.as_str(), end.steps[0].title.as_str(), end.steps[0].detail.as_str()), ("web_open", "Abrió la web local", "http://localhost:1"));
        assert_eq!((end.steps[1].detail.as_str(), end.steps[1].output.as_str(), end.steps[2].tool.as_str(), end.steps.len()), ("cd web\nnpm install", "listo", "web_look", 3));
        let args = go(&ask(Some("aqui:t1"), false)).1;
        assert!(args.contains("--resume\nt1\n") && !args.contains("--device"), "{args}");
        let args = go(&ask(Some("aqui:t1"), true)).1;
        assert!(args.contains("--fork\nt1\n--device\nhere\n"), "{args}");
        let _ = std::fs::remove_dir_all(at);
    }
    #[test]
    fn its_steps_are_said_as_the_ones_of_the_others() {
        let of = |tool: &str, title: &str| { let (kind, title, detail) = named(tool, title.into()); (kind, title, detail) };
        assert_eq!(of("", "The user asks…"), (Kind::Thinking, "Pensó".into(), "The user asks…".into()));
        for told in ["Se ejecutó ls -a", "Ejecutando ls -a", "Running ls -a", "ls -a"] { assert_eq!(of("bash", told), (Kind::Command, "Ejecutó un comando".into(), "ls -a".into())); }
        assert_eq!(of("read", "Leyendo a.jpeg").1, "Leyó a.jpeg");
        assert_eq!(of("memory_read", "Leyendo 1 elemento guardado").1, "Consultó la memoria");
        assert_eq!(of("web", "Busca"), (Kind::Tool, "Busca".into(), String::new()));
    }
    #[test]
    fn its_citations_lead_to_their_pages() {
        let pages = [(1, "https://a.com/x".to_owned()), (2, "https://b.com".to_owned())];
        let said = |t: &str| cited(t, &pages);
        assert_eq!(said("Sí.[1][2] Más [1, 2]."), "Sí.[1](https://a.com/x)[2](https://b.com) Más [1](https://a.com/x)[2](https://b.com).");
        for same in ["[1](https://z.com)", "`a[1]`", "```\nx[1]\n```\n", "[9] y [] y [", "[1]: https://z.com", "- [ ] ñ [x]"] { assert_eq!(said(same), same); }
        // They come after what cites them, and what was drawn is put right.
        let (at, program) = pretend(&[
            json!({"type": "session.started", "thread_id": "t1"}),
            item("answer_markdown", json!({"id": "a1", "markdown": "Llueve.[1]"})),
            item("sources", json!({"id": "f1", "sources": [{"number": 1, "title": "Uno", "url": "https://a.com/x"}]})),
            json!({"type": "turn.completed"}),
        ]);
        let (end, _, last) = go(&at, &program, None, false);
        assert!(end.text == "Llueve.[1](https://a.com/x)" && last == end.text, "{end:?}");
        let _ = std::fs::remove_dir_all(at);
    }
    #[test]
    fn what_goes_wrong_and_what_it_asks() {
        let open = json!({"type": "session.started", "thread_id": "t1", "web_url": "https://www.perplexity.ai/x"});
        let said = |lines: &[Value], resume: Option<&str>| { let (at, program) = pretend(lines); let end = go(&at, &program, resume, false).0; let _ = std::fs::remove_dir_all(at); end };
        let broke = said(&[open.clone(), json!({"type": "turn.failed", "status": "exhausted", "error": null}), json!({"type": "error", "code": "credits_exhausted", "error": "no"})], None);
        assert!(!broke.ok && broke.text.contains("account/usage"), "{broke:?}");
        assert!(said(&[json!({"error": "sign in", "code": "sign_in_required"})], None).signed_out);
        assert!(said(&[json!({"error": "unknown session", "code": "invalid_request"})], Some("viejo")).lost);
        // Once it opened, it is never asked twice.
        assert!(!said(&[open.clone(), json!({"type": "error", "code": "invalid_request", "error": "no"})], Some("t1")).lost);
        let asks = said(&[open, json!({"type": "interaction.requested", "kind": "questions", "title": "Falta algo", "questions": [{"prompt": "¿Cuál?", "options": [{"label": "La roja"}]}]}), json!({"type": "error", "code": "interaction_required", "error": "x"})], None);
        assert!(asks.ok && ["Falta algo", "¿Cuál?", "- La roja", "https://www.perplexity.ai/x"].iter().all(|w| asks.text.contains(w)), "{asks:?}");
    }
}
