//! The program that waits for the message being written: when it is the same one, when it must not be, and that nobody else waits.
#![cfg(unix)]
use bruh_core::{clients::{self, Ask, End}, hand::Hand, model::*};
use std::{path::PathBuf, sync::Arc};

fn ask(name: &str, client: Client) -> Ask {
    let folder = std::env::temp_dir().join(format!("bruh-quedan-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/quedan").join(client.program());
    Ask { engine: Engine::new(client, "", ""), prompt: "hola".into(), home: folder.join("casa"), folder, access: Access::Auto, writable: true, program: Some(program), keep: true, ..Ask::default() }
}
fn say(ask: &Ask) -> End { let end = clients::run(ask, &Arc::new(Hand::default()), &mut |_| {}); assert!(end.session.is_some(), "{}", end.text); end }
/// Only one waits in the whole program, so the tests go one by one, and each begins with none.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    clients::retire(Client::Claude);
    one
}
/// Starts the one that waits, and says which it is.
fn early(ask: &Ask) -> u32 {
    let noted = || std::fs::read_dir(ask.home.join("en-marcha")).into_iter().flatten().flatten().filter_map(|e| e.path().file_stem()?.to_str()?.parse().ok()).collect::<Vec<u32>>();
    // While the one of before saves that session no other starts in it.
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut before = noted();
    while !clients::ahead(ask, &|| true) {
        assert!(std::time::Instant::now() < limit, "it never started");
        std::thread::sleep(std::time::Duration::from_millis(20));
        before = noted();
    }
    noted().into_iter().find(|id| !before.contains(id)).expect("one more")
}
/// Who answered and how many it had answered.
fn who(end: &End) -> (u32, u32) { let mut all = end.text.split(' ').map(|n| n.parse().unwrap()); (all.next().unwrap(), all.next().unwrap()) }

#[test]
fn at_rest_nobody_stays() {
    let _one = alone();
    for client in [Client::Claude, Client::Codex] {
        let mut a = ask(&format!("sigue-{}", client.program()), client);
        let first = say(&a);
        assert_eq!(clients::waiting(), 0, "{client:?}");
        a.resume = first.session.clone();
        let second = say(&a);
        assert_eq!((who(&first).1, who(&second).1, first.session == second.session), (1, 1, true), "{client:?}");
        assert_ne!(who(&first).0, who(&second).0, "{client:?}");
    }
}
#[test]
fn the_one_started_early_goes_on_with_the_session() {
    let _one = alone();
    let mut a = ask("pronto", Client::Claude);
    a.resume = say(&a).session;
    let there = early(&a);
    assert_eq!((who(&say(&a)), clients::waiting()), ((there, 1), 0));
}
#[test]
fn only_the_one_being_written_waits() {
    let _one = alone();
    let (a, b) = (ask("uno", Client::Claude), ask("dos", Client::Claude));
    early(&a);
    let there = early(&b);
    assert_eq!((clients::waiting(), who(&say(&b)).0), (1, there));
    // Codex starts at once: it never waits.
    assert!(!clients::ahead(&ask("tres", Client::Codex), &|| true));
}
#[test]
fn it_leaves_when_its_client_is_told_to() {
    let _one = alone();
    let a = ask("cuenta", Client::Claude);
    let there = early(&a);
    clients::retire(Client::Codex);
    assert_eq!(clients::waiting(), 1);
    clients::retire(Client::Claude);
    assert_eq!(clients::waiting(), 0);
    assert_ne!(who(&say(&a)).0, there);
}
#[test]
fn another_permission_model_or_branch_is_another_program() {
    let _one = alone();
    let mut a = ask("cambia", Client::Claude);
    a.resume = say(&a).session;
    let model = Engine::new(Client::Claude, "opus", "high");
    for other in [Ask { access: Access::Read, writable: false, ..a.clone() }, Ask { access: Access::Full, ..a.clone() }, Ask { engine: model, ..a.clone() }, Ask { fork: true, ..a.clone() }] {
        let there = early(&a);
        // Two never write the same session: the one that does not serve is gone.
        assert_ne!(who(&say(&other)).0, there);
        assert_eq!(clients::waiting(), 0);
    }
}
#[test]
fn one_that_died_is_not_waited_for() {
    let _one = alone();
    let a = ask("muere", Client::Claude);
    let there = early(&a);
    assert!(std::process::Command::new("/bin/kill").args(["-9", &there.to_string()]).status().unwrap().success());
    std::thread::sleep(std::time::Duration::from_millis(60));
    let end = say(&a);
    assert!(end.ok && who(&end).0 != there);
}
#[test]
fn the_answer_does_not_wait_for_the_goodbye() {
    let _one = alone();
    let folder = std::env::temp_dir().join(format!("bruh-quedan-{}-lento", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let slow = folder.join("claude");
    std::fs::write(&slow, "#!/bin/sh\nread l\necho '{\"type\":\"result\",\"is_error\":false,\"result\":\"1 1\",\"session_id\":\"s\",\"num_turns\":1}'\ncat >/dev/null\nsleep 1\necho fin >> adios\n").unwrap();
    std::fs::set_permissions(&slow, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let mut a = Ask { folder: folder.clone(), program: Some(slow), keep: false, ..ask("lento", Client::Claude) };
    let from = std::time::Instant::now();
    say(&a);
    assert!(from.elapsed().as_millis() < 700, "{:?}", from.elapsed());
    // But whoever goes on with that session finds it saved.
    a.resume = Some("s".into());
    say(&a);
    assert_eq!(std::fs::read_to_string(folder.join("adios")).unwrap(), "fin\n");
}
#[test]
fn it_is_there_before_the_first_message() {
    let _one = alone();
    let a = ask("antes", Client::Claude);
    assert!(clients::ahead(&a, &|| true));
    let there = clients::waiting();
    // Said with each letter, it is still one.
    assert!(clients::ahead(&a, &|| true));
    assert_eq!(clients::waiting(), there);
    // A question, or a change: the same one serves for both.
    let first = say(&Ask { writable: false, ..a.clone() });
    assert_eq!((there, who(&first).1, clients::waiting()), (1, 1, 0));
    // The conversation began without it: it leaves, and so does the one of who asks once.
    let before = clients::waiting();
    assert!(!clients::ahead(&ask("tarde", Client::Claude), &|| false));
    assert!(!clients::ahead(&Ask { keep: false, ..ask("una-vez", Client::Claude) }, &|| true));
    assert_eq!(clients::waiting(), before);
}
#[test]
fn one_started_early_is_only_for_who_it_was_started_for() {
    let _one = alone();
    let a = ask("otro", Client::Claude);
    assert!(clients::ahead(&a, &|| true));
    let there = clients::waiting();
    let other = say(&Ask { engine: Engine::new(Client::Claude, "opus", "high"), keep: false, ..a.clone() });
    assert_eq!((who(&other).1, clients::waiting()), (1, there));
}
