//! Bruh at his keyboard, while others work for him: he types, looks aside at the one that does not move, loses his patience with it,
//! hits the desk once, is glad of who ends and is startled by who fails. His body is the one of the Dock (`assets/dock`); the board
//! and the paws are solids seen by one camera, so that a paw lands where its key is.
//!
//! Every value has a spring, and so any face can turn into any other at any moment. It is drawn while somebody works, and with
//! nothing left to move nobody asks for a frame.
use crate::scenery::beat;
use bruh_core::crew::helpers::State as Work;
use gpui::{App, Bounds, Corners, Pixels, RenderImage, SharedString, TextAlign, TextRun, Window, fill, point, px, size};
use resvg::tiny_skia::{BlendMode, Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point, RadialGradient, Shader, SpreadMode, Stroke, Transform};
use std::{collections::HashMap, f32::consts::PI, sync::{Arc, LazyLock}, time::Instant};

fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn unit(t: f32) -> f32 { t.clamp(0.0, 1.0) }
fn ease(t: f32) -> f32 { let t = unit(t); t * t * (3.0 - 2.0 * t) }
fn out(t: f32) -> f32 { 1.0 - (1.0 - unit(t)).powi(3) }
fn into(t: f32) -> f32 { unit(t).powi(3) }

// MARK: What moves

/// Half the width and the height of an eye, its upper lid and how much it drops towards the nose, the lower one and its arch, where
/// the face is and its lean, the ears, the body and its squash, where he looks, how much he types, how hard, and his paws in the air.
const A: usize = 0; const B: usize = 1; const LID: usize = 2; const DROP: usize = 3; const LOW: usize = 4; const BOW: usize = 5;
const EYE: usize = 6; const LEAN: usize = 7; const EARS: usize = 8; const Y: usize = 9; const SQUASH: usize = 10; const LOOK: usize = 11;
const DOWN: usize = 12; const TYPES: usize = 13; const HARD: usize = 14; const UP: usize = 15;
type Pose = [f32; 16];
const REST: Pose = [38.0, 71.0, -90.0, 0.0, 90.0, 0.0, 0.0, -9.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.8, 0.0];
const FOCUS: Pose = [52.0, 47.0, -9.0, 0.0, 60.0, 0.0, 24.0, -4.0, 2.0, 6.0, 0.02, 0.0, 4.0, 1.0, 0.8, 0.0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Face { #[default] Calm, Focused, Aside, Slow, Impatient, Angry, Startled, Glad }
impl Face {
    /// What it goes to and how stiff its springs are.
    fn pose(self) -> (Pose, f32) {
        let with = |mut p: Pose, all: &[(usize, f32)]| { for (at, v) in all { p[*at] = *v; } p };
        match self {
            Face::Calm => (REST, 13.0),
            Face::Focused | Face::Slow => (FOCUS, 11.0),
            Face::Aside => (with(FOCUS, &[(B, 50.0), (LID, -17.0), (LOOK, 42.0), (DOWN, 20.0), (LEAN, 1.0), (EARS, 0.0), (Y, 2.0), (EYE, 12.0), (HARD, 0.45)]), 13.0),
            Face::Impatient => (with(FOCUS, &[(B, 42.0), (LID, -6.0), (DROP, 10.0), (EARS, 7.0), (Y, 10.0), (SQUASH, 0.04), (HARD, 0.95), (LEAN, -3.0), (EYE, 12.0)]), 12.0),
            Face::Angry => (with(FOCUS, &[(A, 54.0), (B, 48.0), (LID, -1.0), (DROP, 27.0), (EARS, 11.0), (Y, 14.0), (SQUASH, 0.055), (HARD, 1.25), (LEAN, -2.0), (EYE, -16.0)]), 15.0),
            Face::Startled => (with(REST, &[(A, 50.0), (B, 80.0), (LID, -100.0), (LOW, 100.0), (EYE, -8.0), (LEAN, -6.0), (Y, -20.0), (SQUASH, -0.06), (UP, 1.0)]), 24.0),
            Face::Glad => (with(REST, &[(A, 56.0), (B, 56.0), (LID, -80.0), (LOW, 4.0), (BOW, 36.0), (EYE, 6.0), (LEAN, -10.0), (Y, -12.0), (SQUASH, -0.03), (UP, 0.3)]), 17.0),
        }
    }
    fn pace(self) -> f32 { match self { Face::Impatient => 1.18, Face::Angry => 1.25, _ => 1.0 } }
}

// MARK: The board

/// The camera of everything that lies on the desk. x to the right, y up and z towards who looks.
fn see(x: f32, y: f32, z: f32) -> [f32; 3] {
    const TURN: f32 = 0.085; const RISE: f32 = 0.75; const FAR: f32 = 27.0; const UNIT: f32 = 53.5;
    let ((st, ct), (sr, cr)) = (TURN.sin_cos(), RISE.sin_cos());
    let (across, deep) = (x * ct - z * st, x * st + z * ct);
    let f = FAR / (FAR - deep * cr - y * sr);
    [514.0 + across * f * UNIT, 852.0 + (deep * sr - y * cr) * f * UNIT, f]
}
type Points = Vec<(f32, f32)>;
fn seen(x: f32, y: f32, z: f32) -> (f32, f32) { let p = see(x, y, z); (p[0], p[1]) }
/// A rectangle with round corners lying at a height.
fn slab(x: (f32, f32), z: (f32, f32), r: f32, y: f32, n: usize) -> Points {
    [(x.1 - r, z.0 + r, -0.5), (x.1 - r, z.1 - r, 0.0), (x.0 + r, z.1 - r, 0.5), (x.0 + r, z.0 + r, 1.0)].into_iter()
        .flat_map(|(cx, cz, from)| (0..=n).map(move |i| { let a = (from + i as f32 / n as f32 * 0.5) * PI; seen(cx + r * a.cos(), y, cz + r * a.sin()) })).collect()
}
/// The outline of a solid with a top and a foot is the hull of both.
fn hull(mut all: Points) -> Points {
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let half = |points: &mut dyn Iterator<Item = (f32, f32)>| {
        let mut h: Points = vec![];
        for p in points {
            while let [.., a, b] = h[..] { if (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) <= 0.0 { h.pop(); } else { break } }
            h.push(p);
        }
        h.pop();
        h
    };
    let mut whole = half(&mut all.iter().copied());
    whole.extend(half(&mut all.iter().rev().copied()));
    whole
}
fn line(points: &[(f32, f32)], closed: bool) -> Option<Path> {
    let mut path = PathBuilder::new();
    for (n, p) in points.iter().enumerate() { if n == 0 { path.move_to(p.0, p.1) } else { path.line_to(p.0, p.1) } }
    if closed { path.close(); }
    path.finish()
}

struct Key { name: &'static str, x: f32, wide: f32, row: usize, tone: usize }
/// A whole gaming board of 61 keys, written as who types reads it: the numbers far from him and the space bar next to him. He sits
/// behind it, facing us, so it lies turned half round: its first row is the nearest to us and its left is at our right.
/// The tones are of the pink and the orange paw, and a greyer one for the keys that write nothing.
static KEYS: LazyLock<Vec<Key>> = LazyLock::new(|| {
    const ROWS: [&[(&str, f32, usize)]; ROWS_OF] = [
        &[("esc", 1.0, 2), ("1", 1.0, 0), ("2", 1.0, 0), ("3", 1.0, 0), ("4", 1.0, 0), ("5", 1.0, 0), ("6", 1.0, 0), ("7", 1.0, 0), ("8", 1.0, 0), ("9", 1.0, 0), ("0", 1.0, 0), ("-", 1.0, 0), ("=", 1.0, 0), ("back", 2.0, 3)],
        &[("tab", 1.5, 3), ("q", 1.0, 0), ("w", 1.0, 2), ("e", 1.0, 0), ("r", 1.0, 0), ("t", 1.0, 0), ("y", 1.0, 0), ("u", 1.0, 0), ("i", 1.0, 0), ("o", 1.0, 0), ("p", 1.0, 0), ("[", 1.0, 0), ("]", 1.0, 0), ("\\", 1.5, 3)],
        &[("caps", 1.75, 3), ("a", 1.0, 2), ("s", 1.0, 2), ("d", 1.0, 2), ("f", 1.0, 0), ("g", 1.0, 0), ("h", 1.0, 0), ("j", 1.0, 0), ("k", 1.0, 0), ("l", 1.0, 0), ("ñ", 1.0, 0), ("'", 1.0, 0), ("enter", 2.25, 1)],
        &[("shift", 2.25, 3), ("z", 1.0, 0), ("x", 1.0, 0), ("c", 1.0, 0), ("v", 1.0, 0), ("b", 1.0, 0), ("n", 1.0, 0), ("m", 1.0, 0), (",", 1.0, 0), (".", 1.0, 0), ("/", 1.0, 0), ("right shift", 2.75, 3)],
        &[("ctrl", 1.25, 3), ("win", 1.25, 3), ("alt", 1.25, 3), ("space", 6.25, 0), ("alt gr", 1.25, 3), ("fn", 1.25, 3), ("menu", 1.25, 3), ("right ctrl", 1.25, 3)],
    ];
    let mut all = vec![];
    for (row, keys) in ROWS.iter().enumerate() {
        let mut x = WIDE / 2.0;
        for (name, wide, tone) in keys.iter() { let wide = wide * PITCH; all.push(Key { name, x: x - wide / 2.0, wide, row, tone: *tone }); x -= wide; }
    }
    all
});
const ROWS_OF: usize = 5;
/// From one key to the next, and the fifteen of a row.
const PITCH: f32 = 0.85;
const WIDE: f32 = 15.0 * PITCH;
const TOP: f32 = 0.3;
const FOOT: f32 = -0.12;
impl Key {
    fn z(&self) -> f32 { (2.0 - self.row as f32) * PITCH }
    /// Its side, its front, its top and the light on it, moved `dy` along its own axis: its foot stays in the well.
    fn faces(&self, dy: f32) -> [Option<Path>; 4] {
        let (a, b, c, d, y) = (self.x - self.wide / 2.0, self.x + self.wide / 2.0, self.z() - PITCH / 2.0, self.z() + PITCH / 2.0, TOP + dy);
        let top = slab((a + 0.11, b - 0.11), (c + 0.09, d - 0.15), 0.17, y, 4);
        let mut whole = slab((a + 0.045, b - 0.045), (c + 0.045, d - 0.045), 0.17, FOOT, 4);
        whole.extend(&top);
        [line(&hull(whole), true),
            line(&[seen(a + 0.21, y, d - 0.17), seen(b - 0.21, y, d - 0.17), seen(b - 0.2, FOOT, d - 0.045), seen(a + 0.2, FOOT, d - 0.045)], true),
            line(&top, true), line(&[seen(a + 0.27, y, c + 0.13), seen(b - 0.27, y, c + 0.13)], false)]
    }
}

// MARK: The typing

const PULSE: f32 = 0.122;
const BLOWS: usize = 24;
const CYCLE: f32 = BLOWS as f32 * PULSE + 0.3;
struct Blow { at: f32, key: usize, high: f32 }
/// Each paw keeps to its side, mostly on the middle rows, as a hand does: nearer the middle it would cover an eye. His left hand is
/// the one at our right, on the letters of whoever plays, and the only one that goes to the space bar. There is a breath
/// in the middle and another at the end, for nobody types like a drill.
static TYPED: LazyLock<[Vec<Blow>; 2]> = LazyLock::new(|| {
    const HIS: [&[&str]; 2] = [&["p", "l", "ñ", "l", "ñ", "enter", "[", ".", "/", "'", "back"], &["q", "w", "a", "s", "d", "a", "s", "d", "z", "e", "w"]];
    let mut seed = 11u64;
    let mut any = || { seed = seed * 16_807 % 2_147_483_647; seed as f32 / 2_147_483_647.0 };
    let (mut all, mut before) = ([vec![], vec![]], ["", ""]);
    for n in 0..BLOWS {
        let hand = n % 2;
        let name = loop {
            let name = if hand == 1 && any() < 0.18 { "space" } else { HIS[hand][((any() * HIS[hand].len() as f32) as usize).min(HIS[hand].len() - 1)] };
            if name != before[hand] { break name; }
        };
        before[hand] = name;
        let key = KEYS.iter().position(|k| k.name == name).unwrap_or(0);
        all[hand].push(Blow { at: n as f32 * PULSE + if n > 13 { 0.15 } else { 0.0 } + 0.03, key, high: 1.15 + any() * 0.45 });
    }
    all
});
/// Where a paw is: over the desk, how high, the key under it and how deep, the push of a blow and how much it gathers itself.
#[derive(Clone, Copy, Default)]
struct Paw { x: f32, y: f32, z: f32, high: f32, key: usize, deep: f32, push: f32, gather: f32 }
fn over(key: usize) -> (f32, f32) {
    let k = &KEYS[key];
    (if k.name == "space" { 2.6 } else { k.x }, k.z() + 0.05)
}
/// It stays on the key, goes up and waits at the top, and falls fast.
fn paw(hand: usize, t: f32) -> Paw {
    let all = &TYPED[hand];
    let n = all.iter().rposition(|b| b.at <= t).unwrap_or(all.len() - 1);
    let (a, b) = (&all[n], &all[(n + 1) % all.len()]);
    let from = if a.at > t { a.at - CYCLE } else { a.at };
    let to = if b.at > from { b.at } else { b.at + CYCLE };
    let (v, stays) = (t - from, 0.035);
    let u = unit((v - stays) / (to - from - stays));
    let (k, l, go) = (over(a.key), over(b.key), ease(u / 0.72));
    let x = mix(k.0, l.0, go);
    let flight = if u < 0.5 { out(u / 0.5) } else if u < 0.64 { 1.0 } else { 1.0 - ((u - 0.64) / 0.36).powf(2.4) };
    Paw { x, y: 0.0, z: mix(k.1, l.1, go), high: flight * b.high * (0.62 + (x.abs() - 2.4) * 0.25).min(1.0), key: a.key,
        deep: if v < stays { 1.0 } else { 1.0 - out((v - stays) / 0.08) }, push: (-v / 0.05).exp() * (v * 34.0).cos(),
        gather: if u > 0.4 && u < 0.72 { (PI * (u - 0.4) / 0.32).sin() } else { 0.0 } }
}
/// The one hard blow of anger, with both paws at the ends of the board.
#[derive(Default)]
struct Slam { on: f32, high: f32, open: f32, shake: f32, stretch: f32, since: f32 }
const SLAM: f32 = 1.05;
const FALLS: f32 = 0.42;
const LANDS: f32 = 0.49;
fn slam(g: f32) -> Slam {
    if !(0.0..=SLAM).contains(&g) { return Slam { since: -1.0, ..Slam::default() }; }
    let (d, fall) = (g - LANDS, (g - FALLS) / (LANDS - FALLS));
    Slam {
        on: ease(g / 0.14) * (1.0 - ease((g - 0.8) / 0.25)), since: d,
        high: if g < FALLS { 4.6 * out(g / 0.34) } else if d < 0.0 { 4.6 * (1.0 - fall * fall) } else { 0.5 * (PI * unit(d / 0.16)).sin().max(0.0) },
        open: if g < FALLS { out(g / 0.34) } else { 1.0 - unit(fall) },
        shake: if d < 0.0 { 0.0 } else { (-d / 0.11).exp() * (d * 38.0).cos() },
        stretch: if g < FALLS { ease(g / 0.36) } else if d < 0.0 { 1.0 - fall } else { 0.0 },
    }
}

// MARK: The picture

/// The colours of the board: its case, the well, the keys and their tones.
struct Tint { base: u32, lip: u32, low: u32, edge: u32, well: u32, top: [u32; 4], front: [u32; 4], side: [u32; 4], shine: f32, shade: f32, glow: f32 }
const TINTS: [Tint; 2] = [
    Tint { base: 0xe9e9ee, lip: 0xb9b9c4, low: 0x85858f, edge: 0xfbfbfd, well: 0x8b8b97, top: [0xfafafc, 0xf6b3cf, 0xf8cb8c, 0xdcdce6], front: [0xd3d3db, 0xdd88ae, 0xdda255, 0xb6b6c4], side: [0xb4b4bf, 0xc0698f, 0xbd8239, 0x9797a6], shine: 0.9, shade: 0.3, glow: 0.75 },
    Tint { base: 0x6b6b76, lip: 0x3f3f48, low: 0x232328, edge: 0x94949f, well: 0x1b1b1f, top: [0xc2c2cc, 0xe795ba, 0xecb365, 0x8f8f9c], front: [0x8b8b97, 0xad5c82, 0xb17a31, 0x646470], side: [0x666671, 0x84405f, 0x865a20, 0x484852], shine: 0.4, shade: 0.55, glow: 0.9 },
];
/// The light under the keys, from the pink paw to the orange one.
fn glow(a: f32) -> Option<Paint<'static>> {
    let stops = [(0.0, 0xff5f9e), (0.36, 0xa56bff), (0.66, 0x4fb4ff), (1.0, 0xffa63d)].map(|(at, c)| GradientStop::new(at, tone(c, a))).to_vec();
    Some(Paint { anti_alias: true, shader: LinearGradient::new(Point::from_xy(160.0, 0.0), Point::from_xy(868.0, 0.0), stops, SpreadMode::Pad, Transform::identity())?, ..Paint::default() })
}
/// What is seen of the drawing, of 1024 to a side: him and his board, and with the stars out, what they fly over.
const FRAME: [f32; 4] = [136.0, 214.0, 756.0, 794.0];
const LOOSE: f32 = 14.0;
const SKY: [f32; 4] = [62.0, 34.0, 904.0, 988.0];

macro_rules! piece { ($name:literal) => { Pixmap::decode_png(include_bytes!(concat!("../../assets/dock/cuerpo-", $name, ".png"))).unwrap_or_else(|_| blank(256, 256)) } }
/// From the ears up to asleep, a quarter of the size of the drawing.
static BODIES: LazyLock<[Pixmap; 13]> = LazyLock::new(|| [piece!("0"), piece!("1"), piece!("2"), piece!("3"), piece!("4"), piece!("5"), piece!("6"), piece!("7"), piece!("8"), piece!("9"), piece!("10"), piece!("11"), piece!("12")]);

fn blank(w: u32, h: u32) -> Pixmap { Pixmap::new(w.max(1), h.max(1)).expect("a size above zero") }
fn tone(hex: u32, a: f32) -> Color { let c = |s: u32| (hex >> s & 255) as f32 / 255.0; Color::from_rgba(c(16), c(8), c(0), unit(a)).unwrap_or(Color::BLACK) }
fn ink(hex: u32, a: f32) -> Paint<'static> { Paint { anti_alias: true, shader: Shader::SolidColor(tone(hex, a)), ..Paint::default() } }
fn pour(on: &mut Pixmap, path: Option<&Path>, paint: &Paint, place: Transform) { if let Some(path) = path { on.fill_path(path, paint, FillRule::Winding, place, None); } }
fn trace(on: &mut Pixmap, path: Option<&Path>, paint: &Paint, width: f32, place: Transform) {
    if let Some(path) = path { on.stroke_path(path, paint, &Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }, place, None); }
}
/// Three averages, one after another, are as good as a blur.
fn blur(p: &mut Pixmap, by: usize) {
    let (w, h) = (p.width() as usize, p.height() as usize);
    for (step, long, line, many) in [(4, w, w * 4, h), (w * 4, h, 4, w)] { for _ in 0..3 {
        let from = p.data().to_vec();
        let to = p.data_mut();
        for a in 0..many { for c in 0..4 {
            let at = |b: usize| from[a * line + b * step + c] as u32;
            let mut sum: u32 = (0..=by.min(long - 1)).map(at).sum();
            for b in 0..long {
                to[a * line + b * step + c] = (sum / (2 * by as u32 + 1)) as u8;
                if b + by + 1 < long { sum += at(b + by + 1); }
                if b >= by { sum -= at(b - by); }
            }
        } }
    } }
}
/// A soft dark spot, of one to a side around the middle.
fn spot(a: f32) -> Option<Paint<'static>> {
    let stops = [(0.0, 0.62), (0.62, 0.4), (1.0, 0.0)].map(|(at, k)| GradientStop::new(at, tone(0x120a14, k * a))).to_vec();
    let middle = Point::zero();
    Some(Paint { anti_alias: true, shader: RadialGradient::new(middle, 0.0, middle, 1.0, stops, SpreadMode::Pad, Transform::identity())?, ..Paint::default() })
}
fn shade(on: &mut Pixmap, a: f32, rx: f32, ry: f32, place: Transform) {
    let (Some(paint), Some(disc)) = (spot(a), PathBuilder::from_circle(0.0, 0.0, 1.0)) else { return };
    pour(on, Some(&disc), &paint, place.pre_scale(rx, ry));
}

/// A picture without its empty edges, and where it goes. He is drawn many times a second, and going over what is empty was most of the work.
struct Layer { x: i32, y: i32, what: Pixmap }
impl Layer {
    fn cut(from: Pixmap) -> Layer {
        let (w, h) = (from.width() as usize, from.height() as usize);
        let (mut x, mut y) = ((w, 0), (h, 0));
        for (n, _) in from.data().chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 0) {
            (x, y) = ((x.0.min(n % w), x.1.max(n % w)), (y.0.min(n / w), y.1.max(n / w)));
        }
        if x.0 > x.1 { return Layer { x: 0, y: 0, what: blank(1, 1) }; }
        let (wide, tall) = (x.1 - x.0 + 1, y.1 - y.0 + 1);
        let mut what = blank(wide as u32, tall as u32);
        for (n, line) in what.data_mut().chunks_exact_mut(wide * 4).enumerate() { let at = ((y.0 + n) * w + x.0) * 4; line.copy_from_slice(&from.data()[at..at + wide * 4]); }
        Layer { x: x.0 as i32, y: y.0 as i32, what }
    }
    fn lay(&self, on: &mut Pixmap, dx: i32, dy: i32) {
        let (w, h, wide) = (on.width() as i32, on.height() as i32, self.what.width() as i32);
        let (x, y) = (self.x + dx, self.y + dy);
        let (from, to) = ((-x).clamp(0, wide), (w - x).clamp(0, wide));
        if from >= to { return; }
        for row in (-y).max(0)..(h - y).min(self.what.height() as i32) {
            let (a, b) = (((row * wide + from) * 4) as usize, (((row + y) * w + x + from) * 4) as usize);
            let long = ((to - from) * 4) as usize;
            for (s, d) in self.what.data()[a..a + long].chunks_exact(4).zip(on.data_mut()[b..b + long].chunks_exact_mut(4)) { over_it(s.try_into().unwrap_or_default(), d); }
        }
    }
}
/// One colour over another, both already multiplied by their alpha.
fn over_it(s: [u8; 4], d: &mut [u8]) {
    match s[3] {
        0 => {}
        255 => d.copy_from_slice(&s),
        a => for c in 0..4 { d[c] = (s[c] as u32 + (d[c] as u32 * (255 - a as u32) + 127) / 255).min(255) as u8; },
    }
}
/// A picture turned and stretched over another, smooth between its points.
fn bend(on: &mut Pixmap, from: &Pixmap, place: Transform) {
    let Some(back) = place.invert() else { return };
    let (w, h, fw, fh) = (on.width() as i32, on.height() as i32, from.width() as i32, from.height() as i32);
    let mut ends = [(0, 0), (fw, 0), (0, fh), (fw, fh)].map(|(x, y)| Point::from_xy(x as f32, y as f32));
    place.map_points(&mut ends);
    let span = |v: [f32; 4], most: i32| (v.iter().copied().fold(f32::MAX, f32::min).floor().clamp(0.0, most as f32) as i32, v.iter().copied().fold(f32::MIN, f32::max).ceil().clamp(0.0, most as f32) as i32);
    let ((x0, x1), (y0, y1)) = (span(ends.map(|p| p.x), w), span(ends.map(|p| p.y), h));
    let data = from.data();
    let at = |x: i32, y: i32| -> [u32; 4] {
        if x < 0 || y < 0 || x >= fw || y >= fh { return [0; 4]; }
        let n = ((y * fw + x) * 4) as usize;
        [data[n] as u32, data[n + 1] as u32, data[n + 2] as u32, data[n + 3] as u32]
    };
    // Whole numbers of 1/65536 of a point: a line is only sums.
    let whole = |v: f32| (v * 65536.0) as i64;
    let (sx, sy) = (whole(back.sx), whole(back.ky));
    for y in y0..y1 {
        let (px, py) = (x0 as f32 + 0.5, y as f32 + 0.5);
        let (mut u, mut v) = (whole(back.sx * px + back.kx * py + back.tx - 0.5), whole(back.ky * px + back.sy * py + back.ty - 0.5));
        let line = &mut on.data_mut()[((y * w + x0) * 4) as usize..((y * w + x1) * 4) as usize];
        for d in line.chunks_exact_mut(4) {
            let (x, y, a, b) = ((u >> 16) as i32, (v >> 16) as i32, (u >> 8 & 255) as u32, (v >> 8 & 255) as u32);
            (u, v) = (u + sx, v + sy);
            if x < -1 || y < -1 || x >= fw || y >= fh { continue; }
            let (p, q, r, s) = (at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1));
            if p[3] | q[3] | r[3] | s[3] == 0 { continue; }
            over_it(std::array::from_fn(|c| (((p[c] * (256 - a) + q[c] * a) * (256 - b) + (r[c] * (256 - a) + s[c] * a) * b + 32768) >> 16) as u8), d);
        }
    }
}
/// His body with the ears between two of its drawings, `part` of 64 on the way to the next.
fn body(low: usize, part: u32) -> Pixmap {
    let mut one = BODIES[low].clone();
    if part > 0 && low < 12 { for (d, s) in one.data_mut().chunks_exact_mut(4).zip(BODIES[low + 1].data().chunks_exact(4)) { over_it(std::array::from_fn(|c| (s[c] as u32 * part / 64) as u8), d); } }
    one
}

/// What of the board does not move, for a size and a theme.
struct Board { key: (u32, bool), low: Layer, rows: [Layer; ROWS_OF] }
fn rows(row: usize, moved: &HashMap<usize, f32>, on: &mut Pixmap, dark: bool, place: Transform) {
    let t = &TINTS[dark as usize];
    for (n, k) in KEYS.iter().enumerate().filter(|(_, k)| k.row == row) {
        let [side, front, top, shine] = k.faces(moved.get(&n).copied().unwrap_or(0.0));
        pour(on, side.as_ref(), &ink(t.side[k.tone], 1.0), place);
        pour(on, front.as_ref(), &ink(t.front[k.tone], 1.0), place);
        pour(on, top.as_ref(), &ink(t.top[k.tone], 1.0), place);
        trace(on, shine.as_ref(), &ink(0xffffff, t.shine), 3.0, place);
    }
}
fn board(wide: u32, tall: u32, dark: bool, place: Transform) -> Board {
    let t = &TINTS[dark as usize];
    let (x, z) = (WIDE / 2.0 + 0.36, ROWS_OF as f32 * PITCH / 2.0 + 0.36);
    let ring = |m: f32, y: f32, r: f32| slab((-x + m, x - m), (-z + m, z - m), r, y, 7);
    let solid = |all: &[(f32, f32)]| line(&hull(all.iter().flat_map(|(m, y)| ring(*m, *y, 0.42)).collect()), true);
    let mut low = blank(wide, tall);
    // Its shadow on the desk.
    pour(&mut low, line(&ring(-0.12, -1.28, 0.42), true).as_ref(), &ink(0, t.shade), place);
    if let Some(light) = glow(t.glow * 0.4) { pour(&mut low, line(&ring(0.16, -1.2, 0.42), true).as_ref(), &light, place); }
    blur(&mut low, ((12.0 * place.sx).round() as usize).max(1));
    pour(&mut low, solid(&[(0.02, -0.75), (0.2, -1.2)]).as_ref(), &ink(t.low, 1.0), place);
    if let Some(edge) = solid(&[(0.07, 0.1), (0.0, -0.08), (0.0, -0.74), (0.03, -0.84)]) {
        let (top, foot) = (edge.bounds().top(), edge.bounds().bottom());
        let stops = vec![GradientStop::new(0.0, tone(t.base, 1.0)), GradientStop::new(1.0, tone(t.lip, 1.0))];
        if let Some(shader) = LinearGradient::new(Point::from_xy(0.0, top), Point::from_xy(0.0, foot), stops, SpreadMode::Pad, Transform::identity()) { pour(&mut low, Some(&edge), &Paint { anti_alias: true, shader, ..Paint::default() }, place); }
    }
    pour(&mut low, line(&ring(0.07, 0.1, 0.42), true).as_ref(), &ink(t.base, 1.0), place);
    let front: Points = (0..25).map(|i| seen(mix(-x + 0.45, x - 0.45, i as f32 / 24.0), 0.03, z - 0.02)).collect();
    trace(&mut low, line(&front, false).as_ref(), &ink(t.edge, 1.0), 5.0, place);
    // What we see of the case is its back: a strip of light, and the socket of the cable.
    let along = |from: f32, to: f32, y: f32| line(&(0..25).map(|i| seen(mix(from, to, i as f32 / 24.0), y, z)).collect::<Points>(), false);
    if let Some(light) = glow(1.0) { trace(&mut low, along(-x + 0.5, x - 0.5, -0.66).as_ref(), &light, 6.0, place); }
    trace(&mut low, along(-0.2, 0.2, -0.32).as_ref(), &ink(t.low, 1.0), 11.0, place);
    let well = line(&ring(0.26, 0.1, 0.22), true);
    pour(&mut low, well.as_ref(), &ink(t.well, 1.0), place);
    if let Some(light) = glow(t.glow) { pour(&mut low, well.as_ref(), &light, place); }
    let still = HashMap::new();
    Board { key: (wide, dark), low: Layer::cut(low), rows: std::array::from_fn(|row| { let mut on = blank(wide, tall); rows(row, &still, &mut on, dark, place); Layer::cut(on) }) }
}

/// One eye as a closed line: a capsule cut by its two lids. Shut, it is a thin line that hangs.
fn eye(cx: f32, s: f32, o: &Pose, shut: f32, grown: f32) -> Option<Path> {
    let a = (o[A] + shut * 8.0) * grown * (1.0 - s * o[LOOK] * 0.0022);
    let b = mix(o[B], o[B].min(34.0), shut) * grown;
    let k = a.min(b);
    let round = |u: f32| b - k + k * (1.0 - u * u).max(0.0).sqrt();
    // A slanted lid ends where it meets the lower edge.
    let mut end = 1.0;
    if o[DROP] > 1.0 {
        let (mut p, mut q) = (0.0, 1.0);
        for _ in 0..14 { let c = (p + q) / 2.0; if (o[LID] + o[DROP] * c) * grown < round(c) { p = c } else { q = c } }
        end = mix(p, 1.0, shut);
    }
    let (mut over, mut under): (Points, Points) = Default::default();
    for i in 0..=22 {
        let u = s * mix(-1.0, end, 0.5 + 0.5 * ((i as f32 / 22.0 - 0.5) * PI).sin());
        let e = round(u);
        let low = e.min((o[LOW] - o[BOW] * (1.0 - u * u)) * grown);
        let lid = mix(o[LID] + o[DROP] * u * s, 44.0, shut) * grown;
        over.push((cx + u * a, low.min(lid.max(-e))));
        under.push((cx + u * a, low));
    }
    over.extend(under.into_iter().rev());
    line(&over, true)
}
/// A paw stands on its own zero, broader where the toes are.
static PAW: LazyLock<[Option<Path>; 2]> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(-8.0, -119.0);
    for c in [[24.0, -123.0, 50.0, -98.0, 57.0, -62.0], [64.0, -26.0, 44.0, 1.0, 6.0, 2.0], [-32.0, 3.0, -58.0, -18.0, -60.0, -54.0], [-62.0, -90.0, -40.0, -115.0, -8.0, -119.0]] { p.cubic_to(c[0], c[1], c[2], c[3], c[4], c[5]); }
    p.close();
    let mut toes = PathBuilder::new();
    for t in [[-20.0, -19.0, -21.0, -13.0, -20.0, -8.0, -18.0, -4.0], [16.0, -20.0, 17.0, -14.0, 17.0, -9.0, 15.0, -4.0]] { toes.move_to(t[0], t[1]); toes.cubic_to(t[2], t[3], t[4], t[5], t[6], t[7]); }
    [p.finish(), toes.finish()]
});
const FUR: [([u32; 3], u32); 2] = [([0xee4b95, 0xf2689f, 0xfdc9de], 0xc43f7d), ([0xf0942d, 0xf5a743, 0xfee0b0], 0xc0741b)];
static STAR: LazyLock<Option<Path>> = LazyLock::new(|| line(&(0..10).map(|i| { let (r, a) = (if i % 2 == 1 { 15.0 } else { 32.0 }, -PI / 2.0 + i as f32 * PI / 5.0); (r * a.cos(), r * a.sin()) }).collect::<Points>(), true));
/// Where each star ends from the middle of his head, and how much its way rises.
const FLIES: [[f32; 3]; 3] = [[-395.0, -70.0, -150.0], [-70.0, -385.0, -60.0], [400.0, 30.0, -190.0]];

// MARK: Him

const LEAVE: f32 = 0.42;
const LIVES: f32 = 0.85;
const SAYS: f32 = 0.5;
const HUSHES: f32 = 1.85;
const OVER: f32 = 2.3;
const BLINK: f32 = 1.35;
const TURN: f32 = 3.4;

/// How one of those who work for him goes: its state, and whether it has been without a sign for long (1) or for too long (2).
pub type Going = (String, Work, u8);

pub struct Typist {
    pose: Pose, speed: Pose, face: Face, at: f32,
    /// Seconds since the blow, since all ended and since he began to blink. Under zero they are not going on.
    slam: f32, end: f32, blink: f32, shut: f32, held: f32,
    last: Option<Instant>,
    /// Whose task it is and how each one went the last time, to tell what has just happened.
    whose: String, known: HashMap<String, Work>, worst: u8, level: u8, waited: f32, busy: bool,
    news: Option<(Face, f32)>, turn: f32, turns: u32,
    board: Option<Board>, body: Option<(u32, Pixmap)>, made: Option<((u32, bool, bool), Arc<RenderImage>)>,
    /// The picture is of him at rest.
    rested: bool,
}
impl Default for Typist {
    fn default() -> Self {
        Typist { pose: REST, speed: [0.0; 16], face: Face::Calm, at: 0.02, slam: -1.0, end: -1.0, blink: -1.0, shut: 0.0, held: 0.0, last: None, whose: String::new(), known: HashMap::new(), worst: 0, level: 0, waited: 9.0, busy: false,
            news: None, turn: 0.0, turns: 0, board: None, body: None, made: None, rested: false }
    }
}
impl Typist {
    /// How everyone goes, told each time it is drawn.
    pub fn heed(&mut self, whose: &str, all: &[Going]) {
        let first = self.whose != whose || !all.iter().any(|g| self.known.contains_key(&g.0));
        if first { *self = Typist { whose: whose.into(), board: self.board.take(), made: self.made.take(), ..Typist::default() }; }
        let busy = all.iter().any(|g| g.1 == Work::Working);
        for (id, state, _) in all {
            let was = self.known.insert(id.clone(), *state);
            if was != Some(Work::Working) { continue; }
            match state {
                Work::Done if busy => self.news = Some((Face::Glad, 1.15)),
                Work::Failed => self.news = Some((Face::Startled, 1.5)),
                _ => {}
            }
        }
        if self.busy && !busy && all.iter().all(|g| g.1 == Work::Done) { (self.end, self.blink) = (0.0, -1.0); }
        if busy { self.end = -1.0; }
        self.worst = if busy { all.iter().filter(|g| g.1 == Work::Working).map(|g| g.2).max().unwrap_or(0) } else { 0 };
        self.busy = busy;
        if first { self.settle(); }
    }
    /// The first time he is seen he is already as he should be.
    fn settle(&mut self) { self.level = self.worst; self.face = self.due(); self.pose = self.face.pose().0; self.speed = [0.0; 16]; }
    /// The face comes from the work: what has just happened, or how long somebody has been without a sign.
    fn due(&self) -> Face {
        match (self.news, self.level) {
            (Some((f @ (Face::Startled | Face::Glad), _)), _) => f,
            _ if !self.busy => Face::Calm,
            (_, 1) => Face::Impatient,
            (_, 2..) => Face::Angry,
            (Some((f, _)), 0) => f,
            (None, 0) => Face::Focused,
        }
    }
    fn wear(&mut self, face: Face) {
        if face == self.face { return; }
        if face == Face::Angry && self.slam < 0.0 { self.slam = 0.0; }
        if face == Face::Slow { self.blink = 0.0; }
        (self.face, self.held) = (face, 0.0);
    }
    /// One step of time. `true` while there is anything left to move.
    fn step(&mut self, dt: f32) -> bool {
        self.waited += dt;
        if let Some((face, left)) = self.news { self.news = (left > dt).then_some((face, left - dt)); }
        // His patience goes, and comes back, one step at a time.
        if self.worst != self.level && self.waited > 0.9 { self.level = if self.worst > self.level { self.level + 1 } else { self.level - 1 }; self.waited = 0.0; }
        if self.busy {
            self.turn += dt;
            if self.turn >= TURN {
                self.turn = 0.0;
                if self.level == 0 && self.news.is_none() { self.news = Some(if self.turns % 2 == 1 { (Face::Slow, 1.4) } else { (Face::Aside, 1.1) }); }
                self.turns += 1;
            }
        }
        self.wear(self.due());
        self.held += dt;
        let (goal, stiff) = self.face.pose();
        let mut to = goal;
        // He looks at the one that does not move, and back to the keys.
        if self.face == Face::Impatient && self.held % 2.4 > 1.5 { (to[LOOK], to[DOWN]) = (36.0, 16.0); to[LID] -= 5.0; }
        if self.end >= 0.0 {
            // He gathers himself, and a small hop lets the stars go.
            if self.end > 0.2 && self.end < 0.38 { (to[Y], to[SQUASH]) = (16.0, 0.07) } else if self.end >= 0.38 && self.end < 0.56 { (to[Y], to[SQUASH]) = (-26.0, -0.06) }
            self.end += dt;
        }
        if self.blink >= 0.0 { self.blink += dt; if self.blink > BLINK { self.blink = -1.0; } }
        let lid = match self.blink { p if p < 0.0 => 0.0, p if p < 0.5 => ease(p / 0.5), p if p < 0.72 => 1.0, p => 1.0 - ease((p - 0.72) / 0.63) };
        self.shut += (lid - self.shut) * (1.0 - (-dt * 16.0).exp());
        if self.shut < 0.002 { self.shut = 0.0; }
        if self.slam >= 0.0 { self.slam += dt; if self.slam > SLAM { self.slam = -1.0; } }
        let mut left = dt;
        while left > 1e-6 {
            let h = left.min(1.0 / 240.0);
            left -= h;
            for k in 0..to.len() {
                let body = matches!(k, Y | SQUASH | EARS | LEAN);
                let (f, z) = if body { (stiff * 1.15, 0.62) } else if matches!(k, TYPES | UP) { (14.0, 0.9) } else { (stiff * 1.25, 0.9) };
                self.speed[k] += ((to[k] - self.pose[k]) * f * f - 2.0 * z * f * self.speed[k]) * h;
                self.pose[k] += self.speed[k] * h;
            }
        }
        if self.pose[TYPES] > 0.02 { self.at = (self.at + dt * self.face.pace()) % CYCLE; }
        let far = (0..to.len()).map(|k| ((to[k] - self.pose[k]).abs() + self.speed[k].abs() * 0.05) * if matches!(k, SQUASH | TYPES | UP) { 100.0 } else { 1.0 }).fold(0.0, f32::max);
        let lives = far > 0.25 || self.busy || self.news.is_some() || self.slam >= 0.0 || self.blink >= 0.0 || self.shut > 0.0 || (0.0..OVER).contains(&self.end);
        if !lives { self.end = -1.0; self.pose = to; self.speed = [0.0; 16]; }
        lives
    }
    fn stars(&self) -> bool { self.end > LEAVE && self.end < LEAVE + LIVES }

    /// Drawn `wide` pixels across its frame, BGRA with the colours apart from their alpha. `small` ones have bigger eyes.
    fn draw(&mut self, wide: f32, small: bool, dark: bool, still: bool) -> Option<RenderImage> {
        let stars = !still && self.stars();
        let [fx, fy, fw, fh] = frame(stars);
        let k = wide / FRAME[2];
        let (w, h) = ((fw * k).round() as u32, (fh * k).round() as u32);
        let whole = Transform::from_row(k, 0.0, 0.0, k, -fx * k, -fy * k);
        // With the stars out there is more to see and the board is the same: it goes on its own frame.
        let [bx, by, bw, bh] = frame(false);
        let (bw, bh) = ((bw * k).round() as u32, (bh * k).round() as u32);
        if self.board.as_ref().is_none_or(|b| b.key != (bw, dark)) { self.board = Some(board(bw, bh, dark, Transform::from_row(k, 0.0, 0.0, k, -bx * k, -by * k))); }
        let mut on = blank(w, h);
        let posed = |f: Face| { let (mut p, base) = (f.pose().0, if f == Face::Calm { REST } else { FOCUS }); for at in [EYE, LEAN, EARS, Y, SQUASH] { p[at] = base[at]; } (p[TYPES], p[UP]) = (0.0, 0.0); p };
        let o = if still { posed(self.due()) } else { self.pose };
        let (grown, t) = (if small { 1.22 } else { 1.0 }, if still { 0.1 } else { self.at });
        let hit = slam(if still { -1.0 } else { self.slam });
        let types = unit(o[TYPES]);
        let on_it = hit.on * types;
        let paws: [Paw; 2] = std::array::from_fn(|hand| {
            let (l, q) = (if hand == 1 { 1.0 } else { -1.0 }, paw(hand, t));
            let deep = q.deep * types * (1.0 - on_it);
            let mut p = Paw { x: mix([-3.15, 3.05][hand], q.x, types), z: mix(0.05, q.z, types), y: TOP - 0.2 * deep, high: q.high * o[HARD] * types, key: q.key, deep, push: q.push * types * o[HARD], gather: q.gather * types };
            p.x += l * o[UP] * 0.75;
            p.high += o[UP] * 2.1;
            p.x = mix(p.x, l * (3.3 + hit.open * 2.2), on_it);
            p.z = mix(p.z, 0.05, on_it);
            p.high = mix(p.high, hit.high, on_it).max(0.0);
            p.push = mix(p.push, if hit.since > 0.0 { (-hit.since / 0.09).exp() * (hit.since * 26.0).cos() * 1.7 } else { 0.0 }, on_it);
            p
        });
        let (shake, reach) = (hit.shake * types, hit.stretch * types);
        let bump = (paws[0].push.max(0.0) + paws[1].push.max(0.0)) * 0.5 * (1.0 - hit.on);
        let sway = (paws[1].high - paws[0].high) / 1.4 * (1.0 - hit.on) * types;

        // The stars go behind him.
        if stars { for (n, [x, y, rise]) in FLIES.into_iter().enumerate() {
            let u = (self.end - LEAVE) / LIVES;
            let v = out(u);
            let big = if small { 1.75 } else { 1.15 } * (u / 0.16).min(1.0) * (1.0 + 0.25 * (PI * unit(u / 0.3)).sin()) * (1.0 - into((u - 0.5) / 0.5));
            let place = whole.pre_translate(512.0 + x * v, 500.0 + y * v + rise * (PI * v).sin() * 0.55 + 70.0 * u * u).pre_concat(Transform::from_rotate(if n == 0 { -1.0 } else { 1.0 } * (20.0 + 130.0 * v))).pre_scale(big, big);
            let paint = ink(0xffc02e, 1.0 - into((u - 0.6) / 0.4));
            pour(&mut on, STAR.as_ref(), &paint, place);
            trace(&mut on, STAR.as_ref(), &paint, 13.0, place);
        } }

        // His body, squashed on his feet, and on it the eyes with their own soft shadow.
        let squash = o[SQUASH] + bump * 0.012 + shake * 0.085 - reach * 0.07;
        let lean = if still { 0.0 } else { sway * 0.55 + o[LOOK] * 0.045 };
        let him = whole.pre_translate(if still { 0.0 } else { o[LOOK] * 0.22 }, o[Y] + bump * 4.0 + shake * 20.0 - reach * 20.0).pre_concat(Transform::from_rotate_at(lean, 512.0, 900.0))
            .pre_translate(512.0, 843.0).pre_scale(1.0 + squash * 0.7, 1.0 - squash).pre_translate(-512.0, -843.0);
        let ears = (o[EARS] + reach * 1.5).clamp(0.0, 12.0);
        let ears = (ears * 64.0).round() as u32;
        if self.body.as_ref().is_none_or(|b| b.0 != ears) { self.body = Some((ears, body(ears as usize / 64, ears % 64))); }
        if let Some((_, b)) = &self.body { bend(&mut on, b, him.pre_scale(4.0, 4.0)); }
        let face = him.pre_translate(518.0 + o[LOOK], 588.0 + o[EYE] + o[DOWN] + o[EARS] * 1.3).pre_concat(Transform::from_rotate(o[LEAN])).pre_scale(0.9, 0.9);
        let shut = if still && self.due() == Face::Slow { 1.0 } else { self.shut.max(if shake > 0.0 { shake * 0.45 } else { 0.0 }) };
        let eyes = [1.0f32, -1.0].map(|s| eye(-s * if small { 106.0 } else { 100.0 }, s, &o, shut, grown));
        // Their shadow, only as big as it gets.
        let far = ((11.0 * k).round() as usize).max(1);
        let room = 3.0 * far as f32 + 10.0 * k + 2.0;
        for e in eyes.iter().flatten() {
            let Some(around) = e.clone().transform(face).map(|e| e.bounds()) else { continue };
            let (x, y) = ((around.left() - room).floor(), (around.top() - room).floor());
            let mut soft = blank((around.width() + 2.0 * room).ceil() as u32 + 1, (around.height() + 2.0 * room).ceil() as u32 + 1);
            let place = face.post_translate(-x, -y);
            pour(&mut soft, Some(e), &ink(0xa8123f, 1.0), place);
            trace(&mut soft, Some(e), &ink(0xa8123f, 1.0), 10.0, place);
            blur(&mut soft, far);
            on.draw_pixmap(x as i32, y as i32, soft.as_ref(), &PixmapPaint { opacity: 0.5, blend_mode: BlendMode::SourceAtop, quality: FilterQuality::Nearest }, Transform::identity(), None);
        }
        for e in &eyes { pour(&mut on, e.as_ref(), &ink(0xffffff, 1.0), face); trace(&mut on, e.as_ref(), &ink(0xffffff, 1.0), 10.0, face); }
        shade(&mut on, 1.0, 215.0, 34.0, whole.pre_translate(516.0, 800.0));

        // The board. Only the rows with a key that moves are drawn again.
        let mut moved: HashMap<usize, f32> = paws.iter().filter(|q| q.deep > 0.02).map(|q| (q.key, -0.24 * q.deep)).collect();
        if hit.since > 0.0 && types > 0.05 { for (n, key) in KEYS.iter().enumerate() {
            let d = hit.since - (key.x + 3.3).abs().min((key.x - 3.3).abs()) * 0.015;
            if d > 0.0 && d < 0.4 { moved.insert(n, 0.42 * (d * 17.0).sin() * (-d / 0.12).exp() * types); }
        } }
        let fall = shake * 9.0;
        let (dx, dy) = (((bx - fx) * k).round() as i32, ((by - fy + fall + bump * 1.5) * k).round() as i32);
        let place = Transform::from_row(k, 0.0, 0.0, k, dx as f32 - bx * k, dy as f32 - by * k);
        if let Some(b) = &self.board {
            b.low.lay(&mut on, dx, dy);
            // From the farthest, which is the one of the space bar.
            for row in (0..ROWS_OF).rev() {
                if moved.keys().any(|n| KEYS[*n].row == row) { rows(row, &moved, &mut on, dark, place) } else { b.rows[row].lay(&mut on, dx, dy); }
            }
        }
        let air = |q: &Paw| unit(q.high / 3.0);
        for q in &paws {
            let [x, y, f] = see(q.x, q.y, q.z);
            let wide = f * (1.04 - air(q) * 0.22);
            shade(&mut on, (1.0 - air(q) * 0.85) * (1.0 - 0.25 * (1.0 - types)), 70.0, 42.0, whole.pre_translate(x + 4.0, y - 12.0 + fall).pre_concat(Transform::from_rotate(3.0)).pre_scale(wide, wide));
        }
        for (hand, q) in paws.iter().enumerate() {
            let l = if hand == 1 { 1.0 } else { -1.0 };
            let ([x, y, _], f) = (see(q.x, q.y + q.high, q.z), see(q.x, q.y, q.z)[2]);
            let press = q.push * 0.13 + 0.03 + (1.0 - types) * (1.0 - air(q)) * 0.07;
            let place = whole.pre_translate(x, y + 16.0 + fall).pre_concat(Transform::from_rotate(l * (20.0 + q.high.min(3.0) * 5.0 + q.gather * 7.0 - press * 30.0)))
                .pre_scale(f * l * (1.0 + press * 0.8 - air(q) * 0.03), f * (1.0 - press + air(q) * 0.05));
            let (fur, line) = FUR[hand];
            let stops = [(0.0, fur[0]), (0.55, fur[1]), (1.0, fur[2])].map(|(at, c)| GradientStop::new(at, tone(c, 1.0))).to_vec();
            if let Some(shader) = RadialGradient::new(Point::from_xy(4.0, -30.0), 0.0, Point::from_xy(0.0, -44.0), 80.0, stops, SpreadMode::Pad, Transform::identity()) { pour(&mut on, PAW[0].as_ref(), &Paint { anti_alias: true, shader, ..Paint::default() }, place); }
            trace(&mut on, PAW[0].as_ref(), &ink(line, 0.5), 3.0, place);
            trace(&mut on, PAW[1].as_ref(), &ink(line, 0.6), 5.5, place);
        }
        let mut bytes = on.take();
        for p in bytes.chunks_exact_mut(4) { p.swap(0, 2); }
        crate::face::straight(&mut bytes);
        Some(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(w, h, bytes)?)]))
    }

    /// Paints him in `b`, which is as his frame, and asks for his next step while there is one.
    pub fn paint(&mut self, b: Bounds<Pixels>, small: bool, dark: bool, ground: gpui::Hsla, words: gpui::Hsla, window: &mut Window, cx: &mut App) {
        let still = cx.reduce_motion();
        let now = Instant::now();
        // Out of sight time does not go by: he comes back where he was.
        let dt = self.last.replace(now).map_or(0.0, |t| (now - t).as_secs_f32()).min(0.12);
        let lives = !still && self.step(dt);
        if still { (self.slam, self.end, self.blink) = (-1.0, -1.0, -1.0); self.level = self.worst; self.news = None; }
        let wide = f32::from(b.size.width);
        let key = ((wide * window.scale_factor()).round() as u32, small, dark);
        // At rest the same picture serves.
        let kept = self.made.as_ref().filter(|(k, _)| !lives && !still && *k == key && self.rested).map(|m| m.1.clone());
        let image = match kept {
            Some(image) => image,
            None => {
                let Some(image) = self.draw(key.0 as f32, small, dark, still).map(Arc::new) else { return };
                if let Some((_, old)) = self.made.replace((key, image.clone())) { let _ = window.drop_image(old); }
                image
            }
        };
        let k = wide / FRAME[2];
        let [fx, fy, fw, fh] = frame(!still && self.stars());
        let at = Bounds::new(point(b.origin.x + px((fx - FRAME[0]) * k), b.origin.y + px((fy - FRAME[1]) * k)), size(px(fw * k), px(fh * k)));
        let _ = window.paint_image(at, at, Corners::default(), image, 0, false);
        if self.end >= 0.0 && !still { self.word(b, small, ground, words, window, cx); }
        self.rested = !lives;
        if lives { beat::pace(40, window, cx); } else { self.last = None; }
    }
    /// The word he says at the end, in a bubble that grows from its foot.
    fn word(&self, b: Bounds<Pixels>, small: bool, ground: gpui::Hsla, words: gpui::Hsla, window: &mut Window, cx: &mut App) {
        let (u, s) = ((self.end - SAYS) / 0.24, (self.end - HUSHES) / 0.2);
        if u <= 0.0 || s >= 1.0 { return; }
        let seen = if s > 0.0 { 1.0 - into(s) } else { out(u) };
        let back = |t: f32| 1.0 + 2.2 * (t - 1.0).powi(3) + 1.2 * (t - 1.0).powi(2);
        let grown = if s > 0.0 { 1.0 } else { mix(0.6, 1.0, back(unit(u))) };
        let run = TextRun { len: 4, font: gpui::Font { weight: gpui::FontWeight::MEDIUM, ..window.text_style().font() }, color: words.opacity(seen), background_color: None, underline: None, strikethrough: None };
        let line = window.text_system().shape_line(SharedString::from("miau"), px(10.5 * grown), &[run], None);
        let (w, h) = (f32::from(line.width) + 12.0 * grown, 17.0 * grown);
        let foot = b.origin + point(b.size.width * if small { 0.8 } else { 0.84 }, px(if small { 4.0 } else { 14.0 } - if s > 0.0 { 4.0 * into(s) } else { 0.0 }));
        let plate = Bounds::new(point(foot.x, foot.y - px(h)), size(px(w), px(h)));
        let round = px(9.0 * grown);
        window.paint_quad(fill(plate, ground.opacity(seen)).corner_radii(Corners { top_left: round, top_right: round, bottom_right: round, bottom_left: px(3.0 * grown) }).border_widths(px(1.0)).border_color(words.opacity(0.1 * seen)));
        let _ = line.paint(plate.origin + point(px(6.0 * grown), px(0.0)), plate.size.height, TextAlign::Left, None, window, cx);
    }
}
fn frame(sky: bool) -> [f32; 4] { if sky { SKY } else { [FRAME[0] - LOOSE, FRAME[1] - LOOSE, FRAME[2] + 2.0 * LOOSE, FRAME[3] + 2.0 * LOOSE] } }
/// His height for a width.
pub fn tall(wide: f32) -> f32 { wide * FRAME[3] / FRAME[2] }

#[cfg(test)]
mod tests {
    use super::*;
    fn going(all: &[(&str, Work, u8)]) -> Vec<Going> { all.iter().map(|g| (g.0.to_owned(), g.1, g.2)).collect() }
    fn run(t: &mut Typist, seconds: f32) -> bool { let mut lives = true; for _ in 0..(seconds * 60.0) as usize { lives = t.step(1.0 / 60.0); } lives }
    fn save(p: &RenderImage, at: &str) {
        let mut bytes = p.as_bytes(0).unwrap().to_vec();
        for p in bytes.chunks_exact_mut(4) { p.swap(0, 2); }
        image::RgbaImage::from_raw(p.size(0).width.0 as u32, p.size(0).height.0 as u32, bytes).unwrap().save(at).unwrap();
    }
    #[test]
    fn his_face_comes_from_the_work_and_he_rests_when_it_ends() {
        let mut t = Typist::default();
        t.heed("a", &going(&[("1", Work::Working, 0), ("2", Work::Working, 0)]));
        assert_eq!(t.face, Face::Focused);
        // Who does not move makes him impatient first and angry later, never at once.
        t.heed("a", &going(&[("1", Work::Working, 2), ("2", Work::Working, 0)]));
        run(&mut t, 0.1);
        assert_eq!(t.face, Face::Impatient);
        run(&mut t, 1.0);
        assert!(t.face == Face::Angry && t.slam >= 0.0);
        t.heed("a", &going(&[("1", Work::Working, 0), ("2", Work::Failed, 0)]));
        run(&mut t, 0.1);
        assert_eq!(t.face, Face::Startled);
        t.heed("a", &going(&[("1", Work::Done, 0), ("2", Work::Failed, 0)]));
        assert!(t.end < 0.0, "one failed: there is nothing to celebrate");
        assert!(!run(&mut t, 6.0));
        assert_eq!((t.face, t.pose), (Face::Calm, REST));
    }
    #[test]
    fn when_all_end_well_the_stars_go_once() {
        let mut t = Typist::default();
        t.heed("a", &going(&[("1", Work::Working, 0)]));
        run(&mut t, 0.5);
        t.heed("a", &going(&[("1", Work::Done, 0)]));
        run(&mut t, 0.6);
        assert!(t.stars());
        assert!(!run(&mut t, 4.0));
        t.heed("a", &going(&[("1", Work::Done, 0)]));
        assert!(!t.step(0.02) && !t.stars());
        // Coming to a conversation where they had already ended says nothing.
        t.heed("b", &going(&[("9", Work::Done, 0)]));
        assert!(!t.step(0.02) && t.face == Face::Calm);
    }
    #[test]
    fn the_paws_fall_on_their_keys_without_jumps() {
        for hand in 0..2 {
            for b in &TYPED[hand] { let p = paw(hand, b.at + 0.001); assert!(p.key == b.key && p.high < 0.05 && p.deep == 1.0 && (p.x - over(b.key).0).abs() < 0.01); }
            let mut last = paw(hand, 0.0);
            for n in 1..=(CYCLE * 1000.0) as usize { let p = paw(hand, n as f32 / 1000.0); assert!((p.x - last.x).abs() < 0.2 && (p.high - last.high).abs() < 0.2, "{hand} {n}"); last = p; }
        }
    }
    #[test]
    fn the_board_is_turned_to_him() {
        let key = |name: &str| KEYS.iter().find(|k| k.name == name).unwrap();
        // Every row is as wide as the board, and the space bar is on his side, with the numbers on ours.
        for row in 0..ROWS_OF { assert!((KEYS.iter().filter(|k| k.row == row).map(|k| k.wide).sum::<f32>() - WIDE).abs() < 0.001, "{row}"); }
        assert!(key("space").z() < key("z").z() && key("z").z() < key("a").z() && key("a").z() < key("q").z() && key("q").z() < key("1").z());
        // His left is our right.
        assert!(key("esc").x > key("back").x && key("a").x > key("enter").x);
        for (hand, all) in TYPED.iter().enumerate() { assert!(all.iter().all(|b| { let x = over(b.key).0; (x > 0.0) == (hand == 1) && (-5.6..5.0).contains(&x) }), "{hand}"); }
    }
    #[test]
    fn every_face_is_drawn_and_fits() {
        let mut t = Typist::default();
        for face in [Face::Calm, Face::Focused, Face::Aside, Face::Slow, Face::Impatient, Face::Angry, Face::Startled, Face::Glad] { for dark in [false, true] {
            (t.face, t.pose) = (face, face.pose().0);
            let p = t.draw(244.0, false, dark, false).unwrap();
            let (w, bytes) = (p.size(0).width.0 as usize, p.as_bytes(0).unwrap());
            let row = |y: usize| bytes[y * w * 4..(y + 1) * w * 4].chunks_exact(4).filter(|p| p[3] > 200).count();
            if let Ok(at) = std::env::var("BRUH_TYPIST") { save(&t.draw(488.0, false, dark, false).unwrap(), &format!("{at}-{face:?}-{dark}.png")); }
            assert!(row(p.size(0).height.0 as usize / 2) > w / 3, "{face:?}");
            assert!(bytes.chunks_exact(4).filter(|p| p[0] > 250 && p[1] > 250 && p[2] > 250 && p[3] == 255).count() > 200, "{face:?} has no eyes");
        } }
        if let Ok(at) = std::env::var("BRUH_TYPIST") {
            let started = Instant::now();
            for n in 0..100 { t.at = n as f32 * 0.03 % CYCLE; t.pose = FOCUS; let _ = t.draw(244.0, false, false, false); }
            eprintln!("{:.2} ms cada uno", started.elapsed().as_secs_f32() * 10.0);
            save(&t.draw(732.0, false, false, false).unwrap(), &format!("{at}.png"));
        }
    }
}
