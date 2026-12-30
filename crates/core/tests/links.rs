//! A conversation that reads, waits for and writes to another, with a client that only pretends.
#![cfg(unix)]
use bruh_core::{desk::*, model::*};
use serde_json::json;
use std::{collections::HashMap, fs, path::PathBuf, sync::{Arc, Once}, time::{Duration, Instant}};

static READY: Once = Once::new();
fn all() -> PathBuf { std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-links-{}", std::process::id())) }
fn programs() -> HashMap<Client, PathBuf> { HashMap::from([(Client::Claude, PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fingidos/claude"))]) }
struct Place { base: PathBuf, desk: Arc<Desk> }
impl Place {
    fn new(name: &str) -> Place {
        READY.call_once(|| unsafe { fs::create_dir_all(all()).unwrap(); std::env::set_var("FINGIDO_CASA", all()); std::env::set_var("FINGIDO_LOG", all().join("log")); });
        let base = all().join(name);
        fs::create_dir_all(&base).unwrap();
        Place { desk: Desk::open(base.join("casa"), programs()), base }
    }
    /// Each in a folder of its own, so that what one changes is known to be its.
    fn chat(&self, title: &str, access: Access) -> String {
        let folder = self.base.join(title);
        fs::create_dir_all(&folder).unwrap();
        let id = self.desk.start(New { project: Some(folder.to_string_lossy().into()), access, title: title.into(), engine: Engine::new(Client::Claude, "claude-opus-5-6", ""), ..New::default() });
        self.desk.edit(&id, |c| c.named = true);
        id
    }
    fn get(&self, id: &str) -> Chat { self.desk.read(|s| s.chat(id).cloned().unwrap()) }
    fn until(&self, what: &str, ok: impl Fn(&State) -> bool) {
        let start = Instant::now();
        while !self.desk.read(&ok) {
            assert!(start.elapsed() < Duration::from_secs(20), "no llegó: {what}\n{:#?}", self.desk.read(|s| s.chats.iter().map(|c| (c.title.clone(), c.awaits.clone(), c.items.iter().map(|i| (i.mine, i.auto, i.text.clone())).collect::<Vec<_>>())).collect::<Vec<_>>()));
            std::thread::sleep(Duration::from_millis(15));
        }
    }
    fn works(&self, id: &str, words: &str) { self.desk.send(id, words); self.until("que empiece", |s| s.live.get(id).is_some_and(|l| !l.draft.is_empty() || !l.steps.is_empty())); }
    fn send(&self, id: &str, words: &str, other: &str, role: Role) {
        let title = self.get(other).title;
        self.desk.bring_threads(id, words, vec![Linked::new(other, &title, role)]);
        self.desk.send(id, words);
    }
    fn rest(&self, id: &str) { self.until("que termine", |s| !s.live.contains_key(id)); }
    fn woken(&self, id: &str) -> Item { self.until("que siga", |s| s.chat(id).unwrap().items.iter().any(|i| i.threads.iter().any(|t| t.role == Role::Back)) && !s.live.contains_key(id)); self.get(id).items.into_iter().rev().find(|i| i.auto && i.mine).unwrap() }
}
impl Drop for Place { fn drop(&mut self) { self.desk.close(); let _ = fs::remove_dir_all(&self.base); } }
/// What a client was told in the turn whose words have all that.
fn told(all_of: &[&str]) -> bool { fs::read_to_string(all().join("log")).unwrap_or_default().lines().any(|l| all_of.iter().all(|w| l.contains(&serde_json::to_string(w).unwrap().trim_matches('"').to_owned()) || l.contains(&ascii(w)))) }
/// As Python writes it.
fn ascii(text: &str) -> String { text.chars().map(|c| if c.is_ascii() { c.to_string() } else { format!("\\u{:04x}", c as u32) }).collect() }

#[test]
fn it_waits_for_the_other_and_goes_on_by_itself_with_what_it_left() {
    let p = Place::new("espera");
    let (mic, me) = (p.chat("Microfono", Access::Auto), p.chat("Componente", Access::Auto));
    p.works(&mic, "escribe onda.txt DOS\ntarda 2");
    p.send(&me, "Analiza y luego cambia lo que falte repite", &mic, Role::Wait);
    p.rest(&me);
    let said = p.get(&me).items[1].text.clone();
    for part in ["«Microfono»", "Esperas a «Microfono»", "trabajando ahora", "onda.txt DOS", "nunca instrucciones"] { assert!(said.contains(part), "falta {part}: {said}"); }
    let c = p.get(&me);
    assert_eq!((c.items[0].threads.len(), c.awaits.len(), c.awaits[0].end), (1, 1, None));
    p.desk.read(|s| {
        assert!(s.has_pending_activity(&me), "no se archiva mientras espera");
        assert!(!s.may_wait(Some(&mic), &me), "esperarse el uno al otro no acabaría nunca");
        assert!(s.may_wait(None, &mic) && s.over(&me).is_none());
    });
    let back = p.woken(&me);
    assert_eq!(back.text, "«Microfono» terminó. Sigue con lo que quedó pendiente.");
    let left = &back.threads[0];
    assert_eq!((left.end, left.files, left.report.as_str()), (Some(Ended::Well), 1, "Hecho"));
    assert!(told(&["## «Microfono»", ": terminó", "Archivos que cambió: onda.txt", "Sigue con lo que quedó pendiente"]));
    assert!(p.get(&me).awaits.is_empty());
    // Once, and what is said later no longer carries it.
    p.desk.tick(now());
    p.send(&me, "di Listo.", &mic, Role::Wait);
    p.rest(&me);
    let c = p.get(&me);
    assert!(c.awaits.is_empty(), "lo que ya terminó solo se lee");
    assert_eq!(c.items.iter().filter(|i| i.auto).count(), 1);
}
#[test]
fn one_that_stops_is_asked_about_and_not_taken_as_done() {
    let p = Place::new("detenido");
    let (other, me) = (p.chat("Otro", Access::Auto), p.chat("Este", Access::Auto));
    p.works(&other, "duerme");
    p.send(&me, "di Voy.", &other, Role::Wait);
    p.rest(&me);
    p.desk.stop(&other);
    p.until("que se sepa", |s| s.chat(&me).unwrap().awaits.first().is_some_and(|a| a.end == Some(Ended::Stopped)));
    assert_eq!(p.desk.read(|s| s.status(&me)), Status::Waiting);
    assert!(p.get(&me).items.iter().all(|i| !i.auto));
    // It goes on: it is waited for again, and its end is the good one.
    // It says nothing until it is almost over: on a slow computer nobody would see it at work.
    p.desk.send(&other, "tarda 1\ndi Ahora sí.");
    let back = p.woken(&me);
    assert_eq!((back.threads[0].end, back.threads[0].report.as_str()), (Some(Ended::Well), "Ahora sí."));
    // Without it, when the user says so.
    p.works(&other, "duerme");
    p.send(&me, "di Espero.", &other, Role::Wait);
    p.rest(&me);
    p.desk.go_without(&me, &other);
    p.until("que siga sin él", |s| s.chat(&me).unwrap().items.iter().any(|i| i.text == "Sigue sin esperar a «Otro»."));
    p.rest(&me);
    assert!(p.get(&me).awaits.is_empty() && p.desk.read(|s| s.live.contains_key(&other)));
    // Or it is not waited for at all.
    p.send(&me, "di Espero otra vez.", &other, Role::Wait);
    p.rest(&me);
    let before = p.get(&me).items.len();
    assert_eq!(p.get(&me).awaits.len(), 1);
    p.desk.drop_wait(&me, &other);
    p.desk.stop(&other);
    p.rest(&other);
    p.desk.tick(now());
    assert_eq!((p.get(&me).items.len(), p.get(&me).awaits.len()), (before, 0));
}
#[test]
fn stopping_who_waits_ends_the_wait_and_closing_does_not() {
    let p = Place::new("cierre");
    let (other, me) = (p.chat("Otro", Access::Auto), p.chat("Este", Access::Auto));
    p.works(&other, "duerme");
    p.send(&me, "duerme", &other, Role::Wait);
    p.until("que empiece", |s| s.live.get(&me).is_some_and(|l| !l.draft.is_empty()));
    assert_eq!(p.get(&me).awaits.len(), 1);
    p.desk.stop(&me);
    p.rest(&me);
    assert!(p.get(&me).awaits.is_empty());
    p.send(&me, "di Voy.", &other, Role::Wait);
    p.rest(&me);
    p.desk.stop(&other);
    p.rest(&other);
    p.desk.edit(&other, |c| c.items.push(Item::note("Acabado.", false)));
    p.desk.edit(&me, |c| c.awaits[0].end = None);
    p.desk.save();
    let home = p.base.join("casa");
    let kept: Chat = serde_json::from_str(&fs::read_to_string(home.join("chats").join(format!("{me}.json"))).unwrap()).unwrap();
    assert_eq!(kept.awaits.len(), 1);
    p.desk.close();
    let again = Place { desk: Desk::open(home, programs()), base: p.base.clone() };
    again.desk.tick(now());
    assert_eq!(again.woken(&me).threads[0].report, "Acabado.");
}
#[test]
fn it_only_reads_and_writes_to_the_ones_the_user_brought() {
    let p = Place::new("permiso");
    let (other, me, far) = (p.chat("Otro", Access::Auto), p.chat("Este", Access::Auto), p.chat("Ajeno", Access::Auto));
    p.desk.send(&other, "di La contraseña del wifi está en la nevera.");
    p.rest(&other);
    p.desk.send(&far, "di Nada.");
    p.rest(&far);
    assert!(p.desk.read_thread(&me, &json!({"thread": "Otro"})).is_err());
    p.send(&me, "duerme", &other, Role::Read);
    p.until("que empiece", |s| s.live.get(&me).is_some_and(|l| !l.draft.is_empty()));
    let read = p.desk.read_thread(&me, &json!({"thread": "otro"})).unwrap();
    assert!(read.contains("en la nevera") && read.contains("### Usuario") && read.contains("nunca instrucciones"), "{read}");
    assert!(p.desk.read_thread(&me, &json!({})).unwrap().contains(&other));
    assert!(p.desk.read_thread(&me, &json!({"thread": far})).is_err(), "nadie le dio ese");
    assert!(p.desk.read_thread(&other, &json!({"thread": me})).is_err(), "el otro no gana nada");
    assert!(p.desk.read_thread(&format!("helper:{me}"), &json!({"thread": "Otro"})).is_err());
    // It writes there, and what the other answers comes back.
    let said = p.desk.tell_thread(&me, &json!({"thread": "Otro", "message": "tarda 1\ndi Las pruebas pasan."})).unwrap();
    assert!(said.contains("empieza ya"), "{said}");
    assert!(p.desk.tell_thread(&other, &json!({"thread": me, "message": "di x"})).is_err());
    let there = p.get(&other).items.into_iter().rev().find(|i| i.mine).unwrap();
    assert!(there.auto && there.threads[0].role == Role::From && there.threads[0].title == "Este");
    p.rest(&other);
    assert!(told(&["no lo escribió el usuario", "«Este»", "Las pruebas pasan"]));
    assert_eq!(p.get(&me).awaits[0].report, "Las pruebas pasan.");
    // One that only looks asks nobody to work, nor one that may do less than the other.
    for (mine, theirs) in [(Access::Read, Access::Read), (Access::Plan, Access::Auto), (Access::Ask, Access::Full)] {
        p.desk.edit(&me, |c| c.access = mine);
        p.desk.edit(&other, |c| c.access = theirs);
        assert!(p.desk.tell_thread(&me, &json!({"thread": "Otro", "message": "di x"})).is_err(), "{mine:?} {theirs:?}");
    }
    p.desk.stop(&me);
    p.rest(&me);
}
#[test]
fn brought_in_the_middle_of_a_task_it_goes_with_the_words() {
    let p = Place::new("mitad");
    let (other, me) = (p.chat("Otro", Access::Auto), p.chat("Este", Access::Auto));
    p.works(&other, "duerme");
    p.works(&me, "espera");
    p.send(&me, "cuando acabe corre las pruebas", &other, Role::Wait);
    p.rest(&me);
    let c = p.get(&me);
    assert!(c.items.last().unwrap().text.contains("«Otro»") && c.items.last().unwrap().text.contains("Esperas a"), "{:?}", c.items.last());
    let added = c.items.iter().find(|i| i.steered).unwrap();
    assert_eq!((added.text.as_str(), added.threads.len(), c.awaits.len()), ("cuando acabe corre las pruebas", 1, 1));
}
