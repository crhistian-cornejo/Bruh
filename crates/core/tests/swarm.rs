//! Agents that wait for each other, work in copies of their own, are checked by another and have a limit, with a client that only pretends.
#![cfg(unix)]
use bruh_core::{crew::helpers::State as Helper, desk::*, model::*};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, path::PathBuf, process::Command, sync::{Arc, Once}, time::{Duration, Instant}};

static READY: Once = Once::new();
fn base() -> PathBuf {
    let base = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-swarm-{}", std::process::id()));
    READY.call_once(|| unsafe {
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        for (key, to) in [("FINGIDO_CASA", ""), ("FINGIDO_LOG", "log"), ("BRUH_NATIVE_COPIES", "copias")] { std::env::set_var(key, base.join(to)); }
    });
    base
}
struct Place { desk: Arc<Desk>, project: PathBuf, chat: String }
fn git(at: &PathBuf, args: &[&str]) -> String {
    let ran = Command::new("git").args(["-c", "user.name=a", "-c", "user.email=a@a"]).args(args).current_dir(at).output().unwrap();
    assert!(ran.status.success(), "{args:?} {}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8_lossy(&ran.stdout).trim().into()
}
impl Place {
    /// A conversation at work in a project with git, which is what an agent is launched from.
    fn new(name: &str) -> Place {
        let base = base().join(name);
        let project = base.join(name);
        fs::create_dir_all(&project).unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        fs::write(project.join("LEEME"), "hola\n").unwrap();
        git(&project, &["add", "-A"]);
        git(&project, &["commit", "-qm", "uno"]);
        let desk = Desk::open(base.join("casa"), HashMap::from([(Client::Claude, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude"))]));
        desk.offer_models(vec![(Client::Claude, "claude-opus-5-6".into()), (Client::Claude, "claude-sonnet-5-6".into())]);
        let chat = desk.start(New { project: Some(project.to_string_lossy().into()), apart: false, access: Access::Full, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
        Place { desk, project, chat }
    }
    fn begin(&self) -> &Place {
        self.desk.send(&self.chat, "duerme");
        self.until("que empiece", |s| s.live.get(&self.chat).is_some_and(|l| l.draft == "Zzz"));
        self
    }
    fn until(&self, what: &str, ok: impl Fn(&State) -> bool) { let start = Instant::now(); while !self.desk.read(&ok) { assert!(start.elapsed() < Duration::from_secs(25), "no llegó: {what}"); std::thread::sleep(Duration::from_millis(15)); } }
    fn run(&self, input: Value) -> Result<String, String> { self.desk.run_agents(&self.chat, &input) }
    /// Launches them and waits for all.
    fn all(&self, input: Value) -> Vec<(String, Helper, String)> {
        self.run(input).unwrap();
        self.until("que acaben", |s| s.crew.helpers.of(&self.chat).iter().all(|h| !h.working()));
        self.desk.read(|s| s.crew.helpers.of(&self.chat).iter().map(|h| (h.name.clone(), h.state, h.answer.clone())).collect())
    }
    fn copies(&self) -> usize { git(&self.project, &["worktree", "list"]).lines().count() - 1 }
}
fn told(piece: &str) -> Vec<String> { fs::read_to_string(base().join("log")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| v["words"].as_str().map(str::to_owned)).filter(|w| w.contains(piece)).collect() }

#[test]
fn one_waits_for_what_another_finds() {
    let p = Place::new("espera");
    p.begin();
    let done = p.all(json!({"background": true, "tasks": [{"name": "Resumen", "task": "di todo junto", "after": ["buscar", "Medir"]}, {"name": "Buscar", "task": "tarda 0.6\ndi hallazgo-uno"}, {"name": "Medir", "task": "di medida-dos"}]}));
    assert!(done.iter().all(|d| d.1 == Helper::Done), "{done:?}");
    let asked = told("di todo junto");
    assert_eq!(asked.len(), 1, "se lanzó una sola vez");
    assert!(asked[0].contains("Lo que entregó «Buscar»") && asked[0].contains("hallazgo-uno") && asked[0].contains("medida-dos"), "{}", asked[0]);
    let times = p.desk.read(|s| s.crew.helpers.of(&p.chat).iter().map(|h| (h.started, h.ended.unwrap())).collect::<Vec<_>>());
    assert!(times[0].0 >= times[1].1, "empezó antes de tiempo: {times:?}");
}
#[test]
fn what_cannot_begin_is_said() {
    let p = Place::new("falla");
    p.begin();
    let done = p.all(json!({"background": true, "tasks": [{"name": "Uno", "task": "cuota"}, {"name": "Dos", "task": "di dos", "after": ["Uno"]}, {"name": "Tres", "task": "di tres", "after": ["Dos"]}]}));
    assert_eq!(done.iter().map(|d| d.1).collect::<Vec<_>>(), [Helper::Failed; 3], "{done:?}");
    assert!(done[2].2.contains("necesitaba a «Dos»"), "{}", done[2].2);
    assert!(p.run(json!({"tasks": [{"name": "X", "task": "di x", "after": ["Nadie"]}]})).unwrap_err().contains("no hay ninguno con ese nombre"));
    assert!(p.run(json!({"tasks": [{"name": "A", "task": "di a", "after": ["B"]}, {"name": "B", "task": "di b", "after": ["A"]}]})).unwrap_err().contains("se esperan entre sí"));
    assert_eq!(p.desk.read(|s| s.crew.helpers.of(&p.chat).len()), 3, "lo mal pedido no deja nada a medias");
}
#[test]
fn stopping_one_ends_who_waited_for_it() {
    let p = Place::new("detiene");
    p.begin();
    p.run(json!({"background": true, "tasks": [{"name": "Uno", "task": "duerme"}, {"name": "Dos", "task": "di dos", "after": ["Uno"]}]})).unwrap();
    p.until("su borrador", |s| s.crew.helpers.of(&p.chat)[0].draft == "Zzz");
    assert_eq!(p.desk.read(|s| s.crew.helpers.of(&p.chat)[1].doing()), "Espera a Uno");
    let one = p.desk.read(|s| s.crew.helpers.of(&p.chat)[0].id.clone());
    p.desk.stop_helper(&one);
    p.until("que acaben", |s| s.crew.helpers.of(&p.chat).iter().all(|h| !h.working()));
    assert_eq!(p.desk.read(|s| s.crew.helpers.of(&p.chat)[1].state), Helper::Failed);
}
#[test]
fn each_works_in_its_copy_and_all_comes_back() {
    let p = Place::new("copias");
    // What was loose in the project goes to the copies, and does not come back as if it were theirs.
    fs::write(p.project.join("suelto.txt"), "del usuario\n").unwrap();
    p.desk.set_setup(&p.project.to_string_lossy(), r#"echo "$BRUH_PROJECT_ROOT" > preparado.txt; test "$PWD" = "$BRUH_WORKTREE_PATH""#);
    p.begin();
    let done = p.all(json!({"background": true, "tasks": [{"name": "Uno", "task": "escribe uno.txt 1\nlista", "apart": true}, {"name": "Dos", "task": "escribe dos.txt 2", "apart": true}]}));
    assert!(done.iter().all(|d| d.1 == Helper::Done), "{done:?}");
    assert_eq!((fs::read_to_string(p.project.join("uno.txt")).unwrap().trim(), fs::read_to_string(p.project.join("dos.txt")).unwrap().trim()), ("1", "2"));
    assert!(!p.project.join("preparado.txt").exists(), "lo que escribió la preparación no vuelve");
    assert_eq!(p.copies(), 0, "no queda ninguna copia");
    assert!(git(&p.project, &["branch", "--list", "bruh/*"]).is_empty());
    let steps = p.desk.read(|s| s.crew.helpers.of(&p.chat)[0].steps.iter().map(|s| s.output.clone()).collect::<String>());
    assert!(steps.contains("preparado.txt") && steps.contains("suelto.txt") && !steps.contains("dos.txt"), "{steps}");
}
#[test]
fn what_does_not_fit_stays_in_its_copy() {
    let p = Place::new("choque");
    p.begin();
    let done = p.all(json!({"background": true, "tasks": [{"name": "Uno", "task": "escribe LEEME uno", "apart": true}, {"name": "Dos", "task": "escribe LEEME dos", "apart": true}]}));
    let lost: Vec<_> = done.iter().filter(|d| d.2.contains("no entraron en el proyecto")).collect();
    assert_eq!((lost.len(), p.copies()), (1, 1), "{done:?}");
    assert!(["uno", "dos"].contains(&fs::read_to_string(p.project.join("LEEME")).unwrap().trim()));
}
#[test]
fn another_checks_the_work() {
    let p = Place::new("revisa");
    p.begin();
    let done = p.all(json!({"background": true, "tasks": [{"name": "Uno", "task": "escribe uno.txt 1", "review": true}]}));
    assert_eq!(done.iter().map(|d| (d.0.as_str(), d.1)).collect::<Vec<_>>(), [("Uno", Helper::Done), ("Revisar Uno", Helper::Done)]);
    let (writes, model) = p.desk.read(|s| { let h = &s.crew.helpers.of(&p.chat)[1]; (h.writes, h.engine.model.clone()) });
    assert_eq!((writes, model.as_str()), (false, "claude-sonnet-5-6"), "quien revisa solo lee, y no es el que lo hizo");
}
fn rounds(p: &Place) -> (Helper, String, String, u32, usize) { p.desk.read(|s| { let h = &s.crew.helpers.of(&p.chat)[0]; (h.state, h.short.clone(), h.answer.clone(), h.rounds, h.steps.len()) }) }
#[test]
fn it_goes_on_until_its_goal_is_met() {
    let p = Place::new("persigue");
    p.begin();
    p.all(json!({"background": true, "tasks": [{"name": "Uno", "task": "empieza", "goal": "hay tres vueltas"}]}));
    assert_eq!(rounds(&p), (Helper::Done, String::new(), "Vuelta 3".into(), 2, 3), "con lo que hizo en todas");
    let asked = told("Está terminado cuando sea verdad esto: «hay tres vueltas»");
    assert!(asked.len() == 1 && asked[0].contains("Tienes 5 h 0 min"), "{asked:?}");
    // In the session it had, not from the start.
    let log = fs::read_to_string(base().join("log")).unwrap();
    let back: Vec<Value> = log.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|v| v["words"].as_str().is_some_and(|w| w.contains("Sigue hasta que sea verdad esto: «hay tres vueltas»"))).collect();
    assert!(back.len() == 2 && back.iter().all(|v| v["args"].as_array().unwrap().iter().any(|a| a == "--resume")), "{back:?}");
}
#[test]
fn its_word_is_checked_and_a_fall_is_gone_on_with() {
    let p = Place::new("comprueba");
    p.begin();
    p.all(json!({"background": true, "tasks": [{"name": "Uno", "task": "presume", "check": "test \"$(cat vueltas.txt)\" = 4"}]}));
    // Its third round says it is whole and the command says it is not, so there is a fourth.
    assert_eq!(rounds(&p), (Helper::Done, String::new(), "Vuelta 4".into(), 4, 4));
    let p = Place::new("cae");
    p.begin();
    p.all(json!({"background": true, "tasks": [{"name": "Uno", "task": "cae"}]}));
    let (state, short, answer, rounds, _) = rounds(&p);
    assert_eq!((state, short.as_str(), answer.as_str(), rounds), (Helper::Done, "", "Vuelta 3", 3));
}
#[test]
fn a_check_needs_a_yes_and_a_part_that_edits() {
    let p = Place::new("permiso");
    p.begin();
    assert!(p.run(json!({"tasks": [{"name": "Uno", "task": "di x", "check": "true", "edit": false}]})).unwrap_err().contains("solo lee"));
    p.desk.edit(&p.chat, |c| c.access = Access::Ask);
    let (desk, chat) = (p.desk.clone(), p.chat.clone());
    let ran = std::thread::spawn(move || desk.run_agents(&chat, &json!({"tasks": [{"name": "Uno", "task": "di x", "check": "make prueba"}]})));
    p.until("la pregunta", |s| s.approvals.iter().any(|a| a.detail == "make prueba"));
    let ask = p.desk.read(|s| s.approvals[0].id.clone());
    p.desk.decide(&ask, Answer::Deny, false).unwrap();
    assert!(ran.join().unwrap().unwrap_err().contains("no lo permitió"));
    assert!(p.desk.read(|s| s.crew.helpers.of(&p.chat).is_empty()), "sin el sí no empieza nadie");
}
#[test]
fn stopped_between_rounds_it_does_not_begin_again() {
    let p = Place::new("para");
    p.begin();
    p.run(json!({"background": true, "tasks": [{"name": "Uno", "task": "cae"}]})).unwrap();
    p.until("la espera", |s| s.crew.helpers.of(&p.chat)[0].phase.starts_with("Se cortó"));
    let one = p.desk.read(|s| s.crew.helpers.of(&p.chat)[0].id.clone());
    p.desk.stop_helper(&one);
    std::thread::sleep(Duration::from_millis(2_600));
    assert!(rounds(&p).0 == Helper::Stopped && !p.project.join("vueltas.txt").exists());
}
#[test]
fn closing_the_answer_does_not_stop_the_ones_at_work() {
    let p = Place::new("espera-cerrada");
    let items = |p: &Place| p.desk.read(|s| s.chat(&p.chat).unwrap().items.iter().map(|i| (i.mine, i.text.clone())).collect::<Vec<_>>());
    p.desk.send(&p.chat, "tarda 1");
    p.until("que empiece", |s| s.live.get(&p.chat).is_some_and(|l| l.flown_session().is_some()));
    p.run(json!({"background": true, "tasks": [{"name": "Uno", "task": "tarda 4\ndi hallazgo-uno"}, {"name": "Dos", "task": "di hallazgo-dos"}]})).unwrap();
    p.until("que cierre", |s| s.live.get(&p.chat).is_some_and(|l| l.phase == "Espera a sus agentes…"));
    // The user can speak meanwhile, and nobody is stopped for it. A question such as «¿cómo va?» is answered apart: see `quick`.
    p.desk.send(&p.chat, "añade también el índice");
    p.until("que conteste", |s| s.chat(&p.chat).unwrap().items.iter().any(|i| i.text.starts_with("vi: ")));
    assert!(p.desk.read(|s| s.crew.helpers.of(&p.chat)[0].working()));
    p.until("que acabe", |s| !s.live.contains_key(&p.chat));
    let said = items(&p);
    assert_eq!(said.iter().map(|i| i.1.as_str()).collect::<Vec<_>>(), ["tarda 1", "Hecho", "añade también el índice", "vi: añade también el índice", "recogido: hallazgo-uno"], "{said:?}");
    let kept = p.desk.read(|s| s.chat(&p.chat).unwrap().items.last().unwrap().helpers.iter().map(|h| h.state).collect::<Vec<_>>());
    assert_eq!(kept, [Helper::Done; 2]);
}
#[test]
fn stopping_who_waits_stops_them_all() {
    let p = Place::new("espera-parada");
    p.desk.send(&p.chat, "tarda 1");
    p.until("que empiece", |s| s.live.get(&p.chat).is_some_and(|l| l.flown_session().is_some()));
    p.run(json!({"background": true, "tasks": [{"name": "Uno", "task": "duerme"}]})).unwrap();
    p.until("que cierre", |s| s.live.get(&p.chat).is_some_and(|l| l.phase == "Espera a sus agentes…"));
    p.desk.stop(&p.chat);
    p.until("que acabe", |s| !s.live.contains_key(&p.chat));
    let (last, first) = p.desk.read(|s| { let c = s.chat(&p.chat).unwrap(); (c.items.last().unwrap().clone(), c.items[1].text.clone()) });
    assert_eq!((first.as_str(), last.helpers[0].state), ("Hecho", Helper::Stopped), "lo dicho queda, y no se repite: {}", last.text);
    assert!(last.text != "Hecho");
}
#[test]
fn a_task_does_not_pass_its_limit() {
    let p = Place::new("tope");
    p.desk.prefer(|s| s.crew_cap = 1);
    p.begin();
    // The pretend client says it has ninety thousand in its head: over any small limit. A bigger wish of the model does not lift the one of the user.
    let done = p.all(json!({"background": true, "budget": 900, "tasks": [{"name": "Uno", "task": "tarda 0.2\ndi uno"}, {"name": "Dos", "task": "di dos", "after": ["Uno"]}]}));
    let spent = p.desk.read(|s| s.crew.helpers.spending(&p.chat));
    assert_eq!(spent.1, Some(1_000));
    if spent.0 >= 1_000 { assert_eq!(done[1].1, Helper::Stopped, "{done:?}"); assert!(done[1].2.contains("tope de gasto")); } else { panic!("el fingido gastó {}", spent.0); }
}
#[test]
fn a_script_of_the_repository_asks_first() {
    let p = Place::new("guion");
    fs::create_dir_all(p.project.join(".bruh")).unwrap();
    fs::write(p.project.join(".bruh/preparar.sh"), "echo listo > \"$BRUH_PROJECT_ROOT/../corrio.txt\"\n").unwrap();
    git(&p.project, &["add", "-A"]);
    git(&p.project, &["commit", "-qm", "guion"]);
    let ran = p.project.join("../corrio.txt");
    let begin = |answer: Answer| {
        let chat = p.desk.start(New { project: Some(p.project.to_string_lossy().into()), apart: true, access: Access::Auto, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
        p.desk.send(&chat, "di hola");
        let start = Instant::now();
        while p.desk.read(|s| s.live.contains_key(&chat)) {
            assert!(start.elapsed() < Duration::from_secs(25));
            if let Some(ask) = p.desk.read(|s| s.approvals.first().map(|a| (a.id.clone(), a.detail.clone()))) { assert!(ask.1.contains("corrio.txt")); p.desk.decide(&ask.0, answer.clone(), false).unwrap(); return (chat, true); }
            std::thread::sleep(Duration::from_millis(10));
        }
        (chat, false)
    };
    let over = |chat: &str| p.until("que acabe", |s| !s.live.contains_key(chat));
    let (chat, asked) = begin(Answer::Deny);
    over(&chat);
    assert!(asked && !ran.exists(), "un no es un no");
    let (chat, asked) = begin(Answer::Allow);
    over(&chat);
    assert!(asked && ran.exists());
    fs::remove_file(&ran).unwrap();
    let (chat, asked) = begin(Answer::Deny);
    over(&chat);
    assert!(!asked && ran.exists(), "el mismo guion no se vuelve a preguntar");
    fs::write(p.project.join(".bruh/preparar.sh"), "echo otro; : corrio.txt\n").unwrap();
    git(&p.project, &["commit", "-qam", "otro"]);
    assert!(begin(Answer::Deny).1, "si cambia, se pregunta otra vez");
}

#[test]
fn swarm_enforces_concurrency_queue_end_to_end() {
    let p = Place::new("swarm-cola");
    p.desk.edit(&p.chat, |c| {
        c.swarm = Some(bruh_core::crew::swarm::Swarm {
            active: true,
            approved: true,
            goal: "Barrido en olas".into(),
            max_concurrent: 2,
            max_total: 8,
            budget: 0,
            ..Default::default()
        });
    });
    p.begin();
    let msg = p.run(json!({
        "background": true,
        "tasks": [
            {"name": "W1", "task": "tarda 0.8\ndi r1"},
            {"name": "W2", "task": "tarda 0.8\ndi r2"},
            {"name": "W3", "task": "tarda 0.2\ndi r3"},
            {"name": "W4", "task": "tarda 0.2\ndi r4"}
        ]
    })).unwrap();
    assert!(msg.contains("en cola"), "{msg}");
    // While W1 and W2 run, W3 and W4 remain queued and concurrency never exceeds 2.
    let (running, queued, _, _) = p.desk.read(|s| s.crew.helpers.counts(&p.chat));
    assert!(running <= 2 && queued >= 2, "running={running} queued={queued}");
    p.until("que acaben todos", |s| s.crew.helpers.of(&p.chat).iter().all(|h| !h.working()));
    let states: Vec<_> = p.desk.read(|s| s.crew.helpers.of(&p.chat).iter().map(|h| h.state).collect());
    assert_eq!(states, [Helper::Done; 4]);
}

#[test]
fn swarm_coalesces_routine_siblings_and_fast_paths_urgent_failures() {
    // 1. Routine siblings finishing 0.3s apart coalesce into a single wake with coalescing telemetry.
    let p = Place::new("swarm-coalesce");
    p.desk.edit(&p.chat, |c| {
        c.swarm = Some(bruh_core::crew::swarm::Swarm {
            active: true,
            approved: true,
            goal: "Coalescencia".into(),
            max_concurrent: 4,
            budget: 0,
            coalesce_ms: 1_200,
            coalesce_max_ms: 2_500,
            ..Default::default()
        });
    });
    p.begin();
    let out = p.run(json!({
        "tasks": [
            {"name": "Rapido1", "task": "tarda 0.1\ndi ok1"},
            {"name": "Rapido2", "task": "tarda 0.4\ndi ok2"},
            {"name": "Lento", "task": "tarda 4.0\ndi ok3"}
        ]
    })).unwrap();
    assert!(out.contains("Lote coalescido: 2"), "{out}");
    assert!(out.contains("Rapido1") && out.contains("Rapido2") && out.contains("Siguen trabajando: Lento"), "{out}");
    let (turns, workers) = p.desk.read(|s| {
        let sw = s.chat(&p.chat).unwrap().swarm.as_ref().unwrap();
        (sw.coalesced_turns, sw.coalesced_workers)
    });
    assert!(turns >= 1 && workers >= 2, "turns={turns} workers={workers}");
    // Stop Lento so test finishes fast.
    let lento_id = p.desk.read(|s| s.crew.helpers.of(&p.chat)[2].id.clone());
    p.desk.stop_helper(&lento_id);

    // 2. Urgent failure skips the 4s coalescing hold immediately.
    let p2 = Place::new("swarm-urgente");
    p2.desk.edit(&p2.chat, |c| {
        c.swarm = Some(bruh_core::crew::swarm::Swarm {
            active: true,
            approved: true,
            goal: "Urgente".into(),
            max_concurrent: 4,
            budget: 0,
            coalesce_ms: 4_000,
            coalesce_max_ms: 6_000,
            ..Default::default()
        });
    });
    p2.begin();
    let started = Instant::now();
    let out2 = p2.run(json!({
        "tasks": [
            {"name": "Falla", "task": "cuota"},
            {"name": "Lento", "task": "tarda 5.0\ndi nunca"}
        ]
    })).unwrap();
    let elapsed = started.elapsed();
    assert!(elapsed < Duration::from_millis(2_500), "urgent failure waited too long: {elapsed:?}");
    assert!(out2.contains("Despertar inmediato") && out2.contains("Falla"), "{out2}");
    let lento2 = p2.desk.read(|s| s.crew.helpers.of(&p2.chat)[1].id.clone());
    p2.desk.stop_helper(&lento2);
}

#[test]
fn swarm_requires_approval_before_spend_and_runs_blind_verification_without_finder_notes() {
    let p = Place::new("swarm-ciega");
    p.desk.edit(&p.chat, |c| {
        c.swarm = Some(bruh_core::crew::swarm::Swarm {
            active: true,
            approved: false,
            goal: "Verificar ciegamente".into(),
            max_concurrent: 2,
            budget: 0,
            blind_verify: true,
            ..Default::default()
        });
    });
    p.begin();

    // First attempt: user denies the Swarm approval card -> 0 helpers created.
    let (desk, chat) = (p.desk.clone(), p.chat.clone());
    let denied = std::thread::spawn(move || desk.run_agents(&chat, &json!({
        "background": true,
        "tasks": [{"name": "Finder", "task": "di hallazgo-secreto-xyz", "review": true}]
    })));
    p.until("tarjeta de enjambre", |s| s.approvals.iter().any(|a| a.title.contains("enjambre")));
    let ask_id = p.desk.read(|s| s.approvals[0].id.clone());
    p.desk.decide(&ask_id, Answer::Deny, false).unwrap();
    assert!(denied.join().unwrap().unwrap_err().contains("no aprobó"));
    assert!(p.desk.read(|s| s.crew.helpers.of(&p.chat).is_empty()));

    // Second attempt: user approves -> wave launches and blind verifier sees ZERO finder notes.
    let (desk, chat) = (p.desk.clone(), p.chat.clone());
    let approved = std::thread::spawn(move || desk.run_agents(&chat, &json!({
        "background": true,
        "tasks": [{"name": "Finder", "task": "di hallazgo-secreto-xyz", "review": true}]
    })));
    p.until("tarjeta de enjambre 2", |s| s.approvals.iter().any(|a| a.title.contains("enjambre")));
    let ask_id = p.desk.read(|s| s.approvals[0].id.clone());
    p.desk.decide(&ask_id, Answer::Allow, false).unwrap();
    approved.join().unwrap().unwrap();
    p.until("que acaben finder y verificador", |s| s.crew.helpers.of(&p.chat).iter().all(|h| !h.working()));

    let verifier_prompts = told("VERIFICACIÓN CIEGA INDEPENDIENTE");
    assert_eq!(verifier_prompts.len(), 1, "{verifier_prompts:?}");
    assert!(!verifier_prompts[0].contains("Lo que entregó"), "blind verifier must NOT receive finder notes: {}", verifier_prompts[0]);
    assert_eq!(p.desk.read(|s| s.crew.helpers.of(&p.chat)[0].answer.clone()), "hallazgo-secreto-xyz");
    assert!(p.desk.read(|s| s.chat(&p.chat).unwrap().swarm.as_ref().unwrap().approved));
}
