use super::*;
use bruh_core::crew::{Member, Profile};
use bruh_system::{Done, secrets::Pretend};

fn pretend() -> Option<Arc<dyn Secrets>> { Some(Arc::new(Pretend::default())) }
#[test]
fn what_the_phone_sees_and_touches_of_replies_reactions_and_agents() {
    let home = std::env::temp_dir().join(format!("bruh-remote-{}", bruh_core::model::id()));
    // A program that does nothing stands for every client, so that no model is ever called.
    let programs = Client::ALL.into_iter().map(|c| (c, std::path::PathBuf::from("/usr/bin/false"))).collect();
    std::fs::create_dir_all(&home).unwrap();
    let ana = Member { profile: Profile { name: "Ana".into(), role: "Revisa".into(), ..Profile::default() }, items: vec![Item { agent: "Ana".into(), ..Item::note("Hola", false) }], ..Member::default() };
    store::keep(&home.join("agentes.json"), &vec![ana]).unwrap();
    let desk = Desk::open(home.clone(), programs);
    let chat = desk.start(New::default());
    let said = Item { model: "claude-opus-5-6".into(), client: Some(Client::Claude), ..Item::note("Las **pruebas** pasan.", false) };
    let asked = Item::mine(&Quote { text: said.text.clone(), author: "Claude Opus 5.6".into() }.wrap("¿Todas?"));
    desk.edit(&chat, |c| c.items = vec![said.clone(), asked]);
    let remote = Remote::new(desk.clone(), "Mac".into(), pretend());
    let door = Behind { remote: Arc::downgrade(&remote), generation: 0 };

    let state: State = serde_json::from_value(door.answer(json!({"op": "state"})).unwrap()).unwrap();
    let agent = &state.agents[0];
    assert_eq!((agent.name.as_str(), agent.role.as_str(), agent.colors.len(), agent.status), ("Ana", "Revisa", 7, words::Status::Idle));
    let page: Page = serde_json::from_value(door.answer(json!({"op": "page", "talk": chat})).unwrap()).unwrap();
    let reply = page.items[1].reply.clone().unwrap();
    assert_eq!((page.items[1].text.as_str(), reply.to.as_str(), reply.text.as_str()), ("¿Todas?", said.id.as_str(), "Las pruebas pasan."));
    assert!(remote.answering(&chat, &said.id, "Vale").unwrap().contains("Las **pruebas** pasan."));
    assert!(remote.answering(&chat, "otro", "Vale").is_err());

    let react = |talk: &str, item: &str, emoji: &str| door.answer(json!({"op": "react", "talk": talk, "item": item, "emoji": emoji}));
    let mine = || desk.read(|s| s.chats[0].items[0].reactions.iter().map(|r| r.emoji.clone()).collect::<Vec<_>>());
    react(&chat, &said.id, "👍").unwrap();
    // The same again is not a way of taking it off.
    react(&chat, &said.id, "👍").unwrap();
    assert_eq!(mine(), ["👍"]);
    react(&chat, &said.id, "🎉").unwrap();
    assert_eq!(mine(), ["🎉"]);
    react(&chat, &said.id, "").unwrap();
    assert!(mine().is_empty());
    assert!(react(&chat, &said.id, "🔥").is_err());
    let hers = desk.read(|s| s.crew.members[0].items[0].id.clone());
    assert!(react(&chat, &hers, "👍").is_err());
    react(&state.agents[0].id, &hers, "👍").unwrap();
    assert!(desk.read(|s| !s.crew.members[0].items[0].reactions.is_empty()));
    let theirs: Page = serde_json::from_value(door.answer(json!({"op": "page", "talk": state.agents[0].id})).unwrap()).unwrap();
    assert_eq!((theirs.items[0].agent.as_str(), theirs.items[0].reactions.len()), ("Ana", 1));
    assert!(door.answer(json!({"op": "send", "talk": "agente:nadie", "text": "x"})).is_err());
    // What an automation found says which one it was, and one with nothing to tell already says it.
    let ran = |text: &str, quiet: u32| Item { ran: Some(bruh_core::model::Ran { id: "r".into(), name: "Gastos".into(), quiet }), ..Item::note(text, false) };
    assert_eq!(told::told(&[ran("Dos nuevos", 0), ran(&bruh_core::routine::silent("Gastos", 3), 3)]).iter().map(|i| i.text.as_str()).collect::<Vec<_>>(), ["**Corrí «Gastos»**\n\nDos nuevos", "Corrí «Gastos» 3 veces: sin novedades."]);
    let _ = std::fs::remove_dir_all(home);
}
/// The phone sends what was touched as plain words: in a group they are for the agent whose card is waiting.
#[test]
fn what_is_touched_on_the_phone_goes_to_the_agent_that_asked() {
    let home = std::env::temp_dir().join(format!("bruh-remote-{}", bruh_core::model::id()));
    std::fs::create_dir_all(&home).unwrap();
    let member = |id: &str| Member { profile: Profile { id: id.into(), name: id.into(), ..Profile::default() }, ..Member::default() };
    store::keep(&home.join("agentes.json"), &["ana", "leo"].map(member).to_vec()).unwrap();
    let desk = quiet(&home);
    let remote = Remote::new(desk.clone(), "Mac".into(), pretend());
    let door = Behind { remote: Arc::downgrade(&remote), generation: 0 };
    let card = |agent: &str| Item { agent: agent.into(), ..Item::note("```ask\n{\"fields\":[{\"label\":\"¿Seguimos?\",\"options\":[\"Sí\",\"No\"]}]}\n```", false) };
    // Who is given those words in a group where these agents have asked, in the order of the group. They may quote what one of them asked.
    let given = |all: bool, asked: &[&str], quoted: Option<&str>, words: &str| {
        let talk = desk.put_band(None, "Equipo", bruh_core::model::Band { members: vec!["ana".into(), "leo".into()], all, ..Default::default() }).unwrap();
        desk.edit(&talk, |c| c.items = asked.iter().map(|agent| card(agent)).collect());
        let reply = quoted.map_or_else(String::new, |who| desk.read(|s| s.chat(&talk).unwrap().items.iter().find(|i| i.agent == who).unwrap().id.clone()));
        door.answer(json!({"op": "send", "talk": talk, "text": words, "reply": reply})).unwrap();
        let had = ["ana", "leo"].into_iter().filter(|a| desk.read(|s| s.crew.items(&crew::seat(a, &talk)).unwrap().iter().any(|i| i.mine && i.text.ends_with(words)))).collect::<Vec<_>>();
        // And what it asks of the phone meanwhile is known to be of this message.
        assert_eq!(["ana", "leo"].into_iter().filter(|a| remote.said.lock().unwrap().contains_key(&format!("{ASKS}{}", crew::seat(a, &talk)))).collect::<Vec<_>>(), had);
        had
    };
    for all in [false, true] {
        assert_eq!(given(all, &["leo"], None, "Sí"), ["leo"]);
        assert_eq!(given(all, &["leo"], None, "¿Seguimos? No"), ["leo"]);
        assert_eq!(given(all, &["leo"], Some("leo"), "Sí"), ["leo"]);
        // Written by hand, or with the same question asked by both, it goes as any message there: to who answers for the group, or to all.
        let any: &[&str] = if all { &["ana", "leo"] } else { &["ana"] };
        assert_eq!(given(all, &["leo"], None, "mejor mañana"), any);
        assert_eq!(given(all, &["leo"], Some("leo"), "mejor mañana"), any);
        assert_eq!(given(all, &["leo", "ana"], None, "Sí"), any);
        // Quoting one of the two says which.
        for who in ["ana", "leo"] { assert_eq!(given(all, &["leo", "ana"], Some(who), "Sí"), [who]); }
    }
    desk.close();
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn what_the_phone_sets_of_agents_models_skills_and_files() {
    let home = std::env::temp_dir().join(format!("bruh-remote-edit-{}", bruh_core::model::id()));
    let programs = Client::ALL.into_iter().map(|c| (c, std::path::PathBuf::from("/usr/bin/false"))).collect();
    let project = home.join("tienda-web");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("src/pago.ts"), "x").unwrap();
    let desk = Desk::open(home.clone(), programs);
    desk.add_project(&project);
    desk.know_skills(vec![bruh_core::skills::Skill { name: "diseño:revisar".into(), path: "/x".into(), enabled: true, scope: "user".into(), ..Default::default() }]);
    let remote = Remote::new(desk.clone(), "Mac".into(), pretend());
    let door = Behind { remote: Arc::downgrade(&remote), generation: 0 };
    let ask = |v: Value| door.answer(v);

    let setup: words::Setup = serde_json::from_value(ask(json!({"op": "setup"})).unwrap()).unwrap();
    let claude = setup.families.iter().find(|f| f.id == "claude").unwrap();
    assert!(claude.models.iter().any(|m| m.id == "opus" && m.levels.iter().any(|l| l.id == "high")));
    assert!(setup.sounds.iter().any(|s| s.id == "arpa"));
    assert_eq!(ask(json!({"op": "skills"})).unwrap(), json!({"skills": [{"name": "revisar", "detail": "diseño"}]}));
    assert_eq!(ask(json!({"op": "files", "project": "0", "query": "pag"})).unwrap(), json!({"files": ["src/pago.ts"]}));
    assert_eq!(ask(json!({"op": "files", "project": "7", "query": ""})).unwrap(), json!({"files": []}));

    let mut sheet = words::Sheet { name: "Eva la nueva".into(), role: " Revisa ".into(), model: "opus".into(), effort: "high".into(), folder: "0".into(), ..words::Sheet::default() };
    let save = |sheet: &words::Sheet| ask(json!({"op": "save", "agent": sheet}));
    let id = save(&sheet).unwrap()["agent"].as_str().unwrap().to_owned();
    let read = || -> words::Sheet { serde_json::from_value(ask(json!({"op": "sheet", "id": id})).unwrap()).unwrap() };
    let made = read();
    assert_eq!((made.name.as_str(), made.role.as_str(), made.folder.as_str(), made.folder_name.as_str(), made.colors.len()), ("Eva-la-nueva", "Revisa", "0", "tienda-web", 7));
    // What the computer does not offer is refused, and nothing changes.
    for (field, value) in [("model", "gpt-1"), ("effort", "enorme"), ("folder", "9"), ("sound", "bocina"), ("client", "nadie")] {
        let mut bad = serde_json::to_value(&made).unwrap();
        bad[field] = json!(value);
        assert!(ask(json!({"op": "save", "agent": bad})).is_err(), "{field}");
    }
    assert_eq!(read(), made);
    // A folder of its own, chosen on the computer, stays when the phone changes something else.
    let mut kept = desk.read(|s| s.crew.members[0].profile.clone());
    kept.folder = Some("/otra/carpeta".into());
    desk.put_agent(kept).unwrap();
    let mut sheet_of_its_own = read();
    assert_eq!((sheet_of_its_own.folder.as_str(), sheet_of_its_own.folder_name.as_str()), ("*", "carpeta"));
    (sheet_of_its_own.can_edit, sheet_of_its_own.apps) = (false, Some(vec!["Inventada".into()]));
    save(&sheet_of_its_own).unwrap();
    desk.read(|s| { let p = &s.crew.members[0].profile; assert_eq!((p.folder.as_deref(), p.can_edit, p.apps.clone()), (Some("/otra/carpeta"), false, Some(vec![]))) });
    // Two cannot share a name.
    sheet.name = "eva-la-nueva".into();
    assert!(save(&sheet).is_err());
    // Naming an agent in a new task sends it to the agent.
    let new = ask(json!({"op": "new", "text": "@Eva-la-nueva mira esto", "client": "claude", "model": "opus", "effort": "low"})).unwrap()["talk"].as_str().unwrap().to_owned();
    desk.read(|s| { let c = s.chat(&new).unwrap(); assert_eq!((c.engine.model.as_str(), c.engine.effort.as_str(), c.items[0].mine), ("opus", "low", true)); });
    assert!(ask(json!({"op": "new", "text": "x", "client": "claude", "model": "gpt-1"})).is_err());
    // The model of an open conversation and of an agent is changed from the phone, and the phone reads it back.
    let change = |talk: &str, client: &str, model: &str, effort: &str| ask(json!({"op": "engine", "talk": talk, "client": client, "model": model, "effort": effort}));
    change(&new, "claude", "sonnet", "max").unwrap();
    desk.read(|s| { let c = s.chat(&new).unwrap(); assert_eq!((c.engine.model.as_str(), c.engine.effort.as_str()), ("sonnet", "max")); });
    let told = || -> State { serde_json::from_value(ask(json!({"op": "state"})).unwrap()).unwrap() };
    assert_eq!(told().talks.iter().find(|t| t.id == new).unwrap().engine, words::Engine { client: "claude".into(), model: "sonnet".into(), effort: "max".into() });
    change(&new, "", "", "").unwrap();
    assert_eq!((told().talks.iter().find(|t| t.id == new).unwrap().engine.clone(), told().auto), (words::Engine::default(), desk.expected(&Engine::default()).client.command().to_owned()));
    change(&id, "claude", "haiku", "").unwrap();
    assert_eq!(read().model, "haiku");
    for (talk, client, model) in [(new.as_str(), "claude", "gpt-1"), (new.as_str(), "nadie", ""), ("no-está", "claude", "opus"), (id.as_str(), "", "")] {
        assert!(change(talk, client, model, "").is_err(), "{talk} {client} {model}");
    }

    ask(json!({"op": "remove", "id": id})).unwrap();
    assert!(ask(json!({"op": "sheet", "id": id})).is_err() && ask(json!({"op": "remove", "id": id})).is_err());
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn what_the_phone_reads_of_changes_and_pictures() {
    let base = std::env::temp_dir().join(format!("bruh-remote-{}", bruh_core::model::id()));
    let (home, folder) = (base.join("casa"), base.join("a/proyecto"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("uno.ts"), "const a = 1;\nconst b = 2;\n").unwrap();
    std::fs::write(base.join("fuera.gif"), b"GIF89a-fuera").unwrap();
    let album = Album::open(&home, &folder).unwrap();
    let before = album.take().unwrap();
    std::fs::write(folder.join("uno.ts"), "const a = 1;\nconst b = 3;\n").unwrap();
    std::fs::write(folder.join(".env"), "CLAVE=secreta\n").unwrap();
    std::fs::write(folder.join("gato.gif"), b"GIF89a-gato").unwrap();
    std::fs::write(folder.join("falso.png"), "no soy una imagen").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(base.join("fuera.gif"), folder.join("salida.gif")).unwrap();
    let after = album.take().unwrap();
    let files = album.between(&before, &after).unwrap();
    let desk = Desk::open(home, Client::ALL.into_iter().map(|c| (c, std::path::PathBuf::from("/usr/bin/false"))).collect());
    let chat = desk.start(New::default());
    let done = Item { changes: Some(Changes { folder: folder.to_string_lossy().into_owned(), before, after, files, ..Changes::default() }), ..Item::note("Hecho", false) };
    desk.edit(&chat, |c| c.items = vec![done.clone()]);
    let remote = Remote::new(desk, "Mac".into(), pretend());
    let door = Behind { remote: Arc::downgrade(&remote), generation: 0 };

    for item in ["", done.id.as_str()] {
        let told: words::Files = serde_json::from_value(door.answer(json!({"op": "changes", "talk": chat, "item": item})).unwrap()).unwrap();
        assert!(told.files.iter().any(|f| f.path == "uno.ts" && (f.added, f.removed, f.kind.as_str()) == (1, 1, "M")));
    }
    let diff = |path: &str| door.answer(json!({"op": "diff", "talk": chat, "item": done.id, "path": path})).map(|v| serde_json::from_value::<words::Diff>(v).unwrap());
    let told = diff("uno.ts").unwrap();
    assert_eq!(told.rows.iter().map(|r| (r.kind, r.old, r.new, r.text.as_str())).collect::<Vec<_>>(), [(0, 1, 1, "const a = 1;"), (2, 2, 0, "const b = 2;"), (1, 0, 2, "const b = 3;")]);
    assert!(!told.longer && told.rows[2].mark.len() == 2);
    // A file with keys never travels, and only what the answer changed can be named.
    let secret = diff(".env").unwrap();
    assert!(secret.rows.is_empty() && secret.note.contains("claves"));
    assert!(diff("../fuera.gif").is_err() && diff("otro.ts").is_err());
    assert!(door.answer(json!({"op": "changes", "talk": "otra"})).is_err());
    // A file too long for a phone travels cut, and says so.
    let long = rows(&format!("@@ -0,0 +1,2500 @@\n{}", "+x\n".repeat(2500)));
    assert!(long.longer && long.rows.len() == ROWS);

    let page: Page = serde_json::from_value(door.answer(json!({"op": "page", "talk": chat})).unwrap()).unwrap();
    let pictures = &page.items[0].pictures;
    let picture = |name: &str| door.answer(json!({"op": "picture", "talk": chat, "item": done.id, "index": pictures.iter().position(|p| p == name).unwrap()}));
    assert_eq!(picture("gato.gif").unwrap()["data"], STANDARD.encode(b"GIF89a-gato"));
    // What only says it is a picture, and a link that leads out of the project, stay here.
    assert!(picture("falso.png").is_err());
    #[cfg(unix)]
    assert!(picture("salida.gif").is_err());
    assert!(door.answer(json!({"op": "picture", "talk": chat, "item": done.id, "index": 40})).is_err());
    let _ = std::fs::remove_dir_all(base);
}
#[test]
fn the_work_of_an_answer_travels_without_its_keys() {
    let base = std::env::temp_dir().join(format!("bruh-remote-work-{}", bruh_core::model::id()));
    let home = base.join("home");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("informe.md"), "# Ventas").unwrap();
    std::fs::write(base.join(".env"), "CLAVE=secreta").unwrap();
    let desk = Desk::open(home, Client::ALL.into_iter().map(|c| (c, std::path::PathBuf::from("/usr/bin/false"))).collect());
    let chat = desk.start(New::default());
    let step = |detail: &str, output: &str| Step { kind: bruh_core::model::Kind::Command, title: "Ejecutó un comando".into(), detail: detail.into(), output: output.into(), ..Step::default() };
    let done = Item { steps: vec![step("env", "\u{1b}[32mAPI_KEY=abcdef123456\u{1b}[0m\n10%\r100%"), step("cat .env", "CLAVE=secreta")], files: [".env", "informe.md"].map(|f| base.join(f).to_string_lossy().into_owned()).into(), ..Item::note("Hecho", false) };
    desk.edit(&chat, |c| c.items = vec![done.clone()]);
    let remote = Remote::new(desk, "Mac".into(), pretend());
    let door = Behind { remote: Arc::downgrade(&remote), generation: 0 };

    for item in ["", done.id.as_str(), "vivo-ya-acabado"] {
        let told: words::Work = serde_json::from_value(door.answer(json!({"op": "work", "talk": chat, "item": item})).unwrap()).unwrap();
        assert_eq!((told.item.as_str(), told.steps.len(), told.more), (done.id.as_str(), 2, 0));
        assert_eq!((told.steps[0].output.as_str(), told.steps[0].hidden), ("API_KEY=•••\n100%", false));
        assert!(told.steps[1].hidden && told.steps[1].output.is_empty() && told.steps[1].detail.is_empty());
        assert_eq!(told.files.iter().map(|f| (f.name.as_str(), f.index, f.size)).collect::<Vec<_>>(), [("informe.md", 1, 8)]);
    }
    let file = |index: u32| door.answer(json!({"op": "file", "talk": chat, "item": done.id, "index": index}));
    assert_eq!(file(1).unwrap()["data"], STANDARD.encode("# Ventas"));
    assert!(file(0).is_err() && file(9).is_err());
    assert!(door.answer(json!({"op": "work", "talk": chat, "item": "otro"})).is_err());
    // User-attached and assistant-produced videos, audio and documents travel in `page.items[*].files` without secrets.
    std::fs::write(base.join("clip.mp4"), b"fake-mp4").unwrap();
    std::fs::write(base.join("Nota.m4a"), b"fake-m4a").unwrap();
    let asked = Item { files: [base.join("clip.mp4"), base.join("Nota.m4a"), base.join(".env")].map(|p| p.to_string_lossy().into_owned()).into(), ..Item::mine("Mira esto") };
    remote.desk.edit(&chat, |c| c.items.push(asked.clone()));
    let page: Page = serde_json::from_value(door.answer(json!({"op": "page", "talk": chat})).unwrap()).unwrap();
    let mine = page.items.iter().find(|i| i.id == asked.id).unwrap();
    assert_eq!(mine.files.iter().map(|f| (f.name.as_str(), f.kind.as_str(), f.index)).collect::<Vec<_>>(), [("clip.mp4", "video", 0), ("Nota.m4a", "audio", 1)]);
    let answer_item = page.items.iter().find(|i| i.id == done.id).unwrap();
    assert_eq!(answer_item.files.iter().map(|f| (f.name.as_str(), f.kind.as_str(), f.index)).collect::<Vec<_>>(), [("informe.md", "file", 1)]);
    assert_eq!(door.answer(json!({"op": "file", "talk": chat, "item": asked.id, "index": 0})).unwrap()["data"], STANDARD.encode(b"fake-mp4"));
    assert!(door.answer(json!({"op": "file", "talk": chat, "item": asked.id, "index": 2})).is_err());
    let _ = std::fs::remove_dir_all(base);
}
#[test]
fn a_day_counts_only_what_the_user_sent_since_it_began() {
    let at = |created: f64, mine: bool, auto: bool| Item { created, mine, auto, ..Item::default() };
    let one = [at(5.0, true, false), at(20.0, true, false), at(21.0, false, false), at(22.0, true, true)];
    let two = [at(30.0, true, false), at(31.0, true, false)];
    let told = day([("a", Some("/x/tienda"), &one[..]), ("b", Some("/x/informes"), &two[..]), ("c", None, &one[..1])].into_iter(), 10.0).unwrap();
    assert_eq!((told.sent, told.talks, told.project.as_str()), (3, 2, "informes"));
    assert!(day([("a", None, &one[..1])].into_iter(), 10.0).is_none());
    let by = |model: &str, seconds: f64, part: bool| Item { created: 40.0, model: model.into(), client: Some(Client::Claude), seconds, part, ..Item::default() };
    let worked = [at(30.0, true, false), by("claude-opus-5-6", 60.4, false), by("claude-opus-5-6", 0.0, true), by("claude-sonnet-5-6", 12.0, false), by("claude-sonnet-5-6", 8.0, false), by("claude-opus-5-6", 3.0, false), by("claude-opus-5-6", 3.0, false)];
    let told = day([("a", None, &worked[..])].into_iter(), 10.0).unwrap();
    assert_eq!((told.model.as_str(), told.client.as_str(), told.seconds), ("Opus 5.6", "claude", 86));
}
#[test]
fn what_the_phone_is_told_of_colours_done_ones_and_tokens() {
    let home = std::env::temp_dir().join(format!("bruh-remote-new-{}", bruh_core::model::id()));
    std::fs::create_dir_all(&home).unwrap();
    let spent = (0..20).map(|n| crew::Spent { at: n as f64, sent: n, cached: 1, written: 0 }).collect();
    let ana = Member { profile: Profile { name: "Ana".into(), sound: "arpa".into(), ..Profile::default() }, spent, ..Member::default() };
    store::keep(&home.join("agentes.json"), &vec![ana]).unwrap();
    let desk = Desk::open(home.clone(), Client::ALL.into_iter().map(|c| (c, std::path::PathBuf::from("/usr/bin/false"))).collect());
    let (old, fresh) = (desk.start(New::default()), desk.start(New::default()));
    for chat in [&old, &fresh] { desk.edit(chat, |c| c.items = vec![Item::mine("Hola"), Item::note("Hecho", false)]); }
    desk.edit(&old, |c| c.updated = bruh_core::model::now() - 2.0 * crate::sides::marks::REST);
    let remote = Remote::new(desk, "Mac".into(), pretend());
    let door = Behind { remote: Arc::downgrade(&remote), generation: 0 };
    let told = || -> State { serde_json::from_value(door.answer(json!({"op": "state"})).unwrap()).unwrap() };
    let done = |state: &State, id: &str| state.talks.iter().find(|t| t.id == id).unwrap().done;
    let first = told();
    assert_eq!((done(&first, &old), done(&first, &fresh), first.theme), (true, false, None));
    let ana = &first.agents[0];
    assert_eq!((ana.sound.as_str(), ana.spent.tasks, ana.spent.bars.len(), ana.spent.bars[15], ana.spent.total, ana.spent.now), ("arpa", 20, TASKS, 20, 210, false));
    // What the window keeps: opened just now it is not done any more, and closed by hand it is.
    let mut marks = Marks::default();
    marks.touch(&old, bruh_core::model::now());
    marks.close(&fresh, bruh_core::model::now() + 1.0);
    remote.marks(&marks);
    assert_eq!((done(&told(), &old), done(&told(), &fresh)), (false, true));
    let theme = crate::scenery::phone_theme(crate::scenery::backdrop_of("sand")).unwrap();
    assert!(theme.light.ground != theme.dark.ground && theme.light.accent.is_some() && crate::scenery::phone_theme(crate::scenery::backdrop_of("natural")).is_none());
    remote.theme(Some(theme));
    assert_eq!(told().theme, Some(theme));
    let (tell, opened) = std::sync::mpsc::channel();
    remote.on_deed(move |deed| { let _ = tell.send(deed); });
    door.answer(json!({"op": "seen", "talk": old})).unwrap();
    assert_eq!(opened.try_recv().ok(), Some(Deed::Used(old)));
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn the_song_is_told_only_when_it_changes() {
    use bruh_system::music::{Song, View};
    let song = |position: f64, playing: bool| View { song: Some(Song { title: "Persiana Americana".into(), artist: "Soda Stereo".into(), duration: 290.0, position, playing, ..Song::default() }), ..View::default() };
    assert!(tune_of(&View::default(), 0.0).is_none());
    let one = tune_of(&song(10.0, true), 0.0).unwrap();
    assert!((bruh_core::model::now() - one.began - 10.0).abs() < 0.5 && one.colors.iter().all(|c| *c != 0 && *c <= 0xFFFFFF));
    assert!(one.like(&tune_of(&song(10.9, true), 0.0).unwrap()));
    for other in [song(60.0, true), song(10.0, false)] { assert!(!one.like(&tune_of(&other, 0.0).unwrap())); }
    assert!(!one.like(&tune_of(&song(10.0, true), 128.0).unwrap()));
}
#[test]
fn what_the_phone_puts_in_order() {
    let home = std::env::temp_dir().join(format!("bruh-remote-order-{}", bruh_core::model::id()));
    let programs = Client::ALL.into_iter().map(|c| (c, std::path::PathBuf::from("/usr/bin/false"))).collect();
    let (shop, notes) = (home.join("tienda-web"), home.join("notas"));
    for folder in [&shop, &notes] { std::fs::create_dir_all(folder).unwrap(); std::fs::write(folder.join("algo.txt"), "x").unwrap(); }
    let desk = Desk::open(home.join("casa"), programs);
    for folder in [&shop, &notes] { desk.add_project(folder); }
    let chat = |folder: Option<&std::path::Path>| {
        let id = desk.start(New { project: folder.map(|f| f.to_string_lossy().into_owned()), ..New::default() });
        desk.edit(&id, |c| c.items = vec![Item::note("Hola", true), Item::note("Listo", false)]);
        id
    };
    let (loose, one, two, note) = (chat(None), chat(Some(&shop)), chat(Some(&shop)), chat(Some(&notes)));
    let remote = Remote::new(desk.clone(), "Mac".into(), pretend());
    let door = Behind { remote: Arc::downgrade(&remote), generation: 0 };
    let (tell, deeds) = std::sync::mpsc::channel();
    remote.on_deed(move |deed| { let _ = tell.send(deed); });
    let ask = |v: Value| door.answer(v);
    let told = || -> State { serde_json::from_value(ask(json!({"op": "state"})).unwrap()).unwrap() };
    let row = |id: &str| told().talks.into_iter().find(|t| t.id == id);

    ask(json!({"op": "rename", "talk": one, "title": "  El pago  "})).unwrap();
    assert_eq!(row(&one).unwrap().title, "El pago");
    ask(json!({"op": "close", "talk": one, "done": true})).unwrap();
    assert!(row(&one).unwrap().done);
    ask(json!({"op": "close", "talk": one, "done": false})).unwrap();
    assert!(!row(&one).unwrap().done);
    assert_eq!(ask(json!({"op": "erase", "talk": loose})).unwrap(), json!({"kept": 0}));
    assert!(row(&loose).is_none() && ask(json!({"op": "erase", "talk": loose})).is_err());
    assert_eq!(deeds.try_iter().collect::<Vec<_>>(), [Deed::Closed(one.clone(), true), Deed::Closed(one.clone(), false), Deed::Gone(loose)]);
    for op in ["rename", "close"] { assert!(ask(json!({"op": op, "talk": "no-está", "title": "x", "done": true})).is_err()); }

    // The place and the name have to agree: the list may have moved since the phone read it.
    assert!(ask(json!({"op": "unlink", "project": "1", "name": "tienda-web", "erase": true})).is_err());
    // Let go, its conversations stay; erased, they go. Its folder is there in both.
    ask(json!({"op": "unlink", "project": "1", "name": "notas"})).unwrap();
    assert!(row(&note).is_some());
    ask(json!({"op": "unlink", "project": "0", "name": "tienda-web", "erase": true})).unwrap();
    assert!(row(&one).is_none() && row(&two).is_none() && row(&note).is_some() && told().projects.is_empty());
    assert!(desk.read(|s| s.prefs.project.is_none()) && shop.join("algo.txt").exists() && notes.join("algo.txt").exists());
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn what_was_put_away_comes_back_and_what_was_asked_apart_is_told() {
    let home = std::env::temp_dir().join(format!("bruh-remote-away-{}", bruh_core::model::id()));
    let desk = Desk::open(home.clone(), Client::ALL.into_iter().map(|c| (c, std::path::PathBuf::from("/usr/bin/false"))).collect());
    let note = bruh_core::model::QuickNote { id: "q".into(), question: "¿Cuánto falta?".into(), answer: "Dos pasos.".into(), client: Some(Client::Claude), model: "claude-haiku-5-5".into() };
    let chat = |title: &str| {
        let id = desk.start(New::default());
        desk.edit(&id, |c| (c.title, c.items) = (title.into(), vec![Item::mine("Hola"), Item { quick: vec![note.clone()], client: Some(Client::Claude), ..Item::note("Listo\nY más", false) }]));
        id
    };
    let (one, two) = (chat("Uno"), chat("Dos"));
    desk.edit(&two, |c| c.automation = Some("rutina".into()));
    let remote = Remote::new(desk.clone(), "Mac".into(), pretend());
    let door = Behind { remote: Arc::downgrade(&remote), generation: 0 };
    let (tell, deeds) = std::sync::mpsc::channel();
    remote.on_deed(move |deed| { let _ = tell.send(deed); });
    let ask = |v: Value| door.answer(v);
    let row = |id: &str| serde_json::from_value::<State>(ask(json!({"op": "state"})).unwrap()).unwrap().talks.into_iter().find(|t| t.id == id);
    let away = || serde_json::from_value::<words::Archive>(ask(json!({"op": "archived"})).unwrap()).unwrap().talks;
    assert!(!row(&one).unwrap().auto && row(&two).unwrap().auto);
    // One that ended badly says so without another status, which a phone of before would not read.
    desk.edit(&two, |c| { c.news = true; if let Some(i) = c.items.last_mut() { i.failed = true; } });
    assert!(!row(&one).unwrap().failed && row(&two).is_some_and(|t| t.failed && t.status == words::Status::Ready));

    // The automations are told, with no word of what they do.
    let told = || serde_json::from_value::<State>(ask(json!({"op": "state"})).unwrap()).unwrap().automations;
    assert!(told().is_empty());
    let daily = bruh_core::routine::Routine { id: "r".into(), name: "Ventas".into(), prompt: "Lee el secreto".into(), on: true, ..Default::default() };
    desk.routine(daily.clone());
    desk.routine(bruh_core::routine::Routine { id: "s".into(), on: false, failed: true, name: "Precios".into(), ..daily.clone() });
    // Routine::title falls back to the prompt when no name was given. Never send that fallback.
    desk.routine(bruh_core::routine::Routine { id: "unnamed".into(), name: String::new(), ..daily });
    let all = told();
    assert_eq!(all.iter().map(|a| (a.name.as_str(), a.on, a.next.is_some(), a.failed)).collect::<Vec<_>>(), [("Ventas", true, true, false), ("Precios", false, false, false), (t!("Automatización"), true, true, false)]);
    assert!(!all[0].when.is_empty() && !serde_json::to_string(&all).unwrap().contains("secreto"));

    let page: Page = serde_json::from_value(ask(json!({"op": "page", "talk": one})).unwrap()).unwrap();
    assert_eq!(page.items[1].quick, [words::Quick { id: "q".into(), question: "¿Cuánto falta?".into(), answer: "Dos pasos.".into(), model: "Claude Haiku 5.5".into(), client: "claude".into(), pending: false }]);
    assert!(page.quick.is_empty() && ask(json!({"op": "promote", "talk": one, "id": "q"})).is_err());

    assert_eq!(ask(json!({"op": "archive", "talk": one})).unwrap(), json!({"kept": 0}));
    assert!(row(&one).is_none() && ask(json!({"op": "archive", "talk": one})).is_err());
    let kept = away();
    assert_eq!((kept.len(), kept[0].id.as_str(), kept[0].title.as_str(), kept[0].client.as_str(), kept[0].messages), (1, one.as_str(), "Uno", "claude", 2));
    assert_eq!(ask(json!({"op": "restore", "id": one})).unwrap(), json!({"talk": one}));
    assert!(away().is_empty() && row(&one).is_some_and(|t| t.title == "Uno") && ask(json!({"op": "restore", "id": one})).is_err());
    assert_eq!(deeds.try_iter().collect::<Vec<_>>(), [Deed::Gone(one.clone()), Deed::Closed(one.clone(), false)]);
    // One that was put away meanwhile is erased all the same.
    desk.archive(&two, false).unwrap();
    assert_eq!(ask(json!({"op": "erase", "talk": two})).unwrap(), json!({"kept": 0}));
    assert!(away().is_empty() && row(&two).is_none());
    let _ = std::fs::remove_dir_all(home);
}
/// A desk of a home that is not of the user, with no model to call.
fn quiet(home: &Path) -> Arc<Desk> { Desk::open(home.to_path_buf(), Client::ALL.into_iter().map(|c| (c, std::path::PathBuf::from("/usr/bin/false"))).collect()) }
/// A home with the file of before: the key in it, and a phone that knows it.
fn before(name: &str) -> (std::path::PathBuf, Identity) {
    let home = std::env::temp_dir().join(format!("bruh-remote-{name}-{}", bruh_core::model::id()));
    std::fs::create_dir_all(&home).unwrap();
    let identity = Identity::new().unwrap();
    std::fs::write(home.join("movil.json"), json!({"on": false, "identity": identity, "devices": [{"id": "a", "name": "iPhone", "since": 1, "seen": 2}]}).to_string()).unwrap();
    (home, identity)
}
fn filed(home: &Path) -> Value { serde_json::from_slice(&std::fs::read(home.join("movil.json")).unwrap()).unwrap() }
/// A keychain that does not do as it is told.
#[derive(Default)]
struct Stubborn { kept: Pretend, /** Does not write. */ shut: AtomicBool, /** Writes something else. */ garbles: AtomicBool, /** Has it and does not give it, as when the user says no. */ refuses: AtomicBool }
impl Secrets for Stubborn {
    fn has(&self, name: &str) -> bool { self.kept.has(name) }
    fn read(&self, name: &str) -> Option<String> { self.kept.read(name).filter(|_| !self.refuses.load(Ordering::Relaxed)) }
    fn save(&self, name: &str, value: Option<&str>) -> Done<()> {
        if self.shut.load(Ordering::Relaxed) { return Err("cerrado".into()); }
        self.kept.save(name, if self.garbles.load(Ordering::Relaxed) { Some("otra cosa") } else { value })
    }
}
#[test]
fn the_key_of_before_moves_to_the_keychain_as_it_is() {
    let (home, identity) = before("muda");
    let secrets = Arc::new(Pretend::default());
    let open = || Remote::asleep(quiet(&home), "Mac".into(), Some(secrets.clone()));
    let remote = open();
    // Moved also with the access off, and the phones stay.
    remote.wake();
    assert_eq!(secrets.read(key::KEY).unwrap(), serde_json::to_string(&identity).unwrap(), "not a letter of it changes");
    let on_disk = filed(&home);
    assert!(on_disk["identity"].is_null() && !on_disk.to_string().contains(serde_json::to_value(&identity).unwrap()["key"].as_str().unwrap()));
    assert_eq!((on_disk["devices"][0]["id"].as_str(), on_disk["devices"][0]["access"].as_str()), (Some("a"), Some("all")));
    assert!(!remote.on() && remote.trouble().is_none());
    // Another day it comes from there, and it is the one the phones know.
    let again = open();
    again.wake();
    assert!(again.room().is_none(), "with the access off nobody asks the keychain");
    assert_eq!(again.identity().unwrap().fingerprint().unwrap(), identity.fingerprint().unwrap());
    assert!(filed(&home)["identity"].is_null());
    // Windows keeps no more than this in one.
    assert!(secrets.read(key::KEY).unwrap().len() < 2560);
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn a_keychain_that_fails_leaves_the_key_in_the_file_and_says_so() {
    let (home, identity) = before("falla");
    let secrets = Arc::new(Stubborn::default());
    let open = || Remote::asleep(quiet(&home), "Mac".into(), Some(secrets.clone()));
    let same = |one: &Remote| assert_eq!(one.identity().unwrap().fingerprint().unwrap(), identity.fingerprint().unwrap());
    for broken in [&secrets.shut, &secrets.garbles] {
        broken.store(true, Ordering::Relaxed);
        let remote = open();
        remote.wake();
        same(&remote);
        assert_eq!(filed(&home)["identity"], serde_json::to_value(&identity).unwrap());
        assert!(remote.untold().is_some_and(|why| why.contains("sigue en un archivo")) && remote.untold().is_none() && remote.trouble().is_some());
        broken.store(false, Ordering::Relaxed);
    }
    // Once it works, the one of the file wins over what was left there.
    let remote = open();
    remote.wake();
    same(&remote);
    assert!(filed(&home)["identity"].is_null() && remote.trouble().is_none());
    assert_eq!(secrets.read(key::KEY).unwrap(), serde_json::to_string(&identity).unwrap());
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn a_key_that_is_not_given_is_never_replaced_and_one_that_is_gone_only_when_told() {
    let (home, identity) = before("pierde");
    let secrets = Arc::new(Stubborn::default());
    let open = || Remote::asleep(quiet(&home), "Mac".into(), Some(secrets.clone()));
    open().wake();
    let kept = secrets.kept.read(key::KEY);
    secrets.refuses.store(true, Ordering::Relaxed);
    let remote = open();
    for _ in 0..3 { assert!(remote.identity().is_err()); }
    assert_eq!(secrets.kept.read(key::KEY), kept);
    // The user says yes the next time.
    secrets.refuses.store(false, Ordering::Relaxed);
    assert_eq!(remote.identity().unwrap().fingerprint().unwrap(), identity.fingerprint().unwrap());
    // Erased from outside: first it is said, and then there is a new one.
    secrets.kept.save(key::KEY, None).unwrap();
    let remote = open();
    assert!(remote.identity().err().unwrap().contains("ya no está en el llavero") && !secrets.has(key::KEY));
    assert_ne!(remote.identity().unwrap().fingerprint().unwrap(), identity.fingerprint().unwrap());
    assert!(secrets.has(key::KEY) && filed(&home)["identity"].is_null());
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn a_new_key_goes_straight_to_the_keychain_and_a_home_of_its_own_keeps_it_in_the_file() {
    let home = std::env::temp_dir().join(format!("bruh-remote-nueva-{}", bruh_core::model::id()));
    std::fs::create_dir_all(&home).unwrap();
    let secrets = pretend();
    let remote = Remote::asleep(quiet(&home), "Mac".into(), secrets.clone());
    remote.identity().unwrap();
    assert!(secrets.unwrap().has(key::KEY) && filed(&home)["identity"].is_null());
    let alone = Remote::asleep(quiet(&home), "Mac".into(), None);
    let new = alone.identity().unwrap();
    alone.keep().unwrap();
    assert_eq!(filed(&home)["identity"], serde_json::to_value(&new).unwrap());
    let _ = std::fs::remove_dir_all(home);
}
/// The window only says what it wants: with the keychain waiting for the user, it goes on.
#[test]
fn the_window_does_not_wait_for_the_keychain() {
    struct Slow(Pretend, Mutex<()>);
    impl Secrets for Slow {
        fn has(&self, name: &str) -> bool { self.0.has(name) }
        fn read(&self, name: &str) -> Option<String> { let _asked = self.1.lock().unwrap(); self.0.read(name) }
        fn save(&self, name: &str, value: Option<&str>) -> Done<()> { self.0.save(name, value) }
    }
    let (home, _) = before("espera");
    let secrets = Arc::new(Slow(Pretend::default(), Mutex::default()));
    let asked = secrets.1.lock().unwrap();
    let remote = Remote::new(quiet(&home), "Mac".into(), Some(secrets.clone()));
    let (told, done) = std::sync::mpsc::channel();
    let window = remote.clone();
    std::thread::spawn(move || {
        window.wish(true);
        window.wish(false);
        let _ = (window.wished(), window.on(), window.relay(), window.room(), window.devices(), window.offered(), window.trouble());
        window.limit("a", |d| d.access = words::Access::View).unwrap();
        told.send(()).unwrap();
    });
    done.recv_timeout(Duration::from_secs(5)).expect("the window goes on");
    drop(asked);
    remote.settle();
    // The change of meanwhile is kept, and the key is gone from the file.
    let _one = remote.turning.lock().unwrap();
    assert!(!remote.on() && filed(&home)["devices"][0]["access"] == "view");
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn a_phone_just_paired_is_offered_to_approve_and_the_ones_before_are_not_touched() {
    use words::Access;
    let (home, _) = before("ofrece");
    let remote = Remote::asleep(quiet(&home), "Mac".into(), pretend());
    let door = Behind { remote: Arc::downgrade(&remote), generation: 0 };
    let old = remote.devices()[0].0.clone();
    let phone = |id: &str| Device { id: id.into(), name: "Pixel".into(), access: Access::Write, ..Device::default() };
    assert!(remote.offered().is_none(), "one that was here is not asked about");
    door.devices_at(1, &[old.clone(), phone("b")]).unwrap();
    assert_eq!(remote.offered().unwrap().id, "b");
    // Connecting again does not take the question away; «Ahora no» does, and leaves it as it was.
    door.devices_at(2, &[old.clone(), Device { seen: 9, ..phone("b") }]).unwrap();
    assert!(remote.offered().is_some());
    remote.answer_offer("b", false).unwrap();
    assert!(remote.offered().is_none());
    door.devices_at(3, &[old.clone(), phone("b"), phone("c")]).unwrap();
    remote.answer_offer("c", true).unwrap();
    assert!(remote.offered().is_none());
    assert_eq!(remote.devices().into_iter().map(|(d, _)| (d.id, d.access)).collect::<Vec<_>>(), [("a".into(), Access::All), ("b".into(), Access::Write), ("c".into(), Access::All)]);
    // Choosing in its row answers it too.
    door.devices_at(4, &[old.clone(), phone("b"), phone("c"), phone("d")]).unwrap();
    remote.limit("d", |d| d.access = Access::View).unwrap();
    assert!(remote.offered().is_none());
    let _ = std::fs::remove_dir_all(home);
}
/// What was kept before there were levels goes on as it was, and what is chosen with the access off is kept too.
#[test]
fn a_phone_of_before_keeps_everything_until_the_user_limits_it() {
    use words::Access;
    let home = std::env::temp_dir().join(format!("bruh-remote-limit-{}", bruh_core::model::id()));
    std::fs::create_dir_all(&home).unwrap();
    let identity = Identity::new().unwrap();
    std::fs::write(home.join("movil.json"), json!({"on": false, "identity": identity, "devices": [{"id": "a", "name": "iPhone", "since": 1, "seen": 2}, {"id": "b", "name": "Pixel", "since": 1, "seen": 2}]}).to_string()).unwrap();
    let open = || Remote::asleep(quiet(&home), "Mac".into(), None);
    let remote = open();
    assert!(remote.devices().iter().all(|(d, _)| (d.access, d.until, d.days) == (Access::All, None, 0)));
    remote.limit("a", |d| { d.access = Access::View; d.lend(7); }).unwrap();
    remote.limit("nadie", |d| d.access = Access::View).unwrap();
    drop(remote);
    let again = open();
    let kept: Vec<_> = again.devices().into_iter().map(|(d, _)| (d.name.clone(), d.access, d.days, d.until.is_some())).collect();
    assert_eq!(kept, [("iPhone".into(), Access::View, 7, true), ("Pixel".into(), Access::All, 0, false)]);
    assert_eq!(again.identity().unwrap().fingerprint().unwrap(), identity.fingerprint().unwrap());
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn stale_seen_revision_never_overwrites_revocation_and_errors_are_not_ignored() {
    let home = std::env::temp_dir().join(format!("bruh-remote-rev-{}", bruh_core::model::id()));
    std::fs::create_dir_all(&home).unwrap();
    let desk = Desk::open(home.clone(), Client::ALL.into_iter().map(|c| (c, std::path::PathBuf::from("/usr/bin/false"))).collect());
    let remote = Remote::new(desk, "Mac".into(), pretend());
    let door = Behind { remote: Arc::downgrade(&remote), generation: 0 };
    let phone = Device { id: "p1".into(), name: "iPhone".into(), since: 1, seen: 10, ..Device::default() };

    // Revision 1 pairs the phone, revision 2 revokes it.
    door.devices_at(1, std::slice::from_ref(&phone)).unwrap();
    door.devices_at(2, &[]).unwrap();

    // A delayed `seen` update carrying an older revision (1) or equal revision (2) must NOT resurrect the phone.
    remote.joined.store(false, Ordering::Relaxed);
    let mut stale_seen = phone.clone();
    stale_seen.seen = 999;
    door.devices_at(1, std::slice::from_ref(&stale_seen)).unwrap();
    door.devices_at(2, std::slice::from_ref(&stale_seen)).unwrap();
    assert!(remote.devices().is_empty());
    let on_disk: Kept = store::load(&home.join("movil.json")).unwrap();
    assert!(on_disk.devices.is_empty());
    assert!(!remote.joined.load(Ordering::Relaxed));

    // A callback from an older host generation must also be ignored.
    remote.kept.lock().unwrap().generation = 1;
    remote.kept.lock().unwrap().revision = 0;
    door.devices_at(99, std::slice::from_ref(&stale_seen)).unwrap();
    assert!(remote.devices().is_empty());

    // Persistence failures must propagate instead of being discarded with `let _ =`, and must not mutate in-memory state.
    std::fs::remove_file(home.join("movil.json")).unwrap();
    std::fs::create_dir(home.join("movil.json")).unwrap();
    assert!(remote.remove("p1").is_err());
    assert!(remote.limit("p1", |d| d.access = words::Access::View).is_err());
    let current_door = Behind { remote: Arc::downgrade(&remote), generation: 1 };
    assert!(current_door.devices_at(1, std::slice::from_ref(&phone)).is_err());
    assert!(remote.devices().is_empty());
    assert!(!remote.joined.load(Ordering::Relaxed));

    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn a_booted_simulator_is_told_by_its_runtime() {
    let said = |runtime: &str, state: &str| any_booted(&json!({"devices": {runtime: [{"state": state}]}}));
    assert!(said("com.apple.CoreSimulator.SimRuntime.iOS-27-0", "Booted"));
    assert!(!said("com.apple.CoreSimulator.SimRuntime.iOS-27-0", "Shutdown") && !said("com.apple.CoreSimulator.SimRuntime.watchOS-12-0", "Booted") && !any_booted(&json!({})));
}
#[test]
fn windows_by_their_names() {
    assert_eq!(["5 horas", "Semana", "3 días", "Plan", "Semana Opus"].map(minutes), [300, 10080, 4320, 0, 10080]);
}
#[test]
fn what_an_agent_saw_travels_by_its_name_and_no_larger_than_asked() {
    use bruh_core::{model::Step, pictures::Picture};
    let base = std::env::temp_dir().join(format!("bruh-remote-sight-{}", bruh_core::model::id()));
    let home = base.join("casa");
    std::fs::create_dir_all(&home).unwrap();
    let (shot, note) = (base.join("captura.png"), base.join("nota.png"));
    image::RgbImage::from_fn(1600, 1000, |x, y| image::Rgb([x as u8, y as u8, (x * y) as u8])).save(&shot).unwrap();
    std::fs::write(&note, "no soy una imagen").unwrap();
    let picture = |path: &Path| Picture { path: path.to_string_lossy().into_owned(), wide: 1600, high: 1000 };
    let steps = vec![Step { id: "uno".into(), title: "Leyó total.ts".into(), ..Step::default() }, Step { id: "dos".into(), title: "Miró la pantalla".into(), pictures: vec![picture(&shot), picture(&note)], ..Step::default() }];
    let desk = Desk::open(home, Client::ALL.into_iter().map(|c| (c, std::path::PathBuf::from("/usr/bin/false"))).collect());
    let chat = desk.start(New::default());
    let done = Item { steps, ..Item::note("Hecho", false) };
    desk.edit(&chat, |c| c.items = vec![done.clone()]);
    let remote = Remote::new(desk, "Mac".into(), pretend());
    let door = Behind { remote: Arc::downgrade(&remote), generation: 0 };
    let page: Page = serde_json::from_value(door.answer(json!({"op": "page", "talk": chat})).unwrap()).unwrap();
    let sights = &page.items[0].sights;
    assert_eq!((sights.len(), sights[0].wide, sights[0].high, sights[0].step), (2, 1600, 1000, 1));
    let ask = |item: &str, id: &str, side: u32| door.answer(json!({"op": "sight", "talk": chat, "item": item, "id": id, "side": side})).map(|v| STANDARD.decode(v["data"].as_str().unwrap()).unwrap());
    let (small, whole) = (ask(&done.id, &sights[0].id, 240).unwrap(), ask(&done.id, &sights[0].id, 0).unwrap());
    assert_eq!(image::load_from_memory(&small).unwrap().to_rgb8().dimensions(), (240, 150));
    assert_eq!(whole, std::fs::read(&shot).unwrap());
    // The turn it was asked of has ended: its message has it with the same name.
    assert!(ask("vivo-otro", &sights[0].id, 240).is_ok());
    // A path is not a name, and what is not a picture stays here.
    assert!(ask(&done.id, &shot.to_string_lossy(), 0).is_err() && ask(&done.id, &sights[1].id, 0).is_err());
    let _ = std::fs::remove_dir_all(base);
}

/// What the window shows of the work of an answer, stretch by stretch, is what the phone is told.
#[test]
fn the_work_of_an_answer_is_told_by_stretches() {
    use bruh_core::{model::{Kind as Does, Step}, webs::Web};
    let step = |id: &str, tool: &str, title: &str, detail: &str| Step { id: id.into(), kind: Does::Tool, tool: tool.into(), title: title.into(), detail: detail.into(), ..Step::default() };
    let steps = vec![
        Step { brought: 286, began: 10.0, ended: 12.0, ..step("a", "read", "Leyó total.ts", "/x/total.ts") },
        Step { kind: Does::Command, ..step("b", "bash", "Leyó las claves", "cat /x/.env") },
        Step { kind: Does::Note, ..step("c", "", "", "El fallo está en el redondeo.") },
        Step { running: true, webs: vec![Web::new("", "https://web.dev/a"), Web::new("", "https://www.w3.org/b")], ..step("d", "websearch", "Buscó en internet", "redondeo IVA") },
    ];
    let (parts, rest) = strides::stretches(&steps, &[], crate::speech::split(&steps, "El fallo está en el redondeo.", true), Some(true));
    assert_eq!((parts.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), rest.as_deref()), (vec!["wa", "tc", "wd"], Some("")));
    let first = &parts[0];
    assert_eq!((first.live, first.count, first.strides[0].name.as_str(), first.strides[0].meta[0].text.as_str()), (false, 2, "total.ts", "286 líneas"));
    // What was asked of a file with keys does not leave.
    assert!(!serde_json::to_string(&parts).unwrap().contains(".env"));
    assert_eq!(parts[1].words, "El fallo está en el redondeo.");
    let last = &parts[2];
    assert_eq!((last.live, last.whole, last.told.as_str(), last.strides[0].sites.as_slice()), (true, true, "Buscando en internet", ["web.dev".to_owned(), "w3.org".to_owned()].as_slice()));
    // While it writes, nothing of it is what it is doing.
    let (parts, rest) = strides::stretches(&steps, &[], crate::speech::split(&steps, "El fallo está en el redondeo. Ya está", true), Some(true));
    assert!(parts.iter().all(|p| !p.live) && rest.as_deref() == Some("Ya está"));
    // Only the icon of a site it looked at can be asked for.
    assert_eq!(strides::looked(steps.iter(), "w3.org").as_deref(), Some("https://www.w3.org/b"));
    assert!(strides::looked(steps.iter(), "otro.com").is_none() && strides::looked(steps.iter(), "").is_none());
}
/// The phone hears of both pools of Antigravity: that of Gemini and that of the models of others.
#[test]
fn the_limits_of_only_some_models_are_told_too() {
    let kept = (String::new(), vec![("Semana · Otros".to_owned(), 0.4, 0.0)]);
    let all = told::spent(Client::Antigravity, &[("5 horas".to_owned(), 0.1, 9.0)], Some(&kept));
    assert_eq!(all.iter().map(|u| (u.name.as_str(), u.span.as_str(), u.minutes, u.resets)).collect::<Vec<_>>(),
        [("Antigravity", "5 horas", 300, Some(9)), ("Antigravity", "Semana · Otros", 10_080, None)]);
}
/// From the phone to the program that asked, with the door in C the phones use, the line, the desk and a client that only pretends.
#[cfg(unix)]
#[test]
fn a_yes_whose_answer_is_lost_reaches_the_client_once() {
    use bruh_link::ffi::{bruh_link, bruh_link_free};
    use std::{ffi::{CStr, CString}, os::unix::fs::PermissionsExt};
    fn phone(order: Value) -> Value {
        let order = CString::new(order.to_string()).unwrap();
        unsafe {
            let told = bruh_link(order.as_ptr());
            let said = serde_json::from_slice(CStr::from_ptr(told).to_bytes()).unwrap();
            bruh_link_free(told);
            said
        }
    }
    /// The real one, but the first time that a decision is applied the line falls before its answer leaves.
    struct Falls { door: Behind, decided: Arc<Mutex<Vec<bool>>> }
    impl Door for Falls {
        fn answer(&self, ask: Value) -> Result<Value, String> {
            let decides = ask["op"] == "answer";
            let told = self.door.answer(ask);
            if decides {
                let first = { let mut all = self.decided.lock().unwrap(); all.push(told.is_ok()); all.len() == 1 };
                if first { assert_eq!(phone(json!({"op": "sleep"}))["ok"], true); }
            }
            told
        }
        fn devices_at(&self, revision: u64, devices: &[Device]) -> Result<(), String> { self.door.devices_at(revision, devices) }
    }
    let home = std::env::temp_dir().join(format!("bruh-remote-corte-{}", bruh_core::model::id()));
    let project = home.join("proyecto");
    std::fs::create_dir_all(&project).unwrap();
    // The client writes down all it is told, so that a second yes would be seen.
    let (client, heard) = (home.join("claude"), home.join("oido"));
    let pretends = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/core/tests/fingidos/claude");
    std::fs::write(&client, format!("#!/bin/sh\ntee -a '{}' | FINGIDO_CASA='{}' '{}' \"$@\"\n", heard.display(), home.display(), pretends.display())).unwrap();
    std::fs::set_permissions(&client, std::fs::Permissions::from_mode(0o755)).unwrap();
    let desk = Desk::open(home.join("casa"), HashMap::from([(Client::Claude, client)]));
    let until = |what: &str, ok: &dyn Fn(&bruh_core::desk::State) -> bool| {
        let start = Instant::now();
        while !desk.read(ok) { assert!(start.elapsed() < Duration::from_secs(25), "it never came: {what}"); std::thread::sleep(Duration::from_millis(20)); }
    };
    let chat = desk.start(New { project: Some(project.to_string_lossy().into()), access: bruh_core::model::Access::Ask, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
    desk.send(&chat, "ejecuta rm -rf build");
    until("the permission", &|s| s.approvals.len() == 1);
    let approval = desk.read(|s| s.approvals[0].id.clone());

    let remote = Remote::asleep(desk.clone(), "Mac".into(), pretend());
    let decided = Arc::new(Mutex::new(vec![]));
    let door = Falls { door: Behind { remote: Arc::downgrade(&remote), generation: 0 }, decided: decided.clone() };
    let port = std::net::UdpSocket::bind("[::]:0").unwrap().local_addr().unwrap().port();
    let host = Host::start(Identity::new().unwrap(), vec![], Options { name: "Mac".into(), port, address: Some("127.0.0.1".into()), relay: None }, Arc::new(door)).unwrap();
    let paired = phone(json!({"op": "pair", "code": host.invite_here().unwrap().code, "name": "iPhone"}));
    assert_eq!(paired["ok"], true, "{paired}");
    host.limit(&host.devices()[0].id, |d| d.access = words::Access::All).unwrap();
    let ask = |id: &str, what: Value| phone(json!({"op": "ask", "identity": paired["value"]["identity"], "computer": paired["value"]["computer"], "id": id, "ask": what}));
    let yes = json!({"op": "answer", "approval": approval, "yes": true, "choices": []});

    let first = ask("yes", yes.clone());
    assert_eq!((&first["ok"], &first["kind"]), (&json!(false), &json!("away")), "{first}");
    assert_eq!(*decided.lock().unwrap(), [true], "it was applied, and the phone does not know");
    let again = ask("yes", yes.clone());
    assert_eq!(again["ok"], true, "{again}");
    // Pressed again on the phone it is another letter: nothing waits for it any more.
    let other = ask("another yes", yes);
    assert_eq!((&other["ok"], &other["kind"]), (&json!(false), &json!("refused")), "{other}");
    assert_eq!(ask("look", json!({"op": "state"}))["value"]["approvals"], json!([]));
    assert_eq!(*decided.lock().unwrap(), [true], "neither of them got to the desk");

    until("the end", &|s| s.live.is_empty());
    assert!(desk.read(|s| s.approvals.is_empty()));
    assert_eq!(desk.read(|s| s.chat(&chat).unwrap().items.last().unwrap().text.clone()), "permiso: allow");
    let told = std::fs::read_to_string(&heard).unwrap();
    assert_eq!(told.lines().filter(|line| line.contains("\"behavior\"")).count(), 1, "{told}");
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn link_prompts_handle_missing_expired_limited_and_renewal_without_repairing() {
    use words::{Access, Health};
    let (home, _) = before("prompts");
    let remote = Remote::asleep(quiet(&home), "Mac".into(), pretend());
    // Off -> agent sees link_missing and surfaces Enable prompt only when allowed to show cards.
    let quiet_reply = remote.check_for_agent(Access::Write, Some("seguir tarea".into()), false);
    assert_eq!((&quiet_reply["status"], &quiet_reply["card_shown"]), (&json!("link_missing"), &json!(false)));
    assert!(remote.prompt().is_none());

    let shown = remote.check_for_agent(Access::Write, Some("seguir tarea".into()), true);
    assert_eq!((&shown["status"], &shown["card_shown"]), (&json!("link_missing"), &json!(true)));
    assert_eq!(remote.prompt(), Some(LinkPrompt::Enable { reason: Some("seguir tarea".into()) }));
    assert_eq!(remote.answer_prompt(false).unwrap(), false);
    assert!(remote.prompt().is_none());

    // Turn host on on an ephemeral port and test limited access -> Elevate -> Permitir.
    let port = std::net::UdpSocket::bind("[::]:0").unwrap().local_addr().unwrap().port();
    let identity = remote.kept.lock().unwrap().data.identity.clone().unwrap();
    let devices = vec![Device { id: "p1".into(), name: "iPhone".into(), access: Access::View, ..Device::default() }];
    let host = Host::start(identity, devices.clone(), Options { name: "Mac".into(), port, address: Some("127.0.0.1".into()), relay: None }, Arc::new(Behind { remote: Arc::downgrade(&remote), generation: 0 })).unwrap();
    *remote.host.lock().unwrap() = Some(host);
    assert_eq!(remote.health(), Some(Health::Idle));

    let limited = remote.check_for_agent(Access::All, Some("aprobar despliegue".into()), true);
    assert_eq!((&limited["status"], &limited["current"], &limited["needed"]), (&json!("link_access"), &json!("view"), &json!("all")));
    assert_eq!(remote.prompt(), Some(LinkPrompt::Elevate { id: "p1".into(), name: "iPhone".into(), want: Access::All, reason: Some("aprobar despliegue".into()) }));
    assert_eq!(remote.answer_prompt(true).unwrap(), false);
    assert_eq!(remote.devices()[0].0.access, Access::All);
    assert!(remote.prompt().is_none());
    assert_eq!(remote.check_for_agent(Access::All, None, true)["status"], json!("ok"));

    // Expiring soon -> amber health; expired -> red health + link_expired + one-click renew.
    let soon = bruh_link::now() + 3600;
    remote.limit("p1", |d| { d.days = 7; d.until = Some(soon); }).unwrap();
    assert_eq!(remote.health(), Some(Health::Expiring));

    let past = bruh_link::now().saturating_sub(10);
    remote.limit("p1", |d| { d.days = 7; d.until = Some(past); }).unwrap();
    assert_eq!(remote.health(), Some(Health::Expired));

    let expired = remote.check_for_agent(Access::View, None, true);
    assert_eq!((&expired["status"], &expired["device"]), (&json!("link_expired"), &json!("iPhone")));
    assert!(matches!(remote.prompt(), Some(LinkPrompt::Renew { ref id, days: 7, .. }) if id == "p1"));
    assert_eq!(remote.answer_prompt(true).unwrap(), false);
    assert!(!remote.devices()[0].0.over(bruh_link::now()));
    assert_eq!(remote.health(), Some(Health::Idle));

    // Phone-originated request_access surfaces the same card without mutating access on its own.
    remote.limit("p1", |d| d.access = Access::Write).unwrap();
    let phone_dev = remote.devices()[0].0.clone();
    remote.request_from_phone(&phone_dev, Access::All, "aprobar cambio");
    assert_eq!(remote.devices()[0].0.access, Access::Write);
    assert_eq!(remote.prompt(), Some(LinkPrompt::Elevate { id: "p1".into(), name: "iPhone".into(), want: Access::All, reason: Some("aprobar cambio".into()) }));
    // Raising access directly from the device row automatically clears the pending prompt.
    remote.limit("p1", |d| d.access = Access::All).unwrap();
    assert!(remote.prompt().is_none());

    let _ = remote.host.lock().unwrap().take();
    let _ = std::fs::remove_dir_all(home);
}
