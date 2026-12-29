//! The music of Bruh as the Mac app shows it: the page of its card, the widgets of the desktop, Bruh dancing with the line of
//! the song on his chest, and what he says about it. The logic lives in `bruh_system::music`.
pub(crate) mod art;
mod brain;
mod cabin;
mod chest;
mod dance;
mod deck;
#[cfg(feature = "puppet")]
mod demo;
mod find;
mod glyphs;
mod history;
mod home;
mod karaoke;
pub(crate) mod kit;
pub(crate) use kit::tabs;
mod letra;
mod list;
mod menu;
mod now;
mod own;
mod player;
mod rail;
mod settings;
mod stage;
mod who;
mod words;

use crate::{look::Look, room::Room};
use bruh_figure::{Sheet, Sung};
use bruh_system::{music::{Control, News, lead}, words::fold};
use gpui::{prelude::*, *};
use gpui_component::input::InputState;
use std::{sync::Arc, time::{Duration, Instant}};

#[derive(Default)]
struct Line { text: String, written: Option<(Arc<Sheet>, Vec<(f32, f32)>)>, sent: bool }

/// Owns the active music polling task and tracks its generation so rapid off/on toggles never leave duplicate loops alive.
#[derive(Default)]
pub(crate) struct Beat {
    generation: u64,
    task: Option<Task<()>>,
}
impl Beat {
    /// Starts a new polling generation, dropping any earlier task.
    pub(crate) fn start(&mut self) -> u64 {
        self.task = None;
        self.generation += 1;
        self.generation
    }
    /// Stores the polling task only while `generation` is still active.
    pub(crate) fn keep(&mut self, generation: u64, task: Task<()>) {
        if self.generation == generation {
            self.task = Some(task);
        }
    }
    /// Stops polling, dropping any active task and invalidating its generation.
    pub(crate) fn stop(&mut self) {
        self.task = None;
        self.generation += 1;
    }
    /// Whether `generation` is still the one active polling loop.
    pub(crate) fn current(&self, generation: u64) -> bool {
        self.generation == generation
    }
}

pub struct State {
    view: player::Shown,
    /// The link of a list and what he is asked for.
    link: Option<Entity<InputState>>, ask: Option<Entity<InputState>>,
    /// How far a script pulled the page up.
    #[cfg(feature = "puppet")]
    pulled: Option<f32>,
    /// What the page shows, and whether the lyrics are out.
    shelf: Shelf, lyrics: bool,
    /// The pages behind it, and the last change of page: how many there have been and to which side it went.
    trail: Vec<Shelf>, turn: (usize, f32),
    /// Those the user hears the most, and how much had been heard when they were counted.
    often: (usize, Vec<String>),
    past: history::Past,
    /// Him in the page: only while it is in sight.
    face: Option<Entity<crate::face::Face>>,
    /// The slider of the settings is held.
    level: Option<Entity<bool>>,
    /// The days of the history that are looked at.
    span: u32,
    forgetting: bool,
    previewing: Option<Instant>,
    /// The page was drawn since the last look at the window.
    drawn: bool,
    /// The music settings were drawn since the last look at the window.
    peeking: bool,
    deck: deck::State,
    chest: Line,
    pub(crate) beat: Beat,
    #[cfg(feature = "puppet")]
    demo: Option<(Arc<demo::Stage>, u8)>,
}
impl Default for State {
    fn default() -> State {
        State { view: player::Shown { large: false, look: Default::default() }, link: None, ask: None, shelf: Shelf::default(), trail: vec![], turn: (0, 0.0), often: Default::default(), past: Default::default(), #[cfg(feature = "puppet")] pulled: None, lyrics: false, face: None, level: None, span: 7, forgetting: false, previewing: None, drawn: false, peeking: false, deck: Default::default(), chest: Line::default(), beat: Beat::default(), #[cfg(feature = "puppet")] demo: None }
    }
}

pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    own::start(window, cx);
    room.parts.tunes.view.look = stage::Show::read(&room.body.prefs.text("coverLook"));
    #[cfg(feature = "puppet")]
    if std::env::var_os("BRUH_SCRIPT").is_some() { return }
    deck::wake(room, cx);
    // As in Swift, he follows what plays from the first moment and not once the page is opened, and dances again if he was dancing.
    if room.body.prefs.on("music", true) {
        room.tune(true, cx);
        if let Some(m) = &mut room.music { m.show(false); if bruh_system::music::Music::was_on(&room.body.prefs) { m.start() } }
    }
}
pub fn changed(_: &mut Room, _: &mut Window, _: &mut Context<Room>) {}

/// When today began, for «¿qué he escuchado hoy?».
pub fn since_today() -> f64 { history::since(1, bruh_system::words::now()) }

/// Whether the 6-second dance preview is currently running.
pub(crate) fn previewing(room: &Room) -> bool { dance::previewing(room.parts.tunes.previewing) }

/// What a drawing needs of the music, if it is followed.
pub(crate) fn now(room: &mut Room) -> Option<now::Now> {
    let previewing = previewing(room);
    room.music.as_mut().map(|m| now::Now::of(m, previewing))
}

/// What the page shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Shelf { Home, /// Whoever plays.
    #[default] Artist, /// Somebody the user opened.
    Who(String), List(bruh_system::music::Mix), /// What was searched.
    Find, History }
impl Shelf {
    /// Whether there is something in it: nobody has a page while nothing plays.
    fn some(&self, room: &Room) -> bool { *self != Shelf::Artist || room.music.as_ref().is_some_and(|m| m.view.song.as_ref().is_some_and(|s| !s.artist.is_empty())) }
    fn all(room: &Room) -> Vec<Shelf> { [Shelf::Home, Shelf::Artist, Shelf::History].into_iter().filter(|s| s.some(room)).collect() }
    /// The one that is seen: the start when the chosen one is empty.
    fn seen(room: &Room) -> Shelf { let s = &room.parts.tunes.shelf; if s.some(room) { s.clone() } else { Shelf::Home } }
    /// Each one keeps how far down it was read.
    fn key(&self) -> String { match self { Shelf::Home => "home".into(), Shelf::Artist => "artist".into(), Shelf::Find => "find".into(), Shelf::History => "history".into(), Shelf::Who(name) => format!("who {name}"), Shelf::List(mix) => format!("list {}", mix.id()) } }
    fn name(&self, room: &Room) -> SharedString {
        match self {
            Shelf::Home => t!("Inicio").into(), Shelf::History => t!("Historial").into(), Shelf::Find => t!("Búsqueda").into(), Shelf::Who(name) => name.clone().into(), Shelf::List(mix) => mix.name.clone().into(),
            Shelf::Artist => room.music.as_ref().and_then(|m| m.view.song.as_ref()).map_or(t!("El artista").into(), |s| bruh_system::music::lead(&s.artist).into()),
        }
    }
    fn icon(&self) -> &'static str { match self { Shelf::Home => "house", Shelf::Artist | Shelf::Who(_) => "user", Shelf::History => "rotate-ccw-clock", Shelf::Find => "search", Shelf::List(_) => "list-music" } }
}
/// What a page needs is asked for as it is opened.
fn fetch(room: &mut Room, shelf: &Shelf) {
    let Some(m) = &mut room.music else { return };
    m.drop_refusal();
    match shelf { Shelf::Who(name) => m.look(name), Shelf::List(mix) => m.open_list(mix), _ => {} }
}
/// Opens a page over the one that is seen, which waits behind.
pub(crate) fn go(room: &mut Room, shelf: Shelf, cx: &mut Context<Room>) {
    let now = Shelf::seen(room);
    cx.notify();
    room.parts.tunes.view.large = false;
    if now == shelf { return }
    fetch(room, &shelf);
    let t = &mut room.parts.tunes;
    t.trail.push(now);
    if t.trail.len() > 40 { t.trail.remove(0); }
    (t.shelf, t.turn) = (shelf, (t.turn.0 + 1, 1.0));
}
/// One of the pages of the bar: there is nothing behind it.
pub(crate) fn root(room: &mut Room, shelf: Shelf, cx: &mut Context<Room>) {
    cx.notify();
    room.parts.tunes.view.large = false;
    if Shelf::seen(room) == shelf { return }
    fetch(room, &shelf);
    let t = &mut room.parts.tunes;
    t.trail.clear();
    (t.shelf, t.turn) = (shelf, (t.turn.0 + 1, 0.0));
}
/// The artists the user keeps in the bar, in the order they were pinned.
fn pinned(room: &Room) -> Vec<String> { room.body.prefs.get("musicPins").unwrap_or_default() }
/// The place of somebody among them: accents and capitals change from one service to another.
fn place(pins: &[String], name: &str) -> Option<usize> { let name = fold(&lead(name)); pins.iter().position(|p| fold(&lead(p)) == name) }
fn toggled(mut pins: Vec<String>, name: &str) -> Vec<String> {
    match place(&pins, name) { Some(i) => { pins.remove(i); } None if !name.trim().is_empty() => pins.push(name.trim().to_owned()), None => {} }
    pins
}
/// Keeps somebody in the bar, or lets them go.
fn pin(room: &mut Room, name: &str, cx: &mut Context<Room>) { room.body.prefs.set("musicPins", toggled(pinned(room), name)); cx.notify(); }

/// To the page before, and from the last one to the start. False when there is nowhere to go back to.
pub(crate) fn back(room: &mut Room, cx: &mut Context<Room>) -> bool {
    let now = Shelf::seen(room);
    let mut to = None;
    while let Some(one) = room.parts.tunes.trail.pop() { if one.some(room) && one != now { to = Some(one); break } }
    let Some(to) = to.or_else(|| (now != Shelf::Home).then_some(Shelf::Home)) else { return false };
    fetch(room, &to);
    let t = &mut room.parts.tunes;
    (t.shelf, t.turn) = (to, (t.turn.0 + 1, -1.0));
    cx.notify();
    true
}

/// The page «Música», from edge to edge.
pub fn page(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    if room.music.is_none() && room.body.prefs.on("music", true) { room.tune(true, cx); }
    room.parts.tunes.drawn = true;
    crate::stage::dive::unseen(room);
    let body = match now(room) {
        Some(now) => player::panel(room, &now, window, cx),
        // Following is off: the switch is the only thing there is.
        None => { let act = cx.weak_entity(); div().relative().size_full().flex().items_center().justify_center()
            .child(div().absolute().top(px(11.0)).left(px(20.0 + crate::crew::margins(room, room.parts.stage.roomy()).0)).child(crate::sides::back("music-back", t!("Volver al chat"), cx).on_click(cx.listener(|room, _, window, cx| crate::stage::open(room, crate::stage::Page::Chat, window, cx)))))
            .child(div().w(px(320.0)).child(kit::inset(cx).child(kit::switch("follow", None, t!("Seguir lo que suena"), false, "", true, cx, move |on, cx| { let _ = act.update(cx, |room, cx| room.tune(on, cx)); })))).into_any_element() }
    };
    div().size_full().text_color(l.ink).text_size(px(14.0)).line_height(px(18.0)).child(body).into_any_element()
}
/// The colour of the music for the bar of the window, none while nothing is followed.
pub fn tint(room: &mut Room, cx: &mut Context<Room>) -> Option<Hsla> { let now = now(room)?; Some(cabin::paint(room, &now, cx).base) }
/// What the bar of the window shows while the music is open.
pub fn bar(room: &mut Room, p: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement { rail::pane(room, p, window, cx) }
/// The page «Música» of the settings.
pub fn settings(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> { room.parts.tunes.peeking = true; settings::page(room, window, cx) }

fn dancing(room: &mut Room, on: bool, cx: &mut Context<Room>) {
    if on && room.music.is_none() { room.tune(true, cx); }
    let Some(m) = &mut room.music else { return };
    if on { m.start() } else { m.stop(false) }
    cx.notify();
}
/// Six seconds of dance to see how it looks.
fn preview(room: &mut Room, cx: &mut Context<Room>) {
    let Some(m) = &mut room.music else { return };
    m.preview();
    room.parts.tunes.previewing = Some(Instant::now() + Duration::from_secs(6));
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_millis(6050)).await;
        let _ = this.update(cx, |_, cx| cx.notify());
    }).detach();
    cx.notify();
}

/// What the music tells: he says it himself, in his balloon.
pub fn news(room: &mut Room, news: Vec<News>, cx: &mut Context<Room>) {
    for one in &news { crate::float::tune(room, one, cx); }
    if !news.is_empty() { cx.notify(); }
}

/// What a model or an order asks of the music from another thread, and where it waits for the answer. None is «not mine».
pub struct Asked { pub order: Order, pub tell: std::sync::mpsc::Sender<Option<Result<String, String>>> }
pub enum Order { /** Something in words, to be put on. */ Play(String), Control(Control) }
impl Order {
    pub fn of(action: &str) -> Option<Order> { Some(Order::Control(match action { "play_pause" => Control::Toggle, "next" => Control::Next, "previous" => Control::Previous, _ => return None })) }
}
pub fn asked(room: &mut Room, asked: Asked, cx: &mut Context<Room>) {
    let Asked { order, tell } = asked;
    match order {
        Order::Play(words) => {
            // It plays in Bruh, so Bruh follows it.
            if room.music.is_none() { room.tune(true, cx); }
            let Some(m) = &mut room.music else { return };
            m.put_on(&words, Box::new(move |said| { let _ = tell.send(Some(said)); }));
        }
        Order::Control(what) => match room.music.as_mut().filter(|m| m.view.queue.follows && m.view.queue.at.is_some()) {
            Some(m) => { m.control(what); let _ = tell.send(Some(Ok("Hecho.".into()))); }
            None => { let _ = tell.send(None); }
        },
    }
    cx.notify();
}

/// Thirty times a second while he dances: the line of the song on his chest. Returns how soon to look again.
pub fn beat(room: &mut Room, cx: &mut Context<Room>) -> Option<u64> {
    let previewing = dance::previewing(room.parts.tunes.previewing);
    let still = cx.reduce_motion();
    let m = room.music.as_ref()?;
    let cue = m.caption();
    let Some(cue) = cue else {
        if std::mem::take(&mut room.parts.tunes.chest.sent) { crate::float::sing(room, None, cx); }
        return previewing.then_some(33);
    };
    let line = &mut room.parts.tunes.chest;
    if line.text != cue.text {
        (line.text, line.written) = (cue.text.clone(), None);
        let text = cue.text.clone();
        let writing = cx.background_spawn(async move { (chest::typeset(&text), text) });
        cx.spawn(async move |this, cx| {
            let (written, text) = writing.await;
            let _ = this.update(cx, |room, _| if room.parts.tunes.chest.text == text { room.parts.tunes.chest.written = written });
        }).detach();
    }
    if let Some((sheet, words)) = &line.written {
        let (word, progress) = cue.highlight();
        let entrance = ((cue.position - cue.time) / 0.19).clamp(0.0, 1.0) as f32;
        let fade = ((cue.end - cue.position) / 0.16).clamp(0.0, 1.0) as f32;
        let edges = words.get(word).copied().unwrap_or((0.0, 1.0));
        let sung = if still { Sung { presence: 1.0, word: (0.0, 1.0), progress: 1.0, entrance: 1.0, fade: 1.0, dark: false } } else { Sung { presence: entrance * fade, word: edges, progress, entrance, fade, dark: false } };
        line.sent = true;
        let sheet = sheet.clone();
        crate::float::sing(room, Some((sheet, sung)), cx);
    }
    Some(33)
}
/// The music stops being followed: his chest is left clean and the polling loop is cancelled.
pub fn quiet(room: &mut Room, cx: &mut Context<Room>) {
    room.parts.tunes.beat.stop();
    room.parts.tunes.chest = Line::default();
    room.remote.tune(None);
    crate::float::sing(room, None, cx);
    crate::float::heard(room, &Default::default(), false, cx);
}

pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    // A frame that only the bar asked for gives the column back as it was: the page is still there though nobody drew it. Taken as
    // gone, he was thrown away and sent to the edge each time the pointer went over somebody in the bar.
    let kept = room.parts.stage.page == crate::stage::Page::Music && room.parts.stage.shape == crate::stage::Shape::Room && !room.parts.sides.hides_room();
    let here = std::mem::take(&mut room.parts.tunes.drawn) || kept;
    let peeking = std::mem::take(&mut room.parts.tunes.peeking);
    // What is not on screen does not ask the players so often.
    let shown = here || peeking || room.parts.tunes.deck.showing();
    if let Some(m) = &mut room.music { m.show(shown); }
    if !here { room.parts.tunes.face = None; }
    // The page on its way out still has him: another look, to let him go once it is out.
    else if room.parts.stage.page != crate::stage::Page::Music { window.request_animation_frame(); }
    crate::stage::dive::settle(room, here, window, cx);
    #[cfg(feature = "puppet")]
    if let Some((_, 1.. )) = room.parts.tunes.demo {
        let card = scene(room, window, cx);
        return Some(div().absolute().inset_0().child(card).into_any_element());
    }
    let _ = (window, cx);
    None
}

/// The picture of the README, to compare: the card of 390×610 over the night, on 760×690.
#[cfg(feature = "puppet")]
fn scene(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let light = !cx.theme_is_dark();
    // `music molde`: the page alone at the size the photos of the Mac app were taken, to lay one on the other.
    if matches!(room.parts.tunes.demo, Some((_, 2))) {
        let inside = page(room, window, cx);
        return div().w(px(390.0)).h(px(520.0)).relative().occlude().bg(if light { rgb(0xffffff) } else { rgb(0x1e1e1e) }).child(div().size_full().overflow_hidden().child(inside)).into_any_element();
    }
    let (from, to, card): (u32, u32, u32) = if light { (0xd6e3fa, 0xf2e6f5, 0xececec) } else { (0x211c40, 0x0d0d1c, 0x1b1b1b) };
    let inside = page(room, window, cx);
    div().w(px(760.0)).h(px(690.0)).relative().occlude().bg(linear_gradient(135.0, linear_color_stop(rgb(from), 0.0), linear_color_stop(rgb(to), 1.0)))
        .child(div().absolute().left(px(42.0)).top(px(40.0)).w(px(390.0)).h(px(610.0)).p(px(13.0)).rounded(px(24.0)).bg(rgb(card)).border_1().border_color(white().opacity(0.14))
            .shadow(vec![BoxShadow { color: black().opacity(0.2), offset: point(px(0.0), px(12.0)), blur_radius: px(26.0), spread_radius: px(0.0), inset: false }])
            .child(div().size_full().overflow_hidden().child(inside)))
        .into_any_element()
}
/// Which one of him the page has: another one means he was thrown away and made again.
#[cfg(feature = "puppet")]
pub fn who_dances(room: &Room) -> Option<EntityId> { room.parts.tunes.face.as_ref().map(|f| f.entity_id()) }
#[cfg(feature = "puppet")]
trait Theme { fn theme_is_dark(&self) -> bool; }
#[cfg(feature = "puppet")]
impl Theme for Context<'_, Room> { fn theme_is_dark(&self) -> bool { gpui_component::ActiveTheme::theme(&**self).mode.is_dark() } }

/// Orders of a script, all with players that pretend: `music card|molde|off`, `music shelf <n>`, `music words`, `music ask <words>`, `music take <n>`, `music slide <part>`, `music scroll <points>`, `music large`, `music lyrics <seconds>`,
/// `music next`, `music pause`, `music preview`, `music dance`, `music look <name>`, `music offer`, `music shout <words>`, `music tile <n>`.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "music" { return false }
    // The real thing, from the words to the page of Bruh: `music sound words`. It says in the console how it went.
    if let Some(words) = rest.strip_prefix("sound ") {
        if room.music.is_none() { room.tune(true, cx); }
        if let Some(m) = &mut room.music { let since = Instant::now(); m.put_on(words, Box::new(move |said| println!("music: {said:?} in {:?}", since.elapsed()))); }
        return true;
    }
    if rest == "end" { if let Some(m) = &mut room.music { let long = m.view.song.as_ref().map_or(0.0, |s| s.duration); m.seek(long - 5.0); } return true; }
    if rest == "next" && room.parts.tunes.demo.is_none() { if let Some(m) = &mut room.music { m.control(Control::Next); } return true; }
    if rest == "said" { println!("music: {:?}", room.music.as_ref().and_then(|m| m.view.song.as_ref()).map(|s| (&s.app, &s.title, &s.artist, s.playing, s.position, s.duration))); return true; }
    let (first, value) = rest.split_once(' ').unwrap_or((rest, ""));
    if room.parts.tunes.demo.is_none() {
        // The beat polls it: nothing has to wake the window.
        let (mut music, stage) = demo::music(std::path::PathBuf::from(&room.desk.home), Arc::new(|| {}));
        music.listen();
        music.show(true);
        room.music = Some(music);
        room.parts.tunes.demo = Some((stage, 0));
        room.beat(cx);
    }
    let stage = room.parts.tunes.demo.as_ref().map(|d| d.0.clone()).expect("just made");
    match first {
        "card" => room.parts.tunes.demo.as_mut().expect("just made").1 = 1,
        "molde" => room.parts.tunes.demo.as_mut().expect("just made").1 = 2,
        "off" => room.parts.tunes.demo.as_mut().expect("just made").1 = 0,
        "shelf" => root(room, [Shelf::Home, Shelf::Artist, Shelf::History][value.parse::<usize>().unwrap_or(0).min(2)].clone(), cx),
        "who" => go(room, Shelf::Who(value.into()), cx),
        "back" => { back(room, cx); }
        // One of the lists of the user, or the first record of whoever is seen.
        "list" => if let Some(mix) = room.music.as_ref().and_then(|m| m.view.mine.get(value.parse::<usize>().unwrap_or(0)).cloned()) { go(room, Shelf::List(mix), cx) },
        "record" => if let Shelf::Who(name) = Shelf::seen(room) && let Some(mix) = room.music.as_ref().and_then(|m| m.artist(&name)).and_then(|a| a.records.iter().find(|r| !r.single).and_then(|r| r.mix())) { go(room, Shelf::List(mix), cx) },
        // Nobody can play what is asked for.
        "deaf" => stage.deaf(value != "off"),
        "name" => stage.set("Abrigo de invierno", value, 67.0, true),
        "mute" => stage.mute(value != "off"),
        "words" => room.parts.tunes.lyrics = value != "off",
        "ask" => cabin::beg(room, value, cx),
        "pin" => pin(room, value, cx),
        "scroll" => room.parts.tunes.pulled = value.parse().ok(),
        "slow" => stage.slow(value != "off"),
        "take" => if let Some(m) = &mut room.music { m.play_session(value.parse().unwrap_or(0)) },
        // The bar held half way between the two, to look at it.
        "slide" => crate::room::hold_slide(room, value.parse().ok()),
        "large" => room.parts.tunes.view.large = !room.parts.tunes.view.large,
        "look" => room.parts.tunes.view.look = stage::Show::read(value),
        // The lyrics of the example, with the song at that second.
        "lyrics" => { stage.lyrics(true); let at = value.parse().unwrap_or(64.0); stage.set("Faroles", "Canción de ejemplo", at, true); if let Some(m) = &mut room.music { m.control(bruh_system::music::Control::Status) } }
        "at" => { let at = value.parse().unwrap_or(64.0); if let Some(m) = &mut room.music { m.seek(at) } }
        "next" => { stage.set("Marea lenta", "Otra de ejemplo", 2.0, true); if let Some(m) = &mut room.music { m.control(bruh_system::music::Control::Status) } }
        "pause" => if let Some(m) = &mut room.music { m.control(bruh_system::music::Control::Toggle) },
        "preview" => preview(room, cx),
        "dance" => dancing(room, value != "off", cx),
        "tile" => deck::toggle(room, deck::Tile::ALL[value.parse::<usize>().unwrap_or(0).min(2)], cx),
        _ => eprintln!("no entiendo: music {rest}"),
    }
    let _ = window;
    cx.notify();
    true
}

#[cfg(test)]
mod tests {
    use super::{Beat, place, toggled};
    #[test]
    fn an_artist_is_pinned_once_whatever_the_service_calls_them() {
        let pins = toggled(toggled(vec![], "Beyoncé"), "Bicep");
        assert_eq!(pins, ["Beyoncé", "Bicep"]);
        assert_eq!(place(&pins, "BEYONCE"), Some(0));
        assert_eq!(toggled(pins.clone(), "beyonce"), ["Bicep"]);
        assert_eq!(toggled(pins.clone(), "  "), pins);
    }
    #[test]
    fn rapid_music_toggles_invalidate_previous_beat_generations() {
        let mut beat = Beat::default();
        let first = beat.start();
        assert!(beat.current(first));

        // Turning music off and immediately back on invalidates the sleeping loop from `first`.
        beat.stop();
        assert!(!beat.current(first));
        let second = beat.start();
        assert_ne!(first, second);
        assert!(!beat.current(first));
        assert!(beat.current(second));

        // Starting a new loop directly also replaces the previous generation.
        let third = beat.start();
        assert!(!beat.current(second));
        assert!(beat.current(third));
    }
}
