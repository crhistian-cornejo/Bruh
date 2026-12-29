//! How he moves in the Dock: every part of him is a number pulled by its own spring towards where it should be. What happens only
//! changes the targets, so a gesture that is interrupted turns into the next one from where it was, with the speed it had.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Doing { #[default] Rest, Works, Asks, Done, Sleeps }

/// How long the joy of an ending lasts, and when it goes from laughing to a wink.
pub const JOY: f32 = 4.0;
const WINK: f32 = 1.6;

// The parts, in the units of his drawing: 1024 to a side, degrees, or from 0 to 1.
pub const TILT: usize = 0;
pub const X: usize = 1;
pub const Y: usize = 2;
/// Shorter and wider if it is above 0, taller and thinner below.
pub const SQUASH: usize = 3;
pub const GAZE: usize = 4;
/// From standing to asleep.
pub const EARS: usize = 5;
/// The left eye, and four further on the right one: how open it is, and once closed how much its line rises, its width and how far it drops.
pub const EYES: usize = 6;
pub const OPEN: usize = 0;
pub const LIFT: usize = 1;
pub const WIDE: usize = 2;
pub const DROP: usize = 3;
/// The mouth: how much of it there is, and then its height on the face, width, upper and lower curves, thickness and roundness.
pub const MOUTH: usize = 14;
pub const ZEDS: usize = 21;
pub const BAR: usize = 23;
pub const SHARE: usize = 24;
const PARTS: usize = 25;
pub type Pose = [f32; PARTS];

const SMILE: [f32; 7] = [1.0, 128.0, 88.0, 25.0, 25.0, 24.0, 0.0];
const LAUGH: [f32; 7] = [1.0, 92.0, 158.0, 11.0, 86.0, 14.0, 1.0];
const SIGH: [f32; 7] = [1.0, 104.0, 2.0, 0.0, 0.0, 36.0, 0.0];
const BLINK: [f32; 4] = [0.0, -14.0, 118.0, 8.0];
const GLAD: [f32; 4] = [0.0, 118.0, 162.0, 25.0];
const WINKS: [f32; 4] = [0.0, 74.0, 174.0, 25.0];
const SHUT: [f32; 4] = [0.0, -66.0, 158.0, 0.0];

/// At work he looks ahead, to one side, ahead and to the other, slowly: it is seen out of the corner of the eye for hours.
const ROUND: f32 = 11.2;
const RIGHT: f32 = 3.2;
const AHEAD: f32 = 5.6;
const LEFT: f32 = 8.8;
const SHUTS: f32 = 0.1;
/// When something changes by itself in each thing he does. In between nothing asks for frames.
fn cues(doing: Doing) -> &'static [f32] {
    match doing {
        Doing::Rest => &[],
        Doing::Works => &[RIGHT, RIGHT + SHUTS, AHEAD, 7.2, 7.2 + SHUTS, LEFT, LEFT + SHUTS, ROUND],
        Doing::Asks => &[1.1, 1.1 + SHUTS],
        Doing::Done => &[0.5, WINK, JOY],
        Doing::Sleeps => &[0.7, 1.0],
    }
}
/// Seconds until the next change of its own, if there is one.
pub fn next(doing: Doing, age: f32, still: bool) -> Option<f32> {
    if still && doing != Doing::Done { return None; }
    let t = if doing == Doing::Works { age % ROUND } else { age };
    cues(doing).iter().find(|c| **c > t).map(|c| c - t + 0.001)
}

/// Where every part should be at this moment.
fn target(doing: Doing, age: f32, still: bool, share: Option<f32>) -> Pose {
    let mut p = [0.0; PARTS];
    p[EYES..EYES + 4].copy_from_slice(&BLINK);
    p[EYES + 4..EYES + 8].copy_from_slice(&BLINK);
    (p[EYES + OPEN], p[EYES + 4 + OPEN]) = (1.0, 1.0);
    p[MOUTH + 1..MOUTH + 7].copy_from_slice(&SMILE[1..]);
    let both = |p: &mut Pose, eye: [f32; 4]| for n in 0..4 { (p[EYES + n], p[EYES + 4 + n]) = (eye[n], eye[n]) };
    let blinks = |t: f32, at: f32| !still && (at..at + SHUTS).contains(&t);
    match doing {
        Doing::Rest => {}
        Doing::Works => {
            let t = if still { RIGHT } else { age % ROUND };
            if (RIGHT..AHEAD).contains(&t) { (p[TILT], p[GAZE]) = (5.0, 63.0) }
            if t >= LEFT { (p[TILT], p[GAZE]) = (-5.0, -63.0) }
            if blinks(t, RIGHT) || blinks(t, 7.2) || blinks(t, LEFT) { both(&mut p, BLINK) }
            if let Some(share) = share { (p[BAR], p[SHARE]) = (1.0, share.clamp(0.0, 1.0)) }
        }
        Doing::Asks => {
            (p[TILT], p[X], p[Y]) = (15.0, -36.0, -5.0);
            p[MOUTH..MOUTH + 7].copy_from_slice(&SMILE);
            if blinks(age, 1.1) { both(&mut p, BLINK) }
        }
        Doing::Done if age < WINK => { both(&mut p, GLAD); p[MOUTH..MOUTH + 7].copy_from_slice(&LAUGH) }
        Doing::Done => {
            p[TILT] = -4.0;
            p[EYES + 4..EYES + 8].copy_from_slice(&WINKS);
            p[MOUTH..MOUTH + 7].copy_from_slice(&SMILE);
        }
        Doing::Sleeps => {
            (p[X], p[Y], p[EARS]) = (-16.0, 70.0, 1.0);
            both(&mut p, SHUT);
            p[MOUTH..MOUTH + 7].copy_from_slice(&SIGH);
            for (n, at) in [0.7, 1.0].into_iter().enumerate() { if still || age >= at { p[ZEDS + n] = 1.0 } }
        }
    }
    p
}

/// The spring of a part: the seconds it takes, how much it is held back (1 never goes past) and the distance nobody sees.
fn spring(part: usize, doing: Doing) -> (f32, f32, f32) {
    match part {
        // The eyes go first and the head comes after them.
        GAZE => (0.32, 0.82, 0.5),
        TILT => (0.58, 0.62, 0.05),
        X => (0.5, 0.8, 0.5),
        Y => (0.42, 0.5, 0.5),
        SQUASH => (0.36, 0.45, 0.002),
        EARS => (0.75, 0.75, 0.004),
        // They close at once for a blink, and little by little to sleep.
        _ if part == EYES + OPEN || part == EYES + 4 + OPEN => (if doing == Doing::Sleeps { 0.6 } else { 0.15 }, 0.95, 0.006),
        EYES..MOUTH => (0.2, 1.0, 0.8),
        MOUTH => (0.32, 0.68, 0.006),
        20 => (0.26, 1.0, 0.01),
        MOUTH..ZEDS => (0.26, 1.0, 0.5),
        ZEDS | 22 => (0.6, 0.72, 0.006),
        BAR => (0.4, 1.0, 0.006),
        _ => (0.6, 1.0, 0.002),
    }
}
/// The little jumps: when, how fast up and how much he stretches with it.
fn hops(doing: Doing) -> &'static [(f32, f32, f32)] {
    match doing {
        Doing::Asks => &[(0.0, -900.0, -1.4)],
        Doing::Done => &[(0.0, -1100.0, -1.8), (0.5, -800.0, -1.3)],
        _ => &[],
    }
}

pub struct Motion { pub pose: Pose, speed: Pose, /** Up to when the jumps of what he does are already given. */ given: f32 }
impl Default for Motion { fn default() -> Motion { Motion { pose: target(Doing::Rest, 0.0, true, None), speed: [0.0; PARTS], given: -1.0 } } }
impl Motion {
    /// He is going to do another thing, from where he is.
    pub fn turn(&mut self) { self.given = -1.0 }
    /// Moves everything on by some seconds. Whether something is still moving.
    pub fn step(&mut self, doing: Doing, age: f32, dt: f32, still: bool, share: Option<f32>) -> bool {
        let mut goal = target(doing, age, still, share);
        // A bar that goes away does so as it was, without emptying.
        if goal[BAR] == 0.0 { goal[SHARE] = self.pose[SHARE] }
        if still { (self.pose, self.speed, self.given) = (goal, [0.0; PARTS], age); return false; }
        // What is not seen yet has nowhere to come from.
        if self.pose[MOUTH] < 0.02 { for n in MOUTH + 1..ZEDS { (self.pose[n], self.speed[n]) = (goal[n], 0.0) } }
        if self.pose[BAR] < 0.02 { (self.pose[SHARE], self.speed[SHARE]) = (goal[SHARE], 0.0) }
        for &(at, up, stretch) in hops(doing) { if self.given < at && at <= age { self.speed[Y] += up; self.speed[SQUASH] += stretch } }
        self.given = age;
        // Steps short enough for the quickest spring, whatever the frame took.
        let steps = (dt * 480.0).ceil().max(1.0);
        let h = dt / steps;
        let mut moving = false;
        for n in 0..PARTS {
            let (seconds, held, unseen) = spring(n, doing);
            let w = std::f32::consts::TAU / seconds;
            let (mut x, mut v) = (self.pose[n] - goal[n], self.speed[n]);
            for _ in 0..steps as usize { v += (-w * w * x - 2.0 * held * w * v) * h; x += v * h }
            if x.abs() < unseen && v.abs() < unseen * w { (x, v) = (0.0, 0.0) } else { moving = true }
            (self.pose[n], self.speed[n]) = (goal[n] + x, v);
        }
        moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FRAME: f32 = 1.0 / 60.0;
    /// Plays something for some seconds as the clock does: the frames drawn, and the widest jump of a part between two of them.
    fn play(m: &mut Motion, doing: Doing, seconds: f32, mut each: impl FnMut(&Pose, &Pose)) -> usize {
        m.turn();
        let (mut t, mut drawn) = (0.0, 0);
        while t < seconds {
            let before = m.pose;
            let moving = m.step(doing, t, FRAME, false, None);
            each(&before, &m.pose);
            drawn += 1;
            t += if moving { FRAME } else { match next(doing, t, false) { Some(wait) => wait, None => break } };
        }
        drawn
    }
    #[test]
    fn it_only_asks_for_frames_while_something_moves() {
        // A minute at work: less than half of it moving. What waits for the user or sleeps ends still.
        let drawn = play(&mut Motion::default(), Doing::Works, 60.0, |_, _| {});
        assert!((300..1_800).contains(&drawn), "{drawn}");
        for doing in [Doing::Asks, Doing::Sleeps] {
            let drawn = play(&mut Motion::default(), doing, 600.0, |_, _| {});
            assert!(drawn < 240, "{doing:?} {drawn}");
        }
        assert!(play(&mut Motion::default(), Doing::Rest, 60.0, |_, _| {}) == 1);
    }
    #[test]
    fn nothing_jumps_even_if_it_is_interrupted() {
        let mut m = Motion::default();
        for (doing, seconds) in [(Doing::Works, 3.3), (Doing::Asks, 0.2), (Doing::Done, 1.7), (Doing::Sleeps, 0.4), (Doing::Rest, 0.1), (Doing::Works, 0.5), (Doing::Rest, 5.0)] {
            play(&mut m, doing, seconds, |a, b| {
                assert!((a[TILT] - b[TILT]).abs() < 3.0 && (a[GAZE] - b[GAZE]).abs() < 16.0 && (a[Y] - b[Y]).abs() < 22.0 && (a[EARS] - b[EARS]).abs() < 0.12, "{doing:?}");
            });
        }
        // Back at rest he is just as the icon of the system, which takes his place.
        for (a, b) in m.pose.iter().zip(Motion::default().pose) { assert!((a - b).abs() < 0.01, "{a} {b}") }
    }
    #[test]
    fn with_less_motion_he_is_there_at_once() {
        let mut m = Motion::default();
        assert!(!m.step(Doing::Asks, 0.0, FRAME, true, None));
        assert_eq!(m.pose[TILT], 15.0);
        assert_eq!(next(Doing::Works, 1.0, true), None);
        assert!(next(Doing::Done, 1.0, true).is_some());
    }
}
