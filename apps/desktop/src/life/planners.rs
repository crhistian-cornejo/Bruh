//! The other two that can write a plan when there is no Claude, without tools of their own (`Planner.swift`): Codex by its
//! app server with everything turned off, and Grok with shell, editing and the web denied. Titles are asked the same way.
use bruh_core::process;
use serde_json::{Value, json};
use std::{io::{BufRead, BufReader, Write}, path::Path, process::{Child, Command, Stdio}, sync::mpsc, time::{Duration, Instant}};

/// What Codex could do on its own, all of it off. Only what its version has is named.
const OFF: [&str; 23] = ["shell_tool", "unified_exec", "plugins", "apps", "browser_use", "browser_use_external", "computer_use", "in_app_browser", "image_generation", "view_image", "multi_agent", "multi_agent_v2",
    "memories", "hooks", "goals", "sleep_tool", "web_search_request", "web_search_cached", "standalone_web_search", "skill_mcp_dependency_install", "request_permissions_tool", "chronicle", "fast_mode"];
const MORE_OFF: [&str; 2] = ["mcp_connection_sharing", "js_repl"];
/// The fastest of the account first.
const QUICK: [&str; 6] = ["gpt-6-luna", "gpt-5.6-luna", "gpt-6.1-terra", "gpt-6.2-sol", "gpt-6.1-sol", "gpt-6-sol"];

/// An empty folder of its own, gone when it is dropped.
struct Place(std::path::PathBuf);
impl Place {
    fn new() -> Option<Place> { let at = std::env::temp_dir().join(format!("bruh-{}", bruh_core::model::id())); std::fs::create_dir(&at).ok()?; Some(Place(at)) }
}
impl Drop for Place { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
struct Running(Child);
impl Drop for Running { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }

/// Nothing of the environment but who the user is.
fn order(program: &Path, place: &Path) -> Command {
    let mut order: Command = process::order(program);
    order.current_dir(place).env_clear().env("PATH", process::path()).env("NO_COLOR", "1");
    for name in ["HOME", "USER", "USERPROFILE", "USERNAME", "APPDATA", "LOCALAPPDATA", "SystemRoot", "SystemDrive", "ComSpec", "TEMP", "TMP", "PATHEXT"] { if let Some(value) = std::env::var_os(name) { order.env(name, value); } }
    order.stderr(Stdio::null());
    order
}
/// What it prints, or nothing when it takes too long.
fn output(order: Command, seconds: u64) -> Option<String> { until(order, seconds, |_| false) }
/// What it prints until it is enough. After it answers, Grok can stay up to 18 seconds more writing its own summary: waiting
/// for its end lost answers that were already here.
fn until(mut order: Command, seconds: u64, enough: impl Fn(&str) -> bool) -> Option<String> {
    let mut child = Running(order.stdin(Stdio::null()).stdout(Stdio::piped()).spawn().ok()?);
    let mut out = child.0.stdout.take()?;
    let (tell, told) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || { let mut part = [0u8; 4096]; while let Ok(n @ 1..) = std::io::Read::read(&mut out, &mut part) { if tell.send(part[..n].to_vec()).is_err() { return; } } });
    let (limit, mut all) = (Instant::now() + Duration::from_secs(seconds), Vec::new());
    loop {
        match told.recv_timeout(limit.saturating_duration_since(Instant::now())) {
            Ok(part) => { all.extend(part); if enough(&String::from_utf8_lossy(&all)) { break; } }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => return None,
        }
    }
    Some(String::from_utf8_lossy(&all).into_owned())
}
/// The first object written in a text, whatever surrounds it.
pub fn object(text: &str) -> Option<Value> {
    let (a, b) = (text.find('{')?, text.rfind('}')?);
    serde_json::from_str(text.get(a..=b)?).ok()
}

pub fn grok(program: &Path, instructions: &str, schema: &str, text: &str, seconds: u64) -> Option<Value> {
    let place = Place::new()?;
    let asked = format!("{instructions}\nResponde solo con un objeto JSON que cumpla este esquema, sin texto alrededor:\n{schema}\n\nPetición: {text}");
    let mut order = order(program, &place.0);
    order.args(["--no-memory", "--output-format", "json", "-m", "grok-4.7-build-fast", "--permission-mode", "dontAsk", "--deny", "Bash", "--deny", "Edit", "--disable-web-search", "-p", &asked]);
    // Grok also reads what Claude and Cursor left: thousands of tokens on every question.
    for from in ["CLAUDE", "CURSOR"] { for what in ["SKILLS", "RULES", "AGENTS", "HOOKS", "MCPS"] { order.env(format!("GROK_{from}_{what}_ENABLED"), "false"); } }
    let reply: Value = serde_json::from_str(&until(order, seconds, |all| serde_json::from_str::<Value>(all).is_ok())?).ok()?;
    object(reply["result"].as_str().or(reply["text"].as_str())?)
}
/// OpenCode with the model of the conversation, in a server of its own and with nothing allowed. Its free models refuse a plain «deny» to
/// everything, so what it could do is named.
pub fn opencode(program: &Path, model: &str, asked: &str, seconds: u64) -> Option<Value> {
    let place = Place::new()?;
    let mut order = order(program, &place.0);
    order.args(["run", "--standalone", "--archived", "--format", "json"]).env("OPENCODE_CONFIG_CONTENT", r#"{"permission":{"bash":"deny","edit":"deny","webfetch":"deny","websearch":"deny","task":"deny","external_directory":"deny"}}"#);
    if !model.is_empty() { order.args(["-m", model]); }
    order.args(["--", asked]);
    let said = |all: &str| object(&all.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|e| e["type"] == "text").filter_map(|e| e["part"]["text"].as_str().map(str::to_owned)).collect::<String>());
    said(&until(order, seconds, |all| said(all).is_some())?)
}
/// Antigravity, which answers in plain words.
pub fn antigravity(program: &Path, asked: &str, seconds: u64) -> Option<Value> {
    let place = Place::new()?;
    let mut order = order(program, &place.0);
    order.args(["-p", asked, "--sandbox"]);
    object(&until(order, seconds, |all| object(all).is_some())?)
}

/// One thread of Codex with no tools: anything it tries to use spoils the answer.
pub fn codex(program: &Path, instructions: &str, schema: &Value, text: &str, seconds: u64) -> Option<Value> {
    let place = Place::new()?;
    let quick = |arguments: &[String]| { let mut o = order(program, &place.0); o.args(arguments); output(o, 10).unwrap_or_default() };
    let words = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let features: Vec<String> = quick(&words(&["features", "list"])).lines().filter_map(|l| l.split(' ').next().map(str::to_owned)).collect();
    // Without knowing what it has, nothing can be turned off.
    if !features.iter().any(|f| f == "shell_tool") { return None; }
    let mut flags: Vec<String> = OFF.iter().chain(&MORE_OFF).filter(|o| features.iter().any(|f| f == *o)).flat_map(|o| ["--disable".to_owned(), o.to_string()]).collect();
    let listed = quick(&flags.iter().cloned().chain(words(&["mcp", "list", "--json"])).collect::<Vec<_>>());
    for server in serde_json::from_str::<Vec<Value>>(&listed).unwrap_or_default() {
        if let Some(name) = server["name"].as_str().filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')) { flags.extend(["-c".to_owned(), format!("mcp_servers.{name}.enabled=false")]); }
    }
    flags.extend(words(&["-c", "web_search=\"disabled\"", "-c", "history.persistence=\"none\"", "-c", "analytics.enabled=false", "app-server"]));
    let mut server = order(program, &place.0);
    let mut child = Running(server.args(&flags).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().ok()?);
    let (mut input, out) = (child.0.stdin.take()?, child.0.stdout.take()?);
    let (tell, told) = mpsc::channel::<Value>();
    std::thread::spawn(move || for line in BufReader::new(out).lines().map_while(Result::ok) { if let Ok(event) = serde_json::from_str(&line) { if tell.send(event).is_err() { return; } } });
    let until = Instant::now() + Duration::from_secs(seconds);
    let next = || told.recv_timeout(until.saturating_duration_since(Instant::now())).ok();
    let mut serial = 0;
    let mut request = |method: &str, params: Value| -> Option<Value> {
        serial += 1;
        writeln!(input, "{}", json!({"id": serial, "method": method, "params": params})).and_then(|_| input.flush()).ok()?;
        loop {
            let event = next()?;
            // Nothing is ever asked here: a question means something is not as it should.
            if !event["id"].is_null() && !event["method"].is_null() { return None; }
            if event["id"] == serial { return event["error"].is_null().then(|| event["result"].clone()); }
        }
    };
    request("initialize", json!({"clientInfo": {"name": "bruh_native", "version": env!("CARGO_PKG_VERSION")}, "capabilities": {"experimentalApi": true}}))?;
    let models = request("model/list", json!({"limit": 100, "modelProvider": "openai"}))?;
    let model = QUICK.iter().find(|q| models["data"].as_array().is_some_and(|all| all.iter().any(|m| m["id"] == **q)))?;
    let thread = request("thread/start", json!({"ephemeral": true, "approvalPolicy": "never", "sandbox": "read-only", "model": model, "cwd": place.0, "baseInstructions": instructions,
        "developerInstructions": "No uses herramientas ni archivos. Solo responde con lo que se te pide.", "config": {"web_search": "disabled"}}))?["thread"]["id"].as_str()?.to_owned();
    request("turn/start", json!({"threadId": thread, "input": [{"type": "text", "text": text}], "outputSchema": schema, "effort": "low"}))?;
    let mut last = String::new();
    loop {
        let event = next()?;
        let (params, method) = (&event["params"], event["method"].as_str().unwrap_or(""));
        if method == "error" { return None; }
        if params["threadId"] != thread.as_str() { continue; }
        let kind = params["item"]["type"].as_str().unwrap_or("");
        match method {
            "item/started" if !["userMessage", "agentMessage", "reasoning", "plan"].contains(&kind) => return None,
            "item/completed" if kind == "agentMessage" => last = params["item"]["text"].as_str().unwrap_or("").to_owned(),
            "turn/completed" => return object(&last),
            _ => {}
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;
    fn script(name: &str, body: &str) -> std::path::PathBuf {
        let at = std::env::temp_dir().join(format!("bruh-planner-{name}-{}", std::process::id()));
        std::fs::write(&at, format!("#!/bin/sh\n{body}")).unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o700)).unwrap();
        at
    }
    #[test]
    fn codex_answers_with_everything_off_and_is_not_trusted_if_it_uses_a_tool() {
        let fake = |name: &str, item: &str| script(name, &format!(r#"
case "$*" in
  *"features list"*) echo "shell_tool stable true"; echo "apps stable true";;
  *"mcp list"*) echo '[{{"name":"mio"}},{{"name":"malo; x"}}]';;
  *app-server*)
    case "$*" in *"--disable shell_tool"*"mcp_servers.mio.enabled=false"*) ;; *) exit 1;; esac
    case "$*" in *malo*) exit 1;; esac
    read a; echo '{{"id":1,"result":{{}}}}'
    read a; echo '{{"id":2,"result":{{"data":[{{"id":"gpt-6.2-sol"}}]}}}}'
    read a; echo '{{"id":3,"result":{{"thread":{{"id":"t"}}}}}}'
    read a; echo '{{"id":4,"result":{{}}}}'
    echo '{{"method":"item/started","params":{{"threadId":"t","item":{{"type":"{item}"}}}}}}'
    echo '{{"method":"item/completed","params":{{"threadId":"t","item":{{"type":"agentMessage","text":"{{\"titulo\":\"Hola\"}}"}}}}}}'
    echo '{{"method":"turn/completed","params":{{"threadId":"t"}}}}'
    sleep 5;;
esac
"#));
        let (good, bad) = (fake("bien", "reasoning"), fake("mal", "commandExecution"));
        assert_eq!(super::codex(&good, "i", &json!({}), "t", 20), Some(json!({"titulo": "Hola"})));
        assert_eq!(super::codex(&bad, "i", &json!({}), "t", 20), None);
        for f in [good, bad] { let _ = std::fs::remove_file(f); }
    }
    #[test]
    fn grok_answers_among_other_words() {
        let fake = script("grok", r#"case "$*" in *"--deny Bash"*) echo '{"result":"Aquí va: {\"kind\":\"agent\"} y ya"}';; esac"#);
        assert_eq!(super::grok(&fake, "i", "{}", "t", 20), Some(json!({"kind": "agent"})));
        let _ = std::fs::remove_file(fake);
    }
}
