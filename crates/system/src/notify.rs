//! Notices of the system when he finishes and you are not looking: Bruh in the background, or another conversation on screen.
//! A click opens the conversation.
use std::sync::Arc;

use crate::prefs::Prefs;

/// Runs when the system does not let him show it, from any thread. The bubble of Bruh takes its place.
pub type Otherwise = Box<dyn FnOnce() + Send>;
/// Opens the conversation of a notice, from any thread.
pub type Open = Arc<dyn Fn(Option<String>) + Send + Sync>;

pub trait Board: Send + Sync {
    /// The notice of a conversation takes the place of the one it had.
    fn post(&self, title: &str, text: &str, talk: Option<&str>, otherwise: Otherwise);
}

pub struct Notices { prefs: Prefs, board: Arc<dyn Board> }

impl Notices {
    pub fn new(prefs: Prefs, board: Arc<dyn Board>) -> Self { Self { prefs, board } }
    /// The system of this computer. It is made once, when the app has started.
    pub fn system(prefs: Prefs, open: Open) -> Self { Self::new(prefs, crate::os::notify::board(open)) }
    /// Whether the notices of the system take the place of his bubble.
    pub fn on(&self) -> bool { self.prefs.on("notify", true) }
    pub fn turn(&self, on: bool) { self.prefs.set("notify", on) }
    pub fn post(&self, title: &str, text: &str, talk: Option<&str>, otherwise: impl FnOnce() + Send + 'static) {
        if self.on() { self.board.post(title, text, talk, Box::new(otherwise)) } else { otherwise() }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    struct Wall(Mutex<Vec<(String, Option<String>)>>, bool);
    impl Board for Wall {
        fn post(&self, _: &str, text: &str, talk: Option<&str>, otherwise: Otherwise) { if self.1 { self.0.lock().unwrap().push((text.into(), talk.map(Into::into))) } else { otherwise() } }
    }
    #[test]
    fn the_bubble_takes_its_place() {
        let bubbles = Arc::new(Mutex::new(0));
        let count = || { let b = bubbles.clone(); move || *b.lock().unwrap() += 1 };
        let wall = Arc::new(Wall(Mutex::default(), true));
        let notices = Notices::new(Prefs::memory(), wall.clone());
        notices.post("Bruh", "Listo", Some("c1"), count());
        notices.turn(false);
        notices.post("Bruh", "Listo", None, count());
        Notices::new(Prefs::memory(), Arc::new(Wall(Mutex::default(), false))).post("Bruh", "Listo", None, count());
        assert_eq!((wall.0.lock().unwrap()[..].to_vec(), *bubbles.lock().unwrap()), (vec![("Listo".into(), Some("c1".into()))], 2));
    }
    /// Without an app around it the system has nobody to show it for, and says so. Nothing appears on screen.
    #[test]
    #[cfg(target_os = "macos")]
    fn without_an_app() {
        let (line, answer) = std::sync::mpsc::channel();
        Notices::system(Prefs::memory(), Arc::new(|_| {})).post("Bruh", "Prueba", None, move || line.send(()).unwrap());
        answer.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    }
}
