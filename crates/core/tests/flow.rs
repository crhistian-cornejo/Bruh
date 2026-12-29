//! Google Flow with a connector that only pretends to be it.
#![cfg(unix)]
use bruh_core::{flow::{self, Scene, Server}, hand::Hand};
use std::{path::PathBuf, sync::Arc, time::{Duration, Instant}};

fn server(mode: &str) -> (Server, PathBuf) {
    let made = std::env::temp_dir().join(format!("bruh-flow-{}-{mode}.mp4", std::process::id()));
    (Server { program: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/flow"), args: vec![mode.into(), made.clone().into()], folder: None }, made)
}
fn clip() -> Scene { Scene { video: true, prompt: "un faro".into(), ratio: "9:16".into(), seconds: 10, looks: vec!["/a.png".into()], ..Scene::default() } }

#[test]
fn makes_a_clip_and_says_why_not() {
    for mode in ["listo", "nuevo"] {
        let (server, made) = server(mode);
        assert_eq!(flow::make(&clip(), &server, &Hand::default()), Ok(made.clone()));
        let asked: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{}.json", made.display())).unwrap()).unwrap();
        assert_eq!((asked["aspect_ratio"].as_str(), asked["duration"].as_u64(), asked["max_credits"].as_u64(), asked["reference_images"][0].as_str()), (Some("9:16"), Some(10), Some(30), Some("/a.png")));
    }
    assert_eq!(flow::check(&server("listo").0), Ok(Some(50)));
    assert!(flow::check(&server("fuera").0).unwrap_err().contains("Inicia sesión"));
    assert!(flow::make(&clip(), &server("caro").0, &Hand::default()).unwrap_err().contains("60 créditos"));
}
#[test]
fn stopped_it_leaves_the_queue_of_flow() {
    let (server, made) = server("eterno");
    let hand = Arc::new(Hand::default());
    let stop = hand.clone();
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(700)); stop.stop(); });
    let start = Instant::now();
    assert_eq!(flow::make(&clip(), &server, &hand), Err("Cancelado".into()));
    assert!(start.elapsed() < Duration::from_secs(5) && std::fs::read_to_string(format!("{}.cancel", made.display())).unwrap() == "j1");
}
/// From the chat: it is offered when it is on, a yes comes before anything is asked of it, and no agent or client is needed.
#[test]
fn a_chat_asks_for_it_with_the_user_in_between() {
    use bruh_core::{desk::*, model::*};
    use serde_json::json;
    let base = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-flow-chat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let claude = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude");
    unsafe { std::env::set_var("FINGIDO_CASA", &base); }
    let desk = Desk::open(base.join("casa"), std::collections::HashMap::from([(Client::Claude, claude)]));
    let until = |what: &str, ok: &dyn Fn(&State) -> bool| { let start = Instant::now(); while !desk.read(ok) { assert!(start.elapsed() < Duration::from_secs(25), "no llegó: {what}"); std::thread::sleep(Duration::from_millis(15)); } };
    desk.connections.pretend(vec![], vec![], "");
    assert!(desk.connections.connectors().is_empty(), "off, it is not offered");
    let (fake, made) = server("chat");
    std::fs::write(&made, b"x").unwrap();
    desk.connections.flow_with(fake);
    assert_eq!(desk.connections.connectors()[0].name, "Google Flow");

    let chat = desk.start(New { engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), access: Access::Ask, ..New::default() });
    desk.send(&chat, "duerme");
    until("en marcha", &|s| s.live.get(&chat).is_some_and(|l| l.draft.contains("Zzz")));
    let ask = |input: serde_json::Value| { let (desk, chat) = (desk.clone(), chat.clone()); std::thread::spawn(move || desk.use_connector(&chat, &input, None)) };
    let clip = json!({"connector": "Google Flow", "task": "un faro", "flow": {"video": true, "seconds": 10}});
    let asked = PathBuf::from(format!("{}.json", made.display()));
    let _ = std::fs::remove_file(&asked);

    let no = ask(clip.clone());
    until("permiso", &|s| s.approvals.len() == 1);
    let card = desk.read(|s| s.approvals[0].clone());
    assert!(card.reason.contains("30") && card.detail == "un faro", "{card:?}");
    desk.decide(&card.id, Answer::Deny, false).unwrap();
    assert!(no.join().unwrap().is_err() && !asked.exists(), "a no spends nothing");

    let yes = ask(clip);
    until("permiso", &|s| s.approvals.len() == 1);
    desk.decide(&desk.read(|s| s.approvals[0].id.clone()), Answer::Allow, false).unwrap();
    let said = yes.join().unwrap().unwrap();
    assert!(said.contains(&*made.to_string_lossy()) && asked.exists(), "{said}");
    desk.stop(&chat);
    until("parada", &|s| s.live.is_empty());
    desk.close();
    let _ = std::fs::remove_dir_all(&base);
}
