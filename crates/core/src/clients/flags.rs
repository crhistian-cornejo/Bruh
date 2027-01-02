//! How each program is started: its arguments and its surroundings, as `Client.query` and `Job.start` in Swift.
use super::Ask;
use crate::{catalog, connectors::Apps, model::*, process};
use serde_json::{Value, json};
use std::{path::Path, process::Command};

/// What never fits here: tools that act outside the conversation, or that Bruh does himself.
const UNUSED: &str = "CronCreate,CronDelete,RemoteTrigger,SendMessage,SendToProject,EnterWorktree,ExitWorktree,EnterPlanMode,ExitPlanMode,ScheduleWakeup,Workflow,Artifact,DesignSync,PushNotification";

/// The kind of a picture that the clients can see.
pub(super) fn picture(path: &str) -> Option<&'static str> {
    match Path::new(path).extension()?.to_str()?.to_lowercase().as_str() { "png" => Some("image/png"), "jpg" | "jpeg" => Some("image/jpeg"), "gif" => Some("image/gif"), "webp" => Some("image/webp"), _ => None }
}
pub(super) fn words(ask: &Ask) -> String {
    // Claude and Codex get their pictures apart; the others only know them by their path.
    let sees = matches!(ask.engine.client, Client::Claude | Client::Codex);
    attached(&ask.prompt, &ask.files, sees)
}
/// The words, with the path of what does not go as a picture. `sees` when the client gets its pictures apart.
pub fn attached(words: &str, files: &[String], sees: bool) -> String {
    let other: Vec<&str> = files.iter().filter(|f| !sees || picture(f).is_none()).map(String::as_str).collect();
    let mut all = words.to_owned();
    if let Some(names) = numbered(words, files) { all += &format!("\n\nImágenes adjuntas, con el número por el que el usuario las nombra: {names}."); }
    if !other.is_empty() { all += &format!("\n\nArchivos adjuntos por el usuario, léelos si hacen falta:\n{}", other.join("\n")); }
    all
}
/// «@Imagen 2» in the words is the second image that goes with them: which one that is, only when one is named.
fn numbered(words: &str, files: &[String]) -> Option<String> {
    const NAMES: [&str; 3] = ["@imagen ", "@image ", "@图片 "];
    const KINDS: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff"];
    let said = words.to_lowercase();
    if !NAMES.iter().any(|n| said.match_indices(n).any(|(at, _)| said[at + n.len()..].starts_with(|c: char| c.is_ascii_digit()))) { return None; }
    let images = files.iter().filter(|f| Path::new(f).extension().and_then(|e| e.to_str()).is_some_and(|e| KINDS.contains(&e.to_lowercase().as_str())));
    let all: Vec<String> = images.enumerate().map(|(n, f)| format!("{} es «{}»", n + 1, Path::new(f).file_name().unwrap_or_default().to_string_lossy())).collect();
    (!all.is_empty()).then(|| all.join(", "))
}
pub fn pictures(files: &[String]) -> impl Iterator<Item = &String> { files.iter().filter(|f| picture(f).is_some()) }
/// ACP (`Antigravity`, `Devin`, `Grok`) prompt blocks: text first, followed by any base64-encoded images.
pub(crate) fn acp_content(words: &str, files: &[String]) -> Value {
    let mut content = vec![json!({"type": "text", "text": words})];
    content.extend(files.iter().filter_map(|f| Some(json!({"type": "image", "mimeType": picture(f)?, "data": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, std::fs::read(f).ok()?)}))));
    json!(content)
}
pub fn with(mut message: Value, files: &[String]) -> Value {
    let all: Vec<Value> = files.iter().filter_map(|f| Some(json!({"type": "image", "source": {"type": "base64", "media_type": picture(f)?, "data": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, std::fs::read(f).ok()?)}}))).collect();
    if all.is_empty() { return message; }
    let text = message["message"]["content"].take();
    let mut content = if text.is_array() { text.as_array().cloned().unwrap_or_default() } else { vec![json!({"type": "text", "text": text})] };
    content.extend(all);
    message["message"]["content"] = json!(content);
    message
}
/// Codex gets them as files of the computer.
pub(super) fn seen(ask: &Ask) -> Value {
    let mut all = vec![json!({"type": "text", "text": words(ask)})];
    // An app of Codex is named in the turn, so that it loads its tools.
    if let Some(c) = chosen(ask).filter(|c| !c.server()) { all.push(json!({"type": "mention", "name": c.name, "path": format!("app://{}", c.id)})); }
    all.extend(ask.skills.iter().filter(|s| s.scope != "external").map(|s| json!({"type": "skill", "name": s.name, "path": s.path})));
    all.extend(ask.files.iter().filter(|f| picture(f).is_some()).map(|f| json!({"type": "localImage", "path": f})));
    json!(all)
}
pub(super) fn chosen(ask: &Ask) -> Option<&crate::connectors::Connector> { ask.apps.as_ref().and_then(|a| a.chosen.as_ref()) }
/// The folders of what was attached: they are copies of their own, so this opens nothing else.
fn folders(ask: &Ask) -> impl Iterator<Item = String> + '_ { ask.files.iter().filter_map(|f| Path::new(f).parent()).map(|f| f.to_string_lossy().into_owned()) }
/// Bruh's own tools, as each client takes a server.
pub(super) fn bruh(door: &Path) -> (std::path::PathBuf, Value) { (std::env::current_exe().unwrap_or_default(), json!(["mcp", door])) }

/// Whether the configuration of Codex already says which files it reads when there is no `AGENTS.md`.
fn names_its_notes() -> bool { std::fs::read_to_string(crate::catalog::codex_home().join("config.toml")).is_ok_and(|t| t.lines().any(|l| l.trim_start().starts_with("project_doc_fallback_filenames"))) }

pub(super) fn args(ask: &Ask) -> Vec<String> {
    let engine = &ask.engine;
    let mut all: Vec<String> = vec![];
    let add = |all: &mut Vec<String>, flags: &[&str]| all.extend(flags.iter().map(|f| f.to_string()));
    let (model, effort) = (engine.model.as_str(), engine.effort.as_str());
    let (full, writable) = (ask.access == Access::Full, ask.writable);
    if !model.is_empty() && !matches!(engine.client, Client::Codex | Client::Opencode | Client::Antigravity | Client::Devin) { add(&mut all, &["--model", model]); }
    match engine.client {
        // It has no program to start nor to read.
        Client::Perplexity => {}
        Client::Claude => claude(ask, &mut all),
        Client::Codex => {
            all.extend(ask.apps.as_ref().map(Apps::codex_flags).unwrap_or_else(|| ["-c", "features.apps=false"].map(String::from).into()));
            // A project with only the notes of Claude has them read too, unless the user has names of their own for it.
            if !names_its_notes() { add(&mut all, &["-c", "project_doc_fallback_filenames=[\"CLAUDE.md\"]"]); }
            for (_, one) in ask.shut.iter().filter(|s| s.0 == Client::Codex) { add(&mut all, &["-c", &format!("mcp_servers.{one}.enabled=false")]); }
            if let Some(door) = &ask.door {
                let (program, args) = bruh(door);
                // A JSON string is also a TOML string.
                for value in [format!("mcp_servers.bruh.command={}", json!(program)), format!("mcp_servers.bruh.args={args}"), "mcp_servers.bruh.default_tools_approval_mode=\"approve\"".into(), "mcp_servers.bruh.tool_timeout_sec=1800".into()] { add(&mut all, &["-c", &value]); }
            }
            if let Some(limit) = crate::compact::chosen(ask.window, ask.sums) { add(&mut all, &["-c", &format!("model_auto_compact_token_limit={limit}")]); }
            add(&mut all, &["app-server", "--listen", "stdio://"]);
        }
        Client::Devin => {
            if let Some(chosen) = devin(engine) { add(&mut all, &["--model", &chosen]); }
            if full { add(&mut all, &["--permission-mode", "dangerous"]); } else { add(&mut all, &["--sandbox", "--permission-mode", if writable { "accept-edits" } else { "normal" }]); }
            add(&mut all, &["acp"]);
        }
        Client::Cursor => add(&mut all, &["--mode", "ask", "-p", &words(ask)]),
        Client::Grok => grok(ask, &mut all),
        Client::Antigravity => {
            add(&mut all, &["acp"]);
            for folder in folders(ask) { add(&mut all, &["--add-dir", &folder]); }
            add(&mut all, &[if full { "--dangerously-skip-permissions" } else { "--sandbox" }]);
        }
        Client::Opencode => {
            // A private server of its own, so the tools and permissions of this task apply only to it.
            add(&mut all, &["run", "--standalone", "--archived", "--format", "json"]);
            if !model.is_empty() { add(&mut all, &["-m", &if effort.is_empty() { model.into() } else { format!("{model}#{effort}") }]); }
            for file in ask.files.iter().filter(|f| !Path::new(f).is_dir()) { add(&mut all, &["--file", file]); }
            add(&mut all, &["--", &words(ask)]);
        }
    }
    all
}

/// OpenCode again, in the session it had and with the same limits, to hear what the user added.
pub(super) fn again(ask: &Ask, session: &str, words: &str, files: &[String]) -> Vec<String> {
    let mut all: Vec<String> = ["run", "--standalone", "--format", "json", "--session", session].map(String::from).into();
    if !ask.engine.model.is_empty() { all.extend(["-m".into(), if ask.engine.effort.is_empty() { ask.engine.model.clone() } else { format!("{}#{}", ask.engine.model, ask.engine.effort) }]); }
    for file in files.iter().filter(|f| !Path::new(f).is_dir()) { all.extend(["--file".into(), file.clone()]); }
    all.extend(["--".into(), format!("El usuario añadió esto mientras trabajabas; tenlo en cuenta y sigue:\n{words}")]);
    all
}
/// Cursor again, carrying what it had already answered plus what the user added while it worked.
pub(super) fn cursor_again(ask: &Ask, prior: &str, words: &str) -> Vec<String> {
    let mut all = vec![];
    if !ask.engine.model.is_empty() { all.extend(["--model".into(), ask.engine.model.clone()]); }
    let kept: String = prior.chars().take(12_000).collect();
    let prompt = if kept.trim().is_empty() {
        format!("El usuario añadió esto mientras trabajabas; tenlo en cuenta y sigue:\n{words}")
    } else {
        format!("Ya habías contestado esto al usuario:\n{kept}\n\nEl usuario añadió esto mientras trabajabas; tenlo en cuenta y sigue:\n{words}")
    };
    all.extend(["--mode".into(), "ask".into(), "-p".into(), prompt]);
    all
}

/// How Claude asks for permission in that turn. It can change while it waits; its sandbox, told as it starts, cannot.
pub(super) fn mode(ask: &Ask) -> &'static str {
    match ask.access { Access::Plan => "plan", Access::Full | Access::Auto if ask.writable => "acceptEdits", _ => "default" }
}
/// The rules in a file: an order of Windows is short, and does not carry lines. The name says what is in it, so it never changes.
fn house(ask: &Ask) -> Vec<String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    if ask.rules.is_empty() { return vec![]; }
    let mut mark = DefaultHasher::new();
    ask.rules.hash(&mut mark);
    let at = ask.home.join("normas").join(format!("{:016x}.md", mark.finish()));
    let there = !ask.home.as_os_str().is_empty() && (std::fs::read(&at).is_ok_and(|b| b == ask.rules.as_bytes()) || crate::store::write(&at, ask.rules.as_bytes()).is_ok());
    // An agent learns and its orders are others: the ones nobody has started with for a month are not kept.
    if there && let Some(old) = std::time::SystemTime::now().checked_sub(std::time::Duration::from_secs(30 * 86_400)) { sweep(&at, old); }
    // Where it works and the state of its git go in the message: what is left is equal for all, and is read once for all.
    let apart = "--exclude-dynamic-system-prompt-sections".to_owned();
    if there { vec![apart, "--append-system-prompt-file".into(), at.to_string_lossy().into_owned()] } else { vec![apart, "--append-system-prompt".into(), ask.rules.clone()] }
}

/// Takes away the orders of before `old`, once for each time Bruh opens. The ones in use are written again if they are missing.
fn sweep(kept: &Path, old: std::time::SystemTime) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| for file in kept.parent().and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten().map(|f| f.path()) {
        if file != kept && file.extension().is_some_and(|e| e == "md") && file.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < old) { let _ = std::fs::remove_file(file); }
    });
}

fn claude(ask: &Ask, all: &mut Vec<String>) {
    let mut add = |flags: &[&str]| all.extend(flags.iter().map(|f| f.to_string()));
    if !ask.engine.effort.is_empty() { add(&["--effort", &ask.engine.effort]); }
    // Ultra-fast text-only snapshot mode: zero tools, zero skills, zero hooks, zero session files on disk.
    if ask.fast {
        add(&[
            "--verbose", "--output-format", "stream-json", "--input-format", "stream-json", "--include-partial-messages",
            "--strict-mcp-config", "--no-session-persistence", "--disable-slash-commands", "--tools", "",
            "--permission-mode", "default", "--settings", "{\"disableAllHooks\":true,\"showThinkingSummaries\":false}", "-p",
        ]);
        return;
    }
    for flag in house(ask) { add(&[&flag]); }
    // It is told the size of a head, and sums up a bit before it is full.
    if let Some(limit) = crate::compact::chosen(ask.window, ask.sums) { add(&["--autocompact", &(limit + crate::compact::MIN_BUFFER_TOKENS).to_string()]); }
    add(&["--verbose", "--output-format", "stream-json", "--input-format", "stream-json", "--include-partial-messages", "--replay-user-messages", "--permission-prompt-tool", "stdio"]);
    if ask.apps.as_ref().is_none_or(Apps::strict) { add(&["--strict-mcp-config"]); }
    // Mail and other private sources are not left in sessions on disk, and who only looks leaves nothing.
    if ask.peek || chosen(ask).is_some() { add(&["--no-session-persistence"]); }
    if let Some(id) = &ask.resume { add(&["--resume", id]); if ask.fork { add(&["--fork-session"]); } }
    for folder in ask.files.iter().filter(|f| picture(f).is_none()).filter_map(|f| Path::new(f).parent()) { add(&["--add-dir", &folder.to_string_lossy()]); }
    let mut allowed = ask.apps.as_ref().map(Apps::allowed).unwrap_or_else(|| "WebSearch,WebFetch".into());
    if let Some(door) = &ask.door {
        let (program, args) = bruh(door);
        add(&["--mcp-config", &json!({"mcpServers": {"bruh": {"command": program, "args": args}}}).to_string()]);
        allowed += ",mcp__bruh";
    }
    add(&["--allowedTools", &allowed]);
    // Only looking, it does not even have what changes things. Planning, it has the way to hand in the plan.
    let unused = if ask.access == Access::Plan { UNUSED.replace("ExitPlanMode,", "") } else { UNUSED.to_owned() };
    let denied = ask.apps.iter().flat_map(Apps::denied).fold(unused, |all, one| all + "," + &one);
    let denied = if ask.access == Access::Read { denied + ",Edit,Write,MultiEdit,NotebookEdit,Bash,PowerShell" } else { denied };
    // Full reach and nothing to change, as a helper that investigates: it keeps the commands.
    let denied = if ask.access == Access::Full && !ask.writable { denied + ",Edit,Write,MultiEdit,NotebookEdit" } else { denied };
    let denied = ask.shut.iter().filter(|s| s.0 == Client::Claude).fold(denied, |all, (_, one)| all + "," + &crate::connectors::tools_of(one));
    let denied = if ask.alone { denied + ",Agent,Task" } else { denied };
    add(&["--disallowedTools", &denied]);
    // The sandbox holds the commands to its folder. What has to leave it is asked. Windows has none.
    let settings = |free: bool| json!({"showThinkingSummaries": true, "sandbox": {"enabled": !cfg!(windows), "autoAllowBashIfSandboxed": free, "allowUnsandboxedCommands": true}}).to_string();
    let settings = match ask.access {
        Access::Full => json!({"showThinkingSummaries": true, "sandbox": {"enabled": false}}).to_string(),
        Access::Ask if ask.writable => settings(false),
        // Also when it is not going to edit: with no sandbox, each command of a question would have to be asked.
        Access::Auto => settings(true),
        _ => json!({"showThinkingSummaries": true}).to_string(),
    };
    let asked: Vec<String> = ask.apps.iter().flat_map(Apps::asked).collect();
    let settings = if asked.is_empty() { settings } else {
        let mut all: Value = serde_json::from_str(&settings).unwrap_or_default();
        all["permissions"] = json!({"ask": asked});
        all.to_string()
    };
    // The user's skills are all told by name with the beginning of what they are for: whole, they are read again with every message,
    // and `use_skill` looks in all their words.
    let settings = { let mut all: Value = serde_json::from_str(&settings).unwrap_or_default(); all["skillListingMaxDescChars"] = json!(100); all.to_string() };
    // Nor does it set off what the user has for the start of a session.
    let settings = if ask.peek { let mut all: Value = serde_json::from_str(&settings).unwrap_or_default(); all["disableAllHooks"] = json!(true); all.to_string() } else { settings };
    add(&["--permission-mode", mode(ask), "--settings", &settings, "-p"]);
}

/// Whether the client has Bruh's tools in this turn. Devin and Cursor take none. Grok has them in a folder of Bruh's: not in a
/// project, nor when it is going to write in the folder of its chat.
pub fn tooled(client: Client, project: bool, writable: bool) -> bool {
    match client { Client::Devin | Client::Cursor => false, Client::Grok => !project && !writable, _ => true }
}
/// Whether Grok has Bruh's tools in this turn. They go with the session, so they are in no file.
pub(super) fn handed(ask: &Ask) -> bool {
    let own = ask.folder.starts_with(&ask.home) && !ask.home.as_os_str().is_empty();
    ask.door.is_some() && tooled(ask.engine.client, !own, ask.writable)
}

/// What Grok never runs by itself.
const DANGEROUS: [&str; 20] = ["rm", "sudo", "git push", "git reset --hard", "git clean", "curl", "wget", "ssh", "scp", "launchctl", "crontab", "osascript", "defaults write", "defaults delete", "killall", "pkill", "diskutil", "chown", "security", "npm publish"];
fn grok(ask: &Ask, all: &mut Vec<String>) {
    let mut add = |flags: &[&str]| all.extend(flags.iter().map(|f| f.to_string()));
    if !ask.engine.effort.is_empty() { add(&["--effort", &ask.engine.effort]); }
    if ask.fast {
        add(&["--no-memory", "--disable-web-search", "--max-turns", "1", "--permission-mode", "dontAsk", "--deny", "Read", "--deny", "Grep", "--deny", "Edit", "--deny", "Bash", "agent", "--no-leader", "stdio"]);
        return;
    }
    // Without its memory. What is not allowed is refused, since nobody can be asked.
    add(&["--no-memory", "--permission-mode", match ask.access { Access::Full => "bypassPermissions", Access::Plan => "plan", _ => "dontAsk" }]);
    for rule in ["Read", "Grep", "WebSearch", "WebFetch"] { add(&["--allow", rule]); }
    if handed(ask) { add(&["--allow", "mcp__bruh__*"]); }
    match ask.access {
        Access::Full => { add(&["--sandbox", "disabled"]); if !ask.writable { add(&["--deny", "Edit"]); } }
        // Its picture tools count as editing, and a rule against that stops them before anybody is asked. Without the rule it asks,
        // and whoever answers lets through those tools alone.
        _ if !ask.writable && ask.draws => add(&["--deny", "Bash"]),
        _ if !ask.writable => add(&["--deny", "Edit", "--deny", "Bash"]),
        Access::Ask => add(&["--allow", "Edit", "--deny", "Bash"]),
        // Commands run in its sandbox, except the dangerous ones.
        _ => {
            add(&["--allow", "Edit", "--allow", "Bash", "--sandbox", "enabled"]);
            for rule in DANGEROUS { add(&["--deny", &format!("Bash({rule})")]); }
        }
    }
    // One of its own, not the one it shares between windows: its limits are only for this turn.
    add(&["agent", "--no-leader", "stdio"]);
}

/// OpenCode takes its settings whole from the environment: Bruh's tools, and what it may do in the folder. It cannot ask,
/// so what is not allowed here is refused. There is no sandbox: without editing there are no commands; with it, only the
/// looking ones, or every one but the dangerous. The last rule that matches wins, so the order is written by hand.
fn opencode_config(door: Option<&Path>, writable: bool, autonomous: bool, full: bool) -> String {
    let looking = ["ls*", "pwd", "cat *", "head *", "tail *", "wc *", "grep *", "rg *", "git status*", "git diff*", "git log*", "git show*"];
    let mut dangerous = vec!["rm *", "* rm *", "*sudo *", "*git push*", "*git reset --hard*", "*git clean*", "*curl*-X*", "*curl*-d *", "*curl*--data*", "*wget*", "*| sh*", "*| bash*", "*|sh*", "*|bash*", "*ssh *", "*scp *",
        "*launchctl*", "*crontab*", "*osascript*", "*defaults write*", "*defaults delete*", "*killall*", "*pkill*", "*diskutil*", "*shutdown*", "*reboot*", "*chown*", "*.ssh*", "*Keychains*", "*security *", "*publish*", "*uninstall*", "*/etc/*", "*.zshrc*"];
    if cfg!(windows) { dangerous.extend(["del *", "* del *", "rmdir *", "*Remove-Item*", "*format *:*", "*diskpart*", "*reg delete*", "*schtasks*", "*Invoke-WebRequest*", "*Invoke-RestMethod*", "*taskkill*"]); }
    let rules: Vec<(&str, &str)> = if autonomous { std::iter::once(("*", "allow")).chain(dangerous.into_iter().map(|d| (d, "deny"))).collect() }
        else { std::iter::once(("*", "deny")).chain(looking.into_iter().map(|l| (l, "allow"))).chain(["*>*", "*$(*", "*`*", "*--output*"].map(|d| (d, "deny"))).collect() };
    let shell = if writable { format!("{{{}}}", rules.iter().map(|(k, v)| format!("{}:\"{v}\"", json!(k))).collect::<Vec<_>>().join(",")) } else { "\"deny\"".into() };
    let tools = door.map(|d| { let (program, args) = bruh(d); let command: Vec<Value> = std::iter::once(json!(program)).chain(args.as_array().cloned().unwrap_or_default()).collect(); format!(",\"mcp\":{}", json!({"bruh": {"type": "local", "command": command, "enabled": true}})) }).unwrap_or_default();
    if full && !writable { return format!("{{\"permission\":{{\"edit\":\"deny\",\"external_directory\":\"allow\",\"webfetch\":\"allow\",\"bash\":\"allow\"}}{tools}}}"); }
    if full { return format!("{{\"permission\":\"allow\"{tools}}}"); }
    format!("{{\"permission\":{{\"edit\":\"{}\",\"external_directory\":\"deny\",\"webfetch\":\"allow\",\"bash\":{shell}}}{tools}}}", if writable { "allow" } else { "deny" })
}

/// With the plan of the user, never with a key that would be charged apart.
pub(crate) fn unkeyed(order: &mut Command) {
    for (key, _) in std::env::vars_os() {
        let k = key.to_string_lossy();
        if k == "CLAUDE_CONFIG_DIR" || k == "CODEX_HOME" { continue; }
        if k.contains("API_KEY") || k.contains("TOKEN") || k.starts_with("CODEX_") || k.starts_with("CLAUDE") { order.env_remove(&key); }
    }
}
pub(super) fn env(ask: &Ask, order: &mut Command) {
    unkeyed(order);
    order.env("PATH", process::path()).env("NO_COLOR", "1").envs(crate::builds::shared(ask.engine.client == Client::Claude || ask.access == Access::Full));
    use crate::compact::SumUp;
    if (ask.engine.client, ask.sums) == (Client::Claude, SumUp::Never) { order.env("DISABLE_AUTO_COMPACT", "1"); }
    match ask.engine.client {
        Client::Opencode => {
            let config = if ask.fast { "{\"permission\":\"deny\"}".to_owned() } else { opencode_config(ask.door.as_deref(), ask.writable, ask.access != Access::Ask, ask.access == Access::Full) };
            order.env("OPENCODE_CONFIG_CONTENT", config);
        }
        // What Claude leaves in the background dies with its turn, and nobody sees it: with Bruh's tools there is a better one.
        Client::Claude if ask.door.is_some() || ask.keep => { order.env("CLAUDE_CODE_DISABLE_BACKGROUND_TASKS", "1"); }
        // Grok also reads Claude's and Cursor's skills, rules and hooks: thousands of tokens on every question.
        Client::Grok => {
            if let Some(part) = match ask.sums { SumUp::Auto => crate::compact::chosen(ask.window, ask.sums).map(|limit| (limit * 100 / ask.window).clamp(10, 95) as u8), SumUp::At(part) => Some(part), SumUp::Never => Some(100) } { order.env("GROK_AUTO_COMPACT_THRESHOLD_PERCENT", part.to_string()); }
            for vendor in ["CLAUDE", "CURSOR"] { for part in ["SKILLS", "RULES", "AGENTS", "HOOKS"] { order.env(format!("GROK_{vendor}_{part}_ENABLED"), "false"); } }
            for vendor in ["CLAUDE", "CURSOR"] { order.env(format!("GROK_{vendor}_MCPS_ENABLED"), "false"); }
        }
        _ => {}
    }
}

/// The model Devin is asked for: its ids carry the effort (`swe-2-1-high`).
pub(super) fn devin(engine: &Engine) -> Option<String> {
    if engine.model.is_empty() { return None; }
    if engine.effort.is_empty() { return Some(engine.model.clone()); }
    if let Some(uid) = catalog::devin_variant(&engine.model, &engine.effort) { return Some(uid); }
    let stem = engine.model.rsplit_once('-').filter(|(_, s)| catalog::LEVELS.contains(s) || matches!(*s, "none" | "minimal")).map(|(f, _)| f).unwrap_or(&engine.model);
    Some(format!("{stem}-{}", engine.effort))
}
/// The model Gemini is asked for first and the one it keeps if that is not one of its names: its ids carry the effort.
pub(super) fn gemini(engine: &Engine) -> (Option<String>, Option<String>) {
    if engine.model.is_empty() { return (None, None); }
    if engine.effort.is_empty() || catalog::orchestrator(engine.client, &engine.model) { return (Some(engine.model.clone()), None); }
    match catalog::split(&engine.model) {
        (family, Some(_)) => (Some(format!("{family}-{}", engine.effort)), None),
        (family, None) => (Some(format!("{family}-{}", engine.effort)), Some(engine.model.clone())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ask(client: Client, model: &str, effort: &str, access: Access, writable: bool) -> Ask { Ask { engine: Engine::new(client, model, effort), prompt: "hola".into(), access, writable, ..Ask::default() } }
    fn line(a: &Ask) -> String { args(a).join(" ") }
    #[test]
    fn the_model_is_told_which_image_each_number_is() {
        let files: Vec<String> = ["/tmp/barra.PNG", "/tmp/notas.pdf", "/tmp/cielo.jpg"].map(String::from).to_vec();
        // Only the images count, in the order they were given.
        assert_eq!(numbered("Cambia @Imagen 2 por esta", &files).as_deref(), Some("1 es «barra.PNG», 2 es «cielo.jpg»"));
        assert!(numbered("Look at @image 1", &files).is_some() && numbered("看 @图片 1", &files).is_some());
        // With none named, or none to name, nothing is added.
        assert!(numbered("Mira la imagen 2", &files).is_none() && numbered("@Imagen rota", &files).is_none() && numbered("@Imagen 1", &files[1..2]).is_none());
    }
    #[test]
    fn grok_has_its_tools_only_in_a_folder_of_bruh() {
        let mut a = Ask { home: "/casa".into(), folder: "/casa/trabajo/uno".into(), door: Some("/casa/puerta.json".into()), files: vec!["/tmp/a.pdf".into()], ..ask(Client::Grok, "", "", Access::Auto, false) };
        assert!(handed(&a) && line(&a).contains("--allow mcp__bruh__*") && words(&a).contains("/tmp/a.pdf"));
        // In a project, or about to write, it goes without them.
        a.writable = true;
        assert!(!handed(&a) && !line(&a).contains("mcp__bruh"));
        (a.writable, a.folder) = (false, "/tmp".into());
        assert!(!handed(&a) && !line(&a).contains("mcp__bruh"));
    }
    #[test]
    fn each_client_as_on_the_mac() {
        assert_eq!(line(&ask(Client::Devin, "swe-2", "", Access::Full, true)), "--model swe-2 --permission-mode dangerous acp");
        assert_eq!(line(&ask(Client::Devin, "swe-2-1-medium", "high", Access::Auto, true)), "--model swe-2-1-high --sandbox --permission-mode accept-edits acp");
        assert_eq!(line(&ask(Client::Devin, "", "", Access::Auto, false)), "--sandbox --permission-mode normal acp");
        assert_eq!(line(&ask(Client::Cursor, "", "", Access::Auto, true)), "--mode ask -p hola");
        assert_eq!(line(&ask(Client::Opencode, "opencode/deepseek-v4.1-flash-free", "max", Access::Auto, true)), "run --standalone --archived --format json -m opencode/deepseek-v4.1-flash-free#max -- hola");
        let grok = line(&ask(Client::Grok, "grok-4.7", "high", Access::Auto, true));
        assert!(grok.starts_with("--model grok-4.7 --effort high --no-memory --permission-mode dontAsk --allow Read") && grok.contains("--allow Edit --allow Bash --sandbox enabled --deny Bash(rm)") && grok.ends_with("agent --no-leader stdio"));
        assert!(line(&ask(Client::Grok, "", "", Access::Plan, false)).ends_with("--deny Edit --deny Bash agent --no-leader stdio"));
        assert!(line(&ask(Client::Grok, "", "", Access::Full, true)).contains("--permission-mode bypassPermissions") && line(&ask(Client::Grok, "", "", Access::Full, true)).ends_with("--sandbox disabled agent --no-leader stdio"));
        assert_eq!(line(&ask(Client::Antigravity, "gemini-4-neon-low", "high", Access::Auto, true)), "acp --sandbox");
        assert_eq!(gemini(&Engine::new(Client::Antigravity, "gemini-4-neon-low", "high")), (Some("gemini-4-neon-high".into()), None));
        assert_eq!(gemini(&Engine::new(Client::Antigravity, "gemini-pro-orchestrator", "high")), (Some("gemini-pro-orchestrator".into()), None));
        assert_eq!(gemini(&Engine::new(Client::Antigravity, "gemini-4-pro", "high")), (Some("gemini-4-pro-high".into()), Some("gemini-4-pro".into())));
    }
    #[cfg(unix)]
    #[test]
    fn what_each_one_compiles_shares_the_computer() {
        let told = |client| { let mut order = Command::new("nadie"); env(&ask(client, "", "", Access::Auto, true), &mut order); order.get_envs().find(|(k, _)| *k == "CARGO_MAKEFLAGS").and_then(|(_, v)| v?.to_str().map(str::to_owned)) };
        let one = told(Client::Claude).unwrap();
        assert!(one.starts_with("--jobserver-auth=fifo:/") && Client::ALL.iter().all(|c| told(*c).as_ref() == Some(&one)), "{one}");
    }
    #[test]
    fn full_access_only_when_chosen() {
        for access in [Access::Read, Access::Ask, Access::Auto, Access::Plan] {
            for client in Client::ALL {
                let all = line(&ask(client, "", "", access, !access.looks()));
                for open in ["dangerous ", "bypassPermissions", "dangerously", "--sandbox disabled", "\"enabled\":false"] { assert!(!all.contains(open) || open == "\"enabled\":false" && cfg!(windows), "{client:?} {access:?}: {all}"); }
            }
        }
        assert_eq!(Access::default(), Access::Auto);
    }
    #[test]
    fn who_only_reads_with_full_access_keeps_the_terminal() {
        let all = args(&ask(Client::Claude, "", "", Access::Full, false));
        let denied = &all[all.iter().position(|a| a == "--disallowedTools").unwrap() + 1];
        let has = |tool: &str| denied.split(',').any(|d| d == tool);
        assert!(has("Edit") && has("Write") && has("NotebookEdit") && !has("Bash"), "{denied}");
        assert!(line(&ask(Client::Claude, "", "", Access::Full, false)).contains("\"enabled\":false"));
        let looks = line(&ask(Client::Claude, "", "", Access::Read, false));
        assert!(looks.contains(",Bash,"), "{looks}");
        assert!(line(&ask(Client::Grok, "", "", Access::Full, false)).contains("--sandbox disabled --deny Edit agent"));
        let open: Value = serde_json::from_str(&opencode_config(None, false, true, true)).unwrap();
        assert_eq!((open["permission"]["edit"].as_str(), open["permission"]["bash"].as_str(), open["permission"]["external_directory"].as_str()), (Some("deny"), Some("allow"), Some("allow")));
    }
    #[test]
    fn what_opencode_may_do() {
        let looks: Value = serde_json::from_str(&opencode_config(None, false, true, false)).unwrap();
        assert_eq!((looks["permission"]["edit"].as_str(), looks["permission"]["bash"].as_str()), (Some("deny"), Some("deny")));
        let auto = opencode_config(None, true, true, false);
        assert!(auto.find("\"*\":\"allow\"").unwrap() < auto.find("\"rm *\":\"deny\"").unwrap());
        assert_eq!(opencode_config(None, true, true, true), "{\"permission\":\"allow\"}");
    }
}
