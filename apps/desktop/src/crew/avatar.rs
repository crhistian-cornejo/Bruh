//! Bruh's head in the colours of an agent (`Tone` and `AgentFace` of `Dither.swift`), drawn once by the same renderer in a thread
//! of its own and kept at the size it is shown.
use super::solid::{self, Stand};
use crate::{look::*, room::Room, typing::controls};
use bruh_core::{crew::Profile, model::Client};
use bruh_figure::{Figure, Mood, Palette, Pose, Renderer, Shape, rest, work};
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::*, *};
use std::{cell::Cell, collections::{HashMap, HashSet, VecDeque}, rc::Rc, sync::Arc, time::{Duration, Instant}};

/// The hues of the first ten; then each is moved a little, and after thirty they go by the golden angle.
const HUES: [f32; 10] = [0.60, 0.07, 0.38, 0.91, 0.74, 0.145, 0.49, 0.0, 0.27, 0.82];
/// Tone, mood and pixels of side. A gesture has over its mood the mark of `RESTS` and which one it is.
type Key = (usize, u8, u32);
const RESTS: u8 = 0x80;
fn resting(key: Key, kind: usize) -> Key { (key.0, RESTS | (kind as u8) << 5 | key.1, key.2) }
fn gesture(key: Key) -> Option<usize> { (key.1 & RESTS != 0).then_some((key.1 >> 5 & 3) as usize) }
/// The frames of a face at work, one for each beat of what is small (`scenery::beat`).
const FRAMES: usize = 96;
/// The ones of a gesture at rest, at that same pace.
const SOME: usize = (rest::LONG * 24.0) as usize;
/// How much the picture of a face goes out of its place at each side, so that no ear is cut.
const ROOM: f32 = 0.1;
/// The pixels of side of that picture, for a face of `side`.
fn wide(side: u32) -> u32 { (side as f32 * (1.0 + 2.0 * ROOM)).round() as u32 }
/// A loop weighs a megabyte or two: one that nobody has looked at for this long is let go.
const KEPT: Duration = Duration::from_secs(45);

#[derive(Default)]
pub struct Faces {
    made: HashMap<Key, Arc<RenderImage>>, asked: HashSet<Key>, ask: Option<std::sync::mpsc::Sender<(Key, Mood)>>,
    /// The ones at work, with when each was last drawn.
    loops: HashMap<Key, (Arc<RenderImage>, Rc<Cell<Instant>>)>,
    /// When the pointer came over each one: it answers with a gesture.
    poked: HashMap<usize, Instant>,
    /// Where the turn of each cover of a group was last seen, and when.
    pub turns: HashMap<String, Rc<Cell<Option<(f32, Instant)>>>>,
}

/// How an agent looks, in one number, so that it goes wherever its tone went: the tone, a thousand for each place of its silhouette
/// in `SHAPES` and a hundred thousand for each of its colour in `SKINS`, both counted from one. Without them, the ones of its tone.
/// Ten millions for each place of a geometric body in `solid::NAMES`, which goes instead of the silhouette.
pub fn guise(p: &Profile) -> usize {
    let shape = offered().position(|(key, _)| key == p.shape).map_or(0, |at| at + 1);
    with_portrait(dressed(p.tone.unwrap_or(0), shape, p.skin.filter(|s| *s < SKINS.len()).map_or(0, |s| s + 1)), p.portrait)
}
/// `shape` counts, from one, in the order of `offered`.
pub fn dressed(tone: usize, shape: usize, skin: usize) -> usize {
    let (head, solid) = if shape > SHAPES.len() { (0, shape - SHAPES.len()) } else { (shape, 0) };
    tone % 1000 + 1000 * head + 100_000 * skin + 10_000_000 * solid
}
/// Every body an agent may have, by its key and its name: the heads and, after them, the geometric ones.
pub fn offered() -> impl Iterator<Item = (&'static str, &'static str)> { SHAPES.iter().map(|s| (s.key(), s.title())).chain(solid::NAMES) }
/// Its place in `offered`, also for who chose none.
pub fn worn(n: usize) -> usize { geometry(n).map_or_else(|| SHAPES.iter().position(|s| *s == stance(n).0).unwrap_or(0), |at| SHAPES.len() + at) }
fn geometry(n: usize) -> Option<usize> { (n / 10_000_000).checked_sub(1).filter(|at| *at < solid::NAMES.len()) }
/// The place of its colour in `SKINS`, counted from one; zero is the one of its tone.
pub fn skin_of(n: usize) -> usize { n / 100_000 % 100 }
/// What an agent may be given. The ears go last: they are the ones of Bruh, and nobody has them without being asked.
pub const SHAPES: [Shape; 6] = [Shape::Lock, Shape::Stone, Shape::Bear, Shape::Rabbit, Shape::Antenna, Shape::Ears];
/// The ten hues by their names, and three of the palettes of Bruh with the one of ink.
pub const SKINS: [&str; 14] = [mark!("Azul"), mark!("Naranja"), mark!("Verde"), mark!("Rosa"), mark!("Violeta"), mark!("Amarillo"), mark!("Turquesa"), mark!("Rojo"), mark!("Lima"), mark!("Magenta"), mark!("Océano"), mark!("Aurora"), mark!("Bosque"), mark!("Tinta")];
const LOOKS: [([u32; 7], f32, f32); 4] = [
    ([0xe9faff, 0x889af9, 0x6853ef, 0x308dff, 0x50f5eb, 0x7467ec, 0xc8faff], 0.66, 1.0),
    ([0xffefbd, 0xffb873, 0xff5478, 0xb34ae7, 0x813dff, 0xfa85d8, 0xffdfad], 0.93, 1.0),
    ([0xe4ffd8, 0x5ce2b5, 0x16b1aa, 0x2ee385, 0xe0ff77, 0x368a87, 0x95fcdc], 0.45, 1.0),
    ([0x8a8698, 0x34313f, 0x1d1b25, 0x131119, 0x0b0a10, 0x4a4658, 0x2a2734], 0.70, 0.12),
];
fn look(n: usize) -> Option<&'static ([u32; 7], f32, f32)> { skin_of(n).checked_sub(11).and_then(|i| LOOKS.get(i)) }

fn parts(n: usize) -> (f32, f32, f32) {
    let n = match skin_of(n) { 0 => n % 1000, skin => skin - 1 };
    let band = n / 10;
    let hue = if band < 3 { HUES[n % 10] + band as f32 * 0.033 } else { (n as f32 * 0.61803).fract() };
    (hue, [1.0, 0.76, 0.92][band % 3], [1.0, 1.0, 0.62][band % 3])
}
/// Hue, saturation and brightness as 0xRRGGBB.
pub fn hsb(h: f32, s: f32, b: f32) -> u32 {
    let h = h.rem_euclid(1.0) * 6.0;
    let (i, f) = (h.floor(), h - h.floor());
    let (p, q, t) = (b * (1.0 - s), b * (1.0 - s * f), b * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as u32 % 6 { 0 => (b, t, p), 1 => (q, b, p), 2 => (p, b, t), 3 => (p, q, b), 4 => (t, p, b), _ => (b, p, q) };
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    byte(r) << 16 | byte(g) << 8 | byte(b)
}
pub fn colors(n: usize) -> [u32; 7] {
    if let Some(l) = look(n) { return l.0; }
    let (hue, depth, wash) = parts(n);
    [(0.0, 0.14, 1.0), (-0.02, 0.52, 0.98), (0.0, 0.78, 0.94), (0.035, 0.66, 1.0), (0.07, 0.36, 1.0), (-0.05, 0.64, 0.84), (0.05, 0.20, 1.0)]
        .map(|(shift, sat, light)| hsb(hue + shift, sat * wash, light * depth))
}
/// The light ones, from yellow to sky, have dark eyes.
pub fn pale(n: usize) -> bool { look(n).is_none() && (0.11..0.56).contains(&parts(n).0) }
/// The same for its face.
pub fn skin(n: usize) -> Palette { if pale(n) { bruh_figure::light(colors(n)) } else { bruh_figure::rgb(colors(n)) } }
// The unused ten-thousands digit carries the resting portrait without changing the colour or silhouette.
const PORTRAITS: [(Mood, [f32; 2], f32); 9] = [
    (Mood::Curious,   [0.63, -0.22], -0.19),
    (Mood::Listening, [-0.38, 0.28],  0.13),
    (Mood::Warm,      [0.16, -0.55],  0.21),
    (Mood::Unsure,    [-0.62,-0.36], -0.11),
    (Mood::Calm,      [0.48,  0.42],  0.04),
    (Mood::Delighted, [-0.20,-0.42], -0.24),
    (Mood::Angry,     [0.66,  0.04],  0.16),
    (Mood::Startled,  [-0.55, 0.02], -0.05),
    (Mood::Deflated,  [0.04,  0.38],  0.09),
];
pub fn with_portrait(n: usize, id: u8) -> usize {
    if usize::from(id) <= PORTRAITS.len() { n + usize::from(id) * 10_000 } else { n }
}
fn preset(n: usize) -> Option<(Mood, [f32; 2], f32)> {
    PORTRAITS.get((n / 10_000 % 10).checked_sub(1)?).copied()
}

/// How an agent stands: its own silhouette, and its own way of looking and of leaning its head. The ears are only of Bruh.
pub fn stance(n: usize) -> (Shape, [f32; 2], f32) {
    let preset = preset(n);
    let (chosen, n) = ((n / 1000 % 10).checked_sub(1).and_then(|i| SHAPES.get(i)), n % 1000);
    // Five silhouettes against ten hues: the second round begins one further, so that nobody repeats both.
    let shape = Shape::TEAM[(n + n / 5) % 5];
    if let Some((_, gaze, tilt)) = preset { return (chosen.copied().unwrap_or(shape), gaze, tilt); }
    let (x, y, tilt) = [(-0.55, -0.10, 0.10), (0.55, 0.05, -0.06), (0.10, -0.55, 0.16), (-0.35, 0.40, -0.14), (0.50, -0.40, -0.12), (0.0, 0.10, 0.18), (-0.60, 0.15, 0.0)][n % 7];
    (chosen.copied().unwrap_or(shape), [x, y], tilt)
}
/// The pose of an agent, only its head.
pub fn pose(n: usize, mood: Mood) -> Pose {
    let (shape, look, tilt) = stance(n);
    let mood = if matches!(mood, Mood::Warm | Mood::Calm) { preset(n).map_or(mood, |p| p.0) } else { mood };
    Pose { mood, head: true, shape, look, tilt, palette: skin(n), adaptive: false, ..Pose::default() }
}
/// The colours of an agent as the phone hears them: over the first goes the number of its silhouette, where nobody looked before, so
/// that a phone of another day still paints the seven.
pub fn told(n: usize) -> Vec<u32> {
    let mut all = colors(n).to_vec();
    all[0] |= (stance(n).0.crest() as u32) << 24;
    all
}
/// The colour of an agent, for what is not its face.
pub fn plain(n: usize) -> Hsla { rgb(colors(n)[2]).into() }
/// Three tonal stops from the agent's own palette, calibrated for a subtle solid grain wash on card hover.
pub fn wash_stops(n: usize, dark: bool) -> [[f32; 3]; 3] {
    let raw = colors(n);
    let pick = if dark { [raw[1], raw[2], raw[5]] } else { [raw[2], raw[3], raw[5]] };
    pick.map(|hex| [((hex >> 16) & 255) as f32 / 255.0, ((hex >> 8) & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0])
}
/// The same, to draw with over the ground of the window.
pub fn ink(n: usize, cx: &App) -> Hsla {
    let (hue, full) = look(n).map_or((parts(n).0, 1.0), |l| (l.1, l.2));
    rgb(if dark(cx) { hsb(hue, 0.70 * full, 0.96) } else { hsb(hue, 0.84 * full, 0.66) }).into()
}
pub fn dark(cx: &App) -> bool { Look::of(cx).ink.l > 0.5 }

pub(super) fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let (ask, asked) = std::sync::mpsc::channel::<(Key, Mood)>();
    let (done, mut drawn) = mpsc::unbounded::<(Key, Vec<Vec<u8>>)>();
    let made = std::thread::Builder::new().name("caras de los agentes".into()).spawn(move || {
        let mut renderer = None;
        // Faces are asked for all at once, and a loop is a hundred drawings: the still ones go before, also in the middle of one.
        let (mut still, mut moving) = (VecDeque::<(Key, Mood)>::new(), VecDeque::<Labour>::new());
        loop {
            if still.is_empty() && moving.is_empty() { match asked.recv() { Ok(one) => still.push_back(one), Err(_) => return } }
            still.extend(asked.try_iter());
            if renderer.is_none() { renderer = Renderer::new().ok(); }
            let Some(renderer) = &mut renderer else { still.clear(); moving.clear(); continue };
            if let Some((key, mood)) = still.pop_front() {
                if let Some(kind) = gesture(key) { moving.push_back(Labour::rest(key, mood, kind)); continue; }
                if let Some(picture) = draw(renderer, key, mood) && done.unbounded_send((key, vec![picture])).is_err() { return; }
                if mood == Mood::Thinking { moving.push_back(Labour::new(key)); }
            } else if let Some(mut one) = moving.pop_front() {
                match one.step(renderer) {
                    Some(true) => if done.unbounded_send((one.key, one.drawn)).is_err() { return; },
                    Some(false) => moving.push_front(one),
                    None => {}
                }
            }
        }
    });
    if made.is_err() { return; }
    room.parts.crew.faces.ask = Some(ask);
    cx.spawn_in(window, async move |this, cx| while let Some((key, bytes)) = drawn.next().await {
        let shown = this.update(cx, |room, cx| {
            let frames: Vec<image::Frame> = bytes.into_iter().filter_map(|b| image::RgbaImage::from_raw(wide(key.2), wide(key.2), b)).map(image::Frame::new).collect();
            let faces = &mut room.parts.crew.faces;
            match frames.len() {
                0 => return,
                1 => { faces.made.insert(key, Arc::new(RenderImage::new(frames))); }
                _ => { faces.loops.insert(key, (Arc::new(RenderImage::new(frames)), Rc::new(Cell::new(Instant::now())))); }
            }
            cx.notify();
        });
        if shown.is_err() { return; }
    }).detach();
}

fn draw(renderer: &mut Renderer, (tone, _, side): Key, mood: Mood) -> Option<Vec<u8>> {
    let pose = pose(tone, mood);
    if let Some(form) = geometry(tone) { return outline(form, tone, pose.mood, solid::still(&pose), side, None); }
    let mut figure = Figure::new();
    for _ in 0..60 { figure.advance(&pose, 1.0 / 60.0); }
    portrait(renderer, figure.uniforms(), side, None)
}
enum Poses { Head(Vec<bruh_figure::Uniforms>), Solid(usize, Mood, Vec<Stand>) }
/// The whole turn of a face at work, drawn one frame after another.
struct Labour { key: Key, poses: Poses, drawn: Vec<Vec<u8>>, shines: bool }
impl Labour {
    fn new(key: Key) -> Labour { Labour { key, poses: { let pose = pose(key.0, Mood::Thinking); match geometry(key.0) { Some(form) => Poses::Solid(form, pose.mood, solid::working(&pose, FRAMES)), None => Poses::Head(work::frames(&pose, FRAMES)) } }, drawn: vec![], shines: true } }
    fn rest(key: Key, mood: Mood, kind: usize) -> Labour { Labour { key, poses: { let pose = pose(key.0, mood); match geometry(key.0) { Some(form) => Poses::Solid(form, pose.mood, solid::resting(&pose, kind, SOME)), None => Poses::Head(rest::frames(&pose, kind, SOME)) } }, drawn: vec![], shines: false } }
    /// Draws one more and says whether it was the last. Nothing when it cannot be drawn.
    fn step(&mut self, renderer: &mut Renderer) -> Option<bool> {
        let n = self.drawn.len();
        let light = self.shines.then(|| work::shine(n as f32 / FRAMES as f32));
        let (one, all) = match &self.poses {
            Poses::Head(all) => (portrait(renderer, &all[n], self.key.2, light)?, all.len()),
            Poses::Solid(form, mood, all) => (outline(*form, self.key.0, *mood, all[n], self.key.2, light)?, all.len()),
        };
        self.drawn.push(one);
        Some(self.drawn.len() == all)
    }
}
/// A soft band of light across the head, leaning as the one of the words that shine. The colours are multiplied by their alpha, so
/// what is outside of the head stays out.
fn glint(pixels: &mut [u8], side: u32, (at, force): (f32, f32)) {
    if force < 0.01 { return; }
    for (n, p) in pixels.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((n as u32 % side) as f32 / side as f32, (n as u32 / side) as f32 / side as f32);
        let away = (x + (y - 0.5) * 0.45 - at) / 0.17;
        let light = 0.42 * force * (-away * away).exp();
        for c in 0..3 { p[c] = (p[c] as f32 + (p[3].saturating_sub(p[c])) as f32 * light).round() as u8; }
    }
}
fn portrait(renderer: &mut Renderer, uniforms: &bruh_figure::Uniforms, side: u32, light: Option<(f32, f32)>) -> Option<Vec<u8>> {
    let (w, h) = (320u32, 336u32);
    let bytes = renderer.render(uniforms, w, h).ok()?;
    // The head is 88 points wide on a 160 point canvas. Around it goes the room its ears need when it leans.
    let whole = image::RgbaImage::from_raw(w, h, bytes)?;
    let (cut, side) = (240, wide(side));
    let head = image::imageops::crop_imm(&whole, (w - cut) / 2, (h - cut) / 2, cut, cut).to_image();
    // Shrunk while still multiplied by their alpha, or the edges get a dark rim.
    let mut small = image::imageops::resize(&head, side, side, image::imageops::FilterType::Lanczos3).into_raw();
    if let Some(light) = light { glint(&mut small, side, light); }
    crate::face::straight(&mut small);
    Some(small)
}

/// The same picture for a geometric body. Under these pixels there is no room for its eyes as they are, and they grow.
fn outline(form: usize, tone: usize, mood: Mood, stand: Stand, side: u32, light: Option<(f32, f32)>) -> Option<Vec<u8>> {
    let small = side < 68;
    let side = wide(side);
    let mut bytes = solid::picture(form, colors(tone), pale(tone), mood, stand, side, small)?;
    if let Some(light) = light { glint(&mut bytes, side, light); }
    crate::face::straight(&mut bytes);
    Some(bytes)
}

/// How a face is painted where it is told, at the moment it is. It asks by itself to be drawn again when it moves.
pub type Drawn = Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App)>;
fn placed(face: Drawn) -> impl IntoElement { canvas(|_, _, _| {}, move |b, _, window, cx| face(b, window, cx)).size_full() }

/// The loop of a face at work, at the moment all of them share. It asks for its next frame only while it is painted.
fn working(frames: Arc<RenderImage>, seen: Rc<Cell<Instant>>) -> Drawn {
    Rc::new(move |b, window, cx| {
        seen.set(Instant::now());
        let at = (crate::scenery::beat::turn(work::TURN as f64) * FRAMES as f32) as usize % FRAMES;
        let _ = window.paint_image(b, b, Corners::default(), frames.clone(), at, false);
        crate::speech::beat(24, window, cx);
    })
}

/// A face with nothing to do: its still picture, and now and then one of its gestures. While it is still nothing is drawn: it only
/// asks to be looked at again when the next one begins.
fn alive(tone: usize, still: Arc<RenderImage>, loops: [(usize, Arc<RenderImage>); 2], poked: Option<Instant>) -> Drawn {
    Rc::new(move |b, window, cx| {
        let answers = poked.map(|at| at.elapsed().as_secs_f32() / rest::LONG).filter(|t| *t < 1.0).map(|t| (rest::own(tone)[1], t));
        // Behind other windows it is still. Coming back to the front draws the window, and from there it goes on.
        let now = match answers { Some(now) => Ok(now), None if in_front(window) && !bruh_ui::beat::sparing() => rest::at(tone, bruh_ui::beat::clock()), None => Err(rest::ROUND) };
        match now {
            Ok((kind, t)) => {
                let g = rest::gesture(kind, t, [0.0; 2]);
                let (w, h) = (b.size.width * (1.0 + g.squash), b.size.height * (1.0 - g.squash));
                // It is squashed against its foot, which is where the head ends and not where the picture does.
                let foot = b.bottom() - b.size.height * (ROOM / (1.0 + 2.0 * ROOM)) * g.squash - b.size.height * g.up;
                let at = Bounds::new(point(b.center().x - w / 2.0, foot - h), size(w, h));
                let frames = &loops[usize::from(loops[0].0 != kind)].1;
                let _ = window.paint_image(at, at, Corners::default(), frames.clone(), (t * SOME as f32) as usize % SOME, false);
                crate::speech::beat(24, window, cx);
            }
            Err(wait) => {
                let _ = window.paint_image(b, b, Corners::default(), still.clone(), 0, false);
                if in_front(window) { bruh_ui::beat::later(wait, window, cx); }
            }
        }
    })
}
/// The window of the scripts is never in front, and there it is as if it were.
pub fn in_front(window: &Window) -> bool { cfg!(feature = "puppet") || window.is_window_active() }
/// The pointer is over an agent, or it has just ended something: it hops, once.
pub fn poke(room: &mut Room, tone: usize) {
    let poked = &mut room.parts.crew.faces.poked;
    poked.retain(|_, at| at.elapsed().as_secs_f32() < rest::LONG);
    poked.entry(tone).or_insert_with(Instant::now);
}

/// The picture of a face, asked for if there is none yet. While a new mood is drawn the one it had stays, so it does not blink into a dot.
fn still(room: &mut Room, tone: usize, mood: Mood, size: f32, window: &Window) -> (Key, Option<Arc<RenderImage>>) {
    let key = (tone, mood as u8, ((size * window.scale_factor()).round() as u32).max(1));
    let faces = &mut room.parts.crew.faces;
    let picture = faces.made.get(&key).cloned();
    if picture.is_none() && faces.asked.insert(key) { if let Some(ask) = &faces.ask { let _ = ask.send((key, mood)); } }
    (key, picture.or_else(|| faces.made.iter().find(|(k, _)| k.0 == key.0 && k.2 == key.2).map(|(_, p)| p.clone())))
}

/// How big a face is in the middle of the words.
const IN_WORDS: f32 = 15.0;
/// The air of the pill of a name: before its face, between the face and the name, and after the name.
const PILL: [f32; 3] = [5.0, 5.0, 10.0];
/// The highest a pill is, however high its row.
const HIGH: f32 = 22.0;
/// The ground and the edge of that pill, in the colour of the agent.
fn coat(tone: usize, strong: bool, cx: &App) -> (Hsla, Hsla) {
    let ink = ink(tone, cx);
    let (ground, edge) = if dark(cx) { (0.24, 0.62) } else { (0.13, 0.46) };
    (ink.opacity(if strong { ground + 0.16 } else { ground }), ink.opacity(if strong { 0.95 } else { edge }))
}
/// An agent named in some words: which ones, «@» and all, and its face.
#[derive(Clone)]
pub struct Named { pub range: std::ops::Range<usize>, tone: usize, picture: Option<Arc<RenderImage>>, /** It is not an agent but the image of that number, with its own picture. */ image: Option<usize> }
impl Named {
    pub fn new(room: &mut Room, range: std::ops::Range<usize>, tone: usize, window: &Window) -> Named { let picture = still(room, tone, Mood::Warm, IN_WORDS, window).1; Named { range, tone, picture, image: None } }
    /// One of the images that go with the message.
    pub fn image(range: std::ops::Range<usize>, number: usize, picture: Option<Arc<RenderImage>>) -> Named { Named { range, tone: 0, picture, image: Some(number) } }
    /// The ground and the edge of its pill, and how round it is when it is `high`.
    fn coat(&self, strong: bool, high: f32, cx: &App) -> (Hsla, Hsla, f32) {
        if self.image.is_some() { let ink = Look::of(cx).ink; return (ink.opacity(if strong { 0.2 } else { 0.08 }), ink.opacity(if strong { 0.5 } else { 0.0 }), 6.0); }
        let (ground, edge) = coat(self.tone, strong, cx);
        (ground, edge, high / 2.0)
    }
    /// The «@», which gives its place to the face.
    pub fn at(&self) -> std::ops::Range<usize> { self.range.start..self.range.start + 1 }
    /// Whether it is painted as that one.
    pub fn same(&self, other: &Named) -> bool { self.tone == other.tone && self.image == other.image && self.picture.as_ref().map(|p| p.id) == other.picture.as_ref().map(|p| p.id) }
    /// How the field knows its piece.
    pub fn id(&self) -> String { match self.image { Some(n) => format!("image {n}"), None => format!("agent {}", self.tone) } }
    /// The room its pill needs in a line: from its edge to the name, and after the name.
    pub fn room() -> (f32, f32) { (PILL[0] + IN_WORDS + PILL[1], PILL[2]) }
    /// Its pill under the words of a line, which already have that room, with the face at its start. One for each row it takes.
    pub fn paint(&self, rows: &[Bounds<Pixels>], light: f32, window: &mut Window, cx: &App) {
        for (n, row) in rows.iter().enumerate() {
            // A point less than its row, so that two of them, one over the other, do not touch.
            let high = (f32::from(row.size.height) - 1.0).min(HIGH);
            let pill = Bounds::new(point(row.origin.x, row.center().y - px(high / 2.0)), size(row.size.width, px(high)));
            let (ground, edge, round) = self.coat(false, high, cx);
            window.paint_quad(quad(pill, px(round), ground.opacity(light), px(1.0), edge.opacity(light), BorderStyle::Solid));
            if n > 0 || light < 0.5 { continue; }
            let side = IN_WORDS.min(high - 3.0);
            let middle = point(row.origin.x + px(PILL[0] + IN_WORDS / 2.0), row.center().y);
            match &self.picture {
                // It fills its square, as in the tray.
                Some(p) if self.image.is_some() => {
                    let (seat, whole) = (Bounds::centered_at(middle, size(px(side), px(side))), p.size(0));
                    let (w, h) = (whole.width.0.max(1) as f32, whole.height.0.max(1) as f32);
                    let _ = window.paint_image(seat, Bounds::centered_at(middle, size(px(side * (w / h).max(1.0)), px(side * (h / w).max(1.0)))), Corners::all(px(3.0)), p.clone(), 0, false);
                }
                None if self.image.is_some() => window.paint_quad(fill(Bounds::centered_at(middle, size(px(side), px(side))), Look::of(cx).ink.opacity(0.14)).corner_radii(px(3.0))),
                Some(p) => { let side = px(side * (1.0 + 2.0 * ROOM)); let face = Bounds::centered_at(middle, size(side, side)); let _ = window.paint_image(face, face, Corners::default(), p.clone(), 0, false); }
                None => { let dot = Bounds::centered_at(middle, size(px(side - 3.0), px(side - 3.0))); window.paint_quad(fill(dot, plain(self.tone)).corner_radii(px(side / 2.0))); }
            }
        }
    }
    /// The same pill as a piece of the field, `high` as its row and never wider than `most`.
    pub fn chip(&self, name: SharedString, chosen: bool, high: Pixels, most: Pixels, cx: &App) -> AnyElement {
        let (ground, edge, round) = self.coat(chosen, f32::from((high - px(1.0)).min(px(HIGH))), cx);
        let out = px(-IN_WORDS * ROOM);
        let face = match &self.picture {
            Some(p) if self.image.is_some() => div().size_full().child(img(ImageSource::Render(p.clone())).size_full().rounded(px(3.0)).object_fit(ObjectFit::Cover)),
            None if self.image.is_some() => div().size_full().rounded(px(3.0)).bg(Look::of(cx).ink.opacity(0.14)),
            Some(p) => div().absolute().top(out).bottom(out).left(out).right(out).child(img(ImageSource::Render(p.clone())).size_full()),
            None => div().size_full().rounded_full().bg(plain(self.tone)),
        };
        let pill = div().h((high - px(1.0)).min(px(HIGH))).max_w(most).pl(px(PILL[0] - 1.0)).pr(px(PILL[2] - 1.0)).flex().items_center().gap(px(PILL[1])).rounded(px(round)).bg(ground).border_1().border_color(edge)
            .font_weight(FontWeight::MEDIUM).text_color(Look::of(cx).ink)
            .child(div().relative().flex_none().size(px(IN_WORDS)).child(face)).child(div().min_w_0().truncate().child(name));
        div().h(high).flex().items_center().child(pill).into_any_element()
    }
}

/// The face of an agent at `size` points, with the mark of its client when it is given.
pub fn face(room: &mut Room, tone: usize, mood: Mood, size: f32, client: Option<Client>, window: &mut Window, cx: &mut Context<Room>) -> AnyElement { shown(room, tone, mood, size, client, false, window, cx) }
/// The same where the agent is somebody and not the mark of what it said: at rest it moves now and then.
pub fn lively(room: &mut Room, tone: usize, mood: Mood, size: f32, client: Option<Client>, window: &mut Window, cx: &mut Context<Room>) -> AnyElement { shown(room, tone, mood, size, client, true, window, cx) }
#[allow(clippy::too_many_arguments)]
fn shown(room: &mut Room, tone: usize, mood: Mood, size: f32, client: Option<Client>, lives: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let face = drawn(room, tone, mood, size, lives, window, cx);
    let ground = crate::look::ground(&Look::of(cx));
    let badge = client.map(|c| {
        let (logo, pad) = (size * 0.30, size * 0.055);
        div().absolute().right(px(-size * 0.12)).bottom(px(-size * 0.08)).size(px(logo + pad * 2.0)).rounded_full().bg(ground).flex().items_center().justify_center().child(controls::logo(c, logo))
    });
    let out = px(-size * ROOM);
    div().relative().size(px(size)).flex_none().child(div().absolute().top(out).bottom(out).left(out).right(out).child(placed(face))).children(badge).into_any_element()
}
/// The same drawn for `made` points and seen at `size`. While it moves only the layer over its column is drawn (`spark`), so nothing else
/// goes over it.
pub fn sized(room: &mut Room, tone: usize, mood: Mood, made: f32, size: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let face = drawn(room, tone, mood, made, true, window, cx);
    let out = px(-size * ROOM);
    div().relative().size(px(size)).flex_none().child(div().absolute().top(out).bottom(out).left(out).right(out).child(
        canvas(|_, _, _| {}, move |b, _, window, cx| crate::pane::spark::paint(b, window, cx, move |b, window, cx| face(b, window, cx))).size_full())).into_any_element()
}
/// Asks for the still picture of a face that will be wanted, and says whether it is there.
pub fn ready(room: &mut Room, tone: usize, mood: Mood, size: f32, window: &Window) -> bool { let (key, _) = still(room, tone, mood, size, window); room.parts.crew.faces.made.contains_key(&key) }
/// The place its picture takes, for a face of `size` with its middle there.
pub fn around(middle: Point<Pixels>, size: f32) -> Bounds<Pixels> { let side = px(size * (1.0 + 2.0 * ROOM)); Bounds::centered_at(middle, size_of(side)) }
/// The same face without a place of its own, for who paints several and moves them (`bands::cover`).
#[allow(clippy::too_many_arguments)]
pub fn drawn(room: &mut Room, tone: usize, mood: Mood, size: f32, lives: bool, window: &mut Window, cx: &mut Context<Room>) -> Drawn {
    let (key, picture) = still(room, tone, mood, size, window);
    let faces = &mut room.parts.crew.faces;
    // At work it moves, unless who looks asked for less of that.
    let busy = (mood == Mood::Thinking && !cx.reduce_motion()).then(|| faces.loops.get(&key).cloned()).flatten();
    if let Some((_, seen)) = &busy { seen.set(Instant::now()); }
    let idle = if lives && matches!(mood, Mood::Calm | Mood::Warm) && faces.made.contains_key(&key) && !cx.reduce_motion() {
        let both = rest::own(tone).map(|kind| {
            let key = resting(key, kind);
            let one = faces.loops.get(&key).cloned();
            match &one { Some((_, seen)) => seen.set(Instant::now()), None => if faces.asked.insert(key) { if let Some(ask) = &faces.ask { let _ = ask.send((key, mood)); } } }
            one.map(|(frames, _)| (kind, frames))
        });
        match both { [Some(a), Some(b)] => Some(([a, b], faces.poked.get(&tone).copied())), _ => None }
    } else { None };
    let old: Vec<Key> = faces.loops.iter().filter(|(_, l)| l.1.get().elapsed() > KEPT).map(|(k, _)| *k).collect();
    for k in old { faces.asked.remove(&k); if let Some((frames, _)) = faces.loops.remove(&k) { cx.drop_image(frames, Some(window)); } }
    match (busy, picture) {
        (Some((frames, seen)), _) => working(frames, seen),
        (None, Some(p)) => match idle { Some((loops, poked)) => alive(tone, p, loops, poked), None => Rc::new(move |b, window, _| { let _ = window.paint_image(b, b, Corners::default(), p.clone(), 0, false); }) },
        // Not drawn yet: a dot of its colour, as big as the head.
        (None, None) => Rc::new(move |b, window, _| { let head = b.size.width / (1.0 + 2.0 * ROOM); window.paint_quad(fill(Bounds::centered_at(b.center(), size_of(head)), plain(tone)).corner_radii(head / 2.0)); }),
    }
}
fn size_of(side: Pixels) -> Size<Pixels> { size(side, side) }

#[cfg(test)]
mod tests {
    /// How long a loop takes, for whoever changes it: `cargo test --release -p bruh-native a_loop -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs the graphics card"]
    fn a_loop_is_drawn_in_no_time() {
        let mut renderer = bruh_figure::Renderer::new().unwrap();
        let from = std::time::Instant::now();
        let mut one = super::Labour::new((4, 0, 80));
        while !one.step(&mut renderer).unwrap() {}
        eprintln!("{} frames in {:?}", one.drawn.len(), from.elapsed());
        assert!(one.drawn.len() == super::FRAMES && one.drawn[0] != one.drawn[48]);
    }
    /// A gesture begins and ends in the still picture, or the face would jump each time.
    #[test]
    #[ignore = "needs the graphics card"]
    fn a_gesture_begins_as_the_still_picture() {
        let mut renderer = bruh_figure::Renderer::new().unwrap();
        for tone in 0..6 { for kind in 0..bruh_figure::rest::KINDS {
            let key = (tone, bruh_figure::Mood::Calm as u8, 86);
            let still = super::draw(&mut renderer, key, bruh_figure::Mood::Calm).unwrap();
            let mut one = super::Labour::rest(super::resting(key, kind), bruh_figure::Mood::Calm, kind);
            while !one.step(&mut renderer).unwrap() {}
            let away = |a: &[u8]| a.iter().zip(&still).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>() as f64 / still.len() as f64;
            assert!(away(&one.drawn[0]) < 0.6 && away(one.drawn.last().unwrap()) < 2.5, "{tone} {kind}: {} {}", away(&one.drawn[0]), away(one.drawn.last().unwrap()));
            assert!(one.drawn.len() == super::SOME && one.drawn.iter().any(|d| away(d) > 2.0), "{tone} {kind}");
        } }
    }
    #[test]
    fn a_gesture_has_a_place_of_its_own() {
        for kind in 0..bruh_figure::rest::KINDS {
            for mood in [bruh_figure::Mood::Calm, bruh_figure::Mood::Warm] {
                let key = (7, mood as u8, 64);
                assert!(super::gesture(key).is_none() && super::gesture(super::resting(key, kind)) == Some(kind));
            }
        }
        assert!((bruh_figure::Mood::Thinking as u8) < 32);
    }
    /// Leaning and looking around, no silhouette gets out of its picture: an ear cut straight is seen at once.
    #[test]
    #[ignore = "needs the graphics card"]
    fn no_ear_is_cut_while_it_works() {
        let mut renderer = bruh_figure::Renderer::new().unwrap();
        let mut cut = vec![];
        for tone in (0..7).chain((1..=SHAPES.len()).flat_map(|s| (0..7).map(move |t| dressed(t, s, 0)))) {
            let all = bruh_figure::work::frames(&super::pose(tone, bruh_figure::Mood::Thinking), 12);
            let edge = all.iter().map(|u| {
                let face = super::portrait(&mut renderer, u, 80, None).unwrap();
                let side = super::wide(80) as usize;
                let at = |x: usize, y: usize| face[(y * side + x) * 4 + 3];
                (0..side).map(|n| at(0, n).max(at(side - 1, n)).max(at(n, 0)).max(at(n, side - 1))).max().unwrap()
            }).max().unwrap();
            if edge > 60 { cut.push((tone, stance(tone).0, edge)); }
        }
        assert!(cut.is_empty(), "{cut:?}");
    }
    use super::{SHAPES, SKINS, Shape, colors, dressed, guise, stance, told};
    use bruh_core::crew::Profile;
    #[test]
    fn who_chooses_nothing_has_a_face_of_its_own_and_never_the_ears() {
        let all: Vec<_> = (0..10).map(|n| (stance(n).0.key(), colors(n))).collect();
        assert!((0..40).all(|n| stance(n).0 != Shape::Ears));
        assert!((0..10).all(|n| all.iter().filter(|a| **a == all[n]).count() == 1));
    }
    #[test]
    fn what_is_chosen_wins_over_its_tone() {
        let p = Profile { tone: Some(3), shape: "bear".into(), skin: Some(1), ..Profile::default() };
        assert_eq!((stance(guise(&p)).0, colors(guise(&p))), (Shape::Bear, colors(1)));
        // Its way of looking stays, and what is not known is as nothing.
        assert_eq!(stance(guise(&p)).1, stance(3).1);
        assert_eq!(guise(&Profile { tone: Some(3), shape: "nube".into(), skin: Some(99), ..Profile::default() }), 3);
        assert_eq!(colors(dressed(0, 0, SKINS.len())), super::LOOKS[3].0);
    }
    #[test]
    fn a_geometric_body_keeps_its_colour_its_portrait_and_its_place() {
        for (i, (key, _)) in super::offered().enumerate() {
            let p = Profile { tone: Some(7), shape: key.into(), skin: Some(13), portrait: 4, ..Profile::default() };
            let n = guise(&p);
            assert_eq!((super::worn(n), super::skin_of(n), colors(n), super::geometry(n)), (i, 14, colors(dressed(0, 0, 14)), i.checked_sub(SHAPES.len())), "{key}");
            assert_eq!(super::pose(n, bruh_figure::Mood::Calm).mood, super::PORTRAITS[3].0);
        }
        assert_eq!(super::offered().map(|o| o.0).collect::<std::collections::HashSet<_>>().len(), 18);
    }
    #[test]
    fn the_phone_hears_the_silhouette_over_the_first_colour() {
        for (i, shape) in SHAPES.into_iter().enumerate() {
            let said = told(dressed(5, i + 1, 0));
            assert_eq!((said[0] >> 24, said[0] & 0xffffff), (shape.crest() as u32, colors(5)[0]));
        }
    }
}
