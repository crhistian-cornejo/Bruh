//! A face at work, as a loop with no seam: it reads two lines, looks up to think it over, blinks and goes back to the page. Only
//! arithmetic of where it is in the turn, so that a small face can be drawn once and shown for as long as the work lasts.
use crate::{Figure, Mood, Pose, Uniforms};
use std::f32::consts::TAU;

/// Seconds of a whole turn.
pub const TURN: f32 = 4.0;

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// When it gets to each place, how long it takes to go there, and the place: across, down and how far the head leans.
const PATH: [(f32, f32, [f32; 3]); 9] = [
    (0.00, 0.050, [-0.62, 0.20, -0.030]),
    (0.09, 0.035, [-0.08, 0.20, -0.005]),
    (0.17, 0.035, [0.52, 0.22, 0.030]),
    (0.27, 0.050, [-0.62, 0.46, -0.030]),
    (0.36, 0.035, [-0.08, 0.46, -0.005]),
    (0.44, 0.035, [0.52, 0.48, 0.030]),
    // What it has read, thought over.
    (0.55, 0.080, [0.42, -0.62, 0.095]),
    (0.74, 0.070, [-0.30, -0.56, 0.060]),
    (0.93, 0.070, [-0.62, 0.20, -0.030]),
];
/// Where it looks, from 0 to 1 of the turn.
pub fn gaze(t: f32) -> [f32; 3] {
    let t = t.rem_euclid(1.0);
    let mut at = PATH[0].2;
    for (start, long, goal) in &PATH[1..] {
        let k = ease((t - start) / long);
        for i in 0..3 {
            at[i] += (goal[i] - at[i]) * k
        }
    }
    at
}
/// How open the eyes are: they close as it goes up, and as it comes back to the page.
pub fn open(t: f32) -> f32 {
    let t = t.rem_euclid(1.0);
    [0.575, 0.955].iter().map(|at| ((t - at).abs() / 0.026).min(1.0)).fold(1.0f32, f32::min).max(0.07)
}
/// Where the light that crosses the head is, from side to side, and how strong. It goes by while it thinks.
pub fn shine(t: f32) -> (f32, f32) {
    let k = ((t.rem_euclid(1.0) - 0.56) / 0.36).clamp(0.0, 1.0);
    (-0.35 + 1.7 * ease(k), (k * std::f32::consts::PI).sin())
}

/// The frames of that turn, `count` of them, for the head of `pose`.
pub fn frames(pose: &Pose, count: usize) -> Vec<Uniforms> {
    let mut him = Figure::new();
    let pose = Pose { mood: Mood::Thinking, look: [0.0; 2], ..pose.clone() };
    for _ in 0..60 {
        him.advance(&pose, 1.0 / 60.0)
    }
    let rest = *him.uniforms();
    (0..count)
        .map(|n| {
            let t = n as f32 / count as f32;
            let ([x, y, lean], mut u) = (gaze(t), rest);
            u[8] = [x, y, pose.tilt + lean, open(t)];
            u[41][0] = (t * TAU).sin();
            u
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_ends_where_it_begins() {
        let (a, b) = (gaze(0.0), gaze(0.99999));
        assert!((0..3).all(|i| (a[i] - b[i]).abs() < 0.01), "{a:?} {b:?}");
        assert!(open(0.0) == 1.0 && open(0.999) == 1.0 && shine(0.0).1 < 0.001 && shine(0.99).1 < 0.001);
        // No jump between two frames that is not a quick look, and never out of the face.
        for n in 0..96 {
            let (a, b) = (gaze(n as f32 / 96.0), gaze((n + 1) as f32 / 96.0));
            assert!((a[0] - b[0]).abs() < 0.5 && (a[1] - b[1]).abs() < 0.35 && a[0].abs() < 0.7 && a[1].abs() < 0.7, "{n}");
        }
    }
    #[test]
    fn all_its_frames_are_of_the_same_head() {
        let all = frames(&Pose { head: true, ..Pose::default() }, 24);
        assert_eq!(all.len(), 24);
        assert!(all.iter().all(|u| u[39] == all[0][39] && u[7] == all[0][7]) && all[2][8] != all[14][8]);
    }
}
