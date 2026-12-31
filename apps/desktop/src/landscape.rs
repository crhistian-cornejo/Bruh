//! Behind a new chat, a quiet landscape set in type so small that it reads as an engraving: ranges that go into the mist, woods, a
//! moon or a sun, clouds, and on the ground the character of whoever answers (`pet.rs`, and `portrait.rs` for Claude and Codex),
//! that walks, looks and goes on. The pointer passing is wind in the trees; a click on the empty ground calls
//! the pet.
//!
//! What the land is like can be chosen (`theme.rs`): the mountains of always or a winter of its own (`christmas.rs`).
//!
//! The world does not depend on the window (`world.rs`): its middle is the middle of the chat, so opening the bar or the panel only
//! slides it along with the greeting and the field. The land is printed once, in pieces, away from the window (`engrave.rs`);
//! after that a frame only places pictures.
use crate::{look::Look, room::Room, scenery::{self, beat, power}, stage::{self, Shape}};
use gpui::{prelude::*, *};
use std::{collections::HashMap, sync::Arc, time::{Duration, Instant}};
mod balloons;
mod band;
mod cat;
mod christmas;
mod desert;
mod autumn;
mod downs;
mod engrave;
pub mod feast;
mod foliage;
mod forest;
mod halloween;
mod newyear;
mod observatory;
mod pet;
mod portrait;
mod sky;
mod spring;
mod summer;
mod theme;
mod thumbnail;
mod viaduct;
#[cfg(target_os = "macos")]
pub(crate) mod wallpaper;
mod water;
mod wind;
mod winter;
mod world;
mod zen;
use cat::{Pose, Walker};
use engrave::{GROUND, Piece, Style, TILE};
pub use theme::{ALL as THEMES, Landscape};
pub use thumbnail::{WIDE as SMALL, afloat, thumbnail};
pub use band::{Band, Calm};
use theme::{Cast, Put, Shots, Touched};
pub use newyear::fire::RISES;
pub use theme::Dot;
pub use world::hash;
use world::{Kind, Land, fraction, smooth};

/// One firework of New Year's Eve away from its lake, `ago` seconds after it left `from` for `to`: from the middle of what holds it, and
/// over its foot under zero. Nothing quiets it, as there are no words there.
pub fn shell(dots: &mut Vec<Dot>, ago: f32, to: (f32, f32), from: (f32, f32), big: f32, seed: i32, dark: bool) {
    let style = Style { land: Land::new(true, 650.0), dark, ink: [255; 3], scale: 1, theme: Landscape::NewYear, words: [0; 3], len: 128 };
    newyear::fire::shot(dots, &mut vec![], &newyear::fire::Shot { ago, x: to.0, d: to.1, from, big, seed }, ago, &style, 4000.0);
}

/// Steps of the clock in a second when nobody stirs it. A walking pet needs no more.
const FPS: f32 = 12.0;
/// And while the pet walks or jumps.
const AFOOT: f32 = 24.0;
/// The header is on top of it: a click there is for the header.
const HEADER: f32 = crate::sides::geometry::HEAD;
/// The steps of the fade at each side.
const BANDS: usize = 16;

/// The small pictures, each drawn the first time it is needed.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Sprite { Tree(Kind, u8, u16), Tuft(u8), Pet(pet::Pet, Pose), Orb(bool), Cloud(u8), Mist(u8), Bird(u8), Prop(u16) }
/// The land printed for one style, from the piece `from` up to `to`.
struct Set { style: Style, from: i32, to: i32, pieces: HashMap<(usize, i32), Piece> }
/// A picture, where it goes and which part of it is painted: all of it, or one run of rows of a plant in the wind.
type Picture = (Arc<RenderImage>, Bounds<Pixels>, Bounds<Pixels>);
fn whole(image: Arc<RenderImage>, at: Bounds<Pixels>) -> Picture { (image, at, at) }
/// Where the last frame put the world: its area, and the screen point of `x = 0`, `d = 0`.
#[derive(Clone, Copy, Default)]
struct Spot { area: Bounds<Pixels>, x: f32, y: f32 }

pub struct Scene {
    /// How far over the bottom the pet walks when it does not go by the field.
    ground: Option<f32>,
    words: Bounds<Pixels>, field: Bounds<Pixels>, full: bool, round: bool, pet: pet::Pet,
    /// When messages are over it, it steps back uniformly to stay gentle behind the text.
    reading: bool, presence: crate::feel::Moving, settled: bool,
    walker: Walker, t: f32, last: Instant, wind: wind::Wind, pointer: Option<(f32, f32)>, lean: crate::feel::Moving,
    /// Where a click raised dust (`x`, `d`) and when, and when the pet was petted.
    stir: Option<(f32, f32, f32)>, petted: Option<f32>,
    /// The land of the other size while it goes away, so that growing from the small chat does not jump.
    ghost: Option<(Vec<Picture>, Vec<(Bounds<Pixels>, Hsla, bool)>, Instant)>, drawn_full: Option<bool>,
    /// What was clicked of the theme's own things.
    touched: Touched,
    /// How much of a night it is, from 0 to 1, and whether it is known yet: the sun goes down while the moon comes up.
    night: crate::feel::Moving, dawned: bool, orbs: [Option<Picture>; 2],
    /// The pictures of the ink before, kept while they fade away.
    old: Vec<Arc<RenderImage>>,
    /// The land that is shown, and the one of the other size of window, kept so that going back to it is at once.
    set: Option<Set>, parked: Option<Set>, making: Option<((Style, i32), Task<()>)>, born: Option<Instant>,
    sprites: HashMap<Sprite, Arc<RenderImage>>, inked: (bool, [u8; 3], usize, Landscape), waited: u8,
    /// What the frame under way paints: the land with its fade at the sides, what flies, and the cat over it all.
    spot: Spot, shown: Vec<Picture>, motes: Vec<(Bounds<Pixels>, f32)>, lights: Vec<(Bounds<Pixels>, Hsla, bool)>, over: Vec<Picture>, hearts: Vec<(Bounds<Pixels>, f32)>, ink: Hsla,
    #[cfg(feature = "puppet")]
    clock: Option<Instant>,
}

#[cfg(feature = "puppet")]
thread_local!(static LAST: std::cell::RefCell<Option<WeakEntity<Scene>>> = const { std::cell::RefCell::new(None) });

/// The ones there are, by window: whoever draws one keeps it, and what is drawn in another view of the window finds it here.
#[derive(Default)]
struct Scenes(HashMap<WindowId, WeakEntity<Scene>>);
impl Global for Scenes {}
fn there(window: &Window, cx: &App) -> Option<Entity<Scene>> { cx.try_global::<Scenes>()?.0.get(&window.window_handle().window_id())?.upgrade() }

/// The one of this window. It is dropped when the empty chat is not drawn, and its clock with it.
pub fn scene(window: &mut Window, cx: &mut App) -> Entity<Scene> {
    let kept = window.use_keyed_state("landscape", cx, |window, cx| there(window, cx).unwrap_or_else(|| cx.new(|cx: &mut Context<Scene>| {
        let made = Scene { ground: None, words: Bounds::default(), field: Bounds::default(), full: true, round: false, pet: pet::Pet::Roaming(pet::Kind::Cat), reading: false, presence: crate::feel::Moving::new(1.0), settled: false, walker: Walker::new(), t: 0.0, last: Instant::now(), wind: Default::default(), pointer: None, lean: Default::default(), stir: None, petted: None,
            ghost: None, drawn_full: None, touched: Touched::default(), night: Default::default(), dawned: false, orbs: [None, None], old: Vec::new(), set: None, parked: None, making: None, born: None, sprites: HashMap::new(), inked: (true, [0; 3], 1, Landscape::Usual), waited: 0, spot: Spot::default(), shown: Vec::new(), motes: Vec::new(), lights: Vec::new(), over: Vec::new(), hearts: Vec::new(), ink: Hsla::default(),
            #[cfg(feature = "puppet")]
            clock: None };
        cx.on_release(|s: &mut Scene, cx| {
            let pieces = [s.set.take(), s.parked.take()].into_iter().flatten().flat_map(|set| set.pieces.into_values().map(|p| p.image));
            for image in pieces.chain(s.sprites.drain().map(|p| p.1)).chain(s.old.drain(..)) { cx.drop_image(image, None); }
        }).detach();
        #[cfg(feature = "puppet")]
        LAST.with(|last| *last.borrow_mut() = Some(cx.weak_entity()));
        made
    })));
    let scene = kept.read(cx).clone();
    let id = window.window_handle().window_id();
    if there(window, cx).is_none_or(|s| s != scene) { cx.default_global::<Scenes>().0.insert(id, scene.downgrade()); }
    scene
}
fn hidden(cx: &App) -> bool {
    #[cfg(feature = "puppet")]
    if STILL.load(std::sync::atomic::Ordering::Relaxed) { return true; }
    scenery::pictured(cx)
}

/// How strong the landscape stays when there are messages over it, and how long it takes to step back or come forward.
const CHAT_OPACITY: f32 = 0.32;
const DIM: f32 = 0.35;

/// The layer of the whole area of a chat: put it first, so everything else is in front.
pub fn behind(room: &Room, reading: bool, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    // Over a landscape or a picture it would only be noise, and put away there is nobody.
    if room.parts.stage.shape == Shape::Away || hidden(cx) { return None; }
    let (full, round) = (room.parts.stage.roomy(), room.parts.stage.shape == Shape::Card);
    // Follow the same choice as the composer, including the account behind Automatic.
    let selected = crate::typing::picker::selected(room);
    let chosen = pet::single(selected.iter().map(|e| room.desk.expected(e).client));
    let still = cx.reduce_motion();
    let scene = scene(window, cx);
    scene.update(cx, |s, cx| {
        (s.full, s.round) = (full, round);
        let goal = if reading { CHAT_OPACITY } else { 1.0 };
        if !s.settled {
            s.reading = reading;
            s.presence.jump(goal);
            s.settled = true;
            cx.notify();
        } else if s.reading != reading {
            s.reading = reading;
            if reading { s.pointed(None); s.petted = None; s.stir = None; }
            if still { s.presence.jump(goal); } else { s.presence.ease(goal, DIM, crate::feel::ease_in_out); }
            cx.notify();
        }
        if s.pet != chosen { s.pet = chosen; cx.notify(); }
    });
    Some(div().absolute().inset_0().child(scene).into_any_element())
}
/// Where the ground is, over the bottom of the chat, while the field is not on it.
pub fn ground(up: Option<f32>, window: &Window, cx: &mut App) {
    if let Some(scene) = there(window, cx) { scene.update(cx, |s, cx| if s.ground != up { s.ground = up; cx.notify(); }); }
}
/// What must stay easy to read says where it is: the greeting with its pills, and the field.
pub fn keep(words: bool, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let scene = there(window, cx).unwrap_or_else(|| scene(window, cx));
    let measure = canvas(move |b, _, cx| scene.update(cx, |s, _| if words { s.words = b } else { s.field = b }), |_, _, _, _| {});
    measure.absolute().inset_0()
}

#[cfg(feature = "puppet")]
static SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(feature = "puppet")]
static STILL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// For scripts, whose window is never in front: `landscape live` runs the clock anyway and `landscape off` takes the picture out.
/// `theme christmas|usual` chooses the land, without keeping it and whatever is celebrated; `day 2026-12-30` is the calendar.
/// `pointer x y`, `sweep x0 y x1`, `leave` and `click x y` act as the hand would, in points of the window; `cat x` sits the pet at
/// `x` of the world; `at t` sets the clock; `film path n [ms]` saves `n` frames as fast as they are drawn, or `ms` apart.
#[cfg(feature = "puppet")]
pub fn order(what: &str, rest: &str, window: &mut Window, cx: &mut App) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    if what != "landscape" { return false; }
    let (verb, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    if verb == "theme" { scenery::choose(false, window, cx, |c| (c.landscape, c.feasts) = (Landscape::from_key(rest), false)); return true; }
    if verb == "day" { feast::pretend(rest); cx.refresh_windows(); return true; }
    let numbers: Vec<f32> = rest.split(' ').filter_map(|v| v.parse().ok()).collect();
    let scene = LAST.with(|last| last.borrow().clone()).and_then(|s| s.upgrade());
    let each = |cx: &mut App, run: &dyn Fn(&mut Scene, &mut Context<Scene>)| if let Some(scene) = &scene { scene.update(cx, |s, cx| { run(s, cx); cx.notify(); }); };
    match (verb, &numbers[..]) {
        ("live" | "off" | "still", _) => { SHOWN.store(verb == "live", Relaxed); beat::SEEN.store(verb == "live", Relaxed); STILL.store(verb == "off", Relaxed); }
        ("pointer", &[x, y]) => each(cx, &|s, _| s.pointed(Some(point(px(x), px(y))))),
        ("leave", _) => each(cx, &|s, _| s.pointed(None)),
        ("click", &[x, y]) => each(cx, &|s, _| s.clicked(point(px(x), px(y)))),
        ("cat", &[x]) => each(cx, &|s, _| s.walker.put(x)),
        ("at", &[t]) => each(cx, &|s, _| s.t = t),
        ("sweep", &[from, y, to]) => if let Some(scene) = scene.clone() {
            window.spawn(cx, async move |cx| for n in 0..=16 {
                let x = from + (to - from) * n as f32 / 16.0;
                if cx.update(|_, cx| scene.update(cx, |s, cx| { s.pointed(Some(point(px(x), px(y)))); cx.notify(); })).is_err() { return; }
                cx.background_executor().timer(Duration::from_millis(16)).await;
            }).detach();
        },
        ("film", &[n, ref rest_of @ ..]) => {
            let path = rest.split(' ').next().unwrap_or_default().to_owned();
            let gap = Duration::from_millis(rest_of.first().map_or(4, |&v| v as u64));
            window.spawn(cx, async move |cx| {
                let (start, mut all) = (Instant::now(), Vec::new());
                for _ in 0..n as usize {
                    let at = start.elapsed().as_millis();
                    let walker = LAST.with(|last| last.borrow().clone()).and_then(|s| s.upgrade());
                    if let Ok(Ok((image, walker))) = cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(cx); let walker = walker.map(|s| { let s = s.read(cx); (s.walker.x, s.walker.lift()) }); window.render_to_image().map(|i| (i, walker)) }) { all.push((at, image, walker)); }
                    cx.background_executor().timer(gap).await;
                }
                for (k, (at, image, walker)) in all.iter().enumerate() { let file = format!("{path}-{k:02}.png"); let _ = image.save(&file); eprintln!("foto {file} a los {at} ms, {walker:?}"); }
            }).detach();
        }
        _ => eprintln!("no conozco «landscape {verb} {rest}»"),
    }
    true
}

/// One more step of the last one made.
#[cfg(feature = "puppet")]
pub fn nudge(cx: &mut App) { if let Some(scene) = LAST.with(|last| last.borrow().clone()).and_then(|s| s.upgrade()) { scene.update(cx, |_, cx| cx.notify()); } }

/// Whether it may move at all: not for who asked for less motion or to spend little, nor behind a covered window.
fn may_move(window: &Window, cx: &App) -> bool {
    #[cfg(feature = "puppet")]
    { use std::sync::atomic::Ordering::Relaxed; if STILL.load(Relaxed) { return false; } if SHOWN.load(Relaxed) { return !cx.reduce_motion(); } }
    window.is_visible() && !cx.reduce_motion() && !power::saving()
}
/// Whether it goes on by itself: an idle window rests.
fn alive(window: &Window, cx: &App) -> bool {
    #[cfg(feature = "puppet")]
    if SHOWN.load(std::sync::atomic::Ordering::Relaxed) { return may_move(window, cx); }
    window.is_window_active() && may_move(window, cx)
}

/// Whether it is all in already.
fn come_in(born: Option<Instant>) -> bool { born.is_some_and(|b| b.elapsed().as_secs_f32() > COMES + 0.1) }
/// How long the land takes to come in.
const COMES: f32 = 0.6;
/// And how long one takes to turn into another.
const SWAPS: f32 = 0.35;
/// How long night takes to fall, and day to break.
const DUSK: f32 = 2.4;
/// The fade at each side, in whole points per step.
fn band(wide: f32, full: bool) -> f32 { ((if full { (wide * 0.11).clamp(48.0, 144.0) } else { 36.0 }) / BANDS as f32).round().max(1.0) }

impl Render for Scene {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (may, alive) = (may_move(window, cx), alive(window, cx));
        // Another size of window is another land: the one that was fades out over the one that comes in. `shown` is still its.
        self.unpark();
        let full = self.set.as_ref().map(|s| s.style.land.full);
        if full.is_some() && self.drawn_full.is_some() && full != self.drawn_full && !cx.reduce_motion() { self.ghost = Some((self.shown.clone(), self.lights.clone(), Instant::now())); }
        self.drawn_full = full.or(self.drawn_full);
        let swap = self.ghost.as_ref().map_or(1.0, |g| crate::feel::ease_out((g.2.elapsed().as_secs_f32() / SWAPS).min(1.0)));
        if swap >= 1.0 { self.ghost = None; } else { window.request_animation_frame(); }
        let night = f32::from(u8::from(Look::of(cx).ink.l > 0.5));
        if self.night.goal() != night {
            if self.dawned && may { self.night.ease(night, DUSK, crate::feel::ease_in_out); } else { self.night.jump(night); }
            self.dawned = true;
        } else if !self.dawned { self.dawned = true; }
        if self.night.moving() || self.presence.moving() { window.request_animation_frame(); }
        let night = self.night.value();
        let step = band(f32::from(self.spot.area.size.width), self.full);
        // A gust, the lean after the pointer or a jump ask for every frame, and only while they last.
        let quick = may && (self.wind.blowing(self.t) || self.lean.moving() || self.stir.is_some() || self.petted.is_some() || (alive && !self.reading && self.walker.quick()));
        let dt = self.last.elapsed().as_secs_f32();
        if !(alive || quick) { self.last = Instant::now(); } else if dt >= 0.008 {
            // A pause is not a jump: the pet goes on from where it was.
            let dt = dt.min(0.2);
            (self.t, self.last) = (self.t + dt, Instant::now());
            if let Some((lo, hi)) = self.ground(step) && alive && !self.reading { let pointer = self.pointer; self.walker.step(dt, lo, hi, pointer); }
            if self.stir.is_some_and(|s| self.t - s.2 > 0.9) { self.stir = None; }
            if self.petted.is_some_and(|p| self.t - p > 1.3) { self.petted = None; }
        }
        if quick { window.request_animation_frame(); }
        // With nobody at the computer it sits still once the pet has got where it was going, and goes on as soon as a hand comes back.
        if alive && !quick && (self.reading || !self.walker.moving()) && come_in(self.born) && power::resting() {
            beat::when_back(("landscape", cx.entity_id()).into(), window, cx);
        } else if alive {
            // Walking is followed closer; while reading, keep a calm steady pace.
            let theme = self.set.as_ref().map_or_else(Landscape::default, |s| s.style.theme).theme();
            let fps = if !self.reading && (self.walker.moving() || (self.full && ((theme.fair() && sky::pouring(self.t).1 > 0.0) || theme.busy(self.t, &self.touched)))) { AFOOT } else { FPS };
            beat::again(("landscape", cx.entity_id()).into(), fps, window, cx);
        }
        let come = self.born.map_or(0.0, |born| if cx.reduce_motion() { 1.0 } else { crate::feel::ease_out((born.elapsed().as_secs_f32() / COMES).min(1.0)) });
        if come > 0.0 && come < 1.0 { window.request_animation_frame(); }

        let me = cx.entity();
        let fade = step * BANDS as f32;
        // The middle, which also works out the frame for the rest.
        let middle = canvas(|b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal), { let me = me.clone(); move |b: Bounds<Pixels>, hitbox: Hitbox, window: &mut Window, cx: &mut App| {
            #[cfg(feature = "puppet")]
            { if STILL.load(std::sync::atomic::Ordering::Relaxed) { return; } me.update(cx, |s, _| s.clock = Some(Instant::now())); }
            let gone = me.update(cx, |s, cx| s.lay(b, window, cx));
            for image in gone { let _ = window.drop_image(image); }
            let s = me.read(cx);
            paint(&s.shown, Bounds::new(b.origin + point(px(fade), px(0.0)), size(b.size.width - px(2.0 * fade), b.size.height)), window);
            for &(at, level) in &s.motes { window.paint_quad(fill(at, s.ink.opacity(level)).corner_radii(at.size.width.min(at.size.height) / 2.0)); }
            // The lamps of a theme, square as the panes of a window are, and its snow by day, round.
            for &lamp in &s.lights { light(lamp, window); }
            if cx.reduce_motion() { return; }
            window.on_mouse_event({ let (me, hitbox) = (me.clone(), hitbox.clone()); move |e: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble { return; }
                let here = (b.contains(&e.position) && hitbox.is_hovered(window)).then_some(e.position);
                me.update(cx, |s, cx| {
                    if s.reading { if s.pointer.is_some() { s.pointed(None); cx.notify(); } return; }
                    if may_move(window, cx) && (here.is_some() || s.pointer.is_some()) { s.pointed(here); cx.notify(); }
                });
            } });
            let me = me.clone();
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                // Only the empty ground: what floats over it takes the hit test, and header, words and field have their own place.
                if phase != DispatchPhase::Bubble || e.button != MouseButton::Left || !hitbox.is_hovered(window) || e.position.y < b.origin.y + px(HEADER) { return; }
                me.update(cx, |s, cx| if !s.reading && !s.words.contains(&e.position) && !s.field.contains(&e.position) { s.clicked(e.position); cx.notify(); });
            });
        } }).absolute().top_0().left_0().size_full();
        // Each side fades by steps of a few points: the same pictures, fainter.
        let sides = (0..BANDS).flat_map(|n| [false, true].map(|right| {
            let me = me.clone();
            let strip = canvas(|_, _, _| {}, move |b, _, window, cx| paint(&me.read(cx).shown, b, window)).size_full();
            let at = px(n as f32 * step);
            div().absolute().top_0().bottom_0().w(px(step)).map(|d| if right { d.right(at) } else { d.left(at) }).opacity(smooth((n as f32 + 0.5) / BANDS as f32).powf(1.25)).child(strip)
        }));
        let over = canvas(|_, _, _| {}, { let me = me.clone(); move |_, _, window, cx| {
            let s = me.read(cx);
            paint(&s.over, s.spot.area, window);
            for &(at, level) in &s.hearts { window.paint_quad(fill(at, s.ink.opacity(level))); }
            #[cfg(feature = "puppet")]
            if let Some(clock) = s.clock && std::env::var_os("BRUH_ART_TIME").is_some() { eprintln!("paisaje {:?} {} µs, {} dibujos, {} piezas", s.spot.area.size, clock.elapsed().as_micros(), s.shown.len(), s.sprites.len()); }
        } }).absolute().top_0().left_0().size_full();
        // Never at nothing: an element that cannot be seen is not drawn, and the middle one is who works out the frame.
        let land = div().absolute().top_0().left_0().size_full().opacity(swap.max(0.01)).child(middle).children(sides);
        let ghost = self.ghost.as_ref().map(|g| {
            let (old, lit) = (g.0.clone(), g.1.clone());
            div().absolute().top_0().left_0().size_full().opacity(1.0 - swap).child(canvas(|_, _, _| {}, move |b: Bounds<Pixels>, _, window, _| { paint(&old, b, window); for &lamp in &lit { light(lamp, window); } }).size_full())
        });
        // The sun and the moon, each as strong as its height: low, it is already in the mist.
        let orbs = [(0, sky::path(false, night).2), (1, sky::path(true, 1.0 - night).2)].map(|(n, level)| {
            let me = me.clone();
            (level > 0.0).then(|| div().absolute().top_0().left_0().size_full().opacity(level).child(canvas(|_, _, _| {}, move |b: Bounds<Pixels>, _, window, cx| if let Some(orb) = me.read(cx).orbs[n].clone() { paint(&[orb], b, window) }).size_full()))
        });
        div().size_full().relative().opacity(come * self.presence.value()).child(land).children(orbs.into_iter().flatten()).children(ghost).child(over).into_any_element()
    }
}
/// A small thing of a theme, square or round.
fn light((at, colour, round): (Bounds<Pixels>, Hsla, bool), window: &mut Window) {
    window.paint_quad(fill(at, colour).corner_radii(if round { at.size.width.min(at.size.height) / 2.0 } else { px(0.0) }));
}
/// Puts the pictures that fall in `clip`, cut to it.
fn paint(all: &[Picture], clip: Bounds<Pixels>, window: &mut Window) {
    for (image, at, part) in all {
        let seen = part.intersect(&clip);
        if seen.size.width > px(0.0) && seen.size.height > px(0.0) { let _ = window.paint_image(seen, *at, Corners::default(), image.clone(), 0, false); }
    }
}

impl Scene {
    /// Where the pet may be, in the world.
    fn ground(&self, step: f32) -> Option<(f32, f32)> {
        let wide = f32::from(self.spot.area.size.width);
        let pad = if self.full { step * BANDS as f32 * 0.6 } else { 12.0 };
        (wide > 0.0).then(|| (pad - wide / 2.0, wide / 2.0 - pet::WIDE - pad))
    }
    /// After a rest the clock stood still: what begins now begins now. Never while it runs, or a moving pointer would hold it.
    fn wake(&mut self) { if self.last.elapsed() > Duration::from_millis(100) { self.last = Instant::now(); } }
    /// The pointer is here, or has gone.
    fn pointed(&mut self, at: Option<Point<Pixels>>) {
        let wide = f32::from(self.spot.area.size.width).max(1.0);
        let lean = match at {
            Some(at) => {
                let (x, d) = (f32::from(at.x) - self.spot.x, f32::from(at.y) - self.spot.y);
                self.wake();
                self.pointer = Some((x, d));
                self.wind.moved(x, d, self.t, Instant::now());
                (x / (wide / 2.0)).clamp(-1.0, 1.0)
            }
            None => { self.pointer = None; self.wind.left(); 0.0 }
        };
        if (lean - self.lean.goal()).abs() > 0.04 { self.lean.to(lean, crate::feel::smooth(0.9)); }
    }
    fn clicked(&mut self, at: Point<Pixels>) {
        let x = f32::from(at.x) - self.spot.x;
        self.wake();
        // Only what is drawn of it is it: the sky over it and the grass beside it call it there.
        let touched = self.over.first().is_some_and(|(image, drawn, _)| { let p = at - drawn.origin; pet::touches(image, p.x.into(), p.y.into()) });
        // A thing of the theme's own takes the click for itself.
        if let Some((land, theme)) = self.set.as_ref().map(|s| (s.style.land, s.style.theme)) && !touched
            && let Some(thing) = theme.theme().touched(&land, x, f32::from(at.y) - self.spot.y) {
            let kept = self.touched.entry(thing).or_insert((0, 0.0));
            *kept = (kept.0 + 1, self.t);
            return;
        }
        self.walker.call(x, touched);
        if touched { self.petted = Some(self.t); return; }
        // Its destination is marked on the ground.
        self.stir = Some((x, -7.0, self.t));
        // A puff that opens both ways from there.
        self.wind.raise(x - 12.0, self.t, -3.5);
        self.wind.raise(x + 12.0, self.t, 3.5);
    }

    /// Back to the land of this size of window, if it was put by.
    fn unpark(&mut self) {
        let full = self.full;
        if self.set.as_ref().is_some_and(|s| s.style.land.full != full) && self.parked.as_ref().is_some_and(|p| p.style.land.full == full) { std::mem::swap(&mut self.set, &mut self.parked); }
    }
    /// The land for this style and as many pieces as the window could show, or what there was while the new one is printed.
    /// A window that changes of height asks once it rests.
    fn want(&mut self, style: &Style, half: i32, cx: &mut Context<Self>) {
        let same = self.set.as_ref().filter(|s| s.style == *style).map(|s| (s.from, s.to));
        if same.is_some_and(|(from, to)| from <= -half && to >= half) || self.making.as_ref().is_some_and(|m| m.0.1 == half && m.0.0 == *style) { return; }
        let wait = same.is_none() && self.set.as_ref().is_some_and(|s| s.style.land.full == style.land.full);
        let (wanted, drawn) = (style.clone(), style.clone());
        let task = cx.spawn(async move |scene, cx| {
            if wait { cx.background_executor().timer(Duration::from_millis(140)).await; }
            let pieces = cx.background_spawn(async move {
                (-half..half).filter(|&at| same.is_none_or(|(from, to)| at < from || at >= to))
                    .flat_map(|at| (0..engrave::LAYERS).map(move |layer| (layer, at)))
                    .filter_map(|(layer, at)| drawn.theme.theme().piece(&drawn, layer, at).map(|p| ((layer, at), p))).collect::<Vec<_>>()
            }).await;
            let _ = scene.update(cx, |s, cx| {
                s.making = None;
                // From day to night the land turns too, instead of blinking; and so from one theme to another.
                let turned = s.set.as_ref().is_some_and(|set| set.style.dark != wanted.dark || set.style.ink != wanted.ink || set.style.theme != wanted.theme);
                if turned && !cx.reduce_motion() { s.ghost = Some((s.shown.clone(), s.lights.clone(), Instant::now())); }
                if let Some(set) = s.set.as_mut().filter(|set| set.style == wanted) {
                    set.pieces.extend(pieces);
                    (set.from, set.to) = (set.from.min(-half), set.to.max(half));
                } else {
                    let new = Set { style: wanted, from: -half, to: half, pieces: pieces.into_iter().collect() };
                    let gone = match s.set.replace(new) {
                        Some(old) if old.style.land.full != s.set.as_ref().is_some_and(|n| n.style.land.full) => s.parked.replace(old),
                        old => old,
                    };
                    for piece in gone.into_iter().flat_map(|g| g.pieces.into_values()) { if s.ghost.is_some() { s.old.push(piece.image) } else { cx.drop_image(piece.image, None) } }
                }
                // Only the first one comes in slowly: another size is the same land.
                s.born.get_or_insert_with(Instant::now);
                cx.notify();
            });
        });
        self.making = Some(((style.clone(), half), task));
    }

    fn sprite(&mut self, which: Sprite, s: &Style) -> Arc<RenderImage> {
        let theme = s.theme.theme();
        self.sprites.entry(which).or_insert_with(|| match which {
            Sprite::Tree(kind, seed, tall) => theme.tree(s, &world::Tree { x: 0.0, root: 0.0, tall: tall as f32, kind, seed }),
            Sprite::Tuft(kind) => theme.tuft(s, kind),
            Sprite::Prop(n) => theme.prop(s, n),
            Sprite::Pet(pet::Pet::Clawd, pose) => portrait::clawd(pose),
            Sprite::Pet(pet::Pet::Codex, pose) => portrait::codex(pose),
            Sprite::Pet(pet::Pet::Roaming(kind), pose) => pet::draw(pet::Style::new(kind, s.ink, s.dark, s.scale as f32), pose),
            Sprite::Orb(night) => theme.orb(s, night),
            Sprite::Cloud(n) => engrave::sky_cloud(s, 41 + 7 * n as i32),
            Sprite::Mist(n) => engrave::mist(s, 151 + 9 * n as i32),
            Sprite::Bird(pose) => engrave::bird(s, pose as usize),
        }).clone()
    }

    /// Works out what this frame shows. Gives back the pictures that are no longer of any use.
    fn lay(&mut self, b: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) -> Vec<Arc<RenderImage>> {
        let mut gone = if self.ghost.is_none() { std::mem::take(&mut self.old) } else { Vec::new() };
        self.orbs = [None, None];
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        self.shown.clear(); self.motes.clear(); self.lights.clear(); self.over.clear(); self.hearts.clear();
        self.spot.area = b;
        if w < 60.0 || h < 60.0 { return gone; }
        self.ink = Look::of(cx).ink;
        let rgba = Rgba::from(self.ink);
        let (ink, dark) = ([rgba.r, rgba.g, rgba.b].map(|v| (v * 255.0).round() as u8), self.ink.l > 0.5);
        let still = cx.reduce_motion();
        let factor = window.scale_factor();
        let scale = factor.round().clamp(1.0, 3.0) as usize;
        // On whole pixels of the screen, or the dots would blur and crawl.
        let snap = |v: f32| (v * factor).round() / factor;
        // The ground runs just over the field, where the pet is seen whole.
        let foot = if let Some(up) = self.ground { h - up } else if self.field.size.height > px(0.0) { f32::from(self.field.origin.y - b.origin.y) - 4.0 } else { h - 110.0 }.clamp(pet::TALL + 8.0, h.max(pet::TALL + 8.0)).round();
        let (left, top) = (f32::from(b.origin.x), f32::from(b.origin.y));
        let (mid, fy) = (snap(left + w / 2.0), snap(top + foot));
        (self.spot.x, self.spot.y) = (mid, fy);
        // The greeting says where it is as it is drawn, after this: the first frame waits for it when empty.
        if !self.reading && self.words.size.width <= px(0.0) && self.waited < 2 { self.waited += 1; cx.notify(); return gone; }
        let eighth = |v: f32| (v / 8.0).round() as i32 * 8;
        let words = if !self.reading && self.words.size.width > px(0.0) { [eighth((f32::from(self.words.size.width) / 2.0).min(290.0)), eighth(f32::from(self.words.origin.y) - top - foot), eighth(f32::from(self.words.size.height))] } else { [0; 3] };
        let chosen = scenery::landscape(cx);
        // Only for the land that changes with it: the others would be printed again for nothing.
        let close = self.full && w < newyear::CLOSE && chosen == Landscape::NewYear;
        let land = Land { close, ..Land::new(self.full, foot) };
        let style = Style { land, dark, ink, scale, theme: chosen, words, len: (((h - foot) / 24.0).ceil() as i32 * 24).max(48) };
        // What is drawn over the land is of the theme whose land is there: a newly chosen one comes in once it is printed.
        let worn = self.set.as_ref().map_or(chosen, |s| s.style.theme);
        let look = Style { theme: worn, ..style.clone() };
        let theme = worn.theme();
        if self.inked != (dark, ink, scale, worn) || self.sprites.len() > 900 { self.inked = (dark, ink, scale, worn); let drained = self.sprites.drain().map(|s| s.1); if self.ghost.is_some() { self.old.extend(drained) } else { gone.extend(drained) } }
        let view = f32::from(window.viewport_size().width);
        // Enough for the chat as wide as the window: the bar going away never finds a piece missing.
        self.want(&style, ((view / 2.0 + 40.0) / TILE as f32).ceil() as i32, cx);

        let t = self.t;
        let lean = if still { 0.0 } else { self.lean.value() };
        // By how much each depth goes against the pointer: very little.
        let shift = |far: f32| (-lean * far).round();
        let fade = band(w, self.full) * BANDS as f32;
        let right = left + w;
        let at = |x: f32, y: f32, wide: f32, high: f32| Bounds::new(point(px(x), px(y)), size(px(wide), px(high)));
        // What is drawn point by point fades at the sides and, in the small chat, at its round corners.
        let rim = self.round.then(|| { let view = window.viewport_size(); let r = stage::geometry::rim(); [r, r, f32::from(view.width) - r, f32::from(view.height) - r, stage::geometry::corner()] });
        let seen = move |x: f32, y: f32| {
            let side = smooth((x - left).min(right - x) / fade);
            let corner = rim.map_or(1.0, |[l, t, r, b, round]| {
                let (dx, dy) = ((l + round - x).max(x - (r - round)).max(0.0), (t + round - y).max(y - (b - round)).max(0.0));
                ((round - 3.0 - dx.hypot(dy)) / 8.0).clamp(0.0, 1.0)
            });
            side * corner
        };
        let mote = |to: &mut Vec<(Bounds<Pixels>, f32)>, x: f32, y: f32, [wide, high]: [f32; 2], level: f32| {
            let level = level * seen(x, y);
            if level > 0.015 { to.push((at(snap(x), snap(y), wide, high), level)); }
        };

        // The sky slides half as much as the land when the chat moves over in its window.
        let sky = (view / 2.0 + mid) / 2.0;
        let mut motes = Vec::with_capacity(320);
        let night = self.night.value();
        // The middle of the moon, for what crosses it.
        let mut moon = None;
        let mut orb = None;
        if night > 0.0 {
            for (x, y, size, level) in sky::stars(t, view, foot, self.full) {
                let level = level * night;
                let (x, y) = (sky + x + shift(5.0), top + y);
                if y < fy - 24.0 && !engrave::under_land(&land, x - mid, y - fy) && !theme.covers(&land, top - fy, x - mid, y - fy) { mote(&mut motes, x, y, size, level * style.quiet(x - mid, y - fy)); }
            }
        }
        let mut shown = Vec::with_capacity(320);
        if self.full {
            if foot > 330.0 {
                let x = (sky + (view * 0.3).min(400.0)).min(right - fade * 0.4 - engrave::ORB / 2.0) + shift(4.0);
                let y = top + 96.0 + (foot * 0.05).round();
                // A winter sun stands lower, where the words leave it room.
                let low = if x - mid - 44.0 > words[0] as f32 { theme.sinks() } else { 0.0 };
                if night > 0.5 { moon = Some((x - mid, y - fy)); }
                orb = Some((x - mid, y - fy + if night > 0.5 { 0.0 } else { low }));
                for (n, gone) in [(0, night), (1, 1.0 - night)] {
                    let (aside, down, level) = sky::path(n == 1, gone);
                    if level <= 0.0 { continue; }
                    let y = y + if n == 0 { low } else { 0.0 };
                    self.orbs[n] = Some(whole(self.sprite(Sprite::Orb(n == 1), &look), at(snap(x + aside - engrave::ORB / 2.0), snap(y + down - engrave::ORB / 2.0), engrave::ORB, engrave::ORB)));
                }
            }
            let [wide, high] = engrave::CLOUD;
            for (which, x, part) in sky::clouds(t, view) {
                let x = snap(sky + x + shift(4.0));
                if x < right && x + wide > left { shown.push(whole(self.sprite(Sprite::Cloud(which as u8), &look), at(x, snap(top + 24.0 + part * foot), wide, high))); }
            }
            if !still && theme.fair() {
                for (x, y, size, level) in sky::rain(t, view, foot) {
                    let (x, y) = (sky + x + shift(4.0), top + y);
                    if !engrave::under_land(&land, x - mid, y - fy) { mote(&mut motes, x, y, size, level * style.quiet(x - mid, y - fy)); }
                }
            }
            if night <= 0.0 && !still && theme.fair() {
                for (x, part, wing) in sky::birds(t, w) {
                    let [wide, high] = engrave::BIRD;
                    shown.push(whole(self.sprite(Sprite::Bird(wing as u8), &look), at(snap(mid + x), snap(top + part * foot + 30.0), wide, high)));
                }
            }
        }
        // Mist lies between two ranges and creeps along; `which` picks the bank.
        let banks: &[(usize, u8, f32, f32)] = if self.full { &[(1, 0, -138.0, 2.4), (2, 1, -74.0, -1.7)] } else { &[(2, 0, -44.0, 1.5)] };
        // The theme's own things for this frame, in the world.
        let cast = {
            let (sprites, wind, touched) = (&mut self.sprites, &self.wind, &self.touched);
            let mut prop = |n: u16| sprites.entry(Sprite::Prop(n)).or_insert_with(|| theme.prop(&look, n)).clone();
            let mut cast = Cast { style: &look, t, night, still, from: left - mid, to: right - mid, top: top - fy, moon, orb, wind, touched, stir: self.stir, prop: &mut prop, shots: Shots::default() };
            theme.cast(&mut cast);
            cast.shots
        };
        let put = |p: &Put| {
            let drawn = at(snap(mid + p.x), fy + p.d, p.wide, p.tall);
            (p.image.clone(), drawn, p.part.map_or(drawn, |[x, d, wide, tall]| at(mid + x, fy + d, wide, tall)))
        };
        for layer in 0..engrave::LAYERS {
            for &(_, which, high, speed) in banks.iter().filter(|b| b.0 == layer) {
                let [wide, tall] = engrave::MIST;
                let mut x = mid + (t * speed + 300.0 * which as f32).rem_euclid(wide) - wide;
                while x > left { x -= wide; }
                let y = snap(fy + high * land.k);
                while x < right {
                    if x + wide > left { shown.push(whole(self.sprite(Sprite::Mist(which), &look), at(snap(x), y, wide, tall))); }
                    x += wide;
                }
            }
            if layer == GROUND {
                // The trees stand on the nearest hill, behind the meadow.
                for tree in theme.trees(&land, left - mid - 24.0, right - mid + 24.0) {
                    let give = (0.35 + 0.65 * (tree.tall / 46.0).min(1.0)) * match tree.kind { Kind::Round => 0.65, Kind::Bare => 0.8, _ => 1.0 };
                    let bend = if still { 0.0 } else { (self.wind.bend(tree.x, t) + wind::breeze(tree.x, t)) * give };
                    let bend = (bend.round() as i32).clamp(-engrave::BEND, engrave::BEND);
                    let wide = 2.0 * engrave::tree_half(tree.kind, tree.tall) as f32;
                    let image = self.sprite(Sprite::Tree(tree.kind, tree.seed, tree.tall as u16), &look);
                    let (x, y) = (snap(mid + shift(1.0) + tree.x - wide / 2.0), fy + tree.root - tree.tall);
                    for (first, rows, by) in engrave::lean(tree.tall as i32, bend) {
                        shown.push((image.clone(), at(x + by as f32, y, wide, tree.tall), at(x + by as f32, y + first as f32, wide, rows as f32)));
                    }
                }
                shown.extend(cast.stands.iter().map(put));
            }
            if let Some(set) = &self.set {
                let off = shift(if layer == GROUND { 0.0 } else { 3.0 - layer as f32 });
                for n in set.from..set.to {
                    let x = mid + off + (n * TILE) as f32;
                    if x >= right || x + TILE as f32 <= left { continue; }
                    if let Some(piece) = set.pieces.get(&(layer, n)) { shown.push(whole(piece.image.clone(), at(x, fy + piece.d as f32, TILE as f32, piece.tall as f32))); }
                }
            }
        }
        for tuft in theme.tufts(&land, left - mid - 10.0, right - mid + 10.0) {
            let bend = if still { 0.0 } else { self.wind.bend(tuft.x, t) * 0.55 + wind::breeze(tuft.x, t) * 1.3 };
            let [wide, high] = engrave::TUFT;
            let image = self.sprite(Sprite::Tuft(tuft.kind), &look);
            let (x, y) = (mid + tuft.x - wide / 2.0, fy + tuft.root - high);
            for (first, rows, by) in engrave::lean(high as i32, (bend.round() as i32).clamp(-4, 4)) {
                shown.push((image.clone(), at(x + by as f32, y, wide, high), at(x + by as f32, y + first as f32, wide, rows as f32)));
            }
        }
        shown.extend(cast.air.iter().map(put));
        if theme.fair() { for (kind, much) in [(true, night), (false, 1.0 - night)] { if much > 0.0 { for (x, d, size, level) in sky::motes(t, kind, self.full) { mote(&mut motes, mid + x, fy + d, size, level * much); } } } }
        for (x, d, size, level) in self.wind.specks(t, theme.fair()) { mote(&mut motes, mid + x, fy + d, size, level); }
        for dot in &cast.dots {
            let (x, y) = (mid + dot.x, fy + dot.d);
            match dot.colour {
                None => mote(&mut motes, x, y, dot.size, dot.level),
                Some(colour) => { let level = dot.level * seen(x, y); if level > 0.015 { self.lights.push((at(snap(x), snap(y), dot.size[0], dot.size[1]), Hsla::from(rgb(colour)).opacity(level), dot.round)); } }
            }
        }
        if let Some((x, from, born)) = self.stir { for (x, d, size, level) in sky::dust(x, from, t - born) { mote(&mut motes, mid + x, fy + d, size, level); } }
        (self.shown, self.motes) = (shown, motes);

        let step = band(w, self.full);
        // While reading an active chat, show only the landscape with no pet.
        if !self.reading && let Some((lo, hi)) = self.ground(step) {
            // Before its first step it has no place yet.
            if self.walker.x.is_nan() { self.walker.step(0.0, lo, hi, None); }
            let x = self.walker.x.clamp(lo, hi.max(lo));
            let y = fy - pet::TALL + 3.0 - self.walker.lift().round();
            let pose = self.walker.pose(t, self.pet);
            // On whole points, or its edges would shimmer.
            let image = self.sprite(Sprite::Pet(self.pet, pose), &look);
            self.over.push(whole(image, at(snap(mid + x.round()), y, pet::WIDE, pet::TALL)));
            if let Some(petted) = self.petted {
                // A small heart goes up from it and fades.
                let ago = (t - petted).max(0.0);
                let level = 0.6 * smooth(ago / 0.12) * smooth((1.3 - ago) / 0.5);
                let (hx, hy) = (mid + x.round() + if pose.right { 50.0 } else { 8.0 } + (ago * 7.0).sin() * 2.0, fy - pet::TALL - 13.0 - 22.0 * crate::feel::ease_out((ago / 1.3).min(1.0)));
                for (row, bits) in [0b0110110u8, 0b1111111, 0b1111111, 0b0111110, 0b0011100, 0b0001000].into_iter().enumerate() {
                    for col in 0..7 { if bits & (0b1000000 >> col) != 0 { self.hearts.push((at(snap(hx) + col as f32 * 1.5, snap(hy) + row as f32 * 1.5, 1.5, 1.5), level * seen(hx, hy).max(0.3))); } }
                }
            }
        }
        // After the pet, which is the first of `over`: what flies high over the sun and the moon.
        self.over.extend(cast.sky.iter().map(put));
        gone
    }
}
