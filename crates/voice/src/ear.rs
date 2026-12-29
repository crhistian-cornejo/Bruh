//! What each system has to bring for dictation and for reading aloud.
use crate::meter::Meter;
use crate::microphone::Choice;
use std::sync::Arc;

/// What the recogniser understood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sense {
    /// Everything of this phrase so far. The last one will not change.
    Text { text: String, last: bool },
    /// It cannot go on, or the phrase is over without words.
    Failed(String),
}

pub type Hear = Arc<dyn Fn(Sense) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// Only «Hey Bro» matters.
    Wake,
    /// One phrase.
    Order,
    /// Phrases until the user says enough.
    Dictation,
}

/// How to listen.
#[derive(Clone)]
pub struct Want {
    /// Names that may be said.
    pub words: Vec<String>,
    pub what: What,
    /// Only dictation shows the wave, so nothing else measures it.
    pub meter: Option<Arc<Meter>>,
    pub microphone: Choice,
}

pub trait Ear {
    /// Asks for the permissions and says what is missing, once, from any thread.
    fn allow(&mut self, done: Box<dyn FnOnce(Result<(), String>) + Send>);
    fn open(&mut self, want: Want, hear: Hear) -> Result<(), String>;
    /// Closes the microphone. The last words may still come.
    fn finish(&mut self);
    /// Forgets everything.
    fn close(&mut self);
    /// With [`What::Wake`] it only understands «Hey Bro», and not what follows in the same breath.
    fn only_wakes(&self) -> bool {
        false
    }
}

pub trait Mouth {
    fn say(&mut self, text: &str) -> Result<(), String>;
    fn stop(&mut self);
    fn speaking(&mut self) -> bool;
}
