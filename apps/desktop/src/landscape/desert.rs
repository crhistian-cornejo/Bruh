//! Desert: sweeping wind-carved dunes, saguaro cacti standing guard along the flanks, a nomad tent with a warm lantern fire,
//! drifting ribbons of sand, and clear desert skies with occasional shooting stars. Clicking a cactus makes it bloom briefly;
//! clicking the camp flares warm embers into the night air.
use super::{
    engrave::{GROUND, ORB, Piece, Sheet, Style, TILE, TUFT, gone, order, sign, tree_half},
    foliage::{self, Tone, tone},
    pet::rod,
    theme::{Cast, Dot, Put, Theme, Touched},
    world::{Kind, Land, NEAR, Tree, Tuft, cloud, fraction, hash, noise, smooth},
};
use gpui::RenderImage;
use std::{f32::consts::TAU, sync::Arc};

pub struct Desert;

/// Warm desert accents: sun amber, lantern embers, and fleeting cactus blossoms.
const SUN: Tone = (0xF6C472, 0xD98B32);
const EMBER: [Tone; 3] = [(0xE8723E, 0xC64F1F), (0xF6AD4A, 0xDF8925), (0xFFE39B, 0xEDB54A)];
const BLOOM: Tone = (0xF48FA2, 0xCC536D);

/// Sweeping dune ridge height at `x`, as `d` (negative is up). Smooth S-curves with sharp crests.
fn dune_top(land: &Land, layer: usize, x: f32) -> Option<f32> {
    let k = land.k;
    let (base, high, span, phase, seed) = if !land.full {
        match layer {
            1 => (26.0, 52.0, 128.0, 0.8, 1301),
            2 => (9.0, 28.0, 88.0, -0.4, 1302),
            _ => return None,
        }
    } else {
        match layer {
            0 => (78.0 * k, 152.0 * k, 320.0, 0.4, 1301),
            1 => (40.0 * k, 102.0 * k, 218.0, 1.9, 1302),
            _ => (12.0 * k, 48.0 * k, 160.0, -0.7, 1303),
        }
    };
    let open = 0.48 + 0.52 * smooth(x.abs() / if land.full { 480.0 } else { 150.0 });
    // Asymmetric dune wave: gentle windward climb, steeper slip face.
    let wave = ((x / span + phase).sin() * 0.55 + (x / (span * 0.53) + phase * 1.7).sin() * 0.25 + 0.8) * 0.5;
    let swell = 0.65 * wave.clamp(0.0, 1.0) + 0.35 * noise(x / (span * 0.72), seed);
    let crest = swell.powf(1.25);
    Some(-(base + high * open * crest))
}

fn dune_cut(land: &Land, layer: usize, x: f32) -> f32 {
    let edge = -5.0 + 2.2 * noise(x / 68.0, 1310);
    (layer + 1..3).fold(edge, |low, near| dune_top(land, near, x).map_or(low, |top| low.min(top - 1.5)))
}

/// Engraved sand dunes with crisp sunlit crests, subtle wind-ripple stripes on one slope, and stippled shadow slip faces.
fn dune_piece(s: &Style, layer: usize, at: i32, hidden: &dyn Fn(f32, f32) -> bool) -> Option<Piece> {
    let from = at * TILE;
    let xs = from..from + TILE;
    let (ink, mist) = match (s.land.full, layer) {
        (false, 1) => (0.22, 34.0),
        (false, 2) => (0.28, 22.0),
        (true, 0) => (0.21, 86.0 * s.land.k),
        (true, 1) => (0.26, 56.0 * s.land.k),
        (true, 2) => (0.31, 36.0 * s.land.k),
        _ => return None,
    };
    let tops: Vec<f32> = (from - 8..from + TILE + 8).map(|x| dune_top(&s.land, layer, x as f32 + 0.5).unwrap_or(0.0)).collect();
    let top_at = |x: i32| tops[(x - (from - 8)) as usize];
    let top = xs.clone().map(top_at).fold(f32::MAX, f32::min).floor() as i32 - 4;
    let low = xs.clone().map(|x| dune_cut(&s.land, layer, x as f32 + 0.5)).fold(f32::MIN, f32::max).ceil() as i32 + 1;
    if low <= top { return None; }
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in xs {
        let fx = x as f32 + 0.5;
        let (line, cut) = (top_at(x), dune_cut(&s.land, layer, fx));
        let slope = (top_at(x + 6) - top_at(x - 6)) / 12.0;
        // Right-facing slopes catch the sun/moon; left-facing slip faces hold denser engraving grain.
        let slip = (-slope * 2.2).clamp(-1.0, 1.0) * 0.5 + 0.5;
        for d in line.floor() as i32..low {
            let fd = d as f32 + 0.5;
            if fd < line || fd >= cut || hidden(fx, fd) { continue; }
            let deep = fd - line;
            let fade = (-(deep / mist).powf(1.3)).exp();
            let alpha = if deep < 1.1 {
                ink * 1.35
            } else {
                // Fine curved wind ripples running parallel to the dune crest.
                let ripple = (deep * 0.42 + 1.8 * noise(fx / 26.0, 1320 + layer as i32)).rem_euclid(3.2);
                let dense = ((0.18 + 0.54 * slip) * fade).min(0.72);
                if ripple < 0.55 && deep > 3.0 && order(x, d) < 0.62 * fade {
                    ink * (0.34 + 0.56 * fade)
                } else if sign(x, d, dense) {
                    ink * (0.24 + 0.72 * fade)
                } else {
                    continue;
                }
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}

/// Rippled desert sand below the cat's line, fading smoothly to nothing.
fn sand_floor(s: &Style, at: i32) -> Option<Piece> {
    let (from, top, low) = (at * TILE, -14, s.len.max(24));
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in from..from + TILE {
        let fx = x as f32 + 0.5;
        let edge = -5.0 + 2.2 * noise(fx / 68.0, 1310);
        for d in top..low {
            let fd = d as f32 + 0.5;
            if fd < edge { continue; }
            let fall = gone((fd - edge) / (low as f32 - edge));
            let ripple = ((fd - edge) * 0.48 + 2.1 * noise(fx / 34.0, 1331) + 0.9 * noise(fx / 11.0, 1332)).rem_euclid(3.4);
            let alpha = if fd < edge + 1.0 {
                0.34
            } else if ripple < 0.52 && noise(fx / 22.0 + ((fd - edge) / 6.0).floor() * 3.1, 1333) > 0.44 {
                0.25 * fall
            } else if order(x + 2, d + 3) < 0.16 * fall * (0.55 + 0.45 * cloud(fx / 28.0, fd / 10.0, 1334)) {
                0.22 * (0.4 + 0.6 * fall)
            } else {
                continue;
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}

/// Saguaro cacti placed along the flanks (and framing the thumbnail cleanly).
type Saguaro = (f32, f32, u8);
const CACTI_FULL: [Saguaro; 10] = [
    (-560.0, 60.0, 0), (-420.0, 48.0, 1), (-336.0, 66.0, 2), (-252.0, 39.0, 3), (-166.0, 51.0, 0),
    (218.0, 57.0, 1), (288.0, 42.0, 2), (372.0, 69.0, 0), (470.0, 48.0, 3), (610.0, 54.0, 1),
];
const CACTI_SMALL: [Saguaro; 4] = [(-144.0, 42.0, 1), (-54.0, 51.0, 0), (84.0, 39.0, 2), (146.0, 48.0, 3)];

fn cacti(land: &Land, from: f32, to: f32) -> Vec<Tree> {
    let list = if land.full { &CACTI_FULL[..] } else { &CACTI_SMALL[..] };
    list.iter().filter(|c| c.0 >= from - 24.0 && c.0 <= to + 24.0).map(|&(x, tall, seed)| {
        let root = dune_top(land, NEAR, x).unwrap_or(-6.0).max(-18.0).min(-4.0).round();
        Tree { x, root, tall, kind: Kind::Bare, seed }
    }).collect()
}

/// Draws a ribbed saguaro cactus with asymmetrical curved arms.
fn saguaro(s: &Style, t: &Tree) -> Arc<RenderImage> {
    let half = tree_half(t.kind, t.tall);
    let (wide, high) = ((half * 2) as usize, t.tall as usize);
    let mut sheet = Sheet::new(wide, high, s.ink, s.dark, s.scale);
    let r = (t.tall * 0.056).clamp(1.8, 3.3);
    let arm_r = (r * 0.78).max(1.4);
    let flip = if t.seed % 2 == 0 { 1.0 } else { -1.0 };
    let left_h = t.tall * (0.42 + 0.08 * (t.seed % 3) as f32);
    let right_h = t.tall * (0.56 + 0.06 * ((t.seed + 1) % 3) as f32);
    let reach_l = t.tall * 0.22 * flip;
    let reach_r = -t.tall * 0.20 * flip;
    let shape = |p: (f32, f32)| {
        let trunk = rod(p, (0.0, 0.0), (0.0, t.tall - r - 1.0), r);
        let arm1 = rod(p, (0.0, left_h), (reach_l, left_h), arm_r)
            .min(rod(p, (reach_l, left_h), (reach_l, (left_h + t.tall * 0.28).min(t.tall - 4.0)), arm_r));
        let arm2 = if t.seed == 3 {
            99.0
        } else {
            rod(p, (0.0, right_h), (reach_r, right_h), arm_r)
                .min(rod(p, (reach_r, right_h), (reach_r, (right_h + t.tall * 0.24).min(t.tall - 6.0)), arm_r))
        };
        trunk.min(arm1).min(arm2)
    };
    for y in 0..high {
        for x in 0..wide {
            let p = (x as f32 + 0.5 - half as f32, high as f32 - y as f32 - 0.5);
            let deep = -shape(p);
            if deep <= 0.0 { continue; }
            let lit = p.0 > 0.2;
            let rib = (p.0.round() as i32).rem_euclid(2) == 0;
            let alpha = if deep < 1.0 {
                if lit { 0.62 } else { 0.44 }
            } else if rib && order(x as i32, y as i32) < if lit { 0.72 } else { 0.46 } {
                0.42
            } else {
                0.20
            };
            sheet.set(x, y, if s.dark { alpha } else { alpha * 1.1 });
        }
    }
    sheet.image()
}

/// Nomad tent and low lantern camp.
fn camp_at(full: bool) -> (f32, f32) { if full { (-208.0, -4.0) } else { (-102.0, -4.0) } }
const TENT_SIZE: (i32, i32) = (46, 26);
const TENT: u16 = 0;
const CACTUS_BASE: u16 = 20;

fn tent(s: &Style) -> Arc<RenderImage> {
    let (wide, tall) = TENT_SIZE;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    let apex = (22.0f32, 22.0f32);
    let inside = |p: (f32, f32)| {
        if p.1 < 0.0 || p.1 > apex.1 { return false; }
        let u = p.1 / apex.1;
        // Gently sagging nomad canopy slopes.
        let sag = 2.6 * u * (1.0 - u);
        let left = 4.0 + (apex.0 - 4.0) * u + sag;
        let right = 40.0 - (40.0 - apex.0) * u - sag;
        p.0 >= left && p.0 <= right
    };
    for y in 0..tall {
        for x in 0..wide {
            let p = (x as f32 + 0.5, tall as f32 - y as f32 - 0.5);
            // Guy ropes at both ends.
            if rod(p, (1.0, 0.5), (10.0, 9.0), 0.45) < 0.0 || rod(p, (44.0, 0.5), (34.0, 9.0), 0.45) < 0.0 {
                sheet.set(x as usize, y as usize, 0.42);
                continue;
            }
            if !inside(p) { continue; }
            let edge = !inside((p.0 - 1.0, p.1)) || !inside((p.0 + 1.0, p.1)) || !inside((p.0, p.1 + 1.0));
            let door = (p.0 - 21.5).abs() < 5.0 * (1.0 - p.1 / 12.0).max(0.0) && p.1 < 12.0;
            let pole = (p.0 - apex.0).abs() < 0.8 && p.1 < apex.1;
            let stripe = (p.1 as i32) % 4 == 0;
            let lit = p.0 > apex.0;
            let alpha = if door {
                if s.dark { 0.08 } else { 0.72 }
            } else if edge || pole {
                if s.dark { 0.68 } else { 0.82 }
            } else if stripe {
                if lit { 0.46 } else { 0.30 }
            } else if order(x, y) < if lit { 0.54 } else { 0.30 } {
                0.34
            } else {
                0.15
            };
            sheet.set(x as usize, y as usize, alpha);
        }
    }
    sheet.image()
}

/// Desert sun with warm amber tint by day; crisp crescent moon by night.
fn desert_orb(s: &Style, night: bool) -> Arc<RenderImage> {
    if night { return super::engrave::orb(s, true); }
    let n = ORB as i32;
    let mut sheet = Sheet::new(n as usize, n as usize, s.ink, s.dark, s.scale);
    let round = 22.0;
    let colour = tone(SUN, s.dark);
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - ORB / 2.0, y as f32 + 0.5 - ORB / 2.0);
            let far = dx.hypot(dy);
            let glow = (1.0 - (far - round) / (ORB / 2.0 - round)).clamp(0.0, 1.0);
            if far < round - 1.2 {
                if order(x, y) < 0.16 + 0.28 * smooth(far / round) { sheet.tint(x as usize, y as usize, colour, 0.38); }
            } else if far < round {
                sheet.tint(x as usize, y as usize, colour, 0.62);
            } else if order(x, y) < glow * glow * glow * 0.46 {
                sheet.tint(x as usize, y as usize, colour, 0.16 * glow);
            }
        }
    }
    sheet.image()
}

impl Theme for Desert {
    fn key(&self) -> &'static str { "desert" }
    fn title(&self) -> &'static str { mark!("Desierto") }
    fn view(&self) -> f32 { -84.0 }
    fn fair(&self) -> bool { false }
    fn orb(&self, s: &Style, night: bool) -> Arc<RenderImage> { desert_orb(s, night) }

    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        if layer == GROUND { return sand_floor(s, at); }
        let (from, to) = ((at * TILE) as f32 - 30.0, ((at + 1) * TILE) as f32 + 30.0);
        let all = cacti(&s.land, from, to);
        let (tx, td) = camp_at(s.land.full);
        dune_piece(s, layer, at, &|x, d| {
            all.iter().any(|c| (x - c.x).abs() < 3.0 && d > c.root - c.tall + 4.0 && d < c.root)
                || ((x - tx).abs() < 16.0 && (td - 16.0..=td).contains(&d))
        })
    }

    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { cacti(land, from, to) }
    fn tree(&self, s: &Style, t: &Tree) -> Arc<RenderImage> { saguaro(s, t) }

    fn tufts(&self, land: &Land, from: f32, to: f32) -> Vec<Tuft> {
        land.tufts(from, to).into_iter().filter(|t| hash(t.x as i32, 1341) < 0.28).collect()
    }
    fn tuft(&self, s: &Style, kind: u8) -> Arc<RenderImage> {
        // Sparse dry desert scrub twigs.
        let mut sheet = Sheet::new(TUFT[0] as usize, TUFT[1] as usize, s.ink, s.dark, s.scale);
        let twigs = 2 + (kind % 2) as i32;
        for n in 0..twigs {
            let spread = (n as f32 - (twigs - 1) as f32 / 2.0) * 2.2;
            let long = 4.0 + (hash(n, 1345 + kind as i32) * 4.0).floor();
            for up in 0..long as i32 {
                let u = up as f32 / long;
                let x = (TUFT[0] / 2.0 + spread * (0.7 + 1.4 * u)).clamp(0.0, TUFT[0] - 1.0) as usize;
                sheet.set(x, (TUFT[1] as i32 - 1 - up) as usize, 0.34 - 0.12 * u);
            }
        }
        sheet.image()
    }

    fn prop(&self, s: &Style, n: u16) -> Arc<RenderImage> {
        if n == TENT { return tent(s); }
        super::engrave::tuft(s, 0)
    }

    fn touched(&self, land: &Land, x: f32, d: f32) -> Option<u16> {
        let (tx, td) = camp_at(land.full);
        if (x - tx).abs() < 26.0 && (td - 28.0..=td + 4.0).contains(&d) { return Some(TENT); }
        let list = cacti(land, x - 30.0, x + 30.0);
        list.iter().enumerate().find(|(_, c)| (x - c.x).abs() < 16.0 && (c.root - c.tall - 4.0..=c.root + 2.0).contains(&d))
            .map(|(i, _)| CACTUS_BASE + i as u16)
    }

    fn busy(&self, t: f32, touched: &Touched) -> bool {
        touched.values().any(|&(_, when)| t - when < 3.6)
    }

    fn cast(&self, c: &mut Cast) {
        let (t, still, dark, full) = (if c.still { 4.2 } else { c.t }, c.still, c.style.dark, c.style.land.full);
        let (tx, td) = camp_at(full);
        let (tw, th) = (TENT_SIZE.0 as f32, TENT_SIZE.1 as f32);
        if tx + tw / 2.0 > c.from && tx - tw / 2.0 < c.to {
            c.shots.stands.push(Put::whole((c.prop)(TENT), (tx - tw / 2.0).round(), td - th, tw, th));
            // Small campfire / lantern right beside the tent opening.
            let fx = tx + 16.0;
            let fd = td - 3.0;
            let flare = c.touched.get(&TENT).map(|&(_, when)| t - when).filter(|a| !still && (0.0..3.6).contains(a));
            let boost = flare.map_or(0.0, |a| smooth((3.6 - a) / 1.2) * smooth(a / 0.25));
            let flicker = 0.85 + 0.15 * (t * 8.3).sin() * (t * 13.7).cos();
            let warmth = (0.35 + 0.65 * c.night + 0.35 * boost) * flicker;
            foliage::glow(&mut c.shots.dots, fx, fd - 2.0, 14.0 + 7.0 * boost, tone(EMBER[1], dark), 0.72 * warmth);
            for k in 0..3 {
                let h = 2.0 + k as f32 * 1.6 + if still { 0.0 } else { (t * (9.0 + k as f32 * 3.0) + k as f32).sin().abs() * 1.4 };
                c.shots.dots.push(Dot {
                    x: (fx - 1.5 + k as f32 * 0.6).round(),
                    d: (fd - h).round(),
                    size: [2.0, 2.0],
                    colour: Some(tone(EMBER[k.min(2)], dark)),
                    level: (0.85 * warmth).min(1.0),
                    round: false,
                });
            }
            // Rising embers (more when clicked).
            let sparks = if boost > 0.05 { 14 } else { 5 };
            for n in 0..sparks {
                let own = |salt: i32| hash(n, 1360 + salt);
                let life = fraction(own(0) + t * (0.28 + 0.22 * own(1)));
                let ex = fx + (own(2) - 0.5) * 8.0 + (t * 1.7 + own(3) * TAU).sin() * (2.0 + 4.0 * life);
                let ed = fd - 4.0 - life * (24.0 + 28.0 * boost);
                let level = (0.75 * warmth * smooth(life / 0.1) * smooth((1.0 - life) / 0.3)).min(1.0);
                if level > 0.04 {
                    c.shots.dots.push(Dot { x: ex.round(), d: ed.round(), size: [1.5, 1.5], colour: Some(tone(EMBER[2], dark)), level, round: false });
                }
            }
        }

        // Cactus flower blooms when clicked.
        if !still {
            let list = cacti(&c.style.land, c.from, c.to);
            for (i, cactus) in list.iter().enumerate() {
                if let Some(&(_, when)) = c.touched.get(&(CACTUS_BASE + i as u16)) {
                    let ago = t - when;
                    if (0.0..3.6).contains(&ago) {
                        let bloom = smooth(ago / 0.35) * smooth((3.6 - ago) / 0.9);
                        let colour = tone(BLOOM, dark);
                        for (dx, dy) in [(-1.5f32, -1.0f32), (1.0, -2.0), (0.0, 0.0)] {
                            c.shots.dots.push(Dot { x: (cactus.x + dx).round(), d: (cactus.root - cactus.tall + dy).round(), size: [2.0, 2.0], colour: Some(colour), level: 0.92 * bloom, round: false });
                        }
                    }
                }
            }
        }

        // Low drifting desert wind-sand ribbons across the dunes.
        let count = if full { 42 } else { 18 };
        for n in 0..count {
            let own = |salt: i32| hash(n, 1370 + salt);
            let span = if full { 1800.0 } else { 440.0 };
            let speed = 18.0 + 22.0 * own(0);
            let x = (own(1) * span + t * speed).rem_euclid(span) - span / 2.0;
            if x < c.from || x > c.to { continue; }
            let crest = dune_top(&c.style.land, NEAR, x).unwrap_or(-14.0);
            let d = crest - 2.0 - 18.0 * own(2) + (t * 0.9 + own(3) * TAU).sin() * 2.5;
            let gust = if still { 0.0 } else { c.wind.bend(x, t).abs() * 0.08 };
            let level = ((0.18 + 0.20 * own(4) + gust) * c.style.quiet(x, d)).min(0.48);
            c.shots.dots.push(Dot { x: x.round(), d: d.round(), size: [(2.0 + 3.0 * own(5)).round(), 1.0], colour: None, level, round: false });
        }

        // Clear desert night shooting star every ~22 seconds.
        if c.night > 0.2 && !still {
            let cycle = 22.0;
            let turn = (t / cycle).floor() as i32;
            let ago = t - turn as f32 * cycle - 4.0;
            if (0.0..1.1).contains(&ago) {
                let u = ago / 1.1;
                let start_x = (hash(turn, 1381) - 0.5) * if full { 900.0 } else { 220.0 };
                let start_d = c.top * (0.76 + 0.14 * hash(turn, 1382));
                let dir = if hash(turn, 1383) > 0.5 { 1.0 } else { -1.0 };
                let hx = start_x + dir * 130.0 * u;
                let hd = start_d + 46.0 * u;
                let fade = smooth(u / 0.15) * smooth((1.0 - u) / 0.35) * c.night;
                for k in 0..8 {
                    let tail = k as f32 * 0.045;
                    let x = hx - dir * 130.0 * tail;
                    let d = hd - 46.0 * tail;
                    let level = fade * (1.0 - k as f32 / 8.0) * 0.72 * c.style.quiet(x, d);
                    if level > 0.03 {
                        c.shots.dots.push(Dot { x: x.round(), d: d.round(), size: if k == 0 { [2.0, 2.0] } else { [1.5, 1.0] }, colour: None, level, round: false });
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desert_dunes_and_cacti_render_cleanly() {
        let land = Land::new(true, 650.0);
        assert!(dune_top(&land, 0, 0.0).is_some() && dune_top(&land, 2, 200.0).is_some());
        assert!(!cacti(&land, -700.0, 700.0).is_empty());
        assert_eq!(Desert.touched(&land, camp_at(true).0, -10.0), Some(TENT));
    }
}
