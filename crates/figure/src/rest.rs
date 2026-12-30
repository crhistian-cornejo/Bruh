//! The small things a face does while nobody asks it for anything: it looks around, tilts its head with a smile, or hops. Each one
//! leaves from the pose it rests in and ends in it, so that between two of them a still picture is enough and nothing is drawn.
use crate::{Figure, Pose, Uniforms};
use std::f32::consts::PI;

/// How many different ones there are.
pub const KINDS: usize = 4;
pub const HOP: usize = 2;
/// Seconds that each takes.
pub const LONG: f32 = 1.5;

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Goes there from `a`, stays, and is back by `b`. A look is quick and what follows it takes its time.
fn visit(t: f32, a: f32, quick: f32, b: f32, slow: f32) -> f32 { ease((t - a) / quick) * (1.0 - ease((t - b + slow) / slow)) }
/// How open the eyes are with a blink at each of those moments. They close faster than they open.
fn blinks(t: f32, at: &[f32]) -> f32 {
    at.iter().map(|b| { let d = t - b; (d.abs() / if d < 0.0 { 0.045 } else { 0.085 }).min(1.0) }).fold(1.0f32, f32::min).max(0.07)
}

/// Where a gesture is at `t`, from 0 to 1, over the pose it rests in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gesture {
    /// Across, down and how far the head leans, added to its own.
    pub look: [f32; 3],
    pub open: f32,
    pub smile: f32,
    /// How far it is over its place, in parts of its size, and how much it is squashed: over zero, wide and low.
    pub up: f32,
    pub squash: f32,
}
/// `rest` is where the eyes are at rest: it looks to the other side of there, or the glance would not be seen.
pub fn gesture(kind: usize, t: f32, rest: [f32; 2]) -> Gesture {
    let t = t.clamp(0.0, 1.0);
    let other = if rest[0] > 0.0 { -1.0 } else { 1.0 };
    match kind % KINDS {
        // Somebody went by.
        0 => {
            let k = visit(t, 0.08, 0.12, 0.92, 0.18);
            Gesture { look: [(other * 0.55 - rest[0]) * k, (-0.08 - rest[1]) * k, other * 0.085 * visit(t, 0.12, 0.2, 0.96, 0.26)], open: blinks(t, &[0.13, 0.80]), ..Gesture::default() }
        }
        // It tilts its head and smiles.
        1 => {
            let k = visit(t, 0.06, 0.24, 0.96, 0.3);
            Gesture { look: [-rest[0] * 0.7 * k, (-0.12 - rest[1] * 0.8) * k, -other * 0.19 * k], open: blinks(t, &[0.42]), smile: k, squash: 0.02 * (t * PI).sin(), ..Gesture::default() }
        }
        // A hop: it gathers itself, goes up, lands and settles.
        2 => {
            let gather = visit(t, 0.0, 0.14, 0.24, 0.10);
            let air = ((t - 0.18) / 0.34).clamp(0.0, 1.0);
            let land = ((t - 0.52) / 0.48).clamp(0.0, 1.0);
            let bounce = (land * PI * 2.5).cos() * (-land * 5.0).exp() * (1.0 - land) * ease(land / 0.06);
            let up = 4.0 * air * (1.0 - air);
            Gesture { look: [0.0, -0.22 * up, 0.0], open: blinks(t, &[0.55]), smile: up, up: 0.15 * up, squash: 0.10 * gather - 0.055 * up + 0.10 * bounce }
        }
        // Up, as if something came to its mind, and two blinks.
        _ => {
            let k = visit(t, 0.05, 0.16, 0.86, 0.2);
            Gesture { look: [(other * 0.28 - rest[0]) * k, (-0.58 - rest[1]) * k, other * 0.06 * k], open: blinks(t, &[0.10, 0.62, 0.78]), ..Gesture::default() }
        }
    }
}

/// The frames of one of them, `count`, for the head of `pose`. The first is the one of its still picture.
pub fn frames(pose: &Pose, kind: usize, count: usize) -> Vec<Uniforms> {
    let mut him = Figure::new();
    for _ in 0..60 { him.advance(pose, 1.0 / 60.0) }
    let rest = *him.uniforms();
    let eyes = [rest[8][0], rest[8][1]];
    (0..count).map(|n| {
        let g = gesture(kind, n as f32 / count as f32, eyes);
        let mut u = rest;
        for i in 0..3 { u[8][i] += g.look[i] }
        u[8][3] = rest[8][3].min(g.open);
        u[41][2] = g.smile;
        u
    }).collect()
}

/// Seconds between the beginning of one round of gestures and the next. They all move in the same moments, one a little after
/// another: a moment is drawn whoever moves in it, and between two of them nothing is.
pub const ROUND: f64 = 5.5;
/// How far apart, at the most, two of the same round begin.
const APART: f64 = 0.8;
fn mix(n: u64) -> u64 {
    let n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    n ^ (n >> 31)
}
/// The two gestures of each one. Two are enough for nobody to notice they repeat, and each weighs in memory.
/// All of them hop, which is how they answer to the pointer.
pub fn own(seed: usize) -> [usize; 2] { [[0, 1, 3][seed % 3], HOP] }
/// What the one of `seed` does at the second `now`: which gesture and how far it is in it. Or how long until the next round, when
/// this one is over for it. A third of them stays out of each, in turns, so that it is never a dance.
pub fn at(seed: usize, now: f64) -> Result<(usize, f32), f64> {
    let round = (now / ROUND).floor();
    let into = now - round * ROUND;
    let chance = mix((seed as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (round as i64 as u64));
    let from = (chance >> 8) as f64 % 1000.0 / 1000.0 * APART;
    if (seed as i64 + round as i64).rem_euclid(3) == 0 || into >= from + LONG as f64 { return Err(ROUND - into); }
    if into < from { return Err(from - into); }
    Ok((own(seed)[(chance >> 32) as usize % 2], ((into - from) / LONG as f64) as f32))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_gesture_leaves_from_its_rest_and_ends_there() {
        for kind in 0..KINDS {
            for rest in [[0.55, -0.1], [-0.6, 0.3], [0.0, 0.0]] {
                for t in [0.0, 1.0] {
                    let g = gesture(kind, t, rest);
                    assert!(g.look.iter().all(|v| v.abs() < 0.02) && g.open > 0.98 && g.smile.abs() < 0.02 && g.up.abs() < 0.01 && g.squash.abs() < 0.012, "{kind} {t}: {g:?}");
                }
                // It is seen, and nothing jumps from one frame to the next.
                let all: Vec<Gesture> = (0..=36).map(|n| gesture(kind, n as f32 / 36.0, rest)).collect();
                assert!(all.iter().any(|g| g.look.iter().any(|v| v.abs() > 0.15)), "{kind}");
                for two in all.windows(2) {
                    assert!((0..3).all(|i| (two[0].look[i] - two[1].look[i]).abs() < 0.5) && (two[0].up - two[1].up).abs() < 0.06 && (two[0].squash - two[1].squash).abs() < 0.09, "{kind}: {two:?}");
                }
            }
        }
    }
    #[test]
    fn they_move_now_and_then_and_not_all_at_once() {
        let mut most = 0;
        let mut moved = [0; 9];
        let (step, whole) = (0.05, 140.0);
        let mut quiet = 0;
        for n in 0..(whole / step) as usize {
            let now = n as f64 * step;
            let who: Vec<usize> = (0..9).filter(|s| at(*s, now).is_ok()).collect();
            for s in &who { moved[*s] += 1 }
            most = most.max(who.len());
            quiet += who.is_empty() as usize;
        }
        assert!(moved.iter().all(|m| *m > 0) && most <= 6, "{moved:?} {most}");
        // More than half of the time nobody moves and nothing is drawn.
        assert!(quiet as f64 * step > whole * 0.55, "{quiet}");
    }
    #[test]
    fn who_does_not_move_knows_when_to_look_again() {
        for seed in 0..20 {
            for n in 0..400 {
                let now = n as f64 * 0.173;
                if let Err(wait) = at(seed, now) { assert!(wait > 0.0 && wait <= ROUND, "{seed} {now}: {wait}"); }
            }
        }
    }
}
