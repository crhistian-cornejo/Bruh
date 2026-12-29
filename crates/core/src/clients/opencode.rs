//! OpenCode, through `run --format json`: it ends when the program does.
use super::{Heard, edits, read::Read, steps};
use crate::{model::{Head, Kind, id}, text, todo};
use serde_json::Value;

pub(super) fn read(r: &mut Read, event: &Value, hear: &mut dyn FnMut(Heard)) {
    let part = &event["part"];
    if let Some(session) = event["sessionID"].as_str() { r.main = session.into(); }
    r.rest = event["type"] == "step_finish";
    if let Some(model) = part["modelID"].as_str() { r.out.model = model.into(); }
    match text(event, "type") {
        "tool_use" => {
            // Its tools are called from a short script: `tools.bruh["mac_status"]({})`.
            let state = &part["state"];
            let code = state["input"]["code"].as_str().unwrap_or("");
            let inner: Vec<String> = code.split("tools.bruh").skip(1).filter_map(|rest| {
                let rest = rest.strip_prefix("[\"").or_else(|| rest.strip_prefix("['")).or_else(|| rest.strip_prefix('.'))?;
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                (!name.is_empty()).then(|| format!("mcp__bruh__{name}"))
            }).collect();
            // A script that calls something else is that tool; one that calls nothing only looks for what it has.
            let other = || code.split("tools.").skip(1).map(|rest| rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>()).find(|n| !n.is_empty());
            let name = inner.first().cloned().or_else(other).unwrap_or_else(|| part["tool"].as_str().unwrap_or("Herramienta").into());
            if inner.is_empty() { r.notice(&name) } else { inner.iter().for_each(|n| r.notice(n)) }
            if let Some(list) = todo::tool(&name, &state["input"]) { return r.listed(list, hear); }
            if steps::elsewhere(&name) { return; }
            let key = part["callID"].as_str().or(part["id"].as_str()).map(str::to_owned).unwrap_or_else(id);
            // A script only has its code: what it gave the tool is told apart, and so is what changed in each file.
            let inside = &state["metadata"]["metadata"];
            let input = inside["toolCalls"].as_array().into_iter().flatten().find(|c| c["tool"] == name.as_str()).map_or(&state["input"], |c| &c["input"]);
            let mut step = steps::tool(&key, &name, input);
            step.running = false;
            step.failed = state["status"] == "error";
            step.output = crate::process::tail(state["output"].as_str().or(state["error"].as_str()).unwrap_or(""), 8_000);
            if step.kind == Kind::Edit && !step.failed { edits::opencode(&mut step, &inside["files"]); }
            // From a script, what it looked for is among its words.
            if step.detail.is_empty() { step.detail = match step.tool.as_str() { "websearch" => given(code, "query"), "webfetch" => given(code, "url"), _ => String::new() }; }
            crate::webs::learn(&mut step, state["output"].as_str().unwrap_or(""));
            r.put(step, hear);
        }
        "text" => {
            let Some(said) = part["text"].as_str() else { return };
            if !r.out.text.is_empty() { r.out.text += "\n\n"; }
            r.out.text += said;
            r.note(part["id"].as_str().map(str::to_owned).unwrap_or_else(id), said, hear);
            r.draft(hear);
        }
        "step_finish" => {
            let count = &part["tokens"];
            let n = |v: &Value| v.as_u64().unwrap_or(0);
            let used = n(&count["input"]) + n(&count["cache"]["read"]) + n(&count["cache"]["write"]) + n(&count["output"]) + n(&count["reasoning"]);
            if used > 0 {
                hear(Heard::Again(n(&count["cache"]["read"])));
                hear(Heard::Context(Head { used, window: 0 }));
                hear(Heard::Makeup(crate::makeup::Makeup::read(crate::model::Client::Opencode, [n(&count["cache"]["read"]), n(&count["input"]) + n(&count["cache"]["write"]), n(&count["output"]), n(&count["reasoning"])])));
            }
            let model = if r.out.model.is_empty() { "opencode".into() } else { r.out.model.clone() };
            let sum = r.out.used.entry(model).or_default();
            *sum = [sum[0] + n(&count["input"]), sum[1] + n(&count["cache"]["read"]) + n(&count["cache"]["write"]), sum[2] + n(&count["output"]) + n(&count["reasoning"])];
        }
        "error" => r.wrong(event["error"]["data"]["message"].as_str().or(event["error"]["message"].as_str()).unwrap_or("")),
        _ => {}
    }
}
/// What a script gives a tool under a name: `{ query: 'pan' }`.
fn given(code: &str, name: &str) -> String {
    let Some(rest) = code.split_once(name).map(|r| r.1.trim_start_matches(['"', '\'']).trim_start()).and_then(|r| r.strip_prefix(':')) else { return String::new() };
    let mut all = rest.trim_start().chars();
    let Some(mark) = all.next().filter(|c| matches!(c, '"' | '\'' | '`')) else { return String::new() };
    all.take_while(|c| *c != mark).collect()
}
