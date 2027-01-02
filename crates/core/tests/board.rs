//! What is done with who is at work: going on with what was stopped, and giving it to another. With a client that only pretends.
#![cfg(unix)]
mod crew {
    use bruh_core::{crew::{Profile, helpers::State as Helper}, desk::{*, pass::{Half, To}}, model::*};
    use serde_json::{Value, json};
    use std::{collections::HashMap, fs, path::PathBuf, sync::{Arc, Once}, time::{Duration, Instant}};

    static READY: Once = Once::new();
    fn base() -> PathBuf {
        let base = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-board-{}", std::process::id()));
        READY.call_once(|| unsafe {
            let _ = fs::remove_dir_all(&base);
            fs::create_dir_all(&base).unwrap();
            std::env::set_var("FINGIDO_CASA", &base);
            std::env::set_var("FINGIDO_LOG", base.join("log"));
        });
        base
    }
    struct Place { desk: Arc<Desk>, name: String, project: PathBuf }
    impl Drop for Place { fn drop(&mut self) { self.desk.close(); } }
    const OPUS: &str = "claude-opus-5-6";
    const SONNET: &str = "claude-sonnet-5-6";
    fn sonnet() -> Engine { Engine::new(Client::Claude, SONNET, "") }
    impl Place {
        fn new(name: &str) -> Place {
            let project = base().join(name).join("proyecto");
            fs::create_dir_all(&project).unwrap();
            let desk = Desk::open(base().join(name).join("casa"), HashMap::from([(Client::Claude, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude"))]));
            Place { desk, name: name.into(), project }
        }
        fn folder(&self) -> Option<String> { Some(self.project.to_string_lossy().into()) }
        fn chat(&self) -> String { self.desk.start(New { project: self.folder(), access: Access::Full, engine: Engine::new(Client::Claude, OPUS, ""), ..New::default() }) }
        fn agent(&self, name: &str) -> String {
            let p = Profile { name: name.into(), model: OPUS.into(), folder: self.folder(), ..Profile::default() };
            let id = p.id.clone();
            self.desk.put_agent(p).unwrap();
            id
        }
        fn until(&self, what: &str, ok: impl Fn(&State) -> bool) { let start = Instant::now(); while !self.desk.read(&ok) { assert!(start.elapsed() < Duration::from_secs(25), "{}: no llegó: {what}", self.name); std::thread::sleep(Duration::from_millis(15)); } }
        fn chat_sleeps(&self, chat: &str) { self.until("que la conversación trabaje", |s| s.live.get(chat).is_some_and(|l| l.draft == "Zzz")); }
        fn agent_sleeps(&self, id: &str) { self.until("que el agente trabaje", |s| s.crew.live.get(id).is_some_and(|r| r.draft == "Zzz")); }
        /// A conversation whose turn put one helper to work, and that helper.
        fn helper(&self, task: &str) -> (String, String) {
            let chat = self.chat();
            self.desk.send(&chat, "duerme");
            self.chat_sleeps(&chat);
            self.desk.run_agents(&chat, &json!({"background": true, "tasks": [{"name": "Uno", "task": task}]})).unwrap();
            self.until("su borrador", |s| s.crew.helpers.of(&chat)[0].draft == "Zzz");
            let id = self.desk.read(|s| s.crew.helpers.of(&chat)[0].id.clone());
            (chat, id)
        }
        fn last(&self, chat: &str) -> Item { self.desk.read(|s| s.chat(chat).unwrap().items.last().cloned().unwrap()) }
        fn last_of(&self, id: &str) -> Item { self.desk.read(|s| s.crew.member(id).unwrap().items.last().cloned().unwrap()) }
        /// What was told to every run with those words in this place, and with which model.
        fn told(&self, piece: &str) -> Vec<(String, String)> {
            fs::read_to_string(base().join("log")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|v| v["cwd"].as_str().is_some_and(|c| c.contains(&format!("/{}/", self.name)))).filter_map(|v| {
                let args: Vec<&str> = v["args"].as_array()?.iter().filter_map(Value::as_str).collect();
                let model = args.iter().position(|a| *a == "--model").and_then(|n| args.get(n + 1)).copied().unwrap_or_default().to_owned();
                Some((model, v["words"].as_str()?.to_owned())).filter(|w| w.1.contains(piece))
            }).collect()
        }
    }
    const ASKS: &str = "agente:";

    #[test]
    fn a_stopped_conversation_goes_on() {
        let p = Place::new("sigue");
        let chat = p.chat();
        p.desk.send(&chat, "escribe a.txt uno\nduerme");
        p.chat_sleeps(&chat);
        assert!(!p.desk.keep_on(&chat), "trabajando no hay nada que seguir");
        p.desk.stop(&chat);
        p.until("que pare", |s| !s.live.contains_key(&chat));
        assert_eq!(p.desk.read(|s| s.half_way(&chat)), Some(Half::Stopped));
        assert!(p.desk.keep_on(&chat));
        p.until("que acabe", |s| !s.live.contains_key(&chat));
        let last = p.last(&chat);
        assert!(last.text.starts_with("retomo: 1. escribe a.txt uno\nduerme"), "{}", last.text);
        assert!(p.told("El usuario detuvo")[0].1.contains("Los últimos pasos que se dieron:"));
        assert_eq!((p.desk.read(|s| s.half_way(&chat)), p.desk.keep_on(&chat)), (None, false), "ya se respondió");
    }
    /// Stopping is still stopping: what is said next is another matter.
    #[test]
    fn what_was_stopped_is_not_owed_by_itself() {
        let p = Place::new("otra");
        let chat = p.chat();
        p.desk.send(&chat, "duerme");
        p.chat_sleeps(&chat);
        p.desk.stop(&chat);
        p.until("que pare", |s| !s.live.contains_key(&chat));
        p.desk.send(&chat, "di hola");
        p.until("que acabe", |s| !s.live.contains_key(&chat) && s.chat(&chat).unwrap().items.len() == 4);
        assert_eq!((p.last(&chat).text.as_str(), p.told("siguen sin respuesta final").len()), ("hola", 0));
    }
    /// What cuts in is answered at once, before what was already waiting, and nothing goes back to where it was written.
    #[test]
    fn something_cuts_in() {
        let p = Place::new("corta");
        let chat = p.chat();
        let after = |words: &str| p.desk.send_posts(&chat, words, vec![], vec![], None, true);
        p.desk.send(&chat, "duerme");
        p.chat_sleeps(&chat);
        after("di segundo");
        let turn = p.desk.read(|s| s.live[&chat].turn.clone());
        p.desk.cut_in(&chat, "otro turno");
        assert!(p.desk.read(|s| s.live.contains_key(&chat)), "ese turno ya acabó");
        after("di primero");
        p.desk.cut_in(&chat, &turn);
        p.until("que acabe", |s| !s.live.contains_key(&chat) && s.chat(&chat).unwrap().items.len() == 6);
        let (items, back) = p.desk.read(|s| (s.chat(&chat).unwrap().items.clone(), s.back.contains_key(&chat) || s.queue.contains_key(&chat)));
        assert!(items[1].stopped && !back);
        assert_eq!([&items[3], &items[5]].map(|i| i.text.as_str()), ["primero", "segundo"]);
    }
    #[test]
    fn a_conversation_goes_to_another_model_with_what_was_behind() {
        let p = Place::new("modelo");
        let chat = p.chat();
        p.desk.send(&chat, "duerme mucho");
        p.chat_sleeps(&chat);
        p.desk.hold(&chat, "di después");
        assert!(!p.desk.pass_on(&chat, To::Model(Engine::new(Client::Claude, OPUS, ""))), "ya lo tiene ese");
        assert!(p.desk.pass_on(&chat, To::Model(sonnet())) && !p.desk.pass_on(&chat, To::Model(sonnet())), "una sola vez");
        p.until("que acabe", |s| s.passing.is_empty() && !s.live.contains_key(&chat) && !s.queue.contains_key(&chat) && s.chat(&chat).unwrap().items.len() >= 6);
        let items = p.desk.read(|s| s.chat(&chat).unwrap().items.clone());
        let said: Vec<&str> = items.iter().map(|i| i.text.as_str()).collect();
        assert!(items[1].stopped && said[3].starts_with("retomo: 1. duerme mucho"), "{said:?}");
        assert_eq!((said[4], said[5], items[3].model.as_str()), ("di después", "después", SONNET));
    }
    #[test]
    fn a_conversation_goes_to_an_agent_that_answers_there() {
        let p = Place::new("entrega");
        let (chat, b) = (p.chat(), p.agent("ana"));
        p.desk.send(&chat, "escribe b.txt uno\nduerme");
        p.chat_sleeps(&chat);
        assert!(p.desk.pass_on(&chat, To::Agent(b.clone())));
        let here = bruh_core::crew::seat(&b, &chat);
        p.agent_sleeps(&here);
        assert!(p.desk.read(|s| !s.live.contains_key(&chat)), "el de antes ya no está");
        let told = p.told("te la pasa a ti");
        assert!(told.len() == 1 && told[0].1.contains("- ") && told[0].1.ends_with("Mensaje actual del usuario:\nescribe b.txt uno\nduerme"), "{told:?}");
        assert_eq!(p.desk.read(|s| (s.half_way(&chat), s.crew.live[&here].task.talk.clone())), (None, Some(chat.clone())));
        // Stopped there, it is his: the conversation has nothing to go on with.
        p.desk.cancel_agent(&here);
        assert_eq!(p.desk.read(|s| (s.half_way(&chat), s.half_way(&format!("{ASKS}{here}")))), (None, Some(Half::Stopped)));
    }
    #[test]
    fn a_stopped_agent_goes_on_with_its_task() {
        let p = Place::new("agente");
        let a = p.agent("ana");
        let who = format!("{ASKS}{a}");
        p.desk.agent_say(&a, "duerme algo", vec![], None);
        p.agent_sleeps(&a);
        p.desk.cancel_agent(&a);
        assert!(p.last_of(&a).stopped && p.desk.keep_on(&who));
        p.until("que acabe", |s| !s.crew.live.contains_key(&a));
        assert!(p.last_of(&a).text.starts_with("retomo: 1. duerme algo"), "{}", p.last_of(&a).text);
        assert!(p.told("Lo último que se había escrito antes de parar:\nZzz").len() == 1);
        assert!(!p.desk.keep_on(&who));
    }
    #[test]
    fn an_agent_gives_its_task_to_another_and_keeps_its_queue() {
        let p = Place::new("relevo");
        let (a, b) = (p.agent("ana"), p.agent("beto"));
        p.desk.agent_say(&a, "duerme largo", vec![], None);
        p.agent_sleeps(&a);
        p.desk.agent_send(&a, bruh_core::crew::Task { text: "di mío".into(), hint: "x".into(), ..Default::default() });
        assert!(!p.desk.pass_on(&format!("{ASKS}{a}"), To::Agent(a.clone())));
        assert!(p.desk.pass_on(&format!("{ASKS}{a}"), To::Agent(b.clone())));
        p.agent_sleeps(&b);
        p.until("que siga con lo suyo", |s| !s.crew.live.contains_key(&a) && s.crew.member(&a).unwrap().items.last().is_some_and(|i| i.text == "mío"));
        let told = p.told("@ana empezó esta tarea");
        assert!(told.len() == 1 && told[0].1.contains("Lo último que había escrito:\nZzz") && told[0].1.ends_with("duerme largo"), "{told:?}");
        assert_eq!(p.desk.read(|s| s.half_way(&format!("{ASKS}{a}"))), None);
    }
    #[test]
    fn an_agent_goes_on_with_another_model() {
        let p = Place::new("cambio");
        let a = p.agent("ana");
        p.desk.agent_say(&a, "duerme poco", vec![], None);
        p.agent_sleeps(&a);
        assert!(p.desk.pass_on(&format!("{ASKS}{a}"), To::Model(sonnet())));
        p.until("que acabe", |s| s.passing.is_empty() && !s.crew.live.contains_key(&a) && s.crew.member(&a).unwrap().items.last().is_some_and(|i| i.text.starts_with("retomo: 1. duerme poco")));
        assert_eq!(p.told("siguen sin respuesta final")[0].0, SONNET);
        assert_eq!(p.desk.read(|s| s.crew.member(&a).unwrap().profile.model.clone()), SONNET);
    }
    #[test]
    fn a_task_that_waits_can_go_to_another_or_be_taken_out() {
        let p = Place::new("cola");
        let (a, b) = (p.agent("ana"), p.agent("beto"));
        p.desk.agent_say(&a, "duerme", vec![], None);
        p.agent_sleeps(&a);
        for text in ["di uno", "di dos"] { p.desk.agent_send(&a, bruh_core::crew::Task { text: text.into(), hint: "x".into(), ..Default::default() }); }
        let ids: Vec<String> = p.desk.read(|s| s.crew.waiting[&a].iter().map(|t| t.id.clone()).collect());
        assert!(p.desk.pass_waiting(&a, &ids[0], &b) && !p.desk.pass_waiting(&a, &ids[0], &b));
        p.until("que el otro la haga", |s| s.crew.member(&b).unwrap().items.last().is_some_and(|i| i.text == "uno"));
        p.desk.drop_waiting(&format!("{ASKS}{a}"), &ids[1]);
        assert!(p.desk.read(|s| s.crew.live.contains_key(&a) && !s.crew.waiting.contains_key(&a)));
        assert_eq!(p.desk.take_back(&format!("{ASKS}{a}")).iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["di dos"]);
    }
    #[test]
    fn a_helper_goes_to_another_model_with_what_was_done() {
        let p = Place::new("parte");
        let (chat, one) = p.helper("escribe c.txt uno\nduerme");
        assert!(!p.desk.resume_helper(&one), "trabajando no hay nada que seguir");
        assert!(p.desk.swap_helper(&one, sonnet()));
        p.until("que empiece el otro", |s| s.crew.helpers.of(&chat)[0].draft == "Zzz");
        let told = p.told("Esta parte ya se empezó");
        assert!(told.len() == 1 && told[0].0 == SONNET && told[0].1.contains("Tu parte:\nescribe c.txt uno\nduerme") && told[0].1.contains("antes del corte:\nZzz") && told[0].1.contains("Los últimos pasos"), "{told:?}");
    }
    #[test]
    fn a_stopped_helper_goes_on_while_somebody_waits_for_it() {
        let p = Place::new("subagente");
        let (chat, one) = p.helper("escribe d.txt uno\nduerme");
        p.desk.stop_helper(&one);
        assert_eq!(p.desk.read(|s| s.crew.helpers.of(&chat)[0].state), Helper::Stopped);
        assert!(p.desk.resume_helper(&one) && !p.desk.resume_helper(&one));
        p.until("que siga", |s| s.crew.helpers.of(&chat)[0].draft == "Zzz");
        assert_eq!((p.told("Esta parte ya se empezó").len(), p.desk.read(|s| s.crew.helpers.of(&chat)[0].working())), (1, true));
        p.desk.stop(&chat);
        p.until("que pare todo", |s| !s.live.contains_key(&chat));
        assert!(!p.desk.resume_helper(&one), "nadie lo espera");
    }
}
