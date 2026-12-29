use std::{collections::{BTreeMap, HashMap, VecDeque}, path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicU64, Ordering::SeqCst}, mpsc}};

use super::{*, stand::{Stand, What}, wardrobe::{Wardrobe, Wish}};
use crate::{capture::{Capture, Ear}, net::Net, prefs::Prefs, rhythm::{DanceOffer, DanceSet, Kind, Moment, MomentDirector, Rhythm, Studio}, words::{clock, fold, length, now}};
mod cache;
#[cfg(test)]
mod tests;
pub use cache::*;

/// What a model of this computer writes for the music. Nothing of it may leave the computer: the prompts tell what was heard.
pub trait Minds: Send + Sync {
    /// Six songs for that question.
    fn ideas(&self, _system: &str, _prompt: &str) -> Vec<Idea> { vec![] }
    /// Six short shouts for the drops of a song.
    fn cheers(&self, _system: &str, _prompt: &str) -> Vec<String> { vec![] }
    /// The lines in the language of the user.
    fn translate(&self, _lines: &[String]) -> Outcome { Outcome::Unsupported }
}
/// No model: the lists of Bruh and the history do the work.
pub struct NoMinds;
impl Minds for NoMinds {}

const CHEERS: &str = "Eres Bruh y bailas en el escritorio de tu amigo. Cuando entra el drop sueltas una exclamación corta de fiesta, en español natural, sobre el bajo, la batería, la entrada o las ganas de bailar. Por ejemplo: «¡Uf, cómo entra ese bajo!», «¡Yo de aquí no me siento!». No copies los ejemplos, no uses palabras sueltas y no nombres a nadie.";
/// `CHEERS`, asking for the shouts in the language of the app.
fn cheers() -> String {
    match bruh_lang::now() {
        bruh_lang::Lang::Es => CHEERS.into(),
        other => CHEERS.replace("en español natural", &format!("en {} natural", other.in_prompt())),
    }
}

/// Seconds between questions to the player. Between them the position is worked out.
pub fn wait_between(playing: bool, visible: bool, lyrics: bool) -> f64 { if playing && lyrics { 1.2 } else if visible { 1.5 } else if playing { 3.0 } else { 5.0 } }

/// Something the user changes.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    /// «Auto», «Spotify», «Music» or «YouTube Music».
    Player(String),
    ShowLyrics(bool), OnlineLyrics(bool), Translate(bool), ReadTabs(bool), PlayersOnly(bool), Detail(bool),
    /// 1 as a bubble, 2 as a voice, 3 none.
    Comments(i32),
    Tips(bool), Intensity(f64),
    /// Whether he offers to dance.
    Offers(bool),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Choices { pub player: String, pub show_lyrics: bool, pub online_lyrics: bool, pub translate: bool, pub read_tabs: bool, pub players_only: bool, pub detail: bool, pub comments: i32, pub tips: bool, pub intensity: f64 }

impl Choices {
    fn read(prefs: &Prefs) -> Self {
        Self {
            player: "Auto".into(), show_lyrics: prefs.on("showLyrics", true), online_lyrics: prefs.on("onlineLyrics", false), translate: prefs.on("translateLyrics", false),
            read_tabs: prefs.on("readTabs", true), players_only: prefs.on("playersOnly", false), detail: prefs.on("musicDetail", true),
            comments: prefs.get("musicComments").unwrap_or(1), tips: prefs.on("musicTips", true), intensity: prefs.number("danceIntensity", 0.85),
        }
    }
}

/// What a window draws.
#[derive(Clone, Debug, Default)]
pub struct View {
    /// He is dancing: the sound is being measured.
    pub active: bool,
    pub problem: String,
    /// What the user has to allow, in words.
    pub permission: String,
    pub song: Option<Song>,
    pub cover: Option<Arc<Vec<u8>>>, pub tones: Option<Pair>, pub cover_link: Option<String>,
    pub lyrics: Arc<Lyrics>, pub lyric_offset: f64,
    pub translation: Arc<BTreeMap<String, String>>, pub translation_status: String,
    /// Music from a browser or another app, when the three are quiet.
    pub elsewhere: Option<OtherPlayer>,
    /// The player whose sound is measured apart from the rest.
    pub isolated: Option<String>,
    pub studio: bool,
    pub picks: Vec<Pick>, pub picking: bool,
    pub suggestion: Option<String>,
    /// What he chose the last time he was asked, and why it could not be.
    pub session: Session, pub session_problem: String,
    /// The songs that go one after another when no service does it itself.
    pub queue: Queue,
    /// Who sings what plays.
    pub artist: Option<Arc<Artist>>,
    pub mine: Vec<Mix>, pub for_you: Vec<Mix>, pub covers: CoverCache, pub loading: bool, pub shelf_problem: String,
    /// The players with an app of their own that are open, and those the system does not let Bruh ask.
    pub open: Vec<String>, pub refused: Vec<String>,
    /// The list or the song just pressed, by its id, until the player answers.
    pub starting: Option<String>,
    /// The last thing nobody could play from here.
    pub refusal: Option<Refusal>,
}

/// Songs put on one by one by Bruh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Queue { pub songs: Vec<Pick>, pub at: Option<usize>, /// The last one put on plays, so the next one can follow.
    pub follows: bool }
impl Queue {
    pub fn next(&self) -> Option<&Pick> { self.songs.get(self.at? + 1) }
    /// Which of them that song is.
    pub fn place(&self, song: &Song) -> Option<usize> {
        let row = [(song.artist.clone(), song.title.clone())];
        self.songs.iter().position(|p| matches(p, &row).is_some())
    }
}
/// Nobody could play it. Its player is only opened if the user says so.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal { pub name: String, pub app: String, places: Vec<String> }
/// A list that was opened to look at its songs.
#[derive(Clone, Debug, Default)]
pub struct Sheet { pub listing: Listing, pub loading: bool, /// Why its songs cannot be shown. It may still be played.
    pub problem: String }

impl View {
    pub fn playing(&self) -> bool { self.song.as_ref().is_some_and(|s| s.playing) }
    pub fn track(&self) -> String { self.song.as_ref().map(|s| [&s.title, &s.artist].into_iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" · ")).unwrap_or_default() }
    /// The app whose sound is measured on its own.
    pub fn source(&self) -> Option<&str> { if self.studio { Some(Studio::NAME) } else { self.isolated.as_deref() } }
    /// What plays: the song, or the app that sounds when it is not one of the three.
    pub fn heading(&self) -> (String, String) {
        if let Some(song) = &self.song { return (song.title.clone(), if song.artist.is_empty() { if song.app == "Music" { "Apple Music".into() } else { song.app.clone() } } else { song.artist.clone() }) }
        if self.studio { return (Studio::NAME.into(), t!("Tu sesión en directo").into()) }
        match &self.elsewhere {
            Some(o) => match &o.title {
                Some(title) => (title.clone(), o.artist.iter().chain([&o.app]).cloned().collect::<Vec<_>>().join(" · ")),
                None => (tf!("Suena en {}", o.app), t!("No dice qué canción es").into()),
            },
            None => (t!("Sin música").into(), t!("Pon algo en Spotify, Apple Music o YouTube Music").into()),
        }
    }
}

/// What `poll` and `frame` tell.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// Something in `view` is different.
    Changed,
    /// A song started and he is not dancing. `offer` is the text for the bubble, when it is time to offer.
    IdleSong { title: String, offer: Option<String> },
    Moment(Moment),
}

/// What the music needs from outside.
pub struct Parts {
    pub players: Arc<dyn Players>, pub ear: Arc<dyn Ear>, pub net: Arc<dyn Net>, pub minds: Arc<dyn Minds>, pub dj: Arc<dyn Dj>, pub account: SpotifyAccount, pub prefs: Prefs,
    /// Where the history goes, in `escuchas.json`, and the lyrics, in `letras`.
    pub folder: PathBuf,
    /// Two letters, for Apple's shop.
    pub country: String,
    /// Called from any thread when there is something for `poll`.
    pub wake: Arc<dyn Fn() + Send + Sync>,
}

pub(super) type Job = Box<dyn FnOnce() + Send>;
type Back = Box<dyn FnOnce(&mut Music) + Send>;
/// Somebody asked in words, out of the page, for something to be put on, and waits to hear what plays.
struct Errand { asked: u64, stage: Stage, told: Told }
/// Still looking for it, or already trying one of what was found.
enum Stage { Finding, Trying(usize) }
/// Who hears how it went.
pub type Told = Box<dyn FnOnce(Result<String, String>) + Send>;
/// How many of the found ones are tried before it is said that nobody can play them.
const TRIES: usize = 5;
/// The way back to the thread that draws.
#[derive(Clone)]
struct Mail { line: mpsc::Sender<Back>, wake: Arc<dyn Fn() + Send + Sync> }
impl Mail { fn send(&self, back: impl FnOnce(&mut Music) + Send + 'static) { if self.line.send(Box::new(back)).is_ok() { (self.wake)() } } }

/// The music of Bruh. It lives in the thread that draws and never waits there: the players and the network work in others, and
/// `poll` brings what they found. Call `poll` about once a second, and also after each `wake`; call `frame` for every drawing of him.
pub struct Music {
    pub view: View,
    pub listening: Listening,
    pub offer: DanceOffer,
    choices: Choices,
    parts: Arc<Parts>,
    remote: mpsc::Sender<Job>, mail: Mail, inbox: mpsc::Receiver<Back>,
    news: Vec<News>, changed: bool,
    visible: bool,
    /// Something always on screen shows what plays, though nobody looks at the page: the notch.
    follow: bool,
    /// A paired phone is actively watching state.
    remote_watching: bool,
    polling: bool, next_status: f64, looked_elsewhere: f64, wanted: u64, shelf_at: f64,
    /// Whether the account of Spotify was there when the lists were read.
    joined: bool,
    capture: Option<Capture>, captured: Vec<u32>, retry_capture: f64,
    studio_capture: Option<Capture>, studio_ids: Vec<u32>, studio_retry: f64, studio: Studio,
    set: DanceSet, previous_drop_age: f32, has_drop: bool,
    director: MomentDirector, cheered: String, stocked: f64, heard_tempo: Option<u32>,
    preview_start: Option<f64>, preview_comment: bool,
    announced: Option<String>, watch: Option<Watch>,
    /// The number of the last press of play: one before it gives up.
    turn: Arc<AtomicU64>,
    /// The last volume asked for, that waits for the one before to be done, and until when the player may still say the old one.
    loud: Arc<Mutex<(Option<(String, i32)>, bool)>>, held: (i32, f64),
    sheets: HashMap<String, Sheet>, wardrobe: Wardrobe,
    /// The number of the last question for a session: an answer to another one is late.
    asked: u64,
    errand: Option<Errand>,
    /// Until when the player may still say the song before the one just put on.
    settling: f64,
    artists: ByteLru<Option<Arc<Artist>>>,
    /// The pages of Spotify read so far.
    open: Arc<Open>,
    /// The lists of Spotify that are read without an account, which take longer than the rest.
    shown: Vec<Mix>,
}

impl Music {
    pub fn new(parts: Parts) -> Self {
        let (line, inbox) = mpsc::channel();
        let (remote, jobs) = mpsc::channel::<Job>();
        std::thread::Builder::new().name("bruh.transport".into()).spawn(move || for job in jobs { crate::os::tidy(job) }).expect("a thread");
        let mail = Mail { line, wake: parts.wake.clone() };
        let prefs = parts.prefs.clone();
        let wardrobe = Wardrobe::new(parts.folder.join("portadas.json"));
        Self {
            view: View::default(), listening: Listening::new(parts.folder.join("escuchas.json"), prefs.clone()), offer: DanceOffer { store: prefs.clone() }, choices: Choices::read(&prefs),
            parts: Arc::new(parts), remote, mail, inbox, news: vec![], changed: false,
            visible: false, follow: false, remote_watching: false, polling: false, next_status: 0.0, looked_elsewhere: f64::MIN, wanted: 0, shelf_at: f64::MIN, joined: false,
            capture: None, captured: vec![], retry_capture: 0.0, studio_capture: None, studio_ids: vec![], studio_retry: 0.0, studio: Studio::default(),
            set: DanceSet::default(), previous_drop_age: 10.0, has_drop: false,
            director: MomentDirector::default(), cheered: String::new(), stocked: -1000.0, heard_tempo: None, preview_start: None, preview_comment: false, announced: None, watch: None, asked: 0, errand: None, settling: 0.0, turn: Arc::default(), loud: Arc::default(), held: (0, 0.0), sheets: HashMap::new(), wardrobe, artists: ByteLru::new(ARTISTS_MAX_BYTES, ARTISTS_MAX_ENTRIES), open: Arc::default(), shown: vec![],
        }
    }
    pub fn choices(&self) -> &Choices { &self.choices }
    /// The account of Spotify, to connect it from the panel.
    pub fn account(&self) -> SpotifyAccount { self.parts.account.clone() }
    /// Whether he was dancing when he was last closed.
    pub fn was_on(prefs: &Prefs) -> bool { prefs.on("musicOn", false) }
    /// Somebody is looking at what plays: the panel, a widget, the notch, a phone or the dance.
    pub fn watching(&self) -> bool { self.visible || self.follow || self.remote_watching || self.view.active || self.view.queue.follows && self.view.queue.at.is_some() || self.view.starting.is_some() }
    pub fn visible(&self) -> bool { self.visible }
    pub fn following(&self) -> bool { self.follow }
    pub fn remote_watching(&self) -> bool { self.remote_watching }
    /// Recommended interval in ms for the app's background music beat loop based on active consumers.
    pub fn beat_wait_ms(&self, float_visible: bool, previewing: bool) -> u64 {
        if self.view.active || previewing { return 33; }
        if self.visible { return if self.view.playing() { 400 } else { 1_000 }; }
        if self.follow || self.remote_watching || float_visible {
            return if self.view.playing() { 1_000 } else { 2_000 };
        }
        3_000
    }
    /// The song a player announced, also while he is not dancing.
    pub fn announced(&self) -> Option<&str> { self.announced.as_deref() }

    /// Begins to hear what the players announce: for the history and to offer a dance. It captures no sound.
    pub fn listen(&mut self) {
        if self.watch.is_some() { return }
        let mail = self.mail.clone();
        self.watch = self.parts.players.watch(Arc::new(move |app, info| {
            let app = app.to_string();
            mail.send(move |me| {
                // YouTube Music goes to the history from its tab.
                if app != WebPlayer::NAME || cfg!(windows) { me.listening.note(Heard::read(&info, &app), &app) }
                me.announced = DanceOffer::song(&info);
                if let Some(title) = me.announced.clone().filter(|_| !me.view.active) {
                    // Once a day at most.
                    let offer = me.offer.due(now()).then(|| { me.offer.rest(false, now()); DanceOffer::text(&title) });
                    me.news.push(News::IdleSong { title, offer });
                }
                if me.watching() { me.control(Control::Status) }
            });
        }));
    }
    /// The panel or a widget with the music is on screen, or no longer is.
    pub fn show(&mut self, visible: bool) { if self.visible != visible { self.visible = visible; self.monitor() } }

    pub fn follow(&mut self, on: bool) { if self.follow != on { self.follow = on; self.monitor() } }
    /// A paired phone is watching what plays, or none is connected.
    pub fn remote(&mut self, on: bool) { if self.remote_watching != on { self.remote_watching = on; self.monitor() } }
    /// Brings a list by its link, off this thread. The answer comes in `view.shelf_problem` or as one more list.
    pub fn paste(&mut self, link: String) {
        (self.view.loading, self.view.shelf_problem, self.changed) = (true, String::new(), true);
        let (parts, mail) = (self.parts.clone(), self.mail.clone());
        std::thread::spawn(move || {
            let done = pasted::add(&parts.prefs, &*parts.net, &link);
            mail.send(move |me| { (me.view.loading, me.changed) = (false, true); match done { Ok(()) => me.load_shelf(true), Err(why) => me.view.shelf_problem = why } });
        });
    }
    /// Takes away a list that was pasted.
    pub fn unpaste(&mut self, uri: &str) { pasted::drop(&self.parts.prefs, uri); self.view.mine.retain(|m| m.way != Way::Spotify(uri.into())); self.changed = true }
    pub fn pasted(&self, mix: &Mix) -> bool { matches!(&mix.way, Way::Spotify(uri) if pasted::all(&self.parts.prefs).iter().any(|p| p.uri == *uri)) }

    pub fn choose(&mut self, choice: Choice) {
        let prefs = &self.parts.prefs;
        match choice {
            Choice::Player(name) => if name != self.choices.player { self.choices.player = name; self.apply(None); self.monitor() },
            Choice::ShowLyrics(on) => { prefs.set("showLyrics", on); self.choices.show_lyrics = on; self.refresh() }
            Choice::OnlineLyrics(on) => { prefs.set("onlineLyrics", on); self.choices.online_lyrics = on; self.refresh() }
            Choice::Translate(on) => { prefs.set("translateLyrics", on); self.choices.translate = on; self.translate() }
            Choice::ReadTabs(on) => { prefs.set("readTabs", on); self.choices.read_tabs = on; self.looked_elsewhere = f64::MIN; self.look_elsewhere() }
            Choice::PlayersOnly(on) => { prefs.set("playersOnly", on); self.choices.players_only = on }
            Choice::Detail(on) => { prefs.set("musicDetail", on); self.choices.detail = on }
            Choice::Comments(how) => { prefs.set("musicComments", how); self.choices.comments = how }
            Choice::Tips(on) => { prefs.set("musicTips", on); self.choices.tips = on }
            Choice::Intensity(x) => { let x = x.clamp(0.0, 1.15); prefs.set("danceIntensity", x); self.choices.intensity = x }
            Choice::Offers(on) => self.offer.want(on),
        }
        self.changed = true;
    }

    /// Brings what the other threads found, and asks the player again when it is time.
    pub fn poll(&mut self) -> Vec<News> {
        while let Ok(back) = self.inbox.try_recv() { back(self); }
        self.run_errand();
        if self.watching() && clock() >= self.next_status { self.control(Control::Status) }
        let mut news = std::mem::take(&mut self.news);
        if std::mem::take(&mut self.changed) { news.push(News::Changed) }
        news
    }

    // The dance

    /// Begins to dance.
    pub fn start(&mut self) {
        if self.view.active { return }
        self.parts.prefs.set("musicOn", true);
        self.offer.clear();
        self.retry_capture = 0.0;
        self.sync_capture();
        self.monitor();
    }
    /// With `closing`, Bruh is being closed: the next time he goes on dancing.
    pub fn stop(&mut self, closing: bool) {
        // Whoever has just turned it off does not want to be asked today.
        if closing { self.listening.close() } else { self.parts.prefs.set("musicOn", false); self.offer.rest(false, now()) }
        self.close_capture();
        self.close_studio();
        self.view.active = false;
        self.preview_start = None;
        self.monitor();
    }
    /// Six seconds of a made up song, to see how he dances.
    pub fn preview(&mut self) { self.new_song(); self.preview_comment = false; self.preview_start = Some(clock()) }

    fn new_song(&mut self) {
        self.heard_tempo = None;
        self.set.advance();
        (self.has_drop, self.previous_drop_age) = (false, 10.0);
        if let Some(capture) = &self.capture { capture.bands.reset() }
    }
    fn is_track(&self) -> bool { self.view.song.as_ref().is_some_and(Song::is_music_track) }

    fn sync_capture(&mut self) {
        self.sync_player();
        if self.view.active { self.sync_studio() } else { self.close_studio() }
        self.changed = true;
    }
    fn sync_player(&mut self) {
        let song = self.view.song.as_ref().filter(|s| s.is_music_track());
        let app = song.map(|s| s.app.clone());
        let ids = song.map(|s| self.parts.ear.sources(&s.app, &s.browser)).unwrap_or_default();
        let active = self.view.active;
        if active && ids == self.captured && (ids.is_empty() || app == self.view.isolated) { return }
        if active && !ids.is_empty() && self.captured.is_empty() && clock() < self.retry_capture { return }
        self.close_capture();
        self.view.problem.clear();
        let failure = match self.parts.ear.listen(&ids) {
            Ok(capture) => {
                (self.capture, self.view.isolated, self.view.active) = (Some(capture), app.filter(|_| !ids.is_empty()), true);
                self.captured = ids;
                return;
            }
            Err(why) => why,
        };
        if !ids.is_empty() {
            self.retry_capture = clock() + 15.0;
            if let Ok(capture) = self.parts.ear.listen(&[]) {
                (self.capture, self.view.active) = (Some(capture), true);
                self.view.problem = tf!("No se pudo aislar el reproductor. Se mantiene el filtro de {}.", if cfg!(windows) { t!("todo el PC") } else { t!("todo el Mac") });
                return;
            }
        }
        self.view.active = false;
        self.view.problem = if cfg!(windows) { tf!("No pude escuchar el sonido del PC ({failure}).", failure = failure) } else { tf!("Revisa el permiso de grabación de audio del sistema en Privacidad y seguridad ({failure}).", failure = failure) };
    }
    fn close_capture(&mut self) { (self.capture, self.captured, self.view.isolated) = (None, vec![], None) }
    /// Ableton keeps its audio running while it is open, so it is heard apart from the rest:
    /// with the transport stopped, the other apps still make Bruh dance.
    fn sync_studio(&mut self) {
        let ids = self.parts.ear.sources(Studio::NAME, "");
        if ids != self.studio_ids { (self.studio_ids, self.studio_capture, self.studio_retry) = (ids, None, 0.0) }
        if !self.studio_ids.is_empty() && self.studio_capture.is_none() && clock() >= self.studio_retry {
            match self.parts.ear.listen(&self.studio_ids) { Ok(capture) => self.studio_capture = Some(capture), Err(_) => self.studio_retry = clock() + 15.0 }
        }
        self.view.studio = self.studio_signal().is_some();
    }
    fn close_studio(&mut self) { (self.studio_capture, self.studio_ids, self.studio, self.view.studio) = (None, vec![], Studio::default(), false) }
    /// What Ableton plays, when nothing else goes first.
    fn studio_signal(&mut self) -> Option<Rhythm> {
        let heard = self.studio_capture.as_ref()?.bands.snapshot();
        let song = self.is_track();
        self.studio.leads(heard.level, song, clock()).then_some(heard)
    }

    /// The signal as it is measured, for the drawing of the wave: it says too when it is a voice. `frame` is the one that moves him.
    pub fn signal(&mut self) -> Rhythm {
        if let Some(start) = self.preview_start {
            let time = clock() - start;
            if time < 6.0 { return Rhythm { detailed: self.choices.detail, ..Rhythm::example(time as f32, self.set.style) } }
            self.preview_start = None;
        }
        let isolated = self.view.isolated.is_some() && self.view.song.as_ref().map(|s| &s.app) == self.view.isolated.as_ref() && self.is_track();
        let session = self.studio_signal();
        let alone = isolated || session.is_some();
        let mut sample = session.unwrap_or_else(|| self.capture.as_ref().map(|c| c.bands.snapshot()).unwrap_or_default()).classified(alone, self.choices.players_only);
        if sample.kind != Kind::Music { return sample }
        sample.detailed = self.choices.detail;
        if sample.drop_age < self.previous_drop_age && sample.drop_age < 0.25 {
            if self.has_drop { self.set.advance() }
            self.has_drop = true;
        }
        self.previous_drop_age = sample.drop_age;
        sample.style = self.set.style;
        sample
    }

    /// The rhythm for one drawing of him. What he wants to say about the music comes out of `poll`.
    pub fn frame(&mut self) -> Rhythm {
        let beat = self.signal().motion();
        let (active, time) = (self.view.active, clock());
        let comments = self.choices.comments != 3;
        if active && self.preview_start.is_none() && beat.kind == Kind::Music {
            self.listening.measured(beat.bpm());
            self.heard_tempo = beat.bpm();
        }
        // New shouts for each song, ready before its first drop.
        if active && beat.confidence > 2 && let Some(name) = self.playing_name().filter(|n| *n != self.cheered) { self.prepare(name, beat.bpm(), time, comments) }
        if self.preview_start.is_some() {
            if !self.preview_comment && beat.drop > 0.0 && beat.drop_age < 0.25 && comments {
                self.preview_comment = true;
                let text = self.director.shout();
                self.news.push(News::Moment(Moment { text, recommendation: false }));
            }
        } else if active && self.choices.intensity > 0.0 && beat.kind == Kind::Music
            && let Some(moment) = self.director.update(&beat, time, &self.view.track(), comments, self.choices.tips && !self.view.studio)
        {
            if moment.recommendation { self.view.suggestion = Some(moment.text.clone()); self.changed = true }
            self.news.push(News::Moment(moment));
        }
        beat
    }
    /// The song, or the program when it is not a player.
    fn playing_name(&self) -> Option<String> {
        let track = self.view.track();
        if !track.is_empty() { return Some(track) }
        self.view.studio.then(|| tf!("una producción propia en {}", self.view.source().unwrap_or(t!("el estudio"))))
    }
    fn prepare(&mut self, name: String, bpm: Option<u32>, time: f64, comments: bool) {
        self.cheered.clone_from(&name);
        let (parts, mail) = (self.parts.clone(), self.mail.clone());
        if comments {
            std::thread::spawn(move || {
                let tempo = bpm.map(|b| format!(", a {b} BPM")).unwrap_or_default();
                let prompt = format!("Suena: {}{tempo}. Escribe seis gritos para el drop.", crate::words::first(&name, 120));
                let mut seen = std::collections::BTreeSet::new();
                let found: Vec<String> = parts.minds.cheers(&cheers(), &prompt).iter().map(|x| x.trim().to_string())
                    .filter(|x| (4..=34).contains(&length(x)) && seen.insert(fold(x))).collect();
                mail.send(move |me| if me.cheered == name { me.director.learn(found) });
            });
        }
        // Ideas for the occasional tip, written well before it is due.
        if self.choices.tips && !self.view.studio && time - self.stocked > 540.0 {
            self.stocked = time;
            self.pick(bpm, false, |me, found| me.director.stock(found.iter().map(Pick::label).collect()));
        }
    }
    fn pick(&self, bpm: Option<u32>, fallback: bool, then: impl FnOnce(&mut Self, Vec<Pick>) + Send + 'static) {
        let (parts, mail, song, log) = (self.parts.clone(), self.mail.clone(), self.view.song.clone(), self.listening.log.clone());
        std::thread::spawn(move || {
            let found = picks(&*parts.net, &*parts.minds, song.as_ref(), bpm, &log, 3, fallback, &parts.country);
            mail.send(move |me| then(me, found));
        });
    }

    // The players

    fn monitor(&mut self) { self.changed = true; if self.watching() { self.listen(); self.control(Control::Status) } }
    fn schedule(&mut self) {
        let base = wait_between(self.view.playing(), self.visible, self.choices.show_lyrics && !self.view.lyrics.cues.is_empty());
        // If only a remote phone is watching (no local UI, notch or active dance), poll the player less frequently.
        let wait = if !self.visible && !self.follow && !self.view.active && self.remote_watching {
            if self.view.playing() { 4.0 } else { 8.0 }
        } else {
            base
        };
        self.next_status = clock() + wait;
    }

    /// An order for the player, or only the question of what plays.
    pub fn control(&mut self, command: Control) {
        if command == Control::Status && self.polling { return }
        // In a queue, the next one is the next one of it.
        if let Some(at) = self.beside(&command) { return self.play_queue(at) }
        let automatic = self.choices.player == "Auto";
        let preferred = if automatic { self.view.song.as_ref().map_or("Spotify".into(), |s| s.app.clone()) } else { self.choices.player.clone() };
        let mut candidates = vec![preferred.clone()];
        if automatic && command == Control::Status { candidates.extend(["Spotify", "Music", WebPlayer::NAME].iter().filter(|a| **a != preferred).map(|a| a.to_string())) }
        self.polling = true;
        self.schedule();
        let (origin, tabs) = (self.choices.player.clone(), self.choices.read_tabs);
        let (parts, mail) = (self.parts.clone(), self.mail.clone());
        let _ = self.remote.send(Box::new(move || {
            let players = &parts.players;
            let web = |app: &str| app == WebPlayer::NAME;
            let running: Vec<_> = candidates.into_iter().filter(|app| (tabs || !web(app)) && players.open(app)).collect();
            let (none, mut first, mut blocked) = (running.is_empty(), None::<Song>, vec![]);
            for app in running {
                // A tab is only looked for when a browser sounds, or when it was already the one that played.
                if web(&app) && preferred != WebPlayer::NAME && !cfg!(windows) && !players.begun() && !players.sounding().is_some_and(|p| p.browser) { continue }
                match players.read(&app, command) {
                    Ok(Some(song)) => {
                        let playing = song.playing;
                        // Whoever is told to play is the only one that does.
                        if playing && command.opens() { for other in super::stand::APPS { if other != song.app { players.quiet(other); } } }
                        if first.is_none() || playing { first = Some(song) }
                        if playing { break }
                    }
                    Ok(None) => {}
                    Err(Blocked) => blocked.push(if web(&app) { t!("tu navegador").to_string() } else { app }),
                }
            }
            let open: Vec<String> = ["Spotify", "Music"].into_iter().filter(|app| players.open(app)).map(Into::into).collect();
            let lost = none && command.opens() && !players.launch(&preferred);
            mail.send(move |me| {
                me.polling = false;
                me.opened(open);
                if origin != me.choices.player { return }
                if lost { me.view.problem = t!("Abre tu reproductor y vuelve a intentarlo.").into() }
                let issue = if first.is_none() && !blocked.is_empty() { tf!("Autoriza {} en Privacidad y seguridad → Automatización.", blocked.join(match bruh_lang::now() { bruh_lang::Lang::Es => " y ", bruh_lang::Lang::En => " and ", bruh_lang::Lang::Zh => "和" })) } else { String::new() };
                if issue != me.view.permission { me.view.permission = issue; me.changed = true }
                me.apply(first);
                // A page takes a moment to change of song.
                if command != Control::Status { me.next_status = clock() + 0.7 }
            });
        }));
    }
    /// Jumps in the song. The bar moves at once; the player confirms it at the next question.
    pub fn seek(&mut self, seconds: f64) {
        if self.view.song.is_none() { return }
        self.control(Control::Seek(seconds));
        if let Some(song) = &mut self.view.song { (song.position, song.at) = (seconds, clock()) }
        self.changed = true;
    }
    /// The volume follows the finger: only the last one asked for is sent, as soon as the player has taken the one before.
    pub fn volume(&mut self, level: i32) {
        let Some(song) = &mut self.view.song else { return };
        let level = level.clamp(0, 100);
        if song.volume == Some(level) { return }
        song.volume = Some(level);
        (self.held, self.changed) = ((level, clock() + 1.5), true);
        let mut slot = self.loud.lock().unwrap();
        slot.0 = Some((song.app.clone(), level));
        if std::mem::replace(&mut slot.1, true) { return }
        let (loud, parts) = (self.loud.clone(), self.parts.clone());
        std::thread::spawn(move || crate::os::tidy(|| loop {
            let next = { let mut slot = loud.lock().unwrap(); let next = slot.0.take(); if next.is_none() { slot.1 = false } next };
            let Some((app, level)) = next else { return };
            parts.players.loud(&app, level);
        }));
    }
    /// Shuffle, repeat or favourite, drawn at once as they will be.
    pub fn flip(&mut self, command: Control) {
        if self.view.song.is_none() { return }
        self.control(command);
        let Some(song) = &mut self.view.song else { return };
        match command {
            Control::Shuffle => song.shuffle = !song.shuffle,
            Control::Repeating => song.repeating = !song.repeating,
            Control::Favorite => song.favorite = song.favorite.map(|f| !f),
            _ => {}
        }
        self.changed = true;
    }

    fn apply(&mut self, mut next: Option<Song>) {
        let different = next.as_ref().map(Song::key) != self.view.song.as_ref().map(Song::key);
        if !different && let (Some(old), Some(new)) = (&self.view.song, &mut next) && old.playing && new.playing {
            // Smooth small player clock corrections. A deliberate seek takes effect immediately.
            let expected = old.position + new.at - old.at;
            if (expected - new.position).abs() < 0.22 { new.position = expected * 0.72 + new.position * 0.28 }
        }
        if let Some(song) = &mut next && clock() < self.held.1 && song.volume.is_some() { song.volume = Some(self.held.0) }
        let playing = next.as_ref().is_some_and(|s| s.playing);
        if playing != self.view.playing() || different { self.hear(next.as_ref()) }
        if next.is_some() || self.view.song.is_some() { self.changed = true }
        let ended = self.view.song.as_ref().is_some_and(|s| s.duration > 0.0 && s.time() >= s.duration - 6.0);
        self.view.song = next;
        self.go_on(ended);
        if self.view.active { self.sync_capture() }
        self.schedule();
        if playing { self.view.elsewhere = None } else { self.look_elsewhere() }
        if !different { return }
        self.new_song();
        self.refresh();
    }
    /// Spotify and Apple Music announce their songs; a tab does not, so what was seen in it goes to the history from here.
    fn hear(&mut self, next: Option<&Song>) {
        if cfg!(windows) { return }
        match next {
            Some(s) if s.app == WebPlayer::NAME => if !s.limited && !s.artist.is_empty() {
                let heard = Heard { app: s.app.clone(), title: s.title.clone(), artist: s.artist.clone(), album: s.album.clone(), duration: s.duration, playing: s.playing };
                self.listening.note(Some(heard), WebPlayer::NAME);
            },
            _ => if self.listening.now.as_ref().is_some_and(|n| n.app == WebPlayer::NAME) { self.listening.note(None, WebPlayer::NAME) },
        }
    }
    /// Which other app plays, and the song in its tab when the user allows it. At most every three seconds.
    fn look_elsewhere(&mut self) {
        if !self.watching() || clock() - self.looked_elsewhere <= 3.0 { return }
        self.looked_elsewhere = clock();
        let (parts, mail, tabs) = (self.parts.clone(), self.mail.clone(), self.choices.read_tabs);
        let _ = self.remote.send(Box::new(move || {
            let found = parts.players.elsewhere(tabs);
            mail.send(move |me| if !me.view.playing() && me.view.elsewhere != found { me.view.elsewhere = found; me.changed = true });
        }));
    }

    // The cover and the lyrics

    fn refresh(&mut self) {
        self.wanted += 1;
        self.changed = true;
        let view = &mut self.view;
        (view.cover, view.tones, view.cover_link, view.lyrics, view.lyric_offset) = (None, None, None, Arc::default(), 0.0);
        view.translation = Arc::default();
        view.translation_status.clear();
        let Some(song) = view.song.clone() else { return };
        view.lyric_offset = LyricOffsets { store: self.parts.prefs.clone() }.value(&song.artist, &song.title);
        let (parts, mail, wanted) = (self.parts.clone(), self.mail.clone(), self.wanted);
        let (show, online) = (self.choices.show_lyrics && (song.is_music_track() || !song.playing), self.choices.online_lyrics);
        let _ = self.remote.send(Box::new(move || {
            let (own, text) = parts.players.assets(&song);
            // The network does not make the player wait.
            std::thread::spawn(move || {
                let tones = own.as_deref().and_then(tones);
                let (image, link, tones) = if tones.is_some() { (own, None, tones) } else {
                    cover_of(&*parts.net, &song, &parts.country).map_or((None, None, None), |(image, link)| { let tones = cover::tones(&image); (tones.map(|_| image), link, tones) })
                };
                mail.send(move |me| if me.wanted == wanted { (me.view.cover, me.view.cover_link, me.view.tones, me.changed) = (image.map(Arc::new), link, tones, true) });
                if !show { return }
                let (mut synced, plain) = (if Cue::parse(&text).is_empty() { String::new() } else { text.clone() }, Cue::plain(&text));
                if synced.is_empty() && online {
                    let cache = LyricCache { folder: parts.folder.join("letras") };
                    if let Some(kept) = cache.read(&song) { synced = kept.0 } else {
                        mail.send(move |me| if me.wanted == wanted { Arc::make_mut(&mut me.view.lyrics).status = t!("Buscando letra…").into(); me.changed = true });
                        if let Some(row) = LyricRecord::fetch(&*parts.net, &song) {
                            synced = row.synced_lyrics.unwrap_or_default();
                            cache.write(&synced, row.plain_lyrics.as_deref().unwrap_or(""), &song);
                        }
                    }
                }
                let lyrics = Arc::new(Lyrics::new(&synced, &plain));
                mail.send(move |me| if me.wanted == wanted { me.view.lyrics = lyrics; me.changed = true; me.translate() });
            });
        }));
    }
    fn translate(&mut self) {
        self.view.translation = Arc::default();
        self.view.translation_status.clear();
        let lines = self.view.lyrics.words();
        if !self.choices.translate || !self.choices.show_lyrics || lines.is_empty() { return }
        self.view.translation_status = t!("Traduciendo…").into();
        let (parts, mail, wanted) = (self.parts.clone(), self.mail.clone(), self.wanted);
        std::thread::spawn(move || {
            let outcome = parts.minds.translate(&lines);
            mail.send(move |me| {
                if me.wanted != wanted || !me.choices.translate { return }
                me.view.translation_status = outcome.status();
                if let Outcome::Done(found) = outcome { me.view.translation = Arc::new(found) }
                me.changed = true;
            });
        });
    }
    /// Moves the lyrics and remembers it for this song. `None` puts them back.
    pub fn nudge(&mut self, seconds: Option<f64>) {
        self.view.lyric_offset = seconds.map_or(0.0, |s| (self.view.lyric_offset + s).clamp(-2.0, 2.0));
        if let Some(song) = &self.view.song { LyricOffsets { store: self.parts.prefs.clone() }.set(self.view.lyric_offset, &song.artist, &song.title) }
        self.changed = true;
    }
    /// Where the lyrics are now.
    pub fn lyric_time(&self) -> Option<f64> { self.view.song.as_ref().filter(|s| s.is_music_track()).map(|s| s.time() + self.view.lyric_offset) }
    /// The translation of the line that is sung.
    pub fn translated(&self, position: f64) -> Option<&str> {
        let line = self.view.lyrics.lines.iter().rev().find(|l| l.0 <= position)?;
        self.view.translation.get(&line.1).map(String::as_str)
    }
    /// What he wears on the chest.
    pub fn caption(&self) -> Option<Cue> {
        if !self.choices.show_lyrics { return None }
        if let Some(start) = self.preview_start && clock() - start < 6.0 { return Cue::current(Cue::preview(), clock() - start) }
        let song = self.view.song.as_ref().filter(|s| s.is_music_track() && self.watching())?;
        if clock() - song.at >= 2.5 || (song.duration > 0.0 && song.time() >= song.duration) { return None }
        Cue::current(&self.view.lyrics.cues, song.time() + self.view.lyric_offset)
    }

    // What to listen to

    /// Three songs for now. They arrive in `view.picks`.
    pub fn recommend(&mut self) {
        if self.view.picking { return }
        self.view.picking = true;
        self.changed = true;
        let bpm = self.heard_tempo.filter(|_| self.view.active && self.is_track());
        self.pick(bpm, true, |me, found| (me.view.picks, me.view.picking, me.changed) = (found, false, true));
    }
    /// Keeps the song that plays in Bruh's list and, where the service lets him, among the favourites. Says what it did.
    pub fn keep_playing(&mut self) -> String {
        let song = self.view.song.as_ref().map(|s| (s.app.clone(), s.title.clone(), s.artist.clone(), s.album.clone(), s.duration));
        let heard = || self.listening.now.as_ref().map(|s| (s.app.clone(), s.title.clone(), s.artist.clone(), s.album.clone(), s.duration));
        let Some((app, title, artist, album, duration)) = song.or_else(heard) else { return t!("No suena nada que pueda guardar.").into() };
        let added = self.listening.keep(&app, &title, &artist, &album, duration);
        // Windows does not let a player be told what the user likes.
        let told = app != "Spotify" && !cfg!(windows);
        if told { self.control(Control::Keep) }
        let place = match app.as_str() { "Music" if told => t!(" y en tus favoritas de Apple Music"), WebPlayer::NAME if told => t!(" y en tus Me gusta de YouTube Music"), _ => "" };
        if added { tf!("Guardada «{title}» en Música › Historial{place}.", title = title, place = place) } else { tf!("«{title}» ya estaba guardada.", title = title) }
    }
    /// Plays a song by itself.
    pub fn play_pick(&mut self, pick: &Pick) { self.play_from(vec![pick.clone()], 0, None) }
    /// The player in use, or the one that would be.
    fn app(&self) -> String { self.view.song.as_ref().map_or(if self.choices.player == "Auto" { "Spotify".into() } else { self.choices.player.clone() }, |s| s.app.clone()) }
    /// Who is tried before the rest: the one the user chose, the one that has it by its address and the one in use.
    fn favourites(&self, pick: &Pick) -> Vec<String> {
        let chosen = (self.choices.player != "Auto").then(|| self.choices.player.clone());
        let own = if pick.video.is_some() { Some(WebPlayer::NAME.to_string()) } else { pick.uri.is_some().then(|| "Spotify".into()) };
        let mut all: Vec<String> = vec![];
        // With a page of his own nothing else is used unless the user chose it: a player that is only open, or stopped, does not count.
        if self.parts.players.own() {
            for app in chosen.into_iter().chain([WebPlayer::NAME.to_string()]) { if !all.contains(&app) { all.push(app) } }
            return all;
        }
        for app in chosen.into_iter().chain(own).chain(self.view.song.as_ref().map(|s| s.app.clone())) { if !all.contains(&app) { all.push(app) } }
        all
    }
    /// Plays some songs from that one on. With the list they belong to, its service goes on by itself; otherwise Bruh puts them on one by one.
    pub fn play_from(&mut self, songs: Vec<Pick>, at: usize, within: Option<Mix>) {
        let Some(pick) = songs.get(at).cloned() else { return };
        (self.view.queue, self.changed) = (Queue { songs, at: Some(at), follows: false }, true);
        let what = match within { Some(mix) => What::Within(mix, pick.clone(), at + 1), None => What::Song(pick.clone()) };
        self.put(pick.id(), pick, what);
    }
    fn play_queue(&mut self, at: usize) {
        let Some(pick) = self.view.queue.songs.get(at).cloned() else { return };
        (self.view.queue.at, self.changed) = (Some(at), true);
        self.put(pick.id(), pick.clone(), What::Song(pick));
    }
    /// Plays a whole list.
    pub fn play_mix(&mut self, mix: &Mix) {
        self.view.queue = Queue::default();
        let Way::Shop(number) = mix.way else { return self.put(mix.id(), Pick::new("", &mix.name, ""), What::Mix(mix.clone())) };
        // Nobody plays a record of the catalogue by its number, so its songs are looked for first.
        if let Some(sheet) = self.sheets.get(&mix.id()).filter(|s| !s.listing.songs.is_empty()) { let songs = sheet.listing.songs.clone(); return self.play_from(songs, 0, None) }
        (self.view.starting, self.changed) = (Some(mix.id()), true);
        let (parts, mail, turn) = (self.parts.clone(), self.mail.clone(), self.turn.fetch_add(1, SeqCst) + 1);
        std::thread::spawn(move || { let songs = shop::inside(&*parts.net, number, &parts.country); mail.send(move |me| if me.turn.load(SeqCst) == turn { me.view.starting = None; me.changed = true; me.play_from(songs, 0, None) }) });
    }
    /// The most heard of an artist, one after the other.
    pub fn play_artist(&mut self, artist: &Artist, at: usize) {
        let within = artist.uri.as_ref().filter(|_| artist.songs.get(at).is_some_and(|s| s.uri.is_some())).map(|uri| Mix::new("Spotify", &artist.name, "", Way::Spotify(uri.clone())));
        self.play_from(artist.songs.clone(), at, within);
    }
    /// Every press of play goes through here: the others stop, the row shows that it is coming and, if nobody can, it is said.
    fn put(&mut self, id: String, name: Pick, what: What) {
        let mine = self.turn.fetch_add(1, SeqCst) + 1;
        (self.view.starting, self.view.refusal, self.settling, self.changed) = (Some(id), None, clock() + 9.0, true);
        let within = matches!(&what, What::Within(..));
        let first = match &what { What::Mix(m) | What::Within(m, ..) => vec![m.app.clone()], What::Song(_) => self.favourites(&name) };
        let stand = Stand { parts: self.parts.clone(), remote: self.remote.clone(), open: self.open.clone(), turn: self.turn.clone(), mine };
        let (mail, before, app) = (self.mail.clone(), self.view.song.as_ref().map(Song::key), first.first().cloned().unwrap_or_else(|| self.app()));
        std::thread::spawn(move || {
            let wanted = if let What::Within(m, ..) = &what { m.app.clone() } else { String::new() };
            let done = stand.put(what, &first);
            if stand.late() { return }
            let song = done.as_ref().and_then(|app| stand.heard(app, before));
            if stand.late() { return }
            mail.send(move |me| {
                if me.turn.load(SeqCst) != mine { return }
                (me.view.starting, me.changed) = (None, true);
                let Some(by) = done else {
                    me.view.queue = Queue::default();
                    let label = if name.artist.is_empty() { name.title.clone() } else { name.label() };
                    me.view.refusal = Some(Refusal { places: searches(&label, &app), name: name.title, app });
                    return;
                };
                // The service that plays the list goes on by itself; where it only took the song, Bruh goes on.
                if within && by == wanted { me.view.queue = Queue::default() } else { me.view.queue.follows = true }
                // The one chosen is the one to look at, even if another was looked at before.
                if me.choices.player != "Auto" && me.choices.player != by { me.choices.player = "Auto".into() }
                match song { Some(song) => me.apply(Some(song)), None => me.control(Control::Status) }
            });
        });
    }
    pub fn drop_refusal(&mut self) { self.view.refusal = None; self.changed = true }
    /// The user wants to see it in its player after all.
    pub fn open_refusal(&mut self) { if let Some(r) = self.view.refusal.take() { self.changed = true; self.visit_first(r.places) } }

    /// Opens a list to look at its songs. They come in `sheet`, and are read once.
    pub fn open_list(&mut self, mix: &Mix) {
        let id = mix.id();
        if self.sheets.get(&id).is_some_and(|s| s.loading || !s.listing.songs.is_empty()) { return }
        if self.sheets.len() > 60 { self.sheets.clear() }
        self.sheets.insert(id.clone(), Sheet { loading: true, ..Sheet::default() });
        self.changed = true;
        let (parts, mail, open, remote, mix) = (self.parts.clone(), self.mail.clone(), self.open.clone(), self.remote.clone(), mix.clone());
        std::thread::spawn(move || {
            let net = &*parts.net;
            let plain = |songs: Vec<Pick>| Listing { songs, ..Listing::default() };
            let listing = match &mix.way {
                Way::Spotify(uri) => open.listing(net, uri).or_else(|| parts.account.connected().then(|| plain(parts.account.tracks(uri).unwrap_or_default()))).unwrap_or_default(),
                Way::Web(url) => plain(tube::inside(net, url)),
                Way::Shop(number) => plain(shop::inside(net, *number, &parts.country)),
                Way::Apple(list) => {
                    let (tell, told) = mpsc::channel();
                    let (parts, list) = (parts.clone(), list.clone());
                    let _ = remote.send(Box::new(move || { let _ = tell.send(parts.players.tracks(&list)); }));
                    plain(told.recv().unwrap_or_default())
                }
                Way::Bar(_) => Listing::default(),
            };
            let problem = if !listing.songs.is_empty() { String::new() } else { match &mix.way {
                Way::Spotify(_) if !parts.account.connected() => t!("Esta lista es privada. Conecta tu cuenta de Spotify para ver sus canciones; reproducirla sí puedes.").into(),
                Way::Bar(_) => t!("YouTube Music no enseña las canciones de esta lista. Reproducirla sí puedes.").into(),
                _ => t!("No pude leer sus canciones ahora. Reproducirla sí puedes.").into(),
            } };
            mail.send(move |me| { me.sheets.insert(id, Sheet { listing, loading: false, problem }); me.changed = true });
        });
    }
    pub fn sheet(&self, mix: &Mix) -> Option<&Sheet> { self.sheets.get(&mix.id()) }
    /// The portrait of somebody and the cover of a song, when they are known. Otherwise they are looked for, and `poll` tells.
    pub fn face(&mut self, name: &str) -> Option<String> { self.wish(Wish::Face(super::lead(name))) }
    pub fn sleeve(&mut self, artist: &str, title: &str) -> Option<String> { self.wish(Wish::Sleeve(artist.into(), title.into())) }
    fn wish(&mut self, wish: Wish) -> Option<String> {
        let mail = self.mail.clone();
        self.wardrobe.want(wish, &self.parts.net, &self.parts.country, move |key, found| mail.send(move |me| { me.changed |= found.is_some(); me.wardrobe.came(key, found) }))
    }

    // The session

    /// The user asks for music in their own words. What he finds comes in `view.session`: at once what the catalogue has by those very
    /// words and, when they are not a name, what he chooses for them.
    pub fn ask(&mut self, words: &str) {
        let words = words.trim().to_string();
        if words.is_empty() { return }
        self.asked += 1;
        let turn = self.asked;
        let about = [session::ALIKE, session::RADIO, session::ERA].iter().any(|w| words == *w || words == bruh_lang::tr(w));
        let old = std::mem::take(&mut self.view.session);
        // Only what is asked for again has to be different.
        let before = if !old.private && (about || old.ask == words) { old.songs } else { vec![] };
        self.view.session = Session { ask: words.clone(), thinking: true, ..Session::default() };
        self.view.session_problem.clear();
        self.changed = true;
        let (parts, mail, open) = (self.parts.clone(), self.mail.clone(), self.open.clone());
        // What plays only matters when it is asked about: another search has nothing to do with it.
        let song = self.view.song.clone().filter(|_| about);
        let (bpm, spotify) = (self.heard_tempo.filter(|_| about && self.is_track()), self.app() == "Spotify");
        std::thread::spawn(move || {
            let net = &*parts.net;
            let (known, hits) = if about { (None, vec![]) } else { session::straight(net, &words, &parts.country) };
            if !hits.is_empty() { let hits = hits.clone(); mail.send(move |me| if me.asked == turn { me.view.session.hits = hits; me.changed = true }) }
            let found = if let Some(known) = known {
                let who = session::artist(net, &known.name, |name| open.artist(net, name), &parts.country);
                let near = Near { name: who.name.clone(), photo: who.photo.clone() };
                // The most heard and the newest: nothing else of theirs is needed here.
                let mut songs: Vec<Pick> = who.songs.iter().take(8).cloned().collect();
                for r in who.records.iter().filter(|r| r.single).take(4) { let song = r.song(t!("Recién salida")); if !songs.iter().any(|s| s.id() == song.id()) { songs.push(song) } }
                mail.send(move |me| { if me.asked == turn { me.view.session.who = Some(near) } me.met(&known.name, who) });
                Ok((String::new(), songs))
            } else if let Some(at) = hits.iter().take(6).position(|h| session::named(&words, h)) {
                let mut songs = hits.clone();
                let first = songs.remove(at);
                songs.insert(0, first);
                songs.truncate(session::MANY);
                Ok((String::new(), songs))
            } else {
                let around = session::Around::read(net, &open, song.as_ref(), bpm, &parts.country);
                let step = |step| mail.send(move |me| if me.asked == turn { me.view.session.step = step; me.changed = true });
                session::choose(net, &*parts.dj, &open, &words, &around, &before, &parts.country, step)
            };
            // Once they are shown, where the first ones are played is looked for: a press puts them on at once.
            let ahead: Vec<Pick> = found.as_ref().map(|f| f.1.iter().take(4).cloned().collect()).unwrap_or_default();
            mail.send(move |me| {
                if me.asked != turn { return }
                (me.view.session.thinking, me.changed) = (false, true);
                match found { Ok((said, songs)) => (me.view.session.said, me.view.session.songs) = (said, songs), Err(why) => me.view.session_problem = why }
            });
            if !spotify || !parts.players.installed("Spotify") { return }
            for pick in ahead {
                let Some(uri) = open.find(net, &pick) else { continue };
                mail.send(move |me| for p in me.view.session.songs.iter_mut().filter(|_| me.asked == turn).chain(&mut me.view.queue.songs) { if p.id() == pick.id() { p.uri = Some(uri.clone()) } });
            }
        });
    }
    /// The same, and the first one that can be played is put on, with the rest behind it. It is for who is not looking at the page:
    /// a model or an order. It stays in Bruh: the player is woken behind everything, and none is opened to search in it.
    pub fn put_on(&mut self, words: &str, told: Told) {
        if words.trim().is_empty() { return told(Err("Falta qué poner.".into())) }
        self.ask(words);
        // Another errand before this one is over: that one is told so.
        if let Some(before) = self.errand.replace(Errand { asked: self.asked, stage: Stage::Finding, told }) { (before.told)(Err("Pidieron otra música antes de que sonara esta.".into())) }
    }
    fn run_errand(&mut self) {
        let Some(errand) = self.errand.take() else { return };
        if errand.asked != self.asked { return (errand.told)(Err("Pidieron otra música antes de que sonara esta.".into())) }
        let songs = self.view.session.songs.len();
        match errand.stage {
            Stage::Finding if self.view.session.thinking => self.errand = Some(errand),
            Stage::Finding if songs == 0 => {
                let why = if self.view.session_problem.is_empty() { "No encontré esa música.".into() } else { self.view.session_problem.clone() };
                (errand.told)(Err(why))
            }
            Stage::Finding => { self.play_session(0); self.errand = Some(Errand { stage: Stage::Trying(0), ..errand }) }
            Stage::Trying(_) if self.view.starting.is_some() => self.errand = Some(errand),
            Stage::Trying(at) if self.view.refusal.is_some() => {
                if at + 1 < songs.min(TRIES) { self.play_session(at + 1); self.errand = Some(Errand { stage: Stage::Trying(at + 1), ..errand }); return }
                self.drop_refusal();
                (errand.told)(Err("Encontré la música, pero no empezó a sonar en Bruh. Suele ser la conexión: prueba otra vez o con otra canción. No hace falta abrir otra app.".into()))
            }
            Stage::Trying(at) => {
                let Some(put) = self.view.queue.at.and_then(|i| self.view.queue.songs.get(i)).or_else(|| self.view.session.songs.get(at)) else { return };
                let behind = songs.saturating_sub(at + 1);
                (errand.told)(Ok(format!("Suena en Bruh: {}, de {}.{}", put.title, put.artist, match behind { 0 => String::new(), 1 => " Le sigue una más.".into(), n => format!(" Le siguen {n} más.") })))
            }
        }
    }
    /// Songs of the history that have not played for a while. It is worked out here and nothing of it is sent, not even for the covers.
    pub fn forgotten(&mut self) {
        self.asked += 1;
        let words = t!("Lo que hace tiempo no oyes").to_string();
        let songs = self.listening.log.rediscover(None, self.view.song.as_ref().map(|s| Play::key_of(&s.artist, &s.title)).as_deref(), now(), 8);
        self.changed = true;
        if songs.is_empty() { self.view.session.thinking = false; self.view.session_problem = t!("Todavía no he oído bastante contigo. Pon música unos días y vuelve a pedírmelo.").into(); return }
        self.view.session_problem.clear();
        self.view.session = Session { ask: words, said: t!("Estas te gustaban y las tienes abandonadas.").into(), songs, private: true, ..Session::default() };
    }
    /// Stops thinking. What was there stays.
    pub fn never_mind(&mut self) { self.asked += 1; self.parts.dj.stop(); self.view.session.thinking = false; self.changed = true }
    /// Puts on one of the session, and the next ones follow.
    pub fn play_session(&mut self, at: usize) { self.play_from(self.view.session.songs.clone(), at, None) }
    /// The one of the queue that an order goes to.
    fn beside(&self, command: &Control) -> Option<usize> {
        let q = &self.view.queue;
        let at = q.at.filter(|_| q.follows)?;
        match command { Control::Next => (at + 1 < q.songs.len()).then_some(at + 1), Control::Previous => at.checked_sub(1), _ => None }
    }
    /// The player said what plays: the queue goes on when one of its songs ends, and lets go when the user puts on something else.
    fn go_on(&mut self, ended: bool) {
        let Some(at) = self.view.queue.at else { return };
        let place = self.view.song.as_ref().and_then(|s| self.view.queue.place(s));
        let playing = self.view.playing();
        if place == Some(at) && playing { self.settling = 0.0; return }
        if clock() < self.settling || !self.view.queue.follows { return }
        if ended && (!playing || place != Some(at)) {
            if at + 1 < self.view.queue.songs.len() { self.play_queue(at + 1) } else { self.view.queue.at = None }
        } else if place != Some(at) && self.view.song.is_some() { self.view.queue.at = place }
    }

    /// Who sings what plays, from the catalogue. It comes in `view.artist` and is asked once for each.
    pub fn load_artist(&mut self) {
        let name = self.view.song.as_ref().map(|s| session::lead(&s.artist)).unwrap_or_default();
        if name.is_empty() { if self.view.artist.take().is_some() { self.changed = true } return }
        let key = fold(&name);
        if self.view.artist.as_ref().is_some_and(|a| fold(&a.name) == key) { return }
        match self.artists.touch(&key).cloned() {
            None => { let song = self.view.song.clone(); self.bring(&name, song) }
            Some(kept) => if kept.is_some() || self.view.artist.is_some() { self.view.artist = kept; self.changed = true },
        }
    }
    /// Somebody the user wants to look at, whether they play or not. They come in `artist`.
    pub fn look(&mut self, name: &str) {
        // One that came empty, without a network, is asked for again.
        if self.artists.touch(&fold(name)).is_none_or(|a| a.as_ref().is_some_and(|a| a.songs.is_empty() && a.records.is_empty())) { self.bring(name, None) }
    }
    pub fn artist(&self, name: &str) -> Option<Arc<Artist>> { self.artists.get(&fold(name))?.as_ref().cloned() }
    fn bring(&mut self, name: &str, song: Option<Song>) {
        let key = fold(name);
        let bytes = artist_entry_bytes(&key, &None);
        self.artists.insert(key, None, bytes);
        self.changed = true;
        let (parts, mail, open, name) = (self.parts.clone(), self.mail.clone(), self.open.clone(), name.to_string());
        std::thread::spawn(move || {
            let net = &*parts.net;
            let found = session::artist(net, &name, |name| match &song { Some(song) => open.of(net, song, name), None => open.artist(net, name) }, &parts.country);
            mail.send(move |me| me.met(&name, found));
        });
    }
    fn met(&mut self, name: &str, found: Artist) {
        if let Some(photo) = &found.photo { self.wardrobe.learn(&found.name, photo) }
        let key = fold(name);
        let entry = Some(Arc::new(found));
        let bytes = artist_entry_bytes(&key, &entry);
        self.artists.insert(key, entry, bytes);
        self.changed = true;
        self.load_artist();
    }

    /// Plays a suggestion, that comes written as «artist · song».
    pub fn play_suggestion(&mut self, text: &str) { let (artist, title) = text.split_once(" · ").unwrap_or(("", text)); self.play_pick(&Pick::new(artist, title, "")) }
    fn visit_first(&self, places: Vec<String>) {
        let parts = self.parts.clone();
        let _ = self.remote.send(Box::new(move || { let _ = places.iter().any(|place| parts.players.visit(place)); }));
    }

    /// A player that has just been opened has lists that were not there: they are read again without anybody asking.
    fn opened(&mut self, open: Vec<String>) {
        if self.view.open == open { return }
        if open.iter().any(|app| !self.view.open.contains(app)) { self.shelf_at = f64::MIN }
        (self.view.open, self.changed) = (open, true);
    }
    /// Reads the lists of the three services. They arrive in the view; with `again`, even if they were read less than five minutes ago.
    pub fn load_shelf(&mut self, again: bool) {
        // The account came or went: what was asked without it is asked again, the pictures of the artists too.
        let joined = self.parts.account.connected();
        if self.joined != joined && !self.view.loading { (self.joined, self.shelf_at) = (joined, f64::MIN); self.artists.clear(); self.view.artist = None; }
        if self.view.loading || (!again && clock() - self.shelf_at <= 300.0) { return }
        (self.view.loading, self.changed) = (true, true);
        let (parts, mail, tabs) = (self.parts.clone(), self.mail.clone(), self.choices.read_tabs);
        let known: Vec<String> = self.view.covers.keys().cloned().collect();
        if !joined && self.parts.players.installed("Spotify") {
            // Apart from the rest: the network never makes the players wait.
            let (parts, mail) = (parts.clone(), mail.clone());
            std::thread::spawn(move || { let all = shelf::shown(&*parts.net, &parts.prefs); if !all.is_empty() { mail.send(move |me| { shelf::add(&mut me.view.mine, all.clone()); (me.shown, me.changed) = (all, true) }) } });
        }
        // Apart too: the account answers through the network, and a press of play cannot wait for it.
        std::thread::spawn(move || crate::os::tidy(move || {
            // The first question is the one that makes the system ask the user for permission.
            let refused: Vec<String> = ["Music"].into_iter().filter(|app| parts.players.open(app) && parts.players.read(app, Control::Status).is_err()).map(Into::into).collect();
            let (mine, home, problem) = lists(&*parts.players, &parts.account, &parts.prefs, tabs);
            let apple: Vec<(String, String)> = mine.iter().filter_map(|m| match &m.way { Way::Apple(id) => Some((m.id(), id.clone())), _ => None }).filter(|m| !known.contains(&m.0)).take(40).collect();
            mail.send(move |me| {
                me.view.refused = refused;
                (me.view.mine, me.view.for_you, me.view.shelf_problem, me.view.loading, me.changed) = (mine, home, problem, false, true);
                shelf::add(&mut me.view.mine, me.shown.clone());
                me.shelf_at = clock();
            });
            for (id, list) in apple {
                let Some(image) = parts.players.list_cover(&list) else { continue };
                mail.send(move |me| { me.view.covers.insert(id, Arc::new(image)); me.changed = true });
            }
        }));
    }
}

/// Where a suggestion is looked for, from the best place to the last.
fn searches(text: &str, app: &str) -> Vec<String> {
    let words = crate::words::quoted(&text.replace(" · ", " "));
    match app {
        WebPlayer::NAME => vec![WebPlayer::search(text)],
        "Spotify" => vec![format!("spotify:search:{words}"), format!("https://open.spotify.com/search/{words}")],
        _ if cfg!(windows) => vec![format!("https://music.apple.com/search?term={words}")],
        _ => vec![format!("music://music.apple.com/search?term={words}"), format!("https://music.apple.com/search?term={words}")],
    }
}
