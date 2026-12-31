//! Codex, through `app-server`: a conversation of requests and notices.
use super::{Heard, asks, flags, read::Read, steps};
use crate::{change::{Code, Hands}, model::*, text, todo};
use serde_json::{Value, json};

pub(super) fn read(r: &mut Read, event: &Value, hear: &mut dyn FnMut(Heard)) {
    let params = &event["params"];
    if let (Some(method), true) = (event["method"].as_str(), !event["id"].is_null()) {
        return match asks::codex(event) {
            Some((item, how)) => {
                // A command is looked at as one of Claude's would be.
                let input = json!({"command": params["command"].as_str().unwrap_or("sudo")});
                let tool = (method == "item/commandExecution/requestApproval").then_some(("Bash", &input));
                r.asks(item, how, tool, hear)
            }
            None => { r.hand.write(&json!({"id": event["id"], "error": {"code": -32601, "message": "Interactive requests are unavailable"}})); }
        };
    }
    if let Some(method) = event["method"].as_str() { return notice(r, method, params, hear); }
    if let Some(error) = event["error"].as_object() {
        // A steered message rejected at the turn boundary defers so it continues seamlessly in the same thread if the turn completes.
        if let Some(id) = event["id"].as_str() {
            if !r.hand.defer(id) { r.hand.refuse(id); }
            return;
        }
        r.done = true;
        r.out.lost = event["id"] == 2 && r.ask.resume.is_some();
        return r.wrong(error.get("message").and_then(Value::as_str).unwrap_or(""));
    }
    match event["id"].as_u64() {
        Some(1) => open(r),
        Some(2) => turn(r, &event["result"]),
        // The answer to something the user added only says that it is queued: its item says when the model reads it.
        _ => {}
    }
}
/// The thread it goes on with, and how far it may go on its own.
fn open(r: &mut Read) {
    r.hand.write(&json!({"method": "initialized", "params": {}}));
    let ask = r.ask;
    let full = ask.access == Access::Full;
    let sandbox = if full { "danger-full-access" } else if ask.writable { "workspace-write" } else { "read-only" };
    // Without permission to edit, only Bruh's chat asks, and not while it only looks or plans.
    let approval = if full || ask.access.looks() { "never" } else if ask.writable && ask.access == Access::Ask { "untrusted" } else { "on-request" };
    let mut open = json!({"cwd": ask.folder, "sandbox": sandbox, "approvalPolicy": approval});
    if !ask.engine.model.is_empty() { open["model"] = json!(ask.engine.model); }
    // It tells a patch while it writes it. Asked for here and not when it is started, one that does not know it goes on without it.
    if ask.writable { open["config"] = json!({"features.apply_patch_streaming_events": true, "suppress_unstable_features_warning": true}); }
    if !ask.rules.is_empty() { open["developerInstructions"] = json!(ask.rules); }
    if (ask.fast || flags::chosen(ask).is_some()) && ask.resume.is_none() { open["ephemeral"] = json!(true); }
    let method = if let Some(id) = &ask.resume { open["threadId"] = json!(id); open["excludeTurns"] = json!(true); if ask.fork { "thread/fork" } else { "thread/resume" } } else { "thread/start" };
    r.hand.write(&json!({"id": 2, "method": method, "params": open}));
}
fn turn(r: &mut Read, result: &Value) {
    r.main = text(&result["thread"], "id").into();
    r.out.model = result["model"].as_str().or(result["thread"]["model"].as_str()).unwrap_or("").into();
    r.out.session = Some(r.main.clone());
    r.hand.steer.lock().unwrap().thread = r.main.clone();
    // As it opens again it repeats its last count, and that is all that was wanted.
    if r.ask.peek { return; }
    if r.ask.compact { r.hand.write(&json!({"id": 3, "method": "thread/compact/start", "params": {"threadId": r.main}})); return; }
    let mut turn = json!({"threadId": r.main, "input": flags::seen(r.ask), "summary": "auto"});
    if !r.ask.engine.effort.is_empty() { turn["effort"] = json!(r.ask.engine.effort); }
    r.hand.write(&json!({"id": 3, "method": "turn/start", "params": turn}));
}
/// The files of a patch, each one a step. While it is written (`done` is none) it comes whole each time, with its files in the order of
/// their names: each keeps the place it had when it was first seen.
fn patched(r: &mut Read, item: &Value, done: Option<bool>, hear: &mut dyn FnMut(Heard)) {
    let name = text(item, "id");
    if r.patch.0 != name { r.patch = (name.into(), vec![]); }
    let same = |a: &str, b: &str| std::path::Path::new(a).ends_with(b) || std::path::Path::new(b).ends_with(a);
    let mut all: Vec<(usize, Step)> = steps::changed(item, done == Some(true)).into_iter().map(|step| {
        let n = r.patch.1.iter().position(|p| same(p, &step.detail)).unwrap_or_else(|| { r.patch.1.push(step.detail.clone()); r.patch.1.len() - 1 });
        (n, step)
    }).collect();
    all.sort_by_key(|s| s.0);
    let last = r.patch.1.len().saturating_sub(1);
    for (n, mut step) in all {
        step.id = if n == 0 { name.into() } else { format!("{name}/{n}") };
        let was = r.places.get(&step.id).and_then(|&i| r.steps[i].code.clone());
        if done.is_none() {
            // Of the last place only its beginning is known. Before it says any, it is known at least in what file.
            let mut code = step.code.as_deref().cloned().unwrap_or(Code { path: step.detail.clone(), ..Code::default() }).within(&r.ask.folder);
            code.over = n < last;
            if let Some(p) = code.pieces.last_mut().filter(|_| !code.over && code.hands == Hands::Edits) { p.known = false; }
            if was.as_deref() == Some(&code) { continue; }
            step.code = Some(code.into());
        } else if let Some(mut code) = was.filter(|c| c.changes() && !c.pieces.is_empty()).map(|c| c.as_ref().clone()) {
            // It is told once more in another way: what was seen being written is already that.
            code.over = true;
            for p in &mut code.pieces { p.known = true; }
            step.code = Some(code.into());
        }
        r.put(step, hear);
    }
}
fn notice(r: &mut Read, method: &str, params: &Value, hear: &mut dyn FnMut(Heard)) {
    if method == "account/rateLimits/updated" {
        let limits = &params["rateLimits"];
        let mut windows = vec![];
        for w in [&limits["primary"], &limits["secondary"]] {
            let Some(part) = w["usedPercent"].as_f64() else { continue };
            let name = match w["windowDurationMins"].as_u64().unwrap_or(0) { 0 => "Plan".into(), m if m <= 24 * 60 => format!("{} horas", m.div_ceil(60)), m => if m >= 7 * 24 * 60 { "Semana".into() } else { format!("{} días", m / 1440) } };
            windows.push((name, part / 100.0, w["resetsAt"].as_f64().unwrap_or(0.0)));
        }
        if !windows.is_empty() { let plan = Plan { windows }; r.plan = Some(plan.clone()); hear(Heard::Plan(plan)); }
        return;
    }
    if r.main.is_empty() || text(params, "threadId") != r.main { return; }
    if method == "turn/completed" || method.starts_with("item/") { r.answers(); }
    match method {
        // It says which try it is only in its words: «Reconnecting... 2/5».
        "error" if params["willRetry"] == true => {
            let said = text(&params["error"], "message").split_whitespace().find_map(|w| { let (n, of) = w.trim_matches(|c: char| !c.is_ascii_digit()).split_once('/')?; Some((n.parse().ok()?, of.parse().ok()?)) });
            let (n, of) = said.unwrap_or_default();
            r.retries(n, of);
        }
        "turn/started" => { r.hand.steer.lock().unwrap().turn = text(&params["turn"], "id").into(); r.hand.ready(); }
        "thread/tokenUsage/updated" => {
            let used = &params["tokenUsage"];
            hear(Heard::Again(used["last"]["cachedInputTokens"].as_u64().unwrap_or(0)));
            hear(Heard::Context(Head { used: used["last"]["totalTokens"].as_u64().unwrap_or(0), window: used["modelContextWindow"].as_u64().unwrap_or(0) }));
            let of = |k: &str| used["last"][k].as_u64().unwrap_or(0);
            let (cached, thinking) = (of("cachedInputTokens"), of("reasoningOutputTokens"));
            hear(Heard::Makeup(crate::makeup::Makeup::read(Client::Codex, [cached, of("inputTokens").saturating_sub(cached), of("outputTokens").saturating_sub(thinking), thinking])));
            if r.ask.peek { (r.done, r.out.ok) = (true, true); return; }
            // Resuming repeats the last count of the conversation, which belongs to another turn.
            let turn = r.hand.steer.lock().unwrap().turn.clone();
            if !turn.is_empty() && text(params, "turnId") == turn {
                let n = |k: &str| used["last"][k].as_u64().unwrap_or(0);
                let (model, cached) = (if r.out.model.is_empty() { "ChatGPT".into() } else { r.out.model.clone() }, n("cachedInputTokens"));
                let sum = r.out.used.entry(model).or_default();
                *sum = [sum[0] + n("inputTokens").saturating_sub(cached), sum[1] + cached, sum[2] + n("outputTokens")];
            }
        }
        "turn/plan/updated" => r.listed(todo::codex(&params["plan"]), hear),
        "item/agentMessage/delta" => {
            if r.current != text(params, "itemId") { r.current = text(params, "itemId").into(); if !r.out.text.is_empty() { r.out.text += "\n\n"; } r.said.clear(); }
            r.out.text += text(params, "delta");
            r.said += text(params, "delta");
            r.draft(hear);
        }
        "thread/compacted" => {
            // The older of its two ways to say it. With both, it is one.
            if r.out.compacted { hear(Heard::Compacting(false)); } else { r.compacted(0, 0, hear); }
        }
        "item/fileChange/patchUpdated" => patched(r, &json!({"id": params["itemId"], "changes": params["changes"]}), None, hear),
        "item/started" | "item/completed" => {
            let (item, done) = (&params["item"], method == "item/completed");
            // Its answer goes on to something else: a patch that never ran was left half written.
            if !done && matches!(text(item, "type"), "agentMessage" | "reasoning") {
                let name = std::mem::take(&mut r.patch).0;
                let left: Vec<Step> = r.steps.iter().filter(|s| s.running && !name.is_empty() && s.id.split('/').next() == Some(&name)).cloned().collect();
                for step in left { r.put(Step { running: false, failed: true, ..step }, hear); }
            }
            if text(item, "type") == "contextCompaction" {
                if done { r.compacted(0, 0, hear); } else { hear(Heard::Compacting(true)); }
                return;
            }
            if text(item, "type") == "userMessage" {
                let words = || item["content"].as_array().into_iter().flatten().find_map(|c| c["text"].as_str()).unwrap_or("");
                let one = match item["clientId"].as_str() { Some(id) => r.hand.took(id), None => r.hand.took_words(words()) };
                return r.took(one, hear);
            }
            if text(item, "type") == "mcpToolCall" {
                if text(item, "server") == "bruh" { r.notice(&format!("mcp__bruh__{}", text(item, "tool"))) } else { (r.foreign, r.touched) = (true, true); r.hand.read_others(); if done { r.gave(item["arguments"].clone(), &item["result"]); } }
            }
            if text(item, "type") == "agentMessage" {
                // Cut by what the user added, its beginning was already told: only what it said since then is new.
                let cut = !r.cut.is_empty() && r.cut == text(item, "id");
                let whole = if cut { r.said.trim().to_owned() } else { text(item, "text").to_owned() };
                if done && !(cut && whole.is_empty()) {
                    // The whole message replaces its pieces. The last one is the answer.
                    r.delivered = 0;
                    r.out.text = whole.clone();
                    r.note(text(item, "id").into(), &whole, hear);
                }
            } else if text(item, "type") == "fileChange" { patched(r, item, Some(done), hear); }
            else if let Some(step) = steps::codex(item, done) { r.put(step, hear); }
        }
        "turn/completed" => {
            let turn = &params["turn"];
            let ok = text(turn, "status") == "completed";
            // If a steer raced with completion (or was deferred by a late RPC), continue immediately in the same thread.
            if ok && !r.ask.compact && !r.hand.stopped() && !r.hand.over() {
                let added = r.hand.drain_followup();
                if !added.is_empty() {
                    let words: Vec<String> = added.iter().map(|w| w.words(true)).collect();
                    let mut input = vec![json!({"type": "text", "text": words.join("\n\n")})];
                    for one in &added {
                        input.extend(super::pictures(&one.files).map(|f| json!({"type": "localImage", "path": f})));
                    }
                    let req = {
                        let mut s = r.hand.steer.lock().unwrap();
                        s.open = false;
                        s.turn.clear();
                        s.count += 1;
                        s.count
                    };
                    let mut next = json!({"threadId": r.main, "input": input, "summary": "auto"});
                    if !r.ask.engine.effort.is_empty() { next["effort"] = json!(r.ask.engine.effort); }
                    r.hand.write(&json!({"id": req, "method": "turn/start", "params": next}));
                    r.took(added, hear);
                    return;
                }
            }
            r.hand.over();
            r.done = true;
            r.out.ok = ok;
            if r.ask.compact { r.out.text.clear(); }
            if !ok {
                let error = &turn["error"];
                let usage = error["codexErrorInfo"] == "usageLimitExceeded";
                if usage { r.until = r.plan.as_ref().and_then(|p| p.windows.iter().filter(|w| w.1 >= 1.0).map(|w| w.2).reduce(f64::max)); }
                r.wrong(&if usage { format!("{} usage limit", text(error, "message")) } else { text(error, "message").into() });
            }
        }
        _ => {}
    }
}
