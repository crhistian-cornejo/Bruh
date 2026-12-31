//! The number of the new year over the greeting of an empty chat, while New Year's Eve is celebrated (landscape/feast.rs): a sparkler
//! writes it the first time it is seen, and then it is a still light.
use super::*;
use crate::landscape::{feast::{Feast, today}, Landscape, hash};
use std::sync::atomic::{AtomicBool, Ordering};

/// Points of the height of a digit, of its width and from one to the next.
const TALL: f32 = 74.0;
const WIDE: f32 = 46.0;
const STEP: f32 = 62.0;
/// Seconds that writing it takes, and the last sparks after it.
const WRITES: f32 = 2.3;
const DIES: f32 = 0.9;
/// The free height it needs over the greeting, with its sparks.
const NEEDS: f32 = 128.0;
static WRITTEN: AtomicBool = AtomicBool::new(false);

/// A stretch of a digit, in a box of one by one: some straight lines, a piece of an ellipse (its middle, its radii and its two angles, in
/// degrees from the right and downwards) or a curve towards the second point that leans to the first.
enum Part { Lines(&'static [(f32, f32)]), Arc([f32; 6]), Bend((f32, f32), (f32, f32)) }
/// Each digit as one stroke.
fn stroke(digit: char) -> &'static [Part] {
    use Part::*;
    match digit {
        '0' => &[Arc([0.5, 0.5, 0.46, 0.5, 270.0, -90.0])],
        '1' => &[Lines(&[(0.24, 0.20), (0.58, 0.0), (0.58, 1.0)])],
        '2' => &[Arc([0.5, 0.29, 0.44, 0.29, 192.0, 388.0]), Bend((0.76, 0.62), (0.03, 1.0)), Lines(&[(0.97, 1.0)])],
        '3' => &[Arc([0.47, 0.245, 0.41, 0.245, 200.0, 450.0]), Arc([0.47, 0.745, 0.48, 0.255, 270.0, 520.0])],
        '4' => &[Lines(&[(0.74, 1.0), (0.74, 0.0), (0.0, 0.70), (1.0, 0.70)])],
        '5' => &[Lines(&[(0.88, 0.0), (0.20, 0.0), (0.13, 0.45)]), Arc([0.47, 0.67, 0.48, 0.33, 222.0, 505.0])],
        '6' => &[Lines(&[(0.78, 0.0)]), Bend((0.08, 0.30), (0.04, 0.69)), Arc([0.5, 0.69, 0.46, 0.31, 180.0, -180.0])],
        '7' => &[Lines(&[(0.03, 0.0), (0.97, 0.0)]), Bend((0.50, 0.42), (0.36, 1.0))],
        '8' => &[Arc([0.5, 0.24, 0.38, 0.24, 90.0, 450.0]), Arc([0.5, 0.74, 0.46, 0.26, 270.0, 630.0])],
        _ => &[Arc([0.5, 0.31, 0.46, 0.31, 360.0, 0.0]), Bend((0.94, 0.72), (0.24, 1.0))],
    }
}
/// The points of a year, digit by digit, even along the way and from the middle of the number.
pub fn written(year: i32) -> Vec<Vec<(f32, f32)>> {
    let year = year.to_string();
    let left = -(year.len() as f32 - 1.0) * STEP / 2.0 - WIDE / 2.0;
    year.chars().enumerate().map(|(n, digit)| {
        let mut line: Vec<(f32, f32)> = vec![];
        for part in stroke(digit) { match *part {
            Part::Lines(all) => line.extend(all),
            Part::Arc([x, y, rx, ry, from, to]) => line.extend((0..=40).map(|k| { let a = (from + (to - from) * k as f32 / 40.0).to_radians(); (x + rx * a.cos(), y + ry * a.sin()) })),
            Part::Bend(by, to) => {
                let from = line.last().copied().unwrap_or(by);
                line.extend((1..=20).map(|k| { let t = k as f32 / 20.0; let m = |a: f32, b: f32, c: f32| (1.0 - t).powi(2) * a + 2.0 * t * (1.0 - t) * b + t * t * c; (m(from.0, by.0, to.0), m(from.1, by.1, to.1)) }));
            }
        } }
        let line: Vec<_> = line.into_iter().map(|p| (left + n as f32 * STEP + p.0 * WIDE, p.1 * TALL)).collect();
        even(&line, 2.4)
    }).collect()
}
fn even(line: &[(f32, f32)], step: f32) -> Vec<(f32, f32)> {
    let mut out = vec![line[0]];
    let mut left = step;
    for w in line.windows(2) {
        let long = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        while long > 0.0 && left <= long { let t = left / long; out.push((w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t)); left += step; }
        left -= long;
    }
    if let Some(end) = line.last() { out.push(*end); }
    out
}

struct Born(Instant);
/// What goes over the greeting: nothing on any other day, nor for who put the celebrations away.
pub fn eve(roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let feast = Feast::on(today()).filter(|f| f.land == Landscape::NewYear)?;
    if !roomy || crate::scenery::landscape(cx) != Landscape::NewYear { return None; }
    let born = window.use_keyed_state("eve", cx, |_, _| Born(Instant::now())).read(cx).0;
    let look = Look::of(cx);
    let all = Rc::new(written(feast.year));
    let still = cx.reduce_motion() || WRITTEN.load(Ordering::Relaxed);
    Some(canvas(|_, _, _| (), move |b, _, window, _| {
        // A low window has no room for it.
        if f32::from(b.origin.y) < NEEDS + 40.0 { return; }
        let t = if still { f32::MAX } else { since(born) };
        let origin = point(b.center().x, b.origin.y - px(TALL + 30.0));
        paint(&all, origin, t, look.ink.l > 0.5, window);
        if t < WRITES + DIES { if !frozen() { window.request_animation_frame(); } } else if !still { WRITTEN.store(true, Ordering::Relaxed); }
    }).absolute().inset_0().into_any_element())
}
/// How far along the whole number the sparkler is at `t`.
fn along(t: f32, whole: usize) -> usize { (((t / WRITES).clamp(0.0, 1.0)) * whole as f32) as usize }
fn paint(all: &[Vec<(f32, f32)>], origin: Point<Pixels>, t: f32, dark: bool, window: &mut Window) {
    let whole: usize = all.iter().map(Vec::len).sum();
    let done = along(t, whole);
    let to = |p: (f32, f32)| origin + point(px(p.0), px(p.1));
    let gold: Hsla = rgb(if dark { 0xF6B23C } else { 0xC98A17 }).into();
    let heart: Hsla = rgb(if dark { 0xFFF0C4 } else { 0xE2A52C }).into();
    // Its light: soft spots so near to each other that they are a tube, with round ends.
    let mut left = done;
    for line in all {
        let n = left.min(line.len());
        for p in line[..n].iter().step_by(2) { halo(to(*p), if dark { 10.0 } else { 6.0 }, gold.opacity(if dark { 0.15 } else { 0.07 }), window); }
        left -= n;
    }
    for (wide, colour) in [(4.4, gold.opacity(if dark { 0.80 } else { 1.0 })), (1.9, heart)] {
        let (mut path, mut left, mut any) = (PathBuilder::stroke(px(wide)), done, false);
        for line in all {
            let n = left.min(line.len());
            if n > 1 { path.move_to(to(line[0])); for p in &line[1..n] { path.line_to(to(*p)); } any = true; }
            if n > 0 { for end in [line[0], line[n - 1]] { dot(to(end), wide, colour, window); } }
            left -= n;
        }
        if any && let Ok(path) = path.build() { window.paint_path(path, colour); }
    }
    if t >= WRITES + DIES { return; }
    let at = |n: usize| { let mut n = n.min(whole - 1); for line in all { if n < line.len() { return line[n]; } n -= line.len(); } (0.0, 0.0) };
    // Sparks, each from where the tip was when it left.
    const RATE: f32 = 130.0;
    let first = ((t - DIES) * RATE).max(0.0) as i32;
    for n in first..(t.min(WRITES) * RATE) as i32 {
        let of = |salt: i32| hash(n, salt);
        let (born, life) = (n as f32 / RATE, 0.25 + 0.6 * of(1));
        let age = t - born;
        if age >= life { continue; }
        let from = at(along(born, whole));
        let (turn, fast) = (of(2) * std::f32::consts::TAU, 30.0 + 120.0 * of(3).powi(2));
        let slow = (1.0 - (-3.0 * age).exp()) / 3.0;
        let p = (from.0 + turn.cos() * fast * slow, from.1 + turn.sin() * fast * slow + 130.0 * age * age);
        dot(to(p), 1.2 + 1.2 * of(4), if of(5) > 0.5 { heart } else { gold }.opacity(1.0 - age / life), window);
    }
    if t < WRITES {
        let tip = to(at(done));
        for (blur, much) in [(22.0, 0.9), (8.0, 1.0)] { halo(tip, blur, gold.opacity(much), window); }
        dot(tip, 5.0, heart, window);
    }
}
#[cfg(feature = "puppet")]
pub fn again() { WRITTEN.store(false, Ordering::Relaxed); }
