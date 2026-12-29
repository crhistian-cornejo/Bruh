//! The fireworks. A shell climbs with a tail, stops, and opens: its sparks leave fast and the air holds them, so that they hang and
//! then fall while they go out. They come in volleys with a rest in between, off to the sides of what is read.
use crate::landscape::{engrave::Style, foliage, theme::Dot, water, world::{hash, smooth}};
use std::f32::consts::TAU;

/// How long a shell climbs, how long its sparks last and both together.
pub const RISES: f32 = 1.15;
const BURNS: f32 = 2.9;
pub const WHOLE: f32 = RISES + BURNS;
/// A volley and the rest after it, and how long there is between two shells.
const ROUND: f32 = 31.0;
const VOLLEY: f32 = 17.0;
const APART: f32 = 1.15;

/// By night and by day: gold, coral, rose, green water and violet.
const COLOURS: [(u32, u32); 5] = [(0xF8D27A, 0xB9861C), (0xF0825F, 0xBC4B2C), (0xEE93B4, 0xB4456F), (0x7FD6C6, 0x24877A), (0xB3A2F2, 0x6750BB)];

/// How a shell opens: a ball, a ball with another inside, a ring, or a willow whose branches hang.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Form { Ball, Heart, Ring, Willow }
fn form(seed: i32) -> Form { match (hash(seed, 891) * 10.0) as i32 { 0..=3 => Form::Ball, 4..=5 => Form::Heart, 6..=7 => Form::Ring, _ => Form::Willow } }

/// A shell: how long ago it left `from`, where it opens, how far its sparks go and which one it is.
pub struct Shot { pub ago: f32, pub x: f32, pub d: f32, pub from: (f32, f32), pub big: f32, pub seed: i32 }

/// Whether any shell of the show is in the air at `t`.
pub fn burning(t: f32) -> bool { t.rem_euclid(ROUND) < VOLLEY + WHOLE }
/// The shells of the show in the air at `t`: their number and how long ago each left.
fn flying(t: f32) -> impl Iterator<Item = (i32, f32)> {
    let last = (t / APART).floor() as i32;
    (0..=(WHOLE / APART) as i32 + 1).filter_map(move |back| {
        let n = last - back;
        // Not to a beat: each a little early or late.
        let left = (n as f32 + 0.6 * hash(n, 892)) * APART;
        ((0.0..WHOLE).contains(&(t - left)) && left.rem_euclid(ROUND) < VOLLEY).then_some((n, t - left))
    })
}

/// The show at `t` in a window between `from` and `to`, whose top is at `top`.
pub fn show(dots: &mut Vec<Dot>, wet: &mut Vec<Dot>, t: f32, still: bool, (from, to, top): (f32, f32, f32), s: &Style, line: f32) {
    let half = ((to - from) / 2.0).min(760.0);
    let middle = (from + to) / 2.0;
    let small = !s.land.full;
    let place = |n: i32| {
        // Of a few places, the one that most leaves the words alone.
        let at = |k: i32| {
            let side = if (n + k) % 2 == 0 { -1.0 } else { 1.0 };
            (middle + side * half * (0.20 + 0.60 * hash(n * 5 + k, 893)), top * (0.50 + 0.30 * hash(n * 5 + k, 894)))
        };
        let free = |p: (f32, f32)| s.quiet(p.0, p.1 + 30.0).min(s.quiet(p.0, p.1 - 30.0));
        (0..4).map(at).max_by(|&a, &b| free(a).total_cmp(&free(b))).unwrap_or_default()
    };
    // As big as the sky it has.
    let room = (-top * 0.165).clamp(if small { 16.0 } else { 44.0 }, 104.0);
    let mut one = |n: i32, ago: f32, t: f32| {
        let (x, d) = place(n);
        shot(dots, wet, &Shot { ago, x, d, from: (x * 0.94, line), big: room * (0.62 + 0.5 * hash(n, 895)), seed: n }, t, s, line);
    };
    // Still, three of them at their best.
    if still { for (n, ago) in [(4, 0.95), (9, 0.70), (11, 1.35)] { one(n, RISES + ago, 0.0); } return; }
    for (n, ago) in flying(t) { one(n, ago, t); }
}

/// One shell, and in `wet` what the water gives back of it.
pub fn shot(dots: &mut Vec<Dot>, wet: &mut Vec<Dot>, f: &Shot, t: f32, s: &Style, line: f32) {
    if !(0.0..WHOLE).contains(&f.ago) { return; }
    let tone = |n: usize| { let c = COLOURS[n % COLOURS.len()]; if s.dark { c.0 } else { c.1 } };
    let own = |salt: i32| hash(f.seed, salt);
    let main = (own(896) * COLOURS.len() as f32) as usize;
    let quiet = s.quiet(f.x, f.d);
    let half = |v: f32| (v * 2.0).round() / 2.0;
    let spark = |dots: &mut Vec<Dot>, x: f32, d: f32, size: f32, colour: u32, level: f32| {
        let level = level * s.quiet(x, d);
        if level > 0.03 && d < line - 2.0 { dots.push(Dot { x: half(x - size / 2.0), d: half(d - size / 2.0), size: [size, size], colour: Some(colour), level: level.min(1.0), round: false }); }
    };
    if f.ago < RISES {
        // It slows as it climbs, and leaves a tail that thins out.
        let at = |u: f32| { let e = 1.0 - (1.0 - u.clamp(0.0, 1.0)).powf(2.2); (f.from.0 + (f.x - f.from.0) * e, f.from.1 + (f.d - f.from.1) * e) };
        let u = f.ago / RISES;
        for k in 0..22 {
            let back = k as f32 * 0.009;
            if u < back { break; }
            let (x, d) = at(u - back);
            spark(dots, x + (hash(k, f.seed) - 0.5) * k as f32 * 0.09, d, if k < 2 { 2.0 } else if k < 12 { 1.5 } else { 1.0 }, tone(0), (1.0 - k as f32 / 22.0) * 0.9 * (1.0 - 0.5 * u.powi(4)));
        }
        return;
    }
    let a = f.ago - RISES;
    let kind = form(f.seed);
    // The air stops the sparks and their weight takes over.
    let (hold, weight, life) = match kind { Form::Willow => (1.9, 11.0, BURNS), Form::Ring => (2.9, 7.0, BURNS * 0.80), _ => (2.6, 8.5, BURNS * 0.88) };
    let went = |a: f32| 1.0 - (-hold * a.max(0.0)).exp();
    let fell = |a: f32| weight * a.max(0.0).powi(2) * 0.9;
    let gone = smooth((life - a) / (life * 0.62));
    // The flash as it opens.
    if a < 0.4 { foliage::glow(dots, f.x, f.d, f.big * (0.45 + 1.1 * a), tone(main), 1.5 * (1.0 - a / 0.4) * quiet); }
    // A small one has room for fewer, or it would be a blot.
    let little = f.big < 30.0;
    let count = match kind { Form::Willow => 34, Form::Ring => 40, Form::Heart => 60, Form::Ball => 52 } / if little { 3 } else { 1 };
    // The heads are nearly white while they are hot.
    let heart = if s.dark { 0xFFF6DF } else { tone(main) };
    let (tilt, squash) = (own(897) * TAU, 0.34 + 0.3 * own(898));
    for n in 0..count {
        let of = |salt: i32| hash(n + f.seed * 61, salt);
        let core = kind == Form::Heart && !little && n >= 40;
        // Points of a ball seen from the side: most of them near its edge.
        let turn = (n as f32 + 0.7 * of(899)) / if core { 20.0 } else if kind == Form::Heart && !little { 40.0 } else { count as f32 } * TAU;
        let far = match kind { Form::Ring => 1.0, Form::Willow => 0.55 + 0.45 * of(900), _ => (0.42 + 0.58 * of(900).sqrt()) * if core { 0.42 } else { 1.0 } };
        let (mut ux, mut uy) = (turn.cos() * far, turn.sin() * far);
        if kind == Form::Ring { uy *= squash; (ux, uy) = (ux * tilt.cos() - uy * tilt.sin(), ux * tilt.sin() + uy * tilt.cos()); }
        let colour = tone(if kind == Form::Willow { 0 } else if core { main + 2 } else if own(901) > 0.62 && n % 3 == 0 { main + 1 } else { main });
        // At the end some go out before others, and crackle.
        let crackle = if a > life * 0.5 { let beat = (t * 11.0 + of(902) * 9.0).sin(); if beat > -0.2 { 1.0 } else { 0.35 } } else { 1.0 };
        let level = gone * crackle * (0.70 + 0.30 * of(903));
        // Its streak: the way it has come, from near the middle while it opens and shorter as it dies. The steps are even along the
        // way and not in time, so that it is a line and not a row of beads.
        let (end, tail) = (went(a), if kind == Form::Willow { 0.18 } else if kind == Form::Ring { 0.62 } else { 0.30 + 0.30 * smooth(a / life) });
        let start = end * tail;
        let steps = ((f.big * far * (end - start) + fell(a) * 0.5) / 2.3).ceil().clamp(1.0, 34.0) as i32;
        for k in 0..=steps {
            let part = k as f32 / steps as f32;
            let w = end - (end - start) * part;
            let then = if k == 0 { a } else { -(1.0 - w).max(0.001).ln() / hold };
            let size = if little { 1.0 } else if k == 0 { 2.0 } else if part < 0.45 { 1.5 } else { 1.0 };
            spark(dots, f.x + ux * f.big * w, f.d + uy * f.big * w + fell(then), size, if k == 0 && a < life * 0.45 { heart } else { colour }, level * if k == 0 { 1.0 } else { 0.86 * (1.0 - part).powf(0.8) + 0.05 });
        }
    }
    // The water has all of it at once, in pieces.
    let strong = gone * smooth(a / 0.12) * if s.dark { 0.42 } else { 0.36 } * (0.4 + 0.6 * quiet);
    for (n, off) in [(0, -0.42f32), (1, 0.0), (2, 0.42)] { water::mirror(wet, t, f.x + off * f.big, f.big * 0.42 * went(a), line + 3.0, Some(tone(main)), strong * if n == 1 { 1.0 } else { 0.6 }, 905 + n + f.seed.rem_euclid(64) * 3); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::landscape::{theme::Landscape, world::Land};
    fn style(dark: bool) -> Style { Style { land: Land::new(true, 650.0), dark, ink: [255; 3], scale: 1, theme: Landscape::NewYear, words: [288, -336, 150], len: 128 } }
    #[test]
    fn it_comes_in_volleys_and_rests() {
        let up: Vec<bool> = (0..3100).map(|n| flying(n as f32 * 0.1).next().is_some()).collect();
        let part = up.iter().filter(|u| **u).count() as f32 / up.len() as f32;
        assert!(part > 0.4 && part < 0.75, "{part}");
        assert!((0..3100).all(|n| { let t = n as f32 * 0.1; flying(t).count() <= 5 && (flying(t).next().is_none() || burning(t)) }));
    }
    #[test]
    fn a_shell_opens_falls_and_leaves_nothing() {
        let s = style(true);
        for seed in 0..40 {
            let sparks = |a: f32| { let mut dots = vec![]; shot(&mut dots, &mut vec![], &Shot { ago: RISES + a, x: 420.0, d: -430.0, from: (420.0, -47.0), big: 70.0, seed }, 5.0, &s, -47.0); dots };
            let (early, late) = (sparks(0.1), sparks(1.2));
            let wide = |all: &[Dot]| all.iter().filter(|d| d.d < -60.0).map(|d| (d.x - 420.0).abs()).fold(0.0, f32::max);
            assert!(wide(&late) > wide(&early) || early.len() < late.len());
            assert!(late.len() > 60 && late.len() < 1100, "{seed}: {}", late.len());
            assert!(sparks(BURNS - 0.02).iter().all(|d| d.level < 0.15) && sparks(BURNS + 0.1).is_empty());
        }
    }
    #[test]
    fn it_opens_away_from_what_is_read() {
        let (s, mut near, mut all) = (style(true), 0, 0);
        for n in 0..600 {
            let mut dots = vec![];
            show(&mut dots, &mut vec![], n as f32 * 0.31, false, (-560.0, 560.0, -650.0), &s, -47.0);
            all += dots.len();
            near += dots.iter().filter(|d| d.level > 0.45 && d.x.abs() < 280.0 && (-336.0..-186.0).contains(&d.d)).count();
        }
        assert!(all > 20_000 && near * 200 < all, "{near} of {all}");
    }
}
