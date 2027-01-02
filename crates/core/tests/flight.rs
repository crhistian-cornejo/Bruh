//! What was at work when Bruh closed or fell goes on when it opens again. The falls are real: another process with its own Bruh
//! is killed half way through a task, with no time to save anything.
#![cfg(unix)]
use bruh_core::{crew::{ASKS, Profile}, desk::*, model::*};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, process::{Command, Stdio}, sync::{Arc, Once}, time::{Duration, Instant}};

static READY: Once = Once::new();
fn base() -> PathBuf {
    let base = std::env::var_os("VUELO_BASE").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-vuelo-{}", std::process::id())));
    READY.call_once(|| unsafe {
        fs::create_dir_all(&base).unwrap();
        std::env::set_var("FINGIDO_CASA", &base);
        std::env::set_var("FINGIDO_LOG", base.join("log"));
    });
    base
}
fn programs() -> HashMap<Client, PathBuf> { HashMap::from([(Client::Claude, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude"))]) }
fn open(home: &Path) -> Arc<Desk> { Desk::open(home.to_owned(), programs()) }
fn home(name: &str) -> PathBuf { let at = base().join(name); fs::create_dir_all(at.join("proyecto")).unwrap(); at }
fn until(desk: &Desk, what: &str, ok: impl Fn(&State) -> bool) {
    let start = Instant::now();
    while !desk.read(&ok) {
        assert!(start.elapsed() < Duration::from_secs(25), "no llegó: {what}\n{:#?}", desk.read(|s| s.chats.iter().map(|c| &c.items).chain(s.crew.members.iter().map(|m| &m.items)).map(|all| all.iter().map(|i| (i.mine, i.cut, i.text.clone())).collect::<Vec<_>>()).collect::<Vec<_>>()));
        std::thread::sleep(Duration::from_millis(15));
    }
}
fn chat(desk: &Arc<Desk>, home: &Path, access: Access) -> String { desk.start(New { project: Some(home.join("proyecto").to_string_lossy().into()), access, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() }) }
fn items(desk: &Desk) -> Vec<Item> { desk.read(|s| s.chats[0].items.clone()) }
fn flights(home: &Path) -> Vec<serde_json::Value> { fs::read_dir(home.join("en-curso")).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).filter_map(|e| serde_json::from_slice(&fs::read(e.path()).ok()?).ok()).collect() }
/// What the client was told, of the runs that have that in their words.
fn told(piece: &str) -> Vec<serde_json::Value> { fs::read_to_string(base().join("log")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).filter(|v| v["words"].as_str().is_some_and(|w| w.contains(piece))).collect() }
fn alive(pid: u64) -> bool { Command::new("ps").args(["-p", &pid.to_string()]).stdout(Stdio::null()).status().unwrap().success() }
fn wait(what: &str, ok: impl Fn() -> bool) { let start = Instant::now(); while !ok() { assert!(start.elapsed() < Duration::from_secs(25), "no llegó: {what}"); std::thread::sleep(Duration::from_millis(30)); } }

/// Only does something in the process that is going to be killed.
#[test]
fn other_bruh() {
    let Some(home) = std::env::var_os("VUELO_CASA").map(PathBuf::from) else { return };
    base();
    let desk = open(&home);
    let id = desk.read(|s| s.chats.first().map(|c| c.id.clone())).unwrap_or_else(|| chat(&desk, &home, if std::env::var_os("VUELO_LEE").is_some() { Access::Read } else { Access::Auto }));
    desk.send(&id, &std::env::var("VUELO_DICE").unwrap());
    if let Ok(more) = std::env::var("VUELO_COLA") { desk.hold(&id, &more); }
    std::thread::sleep(Duration::from_secs(60));
}
/// Another Bruh is asked that, and killed as soon as what it had done is written down. It gives back the number of its client.
fn fall(home: &Path, words: &str, more: &[(&str, &str)]) -> u64 {
    let mut other = Command::new(std::env::current_exe().unwrap()).args(["--exact", "other_bruh", "--nocapture"]).env("VUELO_BASE", base()).env("VUELO_CASA", home).env("VUELO_DICE", words).envs(more.iter().copied()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    wait("el diario", || flights(home).iter().any(|f| f["draft"] == "Zzz" && f["session"].is_string() && f["pid"].is_u64()));
    let pid = flights(home)[0]["pid"].as_u64().unwrap();
    other.kill().unwrap();
    other.wait().unwrap();
    pid
}

#[test]
fn a_fall_goes_on_by_itself_where_it_was() {
    let home = home("cae");
    let pid = fall(&home, "lista\nduerme uno", &[("VUELO_COLA", "di lo que esperaba")]);
    let session = flights(&home)[0]["session"].as_str().unwrap().to_owned();
    assert!(alive(pid), "el cliente se quedó huérfano");
    let desk = open(&home);
    let cut = items(&desk);
    assert_eq!(cut.iter().map(|i| (i.mine, i.part, i.cut)).collect::<Vec<_>>(), [(true, false, false), (false, true, false), (false, false, true)]);
    assert_eq!((cut[1].steps.len(), cut[1].text.as_str(), cut[2].failed), (1, "Zzz", false), "lo que ya había hecho no se pierde");
    desk.revive();
    until(&desk, "que siga y atienda lo que esperaba", |s| s.live.is_empty() && s.queue.is_empty() && s.chats[0].items.last().is_some_and(|i| i.text == "lo que esperaba"));
    assert!(!alive(pid), "dos no pueden estar en la misma sesión");
    let all = items(&desk);
    assert!(all[3].mine && all[3].auto && all[4].text.starts_with("retomo: 1. lista\nduerme uno"), "{:?}", all[4].text);
    let run = told("duerme uno").pop().unwrap();
    let args: Vec<&str> = run["args"].as_array().unwrap().iter().filter_map(|a| a.as_str()).collect();
    assert_eq!(args.iter().position(|a| *a == "--resume").map(|n| args[n + 1]), Some(session.as_str()), "en su misma sesión");
    assert!(run["words"].as_str().unwrap().contains("Bruh se cerró o falló"));
    desk.save();
    assert!(flights(&home).is_empty(), "al acabar no queda nada escrito");
    desk.close();
    // And it is not gone on with again.
    let again = open(&home);
    again.revive();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(again.read(|s| (s.live.len(), s.chats[0].items.len())), (0, all.len()));
}
/// Half of a change is the worst place to stay: what it had done until the fall is seen, and is taken back like any answer.
#[test]
fn what_a_cut_turn_had_changed_is_undone() {
    let home = home("deshace");
    fs::write(home.join("proyecto/antes.txt"), "mío\n").unwrap();
    let first = open(&home);
    first.prefer(|p| p.revive = false);
    first.close();
    fall(&home, "escribe a.txt uno\nescribe antes.txt suyo\nduerme tres", &[]);
    let desk = open(&home);
    desk.revive();
    until(&desk, "sus cambios", |s| s.chats[0].items.iter().any(|i| i.changes.is_some()));
    let cut = items(&desk).pop().unwrap();
    let changes = cut.changes.clone().unwrap();
    assert_eq!((cut.cut, changes.mixed, changes.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>()), (true, false, vec!["a.txt", "antes.txt"]));
    let id = desk.read(|s| s.chats[0].id.clone());
    assert_eq!(desk.undo(&id, &cut.id).unwrap(), 2);
    assert_eq!((home.join("proyecto/a.txt").exists(), fs::read_to_string(home.join("proyecto/antes.txt")).unwrap()), (false, "mío\n".into()));
    desk.close();
}
#[test]
fn closing_leaves_it_half_way_and_opening_goes_on() {
    let home = home("cierra");
    let desk = open(&home);
    let id = chat(&desk, &home, Access::Auto);
    desk.send(&id, "di hola");
    until(&desk, "hola", |s| s.live.is_empty() && s.chats[0].items.len() == 2);
    desk.send(&id, "duerme dos");
    until(&desk, "Zzz", |s| s.live.get(&id).is_some_and(|l| l.draft == "Zzz"));
    desk.close();
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(items(&desk).len(), 3, "cerrar no escribe un «Detenido.»");
    assert!(flights(&home).iter().any(|f| f["quit"] == true && f["stopped"] == false));
    let desk = open(&home);
    desk.revive();
    until(&desk, "que siga", |s| s.live.is_empty() && s.chats[0].items.last().is_some_and(|i| i.text.starts_with("retomo: 1. duerme dos")));
    let run = told("1. duerme dos").pop().unwrap();
    assert!(!run["words"].as_str().unwrap().contains("Antes en esta conversación"), "su sesión ya sabe lo de antes");
    desk.close();
}
#[test]
fn it_waits_for_the_user_when_it_should() {
    // He does not want it: a button, and what was waiting is his again.
    let one = home("apagado");
    let desk = open(&one);
    desk.prefer(|p| p.revive = false);
    desk.close();
    fall(&one, "duerme tres", &[("VUELO_COLA", "di después")]);
    let desk = open(&one);
    desk.revive();
    std::thread::sleep(Duration::from_millis(500));
    let id = desk.read(|s| s.chats[0].id.clone());
    assert!(desk.was_cut(&id) && desk.read(|s| s.live.is_empty() && s.queue.is_empty() && s.chats[0].news));
    assert_eq!(desk.take_back(&id).iter().map(|e| e.text.clone()).collect::<Vec<_>>(), ["di después"]);
    // Looking at another model does not begin it: saying so does.
    desk.edit(&id, |c| c.engine = Engine::new(Client::Claude, "claude-sonnet-5-6", ""));
    desk.carry_on(&id);
    assert!(desk.was_cut(&id));
    desk.pick_up(&id);
    until(&desk, "que siga", |s| s.live.is_empty() && s.chats[0].items.last().is_some_and(|i| i.text.starts_with("retomo: 1. duerme tres")));
    assert!(!desk.was_cut(&id));
    desk.close();
    // It fell with it several times: it may be what makes it fall. And what is old may no longer be wanted.
    for (name, change) in [("terco", ("tries", serde_json::json!(3))), ("viejo", ("seen", serde_json::json!(now() - 200_000.0))), ("detenido", ("stopped", serde_json::json!(true)))] {
        let home = home(name);
        fall(&home, "duerme cuatro", &[]);
        let at = fs::read_dir(home.join("en-curso")).unwrap().next().unwrap().unwrap().path();
        let mut flight = flights(&home).remove(0);
        flight[change.0] = change.1;
        fs::write(&at, flight.to_string()).unwrap();
        let desk = open(&home);
        desk.revive();
        std::thread::sleep(Duration::from_millis(400));
        assert!(desk.read(|s| s.live.is_empty() && s.chats[0].items.last().unwrap().cut), "{name}");
        desk.close();
    }
}
/// It falls again before it could go on, and again while it does: nothing is said twice nor lost.
#[test]
fn several_falls_add_up() {
    let home = home("varias");
    fall(&home, "duerme cinco", &[]);
    drop(open(&home));
    let desk = open(&home);
    desk.save();
    assert_eq!((items(&desk).iter().filter(|i| i.cut).count(), flights(&home).len()), (1, 1), "abrir otra vez no lo cuenta dos veces");
    let id = desk.read(|s| s.chats[0].id.clone());
    desk.edit(&id, |c| c.items.last_mut().unwrap().text.push(' '));
    desk.revive();
    until(&desk, "que siga", |s| s.live.is_empty() && s.chats[0].items.last().is_some_and(|i| i.text.starts_with("retomo: 1. duerme cinco")));
    desk.close();
}
/// A review could only look, in a conversation that may change things: going on it still only looks.
#[test]
fn what_could_only_look_still_only_looks() {
    let home = home("mira");
    let desk = open(&home);
    let id = chat(&desk, &home, Access::Auto);
    desk.send_reading(&id, "duerme seis", vec![]);
    until(&desk, "Zzz", |s| s.live.get(&id).is_some_and(|l| l.draft == "Zzz"));
    desk.close();
    let desk = open(&home);
    desk.revive();
    until(&desk, "que siga", |s| s.live.is_empty() && s.chats[0].items.last().is_some_and(|i| i.text.starts_with("retomo")));
    let runs = told("duerme seis");
    let mode = |v: &serde_json::Value| { let a = v["args"].as_array().unwrap(); a.iter().position(|x| x == "--permission-mode" || x == "--disallowedTools").map(|n| a[n + 1].clone()) };
    assert_eq!((runs.len(), mode(&runs[0])), (2, mode(&runs[1])));
    desk.close();
}
/// What Bruh asked himself is said again as it was: there is nobody it is owed to.
#[test]
fn a_goal_goes_on_being_one() {
    let home = home("objetivo");
    let desk = open(&home);
    let id = chat(&desk, &home, Access::Auto);
    desk.aim(&id, "que duerma\nduerme siete", "", 5);
    until(&desk, "Zzz", |s| s.live.get(&id).is_some_and(|l| l.draft == "Zzz"));
    desk.close();
    let desk = open(&home);
    assert_eq!(desk.read(|s| s.chats[0].goal.as_ref().unwrap().state), bruh_core::goal::State::Active);
    desk.revive();
    until(&desk, "que siga", |s| s.live.get(&id).is_some_and(|l| l.draft == "Zzz"));
    // What the user asked was owed and got its answer; the goal goes on, and this turn is one that Bruh began.
    let asked = items(&desk).last().unwrap().text.clone();
    assert!(items(&desk).iter().any(|i| i.text.starts_with("retomo")) && asked.starts_with("Sigue con el objetivo"), "{asked}");
    desk.close();
    let desk = open(&home);
    desk.revive();
    until(&desk, "que siga otra vez", |s| s.live.get(&id).is_some_and(|l| l.draft == "Zzz"));
    let run = told("duerme siete").pop().unwrap();
    assert!(run["args"].to_string().contains("--resume") && run["words"].as_str().unwrap().contains("Bruh se cerró o falló"), "{run}");
    assert_eq!(items(&desk).last().unwrap().text, asked, "se dice tal como era");
    desk.close();
}
/// Called from a conversation, it goes on there, with the session of that place.
#[test]
fn an_agent_in_a_conversation_goes_on_there() {
    let home = home("asiento");
    let desk = open(&home);
    desk.put_agent(Profile { id: "a1".into(), name: "revisor".into(), client: Client::Claude, model: "claude-opus-5-6".into(), folder: Some(home.join("proyecto").to_string_lossy().into()), ..Profile::default() }).unwrap();
    let chat = desk.start(New::default());
    desk.assign(&chat, "duerme nueve", &["a1".into()], vec![], None);
    let here = bruh_core::crew::seat("a1", &chat);
    until(&desk, "Zzz", |s| s.crew.live.get(&here).is_some_and(|r| r.draft == "Zzz"));
    desk.close();
    std::thread::sleep(Duration::from_millis(400));
    let desk = open(&home);
    assert!(desk.was_cut(&format!("{ASKS}{here}")) && !desk.was_cut(&format!("{ASKS}a1")));
    desk.revive();
    until(&desk, "que conteste en el hilo", |s| s.crew.live.is_empty() && s.chat(&chat).is_some_and(|c| c.items.last().is_some_and(|i| i.text.starts_with("retomo: 1. duerme nueve"))));
    assert!(told("1. duerme nueve").pop().unwrap()["args"].to_string().contains("--resume"));
    desk.close();
}
#[test]
fn an_agent_goes_on_too() {
    let home = home("agente");
    let desk = open(&home);
    desk.put_agent(Profile { id: "a1".into(), name: "revisor".into(), client: Client::Claude, model: "claude-opus-5-6".into(), can_edit: true, folder: Some(home.join("proyecto").to_string_lossy().into()), ..Profile::default() }).unwrap();
    let id = desk.read(|s| s.crew.members[0].profile.id.clone());
    desk.agent_say(&id, "duerme ocho", vec![], None);
    until(&desk, "Zzz", |s| s.crew.live.get(&id).is_some_and(|r| r.draft == "Zzz"));
    desk.close();
    std::thread::sleep(Duration::from_millis(400));
    let desk = open(&home);
    assert!(desk.was_cut(&format!("{ASKS}{id}")));
    desk.revive();
    until(&desk, "que siga", |s| s.crew.live.is_empty() && s.crew.members[0].items.last().is_some_and(|i| i.text.starts_with("retomo: 1. duerme ocho")));
    assert!(told("1. duerme ocho").pop().unwrap()["args"].to_string().contains("--resume"));
    desk.save();
    assert!(flights(&home).is_empty());
    desk.close();
}
/// An automation has its next time: it does not go on, and it is said once in the chat of its agent.
#[test]
fn an_automation_that_was_cut_is_told() {
    let home = home("rutina");
    let desk = open(&home);
    desk.put_agent(Profile { id: "a1".into(), name: "revisor".into(), client: Client::Claude, model: "claude-opus-5-6".into(), folder: Some(home.join("proyecto").to_string_lossy().into()), ..Profile::default() }).unwrap();
    desk.routine(bruh_core::routine::Routine { id: "r1".into(), name: "Gastos".into(), prompt: "duerme siete".into(), agent: "a1".into(), ..Default::default() });
    desk.run_routine("r1");
    let there = bruh_core::crew::spot("a1", "r1");
    until(&desk, "Zzz", |s| s.crew.live.get(&there).is_some_and(|r| r.draft == "Zzz"));
    desk.close();
    std::thread::sleep(Duration::from_millis(400));
    // The second time it is already told.
    for _ in 0..2 {
        let desk = open(&home);
        desk.revive();
        let left = desk.read(|s| s.crew.members[0].items.clone());
        assert!(left.len() == 1 && left[0].failed && !left[0].mine && left[0].ran.as_ref().is_some_and(|r| r.id == "r1" && r.name == "Gastos"), "{left:?}");
        assert!(!desk.was_cut(&format!("{ASKS}a1")) && !desk.running("r1"));
        desk.save();
        desk.close();
        std::thread::sleep(Duration::from_millis(400));
    }
}
/// One asked another and Bruh closed: both go on, and the answer still finds who asked. If the other cannot go on, that is said.
#[test]
fn what_an_agent_asked_another_is_not_lost() {
    for lost in [false, true] {
        let home = home(if lost { "pregunta-perdida" } else { "pregunta" });
        let (desk, project) = (open(&home), home.join("proyecto").to_string_lossy().into_owned());
        for (id, name) in [("a1", "Ana"), ("b1", "Beto")] { desk.put_agent(Profile { id: id.into(), name: name.into(), client: Client::Claude, model: "claude-opus-5-6".into(), folder: Some(project.clone()), ..Profile::default() }).unwrap(); }
        desk.agent_say("a1", "duerme diez", vec![], None);
        until(&desk, "que Ana trabaje", |s| s.crew.live.get("a1").is_some_and(|r| r.draft == "Zzz"));
        let asks = desk.clone();
        let waits = std::thread::spawn(move || asks.ask_agent("agente:a1", &serde_json::json!({"agent": "Beto", "message": "duerme hallazgo-beto"})));
        until(&desk, "que Beto trabaje", |s| s.crew.live.get("b1").is_some_and(|r| r.draft == "Zzz"));
        desk.close();
        assert!(waits.join().unwrap().is_err());
        std::thread::sleep(Duration::from_millis(600));
        let of = |who: &str| flights(&home).into_iter().find(|f| f["who"] == who).unwrap();
        assert_eq!((of("agente:a1")["asked"].as_array().unwrap().len(), of("agente:b1")["asked"].is_null()), (1, true));
        if lost { let mut flight = of("agente:b1"); flight["tries"] = serde_json::json!(9); fs::write(home.join("en-curso/agente-b1.json"), flight.to_string()).unwrap(); }
        let desk = open(&home);
        desk.revive();
        until(&desk, "que Ana cierre", |s| s.crew.live.is_empty() && s.crew.member("a1").unwrap().items.last().is_some_and(|i| !i.mine && !i.cut && i.text.starts_with("cierro")));
        assert!(told("1. duerme diez").iter().any(|v| v["words"].as_str().unwrap().contains(if lost { "Ya contestaron: @Beto" } else { "Aún trabajan: @Beto" })));
        let said = desk.read(|s| s.crew.member("a1").unwrap().items.last().unwrap().text.clone());
        assert_eq!(said.contains("hallazgo-beto"), !lost, "{said}");
        assert_eq!(told("Ya acabaron los agentes").iter().any(|v| v["words"].as_str().unwrap().contains("@Beto no pudo\nBruh se cerró")), lost);
        desk.save();
        // The one that did not go on keeps its button.
        assert_eq!(flights(&home).len(), usize::from(lost));
        desk.close();
    }
}
