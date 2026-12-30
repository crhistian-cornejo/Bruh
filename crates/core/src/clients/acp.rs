//! The clients that work as an ACP server, so they can take more words while they work: Antigravity (`agy acp`), Grok
//! (`grok agent stdio`) and Devin (`devin acp`).
use super::{Heard, edits, flags, read::Read, steps};
use crate::{change::Code, model::{Access, Client, Head, Kind}, text, todo, webs};
use serde_json::{Value, json};
use std::collections::HashMap;

pub(super) const OPENING: u64 = 1;
const SESSION: u64 = 2;
const PLAIN_MODEL: u64 = 3;
const MODEL: u64 = 4;
const MODE: u64 = 5;
const INFO: u64 = 6;
const PROMPT: u64 = 10;

pub(super) fn message(id: u64, method: &str, params: Value) -> Value { json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}) }

/// What the reader keeps between lines.
#[derive(Default)]
pub(super) struct Gemini {
    saying: Option<usize>, step: usize, calls: HashMap<String, (usize, Value)>, said: String,
    /// The task was given. What comes before it is an old session being told again.
    begun: bool, /// Times it was told to wait for its own helper.
    asked_again: u8,
    /// The active ACP prompt id: a rejected steered prompt never aborts this turn.
    active: u64,
    /// Up to which of the prompts put in while it worked its words have been parted.
    parted: Option<u64>,
    window: u64,
    /// The tool whose input Grok is giving as it writes it, by its place in the answer.
    writing: Option<u64>,
    /// True once `usage_update` reported real per-window context usage in this turn.
    context_seen: bool,
    /// Something was refused, which ends its turn without a word. Times it was told to go on.
    refused: bool, told: u8,
}

#[cfg(test)]
impl Gemini { pub fn start(&mut self) { self.begun = true; } }

pub(super) fn read(r: &mut Read, event: &Value, hear: &mut dyn FnMut(Heard)) {
    if let Some(method) = event["method"].as_str() {
        if !event["id"].is_null() { return request(r, method, event, hear); }
        if method == "session/update" && r.gemini.begun { update(r, &event["params"]["update"], hear); }
        // Its helpers have a session of their own.
        if method == "_x.ai/session_notification" && r.gemini.begun && event["params"]["sessionId"] == r.main.as_str() { ahead(r, &event["params"]["update"], hear); }
        return;
    }
    let Some(id) = event["id"].as_u64() else { return };
    let (error, result) = (&event["error"], &event["result"]);
    let client = r.ask.engine.client;
    match id {
        OPENING => {
            if !error.is_null() { return end(r, error, false, hear); }
            // Grok names the tools by their server, and Antigravity's own are told apart by this one.
            let name = if client == Client::Grok { "bruh" } else { "bruh_bruh" };
            let door = r.ask.door.as_deref().filter(|_| if client == Client::Antigravity { true } else { flags::handed(r.ask) });
            let servers: Vec<Value> = door.map(|d| { let (program, args) = flags::bruh(d); json!({"name": name, "command": program, "args": args, "env": []}) }).into_iter().collect();
            let mut open = json!({"cwd": r.ask.folder, "mcpServers": servers});
            let back = r.ask.resume.as_ref().filter(|_| client == Client::Grok);
            if let Some(session) = back { open["sessionId"] = json!(session); }
            r.hand.write(&message(SESSION, if back.is_some() { "session/load" } else { "session/new" }, open));
        }
        SESSION => {
            let back = r.ask.resume.as_deref().filter(|_| client == Client::Grok);
            // The session it had to go on with is gone.
            if back.is_some() && !error.is_null() { r.out.lost = true; }
            let Some(session) = result["sessionId"].as_str().or(back).filter(|_| error.is_null()) else { return end(r, error, false, hear) };
            r.main = session.into();
            match client {
                Client::Grok => {
                    r.out.session = Some(session.into());
                    let models = &result["models"];
                    let current = text(models, "currentModelId");
                    if r.out.model.is_empty() { r.out.model = current.into(); }
                    r.gemini.window = models["availableModels"].as_array().into_iter().flatten().find(|m| m["modelId"] == current).and_then(|m| m["_meta"]["totalContextTokens"].as_u64()).unwrap_or(0);
                    if r.ask.peek { return usage(r); }
                    // A session that goes on keeps the model it had, whatever it was started with.
                    if back.is_some() && !r.ask.engine.model.is_empty() && current != r.ask.engine.model { r.hand.write(&message(MODEL, "session/set_model", json!({"sessionId": session, "modelId": r.ask.engine.model}))); }
                    // It keeps on disk that it was planning, and would go on refusing to edit once the plan is accepted.
                    if back.is_some() && r.ask.access != Access::Plan { r.hand.write(&message(MODE, "session/set_mode", json!({"sessionId": session, "modeId": "default"}))); }
                    begin(r, hear);
                }
                Client::Devin => {
                    // It pays no attention to the mode it is started with, and would edit when it may only look: the task is not
                    // given to it until it says it is in the right one.
                    let mode = if r.ask.access == Access::Full { "bypass" } else if r.ask.writable { "accept-edits" } else { "ask" };
                    r.hand.write(&message(MODE, "session/set_mode", json!({"sessionId": session, "modeId": mode})));
                }
                _ => {
                    let (chosen, plain) = flags::gemini(&r.ask.engine);
                    if let Some(model) = &chosen { r.out.model = model.clone(); }
                    // If the name with the effort is not one of its models, the plain one stays.
                    if let Some(plain) = &plain { r.hand.write(&message(PLAIN_MODEL, "session/set_model", json!({"sessionId": session, "modelId": plain}))); }
                    if let Some(chosen) = &chosen { r.hand.write(&message(MODEL, "session/set_model", json!({"sessionId": session, "modelId": chosen}))); }
                    // The permission mode of the run: editing without asking only where it may write.
                    if r.ask.writable && r.ask.access != Access::Full { r.hand.write(&message(MODE, "session/set_mode", json!({"sessionId": session, "modeId": "auto"}))); }
                    begin(r, hear);
                }
            }
        }
        MODE if client == Client::Devin => if error.is_null() { begin(r, hear) } else { end(r, error, false, hear) },
        PLAIN_MODEL | MODE => {}
        // One that does not know it is not asked again.
        INFO => { r.asking = !error.is_null(); if let Some(all) = crate::makeup::Makeup::grok(&result["result"]["context"]) { hear(Heard::Makeup(all)); } if r.ask.peek { (r.done, r.out.ok) = (true, true); } }
        MODEL => { if client == Client::Antigravity && !error.is_null() { if let Some(plain) = flags::gemini(&r.ask.engine).1 { r.out.model = plain; } } }
        _ => {
            let active = if r.gemini.active == 0 { PROMPT } else { r.gemini.active };
            // A live steered prompt or interjection rejected while the active prompt runs never aborts the turn:
            // defer it cleanly so the same session delivers it as soon as the active prompt completes.
            if !error.is_null() && id != active && r.hand.defer(&id.to_string()) {
                return;
            }
            let own = if error.is_null() { r.hand.took(&id.to_string()) } else { None };
            let newest = r.hand.steer.lock().unwrap().newest;
            // Only that Grok has what was added: its turn goes on.
            if client == Client::Grok && id != active && Some(id) != newest {
                if error.is_null() {
                    if own.is_some() { end_saying(r, hear); r.took(own, hear); }
                } else {
                    r.hand.refuse(&id.to_string());
                }
                return;
            }
            spent(r, result, hear);
            // A prompt ends as soon as a newer concurrent one comes in, and the newer one carries on with the same work.
            // What it says from there is another message.
            if id != newest.unwrap_or(active) {
                end_saying(r, hear);
                let next = { let s = r.hand.steer.lock().unwrap(); s.waiting.iter().filter_map(|w| w.0.parse::<u64>().ok()).find(|n| *n > id || id == active) };
                if let Some(n) = next { r.gemini.active = n; }
                let one = next.and_then(|n| r.hand.took(&n.to_string()));
                return r.took(own.into_iter().chain(one), hear);
            }
            r.took(own, hear);
            if error.is_null() && !r.hand.over() {
                // Any deferred steers (from a busy ACP server or Grok) or late Grok interjects continue in the same session.
                let added = if client == Client::Grok { r.hand.drain_followup() } else { r.hand.drain_deferred() };
                if !added.is_empty() {
                    let words: Vec<String> = added.iter().map(|w| w.words(true)).collect();
                    let files: Vec<String> = added.iter().flat_map(|w| w.files.iter().cloned()).collect();
                    prompt(r, flags::acp_content(&words.join("\n\n"), &files));
                    end_saying(r, hear);
                    r.took(added, hear);
                } else if client != Client::Grok {
                    // A concurrent `session/prompt` arrived right between reading `newest` and `over()`: hand off `active` cleanly.
                    let next = { let s = r.hand.steer.lock().unwrap(); s.waiting.iter().filter_map(|w| w.0.parse::<u64>().ok()).find(|n| *n > id || id == active) };
                    if let Some(n) = next {
                        end_saying(r, hear);
                        r.gemini.active = n;
                        let one = r.hand.took(&n.to_string());
                        r.took(one, hear);
                    } else {
                        let early = r.hand.early();
                        if !early.is_empty() {
                            let words: Vec<String> = early.iter().map(|w| w.words(true)).collect();
                            let files: Vec<String> = early.iter().flat_map(|w| w.files.iter().cloned()).collect();
                            prompt(r, flags::acp_content(&words.join("\n\n"), &files));
                            end_saying(r, hear);
                            r.took(early, hear);
                        }
                    }
                }
                return;
            }
            // Its pictures are made by a helper, and it ends its turn while that one is still at work. Leaving now would lose the picture.
            if client == Client::Antigravity && r.ask.draws && error.is_null() && result["stopReason"] == "end_turn" && r.gemini.asked_again < 12 && !r.hand.stopped() && crate::board::make::found(&r.out.text, false).is_empty() {
                r.gemini.asked_again += 1;
                end_saying(r, hear);
                prompt(r, json!([{"type": "text", "text": "Espera a que el subagente termine y, cuando el archivo exista, enlázalo con su ruta absoluta entre paréntesis. Compruébalo cada 10 segundos, sin temporizadores más largos. No empieces otra imagen."}]));
                return;
            }
            // A no ends the turn of Gemini where it was, often before it said anything. It is told to go on without that.
            if !r.ask.fast && std::mem::take(&mut r.gemini.refused) && error.is_null() && r.gemini.told < 3 && !r.hand.stopped() {
                r.gemini.told += 1;
                end_saying(r, hear);
                prompt(r, json!([{"type": "text", "text": "Ese paso no está permitido aquí. No lo repitas ni busques otra forma de hacerlo. Para mirar el proyecto usa tus herramientas de lectura y búsqueda. Sigue con lo que pidió el usuario, contéstale, y si algo quedó sin hacer dilo al final."}]));
                return;
            }
            let stopped = result["stopReason"] == "refusal" || result["stopReason"] == "cancelled" && r.out.text.is_empty() && r.out.proposal.is_empty();
            end(r, error, stopped, hear);
        }
    }
}
/// Gives it the task.
fn begin(r: &mut Read, hear: &mut dyn FnMut(Heard)) {
    let mut said = flags::words(r.ask);
    let mut all_files = r.ask.files.clone();
    // Grok answers what is put in as it starts and goes on with the first plan. Said together, it is one task.
    if r.ask.engine.client == Client::Grok {
        let early = r.hand.early();
        for more in &early {
            said += &format!("\n\n{}", more.words(true));
            all_files.extend(more.files.iter().cloned());
        }
        r.took(early, hear);
    }
    let content = flags::acp_content(&said, &all_files);
    r.gemini.begun = true;
    r.gemini.active = PROMPT;
    r.hand.write(&message(PROMPT, "session/prompt", json!({"sessionId": r.main, "prompt": content})));
    r.hand.steer.lock().unwrap().thread = r.main.clone();
    r.hand.ready();
}
/// What fills Grok's head. It is asked while it works, so that the end never waits for it.
fn usage(r: &mut Read) {
    if r.ask.engine.client != Client::Grok || !(r.ask.keep || r.ask.peek) || std::mem::replace(&mut r.asking, true) { return; }
    r.hand.write(&message(INFO, "_x.ai/session/info", json!({"sessionId": r.main})));
}
/// Another one in the same session, which from now on is the one that says when it is over.
fn prompt(r: &mut Read, content: Value) {
    let id = { let mut s = r.hand.steer.lock().unwrap(); s.count += 1; s.newest = Some(s.count); s.count };
    r.gemini.active = id;
    r.hand.write(&message(id, "session/prompt", json!({"sessionId": r.main, "prompt": content})));
}
/// What it counted. Antigravity counts apart what came from the cache; the others have it inside of what was sent.
fn spent(r: &mut Read, result: &Value, hear: &mut dyn FnMut(Heard)) {
    let grok = r.ask.engine.client == Client::Grok;
    let meta = &result["_meta"];
    let usage = if grok { &meta["usage"] } else { &result["usage"] };
    let n = |k: &str| usage[k].as_u64().unwrap_or(0);
    let cached = n("cachedReadTokens") + n("cachedWriteTokens");
    let sent = if r.ask.engine.client == Client::Antigravity { n("inputTokens") } else { n("inputTokens").saturating_sub(cached) };
    // Grok's bill is of the whole turn, and what its head holds is told apart.
    let used = if grok { meta["totalTokens"].as_u64().unwrap_or(0) } else { sent + cached + n("outputTokens") };
    if let Some(model) = meta["modelId"].as_str().filter(|_| grok) { r.out.model = model.into(); }
    // Devin and Antigravity report real context window fill via `usage_update`; `result.usage` is cumulative across all tool steps in the turn.
    let overflow = r.ask.engine.client == Client::Antigravity && r.gemini.window > 0 && used > r.gemini.window;
    if used > 0 && !r.gemini.context_seen && !overflow && r.ask.engine.client != Client::Devin {
        hear(Heard::Context(Head { used, window: r.gemini.window }));
    }
    if sent + cached + n("outputTokens") > 0 {
        let model = if r.out.model.is_empty() { r.ask.engine.client.command().into() } else { r.out.model.clone() };
        let sum = r.out.used.entry(model).or_default();
        *sum = [sum[0] + sent, sum[1] + cached, sum[2] + n("outputTokens")];
    }
}
/// Nobody can be asked: Bruh's own tools go ahead, the rest is refused. With full access, all of it.
fn request(r: &mut Read, method: &str, event: &Value, hear: &mut dyn FnMut(Heard)) {
    let id = &event["id"];
    // Grok's own: the plan it ends with, and what it needs to know before.
    match method.trim_start_matches('_') {
        "x.ai/exit_plan_mode" => {
            if r.ask.access != Access::Plan { r.hand.write(&json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": "approved"}})); return; }
            r.out.proposal = text(&event["params"], "planContent").trim().into();
            // With a yes it would start at once, and with a no it would drop the plan. The turn ends and its session keeps planning,
            // which is what is needed both to change it and to apply it later.
            r.hand.write(&json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": r.main}}));
            return;
        }
        "x.ai/ask_user_question" => if let Some(item) = super::asks::grok(&event["params"]) { return r.asks(item, json!({"kind": "grok", "id": id, "mode": event["params"]["mode"]}), None, hear); },
        _ => {}
    }
    if method != "session/request_permission" { r.hand.write(&json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Not available"}})); return; }
    let call = &event["params"]["toolCall"];
    let args = if call["args"].is_object() { &call["args"] } else { &call["rawInput"] };
    let own = match r.ask.engine.client {
        Client::Antigravity => { let name = text(call, "name"); if name == "call_mcp_tool" { args["ServerName"] == "bruh_bruh" } else { name.contains("bruh_bruh") } }
        Client::Grok => flags::handed(r.ask) && named(call) == Some("use_tool") && text(args, "tool_name").starts_with("bruh__"),
        _ => false,
    };
    // Of a picture, only the tools that make it: their file goes to the folder of the client.
    let draws = r.ask.draws && match r.ask.engine.client {
        Client::Grok => named(call).is_some_and(|n| ["image_gen", "image_edit", "image_to_video", "reference_to_video"].contains(&n)),
        Client::Antigravity => { let name = text(call, "name"); name == "generate_image" || name == "invoke_subagent" && args.to_string().contains("image-generator") }
        _ => false,
    };
    // It searches with the terminal, also when it may only look.
    let looks = r.ask.engine.client == Client::Antigravity && text(call, "name") == "run_command" && args["Cwd"].as_str().is_none_or(|at| std::path::Path::new(at) == r.ask.folder)
        && super::glance::only_looks(text(args, "CommandLine"), &r.ask.folder);
    let yes = !r.ask.fast && (own || draws || looks || r.opened());
    if !yes && r.ask.engine.client == Client::Antigravity { r.gemini.refused = true; }
    let kind = if yes { "allow_once" } else { "reject_once" };
    let outcome = event["params"]["options"].as_array().into_iter().flatten().find(|o| o["kind"] == kind).map_or(json!({"outcome": "cancelled"}), |o| json!({"outcome": "selected", "optionId": o["optionId"]}));
    let mut result = json!({"outcome": outcome});
    // A bare no ends the whole turn of Grok. With a word beside it, it goes on without that.
    if !yes && r.ask.engine.client == Client::Grok { result["_meta"] = json!({"followup_message": "Eso no está permitido aquí. Sigue sin ello y di al final qué quedó sin hacer."}); }
    r.hand.write(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
}
/// Grok's name of a tool: the title is a sentence.
fn named(call: &Value) -> Option<&str> { call["_meta"]["x.ai/tool"]["name"].as_str() }
/// What Devin does, in the names the list of steps knows: it only gives a kind and a sentence.
fn devins(call: &Value) -> (String, Value) {
    let given = &call["rawInput"];
    let path = given["path"].as_str().or(given["file_path"].as_str()).or(call["locations"][0]["path"].as_str()).unwrap_or("");
    match text(call, "kind") {
        "execute" => ("exec_command".into(), json!({"command": given["command"]})),
        "edit" => {
            let changes: Vec<&Value> = call["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "diff").collect();
            let path = changes.first().and_then(|c| c["path"].as_str()).unwrap_or(path);
            ("edit_file".into(), json!({"file_path": path, "old_string": changes.first().map(|c| text(c, "oldText")).unwrap_or(""), "new_string": changes.first().map(|c| text(c, "newText")).unwrap_or("")}))
        }
        "read" => ("read_file".into(), json!({"file_path": path})),
        "search" => ("grep".into(), given.clone()),
        // Its searches are of this kind too: only its own name for the tool tells them apart.
        "fetch" => (if text(&call["_meta"], "cognition.ai/inferenceToolName") == "web_search" { "web_search" } else { "web_fetch" }.into(), given.clone()),
        _ => (call["title"].as_str().unwrap_or("Herramienta").into(), given.clone()),
    }
}
/// What a tool gave back: its words, or what is inside of the raw answer.
fn gave(info: &Value) -> String {
    let words: Vec<&str> = info["content"].as_array().into_iter().flatten().filter_map(|c| c["content"]["text"].as_str()).collect();
    if !words.is_empty() { return steps::said(&json!(words.join("\n"))); }
    // An edit is already seen in the step.
    if info["content"].as_array().is_some_and(|c| c.iter().any(|c| c["type"] == "diff")) { return String::new(); }
    let raw = &info["output"];
    steps::said(if raw["output"]["OkayOutput"].is_null() { raw } else { &raw["output"]["OkayOutput"] })
}
/// The pages of a step on the internet, where each of them tells it.
fn pages(step: &mut crate::model::Step, info: &Value) {
    let act = &info["output"]["action"];
    // Grok searches and opens with the same tool, and says which only at the end. Its answer has nothing to read.
    if step.tool == "websearch" && act.is_object() {
        step.output.clear();
        let url = text(act, "url");
        if url.is_empty() { (step.detail, step.webs) = (text(act, "query").into(), webs::listed(&act["sources"])); }
        else { (step.tool, step.title, step.detail) = ("webfetch".into(), "Leyó una página".into(), url.into()); }
    }
    if step.tool == "websearch" && step.webs.is_empty() { step.webs = webs::listed(&info["_meta"]["cognition.ai/resultUrls"]); }
    let said = step.output.clone();
    webs::learn(step, &said);
}
/// Grok gives each change as soon as it has written it, and runs them all when its answer is over: seconds later when there are several.
fn ahead(r: &mut Read, update: &Value, hear: &mut dyn FnMut(Heard)) {
    if update["sessionUpdate"] != "tool_call_delta_chunk" { return; }
    let place = update["tool_index"].as_u64();
    if let (Some(key), Some(name)) = (update["tool_call_id"].as_str(), update["name"].as_str()) {
        r.gemini.writing = None;
        if r.gemini.calls.contains_key(key) || crate::change::Coming::new(key, name).is_none() { return; }
        end_saying(r, hear);
        r.gemini.step += 1;
        let index = r.gemini.step;
        r.gemini.calls.insert(key.into(), (index, json!({"name": name})));
        r.notice(name);
        r.writes(&format!("g{index}"), name);
        r.gemini.writing = place;
    }
    if let Some(crumb) = update["arguments_delta"].as_str().filter(|_| place.is_some() && place == r.gemini.writing) { r.writing(crumb, hear); }
}
fn update(r: &mut Read, update: &Value, hear: &mut dyn FnMut(Heard)) {
    match text(update, "sessionUpdate") {
        "agent_message_chunk" => {
            let Some(chunk) = update["content"]["text"].as_str() else { return };
            // Devin says the answer to what was put in right after the words it left half said, and only later that those ended.
            let newest = r.hand.steer.lock().unwrap().newest;
            if newest != r.gemini.parted && r.gemini.saying.is_some() && restarts(&r.gemini.said, chunk) {
                end_saying(r, hear);
                let read = r.hand.pending();
                r.took(read, hear);
            }
            if r.gemini.saying.is_none() { r.gemini.parted = newest; }
            if r.gemini.saying.is_none() {
                r.gemini.step += 1;
                r.gemini.saying = Some(r.gemini.step);
                r.gemini.said.clear();
                usage(r);
                if !r.out.text.is_empty() { r.out.text += "\n\n"; }
            }
            r.out.text += chunk;
            r.gemini.said += chunk;
            r.draft(hear);
        }
        "tool_call" | "tool_call_update" => {
            end_saying(r, hear);
            let key = update["toolCallId"].as_str().map(str::to_owned).unwrap_or_else(crate::model::id);
            let (index, mut info) = match r.gemini.calls.get(&key) { Some(known) => known.clone(), None => { r.gemini.step += 1; (r.gemini.step, json!({"name": "Herramienta"})) } };
            // An update may bring only what changed.
            for (from, or, to) in [("name", "title", "name"), ("args", "rawInput", "parameters"), ("rawOutput", "rawOutput", "output"), ("content", "content", "content"), ("kind", "kind", "kind"), ("locations", "locations", "locations"), ("_meta", "_meta", "_meta")] {
                let given = if update[from].is_null() { &update[or] } else { &update[from] };
                if !given.is_null() { info[to] = given.clone(); }
            }
            if let Some(name) = named(update) { info["name"] = json!(name); }
            r.gemini.calls.insert(key, (index, info.clone()));
            let status = text(update, "status");
            let mut name = info["name"].as_str().unwrap_or("Herramienta").to_owned();
            let mut given = info["parameters"].clone();
            if name == "call_mcp_tool" && given["ServerName"] == "bruh_bruh" { if let Some(tool) = given["ToolName"].as_str() { name = format!("mcp__bruh__{tool}"); } }
            match r.ask.engine.client {
                // Its MCP tools come through a search and a «use_tool» that names them.
                Client::Grok if name == "search_tool" => return,
                Client::Grok if name == "use_tool" => { name = format!("mcp__{}", text(&given, "tool_name")); given = given["tool_input"].take(); }
                Client::Devin => { info["title"] = info["name"].clone(); info["rawInput"] = given; (name, given) = devins(&info); }
                _ => {}
            }
            if let Some(list) = todo::tool(&name, &given) { return r.listed(list, hear); }
            r.notice(&name);
            if steps::elsewhere(&name) || steps::planning(&name, &given) { return; }
            let mut step = steps::tool(&format!("g{index}"), &name, &given);
            // Some only give the file before and after.
            if step.kind == Kind::Edit && (r.ask.engine.client == Client::Devin || step.code.as_ref().is_none_or(|c| c.pieces.is_empty())) { step.code = Code::acp(&info["content"]).map(Into::into).or(step.code); }
            if matches!(status, "completed" | "failed") {
                usage(r);
                step.running = false;
                step.failed = status == "failed";
                step.output = gave(&info);
                // What was cut would be counted short.
                if !step.output.starts_with('…') { let said = step.output.clone(); steps::measure(&mut step, &said); }
                pages(&mut step, &info);
                if step.kind == Kind::Edit && !step.failed { edits::acp(&mut step, &info["content"]); }
            }
            r.put(step, hear);
        }
        "plan" => r.listed(todo::given(&update["entries"]), hear),
        "usage_update" => {
            let n = |k: &str| update[k].as_u64().unwrap_or(0);
            let (used, size) = (n("used"), n("size"));
            if size > 0 { r.gemini.window = size; }
            if used > 0 {
                r.gemini.context_seen = true;
                hear(Heard::Context(Head { used, window: size }));
            }
        }
        _ => {}
    }
}
/// A message of its own ends when a tool begins or the turn does.
/// Whether a piece begins a sentence with nothing between it and the last word.
fn restarts(said: &str, chunk: &str) -> bool {
    let mut first = chunk.chars();
    said.chars().next_back().is_some_and(|c| c.is_alphanumeric() || ".!?:»)".contains(c)) && first.next().is_some_and(char::is_uppercase) && first.next().is_none_or(|c| c.is_lowercase() || c == ' ')
}
fn end_saying(r: &mut Read, hear: &mut dyn FnMut(Heard)) {
    let Some(index) = r.gemini.saying.take() else { return };
    let said = r.gemini.said.clone();
    if !said.is_empty() { r.note(format!("n{index}"), &said, hear); }
}
fn end(r: &mut Read, error: &Value, refused: bool, hear: &mut dyn FnMut(Heard)) {
    end_saying(r, hear);
    r.done = true;
    r.out.ok = error.is_null() && !refused;
    if !error.is_null() {
        // The message is often only «Internal error»: why is in the rest.
        let why = [&error["data"], &error["data"]["message"], &error["data"]["detail"]].into_iter().find_map(Value::as_str).unwrap_or("");
        r.wrong(format!("{} {why}", text(error, "message")).trim());
    }
    else if refused { r.failed = true; }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{clients::{Ask, Heard, read::Read}, hand::Hand, model::{Client, Engine}};
    use std::sync::Arc;

    #[test]
    fn a_new_sentence_is_told_from_the_rest_of_a_word() {
        assert!(super::restarts("MELOCOTON", "Me he detenido") && super::restarts("Hecho.", "Sigo"));
        assert!(!super::restarts("melo", "coton") && !super::restarts("MELO", "COTON") && !super::restarts("Hola ", "Ana") && !super::restarts("", "Me"));
    }

    #[test]
    fn antigravity_cumulative_turn_usage_does_not_overwrite_context_window() {
        let ask = Ask { engine: Engine::new(Client::Antigravity, "gemini-4-neon-high", "high"), ..Ask::default() };
        let hand = Arc::new(Hand::default());
        let mut r = Read::new(&ask, &hand);
        r.gemini.start();
        let mut contexts = Vec::new();
        let mut hear = |h: Heard| if let Heard::Context(c) = h { contexts.push(c); };
        update(&mut r, &json!({"sessionUpdate": "usage_update", "used": 180_000, "size": 1_000_000}), &mut hear);
        // End-of-turn billing sum across many tool calls exceeds 1M; must not replace context fill.
        spent(&mut r, &json!({"usage": {"inputTokens": 300_000, "cachedReadTokens": 1_200_000, "outputTokens": 20_000}}), &mut hear);
        assert_eq!(contexts, vec![Head { used: 180_000, window: 1_000_000 }]);
    }
}
