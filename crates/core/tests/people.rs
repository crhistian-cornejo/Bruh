//! Two accounts of the same client, with one that only pretends. Which one answers is of the whole program, so all goes in one test.
#![cfg(unix)]
use bruh_core::{desk::*, model::*};
use std::{collections::HashMap, fs, path::PathBuf, sync::Arc, time::{Duration, Instant}};

fn until(desk: &Arc<Desk>, what: &str, ok: impl Fn(&State) -> bool) { let start = Instant::now(); while !desk.read(&ok) { assert!(start.elapsed() < Duration::from_secs(25), "no llegó: {what}: {:#?}", desk.read(|s| s.chats.iter().flat_map(|c| c.items.iter().map(|i| i.text.clone())).collect::<Vec<_>>())); std::thread::sleep(Duration::from_millis(15)); } }
#[test]
fn each_account_has_its_folder_and_its_sessions() {
    let base = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-people-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let usual = base.join("usual");
    fs::create_dir_all(usual.join("skills")).unwrap();
    fs::create_dir_all(base.join("proyecto")).unwrap();
    fs::write(usual.join("CLAUDE.md"), "mis reglas").unwrap();
    fs::write(usual.join(".credentials.json"), "de siempre").unwrap();
    // The client writes which folder it was given and, in the one of work, it answers; in the usual one it has no quota when asked.
    let program = base.join("fingidos/claude");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    let pretend = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude");
    fs::write(&program, format!("#!/bin/sh\necho \"$CLAUDE_CONFIG_DIR|$*\" >> '{}'\nexec '{}' \"$@\"\n", base.join("carpetas").display(), pretend.display())).unwrap();
    fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    unsafe { std::env::set_var("FINGIDO_CASA", &base); std::env::set_var("CLAUDE_CONFIG_DIR", &usual); }
    let open = || Desk::open(base.join("casa"), HashMap::from([(Client::Claude, program.clone())]));
    let last = || fs::read_to_string(base.join("carpetas")).unwrap().lines().last().unwrap().to_owned();
    let desk = open();
    let chat = desk.start(New { project: Some(base.join("proyecto").to_string_lossy().into()), apart: false, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
    let say = |desk: &Arc<Desk>, words: &str| { let n = desk.read(|s| s.chat(&chat).unwrap().items.len()); desk.send(&chat, words); until(desk, words, |s| s.live.is_empty() && s.chat(&chat).unwrap().items.len() >= n + 2); };
    say(&desk, "di uno");
    assert!(last().starts_with(&format!("{}|", usual.display())), "{}", last());

    let work = desk.add_account(Client::Claude, "Trabajo").unwrap();
    assert!(desk.add_account(Client::Claude, "trabajo").is_err() && desk.add_account(Client::Claude, " ").is_err() && desk.add_account(Client::Grok, "x").is_err());
    let place = base.join("casa/cuentas").join(format!("claude-{work}"));
    assert_eq!(fs::read_to_string(place.join("CLAUDE.md")).unwrap(), "mis reglas", "lo suyo es lo mismo en todas");
    assert!(!place.join(".credentials.json").exists(), "la sesión no se copia nunca");
    say(&desk, "di dos");
    assert!(last().starts_with(&format!("{}|", place.display())) && !last().contains("--resume"), "la sesión de una cuenta no es de la otra: {}", last());
    say(&desk, "di tres");
    assert!(last().contains("--resume"));

    // It is remembered, and goes back to the one of before with its own session.
    desk.save();
    desk.close();
    let desk = open();
    say(&desk, "di cuatro");
    assert!(last().starts_with(&format!("{}|", place.display())));
    desk.choose_account(Client::Claude, "");
    say(&desk, "di cinco");
    assert!(last().starts_with(&format!("{}|", usual.display())));

    // Without quota it only changes by itself if he lets it, and then goes on with what was owed.
    say(&desk, "cuota");
    assert_eq!(desk.people(Client::Claude)[0].on, false);
    say(&desk, "di que sigues");
    desk.prefer(|p| p.take_turns = true);
    desk.send(&chat, "cuota\ndi seis");
    until(&desk, "que la otra lo tome", |s| s.live.is_empty() && s.prefs.people[0].on && s.chat(&chat).unwrap().items.last().is_some_and(|i| i.text.starts_with("retomo:")));

    // The other only had its turn: once the one he chose has quota again, it is the one that answers.
    assert!(desk.read(|s| s.chat(&chat).unwrap().items.iter().any(|i| i.text.contains("Sigo con la otra"))));
    desk.tick(now());
    assert!(desk.people(Client::Claude)[0].on, "todavía sin cuota");
    desk.tick(now() + 40.0 * 86_400.0);
    assert!(!desk.people(Client::Claude)[0].on && desk.read(|s| s.prefs.lent.is_empty()));
    desk.choose_account(Client::Claude, &work);

    fs::write(place.join(".credentials.json"), "x").unwrap();
    desk.drop_account(Client::Claude, &work).unwrap();
    assert!(!place.exists() && usual.join("skills").is_dir() && usual.join("CLAUDE.md").exists(), "quitarla no toca lo que compartía");
    assert!(desk.people(Client::Claude).is_empty());
    let _ = fs::remove_dir_all(&base);
}
