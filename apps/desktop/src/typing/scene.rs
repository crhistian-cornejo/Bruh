//! What happens in the field with some words: «feliz año» brings fireworks, a deep research fills it with water, «sin errores» cracks it
//! and a film night brings popcorn. While they are written the scene is set; sending them is its great moment, and the message does not
//! wait for it.
//!
//! Where each thing is comes from the second it is, so there is nothing to simulate. Two canvases of the composer draw it, one under
//! the words and one over them. They ask for frames only while something moves: a scene that is set and not touched is still.
use super::{rage::{is_word_char, normalize_with_map, typed_insertion}, since};
use crate::feel::{ease_in_out, ease_out};
use crate::look::{Look, text};
use crate::room::Room;
use gpui::{prelude::*, *};
use std::{cell::RefCell, rc::Rc, time::{Duration, Instant}};

mod corn;
mod eve;
mod fire;
mod glass;
mod water;
#[cfg(test)]
mod tests;
pub use eve::eve;
#[cfg(feature = "puppet")]
pub use eve::again;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Fire, Water, Glass, Corn }
#[cfg(any(test, feature = "puppet"))]
pub const KINDS: [Kind; 4] = [Kind::Fire, Kind::Water, Kind::Glass, Kind::Corn];
/// Without accents and in small letters, as `normalize_with_map` leaves what is written.
const WORDS: [(Kind, &[&str]); 4] = [
    (Kind::Fire, &["feliz año", "feliz 20", "prospero año", "happy new year", "新年快乐"]),
    (Kind::Water, &["investiga a fondo", "investigar a fondo", "investigalo a fondo", "investigacion a fondo", "investigacion profunda", "deep research", "深度研究"]),
    (Kind::Glass, &["sin errores", "sin ningun error", "ni un error", "no te equivoques", "no cometas errores", "make no mistakes", "no mistakes", "不要出错"]),
    (Kind::Corn, &["palomitas", "noche de pelis", "noche de peliculas", "noche de cine", "make it pop", "movie night", "popcorn", "爆米花"]),
];
/// In a longer message the words are part of what is asked, and nobody is playing.
const LONGEST: usize = 140;

/// Which scene some words ask for: the one said last.
pub fn said(words: &str) -> Option<Kind> {
    if words.len() > LONGEST * 4 || words.chars().count() > LONGEST { return None; }
    let (norm, ..) = normalize_with_map(words);
    WORDS.iter().flat_map(|(kind, all)| all.iter().filter_map(|w| {
        // Whole words, except where the last is a year or the language has no spaces.
        let open = w.ends_with(|c: char| c.is_ascii_digit()) || !w.is_ascii() && !w.contains(' ');
        let whole = |at: &usize| !norm[..*at].chars().next_back().is_some_and(|c| c.is_ascii() && is_word_char(c)) && (open || !norm[at + w.len()..].chars().next().is_some_and(is_word_char));
        norm.match_indices(w).map(|m| m.0).filter(whole).last().map(|at| (at, *kind))
    })).max_by_key(|f| f.0).map(|f| f.1)
}

/// How long it takes to be set and to go.
const SETS: f32 = 0.7;
const GOES: f32 = 0.45;
/// How long the water keeps moving after the last thing that touched it, the last part of it slower and slower.
const STIRRED: f32 = 1.1;
const SETTLES: f32 = 1.6;
impl Kind {
    /// How long its great moment lasts.
    fn lasts(self) -> f32 { match self { Kind::Fire => fire::LASTS, Kind::Water => water::LASTS, Kind::Glass => glass::LASTS, Kind::Corn => corn::LASTS } }
}

/// The great moment of a scene.
struct Show { kind: Kind, began: Instant, seed: i32,
    /// Where the field was as it began. What has left it stays there, though the field goes down to its place.
    from: Option<Bounds<Pixels>>,
    /// The letters that were sent, from the top left of the field.
    letters: Vec<glass::Letter> }
#[derive(Default)]
struct Live {
    set: Option<(Kind, Instant)>, gone: Option<(Kind, Instant)>, show: Option<Show>,
    last: String, pasted: Option<Instant>,
    /// When the pointer or a letter last touched it, and where the pointer is from the left of the field.
    touched: Option<Instant>, pointer: Option<Point<Pixels>>,
    /// Where it was pressed (glass) and which grains the pointer has popped (corn).
    hits: Vec<(f32, f32, Instant)>, popped: Vec<(usize, Instant)>,
    /// How far the waves have gone, how hard the pointer pushes, and when that was worked out.
    phase: f32, push: f32, stepped: Option<Instant>,
    pictures: Pictures,
}
#[derive(Default)]
struct Pictures { corn: Option<corn::Sprites>, popping: bool, cat: Option<Vec<std::sync::Arc<RenderImage>>>, asked: bool }

/// What the composer keeps of it.
#[derive(Clone, Default)]
pub struct Scene(Rc<RefCell<Live>>);

impl Scene {
    pub fn note_paste(&self) { self.0.borrow_mut().pasted = Some(Instant::now()); }
    /// The field has other words that nobody wrote just now. What is being shown goes on.
    pub fn reset(&self, words: &str) { let mut s = self.0.borrow_mut(); s.last = words.to_owned(); s.put(None); }
    /// A letter more or less. A scene is set only by what is written by hand.
    pub fn observe(&self, words: &str, cursor: usize) {
        const PASTE: Duration = Duration::from_millis(260);
        let mut s = self.0.borrow_mut();
        let was = std::mem::replace(&mut s.last, words.to_owned());
        let typed = typed_insertion(&was, words, cursor) && s.pasted.is_none_or(|t| t.elapsed() > PASTE);
        let asked = said(words);
        if asked.is_none() || typed || s.set.is_some_and(|k| Some(k.0) == asked) { s.put(asked); }
        if s.set.is_some() { s.touched = Some(Instant::now()); }
    }
    /// The message leaves. `deep` is that it goes with a deep research, whatever it says.
    pub fn sent(&self, deep: bool, letters: Vec<glass::Letter>, still: bool) {
        let mut s = self.0.borrow_mut();
        let kind = s.set.map(|k| k.0).or(deep.then_some(Kind::Water));
        // It is no longer set: what is left of it goes with the show.
        (s.set, s.gone) = (None, None);
        if let Some(kind) = kind.filter(|_| !still) { s.start(kind, letters); }
    }
    /// Whether the letters that were sent are still over the field.
    pub fn covers(&self) -> bool { self.0.borrow().at(Kind::Glass).1.is_some_and(|t| t < glass::COVERS) }
    fn on(&self) -> bool { let s = self.0.borrow(); s.set.is_some() || s.gone.is_some() || s.show.is_some() }
    #[cfg(feature = "puppet")]
    pub fn force(&self, kind: Option<Kind>) {
        let mut s = self.0.borrow_mut();
        s.show = None;
        s.put(kind);
        s.touched = Some(Instant::now());
    }
    /// Whether it would ask for another frame now.
    #[cfg(any(test, feature = "puppet"))]
    pub fn busy(&self) -> bool { self.0.borrow().moving() }
}
impl Live {
    fn put(&mut self, kind: Option<Kind>) {
        if self.set.map(|k| k.0) == kind { return; }
        let now = Instant::now();
        self.gone = self.set.take().map(|k| (k.0, now));
        self.set = kind.map(|k| (k, now));
        (self.hits, self.popped) = (vec![], vec![]);
        if kind.is_some() { (self.touched, self.push) = (Some(now), 0.0); }
    }
    fn start(&mut self, kind: Kind, letters: Vec<glass::Letter>) {
        let seed = (self.phase * 1000.0) as i32 + self.last.len() as i32 * 31 + 7;
        self.show = Some(Show { kind, began: Instant::now(), seed, from: None, letters });
        self.touched = Some(Instant::now());
    }
    /// How far a scene is set, from 0 to 1, and the show it is in with its second.
    fn at(&self, kind: Kind) -> (f32, Option<f32>) {
        let show = self.show.as_ref().filter(|s| s.kind == kind).map(|s| since(s.began));
        let set = match (self.set, self.gone) {
            (Some((k, at)), _) if k == kind => ease_out((since(at) / SETS).min(1.0)),
            (_, Some((k, at))) if k == kind => 1.0 - ease_in_out((since(at) / GOES).min(1.0)),
            _ => 0.0,
        };
        (set, show)
    }
    /// How much of its movement what floats has left.
    fn lively(&self) -> f32 {
        if self.show.is_some() { return 1.0; }
        let idle = self.touched.map_or(f32::MAX, since);
        1.0 - ease_in_out(((idle - STIRRED) / SETTLES).clamp(0.0, 1.0))
    }
    /// One frame more: what is over is let go.
    fn step(&mut self) {
        if self.gone.is_some_and(|g| since(g.1) >= GOES) { self.gone = None; }
        if self.show.as_ref().is_some_and(|s| since(s.began) >= s.kind.lasts()) { self.show = None; }
        let passed = self.stepped.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32()).min(0.05);
        let lively = self.lively();
        self.phase += passed * lively;
        let goal = if self.pointer.is_some() { lively } else { 0.0 };
        self.push += (goal - self.push) * (passed * 7.0).min(1.0);
    }
    fn moving(&self) -> bool {
        self.show.is_some() || self.gone.is_some() || self.set.is_some_and(|(kind, at)| since(at) < SETS || match kind {
            Kind::Water => self.lively() > 0.0,
            Kind::Glass => self.hits.iter().any(|h| since(h.2) < glass::OPENS),
            Kind::Corn => self.popped.iter().any(|p| since(p.1) < corn::LEAPS),
            Kind::Fire => false,
        })
    }
}

/// The two canvases, under and over the words. `radius` is the corner of the field, `deep` that a deep research is chosen.
pub fn layers(room: &mut Room, radius: f32, deep: bool, window: &mut Window, cx: &mut Context<Room>) -> Option<(AnyElement, AnyElement)> {
    let scene = room.parts.typing.scene.clone();
    // Only the big window has room for it: outside of the small chat nothing may be drawn.
    if !room.parts.stage.roomy() { let mut s = scene.0.borrow_mut(); (s.set, s.gone, s.show) = (None, None, None); return None; }
    {
        let mut s = scene.0.borrow_mut();
        if deep && s.set.is_none() { s.put(Some(Kind::Water)); }
        if !deep && s.set.is_some_and(|k| k.0 == Kind::Water) && said(&s.last) != Some(Kind::Water) { s.put(None); }
        // Without motion nothing is seen to go.
        if cx.reduce_motion() { s.gone = None; }
        if s.set.is_none() && s.gone.is_none() && s.show.is_none() {
            s.pictures.popping = false;
            for one in s.pictures.corn.take().into_iter().flat_map(corn::Sprites::all) { cx.drop_image(one, Some(&mut *window)); }
        }
    }
    if !scene.on() { return None; }
    if scene.0.borrow().at(Kind::Water).0 > 0.0 { water::fetch(&scene, window, cx); }
    if scene.0.borrow().at(Kind::Corn) != (0.0, None) { corn::fetch(&scene, window, cx); }
    let look = Look::of(cx);
    let still = cx.reduce_motion();
    let (under, over) = (scene.clone(), scene.clone());
    let paint = move |b: Bounds<Pixels>, _: (), window: &mut Window, cx: &mut App| {
        under.0.borrow_mut().step();
        let s = under.0.borrow();
        let pen = Pen { field: b, radius, dark: look.ink.l > 0.5, look: look.clone(), still };
        for (kind, draw) in [(Kind::Fire, fire::under as Draw), (Kind::Water, water::under), (Kind::Glass, glass::under), (Kind::Corn, corn::under)] {
            let (set, show) = s.at(kind);
            if set > 0.0 || show.is_some() { draw(&s, &pen, if still { set.ceil() } else { set }, show, window, cx); }
        }
        // In motion it asks for the next one, and what spares the battery gets half of them.
        if s.moving() && !still && !frozen() { if crate::scenery::power::saving() { bruh_ui::beat::pace(30, window, cx); } else { window.request_animation_frame(); } }
        drop(s);
        if !still { listen(&under, b, window); }
    };
    let look = Look::of(cx);
    let top = move |b: Bounds<Pixels>, _: (), window: &mut Window, cx: &mut App| {
        if let Some(show) = &mut over.0.borrow_mut().show { show.from.get_or_insert(b); }
        let s = over.0.borrow();
        let pen = Pen { field: b, radius, dark: look.ink.l > 0.5, look: look.clone(), still };
        for (kind, draw) in [(Kind::Fire, fire::over as Draw), (Kind::Water, water::over), (Kind::Glass, glass::over), (Kind::Corn, corn::over)] {
            let (set, show) = s.at(kind);
            if set > 0.0 || show.is_some() { draw(&s, &pen, set, show, window, cx); }
        }
    };
    let whole = |c: Canvas<()>| c.absolute().inset_0().into_any_element();
    Some((whole(canvas(|_, _, _| (), paint)), whole(canvas(|_, _, _| (), top))))
}
type Draw = fn(&Live, &Pen, f32, Option<f32>, &mut Window, &mut App);
/// Where and with what each part draws.
struct Pen { field: Bounds<Pixels>, radius: f32, dark: bool, look: Look, still: bool }
impl Pen {
    fn size(&self) -> (f32, f32) { (self.field.size.width.into(), self.field.size.height.into()) }
    fn tone(&self, night: u32, day: u32) -> Hsla { rgb(if self.dark { night } else { day }).into() }
}
/// A spot of a colour with its middle there.
fn dot(at: Point<Pixels>, side: f32, colour: Hsla, window: &mut Window) {
    window.paint_quad(fill(Bounds::centered_at(at, size(px(side), px(side))), colour).corner_radii(px(side / 2.0)));
}
/// A soft light around a point.
fn halo(at: Point<Pixels>, blur: f32, colour: Hsla, window: &mut Window) {
    let core = Bounds::centered_at(at, size(px(blur * 0.8), px(blur * 0.8)));
    window.paint_drop_shadows(core, Corners::all(px(blur * 0.4)), &[BoxShadow { color: colour, offset: point(px(0.0), px(0.0)), blur_radius: px(blur), spread_radius: px(0.0), inset: false }]);
}
fn frozen() -> bool { #[cfg(feature = "puppet")] return bruh_ui::beat::FROZEN.load(std::sync::atomic::Ordering::Relaxed) != u32::MAX; #[cfg(not(feature = "puppet"))] false }

/// The pointer over the field, as it moves and as it presses.
fn listen(scene: &Scene, field: Bounds<Pixels>, window: &mut Window) {
    let view = window.current_view();
    let near = field.extend(Edges { top: px(18.0), ..Edges::default() });
    if scene.0.borrow().set.is_none() { return; }
    let mine = scene.clone();
    window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
        if phase != DispatchPhase::Capture { return; }
        let mut s = mine.0.borrow_mut();
        let at = near.contains(&e.position).then(|| e.position - field.origin);
        if at == s.pointer { return; }
        let (was, kind) = (std::mem::replace(&mut s.pointer, at), s.set.map(|k| k.0));
        if at.is_some() { s.touched = Some(Instant::now()); }
        let popped = kind == Some(Kind::Corn) && at.is_some_and(|at| corn::touch(&mut s, at, field.size.width.into()));
        // Only the water answers to each movement.
        if popped || kind == Some(Kind::Water) && (at.is_some() || was.is_some()) { cx.notify(view); }
    });
    let mine = scene.clone();
    window.on_mouse_event(move |e: &MouseDownEvent, phase, _, cx| {
        if phase != DispatchPhase::Capture || !field.contains(&e.position) { return; }
        let mut s = mine.0.borrow_mut();
        let at = e.position - field.origin;
        if s.set.is_some_and(|k| k.0 == Kind::Glass) && s.hits.len() < glass::MOST { s.hits.push((at.x.into(), at.y.into(), Instant::now())); cx.notify(view); }
    });
}
/// The message that is about to be sent, while its words are still in the field.
pub fn leaves(room: &Room, cx: &App) {
    let (scene, field) = (&room.parts.typing.scene, room.parts.typing.composer_at.get());
    if !room.parts.stage.roomy() { return; }
    let glass = scene.0.borrow().set.is_some_and(|k| k.0 == Kind::Glass);
    let letters = if glass { glass::letters(room.fields.text.read(cx), field) } else { vec![] };
    scene.sent(room.dig, letters, cx.reduce_motion());
}

/// The letters over a scene are read in the size of the field.
const LETTER: Pixels = text::LEAD;
