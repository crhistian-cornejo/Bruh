//! What goes on in the background, with real processes and a client that only pretends.
#![cfg(unix)]
use bruh_core::{crew::helpers::State as Work, desk::*, model::*};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, path::PathBuf, process::Command, sync::{Arc, Once}, time::{Duration, Instant}};

static READY: Once = Once::new();
struct Place { base: PathBuf, desk: Arc<Desk> }
impl Place {
    fn new(name: &str) -> Place {
        let all = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-jobs-{}", std::process::id()));
        READY.call_once(|| unsafe { fs::create_dir_all(&all).unwrap(); std::env::set_var("FINGIDO_CASA", &all); });
        let base = all.join(name);
        fs::create_dir_all(base.join("proyecto")).unwrap();
        let programs = HashMap::from([(Client::Claude, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude"))]);
        Place { desk: Desk::open(base.join("casa"), programs), base }
    }
    /// A conversation in the middle of a turn that lasts.
    fn busy(&self, access: Access) -> String {
        let id = self.desk.start(New { project: Some(self.base.join("proyecto").to_string_lossy().into()), access, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
        self.desk.send(&id, "duerme");
        self.until("que empiece", |s| s.live.get(&id).is_some_and(|l| l.draft == "Zzz"));
        id
    }
    fn until(&self, what: &str, ok: impl Fn(&State) -> bool) {
        let start = Instant::now();
        while !self.desk.read(&ok) { assert!(start.elapsed() < Duration::from_secs(15), "no llegó: {what}"); std::thread::sleep(Duration::from_millis(15)); }
    }
    fn call(&self, chat: &str, input: Value) -> Result<String, String> { self.desk.background(chat, &input) }
    fn state(&self, chat: &str) -> Vec<(String, Work)> { self.desk.read(|s| s.jobs_of(chat).iter().map(|j| (j.name.clone(), j.state)).collect()) }
    fn pid(&self, file: &str) -> String { fs::read_to_string(self.base.join("proyecto").join(file)).unwrap().trim().to_owned() }
}
impl Drop for Place { fn drop(&mut self) { self.desk.close(); let _ = fs::remove_dir_all(&self.base); } }
fn alive(pid: &str) -> bool { Command::new("kill").args(["-0", pid]).stderr(std::process::Stdio::null()).status().unwrap().success() }
fn gone(pid: &str) { let start = Instant::now(); while alive(pid) { assert!(start.elapsed() < Duration::from_secs(5), "sigue vivo {pid}"); std::thread::sleep(Duration::from_millis(20)); } }

#[test]
fn a_server_outlives_its_turn_until_it_is_stopped() {
    let p = Place::new("servidor");
    let chat = p.busy(Access::Full);
    // The shell goes at once and leaves its child: it is still at work.
    let said = p.call(&chat, json!({"name": "Servidor", "command": "echo escucho; sleep 60 & echo $! > pid"})).unwrap();
    assert!(said.contains("«Servidor»") && said.contains("en marcha") && said.contains("escucho"), "{said}");
    p.desk.stop(&chat);
    p.until("que pare el turno", |s| !s.live.contains_key(&chat));
    assert_eq!(p.state(&chat), [("Servidor".into(), Work::Working)]);
    assert!(alive(&p.pid("pid")));
    let id = p.desk.read(|s| s.jobs_of(&chat)[0].id.clone());
    p.desk.stop_job(&id);
    p.until("que confirme la salida", |s| s.jobs_of(&chat)[0].state == Work::Stopped);
    gone(&p.pid("pid"));
    p.desk.drop_job(&id);
    assert!(p.state(&chat).is_empty());
}
#[test]
fn how_each_one_ends_is_told() {
    let p = Place::new("finales");
    let chat = p.busy(Access::Full);
    let said = p.call(&chat, json!({"name": "Falla", "command": "echo 'puerto ocupado' >&2; exit 3"})).unwrap();
    assert!(said.contains("código 3") && said.contains("puerto ocupado"), "{said}");
    p.call(&chat, json!({"name": "Tarda", "command": "sleep 2; echo ya"})).unwrap();
    let id = p.desk.read(|s| s.jobs_of(&chat).iter().find(|j| j.name == "Tarda").unwrap().id.clone());
    let said = p.call(&chat, json!({"id": id, "wait": true})).unwrap();
    assert!(said.contains("terminó bien") && said.contains("ya"), "{said}");
    assert!(p.call(&chat, json!({})).unwrap().contains("Falla") && p.call(&chat, json!({"id": "nada"})).is_err());
    // Another conversation does not reach them.
    let other = p.busy(Access::Full);
    assert!(p.call(&other, json!({"id": id, "stop": true})).is_err());
}
#[test]
fn it_asks_as_any_command_does() {
    let p = Place::new("permisos");
    let looks = p.busy(Access::Read);
    assert!(p.call(&looks, json!({"command": "touch no"})).unwrap_err().contains("solo puedes leer"));
    assert!(p.call("helper:x", json!({"command": "touch no"})).is_err() && p.call("nadie", json!({"command": "touch no"})).is_err());
    for (access, command, yes) in [(Access::Ask, "touch a", true), (Access::Ask, "touch b", false), (Access::Auto, "rm -f nada; touch c", false), (Access::Auto, "touch d", false)] {
        let chat = p.busy(access);
        let (desk, who) = (p.desk.clone(), chat.clone());
        let call = std::thread::spawn(move || desk.background(&who, &json!({"command": command})));
        p.until("la pregunta", |s| s.approvals.iter().any(|a| a.chat == chat));
        let ask = p.desk.read(|s| s.approvals.iter().find(|a| a.chat == chat).cloned().unwrap());
        assert_eq!((ask.detail.as_str(), ask.delicate), (command, command.starts_with("rm")));
        p.desk.decide(&ask.id, if yes { Answer::Allow } else { Answer::Deny }, false).unwrap();
        assert_eq!(call.join().unwrap().is_ok(), yes);
    }
    let there = |f: &str| p.base.join("proyecto").join(f).exists();
    assert_eq!((there("a"), there("b"), there("c"), there("d"), there("no")), (true, false, false, false, false));
}
#[test]
fn the_model_goes_on_when_it_asked_to() {
    let p = Place::new("despierta");
    let chat = p.busy(Access::Full);
    p.call(&chat, json!({"name": "Callada", "command": "sleep 2.5"})).unwrap();
    p.call(&chat, json!({"name": "Pruebas", "command": "sleep 2.5; echo 12 bien", "wake": true})).unwrap();
    p.desk.stop(&chat);
    p.until("otro turno", |s| s.chat(&chat).unwrap().items.iter().any(|i| i.mine && i.auto && i.text.contains("12 bien")));
    p.until("su respuesta", |s| !s.live.contains_key(&chat));
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(p.desk.read(|s| s.chat(&chat).unwrap().items.iter().filter(|i| i.auto).count()), 1, "una vez, y no por la otra");
}
#[test]
fn nothing_is_left_when_bruh_closes_or_the_conversation_goes() {
    let p = Place::new("cierre");
    let chat = p.busy(Access::Full);
    // One that pays no attention to being asked to leave.
    p.call(&chat, json!({"command": "trap '' TERM; echo $$ > uno; while true; do sleep 0.2; done"})).unwrap();
    let other = p.busy(Access::Full);
    p.call(&other, json!({"command": "echo $$ > dos; sleep 60"})).unwrap();
    p.desk.stop(&other);
    p.until("que pare", |s| !s.live.contains_key(&other));
    p.desk.delete(&other, true).unwrap();
    gone(&p.pid("dos"));
    p.desk.close();
    gone(&p.pid("uno"));
}
/// The way every model has: its client reads the tools of its turn from a file, and calls them through the door of the app.
#[test]
fn any_client_reaches_it_through_the_door() {
    use std::io::{BufRead, BufReader, Write};
    let p = Place::new("puerta");
    p.desk.browser(&json!([]), Arc::new(|_, _, _| Err("no hay ventana".into()))).unwrap();
    let chat = p.busy(Access::Full);
    let pass = fs::read_dir(p.base.join("casa/puertas")).unwrap().flatten().find_map(|f| serde_json::from_slice::<Value>(&fs::read(f.path()).ok()?).ok()).unwrap();
    assert!(pass["tools"].as_array().unwrap().iter().any(|t| t["name"] == "background"));
    let ask = |input: Value| -> Value {
        let mut door = std::net::TcpStream::connect(("127.0.0.1", pass["port"].as_u64().unwrap() as u16)).unwrap();
        writeln!(door, "{}", json!({"pass": pass["pass"], "tool": "background", "input": input})).unwrap();
        let mut line = String::new();
        BufReader::new(door).read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    };
    let said = ask(json!({"name": "Contador", "command": "echo paso 1; sleep 30"}));
    assert!(said["ok"] == true && said["content"][0]["text"].as_str().unwrap().contains("paso 1"), "{said}");
    assert_eq!(p.state(&chat), [("Contador".into(), Work::Working)]);
    let id = p.desk.read(|s| s.jobs_of(&chat)[0].id.clone());
    assert_eq!(ask(json!({"id": id, "stop": true}))["ok"], true);
    p.until("que confirme la salida", |s| s.jobs_of(&chat)[0].state == Work::Stopped);
}

#[test]
fn stopping_is_not_stopped_until_the_group_exits() {
    let p = Place::new("terminando");
    let chat = p.busy(Access::Full);
    p.call(&chat, json!({"command":"trap '' TERM; echo $$ > pid; while true; do sleep 0.1; done"})).unwrap();
    let id = p.desk.read(|s| s.jobs_of(&chat)[0].id.clone());
    p.desk.stop_job(&id);
    p.desk.stop_job(&id);
    p.desk.clear_jobs(&chat, None);
    assert!(p.desk.read(|s| { let j = s.jobs_of(&chat)[0]; j.stopping && j.working() && j.ended.is_none() }));
    assert!(alive(&p.pid("pid")));
    p.until("grupo cerrado", |s| s.jobs_of(&chat)[0].state == Work::Stopped);
    assert!(!alive(&p.pid("pid")));
}

#[test]
fn failure_survives_cleanup_and_retries_once_in_the_original_folder() {
    let p = Place::new("reintento");
    let chat = p.busy(Access::Full);
    p.call(&chat, json!({"name":"Falla", "command":"if test -f intento; then echo listo; else touch intento; exit 3; fi"})).unwrap();
    let id = p.desk.read(|s| s.jobs_of(&chat)[0].id.clone());
    for _ in 0..8 { p.call(&chat, json!({"command":"true"})).unwrap(); }
    // A busy computer may still have one of them under way, and only what ended is cleared.
    p.until("que acaben", |s| s.jobs_of(&chat).iter().all(|j| !j.working()));
    p.desk.clear_jobs(&chat, None);
    assert_eq!(p.state(&chat), [("Falla".into(), Work::Failed)]);
    assert!(p.desk.retry_job("otra", &id).is_err());
    p.desk.edit(&chat, |c| c.access = Access::Read);
    assert!(p.desk.retry_job(&chat, &id).is_err());
    p.desk.edit(&chat, |c| c.access = Access::Full);
    let other = p.desk.retry_job(&chat, &id).unwrap();
    assert_ne!(id, other);
    assert!(p.desk.retry_job(&chat, &id).is_err());
    p.until("reintento", |s| s.jobs_of(&chat).iter().any(|j| j.id == other && j.state == Work::Done && j.output().contains("listo")));
    assert!(p.desk.read(|s| s.jobs_of(&chat).iter().any(|j| j.id == id && j.retried && j.code == Some(3))));
}
