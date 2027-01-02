//! The whole engine with a client that only pretends, on real folders and a real git.
#![cfg(unix)]
use bruh_core::{desk::*, hand::Extra, goal::State as Goal, model::*, routine::{Routine, When}};
use std::{collections::HashMap, fs, path::PathBuf, process::Command, sync::{Arc, Once}, time::{Duration, Instant}};

struct Place { base: PathBuf, desk: Arc<Desk> }
static READY: Once = Once::new();
fn base() -> PathBuf { std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-desk-{}", std::process::id())) }
impl Place {
    fn new(name: &str) -> Place { Place::with(name, programs()) }
    fn with(name: &str, programs: HashMap<Client, PathBuf>) -> Place {
        READY.call_once(|| unsafe {
            let _ = fs::remove_dir_all(base());
            fs::create_dir_all(base()).unwrap();
            std::env::set_var("FINGIDO_CASA", base());
            std::env::set_var("BRUH_NATIVE_COPIES", base().join("copias"));
            for (k, v) in [("GIT_AUTHOR_NAME", "Bruh"), ("GIT_AUTHOR_EMAIL", "bruh@example.com"), ("GIT_COMMITTER_NAME", "Bruh"), ("GIT_COMMITTER_EMAIL", "bruh@example.com")] { std::env::set_var(k, v); }
        });
        let base = base().join(name);
        let project = base.join("proyecto");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("uno.txt"), "uno\n").unwrap();
        let place = Place { desk: Desk::open(base.join("casa"), programs), base };
        for args in [&["init", "-q", "-b", "main"][..], &["add", "-A"], &["commit", "-qm", "inicio"]] { assert!(Command::new("git").args(args).current_dir(place.project()).status().unwrap().success()); }
        place
    }
    fn project(&self) -> PathBuf { self.base.join("proyecto") }
    fn chat(&self, access: Access, apart: bool) -> String { self.desk.start(New { project: Some(self.project().to_string_lossy().into()), access, apart, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() }) }
    fn get(&self, id: &str) -> Chat { self.desk.read(|s| s.chat(id).cloned().unwrap()) }
    fn until(&self, what: &str, ok: impl Fn(&State) -> bool) {
        let start = Instant::now();
        while !self.desk.read(&ok) { assert!(start.elapsed() < Duration::from_secs(25), "no llegó: {what}\n{:#?}", self.desk.read(|s| s.chats.iter().map(|c| c.items.iter().map(|i| (i.mine, i.text.clone())).collect::<Vec<_>>()).collect::<Vec<_>>())); std::thread::sleep(Duration::from_millis(15)); }
    }
    fn run(&self, id: &str, words: &str) -> Item { self.desk.send(id, words); self.until(words, |s| !s.live.contains_key(id)); self.get(id).items.last().unwrap().clone() }
    /// Answers the card that says somebody else is in the folder.
    fn room(&self, id: &str, choice: &str) {
        self.until("el aviso de la otra conversación", |s| s.approvals.iter().any(|a| a.chat == id));
        let ask = self.desk.read(|s| s.approvals.iter().find(|a| a.chat == id).cloned().unwrap());
        assert!(ask.questions[0].options.iter().any(|o| o.0 == choice), "{ask:?}");
        self.desk.decide(&ask.id, Answer::Chosen(vec![(ask.questions[0].id.clone(), vec![choice.into()])]), false).unwrap();
    }
    fn file(&self, name: &str) -> Option<String> { fs::read_to_string(self.project().join(name)).ok() }
}
fn programs() -> HashMap<Client, PathBuf> { HashMap::from([(Client::Claude, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude"))]) }
/// With ChatGPT too, for what goes from one model to the other.
fn two() -> HashMap<Client, PathBuf> { let mut all = programs(); all.insert(Client::Codex, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/codex")); all }

#[test]
fn a_chat_resumes_the_session_without_keeping_the_client_alive() {
    for client in [Client::Claude, Client::Codex] {
        let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/quedan").join(client.program());
        let p = Place::with(&format!("descansa-{}", client.program()), HashMap::from([(client, program)]));
        let id = p.desk.start(New { project: Some(p.project().to_string_lossy().into()), engine: Engine::new(client, "", ""), ..New::default() });
        let run = |words| {
            let reply = p.run(&id, words);
            let (pid, count) = reply.text.trim().split_once(' ').expect("pid and turn");
            assert_eq!(count, "1", "{client:?}");
            let record = p.base.join(format!("casa/en-marcha/{pid}.json"));
            p.until("client exited", |_| !record.exists());
            (pid.to_owned(), p.get(&id).sessions[0].id.clone())
        };
        let first = run("hola");
        let second = run("sigue");
        assert_ne!(first.0, second.0, "{client:?}");
        assert_eq!(first.1, second.1, "{client:?}");
    }
}

#[test]
fn a_turn_its_changes_and_the_way_back() {
    let p = Place::new("turno");
    let id = p.chat(Access::Auto, false);
    let one = p.run(&id, "escribe uno.txt DOS");
    assert_eq!((one.text.as_str(), one.failed, one.steps.len()), ("Hecho", false, 1));
    let changes = one.changes.clone().unwrap();
    assert_eq!((changes.files.len(), changes.added(), changes.removed(), changes.mixed), (1, 1, 1, false));
    assert!(p.desk.patch(&changes, None).unwrap().contains("+DOS"));
    let c = p.get(&id);
    assert_eq!((c.title.as_str(), c.context, c.news), ("Escribe uno.txt DOS", Some(Head { used: 90015, window: 200000 }), true));
    // What it took is kept with the answer, and it is there after closing.
    assert_eq!(one.spent, [10, 90_000, 5]);
    p.until("guardado", |_| fs::read_to_string(p.base.join("casa/chats").join(format!("{id}.json"))).ok().and_then(|t| serde_json::from_str::<Chat>(&t).ok()).is_some_and(|c| c.items.last().is_some_and(|i| i.spent == one.spent)));
    let session = c.sessions[0].id.clone();
    p.run(&id, "escribe tres.txt x");
    assert_eq!(p.get(&id).sessions[0].id, session, "sigue en la misma sesión");
    // One answer, there and back.
    assert_eq!(p.desk.undo(&id, &one.id).unwrap(), 1);
    assert_eq!((p.file("uno.txt").as_deref(), p.file("tres.txt").as_deref()), (Some("uno\n"), Some("x\n")));
    p.desk.undo(&id, &one.id).unwrap();
    assert_eq!(p.file("uno.txt").as_deref(), Some("DOS\n"));
    // Back to the start, with the files.
    let first = p.get(&id).items[0].id.clone();
    assert_eq!(p.desk.rewind(&id, &first, true).unwrap(), ("escribe uno.txt DOS".into(), 2));
    assert_eq!((p.file("uno.txt").as_deref(), p.file("tres.txt"), p.get(&id).items.len()), (Some("uno\n"), None, 0));
}
/// What was planned can be read before it is accepted, and an answer that is not a plan offers nothing.
#[test]
fn a_plan_is_asked_seen_and_applied() {
    let p = Place::new("plan-entero");
    let id = p.chat(Access::Plan, false);
    let one = p.run(&id, "di Voy a leer el código y con eso dejar un plan.");
    assert!(!one.plan && one.proposal.is_empty(), "anunciarlo no es un plan");
    p.desk.send(&id, "planea el saludo");
    p.until("la pregunta", |s| !s.approvals.is_empty());
    let a = p.desk.read(|s| s.approvals[0].clone());
    p.desk.decide(&a.id, Answer::Chosen(vec![(a.questions[0].id.clone(), vec!["Inglés".into()])]), false).unwrap();
    p.until("el plan", |s| !s.live.contains_key(&id));
    let two = p.get(&id).items.last().unwrap().clone();
    assert!(two.plan && !two.failed && two.proposal.starts_with("# Saludo") && two.proposal.contains("Inglés"), "{two:?}");
    assert_eq!(two.text, format!("Miré el código.\n\n{}", two.proposal), "quien no sabe de planes lo lee en el texto");
    assert!(!two.text.contains("Queda en tus manos"));
    // It is kept, and an old answer without it is still read.
    let kept = serde_json::to_string(&two).unwrap();
    assert_eq!(serde_json::from_str::<Item>(&kept).unwrap().proposal, two.proposal);
    let mut old: serde_json::Value = serde_json::from_str(&kept).unwrap(); old.as_object_mut().unwrap().remove("proposal");
    assert_eq!(serde_json::from_value::<Item>(old).unwrap().proposal, "");
    p.desk.apply(&id, &two.id, Access::Ask);
    p.until("que lo aplique", |s| !s.live.contains_key(&id));
    let c = p.get(&id);
    assert_eq!((c.access, c.items.iter().any(|i| i.plan)), (Access::Ask, false));
    assert_eq!(c.items.iter().find(|i| i.id == two.id).unwrap().proposal, two.proposal, "el plan sigue a la vista");
}
#[test]
fn forks_go_on_from_there() {
    let p = Place::new("bifurca");
    let id = p.chat(Access::Read, false);
    let one = p.run(&id, "hola");
    p.run(&id, "adiós");
    let two = p.desk.fork(&id, &one.id, false).unwrap();
    assert_eq!((p.get(&two).items.len(), p.get(&two).sessions.len()), (2, 0), "a medias no hay sesión que seguir: va con texto");
    let last = p.get(&id).items.last().unwrap().id.clone();
    let three = p.desk.fork(&id, &last, false).unwrap();
    p.run(&three, "sigue");
    assert!(p.get(&three).sessions[0].id.starts_with("rama-") && !p.get(&id).sessions[0].id.starts_with("rama-"));
    assert_eq!(p.get(&id).items.len(), 4);
}
#[test]
fn asks_and_the_phone_answers_the_delicate_ones_too() {
    let p = Place::new("permiso");
    let id = p.chat(Access::Ask, false);
    for (words, delicate) in [("ejecuta cargo test", false), ("ejecuta rm -rf build", true)] {
        p.desk.send(&id, words);
        p.until("permiso", |s| s.approvals.len() == 1);
        let ask = p.desk.read(|s| s.approvals[0].clone());
        assert_eq!((ask.delicate, ask.chat == id, p.desk.read(|s| s.status(&id))), (delicate, true, Status::Waiting));
        p.desk.decide(&ask.id, Answer::Allow, true).unwrap();
        // Only once: what was answered no longer waits.
        assert!(p.desk.decide(&ask.id, Answer::Allow, true).is_err());
        p.until("fin", |s| s.live.is_empty());
        assert_eq!(p.get(&id).items.last().unwrap().text, "permiso: allow");
    }
    // In automatic, what wants out of the sandbox is asked though it is not dangerous. Full access asks nothing.
    let id = p.chat(Access::Auto, false);
    p.desk.send(&id, "ejecuta cargo test");
    p.until("permiso", |s| s.approvals.len() == 1);
    let ask = p.desk.read(|s| s.approvals[0].clone());
    assert!(!ask.delicate);
    p.desk.decide(&ask.id, Answer::Deny, false).unwrap();
    p.until("fin", |s| s.live.is_empty());
    assert_eq!(p.get(&id).items.last().unwrap().text, "permiso: deny");
    let id = p.chat(Access::Full, false);
    assert_eq!(p.run(&id, "ejecuta rm -rf build").text, "permiso: allow");
    // Only looking, nobody is asked: it is a no.
    let id = p.chat(Access::Read, false);
    assert_eq!(p.run(&id, "ejecuta cargo test").text, "permiso: deny");
}
#[test]
fn nothing_runs_while_it_plans() {
    let p = Place::new("plan");
    let id = p.chat(Access::Plan, false);
    let one = p.run(&id, "ejecuta cargo test");
    assert_eq!((one.text.as_str(), one.plan), ("permiso: deny", false), "sin plan no hay nada que aplicar");
}
#[test]
fn a_yes_for_good_is_remembered() {
    #[derive(Default)]
    struct Memory(std::sync::Mutex<Vec<String>>);
    impl bruh_core::clients::Kept for Memory {
        fn command(&self, c: &str) -> bool { self.0.lock().unwrap().iter().any(|k| k == c) }
        fn lasting(&self, _: &str) -> bool { true }
        fn keep(&self, c: &str) { self.0.lock().unwrap().push(c.into()) }
        fn consequence(&self, _: &str) -> String { "Borra archivos para siempre.".into() }
    }
    let p = Place::new("siempre");
    p.desk.keeper(Arc::new(Memory::default()));
    let id = p.chat(Access::Ask, false);
    p.desk.send(&id, "ejecuta swift test");
    p.until("permiso", |s| s.approvals.len() == 1);
    let ask = p.desk.read(|s| s.approvals[0].clone());
    assert!(ask.lasting);
    p.desk.decide(&ask.id, Answer::Always, false).unwrap();
    p.until("fin", |s| s.live.is_empty());
    assert_eq!(p.run(&id, "ejecuta swift test").text, "permiso: allow");
    p.desk.send(&id, "ejecuta rm -rf build");
    p.until("permiso", |s| s.approvals.len() == 1);
    let ask = p.desk.read(|s| s.approvals[0].clone());
    assert_eq!((ask.lasting, ask.reason.as_str()), (false, "Borra archivos para siempre."));
    p.desk.stop(&id);
    p.until("fin", |s| s.live.is_empty());
}
/// One list for everything: what is said in a conversation is known in the others, with a project or without, and by the agents.
#[test]
fn what_is_remembered_is_known_everywhere() {
    #[derive(Default)]
    struct Memory(std::sync::Mutex<Vec<(f64, String)>>);
    impl bruh_core::clients::Kept for Memory {
        fn command(&self, _: &str) -> bool { false }
        fn lasting(&self, _: &str) -> bool { false }
        fn keep(&self, _: &str) {}
        fn consequence(&self, _: &str) -> String { String::new() }
        fn facts(&self) -> Vec<(f64, String)> { self.0.lock().unwrap().clone() }
        fn remember(&self, fact: &str) { self.0.lock().unwrap().push((now(), fact.into())) }
    }
    let p = Place::new("memoria");
    let memory = Arc::new(Memory::default());
    p.desk.keeper(memory.clone());
    let one = p.chat(Access::Auto, false);
    assert_eq!(p.run(&one, "Recuerda que uso zsh").text, "sé: ");
    p.until("guardado", |_| memory.0.lock().unwrap().len() == 1);
    // It is told once more to the session where it was said, for it was kept during that turn, and no more after that.
    assert_eq!(p.run(&one, "qué sabes").text, "sé: Pidió recordar: uso zsh");
    assert_eq!(p.run(&one, "qué sabes").text, "sé: ");
    let two = p.desk.start(New { engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
    assert_eq!(p.run(&two, "qué sabes").text, "sé: Pidió recordar: uso zsh");
}
#[test]
fn takes_what_is_added_and_stops() {
    let p = Place::new("suma");
    let id = p.chat(Access::Auto, false);
    p.desk.send(&id, "espera");
    p.until("Miro", |s| s.live.get(&id).is_some_and(|l| l.draft == "Miro"));
    p.desk.send(&id, "en rojo");
    p.until("fin", |s| s.live.is_empty());
    // Each thing where it happened: what it had said, what was added when it read it, and what it said then.
    let c = p.get(&id);
    let told: Vec<_> = c.items.iter().map(|i| (i.mine, i.part, i.steered, i.text.as_str())).collect();
    assert_eq!(told, [(true, false, false, "espera"), (false, true, false, "Miro"), (true, false, true, "en rojo"), (false, false, false, "vi: en rojo")]);
    assert!(p.desk.read(|s| s.adding.is_empty() && s.queue.is_empty()));
    p.desk.send(&id, "duerme");
    p.until("Zzz", |s| s.live.get(&id).is_some_and(|l| l.draft == "Zzz"));
    // It is not in the conversation until it is read, one can go behind instead, and stopping loses none.
    p.desk.send(&id, "y esto");
    p.desk.send_after(&id, "y al final", vec![], None);
    assert_eq!(p.desk.read(|s| (s.adding[&id][0].text.clone(), s.queue[&id][0].text.clone())), ("y esto".into(), "y al final".into()));
    assert_eq!(p.get(&id).items.last().unwrap().text, "duerme");
    let start = Instant::now();
    p.desk.stop(&id);
    p.until("detenida", |s| s.live.is_empty());
    assert!(start.elapsed() < Duration::from_secs(5) && p.get(&id).items.last().unwrap().failed);
    assert_eq!(p.desk.take_back(&id).iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["y esto", "y al final"]);
    assert!(p.desk.take_back(&id).is_empty() && p.desk.read(|s| s.queue.is_empty() && s.adding.is_empty()));
}
/// A conversation with ChatGPT that runs out of quota just after something was added.
fn runs_out(p: &Place, added: &str) -> String {
    let id = p.chat(Access::Auto, false);
    p.desk.edit(&id, |c| c.engine = Engine::new(Client::Codex, "gpt-6.3-astra", ""));
    p.desk.send(&id, "mejora el chat AGOTA");
    p.until("Miro", |s| s.live.get(&id).is_some_and(|l| l.draft == "Miro"));
    p.desk.send(&id, added);
    id
}
fn to_claude(p: &Place, id: &str) { p.desk.edit(id, |c| c.engine = Engine::new(Client::Claude, "claude-opus-5-6", "")); }
/// Read or not, a message with no answer goes to the model chosen next, and nobody writes it twice.
#[test]
fn another_model_takes_what_was_left_with_no_answer() {
    for (name, added) in [("relevo", "crea los gif"), ("relevo-sin-leer", "crea los gif SINLEER")] {
        let p = Place::with(name, two());
        let id = runs_out(&p, added);
        p.until("sin cuota", |s| s.live.is_empty());
        let c = p.get(&id);
        assert!(c.items.last().unwrap().halted && c.items.iter().any(|i| i.steered && i.text == added), "{:#?}", c.items);
        assert!(p.desk.read(|s| s.adding.is_empty() && s.queue.is_empty()));
        // With the same model nothing starts again.
        p.desk.carry_on(&id);
        assert!(p.desk.read(|s| s.live.is_empty()) && p.get(&id).items.len() == c.items.len());
        to_claude(&p, &id);
        p.desk.carry_on(&id);
        p.until("el relevo", |s| s.live.is_empty() && s.chat(&id).unwrap().items.len() > c.items.len() + 1);
        let last = p.get(&id).items.last().unwrap().clone();
        assert!(!last.failed && last.client == Some(Client::Claude) && last.text.starts_with(&format!("retomo: 1. mejora el chat AGOTA 2. {added}")), "{}", last.text);
        // Once answered it is owed no more.
        p.desk.carry_on(&id);
        assert!(p.desk.read(|s| s.live.is_empty()));
        assert_eq!(p.run(&id, "otra cosa").text, "Hecho");
    }
}
#[test]
fn a_message_written_after_changing_the_model_takes_the_rest_with_it() {
    let p = Place::with("relevo-escrito", two());
    let id = runs_out(&p, "crea los gif");
    p.until("sin cuota", |s| s.live.is_empty());
    to_claude(&p, &id);
    assert_eq!(p.run(&id, "sigue").text, "retomo: 1. mejora el chat AGOTA 2. crea los gif | Miro | sigue");
}
/// It is kept with the conversation, so closing Bruh in between loses nothing.
#[test]
fn what_is_owed_outlives_the_app() {
    let p = Place::with("relevo-cerrar", two());
    let id = runs_out(&p, "crea los gif SINLEER");
    p.until("sin cuota", |s| s.live.is_empty());
    p.desk.close();
    let p = Place { desk: Desk::open(p.base.join("casa"), two()), base: p.base.clone() };
    to_claude(&p, &id);
    p.desk.carry_on(&id);
    p.until("el relevo", |s| s.live.is_empty() && s.chat(&id).unwrap().items.last().unwrap().text.contains("2. crea los gif SINLEER"));
}
/// The model changed while the other still worked: it goes on by itself. What waited for the end is not burnt on the one that has
/// no quota, and goes after.
#[test]
fn the_model_chosen_meanwhile_goes_on_by_itself_and_then_the_queue() {
    let p = Place::with("relevo-solo", two());
    let id = runs_out(&p, "crea los gif");
    p.desk.send_after(&id, "di al final", vec![], None);
    to_claude(&p, &id);
    p.until("todo", |s| s.live.is_empty() && s.queue.is_empty() && s.chat(&id).unwrap().items.last().unwrap().text == "al final");
    let c = p.get(&id);
    assert_eq!(c.items.iter().filter(|i| i.failed).count(), 1);
    assert!(c.items.iter().any(|i| i.text.starts_with("retomo: 1. mejora el chat AGOTA 2. crea los gif")));
}
#[test]
fn the_queue_waits_when_nobody_can_answer() {
    let p = Place::with("cola-espera", two());
    let id = runs_out(&p, "crea los gif");
    p.desk.send_after(&id, "di al final", vec![], None);
    p.until("sin cuota", |s| s.live.is_empty());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(p.desk.read(|s| (s.live.len(), s.queue[&id].len())), (0, 1));
    assert_eq!(p.get(&id).items.iter().filter(|i| i.failed).count(), 1);
}
#[test]
fn a_goal_ends_when_its_check_passes() {
    let p = Place::new("objetivo");
    let id = p.chat(Access::Auto, false);
    p.desk.aim(&id, "Que exista listo.txt", "test -f listo.txt", 5);
    p.until("cumplido", |s| s.live.is_empty() && s.chat(&id).unwrap().goal.as_ref().unwrap().state == Goal::Done);
    let c = p.get(&id);
    assert_eq!((c.goal.as_ref().unwrap().rounds, c.items.len(), c.items[2].auto), (1, 4, true));
    assert!(c.items[2].text.contains("falló") && c.items.iter().filter(|i| !i.mine).all(|i| !i.text.contains("OBJETIVO")));
}
#[test]
fn goes_on_when_the_quota_is_back() {
    let p = Place::new("cuota");
    let id = p.chat(Access::Auto, false);
    p.desk.edit(&id, |c| c.goal = Some(bruh_core::goal::Goal { aim: "Que exista listo.txt".into(), ..Default::default() }));
    p.run(&id, "cuota");
    let c = p.get(&id);
    assert_eq!((c.goal.as_ref().unwrap().state, c.goal.as_ref().unwrap().until), (Goal::Waiting, Some(100.0)));
    assert!(c.items[1].text.contains("agotó su cuota"));
    p.desk.tick(120.0);
    assert!(p.desk.read(|s| s.live.is_empty()));
    p.desk.tick(131.0);
    p.until("vuelve", |s| s.live.is_empty() && s.chat(&id).unwrap().goal.as_ref().unwrap().state == Goal::Done);
    assert_eq!(p.file("listo.txt").as_deref(), Some("sí\n"));
}
/// Three in the same folder: each answer tells all that changed there, and hands over only what it made.
#[test]
fn what_others_make_in_the_same_folder_is_not_handed_over() {
    let p = Place::new("juntas");
    let [a, b, c] = [(); 3].map(|_| p.chat(Access::Auto, false));
    p.desk.send(&a, "escribe a.png 1\ntarda 3\nlista");
    p.until("a.png", |_| p.file("a.png").is_some());
    // This one begins and ends while the first goes on.
    p.desk.send(&b, "escribe b.wav 2");
    p.room(&b, "Seguir en la misma carpeta");
    p.until("b.wav", |s| !s.live.contains_key(&b));
    let short = p.get(&b).items.last().unwrap().clone();
    assert!(p.desk.read(|s| s.live.contains_key(&a)));
    p.desk.send(&c, "escribe c.mp4 3\nescribe c.md 3");
    p.room(&c, "Seguir en la misma carpeta");
    p.until("todas", |s| s.live.is_empty());
    let [first, last] = [&a, &c].map(|id| p.get(id).items.last().unwrap().clone());
    let given = |i: &Item| { let mut all: Vec<String> = bruh_core::outputs::produced(i).iter().map(|f| f.rsplit('/').next().unwrap().to_owned()).collect(); all.sort(); all };
    assert_eq!((given(&first), given(&short), given(&last)), (vec!["a.png".into()], vec!["b.wav".into()], vec!["c.md".into(), "c.mp4".into()]));
    let changes = first.changes.unwrap();
    assert!(changes.mixed && changes.files.len() == 4, "{:?}", changes.files);
    // Alone again, all that is new is its own.
    let alone = p.run(&a, "escribe d.png 4");
    let changes = alone.changes.clone().unwrap();
    assert!(!changes.mixed && changes.made.is_none() && given(&alone) == ["d.png"]);
}
#[test]
fn who_finds_another_at_work_asks_where_to_work() {
    let p = Place::new("aviso");
    let [a, b, c, d] = [(); 4].map(|_| p.chat(Access::Auto, false));
    p.desk.edit(&a, |c| c.title = "La primera".into());
    // Long enough for the two that come after to find it still at work, also in a busy computer.
    p.desk.send(&a, "escribe a.txt 1\ntarda 10\nlista");
    p.until("a.txt", |_| p.file("a.txt").is_some());
    // A question changes nothing, so it is not in the way.
    p.desk.send(&d, "¿qué hace uno.txt?");
    p.until("la pregunta", |s| !s.live.contains_key(&d));
    assert!(p.desk.read(|s| s.approvals.is_empty()));
    // Apart: it begins from what is committed, without what the first has half done.
    p.desk.send(&b, "escribe b.txt 2");
    p.until("el aviso", |s| s.approvals.iter().any(|q| q.chat == b && q.questions[0].text.contains("«La primera»")));
    assert!(p.file("b.txt").is_none() && p.get(&b).copy.is_none(), "nothing is made before the yes");
    p.room(&b, "Crear un worktree");
    p.until("b", |s| !s.live.contains_key(&b));
    let copy = p.get(&b).copy.unwrap();
    assert!(PathBuf::from(&copy.path).join("b.txt").is_file() && !PathBuf::from(&copy.path).join("a.txt").exists() && p.file("b.txt").is_none());
    // The first ends while the card waits: the card goes, and this one works in the folder.
    p.desk.send(&c, "escribe c.txt 3");
    p.until("el aviso", |s| s.approvals.iter().any(|q| q.chat == c));
    p.until("todas", |s| s.live.is_empty() && s.approvals.is_empty());
    assert!(p.get(&c).copy.is_none() && p.file("c.txt").is_some());
}
#[test]
fn two_at_once_in_their_copies() {
    let p = Place::new("copias");
    let (a, b) = (p.chat(Access::Auto, true), p.chat(Access::Auto, true));
    p.desk.send(&a, "escribe a.txt 1");
    p.desk.send(&b, "escribe b.txt 2");
    p.until("las dos", |s| s.live.is_empty() && s.chats.iter().all(|c| c.items.len() == 2));
    for id in [&a, &b] { let c = p.get(id); let changes = c.items[1].changes.clone().unwrap(); assert!(c.copy.is_some() && changes.files.len() == 1 && !changes.mixed); }
    assert_eq!((p.file("a.txt"), p.file("b.txt")), (None, None));
    assert!(p.desk.delete(&a, false).unwrap_err().contains("cambios"));
    let Some(bruh_core::model::Copy { root, branch, .. }) = p.get(&a).copy else { panic!() };
    assert_eq!(p.desk.bring(&a).unwrap(), 1);
    assert_eq!(p.file("a.txt").as_deref(), Some("1\n"));
    // What was brought can be undone from its note.
    // Once brought, nothing is left of the copy: neither its folder nor its branch.
    assert!(p.get(&a).copy.is_none() && !PathBuf::from(&root).exists());
    assert!(Command::new("git").args(["branch", "--list", &branch]).current_dir(p.project()).output().unwrap().stdout.is_empty());
    let note = p.get(&a).items.last().unwrap().id.clone();
    p.desk.undo(&a, &note).unwrap();
    assert_eq!(p.file("a.txt"), None);
    p.desk.undo(&a, &note).unwrap();
    // The next message works in the folder: no other branch comes up by itself.
    p.run(&a, "escribe d.txt 4");
    assert!(p.get(&a).copy.is_none() && p.file("d.txt").as_deref() == Some("4\n"));
    // Asked for, there is a new copy with what was brought.
    p.desk.edit(&a, |c| c.apart = true);
    p.desk.send(&a, "escribe c.txt 3");
    p.until("otra copia", |s| s.live.is_empty() && s.chat(&a).unwrap().copy.is_some());
    let fresh = p.get(&a).copy.unwrap().root;
    assert!(PathBuf::from(&fresh).join("a.txt").exists() && p.file("c.txt").is_none());
    p.desk.delete(&a, true).unwrap();
    assert!(!PathBuf::from(&fresh).exists());
}
#[test]
fn goes_from_one_place_to_another() {
    let p = Place::new("lugares");
    let project = p.project().to_string_lossy().into_owned();
    let git = |args: &[&str]| { let out = Command::new("git").args(args).current_dir(p.project()).output().unwrap(); assert!(out.status.success(), "{args:?}"); String::from_utf8_lossy(&out.stdout).trim().to_owned() };
    git(&["branch", "otra"]);
    let foreign = p.base.join("ajeno");
    git(&["worktree", "add", "-q", "-b", "ajena", &foreign.to_string_lossy()]);
    // With its copy off, it stays in the branch there is.
    let a = p.chat(Access::Auto, false);
    p.run(&a, "escribe a.txt 1");
    assert!(p.get(&a).copy.is_none() && git(&["branch", "--list", "bruh/*"]).is_empty());
    // A branch: what is not committed goes along.
    p.desk.go(&a, &Spot::Branch("otra".into())).unwrap();
    assert_eq!((git(&["branch", "--show-current"]).as_str(), p.file("a.txt").as_deref()), ("otra", Some("1\n")));
    // A worktree of somebody else is worked in, and neither leaving it nor deleting the conversation takes it away.
    p.desk.go(&a, &Spot::Tree(foreign.to_string_lossy().into())).unwrap();
    p.run(&a, "escribe b.txt 2");
    assert!(foreign.join("b.txt").exists() && p.file("b.txt").is_none() && p.get(&a).copy.unwrap().borrowed);
    p.desk.drop_copy(&a, true).unwrap();
    assert!(p.get(&a).copy.is_none() && foreign.join("b.txt").exists());
    // Its own copy stays while it holds work, and going back to it finds it as it was.
    let b = p.chat(Access::Auto, true);
    p.run(&b, "escribe c.txt 3");
    let own = p.get(&b).copy.unwrap();
    p.desk.go(&b, &Spot::Folder).unwrap();
    assert!(PathBuf::from(&own.root).join("c.txt").exists() && p.get(&b).left.len() == 1);
    p.desk.go(&b, &Spot::Tree(own.root.clone())).unwrap();
    let back = p.get(&b);
    assert!(back.left.is_empty() && back.copy.as_ref() == Some(&own));
    // Another one in the same copy does not own it, until its owner is deleted.
    p.desk.go(&a, &Spot::Tree(own.root.clone())).unwrap();
    assert!(p.get(&a).copy.unwrap().borrowed);
    p.desk.delete(&b, true).unwrap();
    assert!(PathBuf::from(&own.root).exists() && !p.get(&a).copy.unwrap().borrowed);
    assert_eq!(p.desk.bring(&a).unwrap(), 1);
    assert!(p.file("c.txt").is_some() && !PathBuf::from(&own.root).exists() && p.get(&a).copy.is_none());
    // An empty one goes away on leaving it.
    let c = p.chat(Access::Auto, true);
    p.run(&c, "hola");
    let empty = p.get(&c).copy.unwrap().root;
    p.desk.go(&c, &Spot::Folder).unwrap();
    assert!(!PathBuf::from(&empty).exists() && p.get(&c).left.is_empty());
    // A new one may begin in a worktree that is there.
    let copy = p.desk.reach(&project, &Spot::Tree(foreign.to_string_lossy().into())).unwrap();
    let d = p.desk.start(New { project: Some(project.clone()), access: Access::Auto, copy, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
    p.run(&d, "escribe e.txt 5");
    assert!(foreign.join("e.txt").exists() && p.file("e.txt").is_none());
    // What would be stepped on is not.
    git(&["add", "-A"]); git(&["commit", "-qm", "todo"]);
    fs::write(p.project().join("uno.txt"), "distinto\n").unwrap();
    git(&["commit", "-qam", "distinto"]);
    fs::write(p.project().join("uno.txt"), "a medias\n").unwrap();
    let why = p.desk.go(&c, &Spot::Branch("main".into())).unwrap_err();
    assert!(why.contains("uno.txt"), "{why}");
    assert_eq!((git(&["branch", "--show-current"]).as_str(), p.file("uno.txt").as_deref()), ("otra", Some("a medias\n")));
    let seen = bruh_core::git::places(&p.project()).unwrap();
    assert!(seen["branch"] == "otra" && seen["branches"].as_array().unwrap().len() == 3 && seen["trees"][0]["branch"] == "ajena", "{seen}");
}
#[test]
fn compares_and_keeps_one() {
    let p = Place::new("compara");
    let engines = [Engine::new(Client::Claude, "claude-opus-5-6", ""), Engine::new(Client::Claude, "claude-sonnet-5-6", "")];
    let all = p.desk.compare(&p.project().to_string_lossy(), "escribe uno.txt {modelo}", &engines, Access::Auto).unwrap();
    p.until("todas", |s| s.live.is_empty() && s.chats.iter().all(|c| c.items.len() == 2));
    assert_eq!(p.desk.keep(&all[1]).unwrap(), 1);
    assert_eq!(p.file("uno.txt").as_deref(), Some("claude-sonnet-5-6\n"));
    assert!(p.get(&all[0]).copy.is_none() && p.get(&all[0]).group.is_none() && p.get(&all[1]).copy.is_none());
}
#[test]
fn says_what_fills_its_head() {
    use bruh_core::{compact::{self, SumUp}, makeup::{self, Fill}};
    let p = Place::new("cabeza");
    let id = p.chat(Access::Read, false);
    p.run(&id, "cuenta");
    let c = p.get(&id);
    // The parts add up to what it holds now, though they were counted before it answered.
    let parts = makeup::of(&c);
    assert_eq!(parts.iter().map(|p| (p.kind, p.tokens)).collect::<Vec<_>>(), [(Fill::System, 12_000), (Fill::Skills, 2_000), (Fill::Messages, 76_015)]);
    assert_eq!((compact::limit(&c, SumUp::Auto), compact::limit(&c, SumUp::At(60))), (167_000, 120_000));
    // It is born leaving it to each client, and what was chosen before stays chosen.
    assert_eq!(p.desk.read(|s| s.prefs.sums()), SumUp::Auto);
    p.desk.prefer(|p| p.autocompact = 90);
    assert_eq!(p.desk.read(|s| s.prefs.sums()), SumUp::At(90));
    p.desk.prefer(|p| p.sum_at(SumUp::At(85)));
    assert_eq!(p.desk.read(|s| s.prefs.sums()), SumUp::At(85));
    p.desk.prefer(|p| p.sum_at(SumUp::Never));
    assert_eq!(p.desk.read(|s| (s.prefs.sums(), s.prefs.autocompact)), (SumUp::Never, 0));
}
/// One from before it was counted, or whose count was lost, is counted on its own and without a message.
#[test]
fn counts_an_old_head_without_a_word() {
    use bruh_core::makeup;
    let p = Place::new("cabeza-vieja");
    let id = p.chat(Access::Read, false);
    p.run(&id, "cuenta");
    let whole = makeup::of(&p.get(&id));
    p.desk.edit(&id, |c| c.makeup = None);
    let before = p.get(&id);
    p.desk.peek_head(&before);
    p.until("recuento", |s| !makeup::of(s.chat(&id).unwrap()).is_empty());
    let after = p.get(&id);
    assert_eq!((makeup::of(&after), after.context, after.items.len(), after.sessions), (whole, before.context, before.items.len(), before.sessions.clone()));
    let start = Instant::now();
    while p.desk.peeking(&id) { assert!(start.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
    // It is asked once for each count, and never while it works.
    p.desk.edit(&id, |c| c.makeup = None);
    p.desk.peek_head(&p.get(&id));
    assert!(!p.desk.peeking(&id));
    assert!(!p.run(&id, "cuenta").failed && !makeup::of(&p.get(&id)).is_empty());
}
#[test]
fn compacts_and_remembers_after_closing() {
    let p = Place::new("resume");
    let id = p.chat(Access::Read, false);
    p.run(&id, "hola");
    p.desk.compact(&id).unwrap();
    p.until("resumen", |s| s.live.is_empty());
    let c = p.get(&id);
    assert_eq!((c.context.unwrap().used, c.items.last().unwrap().text.as_str()), (4000, "Conversación compactada: de 90 a 4 mil tokens"));
    let session = c.sessions[0].id.clone();
    p.run(&id, "otra");
    assert_eq!(p.get(&id).sessions[0].id, session);
    // What git says of the folder is read apart, after the answer.
    p.until("git", |s| s.chat(&id).is_some_and(|c| !c.ship.git.is_null()));
    p.desk.close();
    let again = Desk::open(p.base.join("casa"), programs());
    assert_eq!(again.read(|s| s.chat(&id).cloned().unwrap()), p.get(&id));
}
/// What is left alone is summed up once, just before its cache is lost, and going on is in the same session.
#[test]
fn sums_up_what_nobody_uses() {
    use bruh_core::compact::{IDLE, IDLE_FROM};
    let p = Place::new("quieta");
    let id = p.chat(Access::Read, false);
    p.run(&id, "caché corta");
    assert_eq!(p.get(&id).warm, None, "five minutes are over before anybody is away");
    p.run(&id, "caché larga");
    let read = p.get(&id).warm.expect("it lasts an hour");
    p.desk.edit(&id, |c| (c.context, c.news) = (Some(Head { used: IDLE + 50_000, window: 1_000_000 }), false));
    let (session, said) = (p.get(&id).sessions[0].id.clone(), p.get(&id).items.len());
    p.desk.tick(read + 60.0);
    assert!(p.desk.read(|s| s.live.is_empty()), "somebody may still be reading");
    p.desk.tick(read + 2.0 * 3_600.0);
    assert!(p.desk.read(|s| s.live.is_empty()), "the Mac slept: it is not in the cache any more");
    p.desk.tick(read + IDLE_FROM + 1.0);
    p.until("resumen", |s| s.live.is_empty());
    let c = p.get(&id);
    assert_eq!((c.items.len(), c.items.last().unwrap().text.as_str()), (said + 1, "Conversación compactada mientras no la usabas: de 250 a 4 mil tokens"));
    assert!(c.items.last().unwrap().auto && c.compaction.as_ref().unwrap().auto && !c.news);
    // Not again, though it were as big.
    p.desk.edit(&id, |c| c.context = Some(Head { used: IDLE + 50_000, window: 1_000_000 }));
    p.desk.tick(read + IDLE_FROM + 21.0);
    assert!(p.desk.read(|s| s.live.is_empty()));
    assert!(!p.run(&id, "otra").failed);
    assert_eq!(p.get(&id).sessions[0].id, session);
}
#[test]
fn starts_by_itself() {
    let p = Place::new("sola");
    p.desk.routine(Routine { id: "r".into(), name: "Revisión".into(), prompt: "escribe x.txt 1".into(), project: p.project().to_string_lossy().into(), access: Access::Auto, on: true, when: When::Every { minutes: 5 }, since: 1000.0, ..Routine::default() });
    p.desk.tick(1200.0);
    assert!(p.desk.read(|s| s.chats.is_empty()));
    p.desk.tick(1301.0);
    p.until("sola", |s| s.live.is_empty() && s.chats.len() == 1 && s.chats[0].items.len() == 2);
    let c = p.desk.read(|s| s.chats[0].clone());
    assert!(c.automation.as_deref() == Some("r") && c.copy.is_some() && c.items[0].auto && c.title == "Revisión" && p.file("x.txt").is_none());
}
#[test]
fn a_tool_of_bruh_waits_for_the_user() {
    let p = Place::new("propias");
    let id = p.chat(Access::Auto, false);
    let desk = p.desk.clone();
    let asked = std::thread::spawn(move || desk.ask(Approval { chat: id, title: "¿Pulso Enviar?".into(), delicate: true, ..Approval::default() }));
    p.until("tarjeta", |s| s.approvals.len() == 1);
    let ask = p.desk.read(|s| s.approvals[0].id.clone());
    p.desk.decide(&ask, Answer::Always, true).unwrap();
    assert!(asked.join().unwrap() == Answer::Always && p.desk.read(|s| s.approvals.is_empty()));
}

#[test]
fn a_card_goes_away_with_the_call() {
    let p = Place::new("colgar");
    let id = p.chat(Access::Auto, false);
    let desk = p.desk.clone();
    let asked = std::thread::spawn(move || desk.ask(Approval { id: "llamada:1".into(), chat: id, title: "¿Uso Notas?".into(), ..Approval::default() }));
    p.until("tarjeta", |s| s.approvals.len() == 1);
    p.desk.withdraw("llamada:");
    assert!(asked.join().unwrap() == Answer::Deny);
}
#[test]
fn a_long_request_with_parts_is_shared_out_and_checked() {
    let p = Place::new("reparto");
    let id = p.desk.start(New { project: Some(p.project().to_string_lossy().into()), access: Access::Auto, ..New::default() });
    let one = p.run(&id, "Delega: deja alfa.txt y beta.txt en el proyecto");
    assert_eq!((one.text.as_str(), one.failed), ("Validado: hecho alfa y hecho beta", false));
    assert_eq!(one.helpers.iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["Claude Opus", "Claude Sonnet"]);
    assert_eq!(one.helpers[0].task, "escribe alfa", "a la vista queda su parte, no las reglas");
    assert_eq!(one.changes.clone().unwrap().files.len(), 2);
    assert!(p.get(&id).sessions.is_empty(), "lo repartido no deja sesión que seguir");
    // With a model the user chose, nothing is shared out.
    let other = p.chat(Access::Auto, false);
    assert_eq!(p.run(&other, "Delega: di hola").helpers.len(), 0);
}
/// Remembers the first word of a command, as the hands do.
#[derive(Default)]
struct Heads(std::sync::Mutex<Vec<String>>);
impl bruh_core::clients::Kept for Heads {
    fn command(&self, c: &str) -> bool { self.0.lock().unwrap().iter().any(|k| c.starts_with(k.as_str())) }
    fn lasting(&self, _: &str) -> bool { true }
    fn keep(&self, c: &str) { self.0.lock().unwrap().push(c.split(' ').next().unwrap_or("").into()) }
    fn consequence(&self, _: &str) -> String { String::new() }
}
#[test]
fn a_yes_for_good_answers_what_already_waits_for_it() {
    let p = Place::new("siempre-cola");
    p.desk.keeper(Arc::new(Heads::default()));
    let (one, two, three) = (p.chat(Access::Ask, false), p.chat(Access::Ask, false), p.chat(Access::Ask, false));
    p.desk.send(&one, "ejecuta swift test");
    p.desk.send(&two, "ejecuta swift build");
    p.desk.send(&three, "ejecuta cargo test");
    // A tool of Bruh waits in its own channel, and a dangerous one is never answered for the user.
    let (hands, risky) = (p.desk.clone(), p.desk.clone());
    let own = std::thread::spawn(move || hands.ask(Approval { chat: "x".into(), detail: "swift run".into(), lasting: true, ..Approval::default() }));
    let danger = std::thread::spawn(move || risky.ask(Approval { chat: "x".into(), id: "peligro".into(), detail: "swift borra".into(), lasting: true, delicate: true, ..Approval::default() }));
    p.until("los cinco", |s| s.approvals.len() == 5);
    let ask = p.desk.read(|s| s.approvals.iter().find(|a| a.chat == one).unwrap().id.clone());
    p.desk.decide(&ask, Answer::Always, false).unwrap();
    assert_eq!(own.join().unwrap(), Answer::Allow);
    p.until("quedan dos", |s| s.live.len() == 1 && s.approvals.len() == 2);
    assert_eq!((p.get(&one).items.last().unwrap().text.as_str(), p.get(&two).items.last().unwrap().text.as_str()), ("permiso: allow", "permiso: allow"));
    assert!(p.desk.read(|s| s.approvals.iter().any(|a| a.chat == three) && s.approvals.iter().any(|a| a.id == "peligro")));
    p.desk.decide("peligro", Answer::Deny, false).unwrap();
    assert_eq!(danger.join().unwrap(), Answer::Deny);
    p.desk.stop(&three);
}
#[test]
fn a_question_beside_leaves_the_conversation_as_it_was() {
    let p = Place::new("margen");
    let id = p.chat(Access::Ask, false);
    assert!(p.desk.aside(&id).is_err(), "nothing said yet");
    p.run(&id, "hola");
    p.desk.send(&id, "ejecuta swift test");
    p.until("permiso", |s| s.approvals.len() == 1);
    let before = p.get(&id).items.len();
    let side = p.desk.aside(&id).unwrap();
    // While the first one waits, this one answers.
    p.desk.send(&side, "otra cosa");
    p.until("al margen", |s| !s.live.contains_key(&side));
    let beside = p.get(&side);
    assert_eq!((beside.own().len(), beside.own()[0].text.as_str(), beside.title.as_str()), (2, "otra cosa", "Otra cosa"));
    assert!(!beside.own()[1].failed, "{}", beside.own()[1].text);
    assert_eq!(p.get(&id).items.len(), before);
    p.desk.read(|s| { assert!(s.live.contains_key(&id) && s.talks().all(|c| c.id != side)); assert_eq!(s.asides(&id).count(), 1); });
    p.desk.stop(&id);
    p.until("fin", |s| s.live.is_empty());
    // One from there is beside the same conversation, and on its own it is one more of the list.
    let other = p.desk.aside(&side).unwrap();
    assert_eq!(p.get(&other).aside.unwrap().of, id);
    p.desk.promote(&side).unwrap();
    p.desk.read(|s| assert!(s.talks().any(|c| c.id == side) && s.chat(&side).unwrap().own().len() == before + 2));
    p.desk.delete(&id, true).unwrap();
    p.desk.read(|s| assert!(s.chat(&other).is_none() && s.chat(&side).is_some()));
}
/// A thread is proposed, opened by the user, works by itself and tells what it found in the next turn of its conversation.
#[test]
fn a_thread_goes_by_itself_and_its_report_comes_back() {
    use serde_json::json;
    let p = Place::new("hilos");
    let id = p.chat(Access::Auto, false);
    p.run(&id, "hola");
    let offer = json!({"title": "Arreglar  el\nfoco", "why": "Falla aparte", "task": "di Era el foco.", "apart": false});
    assert!(p.desk.suggest_thread(&id, &offer).is_err(), "sin turno no hay quien proponga");
    p.desk.send(&id, "duerme");
    p.until("trabaja", |s| s.live.get(&id).is_some_and(|l| !l.draft.is_empty()));
    p.desk.suggest_thread(&id, &offer).unwrap();
    // The same again changes it, and more than three is noise.
    p.desk.suggest_thread(&id, &offer).unwrap();
    for t in ["dos", "tres"] { p.desk.suggest_thread(&id, &json!({"title": t, "task": "di x"})).unwrap(); }
    assert!(p.desk.suggest_thread(&id, &json!({"title": "cuatro", "task": "di x"})).is_err());
    assert!(p.desk.suggest_thread(&format!("helper:{id}"), &offer).is_err());
    // Opened while its conversation still works: neither waits for the other.
    let first = p.desk.read(|s| s.offers[&id][0].clone());
    assert_eq!(first.title, "Arreglar el foco");
    let child = p.desk.open_thread(&id, &first.id).unwrap();
    assert_eq!(p.desk.open_thread(&id, &first.id).unwrap(), child, "abierto dos veces es el mismo");
    p.until("el informe", |s| s.chat(&child).unwrap().born.as_ref().is_some_and(|b| b.report == "Era el foco."));
    assert!(p.desk.read(|s| s.live.contains_key(&id)));
    p.desk.stop(&id);
    p.until("fin", |s| s.live.is_empty());
    let c = p.get(&child);
    assert_eq!((c.parent.as_deref(), c.title.as_str(), c.items.len(), c.access), (Some(id.as_str()), "Arreglar el foco", 2, Access::Auto));
    let kept = p.get(&id).items.last().unwrap().offers.clone();
    assert_eq!((kept.len(), kept[0].chat.as_deref()), (3, Some(child.as_str())));
    // It is told once.
    p.run(&id, "hola otra vez");
    assert!(p.get(&child).born.unwrap().heard);
    // What the user starts knows what was said, and a thread has none of its own.
    let own = p.desk.new_thread(&id, "di Visto.", vec![]).unwrap();
    p.until("el suyo", |s| !s.live.contains_key(&own));
    let c = p.get(&own);
    assert!(c.born.as_ref().unwrap().from > 2 && c.items.len() == c.born.as_ref().unwrap().from + 2, "{c:?}");
    assert_eq!(c.items.last().unwrap().text, "Visto.");
    assert!(p.desk.new_thread(&own, "di x", vec![]).is_err());
    assert_eq!(p.desk.read(|s| s.threads(&id).count()), 2);
    // Without its conversation it goes on.
    p.desk.delete(&id, true).unwrap();
    assert_eq!(p.run(&child, "di Sigo.").text, "Sigo.");
}
#[test]
fn archiving_compresses_and_unarchiving_restores_the_conversation() {
    let p = Place::new("archivo");
    let id = p.chat(Access::Auto, false);
    p.run(&id, "hola mundo");
    p.desk.save();
    let home = p.base.join("casa");
    assert!(home.join("chats").join(format!("{id}.json")).is_file());

    let meta = p.desk.archive(&id, false).unwrap();
    assert_eq!(meta.id, id);
    assert!(meta.compressed_bytes > 0);
    assert!(!home.join("chats").join(format!("{id}.json")).is_file());
    assert!(home.join("archivadas").join(format!("{id}.json.gz")).is_file());
    p.desk.read(|s| {
        assert!(s.chat(&id).is_none());
        assert_eq!(s.archived.len(), 1);
    });

    // Read-only preview works without unarchiving.
    let preview = p.desk.read_archived(&id).unwrap();
    assert_eq!(preview.items.len(), 2);
    p.desk.read(|s| assert!(s.chat(&id).is_none()));

    // Survives reopening Desk.
    p.desk.close();
    let reopened = Desk::open(home.clone(), HashMap::new());
    reopened.read(|s| {
        assert!(s.chat(&id).is_none());
        assert_eq!(s.archived.len(), 1);
    });

    // Unarchiving brings it back cleanly and removes the compressed file.
    reopened.unarchive(&id).unwrap();
    assert!(home.join("chats").join(format!("{id}.json")).is_file());
    assert!(!home.join("archivadas").join(format!("{id}.json.gz")).is_file());
    reopened.read(|s| {
        assert_eq!(s.chat(&id).unwrap().items.len(), 2);
        assert!(s.archived.is_empty());
    });

    // Re-archiving and permanently deleting removes it completely.
    reopened.archive(&id, false).unwrap();
    reopened.delete_archived(&id).unwrap();
    assert!(!home.join("archivadas").join(format!("{id}.json.gz")).is_file());
    reopened.read(|s| assert!(s.archived.is_empty()));
}

/// A forced quit leaves no time for anything: what the answer had done until then is there on opening again, and what was still
/// at work does not go on by itself.
#[test]
fn a_cut_in_the_middle_keeps_what_there_was() {
    let p = Place::new("corte");
    let id = p.chat(Access::Auto, false);
    p.run(&id, "di hola");
    p.desk.send(&id, "escribe uno.txt DOS\ntarda 20\nescribe tarde.txt x");
    let kept = p.base.join("casa/en-curso").join(format!("{id}.json"));
    let start = Instant::now();
    // The file of the turn before may still be there, with a step of its own, until the next save: only the work of this one will do.
    let written = || std::fs::read(&kept).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .is_some_and(|f| f["steps"].as_array().is_some_and(|all| all.iter().any(|s| s["detail"].as_str().is_some_and(|d| d.ends_with("uno.txt")))));
    while !written() { assert!(start.elapsed() < Duration::from_secs(10), "no se guardó"); std::thread::sleep(Duration::from_millis(50)); }
    p.desk.save();
    // Another one opens in the same place, as after a crash: this one never got to close.
    let again = Desk::open(p.base.join("casa"), programs());
    let items = again.read(|s| s.chat(&id).unwrap().items.clone());
    let [.., asked, part, cut] = items.as_slice() else { panic!("{items:#?}") };
    assert!(asked.mine && !part.mine && cut.cut && !cut.mine, "{items:#?}");
    assert_eq!((part.steps.len(), part.steps[0].running, part.client), (1, false, Some(Client::Claude)));
    // What is needed to go on stays until it does (`flight`).
    assert!(kept.exists() && again.was_cut(&id));
    // An answer that ended is not given twice.
    assert_eq!(again.read(|s| s.chat(&id).unwrap().items.iter().filter(|i| i.text == "hola").count()), 1);
    p.until("lo que seguía se detuvo", |s| !s.live.contains_key(&id));
    assert_eq!(p.file("tarde.txt"), None);
}

/// Fast mid-turn status questions answer via Haiku without interrupting the main agent or polluting chat items/sidebar author.
#[test]
fn quick_answer_replies_without_interrupting_or_polluting() {
    use bruh_core::quick::QuickKind;
    let p = Place::new("rapido-consulta");
    let id = p.chat(Access::Auto, false);
    p.desk.send(&id, "espera");
    p.until("Miro", |s| s.live.get(&id).is_some_and(|l| l.draft == "Miro"));
    p.desk.send(&id, "¿cómo vas?");
    p.until("respuesta rápida", |s| s.quick.get(&id).is_some_and(|all| all.iter().any(|q| !q.pending && !q.answer.is_empty())));
    p.desk.read(|s| {
        assert!(s.adding.get(&id).is_none_or(Vec::is_empty), "read-only question must not interrupt main agent");
        let q = &s.quick[&id][0];
        assert_eq!((q.kind, q.client, q.model.as_str()), (QuickKind::Answer, Some(Client::Claude), "haiku"));
        assert!(q.answer.contains("Va avanzando") && !q.answer.contains("MODO:"), "{}", q.answer);
        // Main chat history untouched while working.
        assert_eq!(s.chat(&id).unwrap().items.len(), 1);
    });
    // Now send an actual steer so the main turn finishes cleanly; completed read-only Q&A stays tucked on `answer.quick`.
    p.desk.send(&id, "en rojo");
    p.until("fin", |s| !s.live.contains_key(&id));
    let c = p.get(&id);
    let last = c.items.last().unwrap();
    assert_eq!((last.client, last.model.as_str(), last.text.as_str()), (Some(Client::Claude), "claude-opus-5-6", "vi: en rojo"));
    assert_eq!(last.quick.len(), 1, "completed read-only quick answer preserved on final answer item");
    assert!(last.quick[0].answer.contains("Va avanzando") && p.desk.read(|s| !s.quick.contains_key(&id)));
}

/// When Haiku hits quota, fast replies fall back to the next fast provider; when all providers are spent, local snapshot answers immediately.
#[test]
fn quick_answer_falls_back_to_other_provider_and_local_snapshot() {
    let p = Place::with("rapido-respaldo", two());
    let id = p.chat(Access::Auto, false);
    p.desk.send(&id, "duerme");
    p.until("Zzz", |s| s.live.get(&id).is_some_and(|l| l.draft == "Zzz"));
    // Haiku hits quota ("SINCUOTA") -> falls back to Codex fast automatically.
    p.desk.send(&id, "¿cómo vas SINCUOTA?");
    p.until("respaldo codex", |s| s.quick.get(&id).is_some_and(|all| all.iter().any(|q| !q.pending && q.client == Some(Client::Codex))));
    p.desk.read(|s| assert!(s.quick[&id][0].answer.contains("Respaldo rápido de Codex")));
    // Now both Claude (already marked spent!) and Codex ("SINCUOTA_TODO") hit quota -> instant local snapshot fallback!
    p.desk.send(&id, "¿cómo vas SINCUOTA_TODO?");
    p.until("respaldo local", |s| s.quick.get(&id).is_some_and(|all| all.len() == 2 && !all[1].pending));
    p.desk.read(|s| {
        let local = &s.quick[&id][1];
        assert!(local.client.is_none() && !local.answer.is_empty(), "{:?}", local.answer);
    });
    p.desk.stop(&id);
    p.until("detenido", |s| !s.live.contains_key(&id));
    assert!(p.desk.read(|s| !s.quick.contains_key(&id)));
}

/// If a question classified as Inspect turns out to be a request (`MODO: REENVIAR`), it automatically steers into the active turn.
#[test]
fn quick_inspect_promotes_when_model_decides_reenviar() {
    let p = Place::new("rapido-reenvia");
    let id = p.chat(Access::Auto, false);
    p.desk.send(&id, "espera");
    p.until("Miro", |s| s.live.get(&id).is_some_and(|l| l.draft == "Miro"));
    p.desk.send(&id, "¿falta el rojo REENVIAR?");
    p.until("fin", |s| !s.live.contains_key(&id));
    let c = p.get(&id);
    assert!(c.items.iter().any(|i| i.steered && i.text.contains("REENVIAR")), "{:#?}", c.items);
    assert!(c.items.last().unwrap().text.contains("vi:"), "{:#?}", c.items);
}

/// Manual promotion ("Pasar a la tarea") steers a completed read-only quick answer cleanly with no ghost quick card left behind.
#[test]
fn quick_manual_promote_steers_and_cleans_up() {
    let p = Place::new("rapido-promover");
    let id = p.chat(Access::Auto, false);
    p.desk.send(&id, "espera");
    p.until("Miro", |s| s.live.get(&id).is_some_and(|l| l.draft == "Miro"));
    p.desk.send(&id, "¿cómo vas?");
    p.until("respuesta lista", |s| s.quick.get(&id).is_some_and(|all| all.iter().any(|q| !q.pending)));
    let qid = p.desk.read(|s| s.quick[&id][0].id.clone());
    p.desk.promote_quick(&id, &qid);
    p.until("fin", |s| !s.live.contains_key(&id));
    let c = p.get(&id);
    assert!(c.items.iter().any(|i| i.steered && i.text == "¿cómo vas?"), "{:#?}", c.items);
    assert!(c.items.last().unwrap().quick.is_empty(), "promoted item must not duplicate into answer.quick");
    assert!(p.desk.read(|s| !s.quick.contains_key(&id)));
}

/// Regression test for #1: concurrent `save()` and `archive()`/`unarchive()` share the same lock/revision so periodic
/// saves never resurrect an archived chat on disk.
#[test]
fn concurrent_save_never_resurrects_archived_chat() {
    let p = Place::new("save-archive-race");
    let home = p.base.join("casa");
    for round in 0..8 {
        let id = p.chat(Access::Auto, false);
        p.run(&id, &format!("hola ronda {round}"));
        p.desk.edit(&id, |c| c.title = format!("Ronda {round}"));

        let saver_desk = p.desk.clone();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_bg = stop.clone();
        let saver = std::thread::spawn(move || {
            while !stop_bg.load(std::sync::atomic::Ordering::Relaxed) {
                saver_desk.save();
                std::thread::yield_now();
            }
        });

        // What the end of the turn still writes makes it refuse, as it should: then it is asked again.
        let start = Instant::now();
        while let Err(why) = p.desk.archive(&id, false) { assert!(why.contains("cambió mientras") && start.elapsed() < Duration::from_secs(10), "{why}"); std::thread::sleep(Duration::from_millis(20)); }
        // Let the periodic saver run a few more cycles right after archiving.
        std::thread::sleep(Duration::from_millis(20));
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        saver.join().unwrap();
        p.desk.save();

        assert!(!home.join("chats").join(format!("{id}.json")).exists(), "periodic save resurrected archived chat on round {round}");
        assert!(home.join("archivadas").join(format!("{id}.json.gz")).is_file());

        // Unarchive and save again: restored chat must persist cleanly without being deleted by stale `gone`.
        p.desk.unarchive(&id).unwrap();
        p.desk.save();
        assert!(home.join("chats").join(format!("{id}.json")).is_file());
        assert!(!home.join("archivadas").join(format!("{id}.json.gz")).exists());
        p.desk.archive(&id, false).unwrap();
    }
    p.desk.close();
    let reopened = Desk::open(home, HashMap::new());
    reopened.read(|s| {
        assert!(s.chats.is_empty(), "no archived chat should reappear in active chats");
        assert_eq!(s.archived.len(), 8);
    });
}

/// Regression test for #1: if creating `.json.gz` fails, `archive()` must abort BEFORE destructive cleanups
/// (`drop_jobs` and worktree removal).
#[test]
fn archive_prepares_and_validates_gz_before_destructive_cleanups() {
    let p = Place::new("archive-preflight");
    let id = p.chat(Access::Auto, true);
    // Running a turn with `apart = true` creates a real git worktree owned by this chat.
    p.run(&id, "hola");
    p.desk.save();
    let copy_root = PathBuf::from(p.get(&id).copy.expect("chat should own a worktree").root);
    assert!(copy_root.is_dir());

    // Attach a live background job to this conversation.
    p.desk.stand(|s| {
        s.jobs.push(jobs::Job::pretend(&id, "dev-server", "sleep 60", Client::Claude, bruh_core::crew::helpers::State::Working, ""));
    });
    assert_eq!(p.desk.read(|s| s.jobs_of(&id).len()), 1);

    // Block `archivadas/` with a regular file so `archive::pack` fails cleanly.
    let home = p.base.join("casa");
    let _ = fs::remove_dir_all(home.join("archivadas"));
    fs::write(home.join("archivadas"), b"blocker").unwrap();

    assert!(p.desk.archive(&id, false).is_err());
    // Neither the worktree nor the live job nor the chat may have been touched.
    assert!(copy_root.is_dir(), "worktree was removed before .json.gz succeeded");
    assert!(p.get(&id).copy.is_some(), "chat.copy was cleared on failed archive");
    assert_eq!(p.desk.read(|s| s.jobs_of(&id).len()), 1, "background job was dropped before .json.gz succeeded");
    assert!(home.join("chats").join(format!("{id}.json")).is_file());

    // Now unblock `archivadas/`, dirty the worktree, and verify `force = false` fails without writing `.json.gz` or dropping jobs.
    fs::remove_file(home.join("archivadas")).unwrap();
    fs::write(copy_root.join("sucio.txt"), "sin guardar\n").unwrap();
    let why = p.desk.archive(&id, false).unwrap_err();
    assert!(Desk::risky(&why), "expected risky worktree error, got: {why}");
    assert!(!home.join("archivadas").join(format!("{id}.json.gz")).exists(), "no stray .json.gz should remain");
    assert!(copy_root.is_dir());
    assert_eq!(p.desk.read(|s| s.jobs_of(&id).len()), 1);
}

/// Regression test for #2: corrupt `Bundle` archives must fail `unarchive()` without producing an empty chat or deleting the `.json.gz`,
/// and `delete_archived()` must propagate `remove_file` errors.
#[test]
fn unarchive_rejects_corrupt_bundle_without_deleting_gz_and_delete_propagates_errors() {
    let p = Place::new("archive-corrupt");
    let id = p.chat(Access::Auto, false);
    p.run(&id, "contenido valioso");
    p.desk.save();
    p.desk.archive(&id, false).unwrap();

    // Overwrite `.json.gz` with a malformed Bundle envelope (`chat` key present, invalid payload).
    let home = p.base.join("casa");
    let gz_path = bruh_core::archive::entry_path(&home, &id);
    {
        use std::io::Write as _;
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(br#"{"version":1,"chat":"corrupto"}"#).unwrap();
        let bad = enc.finish().unwrap();
        fs::write(&gz_path, bad).unwrap();
    }

    assert!(p.desk.unarchive(&id).is_err());
    assert!(gz_path.is_file(), "corrupt .json.gz must never be deleted on failed unarchive");
    assert!(p.desk.read(|s| s.chat(&id).is_none() && s.archived.iter().any(|a| a.id == id)));

    // Replace `.json.gz` with a non-empty directory so `remove_file` fails with a non-NotFound error.
    fs::remove_file(&gz_path).unwrap();
    fs::create_dir_all(&gz_path).unwrap();
    fs::write(gz_path.join("lock"), b"x").unwrap();
    assert!(p.desk.delete_archived(&id).is_err());
    assert!(p.desk.read(|s| s.archived.iter().any(|a| a.id == id)), "index entry must stay when delete_archived fails");
}

/// Regression test for #3: `auto_archive` must never archive chats with live `s.jobs` or pending continuations.
#[test]
fn auto_archive_skips_chats_with_live_jobs_or_pending_continuations() {
    let p = Place::new("auto-archive-guards");
    let id = p.chat(Access::Auto, false);
    p.run(&id, "hola");
    p.desk.save();

    // 1. Live background job blocks auto-archive.
    p.desk.stand(|s| {
        s.jobs.push(jobs::Job::pretend(&id, "watcher", "sleep 60", Client::Claude, bruh_core::crew::helpers::State::Working, ""));
    });
    assert!(p.desk.read(|s| !s.can_auto_archive(&id)));
    assert!(p.desk.auto_archive(&id).is_err());
    assert_eq!(p.desk.read(|s| s.jobs_of(&id).len()), 1);

    // 2. Queued continuation message blocks auto-archive.
    p.desk.stand(|s| s.jobs.clear());
    p.desk.hold(&id, "siguiente paso pendiente");
    assert!(p.desk.read(|s| !s.can_auto_archive(&id)));
    assert!(p.desk.auto_archive(&id).is_err());
    p.desk.stand(|s| { s.queue.remove(&id); });

    // 3. Steered/adding message blocks auto-archive.
    p.desk.adding(&id, "dato extra");
    assert!(p.desk.read(|s| !s.can_auto_archive(&id)));
    assert!(p.desk.auto_archive(&id).is_err());
    p.desk.stand(|s| { s.adding.remove(&id); });

    // 4. Scheduled wake or active goal blocks auto-archive.
    p.desk.edit(&id, |c| c.wake = Some(now() + 600.0));
    assert!(p.desk.auto_archive(&id).is_err());
    p.desk.edit(&id, |c| {
        c.wake = None;
        c.goal = Some(bruh_core::goal::Goal { aim: "terminar".into(), state: Goal::Waiting, ..Default::default() });
    });
    assert!(p.desk.auto_archive(&id).is_err());
    p.desk.edit(&id, |c| c.goal = None);

    // 5. Aside with a live job blocks auto-archiving the parent chat.
    let aside = p.desk.aside(&id).unwrap();
    p.desk.stand(|s| {
        s.jobs.push(jobs::Job::pretend(&aside, "aside-job", "sleep 60", Client::Claude, bruh_core::crew::helpers::State::Working, ""));
    });
    assert!(p.desk.auto_archive(&id).is_err());
    p.desk.stand(|s| s.jobs.clear());

    // 6. Once idle with no pending continuations, auto-archive succeeds.
    assert!(p.desk.read(|s| s.can_auto_archive(&id)));
    p.desk.auto_archive(&id).unwrap();
    assert!(p.desk.read(|s| s.chat(&id).is_none() && s.archived.iter().any(|a| a.id == id)));
}

/// Regression test for #4: snapshots of archived chats are stored in `archivadas/indice.json` and survive `Desk::tidy()`.
#[test]
fn desk_tidy_preserves_snapshots_of_archived_conversations() {
    let p = Place::new("tidy-archivadas");
    let id = p.chat(Access::Auto, false);
    let reply = p.run(&id, "escribe uno.txt ARCHIVADO");
    let changes = reply.changes.expect("turn should record file changes");
    p.desk.save();

    let meta = p.desk.archive(&id, false).unwrap();
    assert!(meta.snapshots.contains(&changes.before) && meta.snapshots.contains(&changes.after), "index must record snapshot IDs: {:?}", meta.snapshots);

    // Make all git objects in the snapshot store old enough to be eligible for `git prune --expire=3.days.ago`.
    let objects_dir = p.base.join("casa/instantaneas/almacen/objects");
    let old_time = std::time::SystemTime::now() - Duration::from_secs(10 * 86_400);
    for fan in fs::read_dir(&objects_dir).unwrap().flatten() {
        let name = fan.file_name().to_string_lossy().into_owned();
        if name.len() == 2 && name.bytes().all(|b| b.is_ascii_hexdigit()) {
            for obj in fs::read_dir(fan.path()).unwrap().flatten() {
                fs::OpenOptions::new().read(true).open(obj.path()).unwrap().set_modified(old_time).unwrap();
            }
        }
    }

    p.desk.tidy().unwrap();

    // Unarchive after `tidy()` and verify the original diff/patch is still readable from the snapshot store.
    p.desk.unarchive(&id).unwrap();
    let restored_changes = p.get(&id).items.iter().find_map(|i| i.changes.clone()).expect("changes restored");
    let diff = p.desk.patch(&restored_changes, None).unwrap();
    assert!(diff.contains("+ARCHIVADO"), "archived snapshot was pruned by tidy(): {diff}");
}
/// A chat with no folder, for what goes on until it finds one.
fn loose(p: &Place) -> String { p.desk.start(New { access: Access::Auto, apart: true, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() }) }
#[test]
fn a_chat_that_names_its_project_becomes_a_workspace() {
    let p = Place::new("espacios");
    let (id, path) = (loose(&p), p.project().to_string_lossy().into_owned());
    p.run(&id, "hola");
    assert!(p.get(&id).project.is_none() && p.get(&id).space.is_none());
    p.run(&id, &format!("busca en {path}, ahí está mi código"));
    let c = p.get(&id);
    let space = c.space.clone().unwrap();
    assert_eq!((c.project.as_deref(), space.how, space.fresh, c.copy.is_some()), (Some(path.as_str()), Found::Set, true, true), "en un worktree, como los demás");
    assert_eq!(p.desk.read(|s| s.prefs.spaces.clone()), [path.clone()]);
    // And back: with nothing done in it, neither the copy nor the folder of the bar stay.
    p.desk.undo_space(&id).unwrap();
    let c = p.get(&id);
    assert!(c.project.is_none() && c.copy.is_none() && c.left.is_empty() && c.space.unwrap().how == Found::Told);
    assert!(p.desk.read(|s| s.prefs.spaces.is_empty()) && p.project().is_dir());
    // Said where, it is there.
    p.run(&id, &format!("trabaja en {path} sin worktree\nescribe dos.txt x"));
    assert!(p.get(&id).copy.is_none() && p.file("dos.txt").is_some());
}
#[test]
fn where_the_agent_looked_is_offered_and_a_no_is_kept() {
    let p = Place::new("ofrece");
    let (id, path) = (loose(&p), p.project().to_string_lossy().into_owned());
    let look = format!("dónde quedó el menú\nmira {path}/uno.txt\nmira {path}/uno.txt");
    p.run(&id, &look);
    let c = p.get(&id);
    assert_eq!((c.project, c.space.as_ref().map(|s| (s.how, s.path.clone()))), (None, Some((Found::Offer, path.clone()))));
    p.desk.hush_space(&id);
    p.run(&id, &look);
    assert_eq!(p.get(&id).space.unwrap().how, Found::Told, "ya dijo que no");
    let two = loose(&p);
    p.run(&two, &look);
    p.desk.take_space(&two, false).unwrap();
    p.run(&two, "escribe tres.txt x");
    assert_eq!((p.get(&two).project.as_deref(), p.file("tres.txt").is_some(), p.get(&two).space), (Some(path.as_str()), true, None));
}
#[test]
fn what_a_chat_made_can_grow_into_a_workspace() {
    let p = Place::new("crece");
    let id = loose(&p);
    p.run(&id, "escribe informe.md hola");
    assert!(p.get(&id).project.is_none() && p.desk.shelf(&id).join("informe.md").exists(), "un documento no necesita workspace");
    let at = p.desk.grow(&id, &p.base.join("nuevos"), "Informe").unwrap();
    assert!(at.join("informe.md").exists() && at.join(".git").exists() && p.desk.shelf(&id).join("informe.md").exists());
    assert_eq!(p.get(&id).project.as_deref(), at.to_str());
    // Asked for as one, it is made there from the beginning, and with the next name if there was one.
    p.desk.prefer(|s| s.nest = p.base.join("nuevos").to_string_lossy().into());
    let two = loose(&p);
    p.run(&two, "guárdalo como workspace llamado Informe\nescribe web.html x");
    let c = p.get(&two);
    assert_eq!((c.project.as_deref(), c.space.unwrap().how), (p.base.join("nuevos/Informe 2").to_str(), Found::Made));
    assert!(p.base.join("nuevos/Informe 2/web.html").exists());
}

/// What a conversation compiled goes once it has been still for a while, and its work stays. It has it again when it goes on.
#[test]
fn a_copy_that_rests_is_light() {
    let p = Place::new("ligera");
    let write = |root: &std::path::Path, file: &str| { let at = root.join(file); fs::create_dir_all(at.parent().unwrap()).unwrap(); fs::write(at, "x").unwrap(); };
    let cargo = |root: &std::path::Path, own: &str| for file in ["target/CACHEDIR.TAG", "target/.rustc_info.json", own] { write(root, file); };
    fs::write(p.project().join(".gitignore"), "target/\nbuild/\n").unwrap();
    fs::write(p.project().join("build.gradle"), "").unwrap();
    for args in [&["add", "-A"][..], &["commit", "-qm", "ignora"]] { assert!(Command::new("git").args(args).current_dir(p.project()).status().unwrap().success()); }
    cargo(&p.project(), "target/debug/proyecto");
    let id = p.chat(Access::Auto, true);
    p.run(&id, "escribe dos.txt x");
    let root = PathBuf::from(p.get(&id).copy.unwrap().root);
    assert_eq!(root.join("target/debug/proyecto").exists(), cfg!(target_os = "macos"), "nace con lo que ya está compilado");
    cargo(&root, "target/debug/suyo");
    write(&root, "build/app.apk");
    // Just answered, it is still being talked with.
    p.desk.tick(now());
    std::thread::sleep(Duration::from_millis(400));
    assert!(root.join("target/debug/suyo").exists());
    p.run(&id, "di Queda en `build/app.apk`.");
    p.desk.tick(now() + 700.0);
    let start = Instant::now();
    while root.join("target").exists() || root.parent().unwrap().join(".fuera").exists() { assert!(start.elapsed() < Duration::from_secs(15), "no se aligeró"); std::thread::sleep(Duration::from_millis(30)); }
    assert!(root.join("dos.txt").exists() && root.join("build/app.apk").exists(), "su trabajo y lo que entregó se quedan");
    assert!(p.project().join("target/debug/proyecto").exists());
    assert_eq!(p.get(&id).copy.unwrap().root, root.to_string_lossy());
    p.run(&id, "escribe tres.txt x");
    assert_eq!((root.join("target/debug/proyecto").exists(), root.join("tres.txt").exists()), (cfg!(target_os = "macos"), true));
    assert_eq!(p.desk.bring(&id).unwrap(), 2);
    assert!(!root.exists(), "con su trabajo ya en el proyecto se va entera");
}

/// Its thinking is heard as it comes, is one step once it is whole, and how long it took is still known after closing.
#[test]
fn a_thought_is_heard_while_it_is_thought() {
    let p = Place::new("piensa");
    let id = p.chat(Access::Read, false);
    p.desk.send(&id, "piensa en alto");
    p.until("el pensamiento a medias", |s| s.live.get(&id).is_some_and(|l| l.steps.last().is_some_and(|t| t.kind == Kind::Thinking && t.running && t.detail.starts_with("Miro el ancho de la lista.") && !t.detail.contains("falla"))));
    p.until("el final", |s| !s.live.contains_key(&id));
    let steps = p.get(&id).items.last().unwrap().steps.clone();
    assert_eq!(steps.iter().map(|s| (s.kind, s.running)).collect::<Vec<_>>(), [(Kind::Thinking, false), (Kind::Tool, false), (Kind::Thinking, false)]);
    assert_eq!(steps[0].detail, "Miro el ancho de la lista. Luego lo cambio, que es donde falla.");
    // The second one never said what it was: only that it was.
    assert!(steps[2].detail.is_empty() && steps[2].ended - steps[2].began >= 1.0 && steps[0].ended - steps[0].began >= 1.0, "{steps:?}");
    let kept: Step = serde_json::from_str(&serde_json::to_string(&steps[2]).unwrap()).unwrap();
    assert_eq!(kept, steps[2]);
    assert_eq!(serde_json::from_str::<Step>(r#"{"id":"a","title":"Leyó a"}"#).unwrap().began, 0.0);
}

/// What it saw stays with the step that saw it, in a copy of Bruh's, and is still there after closing.
#[test]
fn what_it_sees_stays_with_its_step() {
    let p = Place::new("vistas");
    let id = p.chat(Access::Read, false);
    let one = p.run(&id, "captura");
    let seen: Vec<_> = one.steps.iter().map(|s| s.pictures.iter().map(|p| (p.wide, p.high)).collect::<Vec<_>>()).collect();
    assert_eq!(seen, [vec![(1200, 800)], vec![(390, 844)]]);
    let paths: Vec<PathBuf> = one.steps.iter().flat_map(|s| &s.pictures).map(|p| p.path.clone().into()).collect();
    assert!(paths.iter().all(|f| f.starts_with(p.base.join("casa/capturas")) && f.is_file()));
    // A day later the ones a conversation names stay, also when it is put away, and the others go.
    let lost = p.base.join("casa/capturas").join(format!("{}.png", "a".repeat(40)));
    fs::write(&lost, "x").unwrap();
    let old = || for f in paths.iter().chain([&lost]) { if f.exists() { fs::File::options().write(true).open(f).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(90_000)).unwrap(); } };
    old();
    p.desk.tidy().unwrap();
    assert!(paths.iter().all(|f| f.is_file()) && !lost.exists());
    p.until("git", |s| s.chat(&id).is_some_and(|c| !c.ship.git.is_null()));
    p.desk.archive(&id, true).unwrap();
    old();
    p.desk.tidy().unwrap();
    assert!(paths.iter().all(|f| f.is_file()));
}
/// When its client leaves room by itself, it says how much there was and the conversation tells it.
#[test]
fn says_when_it_was_summed_up_by_itself() {
    let p = Place::new("aprieta");
    let id = p.chat(Access::Read, false);
    p.run(&id, "aprieta");
    let c = p.get(&id);
    let sum = c.compaction.clone().unwrap();
    assert!(sum.auto && sum.before == 380_000 && (9_000..380_000).contains(&sum.after), "{sum:?}");
    // Not as a message of its own: as a line in the answer, where it happened.
    let (said, lines) = (c.items.last().unwrap(), c.items.last().unwrap().steps.iter().filter(|s| s.is_compacted()).collect::<Vec<_>>());
    assert_eq!((c.items.len(), said.text.as_str(), lines.len()), (2, "Hecho", 1));
    assert_eq!(lines[0].detail, format!("Conversación compactada: de 380 a {} mil tokens", sum.after / 1000));
    assert!(lines[0].ended > 0.0);
}
/// The limit the user chose goes from the first message on, and only to the model whose head was counted.
#[test]
fn the_first_message_already_knows_the_limit() {
    use bruh_core::compact::SumUp;
    let p = Place::new("limite");
    p.desk.prefer(|p| p.sum_at(SumUp::At(80)));
    let limit = |words: Item| { let all: Vec<String> = serde_json::from_str(&words.text).unwrap(); all.iter().position(|a| a == "--autocompact").map(|n| all[n + 1].clone()) };
    let one = p.chat(Access::Read, false);
    // Nobody has counted that head yet.
    assert_eq!(limit(p.run(&one, "banderas")), None);
    let again = limit(p.run(&one, "banderas"));
    assert!(again.is_some());
    let two = p.chat(Access::Read, false);
    assert_eq!(limit(p.run(&two, "banderas")), again);
    let other = p.desk.start(New { project: Some(p.project().to_string_lossy().into()), access: Access::Read, engine: Engine::new(Client::Claude, "claude-haiku-5-5", ""), ..New::default() });
    assert_eq!(limit(p.run(&other, "banderas")), None);
}
/// Summing up asks with the same beginning as the conversation: only then its client finds it in the cache.
#[test]
fn summing_up_goes_with_the_flags_of_the_conversation() {
    let p = Place::new("prefijo");
    for access in [Access::Read, Access::Auto] {
        let id = p.chat(access, false);
        p.run(&id, "hola");
        let of = |words: Item| serde_json::from_str::<Vec<String>>(&words.text).unwrap();
        let said = of(p.run(&id, "banderas"));
        let session = p.get(&id).sessions[0].id.clone();
        p.desk.compact(&id).unwrap();
        p.until("resumen", |s| s.live.is_empty());
        let sum: Vec<String> = serde_json::from_str(&fs::read_to_string(base().join(format!("compacta-{session}.json"))).unwrap()).unwrap();
        assert_eq!(sum, said, "{access:?}");
    }
}
/// Stopping does not throw away what the model had read: the next message goes on in the same session, and says only what is new.
#[test]
fn what_was_stopped_goes_on_in_its_session() {
    let p = Place::new("sigue-tras-parar");
    let id = p.chat(Access::Auto, false);
    p.desk.send(&id, "di primero");
    p.until("contesta", |s| s.live.is_empty());
    p.desk.send(&id, "duerme");
    p.until("Zzz", |s| s.live.get(&id).is_some_and(|l| l.draft == "Zzz"));
    p.desk.stop(&id);
    p.until("detenida", |s| s.live.is_empty());
    let c = p.get(&id);
    let stopped = c.items.last().unwrap().clone();
    let kept = c.sessions.iter().find(|s| s.client == Client::Claude).expect("su sesión sigue").clone();
    assert!(stopped.stopped && kept.last == stopped.id);
    p.desk.send(&id, "di segundo");
    p.until("sigue", |s| s.live.is_empty());
    let c = p.get(&id);
    assert!(!c.items.last().unwrap().failed);
    assert_eq!(c.sessions.iter().find(|s| s.client == Client::Claude).unwrap().id, kept.id, "la misma, no otra nueva");
}
fn session(c: &Chat) -> Option<(String, String)> { c.sessions.iter().find(|s| s.client == Client::Claude).map(|s| (s.id.clone(), s.last.clone())) }
/// A turn that fails does not throw away what its client had read. Failing twice in a row, it may be the session that fails.
#[test]
fn a_failed_turn_keeps_its_session_until_it_fails_again() {
    let p = Place::new("falla-y-sigue");
    let id = p.chat(Access::Auto, false);
    let first = p.run(&id, "di primero");
    let kept = session(&p.get(&id)).unwrap();
    assert_eq!(kept.1, first.id);
    // It did something: its client wrote it down, and only what comes after is told.
    let half = p.run(&id, "a medias falla");
    assert!(half.failed && half.steps.len() == 1);
    assert_eq!(session(&p.get(&id)), Some((kept.0.clone(), half.id.clone())));
    let next = p.run(&id, "di segundo");
    assert_eq!((next.failed, session(&p.get(&id))), (false, Some((kept.0.clone(), next.id.clone()))));
    // It did nothing: the session stays where it was, and what was asked is told again.
    assert!(p.run(&id, "falla").failed);
    assert_eq!(session(&p.get(&id)), Some((kept.0.clone(), next.id.clone())));
    assert!(p.run(&id, "falla").failed);
    assert_eq!(session(&p.get(&id)), None, "dos seguidas");
    assert!(!p.run(&id, "di tercero").failed);
    assert_ne!(session(&p.get(&id)).unwrap().0, kept.0);
}
/// A session that is not there is not kept, and nobody notices.
#[test]
fn a_session_that_is_gone_is_not_kept() {
    let p = Place::new("sesion-perdida");
    let id = p.chat(Access::Auto, false);
    p.run(&id, "di primero");
    let old = session(&p.get(&id)).unwrap().0;
    fs::remove_file(base().join("sesiones").join(&old)).unwrap();
    assert!(!p.run(&id, "di segundo").failed);
    assert_ne!(session(&p.get(&id)).unwrap().0, old);
}
/// What waits behind a failure is held, in the order the user wants, also after closing. Writing or sending one lets it go on.
#[test]
fn the_queue_is_held_after_a_failure() {
    let p = Place::new("cola-retenida");
    let id = p.chat(Access::Auto, false);
    p.desk.send(&id, "tarda 0.6\nfalla");
    for one in ["di uno", "di dos", "di tres"] { p.desk.send_after(&id, one, vec![], None); }
    let order = |p: &Place| p.desk.read(|s| s.queue.get(&id).into_iter().flatten().map(|e| e.text.clone()).collect::<Vec<_>>());
    p.until("falla", |s| s.live.is_empty());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!((order(&p), p.get(&id).items.len(), p.desk.read(|s| (s.holds_back(&id), s.over(&id).is_some()))), (vec!["di uno".to_owned(), "di dos".into(), "di tres".into()], 2, (true, true)));
    let key = |p: &Place, words: &str| p.desk.read(|s| s.queue[&id].iter().find(|e| e.text == words).unwrap().id.clone());
    assert!(p.desk.move_queued(&id, &key(&p, "di tres"), true) && p.desk.move_queued(&id, &key(&p, "di uno"), false));
    assert_eq!(order(&p), ["di tres", "di uno", "di dos"]);
    assert!(!p.desk.move_queued(&id, &key(&p, "di tres"), true) && !p.desk.move_queued(&id, &key(&p, "di dos"), false) && !p.desk.move_queued(&id, "otro", true));
    p.desk.close();
    let p = Place { desk: Desk::open(p.base.join("casa"), programs()), base: p.base.clone() };
    assert_eq!(order(&p), ["di tres", "di uno", "di dos"]);
    assert!(p.desk.read(|s| s.live.is_empty() && s.chat(&id).unwrap().held.is_empty()));
    p.desk.send(&id, "di cuatro");
    p.until("la última", |s| s.live.is_empty() && s.chat(&id).unwrap().items.last().unwrap().text == "cuatro");
    assert_eq!(p.get(&id).items.iter().filter(|i| !i.mine && !i.failed).map(|i| i.text.as_str()).collect::<Vec<_>>(), ["tres", "uno", "dos", "cuatro"]);
}
/// A busy service is asked again by Bruh, saying which try it is, and only while nothing had been done.
#[test]
fn what_passes_by_itself_is_asked_again() {
    let p = Place::new("reintenta");
    let id = p.chat(Access::Auto, false);
    p.run(&id, "di primero");
    let kept = session(&p.get(&id)).unwrap().0;
    p.desk.send(&id, "ocupado una 1\ndi listo");
    p.until("el reintento", |s| s.live.get(&id).is_some_and(|l| l.doing() == "Claude no responde. Reintento 1 de 3…" && l.steps.is_empty()));
    p.until("contesta", |s| s.live.is_empty());
    let c = p.get(&id);
    assert_eq!((c.items.len(), c.items[3].text.as_str(), c.items[3].failed, session(&c).unwrap().0), (4, "listo", false, kept));
    // It had used a tool: it could do it twice.
    let start = Instant::now();
    assert!(p.run(&id, "a medias falla").failed && start.elapsed() < Duration::from_secs(2));
    // The user does not have to wait for it.
    p.desk.send(&id, "ocupado dos 9");
    p.until("el segundo", |s| s.live.get(&id).is_some_and(|l| l.doing() == "Claude no responde. Reintento 2 de 3…"));
    let start = Instant::now();
    p.until("lo intenta y vuelve a esperar", |_| fs::read_to_string(base().join("ocupado-dos")).is_ok_and(|n| n == "2"));
    p.desk.stop(&id);
    p.until("detenida", |s| s.live.is_empty());
    assert!(start.elapsed() < Duration::from_secs(5) && p.get(&id).items.last().unwrap().stopped);
}
/// The client that asks again by itself is told where what it does is told, and what is written meanwhile still goes in.
#[test]
fn the_tries_of_the_client_are_seen() {
    let p = Place::new("insiste");
    let id = p.chat(Access::Auto, false);
    p.desk.send(&id, "insiste");
    p.until("el reintento", |s| s.live.get(&id).is_some_and(|l| l.doing() == "Claude no responde. Reintento 3 de 10…"));
    assert!(p.desk.may_go(&id, &Extra::new("y esto", vec![])));
    p.until("contesta", |s| s.live.get(&id).is_some_and(|l| l.draft == "Voy" && l.trying.is_empty()));
    p.until("acaba", |s| s.live.is_empty());
    assert!(!p.get(&id).items.last().unwrap().failed);
}
/// With no goal, it only comes back by itself when the user turned that on, and turning it off forgets it.
#[test]
fn goes_on_by_itself_when_the_quota_is_back_if_asked() {
    let p = Place::new("cuota-sola");
    let id = p.chat(Access::Auto, false);
    assert!(!p.desk.read(|s| s.prefs.await_quota) && !serde_json::from_str::<Prefs>("{}").unwrap().await_quota);
    assert!(p.run(&id, "cuota").halted && p.get(&id).wake.is_none());
    let far = || p.get(&id).updated + 400.0;
    p.desk.tick(far());
    assert!(p.desk.read(|s| s.live.is_empty()));
    // What was owed is settled, and the next one runs out again.
    assert!(!p.run(&id, "di algo").failed);
    p.desk.prefer(|p| p.await_quota = true);
    // A goal that was over is not begun again by this.
    p.desk.edit(&id, |c| c.goal = Some(bruh_core::goal::Goal { aim: "ya está".into(), state: Goal::Done, ..Default::default() }));
    p.desk.send(&id, "tarda 0.1\ncuota");
    p.until("sin cuota", |s| s.live.is_empty());
    let last = p.get(&id).items.last().unwrap().clone();
    let wake = p.get(&id).wake.expect("vuelve");
    assert!(last.halted && wake >= last.created + 299.0, "nunca antes de cinco minutos");
    let many = p.get(&id).items.len();
    p.desk.tick(wake - 1.0);
    assert!(p.desk.read(|s| s.live.is_empty()));
    p.desk.tick(wake + 1.0);
    p.until("retoma", |s| s.live.is_empty() && s.chat(&id).unwrap().items.len() == many + 2);
    let c = p.get(&id);
    assert!(c.items.last().unwrap().text.starts_with("retomo: 1. tarda 0.1") && c.wake.is_none() && c.goal.as_ref().unwrap().state == Goal::Done, "{:?}", c.items.last());
    p.desk.unaim(&id);
    assert!(p.run(&id, "cuota").text.contains("Sigo por mi cuenta") && p.get(&id).wake.is_some());
    p.desk.prefer(|p| p.await_quota = false);
    p.desk.tick(far());
    assert!(p.get(&id).wake.is_none() && p.desk.read(|s| s.live.is_empty()));
}
