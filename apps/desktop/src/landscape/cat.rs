//! The cat: a silhouette made of a few round shapes, set in dots of a point like the rest of the land. And what whoever walks the
//! ground does, the cat or a provider's character (`pet.rs`): it walks, sits, stops to look at the pointer and trots to where
//! someone clicked. Only the cat washes and crouches before it jumps: the others have no drawing for that.
use super::{engrave::Sheet, fraction, pet::{BLINK, Kind, P, Pet, STEPS, TALL, WIDE, rest, rod}, world::hash};
use gpui::RenderImage;
use std::{f32::consts::TAU, sync::Arc};

/// How much ground a step of the four legs covers.
pub(super) const STRIDE: f32 = 30.0;
const WALK: f32 = 17.0;
const RUN: f32 = 52.0;
/// Reach a trot in a quarter second. The same limit applies when it turns and when it stops.
const ACCEL: f32 = RUN / 0.25;
/// How high it jumps.
const JUMP: f32 = 20.0;
/// It gathers itself before it jumps.
const CROUCH: f32 = 0.11;
pub const HOP: f32 = 0.62;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mode { Walk, Sit, Hop, Look, Groom }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape { Walk, Sit, Crouch, Groom, /* Only Claude and Codex have these. */ Look, Hop }
/// Which drawing: the frame of a walk or of a rest, which way it faces and whether it looks up. Claude and
/// Codex also blink on their feet.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Pose { pub shape: Shape, pub frame: usize, pub right: bool, pub up: bool, pub blink: bool }

/// `x` is where its left side is, counted from the middle of the chat: it does not move when the window does.
#[derive(Clone, Copy, Debug)]
pub struct Walker { pub x: f32, goal: f32, speed: f32, right: bool, pub mode: Mode, t: f32, hurry: bool, turns: u32, away: f32, up: bool }
impl Walker {
    pub fn new() -> Walker { Walker { x: f32::NAN, goal: 0.0, speed: 0.0, right: true, mode: Mode::Sit, t: 0.0, hurry: false, turns: 0, away: 0.0, up: false } }
    #[cfg(feature = "puppet")]
    pub fn put(&mut self, x: f32) { *self = Walker { x, goal: x, ..Walker::new() }; }
    /// `lo` and `hi` are where its left side may be; a narrower window pushes it back in. `pointer` is where the pointer rests, if
    /// near enough to the ground to be worth a look.
    pub fn step(&mut self, dt: f32, lo: f32, hi: f32, pointer: Option<(f32, f32)>) {
        let hi = hi.max(lo);
        if self.x.is_nan() { self.x = lo + (hi - lo) * 0.3; }
        (self.x, self.goal) = (self.x.clamp(lo, hi), self.goal.clamp(lo, hi));
        self.t += dt;
        let middle = self.x + WIDE / 2.0;
        let near = pointer.filter(|&(x, d)| (x - middle).abs() < 120.0 && d > -130.0);
        if let Some((x, d)) = near && matches!(self.mode, Mode::Sit | Mode::Groom | Mode::Walk | Mode::Look) && !self.hurry {
            // On its way, it comes to a stop before it looks.
            let dv = ACCEL * dt;
            if self.mode == Mode::Walk && self.speed.abs() > dv { self.advance(self.speed - dv.copysign(self.speed), dt, lo, hi); return; }
            self.speed = 0.0;
            if self.mode != Mode::Look { (self.mode, self.t) = (Mode::Look, 0.0); }
            // It does not turn for a pointer just over it.
            if (x - middle).abs() > 12.0 { self.right = x > middle; }
            (self.up, self.away) = (d < -52.0, 0.0);
            return;
        }
        match self.mode {
            Mode::Walk => {
                let far = self.goal - self.x;
                // Leave room for braking after this step, even on a short trip.
                let dv = ACCEL * dt;
                let brake = ((dv * dv + 2.0 * ACCEL * far.abs()).sqrt() - dv).max(0.0);
                let target = if self.hurry { RUN } else { WALK }.min(brake).copysign(far);
                let next = self.speed + (target - self.speed).clamp(-dv, dv);
                let travel = (self.speed + next) * 0.5 * dt;
                if far.abs() < 0.1 || travel * far.signum() >= far.abs() {
                    self.x = self.goal;
                    (self.mode, self.t, self.hurry, self.speed) = (Mode::Sit, 0.0, false, 0.0);
                } else {
                    self.advance(next, dt, lo, hi);
                }
            }
            Mode::Sit => if self.t > 3.5 + 4.0 * fraction(self.turns as f32 * 0.754) {
                self.turns += 1;
                // Now and then it washes before going on.
                if hash(self.turns as i32, 131) > 0.62 { (self.mode, self.t) = (Mode::Groom, 0.0); } else { self.go(lo, hi); }
            },
            Mode::Groom => if self.t > 2.8 { self.go(lo, hi); },
            Mode::Look => { self.away += dt; if self.away > 1.4 { (self.mode, self.t, self.up) = (Mode::Sit, 0.0, false); } }
            // A call in midair changes where it goes next without cutting the jump short.
            Mode::Hop => if self.t >= CROUCH + HOP { (self.mode, self.t) = (if self.hurry { Mode::Walk } else { Mode::Sit }, 0.0); },
        }
    }
    /// Goes on at the speed it changes to. It faces where it moves, so in a turn it brakes before it looks round.
    fn advance(&mut self, next: f32, dt: f32, lo: f32, hi: f32) {
        let travel = (self.speed + next) * 0.5 * dt;
        self.speed = next;
        if travel != 0.0 { self.right = travel > 0.0; }
        self.x = (self.x + travel).clamp(lo, hi);
    }
    fn go(&mut self, lo: f32, hi: f32) {
        // The golden turn: places that do not repeat soon, with nothing random to keep. It does not wander farther than is seen
        // from the middle, however wide the window.
        let (lo, hi) = (lo.max(-520.0), hi.min(460.0).max(lo.max(-520.0)));
        self.goal = lo + (hi - lo) * fraction(self.turns as f32 * 0.618);
        (self.right, self.mode, self.t) = (self.goal > self.x, Mode::Walk, 0.0);
    }
    /// Someone clicked at `at`: if the click `touched` it, it jumps; elsewhere, it trots there, after turning round if need be.
    pub fn call(&mut self, at: f32, touched: bool) {
        self.up = false;
        if touched {
            if self.mode != Mode::Hop { (self.mode, self.t, self.hurry, self.speed) = (Mode::Hop, 0.0, false, 0.0); }
            return;
        }
        (self.goal, self.hurry) = (at - WIDE / 2.0, true);
        if !matches!(self.mode, Mode::Walk | Mode::Hop) { (self.mode, self.t) = (Mode::Walk, 0.0); }
    }
    /// Whether its legs or its jump are going, which asks for a finer clock than resting.
    pub fn moving(&self) -> bool { matches!(self.mode, Mode::Walk | Mode::Hop) }
    /// Whether it moves fast enough to be drawn at every frame.
    pub fn quick(&self) -> bool { self.mode == Mode::Hop || (self.mode == Mode::Walk && self.hurry) }
    /// A thrown thing draws a parabola.
    pub fn lift(&self) -> f32 {
        if self.mode != Mode::Hop { return 0.0; }
        let t = ((self.t - CROUCH) / HOP).clamp(0.0, 1.0);
        4.0 * JUMP * t * (1.0 - t)
    }
    /// How `pet` looks at second `now`.
    pub fn pose(&self, now: f32, pet: Pet) -> Pose {
        let (cat, whole) = (pet == Pet::Roaming(Kind::Cat), !matches!(pet, Pet::Roaming(_)));
        let stride = if whole { super::portrait::STRIDE } else if cat { STRIDE } else { super::pet::STRIDE };
        let (shape, frame) = match self.mode {
            // The legs follow the ground, not the clock, or they would slide. Mirrored, the ground goes the other way.
            Mode::Walk => {
                let x = if self.right { self.x } else { -self.x };
                (Shape::Walk, (fraction(x / stride) * STEPS as f32) as usize % STEPS)
            }
            Mode::Sit => (Shape::Sit, rest(now)),
            // Attentive: still, only the blink.
            Mode::Look if whole => (Shape::Look, 0),
            Mode::Look => (Shape::Sit, if rest(now) == BLINK { BLINK } else { 0 }),
            // Arms up and feet in as it goes up; its eyes shut on the ground.
            Mode::Hop if whole => (Shape::Hop, (self.lift() / 10.0).round() as usize),
            Mode::Hop => if !cat { (Shape::Walk, 0) } else if self.t < CROUCH { (Shape::Crouch, 0) } else { (Shape::Walk, 2) },
            Mode::Groom => if cat { (Shape::Groom, (self.t * 4.0) as usize % 2) } else { (Shape::Sit, rest(now)) },
        };
        let blink = whole && if shape == Shape::Hop { frame == 0 } else { rest(now) == BLINK };
        Pose { shape, frame, right: self.right, up: cat && self.up && self.mode == Mode::Look, blink }
    }
}

fn ball(p: P, c: P, r: f32) -> f32 { (p.0 - c.0).hypot(p.1 - c.1) - r }
fn corner(p: P, a: P, b: P, c: P) -> f32 {
    let side = |a: P, b: P| ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)) / (b.0 - a.0).hypot(b.1 - a.1);
    -side(a, b).min(side(b, c)).min(side(c, a))
}
/// Two shapes that run into each other.
fn melt(a: f32, b: f32, k: f32) -> f32 { let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0); b + (a - b) * h - k * h * (1.0 - h) }
fn tail(p: P, all: [P; 4], thick: f32) -> f32 {
    let at = |t: f32| { let u = 1.0 - t; let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t]; (0..4).fold((0.0, 0.0), |s, i| (s.0 + all[i].0 * k[i], s.1 + all[i].1 * k[i])) };
    (0..9).map(|n| { let t = n as f32 / 9.0; rod(p, at(t), at(t + 1.0 / 9.0), thick * (1.0 - 0.4 * t)) }).fold(f32::MAX, f32::min)
}
fn head(p: P, c: P) -> f32 {
    let q = (p.0 - c.0, p.1 - c.1);
    let skull = melt(ball(q, (0.0, 0.0), 6.9), ball(q, (4.6, 2.6), 3.3), 2.0);
    skull.min(corner(q, (-6.4, -2.6), (-4.6, -11.2), (0.0, -6.0))).min(corner(q, (0.6, -6.2), (4.6, -11.0), (6.0, -2.8)))
}
/// Inside is negative: what is near, what is far behind it, and where the eye is. `low` sinks its body over its paws.
fn walking(p: P, step: usize, low: f32) -> (f32, f32, P) {
    let phase = step as f32 / STEPS as f32 * TAU;
    let bob = 0.8 * (phase * 2.0).sin() + low;
    let up = |x: f32, y: f32| (x, y + bob);
    let leg = |hip: P, of: f32, back: bool| {
        let a = phase + of;
        let foot = (hip.0 + 6.8 * a.cos(), 46.8 - 4.2 * (-a.sin()).max(0.0));
        let knee = ((hip.0 + foot.0) / 2.0 + if back { -2.2 - low * 0.8 } else { 1.4 }, (hip.1 + foot.1) / 2.0);
        rod(p, hip, knee, 3.0).min(rod(p, knee, foot, 2.0)).min(rod(p, foot, (foot.0 + 2.2, foot.1 + 0.3), 1.6))
    };
    let trunk = melt(rod(p, up(19.0, 28.5), up(40.0, 27.5), 7.0), ball(p, up(42.0, 27.0), 6.6), 4.0);
    let neck = melt(trunk, rod(p, up(43.0, 25.0), up(50.0, 19.0), 4.6), 3.5);
    let sway = 3.0 * phase.sin();
    let body = melt(neck, tail(p, [up(14.0, 25.0), up(4.0, 26.0), (3.0 + sway * 0.4, 12.0 + low), (8.0 + sway, 5.0 + low)], 2.3), 2.0).min(head(p, up(53.0, 17.5)));
    let near = melt(body, leg(up(18.5, 31.0), 0.0, true).min(leg(up(41.5, 31.0), TAU * 0.25, false)), 1.6);
    (near, leg(up(21.5, 31.0), TAU * 0.5, true).min(leg(up(38.5, 31.0), TAU * 0.75, false)), up(56.0, 16.8))
}
fn sitting(p: P, pose: usize, up: bool) -> (f32, f32, P) {
    let lift = if pose < BLINK { pose as f32 * 4.5 } else { 0.0 };
    let back = melt(ball(p, (25.0, 36.5), 10.6), rod(p, (30.0, 31.0), (36.5, 21.5), 7.0), 7.0);
    let front = melt(back, rod(p, (38.5, 27.0), (40.0, 45.0), 2.9), 2.5).min(rod(p, (40.0, 46.4), (43.0, 46.6), 1.9)).min(rod(p, (25.0, 46.0), (33.0, 46.4), 2.1));
    let all = melt(front, tail(p, [(18.0, 45.5), (10.0, 48.5), (5.0, 46.0 - lift), (3.0, 40.0 - lift * 1.4)], 2.4), 1.5);
    // Looking up, the head goes back a little and the eye rises in it.
    let c = if up { (40.0, 12.8) } else { (40.5, 13.5) };
    (all.min(head(p, c)), f32::MAX, (c.0 + 3.2, c.1 - if up { 2.2 } else { 0.6 }))
}
/// Sitting with the head down to a raised paw.
fn washing(p: P, beat: usize) -> (f32, f32, P) {
    let nod = beat as f32 * 1.6;
    let back = melt(ball(p, (25.0, 36.5), 10.6), rod(p, (30.0, 31.0), (36.5, 23.0), 7.0), 7.0);
    let front = melt(back, rod(p, (37.0, 30.0), (38.0, 45.0), 2.9), 2.5).min(rod(p, (38.0, 46.4), (41.0, 46.6), 1.9)).min(rod(p, (25.0, 46.0), (31.0, 46.4), 2.1));
    let paw = rod(p, (39.0, 31.0), (46.0, 33.0 - nod * 0.4), 2.6).min(rod(p, (46.0, 33.0 - nod * 0.4), (48.0, 26.0 - nod * 0.5), 2.2));
    let all = melt(front, tail(p, [(18.0, 45.5), (10.0, 48.5), (5.0, 46.0), (3.0, 40.0)], 2.4), 1.5);
    let c = (42.0, 17.5 + nod);
    (all.min(head(p, c)).min(paw), f32::MAX, (c.0 + 3.0, c.1 + 0.4))
}
pub(super) fn draw(pose: Pose, ink: [u8; 3], dark: bool, scale: usize) -> Arc<RenderImage> {
    let (wide, tall) = (WIDE as usize, TALL as usize);
    let mut sheet = Sheet::new(wide, tall, ink, dark, scale);
    let shape = |p: P| match pose.shape {
        Shape::Walk | Shape::Hop => walking(p, pose.frame, 0.0),
        Shape::Crouch => walking(p, pose.frame, 4.5),
        Shape::Sit | Shape::Look => sitting(p, pose.frame, pose.up),
        Shape::Groom => washing(p, pose.frame),
    };
    for y in 0..tall { for x in 0..wide {
        let p = (x as f32 + 0.5, y as f32 + 0.5);
        let (near, far, eye) = shape(p);
        // Shut while it washes and when it blinks.
        let open = match pose.shape { Shape::Sit => pose.frame < BLINK, Shape::Groom => false, _ => true };
        let seen = (p.0 - eye.0).abs() < 1.1 && (p.1 - eye.1).abs() < if open { 1.6 } else { 0.6 };
        // Lit along the back; the body is a weave of dots, as the land is of signs.
        let alpha: f32 = if near < 0.0 && seen { 0.0 } else if near < 0.0 { if shape((p.0 + 1.0, p.1 - 1.8)).0 > 0.0 { 0.72 } else if (x + y) % 2 == 0 { 0.52 } else { 0.40 } } else if far < 0.0 { 0.28 } else { 0.0 };
        // Opaque: the hills behind must not be read through it.
        if alpha > 0.0 { sheet.solid(if pose.right { x } else { wide - 1 - x }, y, alpha); }
    } }
    sheet.image()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_walks_sits_looks_and_comes_when_called() {
        let mut cat = Walker::new();
        cat.step(0.1, -200.0, 80.0, None);
        assert!(cat.mode == Mode::Sit && cat.x >= -200.0);
        for _ in 0..200 { cat.step(0.1, -200.0, 80.0, None); if cat.mode == Mode::Walk { break; } }
        assert_eq!(cat.mode, Mode::Walk);
        cat.call(900.0, false);
        assert!(cat.quick());
        let mut frames = [false; STEPS];
        for _ in 0..400 { cat.step(0.02, -200.0, 80.0, None); assert!((-200.0..=80.0).contains(&cat.x)); if cat.mode == Mode::Sit { break; } frames[cat.pose(0.0, Pet::Roaming(Kind::Cat)).frame] = true; }
        assert_eq!((cat.x, cat.mode, frames), (80.0, Mode::Sit, [true; STEPS]));
        // A pointer by it makes it look, to its side and up; when it goes, it sits again.
        cat.step(0.1, -200.0, 80.0, Some((40.0, -90.0)));
        assert_eq!((cat.mode, cat.pose(0.0, Pet::Roaming(Kind::Cat)).right, cat.pose(0.0, Pet::Roaming(Kind::Cat)).up), (Mode::Look, false, true));
        for _ in 0..20 { cat.step(0.1, -200.0, 80.0, None); }
        assert_eq!(cat.mode, Mode::Sit);
        cat.call(cat.x + 30.0, true);
        assert_eq!((cat.mode, cat.pose(0.0, Pet::Roaming(Kind::Cat)).shape, cat.lift()), (Mode::Hop, Shape::Crouch, 0.0));
        cat.step(0.4, -200.0, 80.0, None);
        assert!(cat.lift() > 10.0);
        cat.step(0.4, -200.0, 80.0, None);
        assert!(cat.mode == Mode::Sit && cat.lift() == 0.0);
        // The window got narrower.
        cat.step(0.1, -200.0, -10.0, None);
        assert_eq!(cat.x, -10.0);
    }
    #[test]
    fn calls_ease_in_turn_and_brake_at_the_mark() {
        let mut pet = Walker::new();
        let tick = |p: &mut Walker| p.step(1.0 / 24.0, 10.0, 300.0, None);
        tick(&mut pet);
        pet.call(280.0, false);
        tick(&mut pet);
        assert!(pet.speed > 0.0 && pet.speed < RUN);
        for _ in 0..10 { tick(&mut pet); }
        assert_eq!(pet.speed, RUN);
        pet.call(65.0, false);
        tick(&mut pet);
        // Still facing the way it was going while it brakes.
        assert!(pet.right && pet.speed < RUN);
        let goal = 65.0 - WIDE / 2.0;
        let mut braking = false;
        for _ in 0..100 {
            tick(&mut pet);
            assert!(pet.x >= goal);
            braking |= pet.x < goal + 4.0 && pet.speed < 0.0 && pet.speed > -RUN;
            if pet.mode == Mode::Sit { break; }
        }
        assert!(braking && !pet.right);
        assert_eq!((pet.mode, pet.x, pet.speed), (Mode::Sit, goal, 0.0));
    }
    #[test]
    fn the_latest_destination_waits_until_landing() {
        let mut p = Walker::new();
        p.step(0.0, 0.0, 300.0, None);
        p.call(p.x, true);
        p.step(CROUCH + HOP / 2.0, 0.0, 300.0, None);
        p.call(p.x, true);
        p.call(120.0, false);
        p.call(240.0, false);
        assert!((p.lift() - JUMP).abs() < 0.001 && p.mode == Mode::Hop);
        // A parabola: a quarter of the way up and down it stands at three quarters of the height.
        let quarter = Walker { t: CROUCH + HOP / 4.0, ..p };
        assert!((quarter.lift() - JUMP * 0.75).abs() < 0.001);
        p.step(HOP / 2.0 + 0.001, 0.0, 300.0, None);
        assert_eq!((p.lift(), p.mode, p.goal), (0.0, Mode::Walk, 240.0 - WIDE / 2.0));
    }
    #[test]
    fn it_brakes_before_it_looks() {
        let mut p = Walker { x: 0.0, ..Walker::new() };
        p.go(100.0, 300.0);
        for _ in 0..12 { p.step(1.0 / 24.0, -300.0, 300.0, None); }
        let (from, fast) = (p.x, p.speed);
        assert!(fast > 0.0);
        p.step(0.02, -300.0, 300.0, Some((p.x + 40.0, -10.0)));
        assert!(p.mode == Mode::Walk && p.speed < fast && p.x > from);
        for _ in 0..10 { p.step(0.02, -300.0, 300.0, Some((p.x + 40.0, -10.0))); }
        assert_eq!((p.mode, p.speed), (Mode::Look, 0.0));
    }
    #[test]
    fn its_legs_step_forward_both_ways_and_a_character_hops_as_it_can() {
        for right in [true, false] {
            let mut pet = Walker { x: 0.0, ..Walker::new() };
            pet.call(if right { 600.0 } else { -600.0 }, false);
            let frames: Vec<usize> = (0..6).map(|_| { pet.step(0.04, -500.0, 500.0, None); pet.pose(0.0, Pet::Roaming(Kind::Cursor)).frame }).collect();
            assert!(frames.windows(2).all(|w| (w[1] + STEPS - w[0]) % STEPS < STEPS / 2), "{right} {frames:?}");
        }
        let mut pet = Walker { x: 0.0, ..Walker::new() };
        pet.call(WIDE / 2.0, true);
        assert_eq!((pet.pose(0.0, Pet::Roaming(Kind::Devin)).shape, pet.pose(0.0, Pet::Roaming(Kind::Cat)).shape), (Shape::Walk, Shape::Crouch));
    }
}
