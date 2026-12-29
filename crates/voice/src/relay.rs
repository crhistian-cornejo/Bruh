//! A call answered by the model of the chat: what the user says goes to it as a message, and its answer is read aloud
//! with the voice of the system, sentence by sentence as it arrives. No service of voice and no key.
use crate::dictation::Dictation;
use crate::ear::{Ear, Hear, Mouth, Sense, Want, What};
use crate::meter::Meter;
use crate::microphone::Choice;
use crate::talk::{Event, Phase};
use crate::vocabulary::{boosted, fix};
use std::collections::VecDeque;
use std::sync::Arc;
use uuid::Uuid;

/// The silence that ends what the user says.
const SILENCE: f64 = 0.8;
/// After his voice, before listening again: the room still rings.
const ECHO: f64 = 0.25;
/// A voice takes a moment to begin.
const STARTS: f64 = 0.4;
const PATIENCE: f64 = 75.0;

/// Where the words of the recogniser go, with the number of the listening.
pub(crate) type Heard = Arc<dyn Fn(u32, Sense) + Send + Sync>;

pub(crate) struct Relay {
    ear: Box<dyn Ear>,
    mouth: Box<dyn Mouth>,
    pub meter: Arc<Meter>,
    heard: Heard,
    names: Vec<String>,
    microphone: Choice,
    /// With headphones he does not hear himself, so one may talk over him.
    open_ears: bool,
    pub phase: Phase,
    allowed: bool,
    muted: bool,
    listening: bool,
    generation: u32,
    said: Dictation,
    /// The user has stopped when this comes.
    silence: Option<f64>,
    line: Uuid,
    /// A turn is with the chat and its answer is not over.
    asked: bool,
    /// What of the answer is already queued.
    taken: String,
    queue: VecDeque<String>,
    /// What is sounding, since when, and whether the voice was seen to begin.
    reading: Option<(String, f64, bool)>,
    /// Not before this.
    deaf: f64,
    failures: u32,
    opened: f64,
    quiet: f64,
    out: Vec<Event>,
}

impl Relay {
    #[allow(clippy::too_many_arguments)]
    pub fn new(ear: Box<dyn Ear>, mouth: Box<dyn Mouth>, meter: Arc<Meter>, heard: Heard, names: &[String], microphone: Choice, open_ears: bool, now: f64) -> Self {
        Self {
            ear,
            mouth,
            meter,
            heard,
            names: boosted(names),
            microphone,
            open_ears,
            phase: Phase::Connecting,
            allowed: false,
            muted: false,
            listening: false,
            generation: 0,
            said: Dictation::default(),
            silence: None,
            line: Uuid::new_v4(),
            asked: false,
            taken: String::new(),
            queue: VecDeque::new(),
            reading: None,
            deaf: 0.0,
            failures: 0,
            opened: 0.0,
            quiet: now,
            out: vec![],
        }
    }
    pub fn take(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.out)
    }
    /// Asks for the microphone and the recogniser. The answer comes to [`Relay::allowed`].
    pub fn ask(&mut self, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
        self.ear.allow(done);
    }
    pub fn allowed(&mut self, how: Result<(), String>, now: f64) {
        match how {
            Ok(()) => {
                self.allowed = true;
                self.quiet = now;
                self.shift(Phase::Listening);
                self.tick(now, self.muted);
            }
            Err(why) => self.end(&why),
        }
    }
    fn shift(&mut self, next: Phase) {
        if self.phase != next {
            self.phase = next;
            self.out.push(Event::Phase(next));
        }
    }
    pub fn end(&mut self, reason: &str) {
        if self.phase == Phase::Off {
            return;
        }
        self.mouth.stop();
        self.close();
        self.ear.close();
        self.queue.clear();
        self.phase = Phase::Off;
        self.out.push(Event::Phase(Phase::Off));
        self.out.push(Event::Ended { reason: reason.into() });
    }
    fn close(&mut self) {
        if std::mem::take(&mut self.listening) {
            self.generation += 1;
            self.ear.close();
        }
        self.silence = None;
    }
    fn listen(&mut self, now: f64) {
        let generation = self.generation + 1;
        let heard = self.heard.clone();
        let hear: Hear = Arc::new(move |sense| heard(generation, sense));
        let want = Want { words: self.names.clone(), what: What::Order, meter: Some(self.meter.clone()), microphone: self.microphone };
        match self.ear.open(want, hear) {
            Ok(()) => (self.generation, self.listening, self.opened) = (generation, true, now),
            Err(why) => self.end(&why),
        }
    }
    /// Every few hundredths of a second.
    pub fn tick(&mut self, now: f64, muted: bool) {
        self.muted = muted;
        if self.phase == Phase::Off || !self.allowed {
            return;
        }
        if let Some((_, since, begun)) = &mut self.reading {
            let speaking = self.mouth.speaking();
            *begun |= speaking;
            if !speaking && (*begun || now - *since > STARTS) {
                self.reading = None;
                (self.deaf, self.quiet) = (now + ECHO, now);
            }
        }
        if self.reading.is_none() {
            if let Some(sentence) = self.queue.pop_front() {
                self.read(sentence, now);
            } else if self.phase == Phase::Speaking {
                self.shift(Phase::Listening);
            }
        }
        if self.silence.is_some_and(|at| now >= at) {
            self.turn(now);
        }
        // With speakers it listens only while he is not talking, nor about to go on.
        let talking = self.reading.is_some() || !self.queue.is_empty() || now < self.deaf;
        if muted || (talking && !self.open_ears) {
            self.close();
        } else if !self.listening {
            self.listen(now);
        }
        if !self.asked && self.reading.is_none() && self.queue.is_empty() && self.silence.is_none() && now - self.quiet > PATIENCE {
            self.end(crate::talk::silence());
        }
    }
    fn read(&mut self, sentence: String, now: f64) {
        self.shift(Phase::Speaking);
        self.out.push(Event::Caption { id: Uuid::new_v4(), mine: false, text: sentence.clone(), partial: true });
        match self.mouth.say(&sentence) {
            Ok(()) => self.reading = Some((sentence, now, false)),
            Err(why) => self.out.push(Event::Notice(why)),
        }
    }
    /// The user stopped: what was said goes to the chat.
    fn turn(&mut self, now: f64) {
        self.silence = None;
        let text = std::mem::take(&mut self.said).text().trim().to_owned();
        self.line = Uuid::new_v4();
        // The recogniser starts again, or it would bring these words once more.
        self.close();
        self.quiet = now;
        if text.is_empty() {
            return;
        }
        if stops(&text) {
            if self.asked || self.reading.is_some() {
                self.interrupt();
            }
            return;
        }
        if self.asked || self.reading.is_some() {
            // One stray word does not throw away the answer on its way.
            if count(&text) < 2 {
                return;
            }
            self.interrupt();
        }
        (self.asked, self.taken) = (true, String::new());
        self.out.push(Event::Turn { text });
    }
    fn interrupt(&mut self) {
        self.mouth.stop();
        self.queue.clear();
        self.reading = None;
        self.asked = false;
        self.out.push(Event::Interrupted);
        self.shift(Phase::Listening);
    }
    pub fn sense(&mut self, generation: u32, sense: Sense, now: f64) {
        if generation != self.generation || !self.listening || self.phase == Phase::Off {
            return;
        }
        match sense {
            Sense::Text { text, last } => {
                self.failures = 0;
                let text = fix(&text);
                if text.trim().is_empty() {
                    return;
                }
                // His own voice through the headphones, or a cough, do not stop him.
                if let Some((his, ..)) = &self.reading {
                    if (count(&text) < 2 && !stops(&text)) || echo(&text, his) {
                        return;
                    }
                    self.interrupt();
                }
                self.said.hear(&text);
                self.out.push(Event::Caption { id: self.line, mine: true, text: self.said.text(), partial: true });
                self.silence = Some(now + if last { 0.05 } else { SILENCE });
                self.quiet = now;
                if last {
                    self.said.settle();
                }
            }
            Sense::Failed(_) => {
                self.close();
                if !self.said.text().is_empty() {
                    self.silence = Some(now);
                    return;
                }
                // Silence also ends a listening: only breaking at once, again and again, means it will not work.
                self.failures = if now - self.opened < 2.0 { self.failures + 1 } else { 0 };
                if self.failures >= 3 {
                    self.end(t!("No puedo escucharte. Revisa el idioma y el micrófono."));
                } else {
                    self.deaf = now + 0.4;
                }
            }
        }
    }
    /// The answer so far, each time it grows, and `done` with the last of it.
    pub fn answer(&mut self, text: &str, done: bool, now: f64) {
        if !self.asked || self.phase == Phase::Off {
            return;
        }
        if !text.starts_with(&self.taken) {
            // Another block of the same turn, or the last one alone, which was already read.
            if self.taken.contains(text.trim()) {
                self.asked = !done;
                return;
            }
            self.taken.clear();
        }
        let rest = &text[self.taken.len()..];
        let end = if done { rest.len() } else { complete(rest) };
        if end > 0 {
            let spoken = aloud(&rest[..end]);
            self.taken.push_str(&rest[..end]);
            self.queue.extend((!spoken.is_empty()).then_some(spoken));
        }
        if done {
            (self.asked, self.quiet) = (false, now);
        }
        self.tick(now, self.muted);
    }
    /// Something of the app to say, such as that a button waits for the user.
    pub fn announce(&mut self, text: &str, now: f64) {
        self.queue.push_back(text.into());
        self.tick(now, self.muted);
    }
}

/// Chinese is written without spaces, so each of its characters counts as a word.
fn count(text: &str) -> usize {
    text.split_whitespace().map(|word| word.chars().filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c)).count().max(1)).sum()
}
/// Only words to make him stop, which are not a new request.
fn stops(text: &str) -> bool {
    let words: Vec<String> = text.to_lowercase().split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(str::to_owned).collect();
    words.iter().any(|w| w != "ya") && words.iter().all(|w| ["para", "basta", "cancela", "silencio", "cállate", "ya"].contains(&w.as_str()))
}
/// What the recogniser heard is only a piece of what is sounding.
fn echo(heard: &str, his: &str) -> bool {
    let plain = |text: &str| text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    plain(his).contains(&plain(heard))
}
/// Up to where the text has whole sentences.
fn complete(text: &str) -> usize {
    let mut end = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        // Chinese ends its sentences without a space after.
        let closes = matches!(c, '\n' | '。' | '！' | '？' | '；') || (matches!(c, '.' | '!' | '?' | '…' | ':' | ';') && chars.peek().is_some_and(|(_, next)| next.is_whitespace()));
        if closes {
            end = at + c.len_utf8();
        }
    }
    // Never inside a block of code, which is not read.
    if text[..end].matches("```").count() % 2 == 1 { text[..end].rfind("```").unwrap_or(0) } else { end }
}
/// Markdown as it is said: no code blocks, symbols or addresses.
pub(crate) fn aloud(text: &str) -> String {
    let mut plain = String::new();
    for (i, part) in text.split("```").enumerate() {
        if i % 2 == 1 {
            continue;
        }
        for word in part.split_whitespace() {
            // A link says its words; a bare address is not read.
            let word = word.split_once("](").map_or(word, |(label, _)| label);
            if word.contains("://") || word.chars().all(|c| "-#>|*_=".contains(c)) {
                continue;
            }
            if !plain.is_empty() {
                plain.push(' ');
            }
            plain.extend(word.chars().filter(|c| !"*`#[]|>".contains(*c)));
        }
    }
    plain
}
