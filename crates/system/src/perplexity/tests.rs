use super::*;
use crate::{net::Reply, secrets::Pretend};

/// Perplexity, with the answers of its tools in order and all it was asked.
#[derive(Default)]
struct Service { tools: Mutex<Vec<(&'static str, Value)>>, seen: Mutex<Vec<(String, Value)>>, forgets: AtomicBool, over: AtomicBool, slow: AtomicBool }
impl Service {
    fn with(tools: Vec<(&'static str, Value)>) -> Arc<Service> { Arc::new(Service { tools: Mutex::new(tools), ..Service::default() }) }
    fn asked(&self, name: &str) -> Vec<Value> { self.seen.lock().unwrap().iter().filter(|s| s.0 == name).map(|s| s.1.clone()).collect() }
    fn note(&self, name: &str, what: Value) { self.seen.lock().unwrap().push((name.into(), what)) }
}
impl Net for Service {
    fn ask(&self, ask: Ask) -> Done<Reply> { self.ask_head(ask, "").map(|r| r.0) }
    fn ask_head(&self, ask: Ask, _: &str) -> Done<(Reply, Option<String>)> {
        let head = |name: &str| ask.heads.iter().find(|h| h.0 == name).map(|h| h.1.clone());
        let ok = |body: String| Ok((Reply { status: 200, body: body.into() }, None));
        let fail = |status, body: &str| Ok((Reply { status, body: body.into() }, None));
        let body = String::from_utf8(ask.body.clone().unwrap_or_default()).unwrap();
        if ask.url.starts_with("https://files.example/") {
            assert!(head("Authorization").is_none(), "the session goes only to Perplexity");
            return ok("%PDF".into());
        }
        assert!(ask.url.starts_with(SERVER), "{}", ask.url);
        if ask.url.ends_with("/register") { self.note("register", serde_json::from_str(&body).unwrap()); return Ok((Reply { status: 201, body: br#"{"client_id":"c1"}"#.to_vec() }, None)); }
        if ask.url.ends_with("/token") {
            self.note("token", json!(body));
            if self.over.load(SeqCst) { return fail(400, r#"{"error":"invalid_grant"}"#); }
            return ok(r#"{"access_token":"nuevo","refresh_token":"r2","expires_in":3600}"#.into());
        }
        if head("Authorization").as_deref() != Some("Bearer nuevo") { return fail(401, ""); }
        let said: Value = serde_json::from_str(&body).unwrap();
        match said["method"].as_str().unwrap() {
            "initialize" => { self.note("initialize", Value::Null); return Ok((Reply { status: 200, body: br#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}}"#.to_vec() }, Some("s1".into()))) }
            "notifications/initialized" => return fail(202, ""),
            _ => {}
        }
        assert_eq!((head("Mcp-Session-Id").as_deref(), head("MCP-Protocol-Version").as_deref()), (Some("s1"), Some("2025-06-18")));
        if self.forgets.swap(false, SeqCst) { return fail(404, ""); }
        let name = said["params"]["name"].as_str().unwrap().to_owned();
        self.note(&name, said["params"]["arguments"].clone());
        if name == "cancel_task" { return ok(json!({"jsonrpc": "2.0", "id": 2, "result": {"content": [{"type": "text", "text": "{}"}]}}).to_string()); }
        if self.slow.load(SeqCst) { std::thread::sleep(Duration::from_secs(3)); }
        let mut tools = self.tools.lock().unwrap();
        // What is left is read aside when an errand ends: it takes nobody's turn.
        let Some(at) = tools.iter().position(|t| t.0 == name) else { return ok(json!({"jsonrpc": "2.0", "id": 2, "result": {"isError": true, "content": [{"type": "text", "text": "nada"}]}}).to_string()) };
        let gives = tools.remove(at).1;
        let whole = json!({"jsonrpc": "2.0", "id": 2, "result": {"content": [{"type": "text", "text": gives.to_string()}]}});
        // As a stream, with something else before.
        ok(format!("event: message\r\ndata: {{\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}}\r\n\r\nevent: message\r\ndata: {whole}\r\n\r\n"))
    }
}
fn signed(net: &Arc<Service>, access: &str) -> (Account, Arc<Pretend>) {
    let keys = Arc::new(Pretend::default());
    keys.save(SLOT, Some(&serde_json::to_string(&Session { client: "c1".into(), access: access.into(), refresh: "r1".into(), until: now() + 900.0 }).unwrap())).unwrap();
    let mut account = Account::new(net.clone(), keys.clone(), Prefs::memory(), |_| {}, || {});
    Arc::get_mut(&mut account.0).unwrap().pace = Duration::from_millis(5);
    (account, keys)
}
fn folder(name: &str) -> PathBuf { let f = std::env::temp_dir().join(format!("bruh-perplexity-{name}-{}", uuid::Uuid::new_v4())); let _ = std::fs::remove_dir_all(&f); f }
fn errand(task: &str) -> Errand { Errand { task: task.into(), folder: folder("x"), ..Errand::default() } }
fn until(what: impl Fn() -> bool) { let end = Instant::now() + Duration::from_secs(5); while !what() { assert!(Instant::now() < end, "it never came"); std::thread::sleep(Duration::from_millis(10)); } }
fn go(account: &Account, errand: &Errand) -> Done<Found> { account.run(errand, &Hand::default(), &|_| panic!("nothing to confirm")) }

#[test]
fn what_a_program_can_spend() {
    assert_eq!(super::left(&json!({"balance": {"credits": 2.5}, "engineering": {"credits_left": 100}})), Some(102.5));
    assert_eq!(super::left(&json!({"engineering": {"credits_left": 100.25}})), Some(100.25));
    assert_eq!((super::left(&json!({"code": "sign_in_required"})), super::wanted(&json!({"mode": "high"})).0.as_str()), (None, "high"));
}
#[test]
fn it_signs_in_from_here_and_signs_out() {
    let (net, keys, opened) = (Service::with(vec![("usage_get", json!({})), ("models_list", json!({}))]), Arc::new(Pretend::default()), Arc::new(Mutex::new(String::new())));
    let page = opened.clone();
    let account = Account::new(net.clone(), keys.clone(), Prefs::memory(), move |url| *page.lock().unwrap() = url.into(), || {});
    account.connect();
    until(|| !opened.lock().unwrap().is_empty());
    let link = url::Url::parse(&opened.lock().unwrap()).unwrap();
    let field = |name: &str| link.query_pairs().find(|(n, _)| n == name).unwrap().1.into_owned();
    assert_eq!((field("scope").as_str(), field("resource").as_str(), field("code_challenge_method").as_str()), (SCOPE, SERVER, "S256"));
    let back = field("redirect_uri");
    assert_eq!(net.asked("register")[0]["redirect_uris"][0], back);
    let port = back.trim_start_matches("http://127.0.0.1:").trim_end_matches("/callback").to_owned();
    let visit = |path: String| { let mut line = std::net::TcpStream::connect(format!("127.0.0.1:{port}")).unwrap(); write!(line, "GET {path} HTTP/1.1\r\n\r\n").unwrap(); let mut all = String::new(); let _ = line.read_to_string(&mut all); all };
    assert!(visit("/callback?code=malo&state=otro".into()).contains("404"));
    assert!(visit(format!("/callback?code=abc&state={}&iss={}", field("state"), quoted(SERVER))).contains("200 OK"));
    until(|| account.connected() && !account.waiting());
    let form = net.asked("token")[0].as_str().unwrap().to_owned();
    let verifier = form.split('&').find_map(|f| f.strip_prefix("code_verifier=")).unwrap().to_owned();
    assert_eq!(plain(&Sha256::digest(&verifier)), field("code_challenge"));
    assert!(keys.has(SLOT) && account.problem().is_empty());
    account.leave();
    assert!(!account.connected());
    until(|| !keys.has(SLOT));
}
#[test]
fn only_the_answer_to_this_request() {
    let back = |line: &str| code(&format!("{line} HTTP/1.1\r\n\r\n"), "s1");
    assert_eq!(back("GET /callback?code=abc&state=s1"), Some(Ok("abc".into())));
    assert_eq!(back("GET /callback?error=access_denied&state=s1"), Some(Err(bruh_lang::tr(NO).into())));
    for line in ["GET /callback?code=abc&state=otro", "GET /callback?code=abc", "GET /favicon.ico", "GET /callback?code=abc&state=s1&iss=https%3A%2F%2Fmalo.example"] { assert_eq!(back(line), None) }
}
#[test]
fn an_errand_is_sent_once_and_followed_to_its_files() {
    let net = Service::with(vec![("call_perplexity_computer", json!({"event": "timeout", "thread_id": "t1", "request_id": "q1", "task_status": "working"})),
        ("read_thread", json!({"event": "waiting", "task_status": "working", "thread_id": "t1"})),
        ("read_thread", json!({"event": "complete", "task_status": "completed", "thread_id": "t1", "text": "Listo", "sources": [{"title": "Uno", "url": "https://a.com"}, {"title": "Uno", "url": "https://a.com"}, {"title": "x", "url": "javascript:1"}],
            "files": [{"filename": "../../informe.pdf", "url": "https://files.example/1"}]}))]);
    // The session it had is no longer good and the greeting is forgotten: neither spends twice.
    net.forgets.store(true, SeqCst);
    let (account, keys) = signed(&net, "viejo");
    let one = errand("investiga");
    let found = go(&account, &one).unwrap();
    assert_eq!((found.text.as_str(), found.thread.as_str(), found.sources.len(), found.open), ("Listo", "t1", 1, false));
    assert!(found.files[0].starts_with(&one.folder) && std::fs::read(&found.files[0]).unwrap() == b"%PDF");
    assert_eq!(net.asked("call_perplexity_computer"), [json!({"message": "investiga"})]);
    assert_eq!(net.asked("read_thread")[0], json!({"thread_id": "t1", "request_id": "q1"}));
    assert_eq!((net.asked("token").len(), net.asked("initialize").len()), (1, 2));
    assert!(keys.read(SLOT).unwrap().contains("r2"), "the renewal gives another one, and the old one is no longer good");
    let _ = std::fs::remove_dir_all(&one.folder);
}
#[test]
fn a_question_waits_for_its_answer_in_the_same_thread() {
    let asks = json!({"followup_uuid": "u1", "questions": [{"header": "Tono", "question": "¿Qué tono?", "options": [{"label": "Formal"}, {"label": "Cercano"}]}, {"question": "¿Para quién?"}]});
    let net = Service::with(vec![("call_perplexity_computer", json!({"event": "ask_user_question", "thread_id": "t1", "interactive": asks})), ("answer_question", json!({"thread_id": "t1", "task_status": "working"})),
        ("read_thread", json!({"event": "complete", "thread_id": "t1", "text": "Hecho"}))]);
    let (account, _) = signed(&net, "nuevo");
    let found = go(&account, &errand("escribe")).unwrap();
    assert!(found.open && found.text.contains("Tono: ¿Qué tono? (Formal / Cercano)") && Perplexity::asked(&account, "t1"));
    let reply = |said: &str| Errand { thread: "t1".into(), ..errand(said) };
    assert!(go(&account, &reply("Tono: Formal")).unwrap_err().contains("¿Para quién?"));
    assert!(Perplexity::asked(&account, "t1"), "what was not taken is still waited for");
    assert_eq!(go(&account, &reply("- tono: Formal\n¿Para quién?: Mi jefa")).unwrap().text, "Hecho");
    assert_eq!(net.asked("answer_question"), [json!({"thread_id": "t1", "followup_uuid": "u1", "answers": {"Tono": "Formal", "¿Para quién?": "Mi jefa"}})]);
    assert!(!Perplexity::asked(&account, "t1") && net.asked("call_perplexity_computer").len() == 1);
}
#[test]
fn nothing_is_confirmed_without_the_user() {
    for yes in [true, false] {
        let net = Service::with(vec![("call_perplexity_computer", json!({"event": "confirm_action", "thread_id": "t1", "text": "Enviar un correo", "interactive": {"followup_uuid": "u1", "action": {"to": "ana@example.com"}}})),
            ("confirm_action_approve", json!({"thread_id": "t1", "task_status": "working"})), ("confirm_action_deny", json!({"thread_id": "t1", "task_status": "working"})), ("read_thread", json!({"event": "complete", "thread_id": "t1", "text": "Fin"}))]);
        let (account, _) = signed(&net, "nuevo");
        let shown = Mutex::new(String::new());
        account.run(&errand("escribe a Ana"), &Hand::default(), &|what| { *shown.lock().unwrap() = what.into(); yes }).unwrap();
        assert_eq!((net.asked("confirm_action_approve").len(), net.asked("confirm_action_deny").len()), (yes as usize, !yes as usize));
        let shown = shown.into_inner().unwrap();
        assert!(shown.contains("ana@example.com") && !shown.contains("u1"), "{shown}");
    }
}
#[test]
fn stopping_calls_it_off_over_there() {
    let net = Service::with(vec![("call_perplexity_computer", json!({"event": "timeout", "thread_id": "t1", "request_id": "q1", "task_status": "working"}))]);
    net.slow.store(true, SeqCst);
    let (account, _) = signed(&net, "nuevo");
    let hand = Arc::new(Hand::default());
    let stopper = hand.clone();
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(150)); stopper.stop() });
    let start = Instant::now();
    // Long before the three seconds of the answer, with room for a machine that is busy.
    assert!(account.run(&errand("x"), &hand, &|_| false).is_err() && start.elapsed() < Duration::from_secs(2));
    until(|| net.asked("cancel_task") == [json!({"thread_id": "t1"})]);
}
#[test]
fn the_model_is_one_of_the_plan() {
    let models = json!({"modes": [{"mode": "high", "model": "m1"}], "models": [{"id": "m1", "label": "Modelo Uno", "efforts": ["low", "high"]}]});
    let done = || ("call_perplexity_computer", json!({"event": "complete", "thread_id": "t", "text": "ok"}));
    let net = Service::with(vec![("models_list", models.clone()), done(), done(), done()]);
    let (account, _) = signed(&net, "nuevo");
    account.look().unwrap();
    let with = |model: &str, effort: &str| Errand { model: model.into(), effort: effort.into(), ..errand("x") };
    assert!(go(&account, &with("otro", "")).unwrap_err().contains("Modelo Uno"));
    assert!(go(&account, &with("modelo uno", "max")).is_err() && go(&account, &with("high", "low")).is_err());
    assert!(net.asked("call_perplexity_computer").is_empty(), "nothing is spent on a mistake");
    go(&account, &with("modelo uno", "low")).unwrap();
    account.0.prefs.set(CHOICE, "high");
    go(&account, &with("", "")).unwrap();
    account.0.prefs.set(CHOICE, "ya no está");
    go(&account, &with("", "")).unwrap();
    assert_eq!(net.asked("call_perplexity_computer"), [json!({"message": "x", "model": "m1", "effort": "low"}), json!({"message": "x", "mode": "high"}), json!({"message": "x"})]);
}
#[test]
fn what_is_left_is_read_and_a_dead_session_is_forgotten() {
    let net = Service::with(vec![("usage_get", json!({"included": {"percent_used": 42.4, "resets_at": "2027-01-04T00:00:00Z"}, "credits": {"balance": 9340, "renews_at": null}, "seat": null, "billing_url": "https://malo.example"})), ("models_list", json!({"modes": [], "models": []}))]);
    let (account, _) = signed(&net, "nuevo");
    let standing = account.look().unwrap();
    assert_eq!((standing.included, standing.credits), (Some((42.4, Some(1_799_020_800.0))), Some((9340.0, None))));
    assert!(standing.page.starts_with("https://www.perplexity.ai/"));
    assert_eq!((grouped(9340.0).as_str(), grouped(120.9).as_str(), moment(&json!(1_799_020_800_000u64))), ("9\u{a0}340", "120", Some(1_799_020_800.0)));

    net.over.store(true, SeqCst);
    let (account, keys) = signed(&net, "viejo");
    assert!(account.look().is_err());
    assert!(!account.connected() && !account.problem().is_empty() && !keys.has(SLOT));
}
