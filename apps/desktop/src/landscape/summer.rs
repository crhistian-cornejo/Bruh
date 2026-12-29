//! Summer: the sea where the hills would be. Islands far off, a low sun or the moon that leave their road on the water, palms, a
//! parasol, a sailing boat that goes by and dolphins that jump now and then, or where the sea is clicked. By night a fire burns on
//! the sand with friends around it.
use super::{engrave::{self, GROUND, ORB, Piece, Sheet, Style, TILE, TUFT, gone, order, sign, tree_half}, foliage::{self, Tone, tone}, newyear::art as people, pet::rod, theme::{Cast, Dot, Put, Theme, Touched}, water, world::{Kind, Land, NEAR, Tree, Tuft, cloud, fraction, hash, noise, smooth}};
use gpui::RenderImage;
use std::{f32::consts::{PI, TAU}, sync::Arc};

pub struct Summer;
const CORAL: Tone = (0xEE8468, 0xCB553C);
const CREAM: Tone = (0xF7E6CC, 0xE9C68E);
const SUN: Tone = (0xF6BE6A, 0xE08C35);
const FOAM: Tone = (0x9ADCD2, 0x3C978B);
const FLAME: [Tone; 3] = [(0xE96F3F, 0xCB4F22), (0xF7A74A, 0xE08C35), (0xFFE6A4, 0xF0B95C)];

type Palm = (f32, f32, f32);
const PALMS: [Palm; 7] = [(-330.0, -4.0, 114.0), (-296.0, -4.0, 81.0), (-640.0, -4.0, 96.0), (318.0, -4.0, 87.0), (352.0, -4.0, 123.0), (384.0, -4.0, 69.0), (650.0, -4.0, 105.0)];
const PAIR: [Palm; 3] = [(-150.0, -4.0, 81.0), (140.0, -4.0, 57.0), (164.0, -4.0, 87.0)];
fn palms(land: &Land, from: f32, to: f32) -> Vec<Tree> {
    let own = if land.full { &PALMS[..] } else { &PAIR[..] };
    own.iter().enumerate().filter(|(_, p)| p.0 >= from - 60.0 && p.0 <= to + 60.0).map(|(n, &(x, root, tall))| Tree { x, root, tall, kind: Kind::Round, seed: n as u8 }).collect()
}
/// The middle of the trunk of a palm `up` of its height over its foot: it leans from the ground and straightens as it climbs.
fn trunk(seed: u8, tall: f32, up: f32) -> f32 { let side = if seed.is_multiple_of(2) { 1.0 } else { -1.0 }; side * tall * 0.13 * ((up * 1.9).sin() - 0.55) }
const CROWN: f32 = 0.76;
fn palm(s: &Style, t: &Tree) -> Arc<RenderImage> {
    let (half, high) = (tree_half(t.kind, t.tall), t.tall as i32);
    let mut sheet = Sheet::new(half as usize * 2, high as usize, s.ink, s.dark, s.scale);
    let top = (trunk(t.seed, t.tall, CROWN), CROWN * t.tall);
    // Its leaves: arches that leave the crown to every side, the lower the more they hang.
    let long = t.tall * 0.345;
    let leaves: Vec<Vec<(f32, f32)>> = (0..11).map(|n| {
        let turn = (n as f32 / 10.0 - 0.5) * 3.5 + (hash(n, 1071 + t.seed as i32) - 0.5) * 0.24;
        let reach = long * (0.86 + 0.14 * hash(n, 1072 + t.seed as i32));
        (0..=6).map(|k| { let u = k as f32 / 6.0; (top.0 + turn.sin() * reach * u, top.1 + turn.cos() * reach * 0.62 * u - 0.60 * reach * u * u * (0.45 + 0.55 * turn.sin().abs())) }).collect()
    }).collect();
    for y in 0..high {
        for x in 1..half * 2 - 1 {
            let p = (x as f32 + 0.5 - half as f32, high as f32 - y as f32 - 0.5);
            let mut best = (0.0f32, 0.0f32);
            for l in &leaves {
                for (k, w) in l.windows(2).enumerate() {
                    // A leaf is widest near its middle, and its edge is cut in fingers.
                    let u = (k as f32 + 0.5) / 6.0;
                    let wide = (0.7 + 2.3 * (PI * (u * 0.92 + 0.08)).sin()) * t.tall / 100.0;
                    let far = rod(p, w[0], w[1], 0.0);
                    let under = if p.1 < (w[0].1 + w[1].1) / 2.0 { 1.45 } else { 0.8 };
                    let deep = wide.max(0.55) * under - far - if (p.0 * 0.9 + p.1 * 0.45).rem_euclid(2.6) < 1.0 { 0.9 * u } else { 0.0 };
                    if deep > best.0 { best = (deep, if far < 0.55 { 1.0 } else { 0.0 }); }
                }
            }
            let right = p.0 > top.0;
            if best.0 > 0.0 {
                let alpha = if best.1 > 0.5 { 0.66 } else if order(x, y) < if right { 0.74 } else { 0.5 } { 0.46 } else { 0.22 };
                sheet.set(x as usize, y as usize, if s.dark { alpha } else { alpha * 1.2 });
                continue;
            }
            let up = p.1 / t.tall;
            if up < CROWN + 0.01 {
                let mid = trunk(t.seed, t.tall, up);
                let wide = (1.0 + 0.9 * (1.0 - up / CROWN)) * (t.tall / 100.0).max(0.8);
                let off = p.0 - mid;
                if off.abs() < wide { sheet.set(x as usize, y as usize, if y % 4 == 0 { 0.26 } else if off > 0.0 { 0.62 } else { 0.40 }); }
            }
        }
    }
    // Coconuts.
    for (dx, dy) in [(-1.6f32, -1.6f32), (1.4, -2.2), (0.0, -3.2)] {
        for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] { sheet.set((half as f32 + top.0 + dx) as usize + a, (high as f32 - top.1 - dy) as usize + b, if s.dark { 0.80 } else { 0.95 }); }
    }
    sheet.image()
}
fn stands_before(t: &Tree, x: f32, d: f32) -> bool { let up = (t.root - d) / t.tall; (0.0..CROWN).contains(&up) && (x - t.x - trunk(t.seed, t.tall, up)).abs() < 2.4 }

/// The islands of the horizon: the middle, half the width and the height.
const ISLES: [(f32, f32, f32); 7] = [(-520.0, 190.0, 74.0), (-372.0, 92.0, 34.0), (-168.0, 46.0, 12.0), (262.0, 60.0, 17.0), (520.0, 150.0, 58.0), (668.0, 170.0, 88.0), (-800.0, 180.0, 96.0)];
const ISLETS: [(f32, f32, f32); 3] = [(-150.0, 80.0, 32.0), (56.0, 26.0, 8.0), (172.0, 74.0, 40.0)];
fn isle(full: bool, x: f32) -> f32 {
    let own = if full { &ISLES[..] } else { &ISLETS[..] };
    own.iter().enumerate().map(|(n, &(at, half, high))| {
        let u = ((x - at) / half).abs();
        if u >= 1.0 { return 0.0; }
        high * (1.0 - u * u).powf(1.25) * (0.66 + 0.50 * noise(x / 27.0, 1081 + n as i32)) + (1.0 - u) * 5.0 * noise(x / 5.0, 1088)
    }).fold(0.0, f32::max)
}
fn isles(s: &Style, at: i32) -> Option<Piece> {
    let from = at * TILE;
    let line = water::shore(s.land.full);
    let top = line as i32 - 118;
    let mut sheet = Sheet::new(TILE as usize, (line as i32 - top) as usize, s.ink, s.dark, s.scale);
    let mut any = false;
    for x in from..from + TILE {
        let fx = x as f32 + 0.5;
        let high = isle(s.land.full, fx);
        if high < 0.8 { continue; }
        any = true;
        let lit = ((isle(s.land.full, fx - 6.0) - isle(s.land.full, fx + 6.0)) / 12.0 * 1.4).clamp(-1.0, 1.0) * 0.5 + 0.5;
        for d in (line - high).floor() as i32..line as i32 {
            let deep = d as f32 + 0.5 - (line - high);
            if deep < 0.0 { continue; }
            let mist = (-(deep / 46.0).powf(1.35)).exp();
            let alpha = if deep < 1.0 { 0.38 } else if sign(x, d, ((0.42 * lit + 0.66 * cloud((fx + deep * 0.7) / 9.0, deep / 15.0, 1085) - 0.08) * mist).min(0.74)) { 0.27 * (0.3 + 0.7 * mist) } else { continue };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, d as f32));
        }
    }
    any.then(|| Piece { image: sheet.image(), d: top, tall: line as i32 - top })
}
/// The sand: ripples of the wind, grain, and a shell here and there.
fn sand(s: &Style, at: i32) -> Option<Piece> {
    let (from, top, low) = (at * TILE, -16, s.len.max(24));
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in from..from + TILE {
        let fx = x as f32 + 0.5;
        let edge = -5.0 + 2.4 * noise(fx / 70.0, 91);
        for d in top..low {
            let fd = d as f32 + 0.5;
            if fd < edge { continue; }
            let fall = gone((fd - edge) / (low as f32 - edge));
            let ripple = ((fd - edge) * 0.52 + 1.9 * noise(fx / 31.0, 1091) + 1.1 * noise(fx / 9.0, 1092)).rem_euclid(3.0);
            let alpha = if fd < edge + 1.0 { 0.34 }
                else if ripple < 0.5 && noise(fx / 19.0 + ((fd - edge) / 5.8).floor() * 3.3, 1093) > 0.46 { 0.26 * fall }
                else if order(x + 3, d + 5) < 0.17 * fall * (0.5 + cloud(fx / 26.0, fd / 9.0, 1094)) { 0.24 * (0.4 + 0.6 * fall) }
                else { continue };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}

/// The props.
const PARASOL: u16 = 0;
const SAIL: u16 = 1;
const LOGS: u16 = 2;
const DOLPHIN: u16 = 10;
const ANGLES: u16 = 7;
const FRIEND: u16 = 40;
const GULL: u16 = 60;
/// What a click began: from here up, where in the sea, in steps of 16 points.
const SEA: u16 = 2048;

fn parasol(full: bool) -> f32 { if full { 214.0 } else { 92.0 } }
fn fire(full: bool) -> f32 { if full { -214.0 } else { -92.0 } }
/// Friends around the fire: how far from it, and which one.
fn friends(full: bool) -> &'static [(f32, u16)] { if full { &[(-31.0, 1), (-17.0, 0), (20.0, 3), (35.0, 2)] } else { &[(-18.0, 1), (18.0, 0)] } }
const SHADE: (i32, i32) = (52, 44);
fn shade(s: &Style) -> Arc<RenderImage> {
    let (wide, tall) = SHADE;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    // Tilted, in panels of two colours that meet at its tip.
    let (lean, tip) = (0.24f32, (30.0f32, 40.0f32));
    for y in 0..tall {
        for x in 0..wide {
            let p = (x as f32 + 0.5, tall as f32 - y as f32 - 0.5);
            let q = ((p.0 - tip.0) * lean.cos() - (p.1 - tip.1) * lean.sin(), (p.0 - tip.0) * lean.sin() + (p.1 - tip.1) * lean.cos());
            let (half, high) = (21.0f32, 15.0f32);
            let down = -q.1 / high;
            let across = q.0 / (half * (1.0 - (1.0 - down.clamp(0.0, 1.0)).powi(2)).sqrt().max(0.02));
            let hem = 1.0 + 0.10 * (across * 9.0).cos().abs();
            if (0.0..hem).contains(&down) && across.abs() < 1.0 {
                let panel = ((across.asin() / PI + 0.5) * 6.0).floor() as i32;
                let colour = tone(if panel % 2 == 0 { CORAL } else { CREAM }, s.dark);
                let light = 0.70 + 0.28 * (across * 0.6 + 0.4 - 0.4 * down).clamp(0.0, 1.0);
                sheet.tint(x as usize, y as usize, colour, if across.abs() > 0.94 || down < 0.06 { 0.95 } else if order(x, y) < light { 0.88 } else { 0.62 });
            } else if rod(p, (20.0, 0.0), tip, 0.75) < 0.0 {
                sheet.set(x as usize, y as usize, 0.70);
            } else if (1.0..3.0).contains(&p.1) && (24.0..46.0).contains(&p.0) {
                // A towel under it.
                sheet.tint(x as usize, y as usize, tone(if (x / 3) % 2 == 0 { FOAM } else { CREAM }, s.dark), 0.80);
            }
        }
    }
    sheet.image()
}
const YACHT: (i32, i32) = (30, 36);
fn yacht(s: &Style) -> Arc<RenderImage> {
    let (wide, tall) = YACHT;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    for y in 0..tall {
        for x in 0..wide {
            let p = (x as f32 + 0.5, tall as f32 - y as f32 - 0.5);
            let up = (p.1 - 6.0) / 28.0;
            // The sail fills with wind: its edge is a curve.
            let main = (0.0..1.0).contains(&up) && p.0 > 15.2 && p.0 < 15.2 + 12.0 * (1.0 - up).powf(0.8);
            let jib = (0.0..0.86).contains(&up) && p.0 < 13.6 && p.0 > 13.6 - 9.5 * (1.0 - up / 0.86).powf(0.9);
            let hull = p.1 < 5.0 && p.0 > 2.0 + (4.0 - p.1).max(0.0) * 0.5 && p.0 < 28.0 - (5.0 - p.1) * 1.1;
            if main { if (0.30..0.44).contains(&up) { sheet.tint(x as usize, y as usize, tone(CORAL, s.dark), 0.92) } else { sheet.set(x as usize, y as usize, if s.dark { 0.74 } else if order(x, y) < 0.3 { 0.36 } else { 0.18 }) } }
            else if jib { sheet.set(x as usize, y as usize, if s.dark { 0.56 } else if order(x, y) < 0.5 { 0.42 } else { 0.26 }) }
            else if hull { sheet.set(x as usize, y as usize, if p.1 > 4.0 { 0.82 } else if s.dark { 0.44 } else { 0.70 }) }
            else if (p.0 - 14.4).abs() < 0.5 && (5.0..35.0).contains(&p.1) { sheet.set(x as usize, y as usize, 0.66) }
        }
    }
    sheet.image()
}
const FISH: i32 = 34;
/// A dolphin that jumps to the right, turned as its jump goes: up at first, then level, then down.
fn dolphin(s: &Style, angle: u16) -> Arc<RenderImage> {
    let turn = (0.5 - angle as f32 / (ANGLES - 1) as f32) * 1.9;
    let mut sheet = Sheet::new(FISH as usize, FISH as usize, s.ink, s.dark, s.scale);
    for y in 0..FISH {
        for x in 0..FISH {
            let (dx, dy) = (x as f32 + 0.5 - FISH as f32 / 2.0, FISH as f32 / 2.0 - y as f32 - 0.5);
            let p = (dx * turn.cos() + dy * turn.sin(), -dx * turn.sin() + dy * turn.cos());
            // Its back is an arch.
            let q = (p.0, p.1 + p.0 * p.0 * 0.020);
            let u = q.0 / 11.0;
            let thick = if u.abs() < 1.0 { 3.3 * (1.0 - u.abs().powf(2.2)).max(0.0) * if u < 0.0 { 1.0 + 0.45 * u } else { 1.0 } + 0.5 } else { 0.0 };
            let body = q.1.abs() < thick;
            let beak = rod(q, (9.0, -0.8), (13.0, -1.2), 0.8) < 0.0;
            let fin = q.1 > 0.0 && q.0 < 0.8 + (3.0 - q.1) * 0.2 && q.0 > -3.6 + (q.1 - 2.0) * 0.6 && q.1 < 6.4 && q.1 - 2.0 < (0.8 - q.0) * 1.9;
            let tail = rod(q, (-10.0, 0.0), (-13.4, 3.0), 0.9).min(rod(q, (-10.0, 0.0), (-13.4, -2.6), 0.9)) < 0.0;
            let flipper = rod(q, (3.2, -2.0), (1.0, -5.0), 0.8) < 0.0;
            if !(body || beak || fin || tail || flipper) { continue; }
            // Dark above and pale below.
            let belly = body && q.1 < -0.8;
            sheet.set(x as usize, y as usize, if s.dark { if belly { 0.92 } else if body && q.1 > thick - 1.0 { 0.80 } else { 0.52 } } else if belly { 0.34 } else { 0.86 });
        }
    }
    sheet.image()
}
/// The jump of a dolphin: how long it lasts, how far and how high it goes.
const JUMP: f32 = 1.25;
const LEAPS: f32 = 17.0;
/// The jumps in the air at `t`, as which, where they leave the water and how far into them.
fn jumps(t: f32, full: bool) -> impl Iterator<Item = (i32, f32, f32)> {
    let round = (t / LEAPS).floor() as i32;
    let into = t - round as f32 * LEAPS;
    (0..3).filter_map(move |n| {
        // Three together, one after another.
        let at = (into - 6.0 - 0.42 * n as f32) / JUMP;
        let home = (hash(round, 1101) - 0.5) * if full { 760.0 } else { 150.0 };
        (0.0..1.0).contains(&at).then_some((n, home - 24.0 * n as f32, at))
    })
}

impl Theme for Summer {
    fn key(&self) -> &'static str { "summer" }
    fn title(&self) -> &'static str { mark!("Verano") }
    fn view(&self) -> f32 { 108.0 }
    fn sinks(&self) -> f32 { 118.0 }
    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        match layer {
            GROUND => sand(s, at),
            NEAR => { let trees = palms(&s.land, (at * TILE) as f32, ((at + 1) * TILE) as f32); water::sea(s, at, &|x, d| trees.iter().any(|t| stands_before(t, x, d))) }
            1 => isles(s, at),
            _ => None,
        }
    }
    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { palms(land, from, to) }
    fn tree(&self, s: &Style, t: &Tree) -> Arc<RenderImage> { palm(s, t) }
    /// Little grass; among it, starfish and shells.
    fn tufts(&self, land: &Land, from: f32, to: f32) -> Vec<Tuft> {
        land.tufts(from, to).into_iter().filter_map(|mut t| { let own = hash(t.x as i32, 1111); if own > 0.42 { return None; } if own < 0.10 { t.kind = 20; } else if own < 0.18 { t.kind = 21; } Some(t) }).collect()
    }
    fn tuft(&self, s: &Style, kind: u8) -> Arc<RenderImage> {
        let shape: &[&str] = match kind { 20 => &["   #   ", "   #   ", "#######", " ##### ", "  ###  ", " ## ## ", " #   # "], 21 => &["  ###  ", " # # # ", "#  #  #", " # # # ", "  ###  "], _ => return engrave::tuft(s, kind) };
        let mut sheet = Sheet::new(TUFT[0] as usize, TUFT[1] as usize, s.ink, s.dark, s.scale);
        for (y, row) in shape.iter().enumerate() { for (x, b) in row.bytes().enumerate() { if b == b'#' { sheet.tint(x + 5, TUFT[1] as usize - shape.len() + y, tone(if kind == 20 { CORAL } else { CREAM }, s.dark), 0.85); } } }
        sheet.image()
    }
    /// The sun of a late afternoon, whose foot is cut in bands by the haze.
    fn orb(&self, s: &Style, night: bool) -> Arc<RenderImage> {
        if night { return engrave::orb(s, true); }
        let n = ORB as i32;
        let mut sheet = Sheet::new(n as usize, n as usize, s.ink, s.dark, s.scale);
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (x as f32 + 0.5 - ORB / 2.0, y as f32 + 0.5 - ORB / 2.0);
                let far = dx.hypot(dy);
                let round = 33.0;
                if far < round {
                    let low = (dy + 2.0) / round;
                    if low > 0.0 && fraction(low * 5.0) < 0.16 + 0.42 * low { continue; }
                    let colour = if order(x, y) < smooth((dy / round + 0.7) / 1.6) { CORAL } else { SUN };
                    sheet.tint(x as usize, y as usize, tone(colour, s.dark), if far > round - 1.0 { 0.80 } else { 0.62 });
                } else if order(x, y) < 0.42 * (1.0 - (far - round) / (ORB / 2.0 - round)).max(0.0).powi(2) { sheet.tint(x as usize, y as usize, tone(SUN, s.dark), 0.34); }
            }
        }
        sheet.image()
    }
    fn fair(&self) -> bool { false }
    fn busy(&self, t: f32, touched: &Touched) -> bool { jumps(t, true).next().is_some() || touched.values().any(|&(_, when)| t - when < JUMP + 0.6) }
    fn prop(&self, s: &Style, n: u16) -> Arc<RenderImage> {
        match n {
            PARASOL => shade(s),
            SAIL => yacht(s),
            LOGS => {
                let mut sheet = Sheet::new(22, 8, s.ink, s.dark, s.scale);
                for y in 0..8 { for x in 0..22 { let p = (x as f32 + 0.5, 8.0 - y as f32 - 0.5); let deep = [((2.0, 1.2), (17.0, 5.2)), ((20.0, 1.2), (5.0, 5.2)), ((4.0, 1.4), (18.0, 1.4))].iter().map(|l| -rod(p, l.0, l.1, 1.4)).fold(-9.0, f32::max); if deep > 0.0 { sheet.set(x, y, if deep < 0.8 { 0.66 } else { 0.34 }); } } }
                sheet.image()
            }
            n if n >= GULL => engrave::bird(s, (n - GULL) as usize),
            n if n >= FRIEND => people::person(s, true, (n - FRIEND) / people::ARMS, (n - FRIEND) % people::ARMS),
            n => dolphin(s, n - DOLPHIN),
        }
    }
    fn touched(&self, land: &Land, x: f32, d: f32) -> Option<u16> {
        if (x - fire(land.full)).abs() < 40.0 && (-30.0..4.0).contains(&d) { return Some(LOGS); }
        (water::shore(land.full) - 14.0..-6.0).contains(&d).then(|| SEA + ((x / 16.0).round() as i32 + 512).clamp(0, 1024) as u16)
    }

    fn cast(&self, c: &mut Cast) {
        let (t, still, dark, full, night) = (if c.still { 3.0 } else { c.t }, c.still, c.style.dark, c.style.land.full, c.night);
        let line = water::shore(full);
        let trees = palms(&c.style.land, c.from, c.to);
        let mut wet: Vec<Dot> = Vec::new();
        water::glitter(&mut wet, t, c.from, c.to, full);
        // The road of the sun or of the moon.
        if let Some((x, _)) = c.orb {
            for (n, (wide, level)) in [(26.0, 0.55), (15.0, 0.62), (40.0, 0.24)].into_iter().enumerate() { water::mirror(&mut wet, t, x, wide, line + 2.0, if dark { None } else { Some(tone(SUN, false)) }, level * if dark { 0.7 } else { 1.0 }, 1121 + n as i32); }
        }
        // Foam: two lines that come up the sand and go back.
        for (n, slow) in [(0, 0.55f32), (1, 0.55)] {
            let come = (t * slow + n as f32 * PI).sin();
            for k in (c.from / 5.0).floor() as i32..=(c.to / 5.0).ceil() as i32 {
                let x = k as f32 * 5.0;
                let on = noise(x / 34.0 + n as f32 * 5.0, 1131 + (((t * slow + n as f32 * PI + PI / 2.0) / TAU).floor() as i32).rem_euclid(97));
                if on < 0.32 { continue; }
                let d = -8.5 - 2.6 * come + 2.2 * noise(x / 26.0, 1133) - n as f32 * 1.5;
                wet.push(Dot { x, d: d.round(), size: [4.0, 1.0], colour: Some(tone(FOAM, dark)), level: 0.60 * smooth((on - 0.32) / 0.3) * (0.55 + 0.45 * come) * c.style.quiet(x, d), round: false });
            }
        }

        // The boat takes some minutes from one side to the other.
        let span = c.to - c.from + 200.0;
        let (w, h) = (YACHT.0 as f32, YACHT.1 as f32);
        let x = if still { if full { c.from + span * 0.30 } else { 66.0 } } else { c.from - 100.0 + (t * 3.4 + span * 0.36).rem_euclid(span) };
        let rides = if still { 0.0 } else { (t * 0.9).sin() * 0.8 };
        c.shots.stands.push(Put::whole((c.prop)(SAIL), (x - w / 2.0).round(), line + 7.0 - h + rides, w, h));
        water::mirror(&mut wet, t, x, 17.0, line + 9.0, None, 0.30, 1141);

        // The dolphins, on their own and where they are called.
        let asked = c.touched.iter().filter(|(n, _)| **n >= SEA).map(|(&n, &(_, when))| (0, (n - SEA) as f32 * 16.0 - 8192.0 - 20.0, (c.t - when) / JUMP));
        let all: Vec<(i32, f32, f32)> = if still { if full { vec![(0, 30.0, 0.5)] } else { vec![] } } else { jumps(t, full).chain(asked).collect() };
        for (n, home, at) in all {
            let (from, reach, high) = (line + 26.0 + 3.0 * n as f32, 46.0, 34.0);
            let from = if full { from } else { from - 8.0 };
            let up = high * 4.0 * at * (1.0 - at);
            if (0.0..1.0).contains(&at) {
                let half = FISH as f32 / 2.0;
                let (x, d) = (home + reach * at, from - up);
                // Only what is out of the water.
                let shown = (from + 1.0 - (d - half)).min(FISH as f32);
                if shown > 1.0 { c.shots.stands.push(Put { part: Some([(x - half).round(), d - half, FISH as f32, shown]), ..Put::whole((c.prop)(DOLPHIN + ((at * ANGLES as f32) as u16).min(ANGLES - 1)), (x - half).round(), (d - half).round(), FISH as f32, FISH as f32) }); }
            }
            // It leaves the sea and comes back to it with a splash.
            for (k, (where_to, ago)) in [(0.0, at * JUMP), (reach, (at - 0.86) * JUMP)].into_iter().enumerate() {
                if !(0.0..0.8).contains(&ago) { continue; }
                for g in 0..16 {
                    let of = |salt: i32| hash(g + 16 * k as i32 + 40 * n, 1151 + salt);
                    let (vx, vy) = ((of(0) - 0.5) * 46.0, 26.0 + 40.0 * of(1));
                    let d = from - vy * ago + 74.0 * ago * ago;
                    if d < from + 1.0 { wet.push(Dot { x: (home + where_to + vx * ago).round(), d: d.round(), size: if of(2) > 0.6 { [2.0, 2.0] } else { [1.0, 1.0] }, colour: Some(tone(FOAM, dark)), level: 0.9 * (1.0 - ago / 0.8), round: false }); }
                }
                let wide = 8.0 + 34.0 * ago;
                wet.push(Dot { x: (home + where_to - wide / 2.0).round(), d: from, size: [wide, 1.0], colour: None, level: 0.45 * (1.0 - ago / 0.8), round: false });
            }
        }
        c.shots.dots.extend(wet.into_iter().filter(|q| !trees.iter().any(|t| stands_before(t, q.x + q.size[0] / 2.0, q.d))));

        // On the sand.
        let (w, h) = (SHADE.0 as f32, SHADE.1 as f32);
        c.shots.stands.push(Put::whole((c.prop)(PARASOL), parasol(full) - w / 2.0, -3.0 - h, w, h));
        let at = fire(full);
        let fed = c.touched.get(&LOGS).map(|&(_, when)| c.t - when).filter(|a| !still && (0.0..4.0).contains(a));
        for (n, &(off, kind)) in friends(full).iter().enumerate() {
            let (w, h) = people::person_size(true);
            let beat = (t * 1.7 + n as f32 * 0.31).fract() < 0.5;
            let arms = if fed.is_some() && beat { people::WAVE } else if (t / 9.0 + n as f32 * 0.29).fract() < 0.12 { people::WAVE } else { people::REST };
            c.shots.stands.push(Put::whole((c.prop)(FRIEND + kind * people::ARMS + arms), at + off - w as f32 / 2.0, -4.0 - h as f32, w as f32, h as f32));
        }
        c.shots.stands.push(Put::whole((c.prop)(LOGS), at - 11.0, -12.0, 22.0, 8.0));
        // The fire burns by night, and by day only while someone feeds it.
        let burns = night.max(fed.map_or(0.0, |a| smooth(a / 0.3) * smooth((4.0 - a) / 1.2)));
        if burns > 0.02 {
            let dots = &mut c.shots.dots;
            let big = burns * (1.0 + fed.map_or(0.0, |a| 0.7 * smooth(a / 0.25) * smooth((4.0 - a) / 2.0)));
            if dark { foliage::glow(dots, at, -16.0, 58.0 * big.min(1.3), tone(FLAME[0], dark), 1.0); }
            for k in -6..=6i32 {
                let side = 1.0 - (k as f32 / 7.0).powi(2);
                for (n, (tall, colour)) in [(23.0, FLAME[0]), (15.0, FLAME[1]), (8.0, FLAME[2])].into_iter().enumerate() {
                    if k.abs() > 6 - 2 * n as i32 { continue; }
                    let lick = 0.62 + 0.38 * noise(k as f32 * 0.8 + t * 1.3, 1161) + 0.28 * (t * (6.0 + hash(k, 1162) * 4.0) + k as f32 * 1.9).sin();
                    let high = (tall * side * lick * big).round();
                    if high >= 1.0 { dots.push(Dot { x: at + k as f32 * 1.5 - 0.75, d: -8.0 - high, size: [1.5, high], colour: Some(tone(colour, dark)), level: 0.86 * burns, round: false }); }
                }
            }
            for n in 0..if fed.is_some() { 34 } else { 16 } {
                let own = |salt: i32| hash(n, 1171 + salt);
                let life = (t * (0.24 + 0.2 * own(0)) + own(1)).fract();
                let (x, d) = (at + (own(2) - 0.5) * 12.0 + 11.0 * life * (t * 0.9 + own(3) * TAU).sin(), -22.0 - 92.0 * life);
                dots.push(Dot { x, d, size: [1.0 + (own(4) * 1.5).round() * 0.5; 2], colour: Some(tone(FLAME[1 + (own(5) * 1.99) as usize], dark)), level: burns * (1.0 - life).powf(1.4) * (0.6 + 0.4 * (t * 9.0 + own(6) * TAU).sin()).max(0.0) * c.style.quiet(x, d), round: false });
            }
            if dark { for g in 0..46 { let of = |salt: i32| hash(g, 1181 + salt); let far = (of(0) + of(1) - 1.0) * 74.0; dots.push(Dot { x: (at + far).round(), d: (-4.0 + 9.0 * of(2)).round(), size: [2.0, 1.0], colour: Some(tone(FLAME[1], dark)), level: burns * 0.34 * (1.0 - far.abs() / 76.0), round: false }); } }
        }
        // Gulls by day.
        if night < 0.5 && full {
            for n in 0..4 {
                let own = |salt: i32| hash(n, 1191 + salt);
                let (x, d) = (330.0 * own(0) - 480.0 + 60.0 * (t * 0.16 + own(1) * TAU).sin(), c.top * (0.46 + 0.16 * own(2)) + 14.0 * (t * 0.31 + own(3) * TAU).sin());
                let [w, h] = engrave::BIRD;
                if x < c.from + 20.0 { continue; }
                let flaps = (t * 0.23 + own(4)).fract() < 0.3;
                c.shots.air.push(Put::whole((c.prop)(GULL + if flaps { [0, 1, 2, 1][((t * 5.0) as usize + n as usize) % 4] } else { 1 }), x - w / 2.0, d - h / 2.0, w, h));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_dolphins_jump_now_and_then_and_where_they_are_called() {
        let part = (0..3400).filter(|n| jumps(*n as f32 * 0.1, true).next().is_some()).count() as f32 / 3400.0;
        assert!(part > 0.05 && part < 0.25, "{part}");
        let land = Land::new(true, 650.0);
        let n = Summer.touched(&land, 104.0, -30.0).unwrap();
        assert!(n >= SEA && ((n - SEA) as f32 * 16.0 - 8192.0 - 104.0).abs() <= 8.0);
        assert_eq!((Summer.touched(&land, fire(true), -10.0), Summer.touched(&land, 0.0, -300.0)), (Some(LOGS), None));
    }
    #[test]
    fn a_palm_and_a_dolphin_fit_their_picture() {
        let s = Style { land: Land::new(true, 650.0), dark: true, ink: [255; 3], scale: 1, theme: crate::landscape::theme::Landscape::Summer, words: [0; 3], len: 128 };
        for t in palms(&s.land, -900.0, 900.0) {
            let (w, h) = (tree_half(t.kind, t.tall) as usize * 2, t.tall as usize);
            let a: Vec<u8> = palm(&s, &t).as_bytes(0).unwrap().chunks(4).map(|c| c[3]).collect();
            assert!((0..h).all(|y| a[y * w] == 0 && a[y * w + w - 1] == 0) && (0..w).all(|x| a[x] == 0), "{}", t.x);
            assert!((0..w).any(|x| a[(h - 1) * w + x] > 0));
        }
        let n = FISH as usize;
        for k in 0..ANGLES { let a: Vec<u8> = dolphin(&s, k).as_bytes(0).unwrap().chunks(4).map(|c| c[3]).collect(); assert!((0..n).all(|y| a[y * n] == 0 && a[y * n + n - 1] == 0 && a[y] == 0 && a[(n - 1) * n + y] == 0), "{k}"); }
    }
}
