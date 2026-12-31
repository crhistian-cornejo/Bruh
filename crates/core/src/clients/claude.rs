//! Claude Code, through its stream of events.
use super::{Heard, asks, edits, read::Read, steps};
use crate::{compact::SumUp, makeup::Makeup, model::*, pictures, process, text, todo, webs::{self, Web}};
use serde_json::{Value, json};

/// What fills its head costs nothing to ask and comes in half a second. It is asked as it starts, before its first word, and the end
/// never waits for it. One at a time.
const USAGE: &str = "bruh-usage";
pub(super) fn usage(r: &mut Read) {
    if !(r.ask.keep || r.ask.compact || r.ask.peek) || std::mem::replace(&mut r.asking, true) { return; }
    r.hand.write(&json!({"type": "control_request", "request_id": USAGE, "request": {"subtype": "get_context_usage"}}));
}

/// Another way of asking for permission, in the same program.
pub(super) fn turn_mode(r: &mut Read, mode: &str) { r.hand.write(&json!({"type": "control_request", "request_id": "bruh-mode", "request": {"subtype": "set_permission_mode", "mode": mode}})); }

pub(super) fn read(r: &mut Read, event: &Value, hear: &mut dyn FnMut(Heard)) {
    if matches!(text(event, "type"), "stream_event" | "assistant" | "result") { r.answers(); }
    match text(event, "type") {
        "control_request" => {
            let (id, request) = (text(event, "request_id"), &event["request"]);
            if text(request, "subtype") != "can_use_tool" { return r.control(id, "No disponible"); }
            // The plan goes to the user, who decides without hurry: it is not told yes or no, only to stop here.
            if text(request, "tool_name") == "ExitPlanMode" {
                let plan = text(&request["input"], "plan").trim();
                r.out.proposal = plan.into();
                let why = if plan.is_empty() { "El plan llegó vacío. Escríbelo entero y entrégalo otra vez." } else { "Bruh ya le enseñó el plan al usuario, que decidirá con calma. Termina aquí el turno, sin escribir nada más." };
                r.hand.write(&json!({"type": "control_response", "response": {"subtype": "success", "request_id": id, "response": {"behavior": "deny", "message": why}}}));
                return;
            }
            let Some(item) = asks::claude(id, request) else { return r.control(id, "No disponible") };
            r.asks(item, json!({"kind": "claude", "id": id, "input": request["input"]}), Some((text(request, "tool_name"), &request["input"])), hear);
        }
        "control_response" if event["response"]["request_id"] == USAGE => {
            r.asking = false;
            // Bruh's tools take a moment to come in, and without them they would be counted as messages.
            let bruh = event["response"]["response"]["mcpTools"].as_array().into_iter().flatten().any(|t| t["serverName"] == "bruh");
            if r.ask.peek && r.ask.door.is_some() && !bruh && r.peeks < 20 && !r.hand.stopped() {
                r.peeks += 1;
                std::thread::sleep(std::time::Duration::from_millis(250));
                return usage(r);
            }
            // Until its first answer it gives the limit of the model, and then the one it goes by, which can be less than half.
            r.unsure = event["response"]["response"]["autocompactSource"] == "model-default";
            if let Some(all) = Makeup::claude(&event["response"]["response"], r.ask.sums == SumUp::Auto && !(r.ask.peek && r.unsure)) { r.fixed = all.fixed(); hear(Heard::Makeup(all)); }
            if r.ask.peek { (r.done, r.out.ok) = (true, true); }
        }
        "control_cancel_request" => { let id = text(event, "request_id"); r.hand.withdraw(id); hear(Heard::Withdrawn(id.into())); }
        "rate_limit_event" => {
            let info = &event["rate_limit_info"];
            let windows = info["unifiedWindows"].as_object().into_iter().flatten().map(|(k, w)| (match k.as_str() { "five_hour" => "5 horas", "seven_day" => "Semana", k => k }.to_owned(), w["utilization"].as_f64().unwrap_or(0.0), w["resetsAt"].as_f64().unwrap_or(0.0))).collect();
            if text(info, "status") == "rejected" { r.until = info["resetsAt"].as_f64(); }
            hear(Heard::Plan(Plan { windows }));
        }
        // It says each message again when the model reads it, not when it arrives.
        "user" if event["isReplay"] == true => { let one = r.hand.took(text(event, "uuid")); r.took(one, hear); }
        "system" => {
            if text(event, "subtype") == "api_retry" { r.retries(event["attempt"].as_u64().unwrap_or(0), event["max_retries"].as_u64().unwrap_or(0)); }
            if text(event, "subtype") == "init" { r.main = text(event, "model").into(); r.out.session = event["session_id"].as_str().map(Into::into); usage(r); }
            if text(event, "subtype") == "status" {
                let status = text(event, "status");
                if status == "compacting" { hear(Heard::Compacting(true)); }
                else if status.is_empty() { hear(Heard::Compacting(false)); }
            }
            if text(event, "subtype") == "compact_boundary" {
                let meta = &event["compact_metadata"];
                let n = |a: &str, b: &str| meta[a].as_u64().or_else(|| meta[b].as_u64()).filter(|&u| u > 0);
                let after = n("post_tokens", "postTokens");
                r.compacted(n("pre_tokens", "preTokens").unwrap_or(0), after.map_or(0, |u| u + r.fixed), hear);
                if let Some(used) = after {
                    // It only counts what was said, and its orders and tools are still there.
                    hear(Heard::Context(Head { used: used + r.fixed, window: 0 }));
                }
            }
        }
        // What its own helpers do is summed up by the tool that started them.
        _ if event["parent_tool_use_id"].is_string() => {}
        "stream_event" => {
            let chunk = &event["event"];
            // It comes as each request begins, which is when its cache starts to count.
            if text(chunk, "type") == "message_start" {
                let kept = &chunk["message"]["usage"]["cache_creation"];
                let n = |k: &str| kept[k].as_u64().unwrap_or(0);
                let (hour, short) = (n("ephemeral_1h_input_tokens") > 0, n("ephemeral_5m_input_tokens") > 0);
                if hour || short { hear(Heard::Cached(hour)); }
            }
            match text(chunk, "type") {
                "message_start" => { r.written(false, hear); r.sketched(hear); if std::mem::take(&mut r.unsure) { usage(r); } }
                "content_block_start" => match text(&chunk["content_block"], "type") {
                    "text" => r.block = true,
                    "thinking" | "redacted_thinking" => r.thinks(hear),
                    "tool_use" => { let name = text(&chunk["content_block"], "name"); r.notice(name); r.writes(text(&chunk["content_block"], "id"), name); }
                    _ => {}
                },
                "content_block_delta" if text(&chunk["delta"], "type") == "thinking_delta" => r.thinking(text(&chunk["delta"], "thinking"), hear),
                "content_block_delta" if text(&chunk["delta"], "type") == "input_json_delta" => r.writing(text(&chunk["delta"], "partial_json"), hear),
                "content_block_stop" => r.thought_over(hear),
                // What it says after handing in the plan is only a goodbye.
                "content_block_delta" if text(&chunk["delta"], "type") == "text_delta" && r.out.proposal.is_empty() => {
                    if std::mem::take(&mut r.block) && !r.out.text.is_empty() { r.out.text += "\n\n"; }
                    r.out.text += text(&chunk["delta"], "text");
                    r.draft(hear);
                }
                _ => {}
            }
        }
        "assistant" | "user" => {
            let message = &event["message"];
            if let Some(model) = message["model"].as_str().filter(|m| *m != "<synthetic>") { r.out.model = model.into(); }
            if text(event, "type") == "assistant" && message["model"] != "<synthetic>" {
                let n = |k: &str| message["usage"][k].as_u64().unwrap_or(0);
                let used = n("input_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens") + n("output_tokens");
                if used > 0 { hear(Heard::Again(n("cache_read_input_tokens"))); hear(Heard::Context(Head { used, window: 0 })); }
                // With a tool the work goes on, so there is time to hear it.
                if message["content"].as_array().into_iter().flatten().any(|b| b["type"] == "tool_use") { usage(r); }
            }
            for (i, block) in message["content"].as_array().into_iter().flatten().enumerate() {
                match text(block, "type") {
                    "thinking" if !text(block, "thinking").trim().is_empty() => {
                        // The one that was heard as it came is this one, now whole.
                        let id = match std::mem::take(&mut r.thinker) { known if known.is_empty() => format!("{}t{i}", text(message, "id")), known => { r.thought = None; known } };
                        r.put(Step { id, kind: Kind::Thinking, title: "Pensó".into(), detail: text(block, "thinking").into(), ..Step::default() }, hear);
                    }
                    "text" if text(event, "type") == "assistant" && r.out.proposal.is_empty() => {
                        // With no model behind, it is the client telling why it could not: nobody had begun to answer.
                        r.did |= message["model"] != "<synthetic>";
                        r.note(id(), text(block, "text"), hear);
                    }
                    "tool_use" => {
                        let name = text(block, "name");
                        if r.coming.as_ref().is_some_and(|c| c.id == text(block, "id")) { r.written(true, hear); }
                        if r.sketch.as_ref().is_some_and(|c| c.sketch.id == text(block, "id")) { r.sketched(hear); }
                        if r.ask.raw.is_some() { r.asked.insert(text(block, "id").into(), block["input"].clone()); }
                        r.notice(name);
                        if let Some(list) = todo::tool(name, &block["input"]) { r.listed(list, hear); }
                        else if !steps::elsewhere(name) && !steps::planning(name, &block["input"]) {
                            let mut step = steps::tool(text(block, "id"), name, &block["input"]);
                            // The page it opens is known from the start, so its icon is there while it reads.
                            // Only where it may open it without asking: one that will be refused is never looked at.
                            if name == "WebFetch" && !step.detail.is_empty() && r.ask.apps.as_ref().is_none_or(|a| a.allowed().contains("WebFetch")) { step.webs = vec![Web::new("", &step.detail)]; }
                            r.put(step, hear);
                        }
                    }
                    "tool_result" => {
                        let Some(&i) = r.places.get(text(block, "tool_use_id")) else { continue };
                        let mut step = r.steps[i].clone();
                        let said = block["content"].as_str().map(str::to_owned).unwrap_or_else(|| block["content"].as_array().into_iter().flatten().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n"));
                        (step.running, step.failed, step.output) = (false, block["is_error"] == true, process::tail(&said, 8_000));
                        // From all it said: what is kept of a long answer is its end, and the pages come first.
                        webs::learn(&mut step, &said);
                        steps::measure(&mut step, &said);
                        if step.kind == Kind::Edit && !step.failed { edits::claude(&mut step, &event["tool_use_result"]); }
                        // What is read through a connector is private, and leaves nothing on disk.
                        if super::flags::chosen(r.ask).is_none() { step.pictures = pictures::keep(&r.ask.home, &block["content"]); }
                        r.put(step, hear);
                        if block["is_error"] != true { let asked = r.asked.remove(text(block, "tool_use_id")).unwrap_or_default(); r.gave(asked, &block["content"]); }
                    }
                    _ => {}
                }
            }
        }
        "result" => {
            let failed = event["is_error"] == true;
            // The names do not always agree: one carries the date and the other does not. The helpers it uses have their own entry.
            let (model, usage) = (r.out.model.split('[').next().unwrap_or("").to_owned(), event["modelUsage"].as_object());
            let all = || usage.into_iter().flatten().filter_map(|(k, u)| Some((k.split('[').next().unwrap_or(k), u["contextWindow"].as_u64()?)));
            let window = all().filter(|(k, _)| model.is_empty() || model.starts_with(k) || k.starts_with(&model)).map(|(_, w)| w).max().or_else(|| all().map(|(_, w)| w).min()).unwrap_or(0);
            if window > 0 { hear(Heard::Context(Head { used: 0, window })); }
            // Something the user added is still on its way: the answer goes on with it.
            let more = !failed && !r.hand.over();
            // Each result counts from the one before, when it says so; if not, the last one has the whole.
            for (name, u) in event["model_usage_since_last_result"].as_object().or(usage.filter(|_| !more)).into_iter().flatten() {
                let n = |k: &str| u[k].as_u64().unwrap_or(0);
                let sum = r.out.used.entry(name.split('[').next().unwrap_or(name).into()).or_default();
                *sum = [sum[0] + n("inputTokens"), sum[1] + n("cacheReadInputTokens") + n("cacheCreationInputTokens"), sum[2] + n("outputTokens")];
            }
            if more { return; }
            r.done = true;
            r.out.ok = !failed;
            r.out.session = event["session_id"].as_str().map(Into::into);
            r.out.lost = failed && r.ask.resume.is_some() && event["num_turns"] == 0 && text(event, "subtype") == "error_during_execution";
            let last = text(event, "result");
            if r.ask.compact { r.out.text = if failed { last.into() } else { String::new() }; }
            else if !last.is_empty() && r.out.proposal.is_empty() { r.out.text = last.into(); }
            if failed {
                let why = if last.is_empty() { event["errors"][0].as_str().unwrap_or("") } else { last };
                r.wrong(why);
            }
        }
        _ => {}
    }
}
