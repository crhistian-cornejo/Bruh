//! Each client with a program that only pretends to be it: how it is started, what is read and what is told when it fails.
#![cfg(unix)]
use bruh_core::{clients::{self, Ask, End, Heard}, hand::{Extra, Hand}, model::*};
use serde_json::Value;
use std::{path::PathBuf, sync::{Arc, Mutex}, time::Duration};

struct Run { end: End, drafts: Vec<String>, steps: Vec<Step>, asks: Vec<Approval>, context: Vec<Head>, makeup: Option<bruh_core::makeup::Makeup>, took: Vec<String>, log: Vec<Value> }

fn folder(name: &str) -> PathBuf { let f = std::env::temp_dir().join(format!("bruh-clientes-{}-{name}", std::process::id())); std::fs::create_dir_all(&f).unwrap(); f }
fn program(client: Client) -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos").join(client.program()) }
/// One environment for every test, so the log is told apart by its folder.
fn alone() -> std::sync::MutexGuard<'static, ()> { static ONE: Mutex<()> = Mutex::new(()); ONE.lock().unwrap_or_else(|e| e.into_inner()) }
fn run(name: &str, client: Client, model: &str, effort: &str, access: Access, words: &str, more: Option<&str>, say: Answer) -> Run {
    static LOG: std::sync::Once = std::sync::Once::new();
    let log = std::env::temp_dir().join(format!("bruh-clientes-{}.log", std::process::id()));
    LOG.call_once(|| unsafe { let _ = std::fs::remove_file(&log); std::env::set_var("FINGIDO_LOG", &log); std::env::set_var("XAI_API_KEY", "no-debe-llegar"); });
    let _one = alone();
    let _ = std::fs::remove_file(&log);
    let ask = Ask { engine: Engine::new(client, model, effort), prompt: words.into(), folder: folder(name), access, writable: !access.looks(), program: Some(program(client)), keep: name.ends_with("cabeza"), sums: if name.ends_with("cabeza") { bruh_core::compact::SumUp::At(60) } else { Default::default() }, window: 200_000, ..Ask::default() };
    let hand = Arc::new(Hand::default());
    let mut run = Run { end: End::default(), drafts: vec![], steps: vec![], asks: vec![], context: vec![], makeup: None, took: vec![], log: vec![] };
    let end = {
        let (hand_in, mut added) = (hand.clone(), false);
        clients::run(&ask, &hand, &mut |heard| match heard {
            Heard::Draft(d) => {
                if let Some(more) = more.filter(|_| !added && d.contains("Miro")) { added = true; assert!(hand_in.add(Extra { id: "m-1".into(), ..Extra::new(more, vec![]) })); }
                run.drafts.push(d);
            }
            Heard::Step(s) => run.steps.push(s),
            Heard::Asks(a) => { let id = a.id.clone(); run.asks.push(a); let (hand, say) = (hand_in.clone(), say.clone()); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(30)); hand.answer(&id, &say) }); }
            Heard::Context(c) => run.context.push(c),
            Heard::Makeup(m) => run.makeup = Some(m),
            Heard::Took(id) => run.took.push(id),
            _ => {}
        })
    };
    run.end = end;
    // What was added is told once as read, and only then.
    assert_eq!(run.took.len(), usize::from(more.is_some()), "{name} {:?}", run.took);
    run.log = std::fs::read_to_string(&log).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    run
}
fn said<'a>(run: &'a Run, key: &str) -> &'a Value { run.log.iter().find_map(|l| l.get(key)).unwrap_or(&Value::Null) }
fn args(run: &Run) -> Vec<String> { said(run, "args").as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_owned()).collect() }

#[test]
fn codex_asks_answers_and_takes_more() {
    let r = run("codex", Client::Codex, "gpt-6.2-sol", "high", Access::Ask, "ejecuta cargo build", None, Answer::Allow);
    assert_eq!((r.end.ok, r.end.text.as_str(), r.end.session.as_deref(), r.end.model.as_str()), (true, "permiso: accept", Some("t1"), "gpt-6.2-sol"));
    assert_eq!((r.asks.len(), r.asks[0].title.as_str(), r.asks[0].detail.as_str()), (1, "¿Ejecuto este comando fuera de la zona segura?", "cargo build"));
    let open = said(&r, "params");
    assert_eq!((open["sandbox"].as_str(), open["approvalPolicy"].as_str()), (Some("workspace-write"), Some("untrusted")));
    assert_eq!(said(&r, "effort"), "high");
    // What reaches Bruh wants to leave the sandbox: automatic asks it too, dangerous or not. Full access runs everything.
    let r = run("codex-auto", Client::Codex, "", "", Access::Auto, "ejecuta cargo build", None, Answer::Deny);
    assert_eq!((r.end.text.as_str(), r.asks.len(), said(&r, "params")["approvalPolicy"].as_str()), ("permiso: decline", 1, Some("on-request")));
    assert!(!r.asks[0].delicate);
    let r = run("codex-rm", Client::Codex, "", "", Access::Auto, "ejecuta rm -rf build", None, Answer::Deny);
    assert_eq!((r.end.text.as_str(), r.asks.len(), r.asks[0].delicate), ("permiso: decline", 1, true));
    let r = run("codex-todo", Client::Codex, "", "", Access::Full, "ejecuta rm -rf build", None, Answer::Deny);
    assert_eq!((r.end.text.as_str(), r.asks.len(), said(&r, "params")["sandbox"].as_str()), ("permiso: accept", 0, Some("danger-full-access")));
    let r = run("codex-plan", Client::Codex, "", "", Access::Plan, "ejecuta cargo build", None, Answer::Allow);
    assert_eq!((r.end.text.as_str(), r.asks.len(), said(&r, "params")["sandbox"].as_str()), ("permiso: decline", 0, Some("read-only")));
    let r = run("codex-mas", Client::Codex, "", "", Access::Auto, "espera", Some("en rojo"), Answer::Allow);
    assert!(r.end.ok && r.end.text.ends_with("vi: en rojo") && r.end.missed.is_empty(), "{:?}", r.end);
    let r = run("codex-tarde", Client::Codex, "", "", Access::Auto, "tarde", Some("en violeta"), Answer::Allow);
    assert!(r.end.ok && r.end.text.ends_with("y luego vi: en violeta") && r.end.missed.is_empty(), "{:?}", r.end);
    let r = run("codex-cuota", Client::Codex, "", "", Access::Auto, "cuota", None, Answer::Allow);
    assert_eq!((r.end.ok, r.end.quota), (false, Some(Some(100.0))));
    assert!(r.end.text.starts_with("ChatGPT agotó su cuota. Se renueva el "), "{}", r.end.text);
}
#[test]
fn grok_messages_tools_and_failures() {
    let r = run("grok", Client::Grok, "grok-4.7", "high", Access::Auto, "mira", None, Answer::Allow);
    assert_eq!((r.end.ok, r.end.text.as_str(), r.end.session.as_deref(), r.end.model.as_str()), (true, "Voy a mirar.\n\nYa está.", Some("g-1"), "grok-4.7"));
    assert_eq!(r.end.steps.iter().map(|s| (s.title.as_str(), s.failed, s.running)).collect::<Vec<_>>(), [("Nota", false, false), ("Leyó uno.txt", false, false), ("Ejecutó un comando", true, false), ("Nota", false, false)], "what he says between is kept");
    assert_eq!(r.end.steps[1].output, "una línea");
    assert_eq!((said(&r, "claude").as_str(), said(&r, "key").is_null()), (Some("false"), true), "no keys reach it");
    assert!(args(&r).join(" ").contains("--permission-mode dontAsk") && args(&r).join(" ").contains("--deny Bash(rm)"));
    // What it may not do is refused with a word, or it would end the whole turn.
    assert!(said(&r, "answer")["outcome"]["optionId"] == "no" && said(&r, "answer")["_meta"]["followup_message"].is_string());
    assert_eq!((r.context.last().unwrap().used, r.context.last().unwrap().window, r.end.used["grok-4.7"]), (900, 256_000, [300, 700, 20]));
    let r = run("grok-todo", Client::Grok, "", "", Access::Full, "mira", None, Answer::Allow);
    assert!(said(&r, "answer")["outcome"]["optionId"] == "si" && args(&r).join(" ").contains("--permission-mode bypassPermissions"));
    // More words go in while it works; if it ended just before, they are another prompt.
    let r = run("grok-mas", Client::Grok, "", "", Access::Auto, "espera", Some("en rojo"), Answer::Allow);
    assert!(r.end.ok && r.end.text.ends_with("vi: en rojo") && r.end.missed.is_empty() && said(&r, "added") == "_x.ai/interject", "{:?}", r.end);
    let r = run("grok-tarde", Client::Grok, "", "", Access::Auto, "tarde", Some("en azul"), Answer::Allow);
    assert!(r.end.ok && r.end.text.ends_with("Ya está.") && r.end.missed.is_empty(), "{:?}", r.end);
    let r = run("grok-mal", Client::Grok, "", "", Access::Auto, "falla", None, Answer::Allow);
    assert_eq!((r.end.ok, r.end.signed_out, r.end.text.as_str()), (false, true, "Grok no tiene una sesión iniciada. Revísala en Ajustes → Cuentas."));
}
#[test]
fn what_fills_the_head_of_each_one() {
    use bruh_core::makeup::Fill::{Messages, Skills, System};
    let parts = |r: &Run| r.makeup.as_ref().unwrap().parts.iter().filter(|p| p.tokens > 0).map(|p| (p.kind, p.tokens)).collect::<Vec<_>>();
    let r = run("grok-cabeza", Client::Grok, "", "", Access::Auto, "mira", None, Answer::Allow);
    assert!(r.end.ok && r.end.text == "Voy a mirar.\n\nYa está.", "{:?}", r.end);
    assert_eq!((parts(&r), r.makeup.as_ref().unwrap().limit), (vec![(System, 500), (Skills, 100), (Messages, 300)], 204_800));
    let r = run("codex-cabeza", Client::Codex, "", "", Access::Auto, "hola", None, Answer::Allow);
    assert!(args(&r).join(" ").contains("-c model_auto_compact_token_limit=120000"), "{:?}", args(&r));
    // The ones that only give the total say nothing else.
    let r = run("gemini-cabeza", Client::Antigravity, "", "", Access::Auto, "mira", None, Answer::Allow);
    assert!(r.end.ok && r.makeup.is_none() && r.context.last().unwrap().used == 120);
}
#[test]
fn gemini_over_acp() {
    let r = run("gemini", Client::Antigravity, "gemini-4-neon-low", "high", Access::Auto, "mira", None, Answer::Allow);
    assert_eq!((r.end.ok, r.end.text.as_str(), r.end.model.as_str()), (true, "Voy.\n\nSigo. propio: si, mirar: si", "gemini-4-neon-high"), "{:?}", r.end);
    assert_eq!((said(&r, "model").as_str(), said(&r, "mode").as_str()), (Some("gemini-4-neon-high"), Some("auto")));
    assert_eq!(args(&r), ["acp", "--sandbox"]);
    assert!(r.end.steps.iter().any(|s| s.title == "Ejecutó un comando" && s.detail == "ls" && s.output == "uno.txt" && !s.running), "{:?}", r.end.steps);
    assert_eq!(r.context.last().unwrap().used, 120);
    let r = run("gemini-todo", Client::Antigravity, "", "", Access::Full, "mira", None, Answer::Allow);
    assert!(r.end.text.ends_with("ajeno: si") && args(&r) == ["acp", "--dangerously-skip-permissions"], "{:?}", r.end.text);
    let r = run("gemini-plan", Client::Antigravity, "gemini-4-nope", "high", Access::Plan, "mira", None, Answer::Allow);
    assert_eq!((r.end.model.as_str(), said(&r, "mode").is_null()), ("gemini-4-nope", true), "the plain name stays, and nothing is edited");
    let r = run("gemini-mas", Client::Antigravity, "", "", Access::Auto, "espera", Some("en rojo"), Answer::Allow);
    assert!(r.end.ok && r.end.text.ends_with("vi: en rojo"), "{:?}", r.end);
}
#[test]
fn opencode_and_its_settings() {
    let r = run("opencode", Client::Opencode, "opencode/deepseek-v4.1-flash-free", "max", Access::Auto, "mira", None, Answer::Allow);
    assert_eq!((r.end.ok, r.end.text.as_str(), r.end.model.as_str()), (true, "Primero.\n\nListo.", "deepseek-v4.1-flash-free"));
    assert_eq!(r.end.steps[0].title, "Miró el estado del equipo");
    assert!(args(&r).contains(&"opencode/deepseek-v4.1-flash-free#max".to_owned()));
    let config: Value = serde_json::from_str(said(&r, "config").as_str().unwrap()).unwrap();
    assert_eq!((config["permission"]["bash"]["*"].as_str(), config["permission"]["bash"]["rm *"].as_str()), (Some("allow"), Some("deny")));
    // It is started again at the end of the step, in its session, and what it had said stays.
    let start = std::time::Instant::now();
    let r = run("opencode-mas", Client::Opencode, "opencode/x", "", Access::Auto, "espera", Some("en rojo"), Answer::Allow);
    assert!(r.end.ok && r.end.text == "vi: en rojo" && r.end.missed.is_empty() && start.elapsed() < Duration::from_secs(8), "{:?}", r.end);
    let again: Vec<&str> = r.log[1]["args"].as_array().unwrap().iter().filter_map(|a| a.as_str()).collect();
    assert!(again.windows(2).any(|w| w == ["--session", "o-1"]) && r.log[1]["config"] == r.log[0]["config"], "with the same limits");
    let r = run("opencode-mal", Client::Opencode, "", "", Access::Auto, "falla", None, Answer::Allow);
    assert_eq!((r.end.ok, r.end.text.as_str()), (false, "OpenCode agotó su cuota."));
}
#[test]
fn devin_in_the_mode_it_is_given() {
    for (access, mode) in [(Access::Auto, "accept-edits"), (Access::Read, "ask"), (Access::Plan, "ask"), (Access::Full, "bypass")] {
        let r = run("devin", Client::Devin, "", "", access, "hola", None, Answer::Allow);
        assert_eq!((r.end.ok, r.end.text.as_str(), said(&r, "ran").as_str()), (true, "Hola desde aquí.", Some(mode)), "the task comes after the mode");
        assert_eq!((r.end.steps[0].title.as_str(), r.end.steps[0].detail.as_str(), r.context[0].window), ("Editó a.txt", "+ si", 1000));
    }
    let r = run("devin-mas", Client::Devin, "", "", Access::Auto, "espera", Some("en rojo"), Answer::Allow);
    assert!(r.end.ok && r.end.text.ends_with("vi: en rojo") && r.end.missed.is_empty(), "{:?}", r.end);
    let r = run("devin-mal", Client::Devin, "", "", Access::Auto, "falla", None, Answer::Allow);
    assert_eq!((r.end.ok, r.end.signed_out), (false, true));
}
/// Its question reaches the user, its plan is kept whole, and its session is left planning.
#[test]
fn grok_asks_and_hands_in_its_plan() {
    let r = run("grok-plan", Client::Grok, "", "", Access::Plan, "planea el saludo", None, Answer::Chosen(vec![("¿En qué idioma saluda?".into(), vec!["Inglés".into()])]));
    assert_eq!((r.end.ok, r.end.stopped, r.end.text.as_str()), (true, false, "Miré `saluda.py`."));
    assert!(r.end.proposal.starts_with("# Saludar por nombre") && r.end.proposal.contains("3. Comprobarlo"));
    assert_eq!((r.asks.len(), r.asks[0].questions[0].options.len()), (1, 2));
    assert_eq!(said(&r, "asked")["result"], serde_json::json!({"outcome": "accepted", "answers": {"¿En qué idioma saluda?": ["Inglés"]}}));
    assert_eq!(said(&r, "after")["method"], "session/cancel");
    assert!(r.end.steps.iter().all(|s| s.kind == Kind::Note), "ni preguntar ni entregar son pasos: {:?}", r.end.steps);
    assert!(args(&r).windows(2).any(|w| w == ["--permission-mode", "plan"]));
    let r = run("grok-omite", Client::Grok, "", "", Access::Plan, "planea el saludo", None, Answer::Deny);
    assert_eq!((said(&r, "asked")["result"]["outcome"].as_str(), r.end.proposal.is_empty()), (Some("skip_interview"), false));
}
/// A session that goes on is not told twice, and one that is gone says so.
#[test]
fn grok_goes_on_with_its_session() {
    let _one = alone();
    let go = |session: &str, fork: bool| {
        let ask = Ask { engine: Engine::new(Client::Grok, "grok-5", ""), prompt: "mira".into(), folder: folder("grok-sigue"), access: Access::Read, resume: Some(session.into()), fork, program: Some(program(Client::Grok)), ..Ask::default() };
        clients::run(&ask, &Arc::new(Hand::default()), &mut |_| {})
    };
    let end = go("g-1", false);
    assert_eq!((end.ok, end.text.as_str(), end.session.as_deref(), end.lost), (true, "Voy a mirar.\n\nYa está.", Some("g-1"), false));
    assert!(go("perdida", false).lost && go("g-1", true).lost);
}
/// What is written before the program can hear goes in as soon as it can across ALL providers, and closed runs return missed.
#[test]
fn words_before_it_is_ready() {
    let _one = alone();
    for client in [Client::Grok, Client::Devin, Client::Antigravity, Client::Codex, Client::Opencode, Client::Cursor] {
        let hand = Arc::new(Hand::default());
        assert!(hand.add(Extra::new("en rojo", vec![])));
        let ask = Ask { engine: Engine::new(client, "", ""), prompt: "espera".into(), folder: folder("pronto"), access: Access::Read, program: Some(program(client)), ..Ask::default() };
        let end = clients::run(&ask, &hand, &mut |_| {});
        assert!(end.ok && end.text.ends_with("vi: en rojo") && end.missed.is_empty(), "{client:?} {end:?}");
        assert!(!hand.add(Extra::new("tarde", vec![])), "{client:?}");
    }
    // Non-steerable internal runs (e.g. compact/peek) close steering and return any pre-start items as missed.
    let hand = Arc::new(Hand::default());
    hand.add(Extra::new("en rojo", vec![]));
    let ask = Ask { engine: Engine::new(Client::Cursor, "", ""), prompt: "hola".into(), folder: folder("pronto"), compact: true, program: Some(program(Client::Cursor)), ..Ask::default() };
    assert_eq!(clients::run(&ask, &hand, &mut |_| {}).missed.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["en rojo"]);
}
/// When an ACP server rejects a concurrent steer as busy, the active turn stays alive and delivers it right after.
#[test]
fn acp_busy_steer_defers_instead_of_aborting() {
    let r = run("gemini-ocupado", Client::Antigravity, "", "", Access::Auto, "ocupado", Some("en verde"), Answer::Allow);
    assert!(r.end.ok && r.end.text.ends_with("y luego vi: en verde") && r.end.missed.is_empty(), "{:?}", r.end);
}
#[test]
fn cursor_says_plain_text_and_steers() {
    for client in [Client::Cursor] {
        let r = run("llano", client, "", "", Access::Auto, "hola", None, Answer::Allow);
        assert_eq!((r.end.ok, r.end.text.as_str()), (true, "Hola desde aquí."));
        assert_eq!(args(&r).last().unwrap(), "hola");
        let r = run("llano-mas", client, "", "", Access::Auto, "espera", Some("en azul"), Answer::Allow);
        assert!(r.end.ok && r.end.text.ends_with("vi: en azul") && r.end.missed.is_empty(), "{:?}", r.end);
        let r = run("llano-mal", client, "", "", Access::Auto, "falla", None, Answer::Allow);
        // Its errors are not read, so it is told in general words.
        assert_eq!((r.end.ok, r.end.text.clone()), (false, format!("No se completó la respuesta de {}. Revisa la sesión, la red y la cuota.", client.name())));
    }
}
#[test]
fn an_engine_that_is_not_installed_starts_nothing() {
    let ask = Ask { engine: Engine::new(Client::Devin, "", ""), prompt: "hola".into(), folder: folder("falta"), program: Some("/no/esta/devin".into()), ..Ask::default() };
    let end = clients::run(&ask, &Arc::new(Hand::default()), &mut |_| panic!("nothing to hear"));
    assert!(!end.ok && end.text.starts_with("No pude abrir Devin"), "{}", end.text);
}
