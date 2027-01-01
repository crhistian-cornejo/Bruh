//! What starts by itself: the alarms, what is pending and the rounds, with a client that only pretends and a clock that is told the hour.
#![cfg(unix)]
use bruh_core::{crew::{Profile, seat}, desk::*, model::*, pace::Stage};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, path::PathBuf, sync::{Arc, Once}, time::{Duration, Instant}};

static READY: Once = Once::new();
struct Place { base: PathBuf, desk: Arc<Desk> }
fn open(base: &std::path::Path) -> Arc<Desk> { Desk::open(base.join("casa"), HashMap::from([(Client::Claude, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude"))])) }
impl Place {
    fn new(name: &str) -> Place {
        let all = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-pace-{}", std::process::id()));
        READY.call_once(|| unsafe {
            let _ = fs::remove_dir_all(&all);
            fs::create_dir_all(&all).unwrap();
            for (key, to) in [("FINGIDO_CASA", ""), ("FINGIDO_LOG", "log")] { std::env::set_var(key, all.join(to)); }
        });
        let base = all.join(name);
        fs::create_dir_all(base.join("proyecto")).unwrap();
        Place { desk: open(&base), base }
    }
    fn agent(&self, name: &str, role: &str, beat: u32) -> String {
        let p = Profile { name: name.into(), role: role.into(), beat, folder: Some(self.base.join("proyecto").to_string_lossy().into()), ..Profile::default() };
        let id = p.id.clone();
        self.desk.put_agent(p).unwrap();
        id
    }
    /// Three of them; the goal says what the one that pretends answers.
    fn band(&self, goal: &str, beat: u32) -> (String, [String; 3]) {
        let all = ["Ana", "Beto", "Carla"].map(|n| self.agent(n, "", 0));
        (self.desk.put_band(None, "Equipo", Band { members: all[..2].to_vec(), goal: goal.into(), beat, ..Band::default() }).unwrap(), all)
    }
    fn until(&self, what: &str, ok: impl Fn(&State) -> bool) { let start = Instant::now(); while !self.desk.read(&ok) { assert!(start.elapsed() < Duration::from_secs(25), "no llegó: {what}"); std::thread::sleep(Duration::from_millis(15)); } }
    fn rest(&self) { self.until("que acaben", |s| s.live.is_empty() && s.crew.live.is_empty() && s.crew.waiting.is_empty()); }
    /// What the one at work in that place asks with a tool.
    fn tool(&self, who: &str, name: &str, input: Value) -> Result<String, String> { self.desk.pace_tool(who, name, &input) }
    fn said(&self, chat: &str) -> Vec<(bool, bool, String)> { self.desk.read(|s| s.chat(chat).unwrap().items.iter().map(|i| (i.mine, i.auto, i.text.clone())).collect()) }
}
const HOUR: f64 = 3_600.0;

#[test]
fn a_conversation_wakes_at_its_hour() {
    let p = Place::new("alarma");
    let chat = p.desk.start(New { access: Access::Full, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
    p.desk.send(&chat, "duerme");
    p.until("que empiece", |s| s.live.get(&chat).is_some_and(|l| l.draft == "Zzz"));
    assert!(p.tool(&chat, "wake_me", json!({"in": "1m", "note": "x"})).is_err());
    let set = p.tool(&chat, "wake_me", json!({"in": "20m", "note": "mira si pasó el CI"})).unwrap();
    assert!(set.contains("Te despierto el"), "{set}");
    // Stopping it is stopping also what it would do later.
    p.desk.stop(&chat);
    p.rest();
    p.until("que se calle", |s| s.pace.wakes.is_empty());
    p.desk.send(&chat, "tarda 0.5\ndi a la espera");
    p.until("que empiece", |s| s.live.contains_key(&chat));
    p.tool(&chat, "wake_me", json!({"in": "20m", "note": "mira si pasó el CI"})).unwrap();
    p.rest();
    assert!(p.desk.read(|s| s.over(&chat).is_none() && s.has_pending_activity(&chat)), "quien la espera sabe que no ha acabado");
    p.desk.tick(now() + 600.0);
    assert_eq!(p.desk.read(|s| s.pace.wakes.len()), 1, "antes de su hora no");
    p.desk.tick(now() + HOUR);
    p.rest();
    let said = p.said(&chat);
    let woke = said.iter().rposition(|i| i.1).unwrap();
    assert!(said[woke].0 && said[woke].2.contains("mira si pasó el CI") && said.len() == woke + 2, "{said:?}");
    p.desk.tick(now() + 2.0 * HOUR);
    p.rest();
    assert_eq!(p.said(&chat).len(), said.len(), "suena una vez");
}
#[test]
fn what_is_set_is_still_there_after_closing() {
    let p = Place::new("cerrar");
    let chat = p.desk.start(New { access: Access::Full, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
    let told = |piece: &str| fs::read_to_string(p.base.parent().unwrap().join("log")).unwrap_or_default().contains(piece);
    // What it has been told already is out of the way before something is written down.
    p.desk.send(&chat, "tarda 0.5\nantes de cerrar");
    p.until("que empiece", |_| told("antes de cerrar"));
    p.tool(&chat, "wake_me", json!({"in": "1h", "note": "sigue"})).unwrap();
    p.tool(&chat, "pending", json!({"action": "add", "title": "Aprobar el texto", "on": "usuario"})).unwrap();
    p.rest();
    p.desk.close();
    let again = open(&p.base);
    assert!(again.read(|s| s.pace.wakes.len() == 1 && s.awaits_user(&chat).unwrap().title == "Aprobar el texto"));
    // What is known of it is told with the next message.
    assert!(!told("Aprobar el texto"));
    // The user says it is done: it goes on, and hears what it was about.
    let duty = again.read(|s| s.awaits_user(&chat).unwrap().id.clone());
    again.resume_duty(&chat, &duty);
    let start = Instant::now();
    while !told("Aprobar el texto") { assert!(start.elapsed() < Duration::from_secs(20)); std::thread::sleep(Duration::from_millis(20)); }
    assert!(told("ya hizo lo que esperabas") && again.read(|s| s.awaits_user(&chat).is_none() && s.chat(&chat).unwrap().items.iter().any(|i| i.auto && bruh_core::pace::by_itself(&i.text))));
    again.close();
}
#[test]
fn a_group_makes_its_round_only_with_something_to_do() {
    let p = Place::new("ronda");
    let (group, [ana, beto, _]) = p.band("Sacar la web\ndi avancé la portada", 30);
    p.desk.tick(now() + 9.0 * HOUR);
    assert!(p.desk.read(|s| s.crew.live.is_empty()) && p.said(&group).is_empty(), "sin pendientes no gasta nada");
    p.desk.note_duty(&group, "Portada").unwrap();
    p.desk.tick(now() + HOUR);
    // Who leads does it, and the group hears it a moment after it is over.
    p.until("la ronda", |s| s.chat(&group).unwrap().items.len() == 2);
    p.rest();
    let said = p.said(&group);
    assert_eq!(said.iter().map(|i| (i.0, i.1)).collect::<Vec<_>>(), [(true, true), (false, false)], "{said:?}");
    assert_eq!(said[1].2, "avancé la portada");
    assert!(p.desk.read(|s| s.crew.items(&seat(&ana, &group)).unwrap().len() == 2 && s.crew.items(&seat(&beto, &group)).unwrap().is_empty() && s.crew.items(&ana).unwrap().is_empty()));
    let log = fs::read_to_string(p.base.parent().unwrap().join("log")).unwrap();
    let words = log.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|l| l["words"].as_str().map(str::to_owned));
    let asked = words.filter(|w| w.contains("Es tu ronda de lo pendiente") && w.contains("Sacar la web")).last().expect("el encargo");
    assert!(asked.contains("Portada") && asked.contains("Objetivo del grupo") && asked.contains("empiezas tú") && !asked.contains("Mensaje actual del usuario"), "{asked}");
    // Not again until its time comes.
    p.desk.tick(now() + HOUR + 60.0);
    assert!(p.desk.read(|s| s.crew.live.is_empty()));
}
#[test]
fn a_round_with_nothing_to_tell_leaves_no_trace() {
    let p = Place::new("callada");
    let (group, [ana, ..]) = p.band("Vigilar\ndi SIN NOVEDADES", 30);
    p.desk.note_duty(&group, "Vigilar la web").unwrap();
    assert!(p.desk.round_now(&group));
    p.rest();
    assert!(p.said(&group).is_empty() && p.desk.read(|s| s.crew.items(&seat(&ana, &group)).unwrap().is_empty() && !s.chat(&group).unwrap().news));
    // The same in the chat of one alone, where what was said before stays.
    let sol = p.agent("Sol", "Vigila", 30);
    p.desk.agent_say(&sol, "hola", vec![], None);
    p.rest();
    let before = p.desk.read(|s| s.crew.items(&sol).unwrap().len());
    p.desk.note_duty(&format!("agente:{sol}"), "Mirar en silencio").unwrap();
    p.desk.tick(now() + HOUR);
    p.rest();
    assert!(p.desk.read(|s| s.pace.rounds.contains_key(&format!("agente:{sol}")) && s.crew.items(&sol).unwrap().len() == before));
}
#[test]
fn the_list_of_a_group_is_of_all_of_it() {
    let p = Place::new("lista");
    let (group, [ana, beto, _]) = p.band("", 0);
    p.desk.assign(&group, "duerme", &[ana.clone(), beto.clone()], vec![], None);
    let (a, b) = (format!("agente:{}", seat(&ana, &group)), format!("agente:{}", seat(&beto, &group)));
    p.until("que empiecen", |s| s.crew.live.values().filter(|r| r.draft == "Zzz").count() == 2);
    let added = p.tool(&a, "pending", json!({"action": "add", "title": "Maquetar", "agent": "Beto"})).unwrap();
    assert!(added.starts_with("Apuntado"));
    assert!(p.tool(&a, "pending", json!({"action": "add", "title": "x", "agent": "Carla"})).is_err(), "no está en el grupo");
    assert!(p.tool(&a, "pending", json!({"action": "add", "title": "Mirar el correo", "every_minutes": 60})).unwrap().contains("apagadas"), "sin rondas se dice");
    let key = p.desk.read(|s| s.pace.left(&group).iter().find(|d| d.title == "Maquetar").unwrap().id.clone());
    let seen = p.tool(&b, "pending", json!({"action": "update", "id": key, "on": "Ana", "note": "falta el logo"})).unwrap();
    assert!(seen.contains("espera a @Ana") && seen.contains("de @Beto") && seen.contains("falta el logo"), "{seen}");
    p.tool(&b, "pending", json!({"action": "update", "id": key, "state": "done"})).unwrap();
    assert!(p.desk.read(|s| s.pace.of(&group).find(|d| d.id == key).unwrap().state == Stage::Done));
    assert!(p.tool(&b, "pending", json!({"action": "update", "id": "no", "state": "done"})).is_err() && p.tool(&b, "pending", json!({"action": "add", "title": "x", "state": "raro"})).is_err());
    p.desk.stop(&group);
    p.rest();
    assert!(p.tool(&a, "pending", json!({})).is_err(), "solo quien está trabajando");
    // With the group goes what it had.
    p.desk.delete(&group, true).unwrap();
    p.desk.tick(now());
    assert!(p.desk.read(|s| s.pace.duties.is_empty()));
}
#[test]
fn who_leads_brings_another_with_a_yes() {
    let p = Place::new("sumar");
    let (group, [ana, beto, carla]) = p.band("Sacar la web", 0);
    p.desk.assign(&group, "duerme", &[ana.clone(), beto.clone()], vec![], None);
    p.until("que empiecen", |s| s.crew.live.values().filter(|r| r.draft == "Zzz").count() == 2);
    let (a, b) = (format!("agente:{}", seat(&ana, &group)), format!("agente:{}", seat(&beto, &group)));
    let who = p.tool(&b, "group", json!({})).unwrap();
    assert!(who.contains("Objetivo: Sacar la web") && who.contains("@Ana (lo lleva)") && who.contains("Fuera de él:\n- @Carla"), "{who}");
    assert!(p.tool(&b, "group", json!({"action": "add", "agent": "Carla"})).unwrap_err().contains("Solo quien lleva"));
    for wrong in [json!({"action": "add", "agent": "Beto"}), json!({"action": "add", "agent": "Nadie"}), json!({"action": "remove", "agent": "Ana"}), json!({"action": "remove", "agent": "Beto"}), json!({"action": "remove", "agent": "Carla"})] { assert!(p.tool(&a, "group", wrong.clone()).is_err(), "{wrong}"); }
    let members = || p.desk.read(|s| s.chat(&group).unwrap().band.clone().unwrap().members);
    for (answer, there) in [(Answer::Deny, false), (Answer::Allow, true)] {
        let (desk, a) = (p.desk.clone(), a.clone());
        let asks = std::thread::spawn(move || desk.pace_tool(&a, "group", &json!({"action": "add", "agent": "@Carla", "reason": "Hace falta probarlo"})));
        p.until("la pregunta", |s| !s.approvals.is_empty());
        let card = p.desk.read(|s| s.approvals[0].clone());
        assert!(card.title.contains("Carla") && card.detail == "Hace falta probarlo");
        p.desk.decide(&card.id, answer, false).unwrap();
        assert_eq!(asks.join().unwrap().is_ok(), there);
        assert_eq!(members().contains(&carla), there);
    }
    // She is one of them from now on.
    assert!(p.desk.ask_agent(&a, &json!({"agent": "Carla", "message": "di lista"})).unwrap().contains("lista"));
    p.desk.stop(&group);
    p.rest();
}
#[test]
fn a_group_may_share_a_computer() {
    let p = Place::new("computadora");
    let (group, [ana, beto, _]) = p.band("", 0);
    let (a, b) = (format!("agente:{}", seat(&ana, &group)), format!("agente:{}", seat(&beto, &group)));
    let whose = |who: &str| p.desk.read(|s| s.machine_of(who));
    assert_eq!((whose(&a), whose(&b), whose(&group)), (Some(ana.clone()), Some(beto.clone()), None));
    p.desk.edit(&group, |c| c.band.as_mut().unwrap().machine = true);
    assert_eq!((whose(&a), whose(&b), whose(&format!("agente:{ana}"))), (Some(group.clone()), Some(group.clone()), Some(ana.clone())), "en su chat, la suya");
    // Who waits for another leaves it free.
    p.desk.assign(&group, "duerme", &[ana.clone()], vec![], None);
    p.until("que empiece", |s| s.crew.live.values().any(|r| r.draft == "Zzz"));
    assert!(!p.desk.read(|s| s.awaits_others(&a)));
    let asks = std::thread::spawn({ let (desk, a) = (p.desk.clone(), a.clone()); move || desk.ask_agent(&a, &json!({"agent": "Beto", "message": "tarda 1\ndi listo"})) });
    p.until("que espere", |s| s.awaits_others(&a) && !s.awaits_others(&b));
    assert!(asks.join().unwrap().unwrap().contains("listo"));
    assert!(!p.desk.read(|s| s.awaits_others(&a)));
    p.desk.stop(&group);
    p.rest();
}
#[test]
fn the_terminal_speaks_only_when_it_is_let() {
    let p = Place::new("terminal");
    let (group, [ana, ..]) = p.band("di desde el grupo", 0);
    let (home, file) = (p.base.join("casa"), p.base.join("casa/terminal.json"));
    p.desk.browser(&json!([]), Arc::new(|_, tool, _| Err(format!("no debía llegar {tool}")))).unwrap();
    let chat = |words: &[&str]| bruh_core::door::chat::run(&home, &words.iter().map(|w| w.to_string()).collect::<Vec<_>>());
    assert!(!file.exists() && chat(&[]) == 1, "apagado de fábrica");
    p.desk.set_terminal(true).unwrap();
    { use std::os::unix::fs::PermissionsExt; assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600); }
    assert_eq!((chat(&[]), chat(&["Ana", "di", "hola"]), chat(&["equipo", "qué tal"]), chat(&["Nadie", "x"]), chat(&["Ana", ""])), (0, 0, 0, 1, 1));
    p.rest();
    assert!(p.desk.read(|s| s.crew.items(&ana).unwrap().iter().any(|i| i.text == "di hola")));
    assert_eq!(p.said(&group).last().unwrap().2, "desde el grupo");
    // Its pass is good for nothing else.
    let door = |tool: &str| { use std::io::{BufRead, BufReader, Write}; let at: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap(); let mut s = std::net::TcpStream::connect(("127.0.0.1", at["port"].as_u64().unwrap() as u16)).unwrap(); s.write_all(format!("{}\n", json!({"pass": at["pass"], "tool": tool, "input": {}})).as_bytes()).unwrap(); let mut l = String::new(); BufReader::new(s).read_line(&mut l).unwrap(); l };
    assert!(door("background").contains("no se usa") && door("click").contains("no se usa") && door("talks").contains("Ana"));
    // Turned on again it is another pass in the same file, and off there is none.
    p.desk.set_terminal(true).unwrap();
    assert!(file.exists() && chat(&[]) == 0);
    p.desk.set_terminal(false).unwrap();
    assert!(!file.exists() && chat(&[]) == 1);
}
