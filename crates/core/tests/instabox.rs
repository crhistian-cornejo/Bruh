//! A key asked for in a card, and the one computer of the cloud shared among the groups, with a client and a service that only pretend.
#![cfg(unix)]
use bruh_core::{Done, crew::{ASKS, Profile, seat}, desk::*, instabox::{Plan, Ran, Service}, model::*};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, os::unix::fs::PermissionsExt, path::PathBuf, sync::{Arc, Mutex, Once}, thread::JoinHandle, time::{Duration, Instant}};

static READY: Once = Once::new();
struct Place { base: PathBuf, desk: Arc<Desk>, cloud: Arc<Cloud> }
/// The service: what it ran, in which machine, and how many at once.
#[derive(Default)]
struct Cloud { key: Mutex<Option<String>>, paid: bool, ran: Mutex<Vec<(String, String)>> }
impl Service for Cloud {
    fn known(&self) -> bool { self.key.lock().unwrap().is_some() }
    fn connect(&self, key: &str) -> Done<Plan> { if key != "ibk_buena" { return Err("InstaBox no aceptó la clave.".into()); } *self.key.lock().unwrap() = Some(key.into()); self.plan() }
    fn plan(&self) -> Done<Plan> { Ok(Plan { tier: if self.paid { "pro" } else { "free" }.into(), machines: if self.paid { 5 } else { 1 } }) }
    fn ready(&self, name: &str) -> Done<String> { Ok(format!("m-{name}")) }
    fn run(&self, machine: &str, command: &str, _: Option<&str>, _: u64) -> Done<Ran> {
        self.ran.lock().unwrap().push((machine.into(), command.into()));
        std::thread::sleep(Duration::from_millis(if command.contains("lento") { 900 } else { 20 }));
        Ok(Ran { out: "listo".into(), ..Ran::default() })
    }
}
impl Place {
    fn new(name: &str, key: bool, paid: bool) -> Place {
        let all = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-instabox-{}", std::process::id()));
        READY.call_once(|| unsafe { fs::create_dir_all(&all).unwrap(); std::env::set_var("FINGIDO_CASA", &all); });
        let base = all.join(name);
        fs::create_dir_all(base.join("proyecto")).unwrap();
        let desk = Desk::open(base.join("casa"), HashMap::from([(Client::Claude, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude"))]));
        let cloud = Arc::new(Cloud { key: Mutex::new(key.then(|| "ibk_buena".into())), paid, ..Cloud::default() });
        desk.instabox_with(cloud.clone());
        let p = Place { desk, base, cloud };
        if key { p.until("el plan", |s| s.instabox.on != paid); }
        p
    }
    fn project(&self) -> String { self.base.join("proyecto").to_string_lossy().into() }
    /// A group of two with both at work. Who leads goes first.
    fn group(&self, name: &str) -> (String, String, String) {
        let all: Vec<String> = ["a", "b"].iter().map(|n| { let p = Profile { name: format!("{name}-{n}"), folder: Some(self.project()), access: Some(Access::Full), ..Profile::default() }; let id = p.id.clone(); self.desk.put_agent(p).unwrap(); id }).collect();
        let band = self.desk.put_band(None, name, Band { members: all.clone(), ..Band::default() }).unwrap();
        self.desk.assign(&band, "duerme", &all, vec![], None);
        let seats: Vec<String> = all.iter().map(|id| seat(id, &band)).collect();
        self.until("que trabajen", |s| seats.iter().all(|w| s.crew.live.get(w).is_some_and(|r| r.draft == "Zzz")));
        (band, format!("{ASKS}{}", seats[0]), format!("{ASKS}{}", seats[1]))
    }
    fn chat(&self) -> String {
        let id = self.desk.start(New { project: Some(self.project()), access: Access::Full, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
        self.desk.send(&id, "duerme");
        self.until("que empiece", |s| s.live.get(&id).is_some_and(|l| l.draft == "Zzz"));
        id
    }
    fn until(&self, what: &str, ok: impl Fn(&State) -> bool) {
        let start = Instant::now();
        while !self.desk.read(&ok) { assert!(start.elapsed() < Duration::from_secs(20), "no llegó: {what}"); std::thread::sleep(Duration::from_millis(15)); }
    }
    fn uses(&self, who: &str, input: Value) -> JoinHandle<Done<String>> { let (desk, who) = (self.desk.clone(), who.to_owned()); std::thread::spawn(move || desk.use_instabox(&who, &input)) }
    fn card(&self, who: &str) -> Approval { self.until("la tarjeta", |s| s.approvals.iter().any(|a| a.chat == who)); self.desk.read(|s| s.approvals.iter().find(|a| a.chat == who).cloned().unwrap()) }
    fn ran(&self) -> Vec<(String, String)> { self.cloud.ran.lock().unwrap().clone() }
}
impl Drop for Place { fn drop(&mut self) { self.desk.close(); let _ = fs::remove_dir_all(&self.base); } }
fn run(command: &str) -> Value { json!({"action": "run", "command": command}) }

#[test]
fn a_secret_is_left_in_a_file_and_never_told() {
    let p = Place::new("secreto", false, false);
    let chat = p.chat();
    let ask = |label: &str| { let (desk, who, input) = (p.desk.clone(), chat.clone(), json!({"label": label, "reason": "Para subir la web", "url": "https://acme.dev/keys"})); std::thread::spawn(move || desk.request_secret(&who, &input)) };
    let call = ask("ACME_TOKEN");
    let card = p.card(&chat);
    assert_eq!((card.title.as_str(), card.detail.as_str(), card.secrets.len()), ("ACME_TOKEN", "https://acme.dev/keys", 1));
    // It is not given with a yes, as a permission is.
    assert!(p.desk.decide(&card.id, Answer::Allow, false).is_err());
    p.desk.decide(&card.id, Answer::Secret(vec![(card.secrets[0].name.clone(), Hidden("abre-sesamo".into()))]), false).unwrap();
    let said = call.join().unwrap().unwrap();
    assert!(said.contains("ACME_TOKEN") && !said.contains("abre-sesamo"), "{said}");
    let path = said.lines().find_map(|l| l.split_once(": ").filter(|l| l.0 == "- ACME_TOKEN")).map(|l| PathBuf::from(l.1)).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "abre-sesamo");
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0, "only of this user");
    assert!(!format!("{:?}", p.desk.read(|s| s.chat(&chat).cloned())).contains("abre-sesamo"));
    // Refused, it is not insisted on.
    let call = ask("OTRA");
    p.desk.decide(&p.card(&chat).id, Answer::Deny, false).unwrap();
    assert!(call.join().unwrap().unwrap().contains("no quiso"));
    // With the turn goes the file.
    p.desk.stop(&chat);
    let start = Instant::now();
    while path.exists() { assert!(start.elapsed() < Duration::from_secs(5), "sigue ahí"); std::thread::sleep(Duration::from_millis(20)); }
}
#[test]
fn the_first_use_asks_for_the_key_and_the_plan_says_if_it_is_shared() {
    let p = Place::new("clave", false, false);
    assert!(!p.desk.read(|s| s.instabox.on), "nothing changes for who has no InstaBox");
    let (_, lead, _) = p.group("uno");
    let call = p.uses(&lead, run("ls"));
    let card = p.card(&lead);
    p.desk.decide(&card.id, Answer::Secret(vec![(card.secrets[0].name.clone(), Hidden("ibk_mala".into()))]), false).unwrap();
    assert!(call.join().unwrap().is_err() && !p.cloud.known());
    let call = p.uses(&lead, run("ls"));
    let card = p.card(&lead);
    p.desk.decide(&card.id, Answer::Secret(vec![(card.secrets[0].name.clone(), Hidden(" ibk_buena\n".into()))]), false).unwrap();
    assert!(call.join().unwrap().unwrap().contains("listo"));
    assert!(p.desk.read(|s| s.instabox.on));
}
#[test]
fn only_groups_use_the_free_one_and_the_leader_goes_first() {
    let p = Place::new("turnos", true, false);
    let chat = p.chat();
    assert!(p.uses(&chat, run("ls")).join().unwrap().unwrap_err().contains("grupos"));
    let (one, lead, other) = p.group("uno");
    let (_, rival, _) = p.group("dos");
    assert!(p.uses(&lead, run("ls")).join().unwrap().unwrap().contains("listo"));
    // Another group waits, and gets it when it is let go of.
    let waits = p.uses(&rival, run("pwd"));
    p.until("que espere", |s| s.instabox.line() == 1);
    assert!(p.desk.read(|s| s.instabox.holder.as_ref().is_some_and(|h| h.band == one)));
    p.uses(&lead, json!({"action": "release"})).join().unwrap().unwrap();
    assert!(waits.join().unwrap().unwrap().contains("listo"));
    // Only who leads goes first, and everybody else stands still: also the one that had it.
    let first = json!({"action": "priority", "reason": "Medir", "minutes": 5});
    assert!(p.uses(&other, first.clone()).join().unwrap().is_err());
    assert!(p.uses(&lead, first).join().unwrap().is_ok());
    let (still, mate) = (p.uses(&rival, run("date")), p.uses(&other, run("id")));
    p.until("que esperen", |s| s.instabox.waiting.len() == 2);
    assert!(p.uses(&lead, run("analiza")).join().unwrap().is_ok());
    assert!(!p.ran().iter().any(|r| r.1.contains("date") || r.1.ends_with("\nid")), "{:?}", p.ran());
    p.uses(&lead, json!({"action": "resume"})).join().unwrap().unwrap();
    assert!(still.join().unwrap().is_ok());
    p.uses(&rival, json!({"action": "release"})).join().unwrap().unwrap();
    assert!(mate.join().unwrap().is_ok());
    assert!(p.ran().iter().all(|r| r.0 == "m-bruh"), "all in the same machine");
}
#[test]
fn a_leader_that_ends_lets_the_others_go_on() {
    let p = Place::new("acaba", true, false);
    let ((one, lead, _), (_, rival, _)) = (p.group("uno"), p.group("dos"));
    p.uses(&lead, json!({"action": "priority", "reason": "Medir"})).join().unwrap().unwrap();
    let waits = p.uses(&rival, run("date"));
    p.until("que espere", |s| s.instabox.waiting.len() == 1);
    p.desk.stop(&one);
    assert!(waits.join().unwrap().unwrap().contains("listo"));
    assert!(p.desk.read(|s| s.instabox.first.is_none()));
}
#[test]
fn with_a_paid_plan_nobody_waits() {
    let p = Place::new("pago", true, true);
    let chat = p.chat();
    let (_, lead, _) = p.group("uno");
    let (a, b) = (p.uses(&chat, run("lento")), p.uses(&lead, run("lento")));
    assert!(a.join().unwrap().is_ok() && b.join().unwrap().is_ok());
    let ran = p.ran();
    assert!(ran[0].0 != ran[1].0, "a machine for each one: {ran:?}");
    assert!(p.desk.read(|s| !s.instabox.on && s.instabox.waiting.is_empty()));
}
