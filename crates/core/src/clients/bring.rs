//! The conversations the user had with Claude Code or Codex outside Bruh, brought here to go on with them. Nothing of theirs is
//! changed: the first message here makes a branch of its own of that session, and the one of the terminal stays as it was.
//!
//! What is read is what both wrote on this disk. Their format is theirs and may change: a line that is not understood is passed over.
use super::steps;
use crate::{model::*, text};
use serde_json::Value;
use std::{collections::HashSet, fs::File, io::{BufRead, BufReader, Read}, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

/// One that can be brought.
#[derive(Clone, Debug, PartialEq)]
pub struct Found { pub client: Client, pub id: String, pub path: PathBuf, pub title: String, pub folder: String, pub updated: f64 }

/// How many are offered, the newest first, and how many files are opened to find them.
const OFFERED: usize = 40;
const LOOKED: usize = 400;
/// What is read of each to know what it is about.
const HEAD: u64 = 512 << 10;
/// The longest one that is read whole.
const WHOLE: u64 = 400 << 20;
/// The last messages of the user that are brought: the rest stays in its session, which knows all of it.
const TURNS: usize = 200;

/// The roots of what each client keeps. An account of its own is a folder of its own.
pub fn roots() -> Vec<(Client, PathBuf)> {
    let claude = crate::people::folder(Client::Claude).or_else(|| std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from)).unwrap_or_else(|| crate::process::home().join(".claude"));
    vec![(Client::Claude, claude.join("projects")), (Client::Codex, crate::catalog::codex_home().join("sessions"))]
}
/// The ones there are, but those in `known`, that Bruh has already or made himself.
pub fn look(roots: &[(Client, PathBuf)], known: &HashSet<String>) -> Vec<Found> {
    let mut files: Vec<(SystemTime, Client, PathBuf)> = vec![];
    for (client, root) in roots { walk(root, if *client == Client::Claude { 1 } else { 3 }, &mut |at, path| files.push((at, *client, path))); }
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.into_iter().take(LOOKED).filter_map(|(at, client, path)| {
        let (id, folder, title) = head(client, &path)?;
        (!known.contains(&id)).then(|| Found { client, id, path, title, folder, updated: at.duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) })
    }).take(OFFERED).collect()
}
/// The files of sessions that are exactly so many folders in: further in Claude keeps those of its own helpers.
fn walk(root: &Path, deep: usize, tell: &mut dyn FnMut(SystemTime, PathBuf)) {
    for one in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let (Ok(kind), path) = (one.file_type(), one.path()) else { continue };
        if deep > 0 { if kind.is_dir() { walk(&path, deep - 1, tell); } }
        else if kind.is_file() && path.extension().is_some_and(|e| e == "jsonl") && let Ok(at) = one.metadata().and_then(|m| m.modified()) { tell(at, path); }
    }
}
/// Whose it is and what it is about. Nothing when no person began it.
fn head(client: Client, path: &Path) -> Option<(String, String, String)> {
    let (mut id, mut folder, mut own) = (String::new(), String::new(), client == Client::Claude);
    for line in BufReader::new(File::open(path).ok()?.take(HEAD)).split(b'\n').map_while(Result::ok) {
        let Ok(row) = serde_json::from_slice::<Value>(&line) else { continue };
        if client == Client::Codex && text(&row, "type") == "session_meta" {
            let meta = &row["payload"];
            // Its helpers and what other programs ran, Bruh among them, are nobody's conversation.
            own = meta["source"].as_str().is_some_and(|s| matches!(s, "cli" | "vscode")) && !text(meta, "originator").starts_with("bruh");
            (id, folder) = (text(meta, "id").into(), text(meta, "cwd").into());
        }
        if !own { if id.is_empty() { continue } else { return None } }
        let Some(words) = asked(client, &row) else { continue };
        if client == Client::Claude {
            // What was started without a terminal, as Bruh does.
            if text(&row, "entrypoint").starts_with("sdk") { return None; }
            (id, folder) = (text(&row, "sessionId").into(), text(&row, "cwd").into());
        }
        return (!id.is_empty()).then(|| (id, folder, crate::desk::title(&words)));
    }
    None
}
fn blocks(content: &Value, kinds: &[&str]) -> String {
    if let Some(all) = content.as_str() { return all.into(); }
    content.as_array().into_iter().flatten().filter(|b| kinds.contains(&text(b, "type"))).map(|b| text(b, "text")).collect::<Vec<_>>().join("\n\n")
}
/// What the user wrote in that line. Not what the client puts in his mouth: orders of the terminal, reminders, its own rules.
fn asked(client: Client, row: &Value) -> Option<String> {
    let words = match client {
        Client::Claude => { if text(row, "type") != "user" || row["isMeta"] == true || row["isSidechain"] == true || row["isCompactSummary"] == true { return None; } blocks(&row["message"]["content"], &["text"]) }
        _ => { let p = &row["payload"]; if text(row, "type") != "response_item" || text(p, "type") != "message" || text(p, "role") != "user" { return None; } blocks(&p["content"], &["input_text", "text"]) }
    };
    let words = words.trim();
    let theirs = words.is_empty() || words.starts_with("# AGENTS.md") || ["<command-", "<local-command", "<system-reminder", "<environment_context", "<user_instructions", "<permissions", "<turn_aborted", "<bash-", "<task-notification"].iter().any(|m| words.starts_with(m));
    (!theirs).then(|| words.to_owned())
}
fn when(row: &Value) -> f64 { chrono::DateTime::parse_from_rfc3339(text(row, "timestamp")).map_or(0.0, |d| d.timestamp_millis() as f64 / 1_000.0) }

/// What was said in it, as a conversation of Bruh, and the model that was answering.
pub fn read(found: &Found) -> crate::Done<(Vec<Item>, String)> {
    let file = File::open(&found.path).map_err(|_| t!("Esa conversación ya no está en su sitio."))?;
    if file.metadata().is_ok_and(|m| m.len() > WHOLE) { return Err(t!("Esa conversación es demasiado grande para traerla.").into()); }
    let (mut items, mut model): (Vec<Item>, String) = Default::default();
    for line in BufReader::new(file).split(b'\n').map_while(Result::ok) {
        let Ok(row) = serde_json::from_slice::<Value>(&line) else { continue };
        let at = when(&row);
        if let Some(words) = asked(found.client, &row) { items.push(Item { created: at, ..Item::mine(&words) }); continue; }
        // An answer comes in many lines, one for each thing it says or does: they are one until the user speaks again.
        let answer = |items: &mut Vec<Item>, model: &str, words: &str, step: Option<Step>| {
            if items.is_empty() || words.trim().is_empty() && step.is_none() { return; }
            if items.last().is_none_or(|i| i.mine) { items.push(Item { client: Some(found.client), model: model.to_owned(), created: at, ..Item::note("", false) }); }
            let last = items.last_mut().expect("just there");
            // What it said before doing something else is a step of its work; the answer is the last it says.
            if step.is_some() && !last.text.is_empty() { let said = std::mem::take(&mut last.text); last.steps.push(Step { id: id(), kind: Kind::Note, title: "Nota".into(), detail: said, ..Step::default() }); }
            if !words.trim().is_empty() { if !last.text.is_empty() { last.text += "\n\n"; } last.text += words.trim(); }
            last.steps.extend(step);
            (last.seconds, last.model) = ((at - last.created).max(last.seconds), model.to_owned());
        };
        match found.client {
            Client::Claude if text(&row, "type") == "assistant" && row["isSidechain"] != true => {
                let m = &row["message"];
                if !text(m, "model").is_empty() && !text(m, "model").starts_with('<') { model = text(m, "model").into(); }
                for b in m["content"].as_array().into_iter().flatten() {
                    match text(b, "type") { "text" => answer(&mut items, &model, text(b, "text"), None), "tool_use" => answer(&mut items, &model, "", Some(steps::tool(text(b, "id"), text(b, "name"), &b["input"]))), _ => {} }
                }
            }
            Client::Codex if text(&row, "type") == "turn_context" => if !text(&row["payload"], "model").is_empty() { model = text(&row["payload"], "model").into(); },
            Client::Codex if text(&row, "type") == "response_item" => {
                let p = &row["payload"];
                match text(p, "type") {
                    "message" if text(p, "role") == "assistant" => answer(&mut items, &model, &blocks(&p["content"], &["output_text", "text"]), None),
                    "function_call" => { let input = serde_json::from_str(text(p, "arguments")).unwrap_or_default(); answer(&mut items, &model, "", Some(steps::tool(text(p, "call_id"), text(p, "name"), &input))) }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    let mine: Vec<usize> = items.iter().enumerate().filter(|i| i.1.mine).map(|i| i.0).collect();
    if mine.is_empty() { return Err(t!("Esa conversación no tiene mensajes que traer.").into()); }
    items.drain(..mine[mine.len().saturating_sub(TURNS)]);
    Ok((items, model))
}

impl crate::desk::Desk {
    /// The sessions of outside that are not here yet. Reads the disk: never from the thread of a window.
    pub fn outside(&self) -> Vec<Found> {
        look(&roots(), &self.brought())
    }
    /// The sessions that are here already: those of each conversation, and the one it was brought from.
    fn brought(&self) -> HashSet<String> { self.read(|s| s.chats.iter().flat_map(|c| c.sessions.iter().map(|s| s.id.clone()).chain(Some(c.brought.clone()).filter(|b| !b.is_empty()))).chain(s.archived.iter().filter(|a| !a.brought.is_empty()).map(|a| a.brought.clone())).collect()) }
    /// Brings one, and gives the conversation it is here.
    pub fn bring_in(&self, found: &Found) -> crate::Done<String> {
        let (items, model) = read(found)?;
        if let Some(there) = self.read(|s| s.chats.iter().find(|c| c.brought == found.id || c.sessions.iter().any(|s| s.id == found.id)).map(|c| c.id.clone())) { return Ok(there); }
        let project = Some(found.folder.clone()).filter(|f| Path::new(f).is_dir() && Path::new(f) != crate::process::home());
        // Its session is only good where it was: a folder that is gone leaves what was said, and another begins with it.
        let sessions = project.iter().map(|folder| Session { client: found.client, id: found.id.clone(), last: items.last().map(|i| i.id.clone()).unwrap_or_default(), folder: folder.clone(), fork: true, account: self.account_now(found.client) }).collect();
        if let Some(p) = &project { self.keep_space(p); }
        let chat = Chat { title: found.title.clone(), named: true, engine: Engine::new(found.client, &model, ""), access: self.read(|s| s.prefs.access), created: items[0].created, updated: found.updated, items, sessions, project, brought: found.id.clone(), ..Chat::default() };
        let key = chat.id.clone();
        self.change(|s| { s.chats.insert(0, chat); s.chat_mut(&key); });
        Ok(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn place() -> PathBuf { let at = std::env::temp_dir().join(format!("bruh-traer-{}", id())); std::fs::create_dir_all(&at).unwrap(); at }
    fn write(at: PathBuf, rows: &[Value]) { std::fs::create_dir_all(at.parent().unwrap()).unwrap(); std::fs::write(at, rows.iter().map(|r| format!("{r}\n")).collect::<String>() + "{roto\n").unwrap(); }
    use serde_json::json;
    fn claude(session: &str, entry: &str) -> Vec<Value> {
        let row = |kind: &str, content: Value, more: Value| { let mut r = json!({"type": kind, "sessionId": session, "cwd": "/no/esta", "entrypoint": entry, "timestamp": "2026-12-20T10:00:00.000Z", "message": {"model": "claude-opus-5-6", "content": content}}); for (k, v) in more.as_object().unwrap() { r[k] = v.clone(); } r };
        vec![json!({"type": "queue-operation"}), row("user", json!("<command-name>/clear</command-name>"), json!({})), row("user", json!("Arregla el botón de guardar"), json!({})),
            row("assistant", json!([{"type": "thinking", "thinking": "…"}, {"type": "text", "text": "Voy a mirarlo."}]), json!({})), row("assistant", json!([{"type": "tool_use", "id": "t1", "name": "Read", "input": {"file_path": "/a/b.rs"}}]), json!({})),
            row("user", json!([{"type": "tool_result", "tool_use_id": "t1", "content": "fn a() {}"}]), json!({})), row("assistant", json!([{"type": "text", "text": "de un ayudante"}]), json!({"isSidechain": true})), row("assistant", json!([{"type": "text", "text": "Listo."}]), json!({}))]
    }
    #[test]
    fn one_of_claude_comes_with_what_was_said_and_done() {
        let at = place();
        write(at.join("claude/-p/uno.jsonl"), &claude("s-uno", "cli"));
        // What Bruh started, and what a helper of Claude left further in, are not conversations of the user.
        write(at.join("claude/-p/bruh.jsonl"), &claude("s-bruh", "sdk-cli"));
        write(at.join("claude/-p/s-uno/subagents/x.jsonl"), &claude("s-sub", "cli"));
        let roots = [(Client::Claude, at.join("claude"))];
        let all = look(&roots, &HashSet::new());
        assert_eq!(all.iter().map(|f| (f.id.as_str(), f.title.as_str())).collect::<Vec<_>>(), [("s-uno", "Arregla el botón de guardar")]);
        assert!(look(&roots, &HashSet::from(["s-uno".to_owned()])).is_empty(), "la que ya está no se ofrece");
        let (items, model) = read(&all[0]).unwrap();
        assert_eq!((items.len(), items[0].mine, items[1].text.as_str(), model.as_str()), (2, true, "Listo.", "claude-opus-5-6"));
        assert_eq!(items[1].steps.iter().map(|s| (s.kind, s.detail.as_str())).collect::<Vec<_>>(), [(Kind::Note, "Voy a mirarlo."), (Kind::Tool, "/a/b.rs")]);
        std::fs::remove_dir_all(at).unwrap();
    }
    #[test]
    fn one_of_codex_too_but_not_its_helpers() {
        let at = place();
        let rows = |id: &str, source: Value, from: &str| vec![json!({"type": "session_meta", "payload": {"id": id, "cwd": "/no/esta", "source": source, "originator": from}}), json!({"type": "turn_context", "payload": {"model": "gpt-6.3-astra"}}),
            json!({"type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "<environment_context>x</environment_context>"}]}}), json!({"type": "response_item", "timestamp": "2026-12-20T10:00:00Z", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "Sube la versión"}]}}),
            json!({"type": "response_item", "payload": {"type": "function_call", "call_id": "c", "name": "shell", "arguments": "{\"command\":\"ls\"}"}}), json!({"type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "Subida."}]}})];
        write(at.join("2026/12/20/rollout-a.jsonl"), &rows("a", json!("cli"), "codex_cli_rs"));
        write(at.join("2026/12/20/rollout-b.jsonl"), &rows("b", json!({"subagent": "x"}), "codex_cli_rs"));
        write(at.join("2026/12/20/rollout-c.jsonl"), &rows("c", json!("vscode"), "bruh_native"));
        let all = look(&[(Client::Codex, at.clone())], &HashSet::new());
        assert_eq!(all.iter().map(|f| (f.id.as_str(), f.title.as_str())).collect::<Vec<_>>(), [("a", "Sube la versión")]);
        let (items, model) = read(&all[0]).unwrap();
        assert_eq!((items.len(), items[1].text.as_str(), items[1].steps.len(), model.as_str()), (2, "Subida.", 1, "gpt-6.3-astra"));
        std::fs::remove_dir_all(at).unwrap();
    }
    #[test]
    fn brought_it_goes_on_in_a_branch_of_its_session() {
        let at = place();
        let mut rows = claude("s-rama", "cli");
        for r in &mut rows { if r["cwd"].is_string() { r["cwd"] = json!(at); } }
        write(at.join("claude/-p/uno.jsonl"), &rows);
        let found = look(&[(Client::Claude, at.join("claude"))], &HashSet::new()).remove(0);
        let desk = crate::desk::Desk::open(at.join("casa"), Client::ALL.into_iter().map(|c| (c, PathBuf::from("/usr/bin/false"))).collect());
        let key = desk.bring_in(&found).unwrap();
        let c = desk.read(|s| s.chat(&key).cloned().unwrap());
        assert_eq!((c.sessions[0].id.as_str(), c.sessions[0].fork, &c.sessions[0].last), ("s-rama", true, &c.items[1].id));
        assert_eq!(desk.bring_in(&found).unwrap(), key, "dos veces es la misma");
        // The first message makes a session of its own, and the one of the terminal is still the same conversation.
        desk.edit(&key, |c| c.sessions[0].id = "s-nueva".into());
        assert!(desk.brought().contains("s-rama"));
        assert_eq!(desk.bring_in(&found).unwrap(), key);
        desk.close();
        std::fs::remove_dir_all(at).unwrap();
    }
}
