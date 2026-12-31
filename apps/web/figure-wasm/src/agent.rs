//! How an agent looks and lives: `apps/desktop/src/crew/avatar.rs` without what draws it in a window, number by number.
use crate::{Figure, Mood, Out, Palette, Pose, Shape, Uniforms, light, rest, rgb, work};
use std::f32::consts::TAU;

/// The hues of the first ten; then each is moved a little, and after thirty they go by the golden angle.
const HUES: [f32; 10] = [0.60, 0.07, 0.38, 0.91, 0.74, 0.145, 0.49, 0.0, 0.27, 0.82];
/// What an agent may be given. The ears go last: they are the ones of Bruh, and nobody has them without being asked.
const SHAPES: [Shape; 6] = [Shape::Lock, Shape::Stone, Shape::Bear, Shape::Rabbit, Shape::Antenna, Shape::Ears];
const LOOKS: [[u32; 7]; 4] = [
    [0xe9faff, 0x889af9, 0x6853ef, 0x308dff, 0x50f5eb, 0x7467ec, 0xc8faff],
    [0xffefbd, 0xffb873, 0xff5478, 0xb34ae7, 0x813dff, 0xfa85d8, 0xffdfad],
    [0xe4ffd8, 0x5ce2b5, 0x16b1aa, 0x2ee385, 0xe0ff77, 0x368a87, 0x95fcdc],
    [0x8a8698, 0x34313f, 0x1d1b25, 0x131119, 0x0b0a10, 0x4a4658, 0x2a2734],
];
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

fn skin_of(n: usize) -> usize { n / 100_000 % 100 }
fn look(n: usize) -> Option<&'static [u32; 7]> { skin_of(n).checked_sub(11).and_then(|i| LOOKS.get(i)) }
fn parts(n: usize) -> (f32, f32, f32) {
    let n = match skin_of(n) { 0 => n % 1000, skin => skin - 1 };
    let band = n / 10;
    let hue = if band < 3 { HUES[n % 10] + band as f32 * 0.033 } else { (n as f32 * 0.61803).fract() };
    (hue, [1.0, 0.76, 0.92][band % 3], [1.0, 1.0, 0.62][band % 3])
}
/// Hue, saturation and brightness as 0xRRGGBB.
fn hsb(h: f32, s: f32, b: f32) -> u32 {
    let h = h.rem_euclid(1.0) * 6.0;
    let (i, f) = (h.floor(), h - h.floor());
    let (p, q, t) = (b * (1.0 - s), b * (1.0 - s * f), b * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as u32 % 6 { 0 => (b, t, p), 1 => (q, b, p), 2 => (p, b, t), 3 => (p, q, b), 4 => (t, p, b), _ => (b, p, q) };
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    byte(r) << 16 | byte(g) << 8 | byte(b)
}
pub fn colors(n: usize) -> [u32; 7] {
    if let Some(l) = look(n) { return *l; }
    let (hue, depth, wash) = parts(n);
    [(0.0, 0.14, 1.0), (-0.02, 0.52, 0.98), (0.0, 0.78, 0.94), (0.035, 0.66, 1.0), (0.07, 0.36, 1.0), (-0.05, 0.64, 0.84), (0.05, 0.20, 1.0)]
        .map(|(shift, sat, light)| hsb(hue + shift, sat * wash, light * depth))
}
/// The light ones, from yellow to sky, have dark eyes.
fn pale(n: usize) -> bool { look(n).is_none() && (0.11..0.56).contains(&parts(n).0) }
fn skin(n: usize) -> Palette { if pale(n) { light(colors(n)) } else { rgb(colors(n)) } }
fn preset(n: usize) -> Option<(Mood, [f32; 2], f32)> { PORTRAITS.get((n / 10_000 % 10).checked_sub(1)?).copied() }
/// How an agent stands: its own silhouette, and its own way of looking and of leaning its head.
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

pub struct Agent {
    guise: usize,
    mood: Mood,
    tilt: f32,
    /// The frame of its still picture, which every gesture leaves from.
    rest: Uniforms,
    /// The frame the turn at work moves the eyes of (`work::frames`).
    page: Uniforms,
}
fn settled(pose: &Pose) -> Uniforms {
    let mut him = Figure::new();
    for _ in 0..60 { him.advance(pose, 1.0 / 60.0) }
    *him.uniforms()
}
impl Agent {
    pub fn new(guise: usize) -> Self {
        let mut it = Self { guise, mood: Mood::Calm, tilt: 0.0, rest: [[0.0; 4]; crate::SIZE], page: [[0.0; 4]; crate::SIZE] };
        it.feel(Mood::Calm);
        it
    }
    pub fn feel(&mut self, mood: Mood) {
        self.mood = mood;
        let pose = pose(self.guise, mood);
        self.tilt = pose.tilt;
        self.rest = settled(&pose);
        if mood == Mood::Thinking { self.page = settled(&Pose { look: [0.0; 2], ..pose }) }
    }
    /// The frame at the second `now`, and how long until the next one.
    pub fn frame(&self, now: f64, poked: f32, still: bool) -> (Out, f64) {
        let quiet = |wait| (Out { uniforms: self.rest, shine: [0.0; 2], up: 0.0, squash: 0.0 }, wait);
        if still { return quiet(rest::ROUND); }
        if self.mood == Mood::Thinking {
            // As `work::frames`, at any moment of the turn.
            let t = (now % work::TURN as f64 / work::TURN as f64) as f32;
            let ([x, y, lean], mut u) = (work::gaze(t), self.page);
            u[8] = [x, y, self.tilt + lean, work::open(t)];
            u[41][0] = (t * TAU).sin();
            let (at, force) = work::shine(t);
            return (Out { uniforms: u, shine: [at, force], up: 0.0, squash: 0.0 }, 0.0);
        }
        // Only who is calm or content does things on its own.
        if !matches!(self.mood, Mood::Calm | Mood::Warm) { return quiet(rest::ROUND); }
        let answers = Some(poked / rest::LONG).filter(|t| (0.0..1.0).contains(t)).map(|t| (rest::own(self.guise)[1], t));
        match answers.map_or_else(|| rest::at(self.guise, now), Ok) {
            Err(wait) => quiet(wait),
            Ok((kind, t)) => {
                // As `rest::frames`.
                let g = rest::gesture(kind, t, [self.rest[8][0], self.rest[8][1]]);
                let mut u = self.rest;
                for i in 0..3 { u[8][i] += g.look[i] }
                u[8][3] = self.rest[8][3].min(g.open);
                u[41][2] = g.smile;
                (Out { uniforms: u, shine: [0.0; 2], up: g.up, squash: g.squash }, 0.0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The same as in the app: whoever changes one has to change the other.
    #[test]
    fn who_chooses_nothing_has_a_face_of_its_own_and_never_the_ears() {
        let all: Vec<_> = (0..10).map(|n| (stance(n).0.key(), colors(n))).collect();
        assert!((0..40).all(|n| stance(n).0 != Shape::Ears));
        assert!((0..10).all(|n| all.iter().filter(|a| **a == all[n]).count() == 1));
    }
    #[test]
    fn at_work_every_moment_is_the_frame_of_the_app() {
        let one = { let mut a = Agent::new(4); a.feel(Mood::Thinking); a };
        let all = work::frames(&pose(4, Mood::Thinking), 96);
        for (n, theirs) in all.iter().enumerate() {
            let (ours, _) = one.frame(n as f64 / 96.0 * work::TURN as f64, -1.0, false);
            let away = ours.uniforms.iter().flatten().zip(theirs.iter().flatten()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(away < 0.001, "{n}: {away}");
        }
    }
    #[test]
    fn a_hop_is_the_one_of_the_app() {
        let one = Agent::new(2);
        let all = rest::frames(&pose(2, Mood::Calm), rest::HOP, 36);
        for (n, theirs) in all.iter().enumerate() {
            let (ours, wait) = one.frame(0.0, n as f32 / 36.0 * rest::LONG, false);
            let away = ours.uniforms.iter().flatten().zip(theirs.iter().flatten()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(away < 0.001 && wait == 0.0, "{n}: {away}");
        }
    }
}
