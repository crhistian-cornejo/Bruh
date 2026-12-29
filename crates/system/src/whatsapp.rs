//! A message by WhatsApp without leaving Bruh. WhatsApp has no door for other apps: its own address opens the chat with the words
//! written, and somebody has to press its button. Bruh does it from behind, and only says «sent» when WhatsApp itself has kept
//! the message: a press that nobody confirmed was told as sent while the words were still in the field.
use bruh_core::inbox::{Source, local};
use bruh_hands::{Grant, Platform, Rect, keys::chord, platform::{App, Node, Spot}};
use std::{sync::{Arc, Mutex}, time::{Duration, Instant}};

use crate::Done;

/// What there is where one writes, against the words that have to go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field { Ours, Empty, Other }

/// What the sending does with WhatsApp. The tests have one made up.
pub trait Chat {
    /// The last message it has kept, to know the new one from those before. Nothing when its messages cannot be read.
    fn mark(&self) -> Option<i64>;
    /// Opens the chat with the words written, without coming to the front.
    fn open(&self) -> bool;
    /// What its field has. Nothing while no field is in sight.
    fn written(&self) -> Option<Field>;
    /// Its button.
    fn press(&self) -> bool;
    /// The Return key, in that field.
    fn enter(&self) -> bool;
    /// The same key with WhatsApp in front for an instant: behind, it may not listen to the keyboard.
    fn insist(&self) -> bool { self.enter() }
    /// Whether it has been too long. Each look can take its time, so the steps alone do not say.
    fn tired(&self) -> bool { false }
    /// Whether it has kept a message of the user's with these words after the mark.
    fn left(&self, mark: i64) -> bool;
    fn wait(&self, time: Duration) { std::thread::sleep(time) }
}

const STEP: Duration = Duration::from_millis(200);
/// How many steps each thing is waited for: WhatsApp may have to start.
const OPENS: usize = 75;
const GOES: usize = 40;
const PATIENCE: Duration = Duration::from_secs(25);
/// Its button did nothing in this many: then the key, once.
const SLOW: usize = 10;
/// And the key from behind nothing either in this many: then once more, in front.
const DEAF: usize = 20;
/// A window that was being made can lose the words of the address: with the field in sight and without them this long, it is asked again, once.
const LOST: usize = 12;

/// True when WhatsApp has the message; false when the words left its field but nothing says that they were kept.
pub fn deliver(chat: &dyn Chat) -> Done<bool> {
    let mark = chat.mark();
    if !chat.open() { return Err(t!("WhatsApp no se abrió.").into()) }
    // Only with exactly these words in the field is anything pressed: a draft of the user's could be there.
    let (mut seen, mut last) = (0, None);
    let ready = (0..OPENS).take_while(|n| *n == 0 || !chat.tired()).any(|_| {
        chat.wait(STEP);
        let now = chat.written();
        if now.is_some() { (seen, last) = (seen + 1, now); }
        if seen == LOST && now != Some(Field::Ours) { chat.open(); }
        now == Some(Field::Ours)
    });
    if !ready {
        return Err(match last {
            None => t!("Bruh no encontró dónde se escribe en WhatsApp. No lo envié."),
            Some(Field::Other) => t!("Ese chat ya tiene otro texto a medias en WhatsApp. No lo toqué."),
            _ => t!("WhatsApp no mostró el mensaje escrito. No lo envié."),
        }.into());
    }
    // The button comes a moment after the words.
    chat.wait(STEP * 2);
    let mut pressed = chat.press();
    let mut tries = 0;
    for step in 0..GOES {
        chat.wait(STEP);
        if mark.is_some_and(|m| chat.left(m)) { return Ok(true) }
        match chat.written() {
            // Gone from the field. Without its messages at hand there is nobody else to ask.
            Some(Field::Empty | Field::Other) if mark.is_none() && pressed => return Ok(false),
            Some(Field::Ours) if tries == 0 && (!pressed || step >= SLOW) => { tries = 1; pressed |= chat.enter(); }
            Some(Field::Ours) if tries == 1 && step >= DEAF => { tries = 2; pressed |= chat.insist(); }
            _ => {}
        }
    }
    if chat.written() == Some(Field::Ours) { return Err(t!("WhatsApp no lo envió: el mensaje sigue escrito allí.").into()) }
    Ok(false)
}

/// The same words, however each one keeps its spaces.
fn same(a: &str, b: &str) -> bool {
    // WhatsApp marks the direction of the writing with signs that are not seen.
    let plain = |t: &str| t.chars().filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}' | '\u{fffc}')).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    plain(a) == plain(b)
}

/// The button that sends, among what is around the field: by its name, or the last one of its line.
fn button(field: Rect, spots: &[Spot]) -> Option<&Spot> {
    const NAMES: [&str; 6] = ["enviar", "send", "发送", "enviar mensaje", "send message", "发送消息"];
    let buttons = || spots.iter().filter(|s| s.role == "AXButton" && s.node.is_some());
    // Near the field: elsewhere «send» can be anything, a contact or a link.
    let near = |s: &&Spot| { let m = s.rect.middle(); m.y > field.y - 12.0 && m.y < field.bottom() + 12.0 && m.x > field.right() - 48.0 && m.x < field.right() + 160.0 };
    buttons().filter(near).find(|s| NAMES.contains(&s.label.trim().to_lowercase().as_str()))
        .or_else(|| buttons().filter(near).max_by(|a, b| a.rect.x.total_cmp(&b.rect.x)))
}

/// The one of this computer.
struct Real<'a> { hands: Arc<dyn Platform>, address: String, words: &'a str, field: Mutex<Option<Node>>, before: Option<App>, clicks: u32, began: Instant }
impl Real<'_> {
    fn app(&self) -> Option<App> { self.hands.apps().into_iter().find(|a| is(a)) }
    /// Never in front because of Bruh: if it puts itself there, who was before comes back. If somebody is pressing with the mouse it
    /// may be them who want it: Bruh once took WhatsApp away from under the user's pointer, again and again.
    fn behind(&self) {
        if self.hands.input().clicks != self.clicks { return }
        if let Some(before) = self.before.as_ref().filter(|b| !is(b)) && self.hands.front().is_some_and(|f| is(&f)) { self.hands.raise(before) }
    }
}
fn is(app: &App) -> bool { app.id.to_lowercase().contains("whatsapp") || cfg!(windows) && app.name.to_lowercase().contains("whatsapp") }
impl Chat for Real<'_> {
    fn mark(&self) -> Option<i64> { local::mark(&local::database(Source::WhatsApp)?).ok() }
    fn open(&self) -> bool { crate::os::daily::open_behind(&self.address) }
    fn tired(&self) -> bool { self.began.elapsed() > PATIENCE }
    fn written(&self) -> Option<Field> {
        self.behind();
        let app = self.app()?;
        let what = |node: &Node| self.hands.facts(node).filter(|f| f.writes() && !f.search && !f.secret).map(|f| match f.value {
            Some(v) if same(&v, self.words) => Field::Ours,
            Some(v) if !v.trim().is_empty() && v.trim() != f.tag.trim() => Field::Other,
            _ => Field::Empty,
        });
        let mut kept = self.field.lock().unwrap();
        // The same field as before says it quickest, unless WhatsApp made another.
        if let Some(known) = kept.as_ref().and_then(what) { return Some(known) }
        // Its address leaves the cursor in the field.
        if let Some(node) = self.hands.focused(&app).filter(|n| what(n) == Some(Field::Ours)) { *kept = Some(node); return Some(Field::Ours) }
        let mut seen = None;
        for node in self.hands.fields(&app) {
            match what(&node) {
                Some(Field::Ours) => { *kept = Some(node); return Some(Field::Ours) }
                // The first one is the one at the foot. Only the one with these words is kept: another could be of another chat.
                other => seen = seen.or(other),
            }
        }
        seen
    }
    fn press(&self) -> bool {
        let kept = self.field.lock().unwrap().clone();
        let (Some(app), Some(field)) = (self.app(), kept) else { return false };
        let Some(rect) = self.hands.rect(&field) else { return false };
        let mut spots = self.hands.around(&field);
        if button(rect, &spots).is_none() { spots = self.hands.controls(&app, true); }
        button(rect, &spots).and_then(|s| s.node.as_ref()).is_some_and(|n| self.hands.press(n))
    }
    fn enter(&self) -> bool {
        let kept = self.field.lock().unwrap().clone();
        let (Some(app), Some(field)) = (self.app(), kept) else { return false };
        self.hands.focus(&field);
        self.wait(STEP);
        chord("return").is_some_and(|c| self.hands.keys(&app, &c))
    }
    fn insist(&self) -> bool {
        let Some(app) = self.app() else { return false };
        self.hands.raise(&app);
        self.wait(STEP * 2);
        // Only if it still has exactly these words.
        let done = self.written() == Some(Field::Ours) && self.enter();
        self.wait(STEP * 2);
        self.behind();
        done
    }
    fn left(&self, mark: i64) -> bool {
        local::database(Source::WhatsApp).and_then(|path| local::left(&path, mark).ok()).is_some_and(|all| all.iter().any(|t| same(t, self.words)))
    }
}

/// Sends `words` to the number of `address`, which is WhatsApp's own with the words in it.
pub fn send(address: &str, words: &str) -> Done<bool> {
    let hands = bruh_hands::platform();
    if !hands.has(Grant::Accessibility) { return Err(t!("Para enviar por WhatsApp hace falta el permiso de Accesibilidad, en Ajustes → Permisos.").into()) }
    let began = Instant::now();
    let real = Real { before: hands.front(), clicks: hands.input().clicks, began, hands, address: address.into(), words, field: Mutex::default() };
    let seen = crate::os::daily::in_sight();
    let done = deliver(&real);
    real.behind();
    // It was put away or closed: it goes back out of sight, with nothing left for the user to close. If it failed it stays.
    if done.is_ok() && !seen { crate::os::daily::put_away() }
    // How it went, never to whom nor what.
    if let Err(why) = &done { eprintln!("WhatsApp: {why} ({} ms)", began.elapsed().as_millis()) }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// A WhatsApp of paper: what works in it, and what was done with it.
    struct Paper { reads: bool, field: Cell<Option<Field>>, writes: usize, opens: Cell<usize>, front: bool, button: bool, key: bool, kept: Cell<bool>, done: RefCell<Vec<&'static str>> }
    fn paper() -> Paper { Paper { reads: true, field: Cell::new(None), writes: 1, opens: Cell::new(0), front: false, button: true, key: true, kept: Cell::new(false), done: RefCell::default() } }
    impl Paper { fn go(&self, works: bool) { if works { self.field.set(Some(Field::Empty)); self.kept.set(true); } } }
    impl Chat for Paper {
        fn mark(&self) -> Option<i64> { self.reads.then_some(7) }
        fn open(&self) -> bool { self.opens.set(self.opens.get() + 1); if self.field.get() != Some(Field::Other) { self.field.set(Some(if self.opens.get() >= self.writes { Field::Ours } else { Field::Empty })); } true }
        fn written(&self) -> Option<Field> { self.field.get() }
        fn press(&self) -> bool { self.done.borrow_mut().push("botón"); self.go(self.button); true }
        fn enter(&self) -> bool { self.done.borrow_mut().push("tecla"); self.go(self.key); true }
        fn insist(&self) -> bool { self.done.borrow_mut().push("delante"); self.go(self.front); true }
        fn left(&self, mark: i64) -> bool { mark == 7 && self.kept.get() }
        fn wait(&self, _: Duration) {}
    }

    #[test]
    fn sent_is_only_what_whatsapp_kept() {
        let well = paper();
        assert_eq!((deliver(&well), well.done.borrow().clone()), (Ok(true), vec!["botón"]));
        // Its messages cannot be read: it is not said as certain.
        assert_eq!(deliver(&Paper { reads: false, ..paper() }), Ok(false));
        // The button did nothing: the key, once.
        let slow = Paper { button: false, ..paper() };
        assert_eq!((deliver(&slow), slow.done.borrow().clone()), (Ok(true), vec!["botón", "tecla"]));
        // Neither: the words are still there, and that is what is said.
        let stuck = Paper { button: false, key: false, ..paper() };
        assert!(deliver(&stuck).is_err());
        assert_eq!(stuck.done.borrow().clone(), vec!["botón", "tecla", "delante"]);
        // It only listens to the key in front.
        let deaf = Paper { button: false, key: false, front: true, ..paper() };
        assert_eq!(deliver(&deaf), Ok(true));
    }
    #[test]
    fn another_draft_is_never_sent() {
        let theirs = Paper { field: Cell::new(Some(Field::Other)), ..paper() };
        assert!(deliver(&theirs).unwrap_err().contains("otro texto") && theirs.done.borrow().is_empty());
    }
    #[test]
    fn words_lost_on_the_way_are_asked_for_once_more() {
        let new = Paper { writes: 2, ..paper() };
        assert_eq!((deliver(&new), new.opens.get()), (Ok(true), 2));
        let never = Paper { writes: 9, ..paper() };
        assert!(deliver(&never).is_err() && never.opens.get() == 2 && never.done.borrow().is_empty());
    }
    #[test]
    fn the_words_are_the_same_with_other_spaces() {
        assert!(same("hola\u{200e} \nqué tal ", "hola qué  tal") && !same("hola", "hola?") && !same("", "hola"));
    }
    #[test]
    fn the_button_is_the_one_of_the_field() {
        let node = || Some(Node(Arc::new(())));
        let spot = |label: &str, x: f64, y: f64| Spot { label: label.into(), rect: Rect::new(x, y, 28.0, 28.0), role: "AXButton".into(), node: node(), ..Spot::default() };
        let field = Rect::new(400.0, 700.0, 300.0, 30.0);
        let all = [spot("Send", 20.0, 100.0), spot("Adjuntar", 360.0, 700.0), spot("Pegatinas", 705.0, 700.0), spot("Enviar", 740.0, 700.0), spot("Cerrar", 1100.0, 702.0)];
        assert_eq!(button(field, &all).unwrap().label, "Enviar");
        // Without a name, the last of its line; never one of another part of the window.
        let mute = [spot("", 705.0, 700.0), spot("x", 742.0, 700.0), spot("", 742.0, 90.0)];
        assert_eq!(button(field, &mute).unwrap().label, "x");
        assert!(button(field, &all[..2]).is_none());
    }
}
