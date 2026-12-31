//! The agents of the user and the helpers of a turn, with a client that only pretends.
#![cfg(unix)]
use bruh_core::{crew::{Profile, helpers::State as Helper, owner, routine_of, seat}, desk::*, model::*, routine::{Routine, Way}};
use serde_json::json;
use std::{collections::HashMap, fs, path::PathBuf, sync::{Arc, Mutex, Once, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};

static READY: Once = Once::new();
fn base() -> PathBuf { std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-crew-{}", std::process::id())) }
/// The real ones of this computer never start from here: they would spend the quota of the user.
#[test]
fn the_real_programs_are_sealed() {
    for name in ["claude", "codex", "agy", "agent", "grok", "devin", "opencode"] {
        assert!(bruh_core::process::sealed(std::path::Path::new("/usr/local/bin").join(name).as_path()), "{name}");
        assert_eq!(bruh_core::process::order(format!("/usr/local/bin/{name}")).get_program(), "cerrado-en-pruebas");
    }
    assert!(!bruh_core::process::sealed(&programs()[&Client::Claude]));
    assert!(!bruh_core::process::sealed(std::path::Path::new("/usr/bin/git")));
}
fn programs() -> HashMap<Client, PathBuf> { HashMap::from([(Client::Claude, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude"))]) }
struct Place { base: PathBuf, desk: Arc<Desk> }
impl Place {
    fn new(name: &str) -> Place {
        READY.call_once(|| unsafe {
            let _ = fs::remove_dir_all(base());
            fs::create_dir_all(base()).unwrap();
            std::env::set_var("FINGIDO_CASA", base());
        });
        let base = base().join(name);
        fs::create_dir_all(base.join("proyecto")).unwrap();
        Place { desk: Desk::open(base.join("casa"), programs()), base }
    }
    fn project(&self) -> String { self.base.join("proyecto").to_string_lossy().into() }
    fn agent(&self, name: &str) -> String {
        let p = Profile { name: name.into(), folder: Some(self.project()), ..Profile::default() };
        let id = p.id.clone();
        self.desk.put_agent(p).unwrap();
        id
    }
    fn until(&self, what: &str, ok: impl Fn(&State) -> bool) {
        let start = Instant::now();
        while !self.desk.read(&ok) { assert!(start.elapsed() < Duration::from_secs(25), "no llegó: {what}\n{:#?}", self.desk.read(|s| s.crew.members.iter().map(|m| m.items.iter().map(|i| (i.mine, i.text.clone())).collect::<Vec<_>>()).collect::<Vec<_>>())); std::thread::sleep(Duration::from_millis(15)); }
    }
    fn idle(&self, id: &str) { self.until("que acabe", |s| !s.crew.live.keys().any(|w| w == id || routine_of(w).is_some() && owner(w) == id) && !s.crew.waiting.contains_key(id)); }
    fn items(&self, who: &str) -> Vec<Item> { self.desk.read(|s| s.crew.items(who).unwrap().to_vec()) }
    fn say(&self, id: &str, words: &str) -> Item { self.desk.agent_say(id, words, vec![], None); self.idle(id); self.items(id).pop().unwrap() }
}

#[test]
fn an_agent_does_its_task_and_remembers() {
    let p = Place::new("tarea");
    let id = p.agent("revisor");
    let one = p.say(&id, "escribe nota.txt hola");
    assert_eq!((one.text.as_str(), one.failed, one.agent.as_str(), one.client), ("Hecho", false, "revisor", Some(Client::Claude)));
    assert_eq!(fs::read_to_string(p.base.join("proyecto/nota.txt")).unwrap(), "hola\n");
    let session = p.desk.read(|s| s.crew.member(&id).unwrap().session.clone()).unwrap();
    p.say(&id, "otra cosa");
    assert_eq!(p.desk.read(|s| s.crew.member(&id).unwrap().session.clone()).unwrap().id, session.id, "sigue en la misma sesión");
    // It is kept, and read again.
    p.desk.close();
    let again = Desk::open(p.base.join("casa"), programs());
    assert_eq!(again.read(|s| (s.crew.members.len(), s.crew.members[0].items.len(), s.crew.members[0].profile.tone)), (1, 4, Some(0)));
    // Erasing its chat forgets the session too.
    again.clear_agent(&id);
    assert!(again.read(|s| s.crew.member(&id).unwrap().items.is_empty() && s.crew.member(&id).unwrap().session.is_none()));
    again.remove_agent(&id);
    assert!(again.read(|s| s.crew.members.is_empty()));
}
/// The agent is given another client after its own ran out: it goes on with what was left, also what it had just read.
#[test]
fn what_is_cut_counts_only_what_was_new() {
    let p = Place::new("tope");
    let id = p.agent("revisor");
    let spent = || p.desk.read(|s| s.crew.member(&id).unwrap().spent.iter().map(|s| (s.fresh(), s.cached)).collect::<Vec<_>>());
    assert!(p.say(&id, "habla y espera\ncae").failed);
    assert_eq!(spent(), [(15, 90_000)], "what it read again is not of its limit");
    p.desk.agent_say(&id, "habla y espera\ntarda 20", vec![], None);
    p.until("que hable", |s| s.crew.live.get(&id).is_some_and(|r| r.tokens > 0));
    p.desk.cancel_agent(&id);
    p.idle(&id);
    assert_eq!(spent(), [(15, 90_000); 2], "and stopping it does not make it free");
}
#[test]
fn the_head_of_its_model_is_remembered_without_any_conversation() {
    let p = Place::new("cabeza");
    let id = p.agent("revisor");
    p.say(&id, "hola");
    let heads = |d: &Desk| d.read(|s| s.prefs.heads.values().copied().collect::<Vec<_>>());
    assert_eq!(heads(&p.desk), [200_000]);
    p.desk.close();
    assert_eq!(heads(&Desk::open(p.base.join("casa"), programs())), [200_000]);
}
#[test]
fn an_agent_with_another_client_takes_what_was_left() {
    let p = Place::new("relevo");
    let mut all = programs();
    all.insert(Client::Codex, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/codex"));
    let p = Place { desk: Desk::open(p.base.join("casa-dos"), all), base: p.base };
    let id = p.agent("revisor");
    let mut profile = p.desk.read(|s| s.crew.member(&id).unwrap().profile.clone());
    profile.client = Client::Codex;
    p.desk.put_agent(profile.clone()).unwrap();
    p.desk.agent_say(&id, "mejora el chat AGOTA", vec![], None);
    p.until("Miro", |s| s.crew.live.get(&id).is_some_and(|r| r.draft == "Miro"));
    p.desk.agent_say(&id, "crea los gif", vec![], None);
    p.idle(&id);
    assert!(p.items(&id).pop().unwrap().halted);
    profile.client = Client::Claude;
    p.desk.put_agent(profile).unwrap();
    p.until("el relevo", |s| !s.crew.live.contains_key(&id) && s.crew.member(&id).unwrap().items.last().is_some_and(|i| !i.mine && !i.failed));
    let last = p.items(&id).pop().unwrap().text;
    assert!(last.starts_with("retomo: 1. mejora el chat AGOTA 2. crea los gif"), "{last}");
}
#[test]
fn what_it_changed_is_undone_in_both_places() {
    let p = Place::new("deshacer");
    let id = p.agent("revisor");
    let chat = p.desk.start(New::default());
    p.desk.assign(&chat, "escribe nota.txt hola", &[id.clone()], vec![], None);
    let here = seat(&id, &chat);
    p.idle(&here);
    let item = p.items(&here).pop().unwrap();
    // The conversation gets its copy a moment after the agent is free.
    p.until("la copia en la conversación", |s| s.chat(&chat).is_some_and(|c| c.items.iter().any(|i| i.id == item.id)));
    assert_eq!(item.changes.as_ref().map(|c| c.files.len()), Some(1));
    let key = format!("{}{here}", bruh_core::crew::ASKS);
    let undone = |mine: bool| p.desk.read(|s| (if mine { s.crew.items(&here).unwrap() } else { s.chat(&chat).unwrap().items.as_slice() }).iter().find(|i| i.id == item.id).and_then(|i| i.changes.as_ref()).unwrap().undone);
    // From the agent's chat, the copy in the conversation says so too; and the other way to do it again.
    assert_eq!(p.desk.undo(&key, &item.id).unwrap(), 1);
    assert!(!p.base.join("proyecto/nota.txt").exists() && undone(true) && undone(false));
    p.desk.undo(&chat, &item.id).unwrap();
    assert!(p.base.join("proyecto/nota.txt").exists() && !undone(true) && !undone(false));
    p.desk.undo_file(&key, &item.id, "nota.txt").unwrap();
    assert!(undone(true) && undone(false));
}
#[test]
fn in_its_chat_and_in_a_conversation_at_once() {
    let p = Place::new("paralelo");
    let (a, b) = (p.agent("uno"), p.agent("dos"));
    p.desk.agent_say(&a, "duerme", vec![], None);
    p.until("que empiece", |s| s.crew.live.get(&a).is_some_and(|r| r.draft == "Zzz"));
    // What the user says there goes into what it is doing; a conversation has a place of its own and does not wait.
    p.desk.agent_say(&a, "y mira esto", vec![], None);
    let place = format!("{}{a}", bruh_core::crew::ASKS);
    assert!(p.desk.read(|s| s.adding[&place][0].text == "y mira esto" && !s.crew.waiting.contains_key(&a)), "it is told when it reads it");
    let chat = p.desk.start(New::default());
    p.desk.assign(&chat, "escribe pronto.txt x", &[a.clone()], vec![], None);
    let here = seat(&a, &chat);
    p.idle(&here);
    assert_eq!(p.desk.read(|s| (s.crew.waiting.len(), s.crew.live[&a].activity(), s.crew.items(&here).unwrap().last().unwrap().text.clone())), (0, "Escribiendo", "Hecho".to_owned()));
    assert!(p.base.join("proyecto/pronto.txt").exists() && p.items(&a).len() == 1, "su chat no se mezcla con el hilo");
    assert_eq!(p.say(&b, "hola").text, "Hecho", "el otro no espera");
    p.desk.cancel_agent(&a);
    let items = p.items(&a);
    assert_eq!(items.last().map(|i| (i.text.as_str(), i.failed)), Some(("Tarea cancelada.", true)));
    assert_eq!(p.desk.take_back(&place).iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["y mira esto"], "what it did not read is his again");
    assert!(p.desk.read(|s| s.crew.live.is_empty() && s.crew.waiting.is_empty()));
}
/// The words given to the client: what it was told, by the log of the one that only pretends.
#[test]
fn a_conversation_keeps_its_own_session_and_knows_the_rest() {
    let p = Place::new("asientos");
    let id = p.agent("ana");
    let (one, two) = (p.desk.start(New::default()), p.desk.start(New::default()));
    p.desk.send(&one, "di el lanzamiento es el martes");
    p.until("lo dicho antes", |s| s.chat(&one).is_some_and(|c| c.items.len() == 2) && s.live.is_empty());
    let ask = |chat: &str, words: &str| {
        let had = p.desk.read(|s| s.chat(chat).unwrap().items.len());
        p.desk.assign(chat, words, &[id.clone()], vec![], None);
        p.until("su respuesta", |s| s.crew.live.is_empty() && s.chat(chat).unwrap().items.len() == had + 2);
        p.desk.read(|s| s.chat(chat).unwrap().items.last().unwrap().text.clone())
    };
    // It is told what was said there by others, and that it is there.
    let told = ask(&one, "@ana repite");
    assert!(told.contains("el lanzamiento es el martes") && told.contains("El usuario te llama desde la conversación"), "{told}");
    let first = p.desk.read(|s| s.crew.member(&id).unwrap().session_in(&seat(&id, &one)).cloned()).unwrap();
    // In another it begins anew, and knows what it did without having that conversation.
    let told = ask(&two, "@ana repite");
    assert!(told.contains("Lo último que hiciste en otros sitios") && told.contains("te pidieron «@ana repite»"), "{told}");
    // Back in the first it goes on with the same session, and its chat has none of this.
    ask(&one, "@ana otra cosa");
    assert_eq!(p.desk.read(|s| s.crew.member(&id).unwrap().session_in(&seat(&id, &one)).unwrap().id.clone()), first.id);
    assert_ne!(p.desk.read(|s| s.crew.member(&id).unwrap().session_in(&seat(&id, &two)).unwrap().id.clone()), first.id);
    assert!(p.items(&id).is_empty() && p.desk.read(|s| s.crew.member(&id).unwrap().session.is_none()));
    // It is saved, and goes away with its conversation.
    p.desk.close();
    let again = Desk::open(p.base.join("casa"), programs());
    assert_eq!(again.read(|s| s.crew.members[0].seats.len()), 2);
    again.delete(&two, true).unwrap();
    assert_eq!(again.read(|s| s.crew.members[0].seats.iter().map(|t| t.talk.clone()).collect::<Vec<_>>()), [one]);
}
/// What goes with a request is for who answers it: the user sees only what was asked, once.
#[test]
fn how_to_do_it_is_told_to_the_agent_and_not_shown() {
    let p = Place::new("encargo");
    let id = p.agent("ana");
    let chat = p.desk.start(New::default());
    let words = "@ana https://github.com/acme/tienda/pull/2 repite";
    let last = |n: usize| { p.until("su respuesta", |s| s.crew.live.is_empty() && s.live.is_empty() && s.chat(&chat).unwrap().items.len() == n); p.desk.read(|s| s.chat(&chat).unwrap().items.last().unwrap().text.clone()) };
    p.desk.brief(&chat, words, "CÓMO SE HACE".into());
    p.desk.assign(&chat, words, &[id.clone()], vec![], None);
    assert!(last(2).contains("CÓMO SE HACE"));
    assert_eq!(p.desk.read(|s| { let c = s.chat(&chat).unwrap(); (c.items[0].text.clone(), c.title.clone()) }), (words.to_owned(), "@ana PR #2 repite".to_owned()));
    // It was for that message, not for the ones that come after.
    p.desk.assign(&chat, words, &[id.clone()], vec![], None);
    assert!(last(4).matches("CÓMO SE HACE").count() <= 1);
    // Without an agent it goes to the model of the conversation.
    p.desk.brief(&chat, "repite", "DE OTRA MANERA".into());
    p.desk.send(&chat, "repite");
    let told = last(6);
    assert!(told.contains("DE OTRA MANERA"), "{told}");
}
#[test]
fn what_is_written_in_its_place_is_said_in_the_conversation() {
    let p = Place::new("sitio");
    let id = p.agent("ana");
    let chat = p.desk.start(New::default());
    p.desk.agent_say(&seat(&id, &chat), "di hola", vec![], None);
    p.until("la respuesta", |s| s.chat(&chat).is_some_and(|c| c.items.len() == 2));
    assert_eq!(p.desk.read(|s| s.chat(&chat).unwrap().items[0].text.clone()), "@ana di hola");
}
/// How much it does without asking is its own, or that of whoever calls it.
#[test]
fn its_access_is_its_own_or_of_the_conversation() {
    let p = Place::new("acceso-agente");
    let id = p.agent("ana");
    let chat = p.desk.start(New::default());
    let here = seat(&id, &chat);
    let put = |make: &dyn Fn(&mut Profile)| { let mut one = p.desk.read(|s| s.crew.member(&id).unwrap().profile.clone()); make(&mut one); p.desk.put_agent(one).unwrap(); };
    let now = |who: &str| p.desk.read(|s| s.agent_access(who));
    assert_eq!((now(&id), now(&here)), (Access::Auto, Access::Auto));
    p.desk.edit(&chat, |c| c.access = Access::Full);
    assert_eq!((now(&id), now(&here)), (Access::Auto, Access::Full), "sigue al hilo que lo llama");
    p.desk.edit(&chat, |c| c.access = Access::Plan);
    assert_eq!(now(&here), Access::Read, "en un hilo que solo planea no cambia nada");
    put(&|a| a.access = Some(Access::Ask));
    assert_eq!((now(&id), now(&here)), (Access::Ask, Access::Ask), "el suyo manda");
    put(&|a| (a.access, a.can_edit) = (Some(Access::Full), false));
    assert_eq!((now(&id), now(&here)), (Access::Read, Access::Read), "sin permiso de escribir no hay nivel que valga");
    put(&|a| (a.access, a.can_edit) = (Some(Access::Full), true));
    // With full access what asked in the other test does not ask.
    let one = p.say(&id, "ejecuta rm -rf build");
    assert!(one.text == "permiso: allow" && p.desk.read(|s| s.approvals.is_empty()), "{}", one.text);
    // Taken away half way, it asks from then on.
    p.desk.agent_say(&id, "duerme", vec![], None);
    p.until("que duerma", |s| s.crew.live.get(&id).is_some_and(|r| r.draft == "Zzz"));
    put(&|a| a.access = Some(Access::Ask));
    assert_eq!(p.desk.read(|s| s.crew.live[&id].access()), Access::Ask);
    p.desk.cancel_agent(&id);
    // What was saved before says nothing of this, and follows.
    let old: Profile = serde_json::from_value(json!({"name": "vieja", "can_edit": true})).unwrap();
    assert_eq!(old.access, None);
}
#[test]
fn called_from_a_conversation_it_answers_there() {
    let p = Place::new("menciones");
    let (a, b) = (p.agent("uno"), p.agent("dos"));
    let chat = p.desk.start(New::default());
    p.desk.assign(&chat, "@uno @dos mirad esto", &[a.clone(), b.clone()], vec![], None);
    assert!(p.desk.read(|s| s.status(&chat) == Status::Working));
    p.until("las dos respuestas", |s| s.chat(&chat).is_some_and(|c| c.items.len() == 3));
    let c = p.desk.read(|s| s.chat(&chat).cloned()).unwrap();
    let mut who: Vec<&str> = c.items[1..].iter().map(|i| i.agent.as_str()).collect();
    who.sort();
    assert_eq!((c.title.as_str(), c.items[0].mine, who, c.news), ("@uno @dos mirad esto", true, vec!["dos", "uno"], true));
    assert_eq!(p.desk.read(|s| s.status(&chat)), Status::Ready);
}
#[test]
fn an_agent_can_reply_with_one_gif_and_keep_the_reaction_and_quote() {
    let p = Place::new("gifs");
    let id = p.agent("saludo");
    let one = p.say(&id, "di <responde>saludo</responde><reacciona>👀</reacciona><gif>hola</gif>");
    assert!(!one.failed && one.text.is_empty());
    assert_eq!(one.files.len(), 1);
    let hello = bruh_core::crew::gifs::search("hola").next().unwrap();
    assert!(fs::read(&one.files[0]).unwrap() == hello.bytes);
    assert_eq!(one.reply.unwrap().text, "saludo");
    assert_eq!(p.items(&id)[0].reactions[0].emoji, "👀");
    assert!(one.steps.iter().all(|s| !s.detail.contains("<gif>")));
    // Right after one, the next is only its emoji, over the message or as the whole answer.
    let two = p.say(&id, "di <gif>listo</gif> Hecho.");
    assert_eq!((two.text.as_str(), two.files.len(), p.items(&id)[2].reactions[0].emoji.as_str()), ("Hecho.", 0, "👍"));
    let alone = p.say(&id, "di <gif>listo</gif>");
    assert_eq!((alone.text.as_str(), alone.failed, alone.files.len()), ("👍", false, 0));
    // Asked for, it comes.
    let asked = p.say(&id, "mándame un gif\ndi <gif>listo</gif> Hecho.");
    assert_eq!((asked.text.as_str(), asked.files.len()), ("Hecho.", 1));
    p.desk.agent_say(&id, "", asked.files, None);
    p.idle(&id);
    assert_eq!(p.items(&id)[8].text, "GIF · listo");
    // With an emoji that says the same, only the GIF stays.
    let once = p.say(&id, "otro gif\ndi <reacciona>🎉</reacciona><gif>fiesta</gif>");
    assert_eq!((once.text.as_str(), once.files.len(), p.items(&id)[10].reactions.len()), ("", 1, 0));
}
#[test]
fn its_soul_is_rewritten() {
    let p = Place::new("alma");
    let id = p.agent("seco");
    let one = p.say(&id, "alma Seco y breve.");
    assert_eq!(one.text, "Hecho");
    assert_eq!(p.desk.read(|s| s.crew.member(&id).unwrap().profile.soul.clone()), "Seco y breve.");
}
#[test]
fn its_skills_are_told_in_every_task() {
    let p = Place::new("skills");
    let one = |name: &str, about: &str| bruh_core::skills::Skill { name: name.into(), about: about.into(), path: format!("/skills/{name}/SKILL.md"), enabled: true, scope: "external".into() };
    p.desk.know_skills(vec![one("earshot", "Make sounds"), one("revisar", "Otra cosa")]);
    let agent = Profile { name: "ruidos".into(), role: "Hace sonidos".into(), folder: Some(p.project()), ..Profile::default() };
    let id = agent.id.clone();
    p.desk.put_agent(agent).unwrap();
    // The one that only pretends says back whether it was told.
    for _ in 0..2 { assert_eq!(p.say(&id, "skills").text, "/skills/earshot/SKILL.md"); }
    let mut none = p.desk.read(|s| s.crew.member(&id).unwrap().profile.clone());
    none.skills = Some(vec![]);
    p.desk.put_agent(none).unwrap();
    assert_eq!(p.say(&id, "skills").text, "ninguna");
}
#[test]
fn a_folder_that_is_gone_and_a_permission() {
    let p = Place::new("permiso-agente");
    let id = p.agent("uno");
    let mut gone = p.desk.read(|s| s.crew.member(&id).unwrap().profile.clone());
    gone.folder = Some(p.base.join("no-esta").to_string_lossy().into());
    p.desk.put_agent(gone.clone()).unwrap();
    let one = p.say(&id, "hola");
    assert_eq!((one.text.as_str(), one.failed), ("No encuentro la carpeta «no-esta». Asigna otra a @uno.", true));
    gone.folder = Some(p.project());
    p.desk.put_agent(gone).unwrap();
    p.desk.agent_say(&id, "ejecuta rm -rf build", vec![], None);
    p.until("la pregunta", |s| !s.approvals.is_empty());
    let ask = p.desk.read(|s| s.approvals[0].clone());
    assert_eq!(ask.chat, format!("agente:{id}"));
    p.desk.decide(&ask.id, Answer::Allow, false).unwrap();
    p.idle(&id);
    assert_eq!(p.items(&id).pop().unwrap().text, "permiso: allow");
    assert!(p.desk.read(|s| s.approvals.is_empty()));
}
#[test]
fn an_automation_of_an_agent() {
    let p = Place::new("rutina");
    let id = p.agent("uno");
    // It has full access also when its agent only reads: nobody is there to say yes.
    let mut reader = p.desk.read(|s| s.crew.member(&id).unwrap().profile.clone());
    (reader.can_edit, reader.folder) = (false, Some(p.project()));
    p.desk.put_agent(reader).unwrap();
    p.desk.routine(Routine { name: "Diaria".into(), prompt: "escribe si.txt x".into(), agent: id.clone(), ..Routine::default() });
    let key = p.desk.read(|s| s.routines[0].id.clone());
    p.desk.run_routine(&key);
    p.idle(&id);
    // Only what it found is in the chat, and which one it was.
    let left = p.items(&id);
    assert!(left.len() == 1 && !left[0].mine && left[0].ran.as_ref().is_some_and(|r| r.id == key && r.name == "Diaria" && r.quiet == 0), "{left:?}");
    assert!(p.desk.read(|s| s.chats.is_empty() && s.routines[0].last > 0.0 && s.routines[0].problem.is_empty()));
    assert_eq!(std::fs::read_to_string(std::path::Path::new(&p.project()).join("si.txt")).unwrap().trim(), "x");
    // What would be asked is done: there is no card, and nothing is refused.
    p.desk.routine(Routine { id: "b".into(), prompt: "ejecuta rm -rf build".into(), agent: id.clone(), ..Routine::default() });
    p.desk.run_routine("b");
    p.idle(&id);
    assert_eq!(p.items(&id).pop().unwrap().text, "permiso: allow");
    // The two wait to be seen.
    assert_eq!(p.desk.read(|s| s.crew.member(&id).unwrap().news), 2);
    p.desk.agent_seen(&id);
    assert_eq!(p.desk.read(|s| s.crew.member(&id).unwrap().news), 0);
}
#[test]
fn what_an_automation_found_is_handed_over() {
    let p = Place::new("entrega");
    let id = p.agent("uno");
    let (sent, refused): (Arc<Mutex<Vec<String>>>, Arc<AtomicBool>) = Default::default();
    let (out, no) = (sent.clone(), refused.clone());
    p.desk.delivers(move |text, way| { if no.load(Ordering::SeqCst) { return Err("sin red".into()); } out.lock().unwrap().push(format!("{way:?} {text}")); Ok(()) });
    let mut one = Routine { id: "a".into(), name: "  Noticias ".into(), prompt: "noticias".into(), agent: id.clone(), way: Way::Messages, quiet: true, on: true, ..Routine::default() };
    assert!(p.desk.put_routine(one.clone()) && p.desk.found_routine("a").unwrap().name == "Noticias");
    let outcome = |what: &str, failed: bool| p.until(what, |s| s.routines.iter().any(|r| r.outcome.starts_with(what) && r.failed == failed));
    p.desk.run_routine("a");
    outcome("Enviado por Mensajes.", false);
    assert_eq!(*sent.lock().unwrap(), ["Messages Hecho"]);
    assert!(p.desk.read(|s| s.chats.is_empty() && s.crew.member(&id).unwrap().session.is_none()));
    // What does not leave is said, and stays in the chat of the agent.
    refused.store(true, Ordering::SeqCst);
    p.desk.run_routine("a");
    outcome("No se envió: sin red", true);
    assert_eq!(p.items(&id).last().unwrap().text, "Hecho");
    // Nothing new: nothing is sent.
    refused.store(false, Ordering::SeqCst);
    one.prompt = "di **SIN NOVEDADES.**".into();
    p.desk.put_routine(one.clone());
    p.desk.run_routine("a");
    outcome("Sin novedades.", false);
    assert_eq!(sent.lock().unwrap().len(), 1);
    // The next times are the same line, and nobody is called for it.
    let (many, news) = (p.items(&id).len(), p.desk.read(|s| s.crew.member(&id).unwrap().news));
    p.desk.run_routine("a");
    p.idle(&id);
    p.desk.run_routine("a");
    p.idle(&id);
    assert_eq!((p.items(&id).len(), p.items(&id).last().unwrap().text.as_str()), (many, "Corrí «Noticias» 3 veces: sin novedades."));
    assert_eq!(p.desk.read(|s| s.crew.member(&id).unwrap().news), news);
    // A failed one is tried once more, five minutes later.
    one.prompt = "cuota".into();
    p.desk.put_routine(one.clone());
    p.desk.run_routine("a");
    outcome("No terminó, lo intento otra vez en 5 minutos: ", true);
    p.idle(&id);
    let tries = p.items(&id).len();
    p.desk.tick(bruh_core::model::now() + 301.0);
    outcome("No terminó: ", true);
    assert_eq!(p.items(&id).len(), tries, "the second failure takes the place of the first");
    // It does not wait for what its agent does for the user, and its hour while it is at work does not start another.
    p.desk.agent_say(&id, "duerme", vec![], None);
    one.prompt = "duerme".into();
    p.desk.put_routine(one.clone());
    p.desk.run_routine("a");
    p.desk.run_routine("a");
    p.until("que empiecen los dos", |s| s.crew.runs(&id).filter(|(_, r)| r.draft == "Zzz").count() == 2 && s.crew.waiting.is_empty());
    assert!(p.desk.running("a"));
    // Stopped half way it is not a failure. What the user asked goes on.
    let said = p.items(&id).len();
    p.desk.halt_routine("a");
    outcome("Detenida.", false);
    assert!(!p.desk.running("a") && p.desk.read(|s| s.crew.live.contains_key(&id)) && p.items(&id).len() == said);
    // What it finds meanwhile waits for that answer, which goes first.
    one.prompt = "noticias".into();
    p.desk.put_routine(one.clone());
    p.desk.run_routine("a");
    outcome("Enviado por Mensajes.", false);
    assert!(p.items(&id).len() == said && p.items(&id).last().unwrap().mine);
    p.desk.cancel_agent(&id);
    assert_eq!(p.items(&id)[said..].iter().map(|i| (i.stopped, i.ran.is_some())).collect::<Vec<_>>(), [(true, false), (false, true)]);
    // Without its agent it stops and says so.
    p.desk.remove_agent(&id);
    assert!(!p.desk.found_routine("a").unwrap().on);
    p.desk.run_routine("a");
    outcome("Su agente ya no existe. Elige otro.", true);
    p.desk.drop_routine("a");
    assert!(p.desk.read(|s| s.routines.is_empty()));
}
#[test]
fn one_in_the_cloud_is_made_only_with_a_yes() {
    let base = base().join("nube");
    fs::create_dir_all(&base).unwrap();
    let fake = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/nube");
    let desk = Desk::open(base.join("casa"), HashMap::from([(Client::Claude, fake)]));
    let agent = Profile { name: "Ana".into(), model: "opus".into(), ..Profile::default() };
    let id = agent.id.clone();
    desk.put_agent(agent).unwrap();
    let until = |what: &str, ok: &dyn Fn(&State) -> bool| { let start = Instant::now(); while !desk.read(|s| ok(s)) { assert!(start.elapsed() < Duration::from_secs(25), "no llegó: {what}"); std::thread::sleep(Duration::from_millis(15)); } };
    let answer = |title: &str, yes: bool| {
        until("la pregunta", &|s| !s.approvals.is_empty());
        let ask = desk.read(|s| s.approvals[0].clone());
        assert!(ask.title.contains(title) && ask.chat == "nube", "{}", ask.title);
        desk.decide(&ask.id, if yes { Answer::Allow } else { Answer::Deny }, false).unwrap();
    };
    let settled = || until("que conteste", &|s| s.approvals.is_empty()); 
    let now = || desk.found_routine("n").unwrap();
    let wait = || { let start = Instant::now(); while desk.syncing("n") { assert!(start.elapsed() < Duration::from_secs(25)); std::thread::sleep(Duration::from_millis(15)); } };
    let one = Routine { id: "n".into(), prompt: "noticias".into(), agent: id, way: Way::Notice, cloud: true, on: true, ..Routine::default() };
    // Refused, a new one stays off and says why.
    assert!(desk.put_routine(one.clone()));
    assert!(!desk.put_routine(one.clone()), "waits for the cloud");
    answer("Creo", false);
    settled();
    wait();
    assert!(!now().on && now().failed && now().outcome.contains("permiso") && now().cloud_id.is_empty(), "{:?}", now());
    assert_eq!(desk.spots().spot(), "env_01Ab");
    assert!(desk.put_routine(one.clone()));
    answer("Creo", true);
    wait();
    assert_eq!((now().cloud_id.as_str(), now().outcome.as_str(), now().failed), ("trig_9", "Programada en la nube.", false));
    assert!(!now().due(bruh_core::model::now() + 90_000.0));
    // Turning it off is what the cloud says.
    desk.turn_routine("n", false);
    assert!(now().on);
    answer("Apago", true);
    wait();
    assert!(!now().on);
    desk.turn_routine("n", true);
    answer("Enciendo", true);
    wait();
    // On, it leaves the list only when the cloud stops it.
    desk.drop_routine("n");
    answer("Apago", false);
    wait();
    assert!(now().failed);
    desk.drop_routine("n");
    answer("Apago", true);
    wait();
    assert!(desk.found_routine("n").is_none());
}
#[test]
fn a_turn_puts_others_to_work() {
    let p = Place::new("subagentes");
    p.desk.offer_models(vec![(Client::Claude, "claude-opus-5-6".into()), (Client::Claude, "claude-sonnet-5-6".into())]);
    let chat = p.desk.start(New { project: Some(p.project()), apart: false, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
    assert!(p.desk.run_agents(&chat, &json!({})).unwrap_err().contains("desde una conversación"));
    p.desk.send(&chat, "duerme");
    p.until("que empiece", |s| s.live.get(&chat).is_some_and(|l| l.draft == "Zzz"));
    assert!(p.desk.run_agents(&chat, &json!({})).unwrap().starts_with("Modelos disponibles. Claude: Opus 5.6, Sonnet 5.6."));
    let said = p.desk.run_agents(&chat, &json!({"tasks": [{"name": "Notas", "model": "Sonnet", "task": "escribe h.txt x"}]})).unwrap();
    assert!(said.starts_with("## Notas · Sonnet 5.6 · listo\nHecho"), "{said}");
    assert!(p.base.join("proyecto/h.txt").exists());
    assert!(p.desk.run_agents(&chat, &json!({"tasks": [{"name": "x", "model": "gemini", "task": "hola"}]})).unwrap_err().starts_with("No tengo el modelo «gemini»"));
    // One in the background, stopped by the user.
    let said = p.desk.run_agents(&chat, &json!({"background": true, "tasks": [{"name": "Notas", "task": "duerme"}]})).unwrap();
    assert!(said.starts_with("En marcha: Notas 2 (Opus 5.6)"), "{said}");
    p.until("su borrador", |s| s.crew.helpers.of(&chat).iter().any(|h| h.draft == "Zzz"));
    let other = p.desk.read(|s| s.crew.helpers.of(&chat)[1].id.clone());
    p.desk.stop_helper(&other);
    assert_eq!(p.desk.read(|s| (s.crew.helpers.of(&chat)[1].state, s.crew.helpers.of(&chat)[1].answer.clone())), (Helper::Stopped, "Zzz".into()));
    assert!(p.desk.run_agents(&chat, &json!({"wait": true})).unwrap().contains("lo detuvo el usuario"));
    p.desk.stop(&chat);
    p.until("que pare", |s| !s.live.contains_key(&chat));
    let answer = p.desk.read(|s| s.chat(&chat).unwrap().items.last().unwrap().clone());
    assert_eq!(answer.helpers.iter().map(|h| (h.name.as_str(), h.state)).collect::<Vec<_>>(), [("Notas", Helper::Done), ("Notas 2", Helper::Stopped)]);
    assert!(p.desk.read(|s| s.crew.helpers.of(&chat).is_empty()));
}
/// An agent of the user does the same, closes its answer meanwhile and goes on with what they found.
#[test]
fn an_agent_puts_others_to_work() {
    let p = Place::new("ayudantes");
    p.desk.offer_models(vec![(Client::Claude, "claude-opus-5-6".into()), (Client::Claude, "claude-sonnet-5-6".into())]);
    let id = p.agent("Scout");
    let who = format!("agente:{id}");
    assert!(p.desk.run_agents(&who, &json!({})).is_err(), "sin turno no hay quien los lance");
    p.desk.agent_say(&id, "tarda 1", vec![], None);
    // With its folder too: a real one only calls others once its client is open there.
    p.until("que empiece", |s| s.crew.live.get(&id).is_some_and(|r| !r.folder().as_os_str().is_empty()));
    let said = p.desk.run_agents(&who, &json!({"background": true, "tasks": [{"name": "Uno", "model": "Sonnet", "task": "tarda 2\nescribe uno.txt x\ndi hallazgo-uno"}, {"name": "Dos", "task": "di hallazgo-dos"}]})).unwrap();
    assert!(said.starts_with("En marcha: Uno (Sonnet 5.6)"), "{said}");
    // One of them cannot launch others.
    assert!(p.desk.run_agents(&format!("helper:{who}"), &json!({"tasks": [{"task": "di x"}]})).is_err());
    p.idle(&id);
    let items = p.items(&id);
    let last = items.last().unwrap();
    assert!(last.text.contains("hallazgo-uno") && !last.failed, "{:?} {:?}", items.iter().map(|i| &i.text).collect::<Vec<_>>(), last.helpers.iter().map(|h| (&h.name, h.state, &h.answer, &h.short)).collect::<Vec<_>>());
    assert_eq!(last.helpers.iter().map(|h| (h.name.as_str(), h.state)).collect::<Vec<_>>(), [("Uno", Helper::Done), ("Dos", Helper::Done)]);
    assert!(p.base.join("proyecto/uno.txt").exists() && p.desk.read(|s| s.crew.helpers.of(&who).is_empty()));
    // Cancelled, they stop with it.
    p.desk.agent_say(&id, "duerme", vec![], None);
    p.until("que duerma", |s| s.crew.live.get(&id).is_some_and(|r| r.draft == "Zzz"));
    p.desk.run_agents(&who, &json!({"background": true, "tasks": [{"name": "Tres", "task": "duerme"}]})).unwrap();
    p.desk.cancel_agent(&id);
    assert_eq!(p.items(&id).last().unwrap().helpers[0].state, Helper::Stopped);
}
/// An agent makes its own automation in the middle of its turn, and looks after it.
#[test]
fn an_agent_makes_an_automation() {
    let p = Place::new("automatiza");
    let id = p.agent("Security");
    let who = format!("agente:{id}");
    let new = json!({"action": "create", "name": "Revisión de seguridad", "task": "escribe no.txt x", "hour": "10:00", "days": ["lunes", "miércoles", "viernes", "domingo"]});
    assert!(p.desk.automations(&who, &new).is_err(), "sin turno no hay quien la cree");
    p.desk.agent_say(&id, "duerme", vec![], None);
    p.until("que empiece", |s| s.crew.live.get(&id).is_some_and(|r| r.draft == "Zzz"));
    let said = p.desk.automations(&who, &new).unwrap();
    let one = p.desk.read(|s| s.routines[0].clone());
    assert!(one.on && one.agent == id && one.next(now()).is_some() && said.contains(&one.id), "{said}");
    assert_eq!(one.when, bruh_core::routine::When::Daily { hour: 10, minute: 0, days: vec![0, 2, 4, 6] });
    // Again is not another one, and who does not exist does nothing.
    assert!(p.desk.automations(&who, &new).unwrap_err().contains(&one.id));
    assert!(p.desk.automations(&who, &json!({"action": "create", "task": "x", "hour": "9", "agent": "Nadie"})).unwrap_err().contains("Security"));
    p.desk.automations(&who, &json!({"action": "edit", "id": "revision de seguridad", "hour": "11:30"})).unwrap();
    p.desk.automations(&who, &json!({"action": "pause", "id": one.id})).unwrap();
    let after = p.desk.found_routine(&one.id).unwrap();
    assert!(!after.on && after.hours() == [11] && after.prompt == one.prompt);
    assert!(p.desk.automations(&who, &json!({})).unwrap().contains("en pausa"));
    // What is erased does not come back, so the user says it.
    for (answer, left) in [(Answer::Deny, 1), (Answer::Allow, 0)] {
        let (desk, by, key) = (p.desk.clone(), who.clone(), one.id.clone());
        let call = std::thread::spawn(move || desk.automations(&by, &json!({"action": "delete", "id": key})));
        p.until("la tarjeta", |s| s.approvals.iter().any(|a| a.chat == who && a.delicate));
        let card = p.desk.read(|s| s.approvals[0].id.clone());
        p.desk.decide(&card, answer.clone(), false).unwrap();
        assert_eq!((call.join().unwrap().is_ok(), p.desk.read(|s| s.routines.len())), (answer == Answer::Allow, left));
        p.until("sin tarjeta", |s| s.approvals.is_empty());
    }
    p.desk.cancel_agent(&id);
    // One at work by itself makes no others.
    p.desk.routine(Routine { id: "a".into(), prompt: "duerme".into(), agent: id.clone(), ..Routine::default() });
    p.desk.run_routine("a");
    let behind = bruh_core::crew::spot(&id, "a");
    let who = format!("agente:{behind}");
    p.until("la automatización", |s| s.crew.live.contains_key(&behind));
    assert!(p.desk.automations(&who, &new).unwrap_err().contains("no crea") && p.desk.automations(&format!("helper:{who}"), &new).is_err());
    p.desk.halt_routine("a");
}
/// A client with no tools of Bruh writes it in its answer: nothing is made until the user says yes.
#[test]
fn one_written_in_an_answer_waits_for_a_yes() {
    let p = Place::new("escrita");
    let id = p.agent("uno");
    let words = r#"di <automatiza>{"name":"Noticias","task":"busca","hour":"8:30"}</automatiza>"#;
    assert_eq!(p.say(&id, words).text, "Te la dejo lista para que la apruebes.");
    p.until("la tarjeta", |s| s.approvals.iter().any(|a| a.detail.starts_with("Noticias\nCada día a las 8:30")));
    assert!(p.desk.read(|s| s.routines.is_empty()));
    let card = p.desk.read(|s| s.approvals[0].id.clone());
    p.desk.decide(&card, Answer::Allow, false).unwrap();
    p.until("la automatización", |s| s.routines.iter().any(|r| r.on && r.agent == id && r.name == "Noticias"));
    p.until("que lo diga", |s| s.crew.member(&id).unwrap().items.last().unwrap().text.starts_with("Automatización creada"));
}

/// One agent asks another and gets its answer; nobody ends up waiting for who waits for them, and no one does more by proxy.
#[test]
fn an_agent_asks_another_for_help() {
    let p = Place::new("compañeros");
    let (a, b) = (p.agent("Ana"), p.agent("Beto"));
    let (ana, beto) = (format!("agente:{a}"), format!("agente:{b}"));
    assert!(p.desk.ask_agent(&ana, &json!({"agent": "beto", "message": "di hola"})).unwrap_err().contains("trabajando"));
    p.desk.agent_say(&a, "duerme", vec![], None);
    p.until("que empiece", |s| s.crew.live.get(&a).is_some_and(|r| r.draft == "Zzz"));
    let list = p.desk.ask_agent(&ana, &json!({})).unwrap();
    assert!(list.contains("Beto") && list.contains("libre") && !list.contains("- Ana"), "{list}");
    let said = p.desk.ask_agent(&ana, &json!({"agent": "@Beto", "message": "di hallazgo-beto"})).unwrap();
    assert!(said.starts_with("## @Beto contestó") && said.contains("hallazgo-beto"), "{said}");
    let asked = p.items(&b).into_iter().find(|i| i.mine).unwrap();
    assert_eq!((asked.agent.as_str(), asked.text.as_str()), ("@Ana", "di hallazgo-beto"), "se ve quién lo pidió");
    for (who, why) in [("Ana", "Ese eres tú"), ("Nadie", "No hay ningún agente")] { assert!(p.desk.ask_agent(&ana, &json!({"agent": who, "message": "x"})).unwrap_err().contains(why)); }
    assert!(p.desk.ask_agent(&format!("helper:{ana}"), &json!({"agent": "Beto", "message": "x"})).is_err());
    // Beto works for Ana, so he cannot ask her: both would wait for ever.
    let (desk, from) = (p.desk.clone(), ana.clone());
    let waits = std::thread::spawn(move || desk.ask_agent(&from, &json!({"agent": "Beto", "message": "duerme"})));
    p.until("que Beto trabaje", |s| s.crew.live.get(&b).is_some_and(|r| r.draft == "Zzz"));
    assert!(p.desk.ask_agent(&beto, &json!({"agent": "Ana", "message": "x"})).unwrap_err().contains("esperando tu respuesta"));
    // Ana is stopped: what was being done for her stops too.
    p.desk.cancel_agent(&a);
    assert!(waits.join().unwrap().is_err());
    p.idle(&b);
    assert!(p.items(&b).last().unwrap().stopped);
}
#[test]
fn in_a_group_one_answers_and_the_others_work_there() {
    let p = Place::new("grupo");
    let (a, b, c) = (p.agent("Ana"), p.agent("Beto"), p.agent("Carla"));
    let group = p.desk.put_band(None, "Equipo", Band { members: vec![a.clone(), b.clone()], ..Band::default() }).unwrap();
    let (ana, beto) = (seat(&a, &group), seat(&b, &group));
    let lead = p.desk.read(|s| s.addressed(Some(&group), "duerme"));
    assert_eq!(lead, [a.clone()]);
    p.desk.assign(&group, "duerme", &lead, vec![], None);
    p.until("que empiece", |s| s.crew.live.get(&ana).is_some_and(|r| r.draft == "Zzz"));
    // With no project they share a folder that is neither of them.
    assert!(p.desk.read(|s| s.crew.live[&ana].folder() == std::path::Path::new(&p.project())), "the one of its card, when the group has none");
    let from = format!("agente:{ana}");
    assert!(!p.desk.ask_agent(&from, &json!({})).unwrap().contains("Carla"), "only the ones of the group");
    assert!(p.desk.ask_agent(&from, &json!({"agent": "Carla", "message": "x"})).unwrap_err().contains("en este grupo"));
    let said = p.desk.ask_agent(&from, &json!({"agent": "Beto", "message": "escribe parte.txt beto"})).unwrap();
    assert!(said.starts_with("## @Beto contestó"), "{said}");
    // What it did is in its place of the group, and in no other.
    assert!(p.items(&b).is_empty() && p.items(&c).is_empty());
    assert_eq!(p.items(&beto).iter().filter(|i| i.mine).map(|i| (i.agent.as_str(), i.text.as_str())).collect::<Vec<_>>(), [("@Ana", "escribe parte.txt beto")]);
    assert_eq!(p.desk.read(|s| s.chat(&group).unwrap().items.len()), 1, "the group has one voice");
    let work = p.desk.read(|s| s.band_work(&group));
    assert!(work[0].doing.is_some() && work[1].doing.is_none());
    assert_eq!(work[1].files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["parte.txt"]);
    // Stopping the group stops who is at work in it, and who works for them.
    let desk = p.desk.clone();
    let waits = std::thread::spawn(move || desk.ask_agent(&from, &json!({"agent": "Beto", "message": "duerme"})));
    p.until("que Beto trabaje", |s| s.crew.live.get(&beto).is_some_and(|r| r.draft == "Zzz"));
    p.desk.stop(&group);
    assert!(waits.join().unwrap().is_err());
    p.until("que paren", |s| s.crew.at(&group).next().is_none());
}
/// It closes its answer with one still at work for it: that one is not stopped, and what it says gets to the user.
#[test]
fn who_leads_does_not_leave_the_work_of_the_others_half_done() {
    let p = Place::new("relevo-grupo");
    let (a, b, c) = (p.agent("Ana"), p.agent("Beto"), p.agent("Carla"));
    let group = p.desk.put_band(None, "Equipo", Band { members: vec![a.clone(), b.clone(), c.clone()], ..Band::default() }).unwrap();
    let (ana, carla) = (seat(&a, &group), seat(&c, &group));
    p.desk.assign(&group, "demora 2 Sigo.", std::slice::from_ref(&a), vec![], None);
    p.until("que empiece", |s| s.crew.live.contains_key(&ana));
    let ask = |who: &'static str, words: &'static str| { let (desk, from) = (p.desk.clone(), format!("agente:{ana}")); std::thread::spawn(move || desk.ask_agent(&from, &json!({"agent": who, "message": words}))) };
    let slow = ask("Carla", "demora 7 hallazgo-carla");
    p.until("que Carla trabaje", |s| s.crew.live.contains_key(&carla));
    assert_eq!(p.desk.read(|s| s.band_work(&group))[0].waits, ["Carla"]);
    // Asked again with the same words, it is the same request.
    let again = ask("Carla", "demora 7 hallazgo-carla");
    // Of several calls at once, any of them brings what there is, and the others go on waiting.
    let mut calls = vec![slow, again, ask("Beto", "di hallazgo-beto")];
    let since = std::time::Instant::now();
    let first = loop {
        if let Some(n) = calls.iter().position(|c| c.is_finished()) { break calls.remove(n).join().unwrap().unwrap(); }
        assert!(since.elapsed() < Duration::from_secs(25), "nobody answered");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(first.contains("hallazgo-beto") && !first.contains("hallazgo-carla"), "{first}");
    p.until("que cierre", |s| s.chat(&group).is_some_and(|c| c.items.iter().any(|i| i.text.contains("cierro"))));
    let items = p.desk.read(|s| s.chat(&group).unwrap().items.clone());
    assert_eq!(items.iter().filter(|i| !i.mine).map(|i| i.text.as_str()).collect::<Vec<_>>(), ["cierro: hallazgo-carla"]);
    assert!(p.items(&carla).iter().filter(|i| !i.mine).all(|i| !i.stopped) && p.items(&carla).len() == 2);
    for call in calls { let _ = call.join(); }
    let work = p.desk.read(|s| s.band_work(&group));
    assert!(work.iter().all(|w| w.doing.is_none() && w.waits.is_empty()) && work[2].ended.as_ref().is_some_and(|e| !e.0 && e.2 == "hallazgo-carla"));
}
/// What the user writes while the one who leads is answering goes into what it is doing, and does not wait for it to end.
#[test]
fn a_word_more_in_a_group_gets_into_its_task() {
    let p = Place::new("palabra-grupo");
    let (a, b) = (p.agent("Ana"), p.agent("Beto"));
    let group = p.desk.put_band(None, "Equipo", Band { members: vec![a.clone(), b], ..Band::default() }).unwrap();
    let ana = seat(&a, &group);
    p.desk.assign(&group, "demora 2 Voy.", std::slice::from_ref(&a), vec![], None);
    p.until("que empiece", |s| s.crew.live.get(&ana).is_some_and(|r| !r.folder().as_os_str().is_empty()));
    std::thread::sleep(Duration::from_millis(500));
    p.desk.assign(&group, "y en minúsculas", std::slice::from_ref(&a), vec![], None);
    assert!(p.desk.read(|s| !s.crew.waiting.contains_key(&ana) && s.adding.contains_key(&format!("agente:{ana}"))));
    p.desk.stop(&group);
}
#[test]
fn a_group_keeps_what_it_learns_and_nothing_goes_out_of_it() {
    let p = Place::new("memoria-grupo");
    let (a, b) = (p.agent("Ana"), p.agent("Beto"));
    let group = p.desk.put_band(None, "Equipo", Band { members: vec![a.clone(), b], ..Band::default() }).unwrap();
    p.desk.assign(&group, "di Vale.<memoria>En-minúsculas.</memoria>", &[a.clone()], vec![], None);
    p.until("que conteste", |s| s.chat(&group).is_some_and(|c| c.items.len() == 2));
    let (said, band) = p.desk.read(|s| { let c = s.chat(&group).unwrap(); (c.items[1].text.clone(), c.band.clone().unwrap()) });
    assert_eq!((said.as_str(), band.memory.as_str()), ("Vale.", "En-minúsculas."));
    assert!(p.items(&a).is_empty() && p.desk.read(|s| s.crew.member(&a).unwrap().profile.soul.is_empty()));
}
#[test]
fn who_helps_does_no_more_than_who_asks() {
    let p = Place::new("permisos-prestados");
    let (a, b) = (p.agent("Lector"), p.agent("Manitas"));
    p.desk.put_agent(Profile { access: Some(Access::Full), ..p.desk.read(|s| s.crew.member(&b).unwrap().profile.clone()) }).unwrap();
    p.desk.put_agent(Profile { can_edit: false, ..p.desk.read(|s| s.crew.member(&a).unwrap().profile.clone()) }).unwrap();
    p.desk.agent_say(&a, "duerme", vec![], None);
    p.until("que empiece", |s| s.crew.live.get(&a).is_some_and(|r| r.draft == "Zzz"));
    let (desk, from) = (p.desk.clone(), format!("agente:{a}"));
    let waits = std::thread::spawn(move || desk.ask_agent(&from, &json!({"agent": "Manitas", "message": "duerme"})));
    p.until("que ayude", |s| s.crew.live.get(&b).is_some_and(|r| r.draft == "Zzz"));
    assert_eq!(p.desk.read(|s| (s.crew.live[&b].access(), s.crew.live[&b].may().0)), (Access::Read, false));
    // Changing its card in the middle of the task does not lift the limit.
    p.desk.put_agent(Profile { access: Some(Access::Auto), ..p.desk.read(|s| s.crew.member(&b).unwrap().profile.clone()) }).unwrap();
    assert_eq!(p.desk.read(|s| s.crew.live[&b].access()), Access::Read);
    p.desk.cancel_agent(&a);
    let _ = waits.join();
}
