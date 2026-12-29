//! Misty forest: towering layered conifer timberlines dissolving into dense valley fog, curled forest ferns on the mossy floor,
//! soft shafts of light filtering through tall evergreens, a perched owl blinking quietly in the branches, and luminous forest
//! fireflies & spores. Clicking the owl makes it ruffle and release a soft ring of spores.
use super::{
    engrave::{self, GROUND, Piece, Sheet, Style, TILE, TUFT, gone, order, sign},
    foliage::{self, Tone, tone},
    theme::{Cast, Dot, Put, Theme, Touched},
    world::{Kind, Land, NEAR, Tree, Tuft, cloud, hash, noise, smooth},
};
use gpui::RenderImage;
use std::{f32::consts::TAU, sync::Arc};

pub struct Forest;

/// Subtle misty woodland accents: pale sage fireflies/spores and warm golden owl eyes.
const SPORE: Tone = (0xB8E69A, 0x5D8F4B);
const EYE: Tone = (0xF8D578, 0xD49B2A);

/// Rolling timberline ridges studded with tiny serrated distant conifer spires.
fn timber_top(land: &Land, layer: usize, x: f32) -> Option<f32> {
    let k = land.k;
    let (base, high, span, seed, spire_h) = if !land.full {
        match layer {
            1 => (28.0, 44.0, 140.0, 1501, 7.0),
            2 => (10.0, 22.0, 92.0, 1502, 5.0),
            _ => return None,
        }
    } else {
        match layer {
            0 => (86.0 * k, 102.0 * k, 310.0, 1501, 10.0 * k),
            1 => (44.0 * k, 74.0 * k, 210.0, 1502, 12.0 * k),
            _ => (12.0 * k, 34.0 * k, 145.0, 1503, 7.0 * k),
        }
    };
    let open = 0.56 + 0.44 * smooth(x.abs() / if land.full { 440.0 } else { 150.0 });
    let hill = base + high * open * (0.35 + 0.65 * noise(x / span, seed));
    // Tiny serrated conifer crowns along the ridge silhouette.
    let cell = (x / 5.5).floor() as i32;
    let u = ((x / 5.5).fract() + 1.0).fract();
    let tooth = (1.0 - (u - 0.5).abs() * 2.0).max(0.0);
    let tree_h = spire_h * (0.35 + 0.65 * hash(cell, seed + 10)) * tooth;
    Some(-(hill + tree_h))
}

fn timber_cut(land: &Land, layer: usize, x: f32) -> f32 {
    let edge = -5.0 + 2.0 * noise(x / 54.0, 1510);
    (layer + 1..3).fold(edge, |low, near| timber_top(land, near, x).map_or(low, |t| low.min(t - 1.5)))
}

/// Misty timberline layers: darker crowns at the top, dissolving swiftly into luminous valley fog below.
fn timber_piece(s: &Style, layer: usize, at: i32, hidden: &dyn Fn(f32, f32) -> bool) -> Option<Piece> {
    let from = at * TILE;
    let xs = from..from + TILE;
    let (ink, mist) = match (s.land.full, layer) {
        (false, 1) => (0.23, 28.0),
        (false, 2) => (0.30, 18.0),
        (true, 0) => (0.20, 68.0 * s.land.k),
        (true, 1) => (0.26, 46.0 * s.land.k),
        (true, 2) => (0.32, 28.0 * s.land.k),
        _ => return None,
    };
    let tops: Vec<f32> = (from - 4..from + TILE + 4).map(|x| timber_top(&s.land, layer, x as f32 + 0.5).unwrap_or(0.0)).collect();
    let top_at = |x: i32| tops[(x - (from - 4)) as usize];
    let top = xs.clone().map(top_at).fold(f32::MAX, f32::min).floor() as i32 - 3;
    let low = xs.clone().map(|x| timber_cut(&s.land, layer, x as f32 + 0.5)).fold(f32::MIN, f32::max).ceil() as i32 + 1;
    if low <= top { return None; }
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in xs {
        let fx = x as f32 + 0.5;
        let (line, cut) = (top_at(x), timber_cut(&s.land, layer, fx));
        for d in line.floor() as i32..low {
            let fd = d as f32 + 0.5;
            if fd < line || fd >= cut || hidden(fx, fd) { continue; }
            let deep = fd - line;
            // Thick valley fog softens the lower half of every ridge.
            let fog = (-(deep / mist).powf(1.25)).exp();
            let vertical = 0.55 + 0.45 * cloud(fx / 4.2, deep / 26.0, 1520 + layer as i32);
            let alpha = if deep < 1.2 {
                ink * 1.2
            } else if sign(x, d, ((0.64 * vertical) * fog).min(0.72)) {
                ink * (0.20 + 0.80 * fog)
            } else {
                continue;
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}

/// Mossy forest floor with soft fallen needles and fern shadows fading smoothly downward.
fn forest_floor(s: &Style, at: i32) -> Option<Piece> {
    let (from, top, low) = (at * TILE, -14, s.len.max(24));
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in from..from + TILE {
        let fx = x as f32 + 0.5;
        let edge = -5.0 + 2.0 * noise(fx / 54.0, 1510);
        let moss = 4.0 * (noise(fx / 3.2, 1530) - 0.45).max(0.0);
        for d in top..low {
            let fd = d as f32 + 0.5;
            if fd < edge - moss { continue; }
            let alpha = if fd < edge {
                0.32
            } else {
                let fall = gone((fd - edge) / (low as f32 - edge));
                if order(x, d) > fall * 1.4 { continue; }
                let dapples = cloud(fx / 22.0, fd / 11.0, 1532);
                if !sign(x, d, (0.66 - 0.28 * dapples) * (0.6 + 0.4 * fall)) { continue; }
                0.28 * (0.35 + 0.65 * fall)
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}

/// Towering evergreens clustered densely on both flanks, opening softly in the center clearing.
fn redwoods(land: &Land, from: f32, to: f32) -> Vec<Tree> {
    const APART: f32 = 10.0;
    let mut all: Vec<Tree> = ((from / APART).floor() as i32..=(to / APART).ceil() as i32).filter_map(|n| {
        let x = ((n as f32 + 0.5 + (hash(n, 1541) - 0.5) * 0.7) * APART).round();
        if x < from || x > to { return None; }
        // Keep the central clearing misty and legible in full mode, and frame the thumbnail clearing around x = -104.
        let clearing = if land.full {
            smooth((x.abs() - 145.0) / 170.0)
        } else {
            smooth(((x + 104.0).abs() - 22.0) / 36.0)
        };
        if hash(n, 1542) > 0.14 + 0.86 * clearing { return None; }
        let tall = if land.full {
            (28.0 + 74.0 * clearing * (0.45 + 0.55 * hash(n, 1543))).round()
        } else {
            (21.0 + 42.0 * clearing * (0.50 + 0.50 * hash(n, 1543))).round()
        };
        let pick = hash(n, 1544);
        let kind = if pick < 0.56 { Kind::Fir } else if pick < 0.88 { Kind::Spruce } else { Kind::Young };
        let root = timber_top(land, NEAR, x).unwrap_or(-8.0).max(-16.0).min(-3.0).round();
        Some(Tree { x, root, tall: (tall / 3.0).round() * 3.0, kind, seed: (hash(n, 1545) * 4.0) as u8 })
    }).collect();
    all.sort_by(|a, b| a.root.total_cmp(&b.root));
    all
}

/// Curled forest fern frond tuft.
fn fern(s: &Style, kind: u8) -> Arc<RenderImage> {
    let mut sheet = Sheet::new(TUFT[0] as usize, TUFT[1] as usize, s.ink, s.dark, s.scale);
    let fronds = 3 + (kind % 2) as i32;
    for n in 0..fronds {
        let side = (n as f32 - (fronds - 1) as f32 / 2.0) * 1.4;
        let long = 7.0 + (hash(n, 1550 + kind as i32) * 5.0).floor();
        for up in 0..long as i32 {
            let u = up as f32 / long;
            let cx = TUFT[0] / 2.0 + side * (1.2 + 3.2 * u * u);
            let y = (TUFT[1] as i32 - 1 - up).max(0) as usize;
            let x = cx.clamp(1.0, TUFT[0] - 2.0) as usize;
            sheet.set(x, y, 0.44 - 0.12 * u);
            // Tiny leaflets along the frond stem.
            if up > 1 && up % 2 == 0 {
                let w = ((1.0 - u * 0.65) * 2.0).round() as usize;
                if x >= w { sheet.set(x - w, y, 0.28); }
                if x + w < TUFT[0] as usize { sheet.set(x + w, y, 0.28); }
            }
        }
    }
    sheet.image()
}

const OWL: u16 = 0;
const SHAFT: u16 = 4;
const OWL_SIZE: (i32, i32) = (22, 54);
fn owl_at(full: bool) -> (f32, f32) { if full { (-232.0, -4.0) } else { (-66.0, -4.0) } }

/// Perched owl sitting on a weathered dead pine snag rooted in the forest floor.
fn draw_owl(s: &Style, awake: bool) -> Arc<RenderImage> {
    let (wide, tall) = OWL_SIZE;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    // Snag trunk from the forest floor up to the perch branch.
    for y in 20..tall {
        let u = (y - 20) as f32 / (tall - 20) as f32;
        let lean = 1.6 * (u * 2.1).sin();
        let cx = 11.0 + lean;
        let half = 1.3 + 1.4 * u;
        for x in 0..wide {
            let dx = x as f32 + 0.5 - cx;
            if dx.abs() < half {
                sheet.set(x as usize, y as usize, if dx > 0.0 { 0.54 } else { 0.34 });
            }
        }
    }
    // Side perch branch at y = 20..22.
    for x in 4..18 { sheet.set(x as usize, 20, 0.58); sheet.set(x as usize, 21, 0.38); }
    for y in 4..20 {
        for x in 3..wide - 3 {
            let dx = x as f32 + 0.5 - 11.0;
            let dy = (20 - y) as f32;
            let body = (dx / if awake { 5.8 } else { 4.5 }).hypot((dy - 5.5) / 6.0) < 1.0;
            let head = (dx / 3.9).hypot((dy - 11.4) / 3.2) < 1.0;
            let ear = dy > 13.0 && dy < 15.6 && (dx.abs() - 2.6).abs() < 1.0;
            if !(body || head || ear) { continue; }
            let alpha = if dx > 0.4 || order(x, y) < 0.58 { if s.dark { 0.72 } else { 0.86 } } else { 0.42 };
            sheet.set(x as usize, y as usize, alpha);
        }
    }
    // Golden eyes.
    let eye = tone(EYE, s.dark);
    for ex in [8usize, 13] { sheet.tint(ex, 8, eye, 0.95); }
    sheet.image()
}

const SHAFT_SIZE: (i32, i32) = (72, 168);
/// Continuous stippled diagonal shaft of misty light, using Bayer dithering so it has zero blocky steps.
fn draw_shaft(s: &Style) -> Arc<RenderImage> {
    let (wide, tall) = SHAFT_SIZE;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    for y in 0..tall {
        let v = y as f32 / tall as f32;
        let mid = 16.0 + v * 36.0;
        let half = 7.0 + v * 13.0;
        let vert = smooth(v / 0.28) * smooth((1.0 - v) / 0.30);
        for x in 0..wide {
            let dist = ((x as f32 + 0.5 - mid) / half).abs();
            if dist >= 1.0 { continue; }
            let core = (1.0 - dist * dist).powf(1.5) * vert;
            if order(x, y) < core * 0.24 {
                sheet.set(x as usize, y as usize, if s.dark { 0.085 } else { 0.075 });
            }
        }
    }
    sheet.image()
}

impl Theme for Forest {
    fn key(&self) -> &'static str { "forest" }
    fn title(&self) -> &'static str { mark!("Bosque con niebla") }
    fn view(&self) -> f32 { -104.0 }
    fn fair(&self) -> bool { false }

    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        if layer == GROUND { return forest_floor(s, at); }
        let (from, to) = ((at * TILE) as f32 - 30.0, ((at + 1) * TILE) as f32 + 30.0);
        let trees = redwoods(&s.land, from, to);
        timber_piece(s, layer, at, &|x, d| trees.iter().any(|t| t.hides(x, d)))
    }

    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { redwoods(land, from, to) }
    fn tree(&self, s: &Style, t: &Tree) -> Arc<RenderImage> { engrave::tree(s, t.kind, t.seed, t.tall) }
    fn tufts(&self, land: &Land, from: f32, to: f32) -> Vec<Tuft> { land.tufts(from, to) }
    fn tuft(&self, s: &Style, kind: u8) -> Arc<RenderImage> { fern(s, kind) }

    fn prop(&self, s: &Style, n: u16) -> Arc<RenderImage> {
        match n {
            OWL => draw_owl(s, false),
            1 => draw_owl(s, true),
            SHAFT => draw_shaft(s),
            _ => engrave::mist(s, 1560 + n as i32 * 13),
        }
    }

    fn touched(&self, land: &Land, x: f32, d: f32) -> Option<u16> {
        let (ox, od) = owl_at(land.full);
        if (x - ox).abs() < 16.0 && (od - OWL_SIZE.1 as f32..=od + 4.0).contains(&d) { return Some(OWL); }
        None
    }

    fn busy(&self, t: f32, touched: &Touched) -> bool {
        touched.values().any(|&(_, when)| t - when < 3.0)
    }

    fn cast(&self, c: &mut Cast) {
        let (t, still, dark, full) = (if c.still { 4.0 } else { c.t }, c.still, c.style.dark, c.style.land.full);
        // Extra layered low mist banks creeping through the trunks.
        let [mw, mh] = engrave::MIST;
        for (bank, high, speed) in [(2u16, if full { -52.0 } else { -28.0 }, 2.1), (3, if full { -24.0 } else { -12.0 }, -1.4)] {
            let mut x = (t * speed + 240.0 * bank as f32).rem_euclid(mw) - mw;
            while x > c.from { x -= mw; }
            while x < c.to {
                if x + mw > c.from { c.shots.air.push(Put::whole((c.prop)(bank), x.round(), high, mw, mh)); }
                x += mw;
            }
        }

        // Soft continuous stippled diagonal light shafts filtering through the flank pines.
        let shafts: &[(f32, f32)] = if full { &[(-380.0, -172.0), (-216.0, -162.0), (240.0, -168.0), (390.0, -176.0)] } else { &[(-136.0, -92.0)] };
        let (sw, sh) = (SHAFT_SIZE.0 as f32, SHAFT_SIZE.1 as f32);
        for &(bx, bd) in shafts {
            if bx + sw > c.from && bx < c.to {
                let tall = if full { sh } else { sh * 0.55 };
                c.shots.air.push(Put::whole((c.prop)(SHAFT), bx.round(), bd.round(), if full { sw } else { sw * 0.65 }, tall));
            }
        }

        // Perched owl on its weathered pine snag.
        let (ox, od) = owl_at(full);
        let (ow, oh) = (OWL_SIZE.0 as f32, OWL_SIZE.1 as f32);
        if ox + ow > c.from && ox - ow < c.to {
            let ago = c.touched.get(&OWL).map(|&(_, when)| t - when).filter(|a| !still && (0.0..3.0).contains(a));
            let sprite = if ago.is_some_and(|a| (a * 5.0).fract() < 0.5) { 1 } else { OWL };
            c.shots.stands.push(Put::whole((c.prop)(sprite), (ox - ow / 2.0).round(), od - oh, ow, oh));
            if let Some(a) = ago {
                // Soft burst of glowing forest spores around the hooting owl.
                let colour = tone(SPORE, dark);
                for n in 0..12 {
                    let ang = n as f32 / 12.0 * TAU + a * 0.7;
                    let r = 8.0 + 26.0 * (a / 3.0);
                    let level = 0.78 * smooth(a / 0.2) * smooth((3.0 - a) / 0.9);
                    c.shots.dots.push(Dot { x: (ox + ang.cos() * r).round(), d: (od - oh + 14.0 + ang.sin() * r * 0.7).round(), size: [2.0, 2.0], colour: Some(colour), level, round: true });
                }
            }
        }

        // Floating forest fireflies by night and sunlit mist spores by day.
        let count = if full { 24 } else { 9 };
        let colour = tone(SPORE, dark);
        for n in 0..count {
            let own = |salt: i32| hash(n, 1580 + salt);
            let span = if full { 1400.0 } else { 320.0 };
            let home = (own(0) - 0.5) * span + if full { 0.0 } else { -104.0 };
            let x = home + 20.0 * (t * (0.20 + 0.15 * own(1)) + own(2) * TAU).sin();
            if x < c.from || x > c.to { continue; }
            let d = -10.0 - (if full { 72.0 } else { 42.0 }) * own(3) - 8.0 * (t * 0.36 + own(4) * TAU).sin();
            let pulse = if still { 0.7 } else { (t * (0.55 + 0.45 * own(5)) + own(6) * TAU).sin().max(0.0).powi(2) };
            let level = pulse * (0.35 + 0.50 * c.night) * c.style.quiet(x, d);
            if level > 0.03 {
                foliage::glow(&mut c.shots.dots, x, d, 4.5, colour, level * 0.55);
                c.shots.dots.push(Dot { x: x.round(), d: d.round(), size: [2.0, 2.0], colour: Some(colour), level: level.min(0.92), round: true });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn misty_forest_timberlines_and_owl_work() {
        let land = Land::new(true, 650.0);
        assert!(timber_top(&land, 0, 0.0).is_some() && timber_top(&land, 2, -200.0).is_some());
        assert!(!redwoods(&land, -700.0, 700.0).is_empty());
        assert_eq!(Forest.touched(&land, owl_at(true).0, owl_at(true).1 - 10.0), Some(OWL));
    }
}
