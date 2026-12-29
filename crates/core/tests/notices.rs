//! The notice that something in the background ended: it counts as told when the model reads it, and it is told once.
#![cfg(unix)]
use bruh_core::{crew::helpers::State as Work, desk::*, model::*};
use serde_json::json;
use std::{collections::HashMap, fs, path::PathBuf, sync::{Arc, Once}, time::{Duration, Instant}};

static READY: Once = Once::new();
struct Place { base: PathBuf, desk: Arc<Desk> }
impl Place {
    fn new(name: &str) -> Place {
        let all = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-avisos-{}", std::process::id()));
        READY.call_once(|| unsafe { fs::create_dir_all(&all).unwrap(); std::env::set_var("FINGIDO_CASA", &all); });
        let base = all.join(name);
        fs::create_dir_all(base.join("proyecto")).unwrap();
        let programs = HashMap::from([(Client::Claude, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude"))]);
        Place { desk: Desk::open(base.join("casa"), programs), base }
    }
    /// A conversation in the middle of a turn: «duerme» reads nothing more, and «espera» reads one thing and answers with it.
    fn at_work(&self, words: &str, draft: &str) -> String {
        let id = self.desk.start(New { project: Some(self.base.join("proyecto").to_string_lossy().into()), access: Access::Full, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
        self.desk.send(&id, words);
        self.until("que empiece", |s| s.live.get(&id).is_some_and(|l| l.draft == draft));
        id
    }
    /// Something that ends well after the call that started it has answered.
    fn job(&self, chat: &str, wake: bool) { self.desk.background(chat, &json!({"name": "Pruebas", "command": "sleep 2.5; echo 12 bien", "wake": wake})).unwrap(); }
    fn ended(&self, chat: &str) {
        self.until("que acabe", |s| s.jobs_of(chat).iter().all(|j| j.state == Work::Done));
        // Its notice leaves right after.
        std::thread::sleep(Duration::from_millis(300));
    }
    fn stop(&self, chat: &str) { self.desk.stop(chat); self.rest(chat); }
    fn rest(&self, chat: &str) { self.until("que acabe el turno", |s| !s.live.contains_key(chat)); }
    fn until(&self, what: &str, ok: impl Fn(&State) -> bool) {
        let start = Instant::now();
        while !self.desk.read(&ok) { assert!(start.elapsed() < Duration::from_secs(15), "no llegó: {what}"); std::thread::sleep(Duration::from_millis(15)); }
    }
    /// How many turns Bruh started by himself, after looking several times.
    fn woken(&self, chat: &str) -> usize {
        for _ in 0..3 { self.desk.tick(now()); self.rest(chat); }
        self.desk.read(|s| s.chat(chat).unwrap().items.iter().filter(|i| i.mine && i.auto).count())
    }
}
impl Drop for Place { fn drop(&mut self) { self.desk.close(); let _ = fs::remove_dir_all(&self.base); } }

#[test]
fn a_notice_nobody_read_wakes_the_model_once() {
    let p = Place::new("sin-leer");
    let chat = p.at_work("duerme", "Zzz");
    p.job(&chat, true);
    p.ended(&chat);
    p.stop(&chat);
    assert_eq!(p.woken(&chat), 1);
    p.desk.read(|s| {
        let all = &s.chat(&chat).unwrap().items;
        let one = all.iter().find(|i| i.auto).unwrap();
        assert!(one.text.contains("12 bien") && !one.id.starts_with("aviso:"), "{}", one.text);
        // Neither the notice that was lost nor the new one is a message of the user, or waits as one.
        assert_eq!(all.iter().filter(|i| i.mine && !i.auto).map(|i| i.text.as_str()).collect::<Vec<_>>(), ["duerme"]);
        assert!(!s.queue.contains_key(&chat) && !s.adding.contains_key(&chat) && !s.back.contains_key(&chat));
    });
}
#[test]
fn a_notice_that_was_read_is_not_told_again() {
    let p = Place::new("leido");
    let chat = p.at_work("espera", "Miro");
    p.job(&chat, true);
    p.rest(&chat);
    assert_eq!(p.woken(&chat), 0);
    p.desk.read(|s| {
        let all = &s.chat(&chat).unwrap().items;
        let answer = all.last().unwrap();
        assert!(answer.text.starts_with("vi: Aviso de Bruh") && answer.text.contains("12 bien"), "{}", answer.text);
        // It does not cut the answer in two, as something the user added would.
        assert!(all.len() == 2 && !all.iter().any(|i| i.steered || i.part), "{all:?}");
    });
}
#[test]
fn one_that_did_not_ask_to_wake_waits_for_the_next_message() {
    let p = Place::new("callada");
    let chat = p.at_work("duerme", "Zzz");
    p.job(&chat, false);
    p.ended(&chat);
    p.stop(&chat);
    assert_eq!(p.woken(&chat), 0);
}
#[test]
fn what_the_model_asked_for_itself_does_not_wake_it() {
    let p = Place::new("preguntada");
    let chat = p.at_work("duerme", "Zzz");
    p.job(&chat, true);
    p.ended(&chat);
    let id = p.desk.read(|s| s.jobs_of(&chat)[0].id.clone());
    assert!(p.desk.background(&chat, &json!({"id": id})).unwrap().contains("12 bien"));
    p.stop(&chat);
    assert_eq!(p.woken(&chat), 0);
}
