//! The reactions of the agents' chat: Bruh himself, with his paws and a few props, in loops that close without a jump.
//! `figure/gifs.sh` runs this and packs the frames; `cargo run --release --example gifs -- <folder> [name…]` only draws them,
//! and with `--draft` just one frame of each eight, to try a change.
//!
//! The head is the one of the app, from its shader. Eyes, paws and props are distance fields drawn over it here, so that they
//! bend and turn with the head. The first frame of each loop is its clearest pose: it is what is seen while nothing moves.
use bruh_figure::{Figure, LOOKS, Mood, Palette, Pose, Renderer, rgb};
use std::f32::consts::{PI, TAU};

const W: usize = 320;
const H: usize = 240;
const FRAMES: usize = 48;
/// Samples of each pixel, each way.
const FINE: usize = 2;
const NAMES: [&str; 12] = ["hola", "gracias", "listo", "fiesta", "risa", "pensando", "sorpresa", "amor", "aplausos", "trabajando", "ups", "dormir"];

type P = [f32; 2];
type C = [f32; 3];
fn p(x: f32, y: f32) -> P { [x, y] }
fn add(a: P, b: P) -> P { [a[0] + b[0], a[1] + b[1]] }
fn sub(a: P, b: P) -> P { [a[0] - b[0], a[1] - b[1]] }
fn len(a: P) -> f32 { a[0].hypot(a[1]) }
fn turn(a: P, by: f32) -> P { let (s, c) = by.sin_cos(); [c * a[0] - s * a[1], s * a[0] + c * a[1]] }
fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn blend(a: C, b: C, t: f32) -> C { [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)] }
fn ease(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn hex(n: u32) -> C { [(n >> 16) as f32 / 255.0, (n >> 8 & 255) as f32 / 255.0, (n & 255) as f32 / 255.0] }
/// Goes past the end and comes back, as something light that lands.
fn pop(t: f32) -> f32 { let t = t.clamp(0.0, 1.0) - 1.0; 1.0 + 2.9 * t * t * t + 1.9 * t * t }
fn wrap(t: f32) -> f32 { t.rem_euclid(1.0) }
/// A pulse that goes up and down once between two moments of the loop.
fn hump(t: f32, from: f32, to: f32) -> f32 { let x = (wrap(t) - from) / (to - from); if (0.0..1.0).contains(&x) { (PI * x).sin() } else { 0.0 } }
fn chance(n: usize) -> f32 { ((n as f32 * 12.9898).sin() * 43758.547).rem_euclid(1.0) }

// Distances, in pixels of the picture.
fn stick(q: P, a: P, b: P, r: f32) -> f32 {
    let (pa, ba) = (sub(q, a), sub(b, a));
    let h = ((pa[0] * ba[0] + pa[1] * ba[1]) / (ba[0] * ba[0] + ba[1] * ba[1])).clamp(0.0, 1.0);
    len([pa[0] - ba[0] * h, pa[1] - ba[1] * h]) - r
}
fn slab(q: P, half: P, r: f32) -> f32 {
    let d = [q[0].abs() - half[0] + r, q[1].abs() - half[1] + r];
    len([d[0].max(0.0), d[1].max(0.0)]) + d[0].max(d[1]).min(0.0) - r
}
fn join(a: f32, b: f32, k: f32) -> f32 { let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0); mix(b, a, h) - k * h * (1.0 - h) }
fn heart(q: P, size: f32) -> f32 {
    let (x, y) = ((q[0] / size).abs(), 0.56 - q[1] / size);
    let d = if y + x > 1.0 { len([x - 0.25, y - 0.75]) - 0.353_55 } else {
        let m = 0.5 * (x + y).max(0.0);
        len([x, y - 1.0]).min(len([x - m, y - m])) * (x - y).signum()
    };
    d * size
}
/// Four points with hollow sides.
fn spark(q: P, r: f32) -> f32 { let (x, y) = (q[0].abs() / r, q[1].abs() / r); ((x.max(1e-4).powf(0.56) + y.max(1e-4).powf(0.56)).powf(1.0 / 0.56) - 1.0) * r * 0.42 }
fn drop(q: P, r: f32) -> f32 { join(len(q) - r, stick(q, p(0.0, -r * 0.5), p(0.0, -r * 1.75), r * 0.16), r * 0.95) }

/// How a paw is seen: its pads, its back, on its side as when two are put together, or resting with the toes down.
#[derive(Clone, Copy, PartialEq)]
enum Grip { Open, Back, Flat, Rest }
/// The four toes of a paw held up: where, and how big.
const TOES: [(f32, f32, f32); 4] = [(-14.2, -5.5, 6.4), (-5.4, -14.0, 7.2), (5.4, -14.0, 7.2), (14.2, -5.5, 6.4)];
/// A paw with the toes up: short, round, and no thumb.
fn paw(q: P, grip: Grip) -> f32 {
    match grip {
        Grip::Open | Grip::Back => {
            let mut d = slab(sub(q, p(0.0, 7.0)), p(16.5, 14.0), 13.5);
            for (x, y, r) in TOES { d = join(d, len(sub(q, p(x, y))) - r, 3.8) }
            d
        }
        Grip::Flat => {
            let d = slab(sub(q, p(0.0, 1.0)), p(10.5, 18.5), 10.5);
            join(join(d, len(sub(q, p(-4.6, -15.5))) - 6.6, 2.5), len(sub(q, p(5.0, -14.0))) - 6.4, 2.5)
        }
        Grip::Rest => {
            let mut d = slab(sub(q, p(0.0, -2.0)), p(16.0, 12.5), 12.5);
            for (x, y) in [(-9.6, 6.0), (0.0, 7.6), (9.6, 6.0)] { d = join(d, len(sub(q, p(x, y))) - 6.8, 2.5) }
            d
        }
    }
}
/// The bean of each toe and the big one, soft and pink.
fn pads(q: P) -> f32 {
    let mut d = 1e3f32;
    for (x, y, r) in TOES { let v = turn(sub(q, p(x * 0.98, y + 0.6)), -x * 0.028); d = d.min((len([v[0], v[1] * 0.8]) - r * 0.52) * 0.9) }
    d.min(join(join(len(sub(q, p(0.0, 4.6))) - 5.4, len(sub(q, p(-5.6, 10.0))) - 4.7, 5.0), len(sub(q, p(5.6, 10.0))) - 4.7, 5.0))
}
/// The creases between the toes, where the pads are not seen.
fn creases(q: P, grip: Grip) -> f32 {
    let of = |all: &[(P, P)]| all.iter().fold(1e3f32, |d, (a, b)| d.min(stick(q, *a, *b, 0.95)));
    match grip {
        Grip::Open => 1e3,
        Grip::Back => of(&[(p(-10.6, -11.5), p(-8.6, -5.0)), (p(0.0, -16.5), p(0.0, -8.5)), (p(10.6, -11.5), p(8.6, -5.0))]),
        Grip::Flat => of(&[(p(0.4, -17.0), p(0.4, -9.0))]),
        Grip::Rest => of(&[(p(-4.9, 5.0), p(-4.9, 11.5)), (p(4.9, 5.0), p(4.9, 11.5))]),
    }
}

/// What has been painted under a sample, premultiplied.
#[derive(Clone, Copy, Default)]
struct Ink { c: C, a: f32 }
impl Ink {
    fn put(&mut self, c: C, a: f32) {
        let a = a.clamp(0.0, 1.0);
        for (old, new) in self.c.iter_mut().zip(c) { *old = new * a + *old * (1.0 - a) }
        self.a = a + self.a * (1.0 - a);
    }
    fn flat(&mut self, d: f32, c: C, a: f32) { self.put(c, a * cover(d)) }
    /// Darkens only what is already there, so nothing gets a dark halo over the chat.
    fn shade(&mut self, d: f32, reach: f32, force: f32) { let k = 1.0 - force * (-d.max(0.0) / reach).exp(); for c in &mut self.c { *c *= k } }
    /// A soft solid: rounded towards the edge, lit from above on the left.
    fn solid(&mut self, q: P, field: impl Fn(P) -> f32, round: f32, top: C, low: C, a: f32) {
        let d = field(q);
        if d > 1.0 { return; }
        let g = [field(add(q, p(0.6, 0.0))) - field(sub(q, p(0.6, 0.0))), field(add(q, p(0.0, 0.6))) - field(sub(q, p(0.0, 0.6)))];
        let size = len(g).max(1e-4);
        let edge = 1.0 - (-d / round).clamp(0.0, 1.0);
        let slope = edge * edge;
        let n = [g[0] / size * slope, g[1] / size * slope, (1.0 - slope * slope).max(0.0).sqrt()];
        let lit = n[0] * -0.42 + n[1] * -0.66 + n[2] * 0.62;
        let mut c = blend(low, top, ease(-0.45, 0.95, lit));
        let shine = lit.max(0.0).powf(16.0) * 0.55 + 0.16 * edge.powf(5.0);
        for v in &mut c { *v = (*v + shine * (1.05 - *v)).min(1.0) }
        self.put(c, a * cover(d));
    }
}
/// The samples already smooth the edge: this only avoids steps between them.
fn cover(d: f32) -> f32 { (0.5 - d * 1.1).clamp(0.0, 1.0) }

#[derive(Clone, Copy)]
enum Eye { Open(f32, f32), Smile, Shut, Heart(f32) }
/// How far a point of the face is from an eye, in the radians of the shader. `x` grows away from the nose.
fn eye(e: P, kind: Eye) -> f32 {
    // A piece of a circle with round ends, open downwards, or upwards with `way` at -1.
    let bow = |way: f32, r: f32, open: f32, thick: f32| {
        let v = [e[0].abs(), -way * (e[1] - way * r * 0.62)];
        let (s, c) = open.sin_cos();
        (if c * v[0] > s * v[1] { len(sub(v, [s * r, c * r])) } else { (len(v) - r).abs() }) - thick
    };
    match kind {
        Eye::Open(w, h) => (len([e[0] / w, e[1] / h]) - 1.0) * w.min(h),
        Eye::Smile => bow(1.0, 0.165, 1.32, 0.047),
        Eye::Shut => bow(-1.0, 0.175, 1.1, 0.038),
        Eye::Heart(s) => heart([e[0], e[1] + 0.01], s),
    }
}

/// How the head is in one moment.
#[derive(Clone, Copy)]
struct Head { at: P, wide: f32, tall: f32, tilt: f32, look: P, eyes: [Eye; 2], blush: f32, tint: C }
impl Default for Head { fn default() -> Self { Head { at: p(0.0, 6.0), wide: 1.0, tall: 1.0, tilt: 0.0, look: [0.0; 2], eyes: [Eye::Open(0.16, 0.2); 2], blush: 0.35, tint: [1.0; 3] } } }
impl Head {
    /// Keeps its volume: what it loses in height it gains in width.
    fn press(mut self, by: f32) -> Self { self.tall *= 1.0 - by; self.wide *= 1.0 + by * 0.8; self }
    fn blink(mut self, t: f32, at: f32) -> Self {
        let shut = hump(t - at + 0.05, 0.0, 0.1);
        for e in &mut self.eyes { if let Eye::Open(_, h) = e { *h *= 1.0 - 0.88 * shut } }
        self
    }
    /// From the picture to the head, where its edge is at 1.
    fn inside(&self, q: P) -> P { let v = turn(sub(q, self.at), -self.tilt); [v[0] / (SIDE * self.wide), v[1] / (SIDE * self.tall)] }
    /// And back.
    fn spot(&self, v: P) -> P { add(self.at, turn([v[0] * SIDE * self.wide, v[1] * SIDE * self.tall], self.tilt)) }
}
/// Half the width of the head in the picture.
const SIDE: f32 = 62.0;

/// The head without eyes, as the app draws it, big enough to be stretched.
struct Skin { pixels: Vec<u8>, look: P }
const SKIN: (usize, usize) = (640, 672);
impl Skin {
    fn new(renderer: &mut Renderer, palette: Palette, look: P, t: f32) -> Skin {
        let pose = Pose { head: true, still: true, adaptive: false, palette, mood: Mood::Calm, ..Pose::default() };
        let mut him = Figure::new();
        him.advance(&pose, 0.0);
        let mut u = *him.uniforms();
        // The material goes and comes back, so the loop closes.
        u[7][0] = 2.0 + 0.75 * (TAU * t).sin();
        u[7][1] = 1.0;
        u[8] = [look[0], look[1], 0.0, 1.0];
        // Eyes too small to be seen: the ones of each reaction are drawn here.
        u[9] = [0.001, 0.001, 0.0101, 0.0];
        u[41][0] = 0.0;
        // As when he works: a rounder outline, with only a little of its waves left.
        u[41][3] = 0.72;
        Skin { pixels: renderer.render(&u, SKIN.0 as u32, SKIN.1 as u32).expect("a frame"), look }
    }
    /// Premultiplied colour at a place of the head.
    fn at(&self, v: P) -> ([f32; 3], f32) {
        let scale = SKIN.0 as f32 / 160.0;
        let (x, y) = ((80.0 + self.look[0] * 5.0 + v[0] * 44.0) * scale - 0.5, (84.0 + self.look[1] * 4.0 + v[1] * 44.0) * scale - 0.5);
        if x < 0.0 || y < 0.0 || x >= (SKIN.0 - 1) as f32 || y >= (SKIN.1 - 1) as f32 { return ([0.0; 3], 0.0); }
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
        let get = |i: usize, j: usize, k: usize| self.pixels[(j * SKIN.0 + i) * 4 + k] as f32 / 255.0;
        let one = |k: usize| mix(mix(get(i, j, k), get(i + 1, j, k), fx), mix(get(i, j + 1, k), get(i + 1, j + 1, k), fx), fy);
        ([one(2), one(1), one(0)], one(3))
    }
}

fn face(ink: &mut Ink, q: P, h: &Head, skin: &Skin) {
    let v = h.inside(q);
    if len(v) > 1.3 { return; }
    let (mut c, a) = skin.at(v);
    if a <= 0.0 { return; }
    // The same turn the shader gives to the face.
    let z = (1.0 - v[0] * v[0] - v[1] * v[1]).max(0.0).sqrt();
    let first = turn([v[1], z], h.look[1] * 0.36);
    let second = turn([v[0], first[1]], h.look[0] * 0.47);
    let (lon, lat) = (second[0].atan2(second[1]), first[0].clamp(-1.0, 1.0).asin());
    for (k, t) in c.iter_mut().zip(h.tint) { *k *= t }
    let warm = h.blush * (-((lon.abs() - 0.66) / 0.2).powi(2) - ((lat - 0.3) / 0.13).powi(2)).exp();
    for (k, t) in c.iter_mut().zip([1.0, 0.36, 0.47]) { *k = mix(*k, t * a, warm) }
    let kind = h.eyes[(lon > 0.0) as usize];
    let d = eye([lon.abs() - 0.36, lat - 0.018], kind);
    let (fill, glow) = if matches!(kind, Eye::Heart(_)) { (hex(0xff1f5a), 0.16) } else { ([1.0; 3], 0.3) };
    // A shade around and a light close by: they are seen on a pale skin too.
    let near = (-d.max(0.0) * 15.0).exp();
    for k in &mut c { *k = (*k * (1.0 - 0.2 * near) + glow * near * a * 0.8).min(a) }
    let lit = ease(0.016, -0.016, d);
    for (k, f) in c.iter_mut().zip(fill) { *k = mix(*k, f * a, lit) }
    for (old, new) in ink.c.iter_mut().zip(c) { *old = new + *old * (1.0 - a) }
    ink.a = a + ink.a * (1.0 - a);
}

#[derive(Clone, Copy)]
struct Hand { at: P, tilt: f32, flip: f32, size: f32, grip: Grip }
impl Hand {
    fn new(x: f32, y: f32, grip: Grip) -> Hand { Hand { at: p(x, y), tilt: 0.0, flip: 1.0, size: 1.0, grip } }
    fn far(&self, q: P) -> f32 { let v = turn(sub(q, self.at), -self.tilt); paw([v[0] / self.size * self.flip, v[1] / self.size], self.grip) * self.size }
    /// From the picture to the paw, as it is measured.
    fn own(&self, q: P) -> P { let v = turn(sub(q, self.at), -self.tilt); [v[0] / self.size * self.flip, v[1] / self.size] }
    fn draw(&self, ink: &mut Ink, q: P, skin: (C, C)) {
        ink.shade(self.far(sub(q, p(1.0, 4.0))), 5.0, 0.26);
        ink.solid(q, |q| self.far(q), 9.0 * self.size, skin.0, skin.1, 1.0);
        let v = self.own(q);
        if self.grip == Grip::Open { ink.solid(v, pads, 3.4, blend(skin.0, hex(0xff8fb4), 0.72), blend(skin.1, hex(0xff4f8a), 0.62), 1.0) }
        else { ink.flat(creases(v, self.grip) * self.size, skin.1, 0.62) }
    }
}

/// The colours of each one: his seven, and the light and the dark of the paws.
fn dress(name: &str) -> (Palette, (C, C)) {
    let own = |hexes, light, deep| (rgb(hexes), (hex(light), hex(deep)));
    match name {
        "hola" => (LOOKS[1], (hex(0xb9d6ff), hex(0x5a6cf2))),
        "gracias" => (LOOKS[2], (hex(0xffd2b8), hex(0xf0568e))),
        "listo" => (LOOKS[3], (hex(0xb5f7d0), hex(0x12a58f))),
        "fiesta" => own([0xffd6f6, 0xff7ad9, 0xc04dff, 0x7a5cff, 0x58d0ff, 0xff6fc0, 0xffe0a8], 0xffc4f0, 0x9a45ee),
        "risa" => own([0xfff3b8, 0xffcf45, 0xffa726, 0xff7f3a, 0xffd75e, 0xff9a4a, 0xfff2a6], 0xffe58a, 0xf58220),
        "pensando" => own([0xd6dcff, 0x8a7ff0, 0x6f5ae0, 0x9a62e6, 0xe79be0, 0x6d62d8, 0xc4e2ff], 0xd3ccff, 0x6a55d6),
        "sorpresa" => own([0xffe2c8, 0xff9f6b, 0xff6a55, 0xff5f8c, 0xffc26b, 0xff7f6e, 0xffe9c0], 0xffd0b0, 0xf0564f),
        "amor" => own([0xffe0ea, 0xffa3bd, 0xff7f9f, 0xffa07f, 0xffd9a0, 0xff9cc4, 0xffeddb], 0xffd3df, 0xf0507f),
        "aplausos" => own([0xe2f8ff, 0x72c8ff, 0x2f9bf0, 0x25c3d6, 0x8df5d2, 0x4a8cf0, 0xd0fff2], 0xbdeaff, 0x2a86de),
        "trabajando" => own([0xdbe6ff, 0x7f9bff, 0x5a62ee, 0x8a5cf0, 0x5fd7f5, 0x5a6ae6, 0xc8f4ff], 0xc3d0ff, 0x5560e0),
        "ups" => own([0xe0fbf4, 0x7fe0d2, 0x3bbdb8, 0x5fc9e8, 0xffe7a3, 0x46a6b4, 0xfff0c8], 0xc0f3ea, 0x2f9fa6),
        _ => own([0xb9c6f5, 0x6f78cf, 0x4d50a8, 0x6a5fc4, 0xb59be8, 0x5058b0, 0xc6d8ff], 0xb7bff2, 0x4c4fae),
    }
}

const RED: (C, C) = ([1.0, 0.47, 0.6], [0.93, 0.08, 0.34]);
const GOLD: (C, C) = ([1.0, 0.86, 0.36], [0.98, 0.6, 0.08]);
const WATER: (C, C) = ([0.66, 0.91, 1.0], [0.13, 0.58, 0.96]);

fn stage(name: &str, t: f32) -> Head {
    let h = Head::default();
    let beat = |n: f32| (TAU * n * t).sin();
    let sway = |n: f32| (TAU * n * t).cos();
    match name {
        "hola" => Head { at: p(-22.0 + 2.0 * sway(1.0), 8.0 - 3.0 * sway(2.0).max(-0.4)), tilt: 0.1 + 0.05 * sway(1.0), look: p(0.28 + 0.1 * sway(1.0), -0.1), eyes: [Eye::Open(0.165, 0.215); 2], blush: 0.5, ..h }.press(0.025 * sway(2.0)).blink(t, 0.46),
        "gracias" => {
            // Down, held for a moment, and up.
            let bow = ease(0.0, 1.0, 0.5 + 0.75 * sway(1.0));
            Head { at: p(0.0, 2.0 + 9.0 * bow), tilt: 0.0, look: p(0.0, 0.1 + 0.55 * bow), eyes: [if bow > 0.35 { Eye::Smile } else { Eye::Open(0.155, 0.2 * ease(0.35, 0.1, bow).max(0.12)) }; 2], blush: 0.7, ..h }.press(0.05 * bow)
        }
        "listo" => {
            let hit = hump(t, 0.80, 1.0) - 0.7 * hump(t, 0.68, 0.8);
            Head { at: p(-20.0, 8.0 - 8.0 * hit), tilt: -0.09 + 0.07 * hit, look: p(0.3, -0.05), eyes: [Eye::Open(0.165, 0.215), Eye::Smile], blush: 0.5, ..h }.press(-0.06 * hit + 0.008 * sway(1.0)).blink(t, 0.5)
        }
        "fiesta" => {
            let (up, land) = jump(t);
            Head { at: p(0.0, 22.0 - 24.0 * up), tilt: 0.12 * beat(1.0), look: p(0.2 * beat(1.0), -0.15), eyes: [Eye::Smile; 2], blush: 0.6, ..h }.press(land)
        }
        "risa" => {
            let shake = beat(6.0) * (0.62 + 0.38 * sway(1.0));
            Head { at: p(1.5 * beat(3.0), 8.0 - 4.0 * shake), tilt: -0.1 + 0.1 * beat(1.0), look: p(0.1 * beat(1.0), -0.3 - 0.12 * sway(1.0)), eyes: [Eye::Smile; 2], blush: 0.75, ..h }.press(0.05 * shake)
        }
        "pensando" => Head { at: p(-14.0, 8.0 + 1.6 * beat(1.0)), tilt: 0.1 + 0.05 * sway(1.0), look: p(0.62 + 0.2 * sway(1.0), -0.62 + 0.06 * beat(2.0)), eyes: [Eye::Open(0.145, 0.175), Eye::Open(0.17, 0.215)], blush: 0.15, ..h }.press(0.012 * beat(1.0)).blink(t, 0.55),
        "sorpresa" => {
            // It shrinks, springs up, and trembles.
            let up = burst(t);
            let gulp = hump(t, 0.60, 0.80);
            Head { at: p(0.7 * beat(12.0) * up, 14.0 - 12.0 * up + 7.0 * gulp), look: p(0.0, -0.12 * up), eyes: [Eye::Open(0.15 + 0.075 * up, 0.17 + 0.125 * up); 2], blush: 0.3, ..h }.press(-0.08 * up + 0.12 * gulp)
        }
        "amor" => {
            let beat2 = pulse(t);
            Head { at: p(3.0 * beat(1.0), 14.0 - 2.0 * beat2), tilt: 0.12 * beat(1.0), look: p(0.12 * beat(1.0), -0.08), eyes: [Eye::Heart(0.42 + 0.09 * beat2); 2], blush: 0.65, ..h }.press(-0.03 * beat2)
        }
        "aplausos" => { let c = clap(t); Head { at: p(0.0, 0.0 + 3.5 * c), tilt: 0.07 * beat(1.0), look: p(0.1 * beat(1.0), 0.06), eyes: [Eye::Smile; 2], blush: 0.55, ..h }.press(0.04 * c) }
        "trabajando" => {
            // Along the line, and quickly back.
            let line = wrap(t * 2.0 + 0.4);
            let x = (line / 0.8).min((1.0 - line) / 0.2);
            Head { at: p(0.0, -10.0 + 1.5 * beat(2.0)), tilt: 0.03 * beat(1.0), look: p((ease(0.0, 1.0, x) - 0.5) * 0.7, 0.42), eyes: [Eye::Open(0.155, 0.175); 2], blush: 0.2, ..h }.press(0.01 * beat(4.0)).blink(t, 0.82)
        }
        "ups" => Head { at: p(-10.0 + 1.5 * beat(1.0), 18.0), tilt: -0.13 + 0.03 * beat(2.0), look: p(-0.55 + 0.12 * beat(1.0), 0.2), eyes: [Eye::Open(0.135, 0.16), Eye::Open(0.15, 0.185)], blush: 0.95, ..h }.press(0.035 + 0.012 * beat(2.0)).blink(t, 0.42),
        _ => { let air = 0.5 + 0.5 * sway(1.0); Head { at: p(-14.0, 20.0 - 4.0 * air), tilt: -0.17 + 0.03 * air, look: p(-0.1, 0.22 - 0.1 * air), eyes: [Eye::Shut; 2], blush: 0.4, ..h }.press(0.05 - 0.085 * air) }
    }
}
/// Two hops in a loop: how high, and how pressed on the ground. The first frame is at the top.
fn jump(t: f32) -> (f32, f32) {
    let x = wrap(t * 2.0 + 0.4);
    let up = if x < 0.8 { let k = x / 0.4 - 1.0; 1.0 - k * k } else { 0.0 };
    let press = if x >= 0.8 { 0.15 * (PI * (x - 0.8) / 0.2).sin() } else { -0.07 * (PI * x / 0.8).sin() * (2.0 * PI * x / 0.8).cos().abs() };
    (up, press)
}
/// Up from 0.78 to 0.9, held, and down slowly.
fn burst(t: f32) -> f32 { let x = wrap(t); if x > 0.78 { pop((x - 0.78) / 0.2) } else { ease(0.62, 0.42, x) } }
/// A heart beats twice, and rests.
fn pulse(t: f32) -> f32 { let x = wrap(t * 2.0 + 0.12); hump(x, 0.0, 0.26) + 0.6 * hump(x, 0.27, 0.5) }
/// From 1, paws together, to 0: they come faster than they go. Four each loop.
fn clap(t: f32) -> f32 { let x = wrap(t * 4.0); if x < 0.55 { 1.0 - ease(0.06, 0.55, x) } else { ease(0.55, 1.0, x).powi(2) } }

fn paint(name: &str, t: f32, q: P, h: &Head, skin: &Skin, mitt: (C, C)) -> Ink {
    let mut ink = Ink::default();
    let beat = |n: f32| (TAU * n * t).sin();
    let sway = |n: f32| (TAU * n * t).cos();
    // The ground: tighter and darker the closer he is.
    let gap = (92.0 - h.at[1] - SIDE * h.tall) / 40.0;
    let floor = len([(q[0] - h.at[0]) / (54.0 * h.wide * (1.0 - 0.22 * gap)), (q[1] - 100.0) / 7.0]);
    ink.put(hex(0x2a2550), 0.26 * (1.0 - 0.45 * gap).clamp(0.2, 1.0) * (1.0 - ease(0.15, 1.1, floor)));
    let sparks = |ink: &mut Ink, all: &[(f32, f32, f32, f32)], c: (C, C)| for &(x, y, r, off) in all {
        let k = 0.5 + 0.5 * (TAU * (t + off)).cos();
        let r = r * (0.35 + 0.65 * k);
        ink.solid(q, |q| spark(sub(q, p(x, y)), r), r * 0.4, c.0, c.1, ease(0.05, 0.4, k));
    };
    match name {
        "hola" => {
            face(&mut ink, q, h, skin);
            let wave = beat(3.0) * (0.72 + 0.28 * sway(1.0));
            // It turns at the wrist, which stays.
            let tilt = 0.24 + 0.36 * wave;
            let wrist = p(80.0, 20.0 + 2.0 * sway(2.0));
            Hand { tilt, size: 1.46, ..Hand::new(wrist[0] + 30.0 * tilt.sin(), wrist[1] - 30.0 * tilt.cos(), Grip::Open) }.draw(&mut ink, q, mitt);
            for (side, r) in [(-1.0, 49.0), (1.0, 49.0)] {
                let v = turn(sub(q, p(88.0, -18.0)), -0.2);
                let a = v[0].atan2(-v[1]) - side * 1.02;
                let span = 0.22;
                let near = a.clamp(-span, span);
                let d = len([(a - near) * r, len(v) - r]) - 2.6;
                ink.flat(d, mitt.1, 0.25 + 0.7 * ease(-0.1, 0.8, side * wave));
            }
        }
        "gracias" => {
            face(&mut ink, q, h, skin);
            let bow = ease(0.0, 1.0, 0.5 + 0.75 * sway(1.0));
            for side in [-1.0, 1.0] { Hand { tilt: side * -0.07, flip: side, size: 1.12, ..Hand::new(side * 9.5, 62.0 + 3.0 * bow, Grip::Flat) }.draw(&mut ink, q, mitt); }
            for (n, x) in [-88.0, 86.0, -66.0, 70.0].into_iter().enumerate() {
                let k = wrap(t + 0.42 + n as f32 * 0.25);
                let at = p(x + 6.0 * (TAU * k).sin(), 34.0 - 96.0 * k);
                let size = [23.0, 26.0, 16.0, 18.0][n] * pop(k * 4.0).max(0.01);
                ink.solid(q, |q| heart(turn(sub(q, at), 0.2 * (TAU * k).cos()), size), size * 0.3, RED.0, RED.1, ease(1.0, 0.72, k));
            }
        }
        "listo" => {
            // Down for an instant, up past its place, and still.
            let x = wrap(t);
            let up = if x > 0.8 { pop((x - 0.8) / 0.2) } else { 1.0 - 0.45 * hump(x, 0.62, 0.98) };
            let rays = if x > 0.86 { (x - 0.86) / 0.3 } else if x < 0.16 { (x + 0.14) / 0.3 } else { 1.0 };
            let hub = p(60.0, 16.0);
            for n in 0..7 {
                let v = turn(sub(q, hub), -(n as f32 - 3.0) * 0.46);
                let (from, to) = (44.0 + 18.0 * ease(0.0, 1.0, rays), 44.0 + 27.0 * ease(0.0, 0.6, rays));
                if to > from { ink.flat(stick(v, p(0.0, -from), p(0.0, -to), 2.7), if n % 2 == 0 { GOLD.1 } else { hex(0x18b893) }, ease(1.0, 0.55, rays)); }
            }
            face(&mut ink, q, h, skin);
            let him = Hand { tilt: 0.1 - 0.5 * (1.0 - up), size: 1.6 * (0.72 + 0.28 * up), ..Hand::new(hub[0], hub[1] + 6.0 + 34.0 * (1.0 - up), Grip::Open) };
            him.draw(&mut ink, q, mitt);
            // Without a thumb to put up, what says that it is done is a tick on its pad.
            let v = him.own(q);
            ink.flat(stick(v, p(-4.6, 7.4), p(-1.4, 10.4), 1.5).min(stick(v, p(-1.4, 10.4), p(4.8, 3.8), 1.5)) * him.size, [1.0; 3], 1.0);
        }
        "fiesta" => {
            let paper = [0xff4f7b, 0xffc02e, 0x2fc9a5, 0x3f9bff, 0xa05cff, 0xff8a3c];
            let rain = |ink: &mut Ink, near: bool| for n in 0..30 {
                if (n % 3 == 0) != near { continue; }
                let k = wrap(t * if n % 2 == 0 { 1.0 } else { 2.0 } + chance(n));
                let x = -150.0 + 300.0 * chance(n + 50) + 9.0 * (TAU * (k * 2.0 + chance(n + 9))).sin();
                let v = turn(sub(q, p(x, -122.0 + 228.0 * k)), TAU * (k + chance(n + 7)));
                // Seen from the side as it turns.
                let flat = (TAU * (k * 3.0 + chance(n + 31))).cos().abs().max(0.22);
                let d = if n % 4 == 0 { len([v[0], v[1] / flat]) - 4.2 } else { slab(v, p(3.2, 5.8 * flat), 1.0) };
                ink.flat(d, blend(hex(paper[n % 6]), [1.0; 3], 0.25 * (1.0 - flat)), ease(0.0, 0.08, k) * ease(1.0, 0.86, k));
            };
            rain(&mut ink, false);
            let (up, _) = jump(t);
            for side in [-1.0, 1.0] { Hand { tilt: side * (0.3 + 0.32 * beat(2.0)), flip: side, size: 1.16, ..Hand::new(side * 86.0, h.at[1] - 16.0 - 12.0 * up, Grip::Open) }.draw(&mut ink, q, mitt); }
            face(&mut ink, q, h, skin);
            // The hat sits on the head and follows it.
            let base = h.spot(p(0.1, -0.84));
            let v = turn(sub(q, base), -(h.tilt + 0.13));
            let cone = |v: P| { let k = ((v[1] + 47.0) / 53.0).clamp(0.0, 1.0); ((v[0].abs() - 24.0 * k) * 0.91).max(v[1] - 5.0 - 3.0 * (1.0 - (v[0] / 24.0).powi(2))).max(-47.0 - v[1]) - 1.5 };
            ink.shade(cone(sub(v, p(0.0, 4.0))), 4.0, 0.25);
            let band = wrap((v[1] + v[0] * 0.45) / 17.0) < 0.5;
            let (light, deep) = if band { GOLD } else { (hex(0xff8fb4), hex(0xf0407c)) };
            ink.solid(v, cone, 13.0, light, deep, 1.0);
            ink.solid(v, |v| len(sub(v, p(0.0, -48.0))) - 7.5 - 0.9 * (v[0].atan2(v[1] + 48.0) * 9.0).cos(), 7.0, [1.0; 3], hex(0x7fd4ff), 1.0);
            rain(&mut ink, true);
        }
        "risa" => {
            face(&mut ink, q, h, skin);
            for side in [-1.0f32, 1.0] {
                // One drop held at each eye and others that jump out.
                let eye = h.spot(p(side * 0.80, 0.02));
                for n in 0..3 {
                    let k = wrap(t * 2.0 + n as f32 / 3.0 + if side > 0.0 { 0.16 } else { 0.0 });
                    let at = add(eye, p(side * (8.0 + 62.0 * k), -34.0 * k + 92.0 * k * k));
                    let way = (side * 62.0).atan2(-34.0 + 184.0 * k);
                    let r = 6.6 * (1.0 - 0.45 * k);
                    ink.solid(turn(sub(q, at), way), |v| drop(v, r), r, WATER.0, WATER.1, ease(0.0, 0.1, k) * ease(1.0, 0.75, k));
                }
                let r = 10.5 + 1.2 * beat(6.0);
                ink.shade(len(sub(q, add(eye, p(0.0, 3.0)))) - r, 4.0, 0.2);
                ink.solid(turn(sub(q, eye), side * 0.75), |v| drop(v, r), r, WATER.0, WATER.1, 1.0);
            }
        }
        "pensando" => {
            face(&mut ink, q, h, skin);
            let tap = 2.5 * hump(wrap(t * 2.0), 0.55, 0.85);
            let chin = add(h.spot(p(0.42, 0.98)), p(0.0, 0.0));
            Hand { tilt: -0.34, size: 1.16, ..Hand::new(chin[0] - 4.0, chin[1] - 15.0 - tap, Grip::Back) }.draw(&mut ink, q, mitt);
            let float = 2.0 * beat(1.0);
            let cloud = (hex(0xffffff), hex(0xb9b2f0));
            ink.solid(q, |q| len(sub(q, p(55.0, -30.0 + float * 0.4))) - 4.5, 4.5, cloud.0, cloud.1, 1.0);
            ink.solid(q, |q| len(sub(q, p(67.0, -46.0 + float * 0.7))) - 7.5, 7.5, cloud.0, cloud.1, 1.0);
            let puff = |q: P| { let v = sub(q, p(100.0, -78.0 + float)); let mut d = slab(v, p(38.0, 19.0), 19.0); for (x, y, r) in [(-17.0, -13.0, 16.0), (8.0, -16.0, 19.0), (26.0, -5.0, 16.0), (-4.0, 11.0, 17.0)] { d = join(d, len(sub(v, p(x, y))) - r, 5.0); } d };
            ink.solid(q, puff, 15.0, cloud.0, cloud.1, 1.0);
            for n in 0..3 {
                // One after another, as when somebody types.
                let k = hump(t + 0.86 - n as f32 * 0.13, 0.0, 0.42).max(hump(t + 0.36 - n as f32 * 0.13, 0.0, 0.42));
                ink.flat(len(sub(q, p(83.0 + 17.0 * n as f32, -77.0 + float - 6.0 * k))) - 5.0 - 1.0 * k, blend(hex(0x8f86d8), hex(0x5b3fe0), k), 1.0);
            }
        }
        "sorpresa" => {
            let up = burst(t);
            for n in 0..10 {
                let a = (n as f32 + 0.5) / 10.0 * TAU;
                let v = turn(sub(q, h.at), -a);
                if a > 2.2 && a < 4.1 { continue; }
                let long = if n % 2 == 0 { 19.0 } else { 11.0 };
                let from = SIDE + 13.0 + 14.0 * up;
                ink.flat(stick(v, p(0.0, -from), p(0.0, -from - long * up.max(0.01)), 3.0), if n % 2 == 0 { GOLD.1 } else { hex(0xff5f7a) }, ease(0.25, 0.85, up));
            }
            face(&mut ink, q, h, skin);
            for side in [-1.0f32, 1.0] {
                let at = h.spot(p(side * 0.86, mix(0.98, 0.56, up)));
                Hand { tilt: side * -0.3, flip: -side, size: 1.08, ..Hand::new(at[0], at[1], Grip::Back) }.draw(&mut ink, q, mitt);
            }
        }
        "amor" => {
            for (n, x) in [-104.0, 100.0, -78.0, 82.0, -122.0, 122.0].into_iter().enumerate() {
                let k = wrap(t + 0.3 + n as f32 * 0.37);
                let at = p(x + 9.0 * (TAU * (k + n as f32 * 0.3)).sin(), 66.0 - 158.0 * k);
                let size = [36.0, 40.0, 22.0, 24.0, 18.0, 20.0][n] * pop(k * 4.5).max(0.01);
                let c = if n % 2 == 0 { RED } else { (hex(0xffb0c8), hex(0xff5c93)) };
                ink.solid(q, |q| heart(turn(sub(q, at), 0.24 * (TAU * k).sin()), size), size * 0.3, c.0, c.1, ease(1.0, 0.76, k));
            }
            face(&mut ink, q, h, skin);
        }
        "aplausos" => {
            face(&mut ink, q, h, skin);
            let c = clap(t);
            let x = wrap(t * 4.0);
            let mid = p(0.0, 56.0);
            // They ring out just after they meet.
            let ring = x / 0.5;
            // To the sides, clear of his eyes.
            if ring < 1.0 { for n in 0..6 {
                let side = if n < 3 { -1.0 } else { 1.0 };
                let v = turn(sub(q, mid), -side * (1.2 + 0.36 * (n % 3) as f32));
                let from = 40.0 + 26.0 * ease(0.0, 1.0, ring);
                ink.flat(stick(v, p(0.0, -from), p(0.0, -from - 13.0 * (1.0 - ring)), 2.9), GOLD.1, ease(1.0, 0.5, ring));
            } }
            for side in [-1.0, 1.0] { Hand { tilt: side * mix(0.62, 0.17, c), flip: side, size: 1.22, ..Hand::new(side * mix(40.0, 11.0, c), mid[1] + 4.0 * (1.0 - c), Grip::Flat) }.draw(&mut ink, q, mitt); }
            sparks(&mut ink, &[(-104.0, -36.0, 13.0, 0.0), (106.0, -46.0, 15.0, 0.35), (-88.0, -78.0, 9.0, 0.6), (92.0, 4.0, 9.0, 0.75)], GOLD);
        }
        "trabajando" => {
            // What he writes comes out in lines of colours.
            for n in 0..6 {
                let k = wrap(t + n as f32 / 6.0 + 0.05);
                let side = if n % 2 == 0 { -1.0 } else { 1.0 };
                let at = p(side * (88.0 + 14.0 * chance(n + 3)), 46.0 - 128.0 * k);
                let long = 9.0 + 9.0 * chance(n + 11);
                let c = [0x5a62ee, 0x25b9e8, 0xa05cff, 0x2fc9a5, 0xff6f9c, 0xffb02e][n];
                ink.solid(q, |q| slab(sub(q, at), p(long, 4.2), 4.2), 4.2, blend(hex(c), [1.0; 3], 0.3), hex(c), ease(0.0, 0.16, k) * ease(1.0, 0.7, k));
            }
            face(&mut ink, q, h, skin);
            // The light of the screen on his chin.
            let glow = (1.0 - ease(14.0, 62.0, len([(q[0]) * 0.55, q[1] - 48.0]))) * 0.4 * (0.85 + 0.15 * beat(4.0));
            for (k, l) in ink.c.iter_mut().zip([0.62, 0.95, 1.0]) { *k = mix(*k, l * ink.a, glow * ink.a) }
            let lid = |q: P| slab(sub(q, p(0.0, 66.0)), p(57.0, 32.0), 9.0);
            ink.shade(lid(sub(q, p(0.0, -3.0))), 6.0, 0.22);
            ink.solid(q, |q| slab(sub(q, p(0.0, 99.0)), p(72.0, 5.0), 5.0), 5.0, hex(0xe6e9fb), hex(0x8088b8), 1.0);
            ink.solid(q, lid, 7.0, hex(0xdfe3fa), hex(0x99a0cf), 1.0);
            // His own head, small, as the mark on the lid.
            let ear = |side: f32| { let k = ((62.0 - q[1]) / 7.0).clamp(0.0, 1.0); stick(q, p(side * 5.2, 62.0), p(side * 7.6, 55.0), mix(4.4, 0.9, k)) };
            let logo = join(len([q[0] / 0.98, q[1] - 65.5]) - 9.6, ear(-1.0).min(ear(1.0)), 1.0);
            ink.flat(logo, hex(0x6a72dc), 1.0);
            for side in [-1.0, 1.0] { ink.flat(len([(q[0] - side * 3.6) / 0.8, q[1] - 65.0]) - 2.1, [1.0; 3], 1.0); }
            for side in [-1.0f32, 1.0] {
                let down = (beat(6.0) * side).max(0.0);
                Hand { tilt: side * -0.25, flip: -side, size: 1.2, ..Hand::new(side * 68.0, 81.0 - 9.0 * down, Grip::Rest) }.draw(&mut ink, q, mitt);
            }
        }
        "ups" => {
            // From above, scratching with its toes.
            let at = add(h.spot(p(0.92, -0.98)), p(3.5 * beat(4.0), 2.5 * beat(4.0)));
            face(&mut ink, q, h, skin);
            Hand { tilt: -2.35 + 0.14 * beat(4.0), flip: -1.0, size: 1.12, ..Hand::new(at[0], at[1], Grip::Back) }.draw(&mut ink, q, mitt);
            // It grows at the temple, slides and falls.
            let k = wrap(t + 0.4);
            let r = 10.0 * pop(k * 3.2).max(0.01);
            let sweat = add(h.spot(p(-0.8, -0.52)), p(-3.0 - 7.0 * k, 52.0 * ease(0.3, 1.0, k)));
            ink.shade(len(sub(q, add(sweat, p(0.0, 3.0)))) - r, 3.0, 0.2);
            ink.solid(sub(q, sweat), |v| drop(v, r), r, WATER.0, WATER.1, ease(1.0, 0.84, k));
        }
        _ => {
            face(&mut ink, q, h, skin);
            let air = 0.5 + 0.5 * sway(1.0);
            // A nightcap: it hugs the head, and its tip falls to one side and lags behind the breath.
            let lag = (TAU * (t - 0.12)).cos();
            let (a, b, tip) = (p(0.06, -0.92), p(0.62, -1.3), p(1.2 + 0.03 * lag, -0.62 + 0.05 * lag));
            let cap = |q: P| {
                let mut d = 1e3;
                let at = |k: f32| h.spot([0, 1].map(|i| (1.0 - k) * (1.0 - k) * a[i] + 2.0 * k * (1.0 - k) * b[i] + k * k * tip[i]));
                for n in 0..10 {
                    let (from, to) = (n as f32 / 10.0, (n + 1) as f32 / 10.0);
                    let (start, end) = (at(from), at(to));
                    let (pa, ba) = (sub(q, start), sub(end, start));
                    let along = ((pa[0] * ba[0] + pa[1] * ba[1]) / (ba[0] * ba[0] + ba[1] * ba[1])).clamp(0.0, 1.0);
                    d = join(d, len([pa[0] - ba[0] * along, pa[1] - ba[1] * along]) - mix(37.0, 5.0, mix(from, to, along).powf(0.9)), 1.5);
                }
                // Above the band only.
                let v = h.inside(q);
                d.max((v[1] + 0.60 - 0.13 * v[0] - 0.12 * v[0] * v[0]) * SIDE * if v[0] > 0.78 { 0.0 } else { 1.0 } - if v[0] > 0.78 { 99.0 } else { 0.0 })
            };
            ink.solid(q, cap, 17.0, hex(0x8f9bff), hex(0x3a3fb0), 1.0);
            let band = |q: P| { let v = h.inside(q); let x = v[0].clamp(-0.72, 0.76); len([(v[0] - x) * SIDE, (v[1] + 0.60 - 0.13 * x - 0.12 * x * x) * SIDE]) - 7.5 };
            ink.shade(band(sub(q, p(0.0, 4.0))), 4.0, 0.22);
            ink.solid(q, band, 7.5, [1.0; 3], hex(0xb4bcf0), 1.0);
            ink.solid(q, |q| len(sub(q, h.spot(tip))) - 10.5, 9.0, [1.0; 3], hex(0xb4bcf0), 1.0);
            for n in 0..3 {
                let k = wrap(t + 0.16 + n as f32 / 3.0);
                let s = mix(6.0, 15.0, k) * (0.94 + 0.06 * air);
                let at = p(62.0 + 52.0 * k + 6.0 * (TAU * k).sin(), 4.0 - 98.0 * k);
                let v = turn(sub(q, at), -0.16 + 0.14 * (TAU * k).sin());
                let w = s * 0.2;
                let z = |v: P| stick(v, p(-s * 0.62, -s * 0.8), p(s * 0.62, -s * 0.8), w).min(stick(v, p(s * 0.62, -s * 0.8), p(-s * 0.62, s * 0.8), w)).min(stick(v, p(-s * 0.62, s * 0.8), p(s * 0.62, s * 0.8), w));
                ink.solid(v, z, w, hex(0xa9b1ff), hex(0x5a5fe0), ease(0.0, 0.18, k) * ease(1.0, 0.75, k));
            }
        }
    }
    ink
}

fn save(path: &std::path::Path, pixels: &[u8]) {
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), W as u32, H as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::Fast);
    encoder.write_header().unwrap().write_image_data(pixels).unwrap();
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(args.next().expect("a folder for the frames"));
    let (flags, asked): (Vec<String>, Vec<String>) = args.partition(|a| a.starts_with("--"));
    let (step, fine) = if flags.iter().any(|f| f == "--draft") { (8, 1) } else { (1, FINE) };
    let mut renderer = Renderer::new().unwrap();
    for name in NAMES.into_iter().filter(|n| asked.is_empty() || asked.iter().any(|a| a == n)) {
        let folder = out.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        let (palette, mitt) = dress(name);
        let frames: Vec<_> = (0..FRAMES).step_by(step).map(|n| { let t = n as f32 / FRAMES as f32; let h = stage(name, t); (n, t, h, Skin::new(&mut renderer, palette, h.look, t)) }).collect();
        let folder = &folder;
        std::thread::scope(|s| for some in frames.chunks(frames.len().div_ceil(6)) {
            s.spawn(move || for (n, t, h, skin) in some {
                let mut pixels = vec![0u8; W * H * 4];
                for (i, px) in pixels.chunks_exact_mut(4).enumerate() {
                    let mut sum = Ink::default();
                    for k in 0..fine * fine {
                        let off = |k: usize| (k as f32 + 0.5) / fine as f32;
                        let q = p((i % W) as f32 + off(k % fine) - W as f32 / 2.0, (i / W) as f32 + off(k / fine) - H as f32 / 2.0);
                        let one = paint(name, *t, q, h, skin, mitt);
                        for (a, b) in sum.c.iter_mut().zip(one.c) { *a += b }
                        sum.a += one.a;
                    }
                    if sum.a <= 0.0 { continue; }
                    for (to, c) in px.iter_mut().zip(sum.c) { *to = (c / sum.a * 255.0).round().clamp(0.0, 255.0) as u8 }
                    px[3] = (sum.a / (fine * fine) as f32 * 255.0).round() as u8;
                }
                save(&folder.join(format!("{n:02}.png")), &pixels);
            });
        });
    }
}
