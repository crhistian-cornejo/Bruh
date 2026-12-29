//! The short sounds of the interface and the timbre of each agent. They are recordings made for Bruh with ElevenLabs (`sounds/`),
//! trimmed to where they start and end. The other styles (`sounds/ruido/`) are the packs of ruido, by Ana, recorded from their recipes. Here all of them go through the same tone and are levelled by how loud they are heard: none
//! stands out from the others, and none is sharp.
use std::{collections::HashMap, sync::{Arc, Mutex, mpsc}, time::Duration};

use crate::{prefs::Prefs, words::{any, clock}};

/// What an agent sounds like when it ends. The name is what is kept with the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Timbre { Drop, Kalimba, Crystal, Wood, Harp, Robot, Bird, Piano, Bubble, String }
impl Timbre {
    pub const ALL: [Self; 10] = [Self::Drop, Self::Kalimba, Self::Crystal, Self::Wood, Self::Harp, Self::Robot, Self::Bird, Self::Piano, Self::Bubble, Self::String];
    pub fn key(self) -> &'static str { ["gota", "kalimba", "cristal", "madera", "arpa", "robot", "pajaro", "piano", "burbuja", "cuerda"][self as usize] }
    pub fn name(self) -> &'static str { [t!("Gota"), t!("Kalimba"), t!("Cristal"), t!("Madera"), t!("Arpa"), t!("Robot"), t!("Pájaro"), t!("Piano"), t!("Burbuja"), t!("Cuerda")][self as usize] }
    /// The one the user chose, or one of its own by the colour of its face, so that two agents are told apart from the start.
    pub fn of(chosen: &str, tone: usize) -> Self { Self::ALL.into_iter().find(|t| t.key() == chosen).unwrap_or(Self::ALL[tone % Self::ALL.len()]) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Chime { Send, Queue, Receive, Agent(Timbre), Ask, Fail, Stop, Open, Close, Page, Pick, On, Off, Listen, Heard, Timer, Tap, Notice, Team, Part, Hide, Show, Ran, Erase, Call, Hang, Copy, React, Link, Allow, Deny, Attach, Fork, Undo, Archive, Restore, Pin, Unpin, Made, Search, Unfold, Fold, Key(Board, u8) }
use Chime::*;

/// What typing sounds like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Board { Laptop, Mechanical }
impl Board {
    pub fn key(self) -> &'static str { match self { Board::Laptop => "mac", Board::Mechanical => "mecanico" } }
    pub fn of(kept: &str) -> Option<Self> { [Board::Laptop, Board::Mechanical].into_iter().find(|b| b.key() == kept) }
}
/// The family the sounds of the interface come from. `Mix` takes from all the others the one that suits each moment. The agents and the keyboard have their own, chosen apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Style { #[default] Mix, Bruh, Paper, Felt, Brass, Drop, Retro }
impl Style {
    pub const ALL: [Self; 7] = [Self::Mix, Self::Bruh, Self::Paper, Self::Felt, Self::Brass, Self::Drop, Self::Retro];
    pub fn key(self) -> &'static str { ["mezcla", "bruh", "papel", "fieltro", "laton", "gota", "retro"][self as usize] }
    pub fn name(self) -> &'static str { [t!("Mezcla"), "Bruh", t!("Papel"), t!("Fieltro"), t!("Latón"), t!("Gota"), t!("Retro")][self as usize] }
    pub fn of(kept: &str) -> Self { Self::ALL.into_iter().find(|s| s.key() == kept).unwrap_or_default() }
}
/// The wide keys, after the letters.
const SPACE: u8 = 0;
const RETURN: u8 = 1;
const DELETE: u8 = 2;

/// Samples per second of the recordings.
pub const RATE: f64 = 44_100.0;

macro_rules! takes { ($($file:literal),+) => { &[$(include_bytes!(concat!("../sounds/", $file, ".wav"))),+] } }

/// The recording of a cue in one of the styles of ruido (`sounds/ruido/`): each has all of them, so that no two families are mixed.
macro_rules! styled { ($folder:literal, $cue:expr) => { styled!($folder, $cue, Send "envia", Queue "encola", Receive "recibe", Ask "pide", Fail "falla", Stop "para", Open "abre",
    Close "cierra", Page "pagina", Pick "elige", On "enciende", Off "apaga", Listen "escucha", Heard "oido", Timer "reloj", Tap "toca", Notice "aviso", Team "equipo", Part "parte",
    Hide "oculta", Show "asoma", Ran "comando", Erase "borra", Call "llama", Hang "cuelga", Copy "copia", React "reacciona", Link "enlace",
    Allow "permite", Deny "niega", Attach "adjunta", Fork "bifurca", Undo "deshace", Archive "archiva", Restore "restaura", Pin "fija", Unpin "suelta", Made "termina", Search "busca",
    Unfold "despliega", Fold "pliega") };
    ($folder:literal, $cue:expr, $($kind:ident $file:literal),+) => { match $cue { $($kind => &include_bytes!(concat!("../sounds/ruido/", $folder, "/", $file, ".wav"))[..],)+ Agent(_) | Key(..) => return None } } }

impl Chime {
    pub fn all() -> impl Iterator<Item = Self> {
        [Send, Queue, Receive, Ask, Fail, Stop, Open, Close, Page, Pick, On, Off, Listen, Heard, Timer, Tap, Notice, Team, Part, Hide, Show, Ran, Erase, Call, Hang, Copy, React, Link, Allow, Deny, Attach, Fork, Undo, Archive, Restore, Pin, Unpin, Made, Search, Unfold, Fold].into_iter().chain(Timbre::ALL.map(Agent))
            .chain([Board::Laptop, Board::Mechanical].into_iter().flat_map(|b| [SPACE, RETURN, DELETE, b'a', b'e', b'n'].map(|k| Key(b, k))))
    }

    fn weight(self) -> u8 { match self { Ask | Fail | Timer => 3, Receive | Agent(_) | Send | Stop | Team | Part | Hide | Show | Ran | Erase | Call | Hang | Copy | React | Link | Allow | Deny | Attach | Fork | Undo | Archive | Restore | Pin | Unpin | Made => 2, _ => 1 } }
    /// How loud each is heard, in dB under full scale. They are all one family at one level: what the hand does all day goes a little
    /// under it, the keys further under, and only what waits for an answer goes a little over.
    fn level(self) -> f64 {
        match self {
            Key(..) => -39.0,
            Pick | Page | Queue | Tap | On | Off | Open | Close | Hide | Show | Erase | Copy | React | Attach | Undo | Archive | Restore | Pin | Unpin | Search | Unfold | Fold => -35.0,
            Ask | Fail | Timer => -30.0,
            _ => -32.0,
        }
    }
    /// The recordings of each, and how much higher or lower it is played.
    fn source(self) -> (&'static [&'static [u8]], f64) {
        match self {
            Send => (takes!("manda-0", "manda-1"), 1.0),
            Queue => (takes!("encola-0", "encola-1"), 1.0),
            Receive => (takes!("receive-0", "receive-1"), 1.0),
            Ask => (takes!("ask-0", "ask-1"), 1.0),
            Fail => (takes!("fail-0", "fail-1"), 1.0),
            Stop => (takes!("golpe-1"), 1.0),
            Open => (takes!("abre-1"), 1.0),
            Close => (takes!("cierra-0", "cierra-1"), 1.0),
            Page => (takes!("toque-0", "toque-1"), 1.0),
            Pick => (takes!("clic-0", "clic-1"), 1.0),
            Tap => (takes!("tap-2", "tap-1"), 1.0),
            On => (takes!("enciende-0", "enciende-1"), 1.0),
            Off => (takes!("apaga-0", "apaga-1"), 1.0),
            Listen => (takes!("listen-0"), 1.0),
            Heard => (takes!("heard-1"), 1.0),
            Notice => (takes!("notice-0", "notice-1"), 1.0),
            Timer => (takes!("timer-0"), 1.0),
            Team => (takes!("team-0", "team-1"), 1.0),
            Part => (takes!("part-0", "part-1"), 1.0),
            Hide => (takes!("guarda-0", "guarda-1"), 1.0),
            Show => (takes!("asoma-0", "asoma-1"), 1.0),
            Ran => (takes!("ran-0", "ran-1"), 1.0),
            Erase => (takes!("borra-0", "borra-1"), 1.0),
            Call => (takes!("llama-0", "llama-1"), 1.0),
            Hang => (takes!("cuelga-0", "cuelga-1"), 1.0),
            Copy => (takes!("copia-0", "copia-1"), 1.0),
            React => (takes!("reacciona-0", "reacciona-1"), 1.0),
            Link => (takes!("enlace-0", "enlace-1"), 1.0),
            // Never recorded for Bruh: they come from the style that suits each (`best`).
            Allow | Deny | Attach | Fork | Undo | Archive | Restore | Pin | Unpin | Made | Search | Unfold | Fold => (&[], 1.0),
            Key(Board::Mechanical, SPACE) => (takes!("mec-ancha-0", "mec-ancha-1"), 1.0),
            Key(Board::Mechanical, RETURN) => (takes!("mec-ancha-1"), 0.9),
            Key(Board::Mechanical, DELETE) => (takes!("mec-1"), 0.86),
            Key(Board::Laptop, SPACE) => (takes!("mac-ancha-0", "mac-ancha-1"), 1.0),
            Key(Board::Laptop, RETURN) => (takes!("mac-ancha-1"), 0.9),
            Key(Board::Laptop, DELETE) => (takes!("mac-1"), 0.86),
            // Each letter has a recording and a pitch of its own, as each key of a real board has: always the same key, never two alike.
            Key(board, letter) => {
                let all: &[&[u8]] = match board {
                    Board::Mechanical => takes!("mec-0", "mec-1", "mec-2", "mec-3", "mec-4", "mec-5", "mec-6", "mec-7"),
                    Board::Laptop => takes!("mac-0", "mac-1", "mac-2", "mac-3", "mac-4", "mac-5", "mac-6"),
                };
                let which = letter as usize * 5 % all.len();
                (&all[which..=which], 0.95 + (letter as usize * 7 % 11) as f64 * 0.01)
            }
            Agent(Timbre::Drop) => (takes!("gota-0"), 1.0),
            Agent(Timbre::Kalimba) => (takes!("kalimba-0"), 1.0),
            Agent(Timbre::Crystal) => (takes!("cristal-0"), 1.0),
            Agent(Timbre::Wood) => (takes!("madera-0"), 1.0),
            Agent(Timbre::Harp) => (takes!("glis-2"), 1.0),
            Agent(Timbre::Robot) => (takes!("droide-0"), 1.0),
            Agent(Timbre::Bird) => (takes!("pajaro-0"), 1.0),
            Agent(Timbre::Piano) => (takes!("teclas-2"), 1.0),
            Agent(Timbre::Bubble) => (takes!("burbuja-1"), 1.0),
            Agent(Timbre::String) => (takes!("cuerda-1"), 1.0),
        }
    }
    /// Where it sounds most like what it is. Paper for what is sent, moved, copied or thrown away; felt for how things end; brass for what calls from
    /// afar; water for what arrives in small; a machine for the terminal; and Bruh's own recordings for the real switches and for Bruh himself.
    fn best(self) -> Style {
        match self {
            Send | Open | Close | Page | Tap | Erase | Copy | Fail | Attach | Undo | Archive | Restore | Unfold | Fold => Style::Paper,
            Receive | Pick | Stop | Allow | Deny => Style::Felt,
            Ask | Timer | Call | Hang | Link | Pin | Unpin | Made => Style::Brass,
            Queue | Notice | Team | Part | Listen | Heard | React | Fork | Search => Style::Drop,
            Ran => Style::Retro,
            On | Off | Hide | Show | Agent(_) | Key(..) => Style::Bruh,
        }
    }
    /// Its recording in a style, if it is not one of Bruh's own.
    fn styled(self, style: Style) -> Option<&'static [u8]> {
        let style = if style == Style::Mix || (style == Style::Bruh && self.source().0.is_empty()) { self.best() } else { style };
        Some(match style {
            Style::Mix | Style::Bruh => return None,
            Style::Paper => styled!("papel", self),
            Style::Felt => styled!("fieltro", self),
            Style::Brass => styled!("laton", self),
            Style::Drop => styled!("gota", self),
            Style::Retro => styled!("retro", self),
        })
    }
    /// One channel at `RATE`. There are three takes of each: no two taps of a finger are the same.
    pub fn samples(self, style: Style, take: usize) -> Vec<f32> {
        let styled = self.styled(style);
        let (file, pitch) = styled.map_or_else(|| { let (files, pitch) = self.source(); (files[take % files.len()], pitch) }, |file| (file, 1.0));
        // A WAV of one channel and 16 bits: 44 bytes of header and the samples.
        let raw: Vec<f64> = file[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f64 / 32768.0).collect();
        let step = pitch * if matches!(self, Key(..)) { [1.0, 1.006, 0.995] } else { [1.0, 1.012, 0.99] }[take % 3];
        let count = ((raw.len() - 1) as f64 / step) as usize;
        let (rise, fall) = ((0.0015 * RATE) as usize, (0.03 * RATE) as usize);
        let mut out: Vec<f64> = (0..count).map(|i| {
            let (at, part) = ((i as f64 * step) as usize, (i as f64 * step).fract());
            (raw[at] + (raw[at + 1] - raw[at]) * part) * (i as f64 / rise as f64).min(1.0) * ((count - 1 - i) as f64 / fall as f64).min(1.0)
        }).collect();
        // A key is all in its first milliseconds: rounded as the rest, it sounds as if behind a door.
        // The styles come already balanced by whoever drew them.
        soften(&mut out, if matches!(self, Key(..)) || styled.is_some() { 13_000.0 } else { 5_000.0 });
        // A click and a note with the same peak are not heard the same: what the ear adds up in a tenth of a second decides.
        let top = out.iter().fold(1e-9, |a: f64, x| a.max(x.abs()));
        let gain = (10f64.powf(self.level() / 20.0) / loudness(&out)).min(PEAK / top);
        let count = out.len();
        // The filters leave a hair of what was cut at both ends.
        out.iter_mut().enumerate().for_each(|(i, x)| *x *= gain * (i as f64 / 22.0).min(1.0) * ((count - 1 - i) as f64 / 220.0).min(1.0));
        out.into_iter().map(|x| x as f32).collect()
    }
}

/// No cue goes over this at full volume, however short it is.
const PEAK: f64 = 0.2;

/// The same tone for all: without the rumble under 70 Hz, and rounder from `above` up, where a small sound turns sharp.
fn soften(out: &mut [f64], above: f64) {
    let (low, high) = ((-std::f64::consts::TAU * 70.0 / RATE).exp(), 1.0 - (-std::f64::consts::TAU * above / RATE).exp());
    let (mut before, mut floor, mut round) = (0.0, 0.0, 0.0);
    for x in out { floor = low * (floor + *x - before); before = *x; round += high * (floor - round); *x = round; }
}
/// How loud it is heard: the loudest tenth of a second, with the two filters of BS.1770 (a head in front, and deaf to the lowest).
fn loudness(samples: &[f64]) -> f64 {
    let pass = |x: &[f64], freq: f64, q: f64, shelf: Option<f64>| -> Vec<f64> {
        let k = (std::f64::consts::PI * freq / RATE).tan();
        let a0 = 1.0 + k / q + k * k;
        let b = match shelf {
            Some(db) => { let (vh, vb) = (10f64.powf(db / 20.0), 10f64.powf(db / 20.0 * 0.499_666_774_155)); [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0] }
            None => [1.0, -2.0, 1.0],
        };
        let a = [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0];
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        x.iter().map(|&x0| { let y = b[0] * x0 + b[1] * x1 + b[2] * x2 - a[0] * y1 - a[1] * y2; (x2, x1, y2, y1) = (x1, x0, y1, y); y }).collect()
    };
    let heard = pass(&pass(samples, 1_681.974, 0.707_175, Some(3.999_843)), 38.135, 0.500_327, None);
    let (window, hop) = ((0.1 * RATE) as usize, (0.01 * RATE) as usize);
    (0..heard.len()).step_by(hop).map(|i| heard[i..(i + window).min(heard.len())].iter().map(|x| x * x).sum::<f64>() / window as f64).fold(1e-12, f64::max).sqrt()
}

/// 16-bit WAV, for whoever wants a file.
pub fn wave(samples: &[f32]) -> Vec<u8> {
    let (bytes, rate) = (samples.len() as u32 * 2, RATE as u32);
    let mut data = b"RIFF".to_vec();
    data.extend((36 + bytes).to_le_bytes());
    data.extend(b"WAVEfmt ");
    data.extend(16u32.to_le_bytes());
    data.extend([1u16, 1].iter().flat_map(|x| x.to_le_bytes()));
    data.extend([rate, rate * 2].iter().flat_map(|x| x.to_le_bytes()));
    data.extend([2u16, 16].iter().flat_map(|x| x.to_le_bytes()));
    data.extend(b"data");
    data.extend(bytes.to_le_bytes());
    data.extend(samples.iter().flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    data
}

/// Whoever makes the sound.
pub trait Speaker: std::marker::Send + Sync { fn play(&self, samples: Arc<Vec<f32>>, level: f32); }

type Rule = Box<dyn Fn() -> bool + std::marker::Send + Sync>;
/// Plays each cue when it is due. `play` returns at once: what was not drawn yet is drawn in another thread.
pub struct Chimes { prefs: Prefs, hushed: Rule, last: Mutex<Option<(Chime, f64)>>, struck: Mutex<(String, f64)>, line: mpsc::Sender<(Chime, Style, f32)> }

impl Chimes {
    /// `hushed` says whether there is a live conversation or an open microphone: nothing may sound over them.
    pub fn new(prefs: Prefs, speaker: Arc<dyn Speaker>, hushed: impl Fn() -> bool + std::marker::Send + Sync + 'static) -> Self {
        let (line, cues) = mpsc::channel::<(Chime, Style, f32)>();
        std::thread::Builder::new().name("bruh.sounds".into()).spawn(move || {
            let mut takes: HashMap<(Chime, Style), Vec<Arc<Vec<f32>>>> = HashMap::new();
            for (cue, style, level) in cues { speaker.play(takes.entry((cue, style)).or_insert_with(|| (0..3).map(|take| Arc::new(cue.samples(style, take))).collect())[any(3)].clone(), level) }
        }).expect("a thread");
        Self { prefs, hushed: Box::new(hushed), last: Mutex::default(), struck: Mutex::default(), line }
    }
    pub fn enabled(&self) -> bool { self.prefs.on("sounds", true) }
    pub fn enable(&self, on: bool) { self.prefs.set("sounds", on) }
    /// The small ones of the hand: buttons, pages, panels. Whoever only wants to know what the chat does turns them off.
    pub fn touches(&self) -> bool { self.prefs.on("soundTouches", true) }
    pub fn touch(&self, on: bool) { self.prefs.set("soundTouches", on) }
    /// From 0 to 1.
    pub fn volume(&self) -> f64 { self.prefs.number("soundLevel", 0.6) }
    pub fn set_volume(&self, level: f64) { self.prefs.set("soundLevel", level.clamp(0.0, 1.0)) }
    pub fn style(&self) -> Style { Style::of(&self.prefs.text("soundStyle")) }
    pub fn set_style(&self, style: Style) { self.prefs.set("soundStyle", style.key()) }
    /// What sounded last.
    pub fn last(&self) -> Option<Chime> { self.last.lock().unwrap().map(|l| l.0) }

    /// The keyboard heard while typing, if any.
    pub fn board(&self) -> Option<Board> { match self.prefs.text("soundKeys").as_str() { "" => Some(Board::Mechanical), kept => Board::of(kept) } }
    pub fn set_board(&self, board: Option<Board>) { self.prefs.set("soundKeys", board.map_or("no", Board::key)) }
    /// A key of the keyboard went down in a field.
    pub fn strike(&self, key: &str) { self.struck_at(key, clock()) }
    fn struck_at(&self, key: &str, now: f64) {
        let mut struck = self.struck.lock().unwrap();
        // A key held down repeats itself: only the finger is heard, not the machine.
        let held = struck.0 == key && now - struck.1 < 0.1;
        *struck = (key.to_owned(), now);
        let (volume, Some(board)) = (self.volume(), self.board()) else { return };
        if held || !self.enabled() || volume <= 0.0 || (self.hushed)() { return }
        let key = match key { "space" => SPACE, "enter" => RETURN, "backspace" | "delete" => DELETE, "escape" => return, k => k.bytes().fold(7u8, |a, b| a.wrapping_mul(31).wrapping_add(b)).max(DELETE + 1) };
        // No finger falls twice with the same weight.
        let _ = self.line.send((Key(board, key), Style::Bruh, (volume * [1.0, 0.88, 0.94, 0.8][any(4)]) as f32));
    }

    pub fn play(&self, cue: Chime) { self.at(cue, clock()) }
    fn at(&self, cue: Chime, now: f64) {
        let volume = self.volume();
        if !self.enabled() || volume <= 0.0 { return }
        if matches!(cue, Pick | Page | Tap | On | Off | Open | Close | Search | Unfold | Fold) && !self.touches() { return }
        // Opening and closing the microphone, and the call itself, are the only ones allowed beside it.
        if ![Listen, Heard, Call, Hang].contains(&cue) && (self.hushed)() { return }
        let mut last = self.last.lock().unwrap();
        if let Some((before, then)) = *last {
            // One thing happening right after another is heard once: the chat that opens on an answer, for example.
            if now - then < 0.07 && before.weight() >= cue.weight() { return }
            // His bubble often tells what has just sounded: an answer, an agent, a timer.
            if cue == Notice && now - then < 1.5 { return }
        }
        *last = Some((cue, now));
        let _ = self.line.send((cue, self.style(), volume as f32));
    }
}

/// The speakers of the computer. The device is let go a moment after the last sound: opening it takes long enough
/// to be heard, and whoever is writing would hear each word begin late.
pub struct Speakers(Mutex<mpsc::Sender<(Arc<Vec<f32>>, f32)>>);

impl Default for Speakers {
    fn default() -> Self {
        let (line, sounds) = mpsc::channel::<(Arc<Vec<f32>>, f32)>();
        std::thread::Builder::new().name("bruh.speakers".into()).spawn(move || {
            while let Ok(first) = sounds.recv() {
                let voices = Arc::new(Mutex::new(vec![Voice::new(first)]));
                let Some(_stream) = open(voices.clone()) else { continue };
                loop {
                    match sounds.recv_timeout(Duration::from_millis(2500)) {
                        Ok(next) => voices.lock().unwrap().push(Voice::new(next)),
                        Err(mpsc::RecvTimeoutError::Timeout) => if voices.lock().unwrap().is_empty() { break },
                        Err(_) => return,
                    }
                }
            }
        }).expect("a thread");
        Self(Mutex::new(line))
    }
}
impl Speaker for Speakers { fn play(&self, samples: Arc<Vec<f32>>, level: f32) { let _ = self.0.lock().unwrap().send((samples, level)); } }

struct Voice { samples: Arc<Vec<f32>>, level: f32, at: f64 }
impl Voice {
    fn new((samples, level): (Arc<Vec<f32>>, f32)) -> Self { Self { samples, level, at: 0.0 } }
    /// The next sample, for a device that goes `step` of ours at a time.
    fn next(&mut self, step: f64) -> f32 {
        let (i, part) = (self.at as usize, self.at.fract() as f32);
        let get = |i: usize| self.samples.get(i).copied().unwrap_or(0.0);
        let value = get(i) + (get(i + 1) - get(i)) * part;
        self.at += step;
        value * self.level
    }
}
/// Mixes the voices into the channels of the device, and drops the ones that ended.
fn mix(voices: &mut Vec<Voice>, out: &mut [f32], channels: usize, step: f64) {
    for frame in out.chunks_mut(channels.max(1)) { frame.fill(voices.iter_mut().map(|v| v.next(step)).sum::<f32>().clamp(-1.0, 1.0)) }
    voices.retain(|v| (v.at as usize) < v.samples.len());
}
fn open(voices: Arc<Mutex<Vec<Voice>>>) -> Option<cpal::Stream> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let device = cpal::default_host().default_output_device()?;
    let format = device.default_output_config().ok()?;
    let (channels, step) = (format.channels() as usize, RATE / format.sample_rate() as f64);
    // Both systems mix in floating point. Any other device is left without sounds rather than with noise.
    if format.sample_format() != cpal::SampleFormat::F32 { return None }
    let stream = device.build_output_stream(format.config(), move |out: &mut [f32], _: &_| mix(&mut voices.lock().unwrap(), out, channels, step), |_| {}, None).ok()?;
    stream.play().ok()?;
    Some(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_one_soft_and_without_clicks() {
        for (cue, style) in Chime::all().flat_map(|cue| Style::ALL.map(|style| (cue, style))) {
            for file in cue.source().0.iter().copied().chain(cue.styled(style)) {
                // One channel, 44.1 kHz, 16 bits, and nothing between the header and the samples.
                assert_eq!((&file[..4], &file[22..28], &file[34..40]), (&b"RIFF"[..], &[1, 0, 0x44, 0xac, 0, 0][..], &b"\x10\0data"[..]), "{cue:?} {style:?}");
            }
            for take in 0..3 {
                let all = cue.samples(style, take);
                let peak = all.iter().fold(0.0f32, |a, x| a.max(x.abs())) as f64;
                let heard = 20.0 * loudness(&all.iter().map(|x| *x as f64).collect::<Vec<_>>()).log10();
                // At its level, or a little under when it is so short that the peak stops it first.
                assert!(peak <= PEAK + 1e-6 && (cue.level() - 4.0..cue.level() + 0.3).contains(&heard), "{cue:?} {style:?} {peak} {heard}");
                assert!(all[0].abs() < 0.01 && all.last().unwrap().abs() < 0.001 && (all.len() as f64) < 2.5 * RATE, "{cue:?} {style:?}");
            }
            assert_ne!(cue.samples(style, 0), cue.samples(style, 1));
        }
    }
    #[test]
    fn no_state_borrows_the_sound_of_another() {
        let mut heard: HashMap<*const u8, Chime> = HashMap::new();
        for cue in Chime::all().filter(|c| !matches!(c, Key(..))) {
            for file in cue.source().0 { if let Some(other) = heard.insert(file.as_ptr(), cue) { assert_eq!(other, cue) } }
        }
        // By what they hold and not by where they are: two files of a style could be the same recording.
        for style in Style::ALL {
            let mut heard: HashMap<&[u8], Chime> = HashMap::new();
            for cue in Chime::all() { if let Some(other) = cue.styled(style).and_then(|file| heard.insert(file, cue)) { panic!("{style:?}: {cue:?} is {other:?}") } }
        }
    }
    #[test]
    fn a_style_for_the_interface_alone() {
        let chimes = Chimes::new(Prefs::memory(), Arc::new(Ears(Mutex::default())), || false);
        assert_eq!((chimes.style(), Style::of("no existe")), (Style::Mix, Style::Mix));
        for style in Style::ALL {
            chimes.set_style(style);
            assert_eq!(chimes.style(), style);
            for cue in Chime::all() {
                let own = matches!(cue, Agent(_) | Key(..)) || match style { Style::Mix => cue.best() == Style::Bruh, Style::Bruh => !cue.source().0.is_empty(), _ => false };
                assert_eq!(cue.styled(style).is_none(), own, "{cue:?} {style:?}");
                // Nobody is left without a sound.
                assert!(!own || !cue.source().0.is_empty(), "{cue:?} {style:?}");
            }
        }
    }
    #[test]
    fn each_agent_its_own() {
        assert_eq!(Timbre::of("arpa", 0), Timbre::Harp);
        assert_eq!((Timbre::of("", 1), Timbre::of("no existe", 12)), (Timbre::Kalimba, Timbre::Crystal));
        for t in Timbre::ALL { assert_eq!(Timbre::of(t.key(), 3), t) }
    }
    #[test]
    fn a_key_held_down_is_heard_once() {
        let ears = Arc::new(Ears(Mutex::default()));
        let chimes = Chimes::new(Prefs::memory(), ears.clone(), || false);
        for i in 0..20 { chimes.struck_at("a", 5.0 + i as f64 * 0.04) }
        chimes.struck_at("b", 5.85); chimes.struck_at("b", 6.0); chimes.struck_at("escape", 6.2);
        chimes.set_board(None);
        chimes.struck_at("c", 7.0);
        assert_eq!((chimes.board(), chimes.last()), (None, None));
        chimes.set_board(Some(Board::Laptop));
        assert_eq!(chimes.board(), Some(Board::Laptop));
        drop(chimes);
        for _ in 0..500 { if ears.0.lock().unwrap().len() == 3 { break } std::thread::sleep(Duration::from_millis(10)) }
        assert_eq!(ears.0.lock().unwrap().len(), 3);
    }
    #[test]
    fn as_a_file() {
        let data = wave(&[0.0, 0.5, -0.5]);
        assert_eq!((data.len(), &data[..4], &data[44..]), (50, &b"RIFF"[..], &[0, 0, 255, 63, 1, 192][..]));
    }

    struct Ears(Mutex<Vec<f32>>);
    impl Speaker for Ears { fn play(&self, _: Arc<Vec<f32>>, level: f32) { self.0.lock().unwrap().push(level) } }
    #[test]
    fn when_it_sounds() {
        let (ears, call) = (Arc::new(Ears(Mutex::default())), Arc::new(std::sync::atomic::AtomicBool::new(false)));
        let live = call.clone();
        let chimes = Chimes::new(Prefs::memory(), ears.clone(), move || live.load(std::sync::atomic::Ordering::SeqCst));
        chimes.at(Receive, 10.0);
        // The chat that opens on the answer is not heard, but a question is.
        chimes.at(Open, 10.05);
        assert_eq!(chimes.last(), Some(Receive));
        chimes.at(Notice, 11.0);
        assert_eq!(chimes.last(), Some(Receive));
        chimes.at(Ask, 11.01);
        assert_eq!(chimes.last(), Some(Ask));
        call.store(true, std::sync::atomic::Ordering::SeqCst);
        chimes.at(Send, 20.0);
        assert_eq!(chimes.last(), Some(Ask));
        chimes.at(Listen, 21.0);
        assert_eq!(chimes.last(), Some(Listen));
        chimes.touch(false);
        chimes.at(Page, 25.0);
        assert_eq!(chimes.last(), Some(Listen));
        chimes.enable(false);
        chimes.at(Heard, 30.0);
        assert_eq!(chimes.last(), Some(Listen));
        drop(chimes);
        for _ in 0..500 { if ears.0.lock().unwrap().len() == 3 { break } std::thread::sleep(Duration::from_millis(10)) }
        assert_eq!(ears.0.lock().unwrap()[..], [0.6, 0.6, 0.6]);
    }
    #[test]
    fn mixed_for_the_device() {
        let mut voices = vec![Voice::new((Arc::new(vec![0.2, 0.4, 0.2]), 0.5)), Voice::new((Arc::new(vec![1.0]), 0.1))];
        let mut out = [9.0; 8];
        mix(&mut voices, &mut out, 2, 0.5);
        assert!(out.iter().zip([0.2, 0.2, 0.2, 0.2, 0.2, 0.2, 0.15, 0.15]).all(|(a, b)| (a - b).abs() < 1e-6), "{out:?}");
        assert_eq!(voices.len(), 1);
        mix(&mut voices, &mut out, 2, 0.5);
        assert!(voices.is_empty());
    }
}
