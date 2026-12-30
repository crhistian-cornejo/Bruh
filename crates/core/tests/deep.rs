//! «Investigar a fondo» with a Perplexity that only pretends: what is asked before spending, what comes back and where it stops.
#![cfg(unix)]
use bruh_core::{Done, connectors::{Errand, Found, Perplexity}, crew::helpers::State as Helper, desk::*, hand::Hand, model::*};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, os::unix::fs::PermissionsExt, path::PathBuf, sync::{Arc, Mutex, Once}, time::{Duration, Instant}};

static READY: Once = Once::new();
fn base() -> PathBuf {
    let base = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-deep-{}", std::process::id()));
    READY.call_once(|| unsafe {
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        for (key, to) in [("FINGIDO_CASA", ""), ("FINGIDO_LOG", "log")] { std::env::set_var(key, base.join(to)); }
    });
    base
}
/// Its program answers with the question and one page. The one that says «lento» does not end by itself.
struct Pretend { program: PathBuf, left: Mutex<Option<f64>> }
impl Perplexity for Pretend {
    fn connected(&self) -> bool { true }
    fn waiting(&self) -> bool { false }
    fn problem(&self) -> String { String::new() }
    fn sign_in(&self) {}
    fn cancel(&self) {}
    fn asked(&self, _: &str) -> bool { false }
    fn program(&self) -> Option<PathBuf> { Some(self.program.clone()) }
    fn credits(&self) -> Option<f64> { *self.left.lock().unwrap() }
    fn about(&self) -> Done<String> { Ok(String::new()) }
    fn run(&self, _: &Errand, _: &Hand, _: &dyn Fn(&str) -> bool) -> Done<Found> {
        Ok(Found { text: "Encargo".into(), sources: vec![("Encargada".into(), "https://encargo.example/x".into())], ..Found::default() })
    }
}
struct Place { desk: Arc<Desk>, chat: String, line: Arc<Pretend>, at: PathBuf }
impl Place {
    fn new(name: &str, left: Option<f64>) -> Place {
        let at = base().join(name);
        fs::create_dir_all(&at).unwrap();
        let program = at.join("perplexity");
        fs::write(&program, r#"#!/bin/sh
words=$(cat); name=$(printf '%s' "$words" | head -1)
printf '%s\n' "$words" >> "$(dirname "$0")/preguntas"
printf '{"type":"session.started","thread_id":"t1"}\n'
case "$words" in *lento*) printf '{"type":"item.updated","item":{"id":"a","kind":"answer_markdown","markdown":"A medias"}}\n'; exec sleep 60;; esac
printf '{"type":"item.updated","item":{"id":"a","kind":"answer_markdown","markdown":"Hallado: %s.[1]"}}\n' "$name"
printf '{"type":"item.updated","item":{"id":"f","kind":"sources","sources":[{"number":1,"title":"Una","url":"https://una.example/x"},{"number":2,"title":"Otra","url":"https://otra.example"}]}}\n'
printf '{"type":"turn.completed"}\n'
"#).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let desk = Desk::open(at.join("casa"), HashMap::from([(Client::Claude, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude"))]));
        let line = Arc::new(Pretend { program, left: Mutex::new(left) });
        desk.connections.perplexity_with(line.clone());
        // With all the access there is, it is asked all the same.
        let chat = desk.start(New { access: Access::Full, engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
        desk.send(&chat, "duerme");
        let p = Place { desk, chat, line, at };
        p.until("que empiece", |s| s.live.get(&p.chat).is_some_and(|l| l.draft == "Zzz"));
        p
    }
    fn until(&self, what: &str, ok: impl Fn(&State) -> bool) { let start = Instant::now(); while !self.desk.read(&ok) { assert!(start.elapsed() < Duration::from_secs(25), "no llegó: {what}"); std::thread::sleep(Duration::from_millis(20)); } }
    /// Asks, and answers the card with `said`.
    fn ask(&self, questions: &[&str], said: Option<Answer>) -> Done<String> {
        let input = json!({"questions": questions.iter().map(|q| json!({"name": q, "question": q})).collect::<Vec<Value>>()});
        let (desk, chat) = (self.desk.clone(), self.chat.clone());
        let call = std::thread::spawn(move || desk.deep_research(&chat, &input));
        if let Some(said) = said {
            self.until("la tarjeta", |s| !s.approvals.is_empty());
            let card = self.desk.read(|s| s.approvals[0].clone());
            assert!(questions.iter().all(|q| card.detail.contains(q)) && self.asked().is_empty(), "{card:?}");
            self.desk.decide(&card.id, said, false).unwrap();
        }
        call.join().unwrap()
    }
    fn asked(&self) -> String { fs::read_to_string(self.at.join("preguntas")).unwrap_or_default() }
}
fn cap(said: &str) -> Option<Answer> { Some(Answer::Chosen(vec![("cap".into(), vec![said.into()])])) }

#[test]
fn it_comes_back_with_its_sources() {
    let p = Place::new("va", Some(100.0));
    let said = p.ask(&["uno", "dos"], cap("10 créditos")).unwrap();
    assert!(["Hallado: uno.[1](https://una.example/x)", "Hallado: dos", "[Otra](https://otra.example)", "de 10 créditos"].iter().all(|w| said.contains(w)), "{said}");
    // Another round is not asked again, nor are the ones before told again.
    let said = p.ask(&["tres"], None).unwrap();
    assert!(said.contains("Hallado: tres") && !said.contains("Hallado: uno"), "{said}");
    assert!(p.desk.read(|s| s.approvals.is_empty() && s.crew.helpers.of(&p.chat).iter().all(|h| h.state == Helper::Done && h.engine.client == Client::Perplexity)));
    assert!(p.ask(&["1", "2", "3", "4", "5", "6"], None).is_err());
    // What it looked at stays with the answer, though the client of the turn knows nothing of it.
    p.desk.stop(&p.chat);
    p.until("que acabe", |s| s.live.is_empty());
    let webs = p.desk.read(|s| s.chat(&p.chat).unwrap().items.iter().filter(|i| !i.mine).flat_map(|i| bruh_core::webs::consulted(&i.steps)).map(|w| w.url).collect::<Vec<_>>());
    assert_eq!(webs, ["https://una.example/x", "https://otra.example"]);
}
#[test]
fn nothing_is_spent_without_a_yes() {
    let p = Place::new("no", Some(100.0));
    assert!(p.ask(&["uno"], Some(Answer::Deny)).unwrap_err().contains("no quiso"));
    assert!(p.ask(&["uno"], None).unwrap_err().contains("no quiso") && p.asked().is_empty());
    let p = Place::new("mucho", Some(100.0));
    assert!(p.ask(&["uno"], cap("500")).unwrap_err().contains("más de lo que queda") && p.asked().is_empty());
    // With no figure there is no limit to hold.
    let p = Place::new("ciego", None);
    assert!(p.ask(&["uno"], None).unwrap_err().contains("No pude leer") && p.asked().is_empty());
    assert!(p.desk.deep_research("helper:x", &json!({"questions": ["uno"]})).is_err());
}
#[test]
fn it_stops_at_the_limit() {
    let p = Place::new("tope", Some(100.0));
    let (desk, chat, line) = (p.desk.clone(), p.chat.clone(), p.line.clone());
    std::thread::spawn(move || {
        while !desk.read(|s| s.crew.helpers.of(&chat).iter().any(|h| h.draft == "A medias")) { std::thread::sleep(Duration::from_millis(20)); }
        *line.left.lock().unwrap() = Some(87.5);
    });
    let said = p.ask(&["lento", "rápido"], cap("12")).unwrap();
    assert!(["Hallado: rápido", "llegó al tope", "A medias", "Gastado: 12,5 de 12"].iter().all(|w| said.contains(w)), "{said}");
    assert!(p.ask(&["más"], None).unwrap_err().contains("tope") && !p.asked().contains("más"));
    // It cannot be made to go on outside of what was allowed.
    let id = p.desk.read(|s| s.crew.helpers.of(&p.chat).iter().find(|h| h.state == Helper::Stopped).unwrap().id.clone());
    assert!(!p.desk.resume_helper(&id));
}
