//! Dictation, «Hey Bro» and reading aloud. They share the microphone and the word, so one thread minds the three.
use crate::clock::now;
use crate::dictation::{Dictation, wake_phrase};
use crate::ear::{Ear, Mouth, Sense, Want, What};
use crate::meter::Meter;
use crate::microphone::Choice;
use crate::vocabulary::{boosted, fix};
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// What the voice tells the app, always from its own thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// «Hey Bro» is on or off, and what to show under it.
    Status { on: bool, text: String },
    /// The dictation so far. Nothing when it is over.
    Dictation(Option<String>),
    /// The dictation ended as the user asked, with all its words.
    Dictated(String),
    /// It could not go on: this is what was understood.
    Lost(String),
    /// What was said after «Hey Bro».
    Command(String),
    /// It is reading aloud, and the name that `say` gave to it.
    Reading { on: bool, id: Option<String> },
}

enum Word {
    Toggle,
    Dictate(Vec<String>),
    Finish,
    Stop(String),
    Say(String, Option<String>),
    StopReading,
    Prompt,
    Silence(bool),
    Wake(bool),
    Microphone(Choice),
    Language,
    Allowed(u32, Result<(), String>),
    Sense(u32, Sense),
    Quit,
}

pub struct Voice {
    say: Sender<Word>,
    meter: Arc<Meter>,
}

impl Voice {
    /// `on_event` is called from the thread of the voice. Nothing listens until it is asked to.
    pub fn start(on_event: impl FnMut(Heard) + Send + 'static) -> Self {
        Self::with(system, on_event)
    }
    /// The same with other ears and another mouth, which are made on the thread that uses them.
    pub fn with(make: impl FnOnce() -> (Box<dyn Ear>, Box<dyn Mouth>) + Send + 'static, on_event: impl FnMut(Heard) + Send + 'static) -> Self {
        let (say, words) = channel();
        let meter = Arc::new(Meter::default());
        let (back, own) = (say.clone(), meter.clone());
        let run = move || {
            let (ear, mouth) = make();
            let mut mind = Mind::new(ear, mouth, own, back, Box::new(on_event));
            loop {
                let word = match mind.next() {
                    Some(at) => match words.recv_timeout(Duration::from_secs_f64((at - now()).max(0.0))) {
                        Ok(word) => Some(word),
                        Err(RecvTimeoutError::Timeout) => None,
                        Err(RecvTimeoutError::Disconnected) => return,
                    },
                    None => match words.recv() {
                        Ok(word) => Some(word),
                        Err(_) => return,
                    },
                };
                match word {
                    Some(Word::Quit) => return mind.quit(),
                    Some(word) => mind.take(word, now()),
                    None => {}
                }
                mind.tick(now());
            }
        };
        std::thread::Builder::new().name("bruh-voice".into()).spawn(run).expect("thread");
        Self { say, meter }
    }
    fn word(&self, word: Word) {
        let _ = self.say.send(word);
    }
    /// Turns «Hey Bro» on and off.
    pub fn toggle(&self) {
        self.word(Word::Toggle);
    }
    /// Writes what it hears and waits. It replaces «Hey Bro» until it ends.
    pub fn dictate(&self) {
        self.dictate_with(Vec::new());
    }
    /// The same, with names that may be said besides the usual ones. They are forgotten when the dictation ends.
    pub fn dictate_with(&self, words: Vec<String>) {
        self.word(Word::Dictate(words));
    }
    /// Waits a moment for the last words, and then [`Heard::Dictated`] brings all of them.
    pub fn end_dictation(&self) {
        self.word(Word::Finish);
    }
    /// Turns everything off. `reason` is shown to the user.
    pub fn stop(&self, reason: impl Into<String>) {
        self.word(Word::Stop(reason.into()));
    }
    /// Reads aloud, instead of what it was reading. `id` comes back in [`Heard::Reading`].
    pub fn say(&self, text: impl Into<String>, id: Option<String>) {
        self.word(Word::Say(text.into(), id));
    }
    pub fn stop_reading(&self) {
        self.word(Word::StopReading);
    }
    /// Says «Te escucho.» and takes what comes next as an order, without «Hey Bro».
    pub fn prompt_for_command(&self) {
        self.word(Word::Prompt);
    }
    /// A live conversation has the microphone and the word. When it ends, «Hey Bro» comes back if it was on.
    pub fn silence(&self, on: bool) {
        self.word(Word::Silence(on));
    }
    /// Without it, everything that is said is an order.
    pub fn need_wake(&self, on: bool) {
        self.word(Word::Wake(on));
    }
    pub fn use_microphone(&self, choice: Choice) {
        self.word(Word::Microphone(choice));
    }
    /// The language of the app changed: what is listening starts again in the new one.
    pub fn follow_language(&self) {
        self.word(Word::Language);
    }
    /// How loud the dictation is, for the wave.
    pub fn meter(&self) -> &Arc<Meter> {
        &self.meter
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.word(Word::Quit);
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn system() -> (Box<dyn Ear>, Box<dyn Mouth>) {
    (Box::new(crate::mac::speech::Recogniser::default()), Box::new(crate::mac::speech::Synthesizer::default()))
}
#[cfg(windows)]
pub(crate) fn system() -> (Box<dyn Ear>, Box<dyn Mouth>) {
    (Box::new(crate::win::Recogniser::default()), Box::new(crate::win::Synthesizer::default()))
}
#[cfg(not(any(target_os = "macos", windows)))]
pub(crate) fn system() -> (Box<dyn Ear>, Box<dyn Mouth>) {
    struct Nobody;
    impl Ear for Nobody {
        fn allow(&mut self, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
            done(Err(t!("Este sistema no trae reconocimiento de voz.").into()));
        }
        fn open(&mut self, _: Want, _: crate::ear::Hear) -> Result<(), String> {
            Err(t!("Este sistema no trae reconocimiento de voz.").into())
        }
        fn finish(&mut self) {}
        fn close(&mut self) {}
    }
    impl Mouth for Nobody {
        fn say(&mut self, _: &str) -> Result<(), String> {
            Err(t!("Este sistema no trae voces.").into())
        }
        fn stop(&mut self) {}
        fn speaking(&mut self) -> bool {
            false
        }
    }
    (Box::new(Nobody), Box::new(Nobody))
}

/// How often it looks whether the voice has finished reading.
const LOOK: f64 = 0.08;
/// What it waits for an order after waking.
const ORDER: f64 = 8.0;

struct Mind {
    ear: Box<dyn Ear>,
    mouth: Box<dyn Mouth>,
    meter: Arc<Meter>,
    say: Sender<Word>,
    tell: Box<dyn FnMut(Heard)>,
    enabled: bool,
    silenced: bool,
    wake: bool,
    microphone: Choice,
    /// Counts what was opened, so that words of the previous one are ignored.
    generation: u32,
    asked: u32,
    listening: bool,
    started: f64,
    failures: u32,
    next_command: bool,
    /// It woke by itself and waits for the order until then.
    woken: Option<f64>,
    dictation: Option<Dictation>,
    /// The names of this dictation, kept for every time it starts listening again.
    hints: Vec<String>,
    /// «Hey Bro» was on before the dictation, or before the live conversation.
    resumes: bool,
    resumes_after_call: bool,
    /// The user ended the dictation and waits for the last words until then.
    closing: Option<f64>,
    /// When the phrase is over, and what was said in it.
    silence: Option<(f64, Option<String>)>,
    again: Option<f64>,
    reading: Option<Option<String>>,
    look: f64,
}

impl Mind {
    fn new(ear: Box<dyn Ear>, mouth: Box<dyn Mouth>, meter: Arc<Meter>, say: Sender<Word>, tell: Box<dyn FnMut(Heard)>) -> Self {
        Self {
            ear,
            mouth,
            meter,
            say,
            tell,
            enabled: false,
            silenced: false,
            wake: true,
            microphone: Choice::Auto,
            generation: 0,
            asked: 0,
            listening: false,
            started: 0.0,
            failures: 0,
            next_command: false,
            woken: None,
            dictation: None,
            hints: Vec::new(),
            resumes: false,
            resumes_after_call: false,
            closing: None,
            silence: None,
            again: None,
            reading: None,
            look: 0.0,
        }
    }
    /// When something has to happen by itself.
    fn next(&self) -> Option<f64> {
        let look = self.reading.is_some().then_some(self.look);
        [self.closing, self.again, self.woken, self.silence.as_ref().map(|s| s.0), look].into_iter().flatten().reduce(f64::min)
    }
    fn update(&mut self, text: &str) {
        (self.tell)(Heard::Status { on: self.enabled, text: text.into() });
    }
    fn show(&mut self) {
        let text = self.dictation.as_ref().map(Dictation::text);
        (self.tell)(Heard::Dictation(text));
    }

    fn take(&mut self, word: Word, now: f64) {
        match word {
            Word::Toggle if self.silenced => {}
            Word::Toggle if self.enabled => self.stop(""),
            Word::Toggle => {
                self.enabled = true;
                self.authorize();
            }
            Word::Dictate(words) => self.dictate(words),
            Word::Finish => self.finish(now),
            Word::Stop(reason) => self.stop(&reason),
            Word::Say(text, id) => self.read(&text, id),
            Word::StopReading => {
                self.mouth.stop();
                self.quiet(now);
            }
            Word::Prompt => {
                self.next_command = true;
                self.read(t!("Te escucho."), None);
            }
            Word::Silence(true) if !self.silenced => {
                self.mouth.stop();
                self.resumes_after_call = self.enabled && self.dictation.is_none() || self.dictation.is_some() && self.resumes;
                self.stop("");
                self.silenced = true;
            }
            Word::Silence(false) if self.silenced => {
                self.silenced = false;
                if std::mem::take(&mut self.resumes_after_call) {
                    self.take(Word::Toggle, now);
                }
            }
            Word::Silence(_) => {}
            Word::Wake(on) => self.wake = on,
            Word::Microphone(choice) => self.microphone = choice,
            Word::Language if self.listening => {
                if let Some(said) = &mut self.dictation {
                    said.settle();
                }
                self.listen(now);
            }
            Word::Language => {}
            Word::Allowed(asked, how) if asked == self.asked && self.enabled => match how {
                Ok(()) => {
                    self.failures = 0;
                    self.listen(now);
                }
                Err(why) => self.stop(&why),
            },
            Word::Allowed(..) => {}
            Word::Sense(generation, sense) if generation == self.generation => self.sense(sense, now),
            Word::Sense(..) | Word::Quit => {}
        }
    }
    fn tick(&mut self, now: f64) {
        if self.reading.is_some() && now >= self.look {
            self.look = now + LOOK;
            if !self.mouth.speaking() {
                self.quiet(now);
            }
        }
        if self.closing.is_some_and(|at| now >= at) {
            self.close_dictation(now);
        }
        if self.silence.as_ref().is_some_and(|s| now >= s.0) {
            let text = self.silence.take().and_then(|s| s.1);
            match text {
                Some(text) if !text.is_empty() => {
                    self.reset();
                    self.next_command = false;
                    (self.tell)(Heard::Command(text));
                }
                // It was woken by an ear that understands nothing else: now it listens to the rest.
                Some(_) if self.wake && !self.next_command && self.ear.only_wakes() => (self.next_command, self.woken) = (true, Some(now + ORDER)),
                _ => {}
            }
            if self.enabled {
                self.listen(now);
            }
        }
        if self.woken.is_some_and(|at| now >= at) {
            // Nobody said anything after «Hey Bro».
            (self.woken, self.next_command) = (None, false);
            self.listen(now);
        }
        if self.again.is_some_and(|at| now >= at) {
            self.again = None;
            if self.closing.is_none() {
                self.listen(now);
            }
        }
    }
    fn quit(&mut self) {
        self.mouth.stop();
        self.reset();
    }

    fn dictate(&mut self, words: Vec<String>) {
        if self.silenced || self.dictation.is_some() {
            return;
        }
        self.hints = words;
        self.mouth.stop();
        self.resumes = self.enabled;
        self.enabled = true;
        (self.next_command, self.woken) = (false, None);
        self.reset();
        self.meter.clear();
        self.dictation = Some(Dictation::default());
        self.show();
        self.authorize();
    }
    fn finish(&mut self, now: f64) {
        if self.dictation.is_none() || self.closing.is_some() {
            return;
        }
        if !self.listening {
            return self.close_dictation(now);
        }
        self.closing = Some(now + 0.9);
        self.ear.finish();
    }
    fn close_dictation(&mut self, now: f64) {
        let text = self.dictation.take().map(|said| said.text()).unwrap_or_default();
        self.hints.clear();
        self.closing = None;
        if self.resumes {
            self.listen(now)
        } else {
            self.stop("")
        }
        self.show();
        (self.tell)(Heard::Dictated(text));
    }
    fn authorize(&mut self) {
        self.update(t!("Solicitando permiso…"));
        self.asked += 1;
        let (asked, say) = (self.asked, self.say.clone());
        self.ear.allow(Box::new(move |how| drop(say.send(Word::Allowed(asked, how)))));
    }
    fn reset(&mut self) {
        self.generation += 1;
        (self.silence, self.again) = (None, None);
        self.listening = false;
        self.ear.close();
    }
    fn stop(&mut self, reason: &str) {
        (self.next_command, self.enabled, self.woken) = (false, false, None);
        self.hints.clear();
        self.reset();
        self.update(reason);
        let Some(said) = self.dictation.take() else { return };
        // It could not go on: keep what was understood.
        let (text, asked) = (said.text(), self.closing.take().is_some());
        self.show();
        (self.tell)(if asked { Heard::Dictated(text) } else { Heard::Lost(text) });
    }

    fn read(&mut self, text: &str, id: Option<String>) {
        if self.silenced {
            return;
        }
        if self.enabled {
            self.reset();
            self.update(t!("Hablando…"));
        }
        self.mouth.stop();
        if let Err(why) = self.mouth.say(text) {
            self.reading = Some(id);
            self.update(&why);
            return self.quiet(now());
        }
        // The voice takes a moment to begin.
        (self.reading, self.look) = (Some(id.clone()), now() + 0.4);
        (self.tell)(Heard::Reading { on: true, id });
    }
    /// It finished reading, or was stopped.
    fn quiet(&mut self, now: f64) {
        if let Some(id) = self.reading.take() {
            (self.tell)(Heard::Reading { on: false, id });
            if self.enabled {
                self.listen(now);
            }
        }
    }

    fn listen(&mut self, now: f64) {
        self.reset();
        if !self.enabled || self.reading.is_some() {
            return;
        }
        let (generation, say) = (self.generation, self.say.clone());
        let dictating = self.dictation.is_some();
        let what = if dictating {
            What::Dictation
        } else if self.wake && !self.next_command {
            What::Wake
        } else {
            What::Order
        };
        let want = Want { words: boosted(&self.hints), what, meter: dictating.then(|| self.meter.clone()), microphone: self.microphone };
        if let Err(why) = self.ear.open(want, Arc::new(move |sense| drop(say.send(Word::Sense(generation, sense))))) {
            return self.stop(&why);
        }
        self.listening = true;
        self.started = now;
        self.update(match what {
            What::Dictation => t!("Te escucho…"),
            What::Wake => t!("Di «Hey Bro» + tu pedido"),
            What::Order => t!("Escuchando…"),
        });
    }
    /// It broke. Three times in a row right after beginning is that it will not work.
    fn failed(&mut self, now: f64) -> bool {
        self.failures = if now - self.started < 2.0 { self.failures + 1 } else { 0 };
        if self.failures >= 3 {
            self.stop(t!("No puedo escucharte. Revisa el idioma y el micrófono."));
        }
        self.failures >= 3
    }
    fn sense(&mut self, sense: Sense, now: f64) {
        if let Some(said) = &mut self.dictation {
            let (over, broke) = match &sense {
                Sense::Text { text, last } => {
                    self.failures = 0;
                    said.hear(&fix(text));
                    (*last, false)
                }
                Sense::Failed(_) => (true, true),
            };
            if over {
                said.settle();
            }
            if !broke && self.closing.is_none() {
                self.show();
            }
            if !over {
                return;
            }
            if self.closing.is_some() {
                return self.close_dictation(now);
            }
            if broke && self.failed(now) {
                return;
            }
            self.again = Some(now + if broke { 0.4 } else { 0.0 });
            return;
        }
        match sense {
            Sense::Text { text, last } => {
                (self.failures, self.woken) = (0, None);
                let text = fix(&text);
                let order = if self.wake && !self.next_command { wake_phrase(&text).map(str::to_owned) } else { Some(text) };
                if let Some(order) = &order {
                    self.update(if order.is_empty() { t!("Te escucho…") } else { t!("Dictando…") });
                }
                self.silence = Some((now + if last { 0.05 } else { 1.25 }, order));
            }
            // The phrase that was understood is still waiting for its silence.
            Sense::Failed(_) if self.silence.is_some() => {}
            Sense::Failed(_) => {
                if !self.failed(now) {
                    self.again = Some(now + 0.8);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ear::Hear;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::mpsc::Receiver;

    #[derive(Default)]
    struct Stage {
        hear: Option<Hear>,
        opened: Vec<bool>,
        words: Vec<String>,
        finished: u32,
        speaking: bool,
        said: Vec<String>,
        only_wakes: bool,
        refuse: Option<String>,
        told: Vec<Heard>,
    }
    struct Fake(Rc<RefCell<Stage>>);
    impl Ear for Fake {
        fn allow(&mut self, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
            done(self.0.borrow().refuse.clone().map_or(Ok(()), Err));
        }
        fn open(&mut self, want: Want, hear: Hear) -> Result<(), String> {
            let mut stage = self.0.borrow_mut();
            stage.opened.push(want.what == What::Wake);
            stage.words = want.words;
            stage.hear = Some(hear);
            Ok(())
        }
        fn finish(&mut self) {
            self.0.borrow_mut().finished += 1;
        }
        fn close(&mut self) {
            self.0.borrow_mut().hear = None;
        }
        fn only_wakes(&self) -> bool {
            self.0.borrow().only_wakes
        }
    }
    impl Mouth for Fake {
        fn say(&mut self, text: &str) -> Result<(), String> {
            let mut stage = self.0.borrow_mut();
            stage.said.push(text.into());
            stage.speaking = true;
            Ok(())
        }
        fn stop(&mut self) {
            self.0.borrow_mut().speaking = false;
        }
        fn speaking(&mut self) -> bool {
            self.0.borrow().speaking
        }
    }
    struct Scene {
        mind: Mind,
        words: Receiver<Word>,
        stage: Rc<RefCell<Stage>>,
        now: f64,
    }
    impl Scene {
        fn new() -> Self {
            let (stage, (say, words)) = (Rc::new(RefCell::new(Stage::default())), channel());
            let told = stage.clone();
            let (ear, mouth) = (Box::new(Fake(stage.clone())), Box::new(Fake(stage.clone())));
            let mind = Mind::new(ear, mouth, Arc::default(), say, Box::new(move |heard| told.borrow_mut().told.push(heard)));
            Self { mind, words, stage, now: now() }
        }
        fn settle(&mut self) {
            while let Ok(word) = self.words.try_recv() {
                self.mind.take(word, self.now);
            }
            self.mind.tick(self.now);
        }
        fn word(&mut self, word: Word) {
            self.mind.take(word, self.now);
            self.settle();
        }
        fn hear(&mut self, sense: Sense) {
            let hear = self.stage.borrow().hear.clone().expect("listening");
            hear(sense);
            self.settle();
        }
        fn text(&mut self, text: &str, last: bool) {
            self.hear(Sense::Text { text: text.into(), last });
        }
        fn wait(&mut self, seconds: f64) {
            self.now += seconds;
            self.settle();
        }
        fn told(&self) -> Vec<Heard> {
            std::mem::take(&mut self.stage.borrow_mut().told)
        }
        fn opened(&self) -> usize {
            self.stage.borrow().opened.len()
        }
        /// The names the ear was last opened with.
        fn words(&self) -> Vec<String> {
            self.stage.borrow().words.clone()
        }
    }
    fn status(on: bool, text: &str) -> Heard {
        Heard::Status { on, text: text.into() }
    }

    #[test]
    fn hey_bro_gives_an_order_after_a_silence() {
        let mut scene = Scene::new();
        scene.word(Word::Toggle);
        assert_eq!(scene.told(), [status(true, "Solicitando permiso…"), status(true, "Di «Hey Bro» + tu pedido")]);
        scene.text("qué bonito día", false);
        scene.wait(1.3);
        assert!(scene.told().iter().all(|h| !matches!(h, Heard::Command(_))) && scene.opened() == 2);
        scene.text("hey bro abre", false);
        scene.wait(1.0);
        scene.text("hey bro abre cloud", false);
        scene.wait(1.0);
        assert!(!scene.told().iter().any(|h| matches!(h, Heard::Command(_))), "it was still talking");
        scene.wait(0.3);
        assert!(scene.told().contains(&Heard::Command("abre Claude".into())) && scene.opened() == 3);
        scene.word(Word::Toggle);
        assert!(scene.stage.borrow().hear.is_none() && scene.told() == [status(false, "")]);
    }
    #[test]
    fn dictation_waits_for_the_last_words_and_gives_back_the_microphone() {
        let mut scene = Scene::new();
        scene.word(Word::Toggle);
        scene.word(Word::Dictate(Vec::new()));
        scene.text("revisa el", false);
        scene.text("revisa el reproductor", true);
        // The recogniser ended by itself: it starts again and keeps what there was.
        assert!(scene.opened() == 3);
        scene.text("y dime", false);
        assert!(scene.told().contains(&Heard::Dictation(Some("revisa el reproductor y dime".into()))));
        scene.word(Word::Finish);
        scene.word(Word::Finish);
        assert_eq!(scene.stage.borrow().finished, 1);
        scene.wait(0.3);
        scene.text("y dime algo", true);
        let told = scene.told();
        assert!(told.ends_with(&[Heard::Dictation(None), Heard::Dictated("revisa el reproductor y dime algo".into())]), "{told:?}");
        assert!(scene.mind.enabled && scene.stage.borrow().opened.last() == Some(&true), "«Hey Bro» is back");
        // Without last words it does not wait forever.
        scene.word(Word::Toggle);
        scene.word(Word::Dictate(Vec::new()));
        scene.word(Word::Finish);
        scene.wait(1.0);
        assert!(scene.told().contains(&Heard::Dictated(String::new())) && !scene.mind.enabled);
    }
    #[test]
    fn the_names_of_a_dictation_last_as_long_as_it_does() {
        let (usual, mine) = (boosted(&[]), vec!["Zafiro".to_owned(), "claude".to_owned()]);
        let extended = boosted(&mine);
        assert!(extended.len() == usual.len() + 1 && extended.starts_with(&usual) && extended.ends_with(&mine[..1]));
        let mut scene = Scene::new();
        scene.word(Word::Toggle);
        assert_eq!(scene.words(), usual);
        scene.word(Word::Dictate(mine.clone()));
        assert_eq!(scene.words(), extended);
        // After a pause, a failure, another language or reading aloud it listens again with them.
        scene.text("abre zafiro", true);
        assert_eq!((scene.opened(), scene.words()), (3, extended.clone()));
        scene.hear(Sense::Failed("x".into()));
        scene.wait(0.5);
        assert_eq!((scene.opened(), scene.words()), (4, extended.clone()));
        scene.word(Word::Language);
        assert_eq!((scene.opened(), scene.words()), (5, extended.clone()));
        scene.word(Word::Say("Listo.".into(), None));
        scene.word(Word::StopReading);
        assert_eq!((scene.opened(), scene.words()), (6, extended.clone()));
        // Asking again in the middle changes nothing.
        scene.word(Word::Dictate(vec!["Otro".into()]));
        scene.word(Word::Language);
        assert_eq!(scene.words(), extended);
        // «Hey Bro» comes back without them, and so does the order after it.
        scene.word(Word::Finish);
        scene.wait(1.0);
        assert!(scene.stage.borrow().opened.last() == Some(&true) && scene.words() == usual);
        scene.word(Word::Prompt);
        scene.word(Word::StopReading);
        assert!(scene.stage.borrow().opened.last() == Some(&false) && scene.words() == usual);
        scene.word(Word::Dictate(Vec::new()));
        assert_eq!(scene.words(), usual);
    }
    #[test]
    fn a_cancelled_dictation_forgets_its_names() {
        let mine = vec!["Zafiro".to_owned()];
        let cancels: [fn() -> Word; 3] = [|| Word::Stop(String::new()), || Word::Toggle, || Word::Silence(true)];
        for cancel in cancels {
            let mut scene = Scene::new();
            scene.word(Word::Dictate(mine.clone()));
            assert_eq!(scene.words(), boosted(&mine));
            scene.word(cancel());
            assert!(scene.mind.hints.is_empty() && scene.stage.borrow().hear.is_none());
            scene.word(Word::Silence(false));
            scene.word(Word::Toggle);
            assert_eq!(scene.words(), boosted(&[]));
        }
        // A permission that is refused ends it too.
        let mut scene = Scene::new();
        scene.stage.borrow_mut().refuse = Some("No.".into());
        scene.word(Word::Dictate(mine));
        assert!(scene.mind.hints.is_empty());
    }
    #[test]
    fn it_gives_up_after_three_failures_and_keeps_the_words() {
        let mut scene = Scene::new();
        scene.word(Word::Dictate(Vec::new()));
        scene.text("algo importante", false);
        for _ in 0..3 {
            scene.hear(Sense::Failed("x".into()));
            scene.wait(0.5);
        }
        let told = scene.told();
        assert!(
            told.contains(&status(false, "No puedo escucharte. Revisa el idioma y el micrófono."))
                && told.last() == Some(&Heard::Lost("algo importante".into())),
            "{told:?}"
        );
        scene.stage.borrow_mut().refuse = Some("Autoriza el micrófono.".into());
        scene.word(Word::Toggle);
        assert_eq!(scene.told().last(), Some(&status(false, "Autoriza el micrófono.")));
    }
    #[test]
    fn it_does_not_listen_to_itself() {
        let mut scene = Scene::new();
        scene.word(Word::Toggle);
        scene.word(Word::Say("Listo.".into(), Some("a".into())));
        assert!(scene.stage.borrow().hear.is_none());
        scene.wait(1.0);
        assert!(scene.stage.borrow().hear.is_none());
        scene.stage.borrow_mut().speaking = false;
        scene.wait(0.1);
        assert!(scene.stage.borrow().hear.is_some() && scene.told().contains(&Heard::Reading { on: false, id: Some("a".into()) }));
        // «Te escucho.» and the next phrase is an order.
        scene.word(Word::Prompt);
        scene.word(Word::StopReading);
        assert_eq!(scene.stage.borrow().opened.last(), Some(&false));
        scene.text("pausa la música", true);
        scene.wait(0.1);
        assert!(scene.told().contains(&Heard::Command("pausa la música".into())) && scene.stage.borrow().opened.last() == Some(&true));
    }
    #[test]
    fn a_call_takes_the_word() {
        let mut scene = Scene::new();
        scene.word(Word::Toggle);
        scene.word(Word::Silence(true));
        scene.word(Word::Toggle);
        scene.word(Word::Dictate(Vec::new()));
        scene.word(Word::Say("nada".into(), None));
        assert!(scene.stage.borrow().hear.is_none() && scene.stage.borrow().said.is_empty());
        scene.word(Word::Silence(false));
        assert!(scene.stage.borrow().hear.is_some() && scene.mind.enabled);
    }
    /// The recogniser of Windows only wakes on the computer itself, and then listens to the order.
    #[test]
    fn an_ear_that_only_wakes_listens_to_the_rest() {
        let mut scene = Scene::new();
        scene.stage.borrow_mut().only_wakes = true;
        scene.word(Word::Toggle);
        scene.text("hey bro", true);
        scene.wait(0.1);
        assert_eq!(scene.stage.borrow().opened, [true, false]);
        // Nobody says anything: it goes back to sleep.
        scene.wait(9.0);
        assert_eq!(scene.stage.borrow().opened, [true, false, true]);
        scene.text("hey bro", true);
        scene.wait(0.1);
        scene.text("abre notas", true);
        scene.wait(0.1);
        assert!(scene.told().contains(&Heard::Command("abre notas".into())) && scene.stage.borrow().opened.last() == Some(&true));
    }
}
