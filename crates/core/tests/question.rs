//! A question in the middle of a turn, with a client that only pretends.
#![cfg(unix)]
use bruh_core::{desk::*, model::*};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, path::PathBuf, sync::{Arc, Once}, time::{Duration, Instant}};

static READY: Once = Once::new();
struct Place { base: PathBuf, desk: Arc<Desk> }
impl Place {
    fn new(name: &str) -> Place {
        let all = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-question-{}", std::process::id()));
        READY.call_once(|| unsafe { fs::create_dir_all(&all).unwrap(); std::env::set_var("FINGIDO_CASA", &all); });
        let base = all.join(name);
        fs::create_dir_all(base.join("proyecto")).unwrap();
        let programs = HashMap::from([(Client::Claude, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude"))]);
        Place { desk: Desk::open(base.join("casa"), programs), base }
    }
    fn busy(&self) -> String {
        let id = self.desk.start(New { project: Some(self.base.join("proyecto").to_string_lossy().into()), access: Access::Full, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
        self.desk.send(&id, "duerme");
        self.until("que empiece", |s| s.live.get(&id).is_some_and(|l| l.draft == "Zzz"));
        id
    }
    fn until(&self, what: &str, ok: impl Fn(&State) -> bool) {
        let start = Instant::now();
        while !self.desk.read(&ok) { assert!(start.elapsed() < Duration::from_secs(20), "no llegó: {what}"); std::thread::sleep(Duration::from_millis(15)); }
    }
    /// The model asks, in its own thread, and the card is in sight.
    fn asks(&self, chat: &str) -> (std::thread::JoinHandle<Result<String, String>>, Approval) {
        let (desk, who) = (self.desk.clone(), chat.to_owned());
        let call = std::thread::spawn(move || desk.ask_user(&who, &which()));
        self.until("la tarjeta", |s| s.approvals.iter().any(|a| a.chat == chat));
        (call, self.desk.read(|s| s.approvals.iter().find(|a| a.chat == chat).cloned().unwrap()))
    }
    fn mine(&self, chat: &str) -> Vec<String> { self.desk.read(|s| s.chat(chat).unwrap().items.iter().filter(|i| i.mine).map(|i| i.text.clone()).collect()) }
}
impl Drop for Place { fn drop(&mut self) { self.desk.close(); let _ = fs::remove_dir_all(&self.base); } }
fn which() -> Value { json!({"questions": [{"question": "¿De dónde salen los iconos?", "options": [{"label": "Librería"}, {"label": "Carpeta"}]}]}) }

#[test]
fn the_answer_goes_back_in_the_same_turn() {
    let p = Place::new("mismo");
    let chat = p.busy();
    let turn = p.desk.read(|s| s.live[&chat].turn.clone());
    let (call, card) = p.asks(&chat);
    // Another one meanwhile is not mixed with it.
    assert!(p.desk.ask_user(&chat, &json!({"questions": [{"question": "¿Otra?", "options": ["Sí"]}]})).is_err());
    p.desk.decide(&card.id, Answer::Chosen(vec![(card.questions[0].id.clone(), vec!["Librería".into()])]), false).unwrap();
    let said = call.join().unwrap().unwrap();
    assert!(said.contains("¿De dónde salen los iconos? Librería"), "{said}");
    assert_eq!(p.desk.read(|s| s.live[&chat].turn.clone()), turn, "no empieza otro turno");
    assert_eq!(p.mine(&chat), ["duerme"], "ni se manda otro mensaje");
    p.until("que se vaya la tarjeta", |s| s.approvals.is_empty());
    // Left out, it decides by itself; and then it may ask again.
    let (call, card) = p.asks(&chat);
    p.desk.decide(&card.id, Answer::Deny, false).unwrap();
    assert!(call.join().unwrap().unwrap().contains("omitió"));
}
#[test]
fn who_writes_or_stops_does_not_leave_it_waiting() {
    let p = Place::new("escribe");
    let chat = p.busy();
    let (call, _) = p.asks(&chat);
    p.desk.send(&chat, "ninguna de esas");
    assert!(call.join().unwrap().unwrap().contains("te escribió"));
    let (call, _) = p.asks(&chat);
    p.desk.stop(&chat);
    assert!(call.join().unwrap().is_err());
    p.until("que pare", |s| !s.live.contains_key(&chat) && s.approvals.is_empty());
    assert!(p.desk.ask_user(&chat, &which()).is_err() && p.desk.ask_user("helper:x", &which()).is_err());
}
