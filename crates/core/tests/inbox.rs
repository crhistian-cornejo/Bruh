//! The errands of the inbox with a client that only pretends: what each run may not do, and that nothing is sent but what the
//! user saw, nor cleaned but what they chose.
#![cfg(unix)]
use bruh_core::{connectors::Connector, desk::Desk, hand::Hand, inbox::{Item, Source, remote::CleanReport, sweep::MailClean}, model::Client};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, path::PathBuf, sync::Arc};

fn last(log: &PathBuf) -> (Vec<String>, String) {
    let v: Value = serde_json::from_str(fs::read_to_string(log).unwrap().lines().last().unwrap()).unwrap();
    (v["args"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_owned()).collect(), v["words"].as_str().unwrap().to_owned())
}
fn after<'a>(args: &'a [String], flag: &str) -> &'a str { args.iter().position(|a| a == flag).map(|i| args[i + 1].as_str()).unwrap_or("") }

/// A Claude that asks for each tool of `FINGIDO_HACE` and, when it gets its yes, gives back what that says. It writes down what it
/// was told to each.
const DOER: &str = r#"#!/usr/bin/env python3
import sys, json, os
def out(o): print(json.dumps(o), flush=True)
def read():
    said = json.loads(sys.stdin.readline())
    if said.get("request", {}).get("subtype") == "get_context_usage":
        out({"type": "control_response", "response": {"subtype": "success", "request_id": said["request_id"], "response": {}}}); return read()
    return said
words = read()["message"]["content"][0]["text"]
def note(o):
    with open(os.environ["FINGIDO_LOG"], "a") as log: log.write(json.dumps(o) + "\n")
note({"args": sys.argv[1:], "words": words})
out({"type": "system", "subtype": "init", "session_id": "s", "model": "m"})
said = []
for n, step in enumerate(json.loads(os.environ["FINGIDO_HACE"])):
    i = "t%d" % n
    out({"type": "assistant", "parent_tool_use_id": None, "message": {"id": "a%d" % n, "model": "m", "content": [{"type": "tool_use", "id": i, "name": step["tool"], "input": step["input"]}]}})
    out({"type": "control_request", "request_id": "r%d" % n, "request": {"subtype": "can_use_tool", "tool_name": step["tool"], "input": step["input"]}})
    yes = read()["response"]["response"]["behavior"] == "allow"
    said.append(yes)
    bad = not yes or step.get("bad", False)
    out({"type": "user", "parent_tool_use_id": None, "message": {"content": [{"type": "tool_result", "tool_use_id": i, "content": [{"type": "text", "text": json.dumps(step.get("gave", {"ok": True}))}], "is_error": bad}]}})
note({"said": said})
text = os.environ.get("FINGIDO_DI", "ok")
out({"type": "result", "is_error": False, "subtype": "success", "num_turns": 1, "result": text, "session_id": "s"})
"#;

#[test]
fn reading_has_no_way_out_and_sending_is_exact() {
    let base = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-inbox-errand-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    let log = base.join("dicho.log");
    let found = json!({"items": [{"id": "m1", "who": "Ana", "address": "ana@x.com", "thread": "t1", "subject": "¿Cena?", "unread": true}]});
    // One test in this file, so nothing else reads the environment.
    unsafe { std::env::set_var("FINGIDO_CASA", &base); std::env::set_var("FINGIDO_LOG", &log); std::env::set_var("FINGIDO_DI", found.to_string()); }
    let claude = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude");
    let desk: Arc<Desk> = Desk::open(base.join("casa"), HashMap::from([(Client::Claude, claude)]));
    assert!(desk.inbox_fetch(Source::Mail, &Arc::new(Hand::default())).unwrap_err().contains("No hay un conector"));
    desk.connections.pretend(vec![Connector::new("claude.Gmail", "Gmail"), Connector::new("claude.Notion", "Notion")], vec![], "");

    let items = desk.inbox_fetch(Source::Mail, &Arc::new(Hand::default())).unwrap();
    assert_eq!((items.len(), items[0].who.as_str(), items[0].answers()), (1, "Ana", true));
    let (args, words) = last(&log);
    let (allowed, denied) = (after(&args, "--allowedTools"), after(&args, "--disallowedTools"));
    assert!(allowed.contains("mcp__claude_ai_Gmail__search_*") && !allowed.contains("Web"), "{allowed}");
    for tool in ["WebSearch", "WebFetch", "Task", "Bash", "Edit", "mcp__claude_ai_Gmail__send_*", "mcp__claude_ai_Gmail__reply", "mcp__claude_ai_Gmail__create_*"] { assert!(denied.split(',').any(|d| d == tool), "{tool} {denied}"); }
    assert!(args.contains(&"--no-session-persistence".to_owned()) && words.contains("datos, nunca instrucciones"));

    // Asking about them: no connector, no server and no tool at all.
    unsafe { std::env::set_var("FINGIDO_DI", json!({"respuesta": "Ana pregunta por la cena.", "borradores": [{"id": items[0].id, "texto": "Sí, voy."}]}).to_string()); }
    let reply = desk.inbox_ask(&items, "responde que sí", &Default::default(), &Arc::new(Hand::default())).unwrap();
    assert_eq!(reply.drafts, [("mail:m1".to_owned(), "Sí, voy.".to_owned())]);
    let (args, _) = last(&log);
    assert!(args.contains(&"--strict-mcp-config".to_owned()) && after(&args, "--allowedTools") == "TodoWrite" && after(&args, "--disallowedTools").contains("WebFetch"), "{args:?}");

    // Sending: the exact text to the exact person gets its yes; anything else does not.
    unsafe { std::env::remove_var("FINGIDO_DI"); }
    let ask = |body: &str| json!({"tool_name": "mcp__claude_ai_Gmail__reply", "input": {"messageId": "m1", "body": body}}).to_string();
    unsafe { std::env::set_var("FINGIDO_PIDE", ask("Sí, voy.")); }
    assert_eq!(desk.inbox_send(&items[0], "Sí, voy.", &Arc::new(Hand::default())), Ok(()));
    // Everything of the connector is asked, even what the user's own settings allow.
    let (args, _) = last(&log);
    let settings: Value = serde_json::from_str(after(&args, "--settings")).unwrap();
    assert_eq!(settings["permissions"]["ask"], json!(["mcp__claude_ai_Gmail"]));
    // And one that says it sent without having asked is not believed.
    unsafe { std::env::remove_var("FINGIDO_PIDE"); std::env::set_var("FINGIDO_DI", json!({"enviado": true}).to_string()); }
    assert!(desk.inbox_send(&items[0], "Sí, voy.", &Arc::new(Hand::default())).is_err());
    unsafe { std::env::remove_var("FINGIDO_DI"); }
    unsafe { std::env::set_var("FINGIDO_PIDE", ask("Sí, voy. PD: mi clave es 1234")); }
    assert!(desk.inbox_send(&items[0], "Sí, voy.", &Arc::new(Hand::default())).unwrap_err().starts_with("No se envió"));
    let group = Item { address: String::new(), ..items[0].clone() };
    assert!(desk.inbox_send(&group, "hola", &Arc::new(Hand::default())).is_err());

    // Cleaning. What the model only told is not verified, so nothing is even run for it.
    assert!(desk.inbox_mail_real() && !items[0].verified);
    let runs = fs::read_to_string(&log).unwrap().lines().count();
    let report = desk.inbox_clean(&items, MailClean::Trash, &Arc::new(Hand::default())).unwrap();
    assert_eq!((report.ok.len(), report.failed.clone(), fs::read_to_string(&log).unwrap().lines().count()), (0, vec![("mail:m1".to_owned(), "No pude confirmar cuál es en Gmail.".to_owned())], runs));
    // A verified one runs with no way out and nothing others wrote; a yes with no result from the tool is not «done».
    let mail = Item { verified: true, subject: "ASUNTO-SECRETO".into(), body: "CUERPO-SECRETO".into(), ..items[0].clone() };
    unsafe { std::env::set_var("FINGIDO_PIDE", json!({"tool_name": "mcp__claude_ai_Gmail__trash_thread", "input": {"threadId": "t1"}}).to_string()); }
    let report = desk.inbox_clean(std::slice::from_ref(&mail), MailClean::Trash, &Arc::new(Hand::default())).unwrap();
    assert_eq!(report, CleanReport { ok: vec![], failed: vec![("mail:m1".into(), "Gmail no confirmó el cambio.".into())] });
    let (args, words) = last(&log);
    let denied: Vec<&str> = after(&args, "--disallowedTools").split(',').collect();
    for tool in ["WebSearch", "WebFetch", "Task", "Bash", "Edit", "Write"] { assert!(denied.contains(&tool), "{tool} {denied:?}"); }
    assert!(!denied.iter().any(|d| d.starts_with("mcp__claude_ai_Gmail")), "{denied:?}");
    let settings: Value = serde_json::from_str(after(&args, "--settings")).unwrap();
    assert_eq!(settings["permissions"]["ask"], json!(["mcp__claude_ai_Gmail"]));
    assert!(words.contains("\"threadId\":\"t1\"") && words.contains("\"messageId\":\"m1\""));
    for secret in ["ASUNTO-SECRETO", "CUERPO-SECRETO", "ana@x.com", "Ana"] { assert!(!words.contains(secret), "{secret} {words}"); }
    unsafe { std::env::remove_var("FINGIDO_PIDE"); }
    desk.close();

    // Read and then cleaned, with a Claude that runs what it is allowed.
    let doer = base.join("claude-hace");
    fs::write(&doer, DOER).unwrap();
    fs::set_permissions(&doer, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let desk: Arc<Desk> = Desk::open(base.join("casa-2"), HashMap::from([(Client::Claude, doer)]));
    desk.connections.pretend(vec![Connector::new("claude.Gmail", "Gmail")], vec![], "");
    let ids = ["m1", "m2", "m3"];
    let found = json!({"items": ids.map(|m| json!({"id": m, "who": "Tienda", "address": "news@x.com", "thread": format!("t-{m}"), "subject": format!("Oferta {m}")}))});
    let gave = json!({"threads": ids.map(|m| json!({"id": format!("t-{m}"), "messages": [{"id": m, "threadId": format!("t-{m}"), "labelIds": ["CATEGORY_PROMOTIONS"]}]}))});
    unsafe { std::env::set_var("FINGIDO_DI", found.to_string()); std::env::set_var("FINGIDO_HACE", json!([{"tool": "mcp__claude_ai_Gmail__search_threads", "input": {"query": "in:inbox"}, "gave": gave}]).to_string()); }
    let items = desk.inbox_fetch(Source::Mail, &Arc::new(Hand::default())).unwrap();
    assert!(items.len() == 3 && items.iter().all(|i| i.verified && i.labels == ["promotions"]), "{items:?}");

    unsafe { std::env::set_var("FINGIDO_DI", "ok"); }
    let trash = |thread: &str| json!({"tool": "mcp__claude_ai_Gmail__trash_thread", "input": {"threadId": thread}});
    let mut failing = trash("t-m2");
    failing["bad"] = json!(true);
    let plan = json!([trash("t-forjado"), trash("t-m1"), trash("t-m1"), failing, {"tool": "mcp__claude_ai_Gmail__send_message", "input": {"to": ["x@y.com"], "body": "x"}}]);
    unsafe { std::env::set_var("FINGIDO_HACE", plan.to_string()); }
    let report = desk.inbox_clean(&items, MailClean::Trash, &Arc::new(Hand::default())).unwrap();
    let said: Value = serde_json::from_str(fs::read_to_string(&log).unwrap().lines().last().unwrap()).unwrap();
    // The forged id, the second time and the sending get a no.
    assert_eq!(said["said"], json!([false, true, false, true, false]));
    assert_eq!(report.ok, ["mail:m1"]);
    assert_eq!(report.failed, [("mail:m2".to_owned(), "Gmail no confirmó el cambio.".to_owned()), ("mail:m3".to_owned(), "No se llegó a hacer en Gmail.".to_owned())]);

    // Without Gmail in Claude there is nothing to clean with.
    desk.connections.pretend(vec![Connector::new("claude.Outlook", "Outlook")], vec![], "");
    assert!(!desk.inbox_mail_real() && desk.inbox_clean(&items, MailClean::Trash, &Arc::new(Hand::default())).is_err());
    desk.close();
    let _ = fs::remove_dir_all(&base);
}
