use super::*;
#[test]
fn a_model_that_takes_over_knows_how_it_began_and_what_was_touched() {
    let at = |path: &str| crate::model::Changed { path: path.into(), ..Default::default() };
    let mut items = vec![Item::mine("Haz un reloj con Rust"), Item::note("Listo", false)];
    for i in 0..20 { items.push(Item::mine(&format!("Ajuste {i}"))); items.push(Item::note(&format!("Hecho {i}"), false)); }
    items[1].changes = Some(Changes { files: vec![at("src/reloj.rs"), at("src/devuelto.rs")], back: vec!["src/devuelto.rs".into()], ..Default::default() });
    items[3].changes = Some(Changes { files: vec![at("src/deshecho.rs")], undone: true, ..Default::default() });
    items.push(Item::mine("Sigue"));
    let chat = Chat { items, ..Chat::default() };
    let new = prompt(&chat, "Sigue", None, false, true, &[], None, None, None, None, None);
    assert!(new.contains("empezó con este pedido del usuario:\nHaz un reloj con Rust") && new.contains("- Ajuste 3\n") && new.contains("Tú: Hecho 19"), "{new}");
    assert!(new.contains("- src/reloj.rs") && !new.contains("devuelto.rs") && !new.contains("deshecho.rs"), "{new}");
    // The one that was there needs none of it.
    let last = chat.items[chat.items.len() - 2].id.clone();
    let same = prompt(&chat, "Sigue", Some(&last), false, true, &[], None, None, None, None, None);
    assert!(!same.contains("Haz un reloj") && !same.contains("reloj.rs"), "{same}");
}
#[test]
fn documents_attached_make_it_study_and_stay_known() {
    let mut first = Item::mine("Resume esto");
    first.files = vec!["/x/adjuntos/1/informe.pdf".into()];
    let chat = Chat { items: vec![first, Item::note("Listo", false), Item::mine("Haz una tabla")], ..Chat::default() };
    let said = prompt(&chat, "Haz una tabla", None, true, true, &[], None, None, None, None, None);
    assert!(said.contains(files::STUDY) && said.contains("informe.pdf") && !said.contains("Trabaja en el directorio actual") && !said.contains(files::PROOF), "{said}");
    let project = Chat { project: Some("/x".into()), ..chat.clone() };
    assert!(!prompt(&project, "Haz una tabla", None, true, true, &[], None, None, None, None, None).contains(files::STUDY));
    // A session that goes on already knows.
    assert!(!prompt(&chat, "Haz una tabla", Some(&chat.items[1].id), true, false, &[], None, None, None, None, None).contains("informe.pdf"));
}
#[test]
fn the_rules_of_the_work_are_told_whole_only_now_and_then() {
    let mut chat = Chat { project: Some("/x".into()), items: vec![Item::mine("uno"), Item::note("Listo", false), Item::mine("dos")], ..Chat::default() };
    let say = |chat: &Chat, last: Option<&str>| prompt(chat, "dos", last, true, true, &[], None, None, None, None, None);
    let whole = |said: &str| said.contains(files::PROOF) && said.contains(crate::todo::PACE) && !said.contains(STILL);
    let last = chat.items[1].id.clone();
    assert!(whole(&say(&chat, None)));
    let next = say(&chat, Some(&last));
    assert!(next.contains(STILL) && !next.contains(files::PROOF) && !next.contains(crate::todo::PACE), "{next}");
    // What it may do is said every time.
    chat.access = Access::Full;
    assert!(say(&chat, Some(&last)).contains("Acceso total"));
    // Summed up since the message before, it may have lost them.
    chat.compaction = Some(Compaction { at: now() + 1.0, ..Compaction::default() });
    assert!(whole(&say(&chat, Some(&last))));
    chat.compaction = None;
    chat.items.extend((0..9).map(|_| Item::mine("más")));
    assert!(whole(&say(&chat, Some(&last))));
    chat.items.pop();
    chat.engine.client = Client::Antigravity;
    assert!(whole(&say(&chat, Some(&last))));
}
#[test]
fn a_folder_of_documents_is_attached_and_one_of_code_is_not() {
    let home = std::env::temp_dir().join(format!("bruh-adjuntar-{}", id()));
    let desk = Desk::open(home.join("casa"), Default::default());
    let folder = home.join("lecturas");
    std::fs::create_dir_all(folder.join("sub")).unwrap();
    std::fs::write(folder.join("sub/a.md"), "a").unwrap();
    std::fs::write(folder.join(".oculto.txt"), "x").unwrap();
    std::fs::write(folder.join("b.rs"), "x").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/hosts", folder.join("c.txt")).unwrap();
    let got = PathBuf::from(desk.attach(&folder).unwrap());
    assert!(got.ends_with("lecturas") && got.join("sub/a.md").is_file() && !got.join("b.rs").exists() && !got.join(".oculto.txt").exists() && !got.join("c.txt").exists());
    std::fs::write(folder.join("Cargo.toml"), "").unwrap();
    assert!(desk.attach(&folder).unwrap_err().contains("proyecto"));
    desk.close();
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn the_copies_to_undo_last_as_long_as_the_conversation_that_names_them() {
    let base = std::env::temp_dir().join(format!("bruh-copias-{}", id()));
    let (home, folder) = (base.join("casa"), base.join("a/b/proyecto"));
    std::fs::create_dir_all(&folder).unwrap();
    let desk = Desk::open(home.clone(), Default::default());
    let album = Album::open(&home, &folder).unwrap();
    let shot = |text: &str| { std::fs::write(folder.join("uno.txt"), text).unwrap(); album.take().unwrap() };
    // The folder went on changing after that turn: only the conversation names its two pictures.
    let (before, after, _now) = (shot("1\n"), shot("2\n"), shot("3\n"));
    let mut answer = Item::note("Listo", false);
    answer.changes = Some(Changes { folder: folder.to_string_lossy().into_owned(), files: album.between(&before, &after).unwrap(), before: before.clone(), after: after.clone(), ..Changes::default() });
    let chat = Chat { id: id(), items: vec![Item::mine("Cambia eso"), answer], ..Chat::default() };
    let key = chat.id.clone();
    desk.change(|s| { s.dirty.insert(key.clone()); s.chats.insert(0, chat); });
    let kept = || album.between(&before, &after).is_ok_and(|files| files.len() == 1);

    crate::snapshot::tests::stale(&home, 10);
    desk.tidy().unwrap();
    assert!(kept() && home.join("chats").join(format!("{key}.json")).is_file());
    // Erased, nothing shows them again, and they go when they are old.
    desk.delete(&key, true).unwrap();
    desk.tidy().unwrap();
    assert!(kept(), "the cleaning of a moment ago named them, and what is new stays");
    crate::snapshot::tests::stale(&home, 10);
    desk.tidy().unwrap();
    assert!(!kept());
    assert_eq!(std::fs::read_to_string(folder.join("uno.txt")).unwrap(), "3\n");
    desk.close();
    let _ = std::fs::remove_dir_all(base);
}
#[test]
fn what_moved_is_seen_and_what_did_not_is_left_alone() {
    let chat = |id: &str| Chat { id: id.into(), ..Chat::default() };
    let mut state = State { chats: vec![chat("a"), chat("b")], ..State::default() };
    let was = state.statuses();
    assert!(state.unmoved(&was));
    // Words coming in are not news of how it is.
    state.chats[0].items.push(Item::note("Voy", false));
    assert!(state.unmoved(&was));
    state.chats[1].news = true;
    assert!(!state.unmoved(&was));
    let was = state.statuses();
    state.chats.push(chat("c"));
    assert!(!state.unmoved(&was));
    // As many as before, and not the same ones.
    state.chats.remove(0);
    assert!(!state.unmoved(&was));
}
#[test]
fn a_stopped_task_tells_what_was_left_done() {
    use super::{STOPPED, said};
    assert_eq!(said("", true, true), STOPPED);
    assert_eq!(said("Iba por aquí", true, true), format!("Iba por aquí\n\n{STOPPED}"));
    assert_eq!([said("", true, false), said("", false, false), said("Listo", false, true)], ["Detenido.", "No devolvió una respuesta.", "Listo"]);
}
#[test]
fn a_client_named_for_one_message() {
    use crate::model::Client;
    assert_eq!(super::command("/claude  mira esto"), (Some(Client::Claude), "mira esto"));
    assert_eq!(super::command("/Codex hola").0, Some(Client::Codex));
    for plain in ["/claude", "/claude ", "/nada hola", "mira /claude hola"] { assert_eq!(super::command(plain), (None, plain)); }
}
#[test]
fn stale_async_event_poll_does_not_launch_disabled_deleted_or_edited_routine() {
    let home = std::env::temp_dir().join(format!("bruh-routine-poll-{}", id()));
    let programs = Client::ALL.into_iter().map(|c| (c, PathBuf::from("/usr/bin/false"))).collect();
    let desk = Desk::open(home.clone(), programs);
    let event = |eid: &str| json!({"id": eid, "kind": "issue", "title": format!("Issue {eid}"), "url": format!("https://example.com/{eid}")});
    let make = |rid: &str| Routine {
        id: rid.into(),
        name: "Issues".into(),
        prompt: "Revisa".into(),
        access: Access::Read,
        when: When::Event { kind: "issue".into() },
        on: true,
        primed: true,
        ..Routine::default()
    };

    // 1. Turned off while polling -> neither seen nor chats change.
    desk.routine(make("r-off"));
    let rev_off = desk.read(|s| s.autos.revision("r-off"));
    desk.turn_routine("r-off", false);
    desk.finish_event_poll("r-off", rev_off, Ok(json!({"new": [event("e1")], "seen": ["e1"]})), 100.0);
    assert!(desk.read(|s| s.chats.is_empty()));
    assert!(desk.found_routine("r-off").unwrap().seen.is_empty());

    // 2. Deleted while polling -> does not launch a chat.
    desk.routine(make("r-del"));
    let rev_del = desk.read(|s| s.autos.revision("r-del"));
    desk.drop_routine("r-del");
    desk.finish_event_poll("r-del", rev_del, Ok(json!({"new": [event("e2")], "seen": ["e2"]})), 100.0);
    assert!(desk.read(|s| s.chats.is_empty()));

    // 3. Edited while polling -> stale poll is ignored (revision mismatch) and does not overwrite primed/seen or launch.
    desk.routine(make("r-edit"));
    let rev_edit = desk.read(|s| s.autos.revision("r-edit"));
    let mut updated = make("r-edit");
    updated.prompt = "Nuevo prompt".into();
    updated.primed = false;
    desk.routine(updated);
    desk.finish_event_poll("r-edit", rev_edit, Ok(json!({"new": [event("e3")], "seen": ["e3"]})), 100.0);
    assert!(desk.read(|s| s.chats.is_empty()));
    let kept = desk.found_routine("r-edit").unwrap();
    assert!(!kept.primed && kept.seen.is_empty());
    // Stale poll error also does not overwrite problem on edited routine.
    desk.finish_event_poll("r-edit", rev_edit, Err("fallo viejo".into()), 100.0);
    assert!(desk.found_routine("r-edit").unwrap().problem.is_empty());

    // 4. Active routine at matching revision dispatches at most BATCH (3) events and leaves overflow unseen.
    desk.routine(make("r-ok"));
    let rev_ok = desk.read(|s| s.autos.revision("r-ok"));
    let polled = json!({
        "new": [event("a1"), event("a2"), event("a3"), event("a4")],
        "seen": ["a1", "a2", "a3", "a4"],
    });
    desk.finish_event_poll("r-ok", rev_ok, Ok(polled), 200.0);
    assert_eq!(desk.read(|s| s.chats.iter().filter(|c| c.automation.as_deref() == Some("r-ok")).count()), events::BATCH);
    let kept = desk.found_routine("r-ok").unwrap();
    assert_eq!(kept.seen, ["a1", "a2", "a3"]);

    desk.close();
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn what_a_turn_counts_does_not_write_the_conversation_again() {
    let home = std::env::temp_dir().join(format!("bruh-cuentas-{}", id()));
    let desk = Desk::open(home.clone(), Default::default());
    let chat = desk.start(New::default());
    let file = home.join("chats").join(format!("{chat}.json"));
    let kept = || store::load::<Chat>(&file).unwrap().context.map(|c| c.used);
    let count = |used| desk.tally(&chat, |c| c.context = Some(Head { used, window: 200_000 }));
    // With no turn at work nobody would keep it later, so it is kept as any other change.
    desk.edit(&chat, |c| c.items.push(Item::mine("Hola")));
    desk.save();
    count(5);
    desk.save();
    assert_eq!(kept(), Some(5));
    desk.planning(&chat, "Cuenta").unwrap();
    desk.save();
    let touched = desk.read(|s| s.touched);
    count(10);
    desk.save();
    // Who shows it knows at once, and the disk does not.
    assert!(desk.read(|s| s.touched > touched && s.chat(&chat).unwrap().context.unwrap().used == 10));
    assert_eq!(kept(), Some(5));
    // Any other change takes it along.
    desk.edit(&chat, |c| c.title = "Otra".into());
    desk.save();
    assert_eq!(kept(), Some(10));
    // And if Bruh closes half way through, it is not lost.
    count(20);
    desk.close();
    assert_eq!(kept(), Some(20));
    let _ = std::fs::remove_dir_all(home);
}
