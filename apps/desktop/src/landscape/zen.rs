//! Zen garden: a vermilion torii gate, a glowing stone lantern (tōrō), raked gravel ripples around mossy zen stones,
//! crimson Japanese maples, and a serene snow-capped volcanic peak on the horizon. Clicking the lantern pulses its warm flame;
//! clicking the torii sends a gentle wave of petals drifting through the gate.
use super::{
    engrave::{GROUND, Piece, Sheet, Style, TILE, TUFT, gone, order, sign},
    foliage::{self, Drift, Tone, tone},
    theme::{Cast, Dot, Put, Theme, Touched},
    world::{Kind, Land, NEAR, Tree, Tuft, cloud, hash, noise, smooth},
};
use gpui::RenderImage;
use std::{f32::consts::TAU, sync::Arc};

pub struct Zen;

/// Restrained traditional palette: vermilion torii, warm lantern candle, soft maple & blossom petals.
const VERMILION: [Tone; 2] = [(0xE46A52, 0xC2442D), (0xB84A38, 0x942F1E)];
const MAPLE: [Tone; 3] = [(0xC9564C, 0xA83931), (0xE57A66, 0xC55442), (0xF2B184, 0xCF7F4F)];
const CANDLE: Tone = (0xFFE09A, 0xE6A13C);

/// Where the iconic Fuji-like peak stands.
fn peak_at(full: bool) -> (f32, f32, f32) {
    if full { (260.0, 290.0, 178.0) } else { (32.0, 96.0, 62.0) }
}

/// Far horizon with the serene volcanic cone; middle layer with gentle terraced misty hills.
fn hill_top(land: &Land, layer: usize, x: f32) -> Option<f32> {
    let k = land.k;
    match (land.full, layer) {
        (true, 0) | (false, 1) => {
            let (px, spread, tall) = peak_at(land.full);
            let tall = tall * k;
            let dist = (x - px).abs() / spread;
            // Graceful concave volcanic slope with a subtle natural caldera dip at the crown.
            let cone = if dist < 0.045 {
                1.0 - 0.025 * (1.0 - (dist / 0.045).powi(2))
            } else {
                (-((dist - 0.045) * 2.10).powf(1.32)).exp()
            };
            let base = if land.full { 56.0 * k } else { 20.0 };
            let swell = 0.5 + 0.5 * (x / if land.full { 170.0 } else { 62.0 } + 0.6).sin();
            let hills = (if land.full { 62.0 * k } else { 20.0 }) * (0.35 * swell + 0.65 * noise(x / 135.0, 1401));
            Some(-(base + hills.max(tall * cone)))
        }
        (true, 1) => {
            let open = 0.5 + 0.5 * smooth(x.abs() / 460.0);
            let roll = 0.5 + 0.5 * (x / 120.0 - 0.9).sin();
            let h = 30.0 * k + 66.0 * k * open * (0.35 * roll + 0.65 * noise(x / 150.0, 1402));
            Some(-h)
        }
        _ => None,
    }
}

/// Zen stones resting in the raked gravel garden: `(x, d, radius)`.
const STONES_FULL: [(f32, f32, f32); 4] = [(-82.0, -20.0, 11.0), (-58.0, -14.0, 7.0), (124.0, -24.0, 13.0), (154.0, -16.0, 8.0)];
const STONES_SMALL: [(f32, f32, f32); 2] = [(-4.0, -18.0, 9.0), (26.0, -13.0, 6.5)];
fn stones(full: bool) -> &'static [(f32, f32, f32)] { if full { &STONES_FULL } else { &STONES_SMALL } }

fn garden_top(full: bool) -> f32 { if full { -42.0 } else { -29.0 } }

fn hill_piece(s: &Style, layer: usize, at: i32, hidden: &dyn Fn(f32, f32) -> bool) -> Option<Piece> {
    let from = at * TILE;
    let xs = from..from + TILE;
    let g_top = garden_top(s.land.full);
    let (ink, mist) = match (s.land.full, layer) {
        (true, 0) => (0.22, 82.0 * s.land.k),
        (true, 1) => (0.27, 48.0 * s.land.k),
        (false, 1) => (0.24, 34.0),
        _ => return None,
    };
    let tops: Vec<f32> = (from - 8..from + TILE + 8).map(|x| hill_top(&s.land, layer, x as f32 + 0.5).unwrap_or(0.0)).collect();
    let top_at = |x: i32| tops[(x - (from - 8)) as usize];
    let cut_at = |x: i32| {
        if s.land.full && layer == 0 {
            hill_top(&s.land, 1, x as f32 + 0.5).map_or(g_top, |h| g_top.min(h - 2.0))
        } else {
            g_top
        }
    };
    let top = xs.clone().map(top_at).fold(f32::MAX, f32::min).floor() as i32 - 4;
    let low = g_top.ceil() as i32 + 1;
    if low <= top { return None; }
    let (px, spread, peak_h) = peak_at(s.land.full);
    let snow_line = if s.land.full { 58.0 * s.land.k + peak_h * s.land.k * 0.62 } else { 22.0 + peak_h * 0.58 };
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in xs {
        let fx = x as f32 + 0.5;
        let (line, cut) = (top_at(x), cut_at(x));
        let slope = (top_at(x + 6) - top_at(x - 6)) / 12.0;
        let lit = (slope * 1.4).clamp(-1.0, 1.0) * 0.5 + 0.5;
        let on_peak = (fx - px).abs() < spread * 0.65 && (s.land.full && layer == 0 || !s.land.full && layer == 1);
        for d in line.floor() as i32..low {
            let fd = d as f32 + 0.5;
            if fd < line || fd >= cut || hidden(fx, fd) { continue; }
            let deep = fd - line;
            let cap = on_peak && -line > snow_line && deep < (6.0 + 20.0 * cloud(fx / 10.0, deep / 14.0, 1411)) * ((-line - snow_line) / (32.0 * s.land.k)).clamp(0.0, 1.0);
            let fade = (-(deep / mist).powf(1.35)).exp();
            let alpha = if deep < 1.0 {
                ink * if cap { 1.5 } else { 1.15 }
            } else if cap {
                if order(x, d) > if s.dark { 0.18 + 0.44 * lit } else { 0.28 * (1.0 - lit) } { continue; }
                ink * if s.dark { 1.15 } else { 0.78 }
            } else {
                let rock = cloud((fx + deep * 0.5) / 14.0, deep / 22.0, 1412 + layer as i32);
                if !sign(x, d, ((0.38 * lit + 0.64 * rock - 0.12) * fade).min(0.70)) { continue; }
                ink * (0.25 + 0.72 * fade)
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}

/// Raked karesansui gravel garden in the near layer: parallel raked grooves that swirl into concentric rings around zen stones.
fn raked_garden(s: &Style, at: i32, hidden: &dyn Fn(f32, f32) -> bool) -> Option<Piece> {
    let from = at * TILE;
    let g_top = garden_top(s.land.full) as i32;
    let (top, low) = (g_top - 4, -2);
    let rock_list = stones(s.land.full);
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in from..from + TILE {
        let fx = x as f32 + 0.5;
        let edge = -4.5 + 1.2 * noise(fx / 80.0, 1421);
        for d in top..low {
            let fd = d as f32 + 0.5;
            if fd >= edge || hidden(fx, fd) { continue; }
            let deep = fd - g_top as f32;
            if deep < 0.0 {
                // Low stone garden wall / hedge rim along the far border.
                if -deep < 2.2 { sheet.set((x - from) as usize, (d - top) as usize, 0.28 * s.quiet(fx, fd)); }
                continue;
            }
            // Check distance to nearest zen stone for concentric raked rings.
            let mut ring_hit = false;
            let mut inside_stone = false;
            for &(sx, sd, r) in rock_list {
                let dist = ((fx - sx) / 1.45).hypot(fd - sd);
                if dist < r * 0.72 { inside_stone = true; break; }
                if dist < r * 1.9 {
                    let ring = (dist - r * 0.72).rem_euclid(3.2);
                    if ring < 0.85 { ring_hit = true; }
                }
            }
            if inside_stone { continue; }
            let alpha = if ring_hit {
                if s.dark { 0.34 } else { 0.38 }
            } else {
                // Calm horizontal raked lines with gentle zen wave modulation.
                let wave = 1.4 * (fx / 46.0).sin();
                let groove = (deep + wave).rem_euclid(3.5);
                if groove < 0.85 && noise(fx / 24.0, 1425) > 0.20 {
                    if s.dark { 0.24 } else { 0.28 }
                } else if order(x, d) < 0.09 {
                    0.12
                } else {
                    continue;
                }
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}

/// Raked gravel dissolving downward below the cat line.
fn gravel_floor(s: &Style, at: i32) -> Option<Piece> {
    let (from, top, low) = (at * TILE, -12, s.len.max(24));
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in from..from + TILE {
        let fx = x as f32 + 0.5;
        let edge = -4.5 + 1.2 * noise(fx / 80.0, 1421);
        for d in top..low {
            let fd = d as f32 + 0.5;
            if fd < edge { continue; }
            let fall = gone((fd - edge) / (low as f32 - edge));
            let groove = ((fd - edge) + 1.2 * (fx / 52.0).sin()).rem_euclid(4.0);
            let alpha = if fd < edge + 1.0 {
                0.32
            } else if groove < 0.8 && noise(fx / 26.0, 1426) > 0.26 {
                0.24 * fall
            } else if order(x, d) < 0.14 * fall {
                0.20 * fall
            } else {
                continue;
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}

const TORII: u16 = 0;
const LANTERN: u16 = 1;
const ROCK: u16 = 10;

fn torii_at(full: bool) -> (f32, f32) { if full { (-196.0, -4.0) } else { (-46.0, -4.0) } }
fn lantern_at(full: bool) -> (f32, f32) { if full { (-120.0, -4.0) } else { (12.0, -4.0) } }
fn torii_size(full: bool) -> (i32, i32) { if full { (76, 68) } else { (50, 44) } }

/// Vermilion Torii gate with curved kasagi top beam, nuki crossbeam, and twin pillars.
fn draw_torii(s: &Style, full: bool) -> Arc<RenderImage> {
    let (wide, tall) = torii_size(full);
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    let k = wide as f32 / 76.0;
    let main = tone(VERMILION[0], s.dark);
    let shade = tone(VERMILION[1], s.dark);
    for y in 0..tall {
        for x in 0..wide {
            let u = (x as f32 + 0.5 - wide as f32 / 2.0) / k; // -38..+38
            let v = (tall as f32 - y as f32 - 0.5) / k; // 0..68
            // Curved kasagi (top lintel) that turns gracefully upward at both ends.
            let curve = 0.0055 * u * u;
            let kasagi_cap = u.abs() < 36.5 && (v - (58.0 + curve)).abs() < 2.2;
            let kasagi_red = u.abs() < 34.0 && (v - (55.0 + curve * 0.7)).abs() < 2.3;
            // Nuki (lower crossbeam) with protruding wedge ends.
            let nuki = u.abs() < 28.5 && (42.5..46.5).contains(&v);
            // Center tablet (gakuzuka) between kasagi and nuki.
            let tablet = u.abs() < 3.6 && (46.5..53.5).contains(&v);
            // Twin pillars (hashira) slightly canted inward toward the top.
            let pillar_x = 18.5 - 0.045 * v;
            let pillar = (u.abs() - pillar_x).abs() < 2.7 && (3.5..55.0).contains(&v);
            // Dark stone pedestals (nemaki) at the base of each pillar.
            let base = (u.abs() - 18.8).abs() < 3.6 && (0.0..4.5).contains(&v);

            if base || kasagi_cap {
                sheet.set(x as usize, y as usize, if s.dark { 0.72 } else { 0.86 });
            } else if tablet {
                let border = u.abs() > 2.4 || v < 47.6 || v > 52.4;
                if border { sheet.tint(x as usize, y as usize, shade, 0.90); } else { sheet.set(x as usize, y as usize, 0.58); }
            } else if kasagi_red || nuki || pillar {
                let lit = (pillar && u > 0.0 && (u - pillar_x) > 0.0) || (kasagi_red && v > 55.2) || (nuki && v > 44.5);
                let col = if lit || order(x, y) < 0.58 { main } else { shade };
                sheet.tint(x as usize, y as usize, col, if s.dark { 0.88 } else { 0.92 });
            }
        }
    }
    sheet.image()
}

const LANTERN_SIZE: (i32, i32) = (22, 34);
/// Carved stone lantern (tōrō) with wide pagoda roof and firebox window.
fn draw_lantern(s: &Style) -> Arc<RenderImage> {
    let (wide, tall) = LANTERN_SIZE;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    for y in 0..tall {
        for x in 0..wide {
            let u = x as f32 + 0.5 - wide as f32 / 2.0;
            let v = tall as f32 - y as f32 - 0.5;
            let finial = u.hypot(v - 30.2) < 1.8;
            let roof = (23.0..29.0).contains(&v) && u.abs() < 9.5 * (1.0 - (v - 23.0) / 7.2).powf(0.85) + 0.8;
            let firebox_wall = (16.0..23.0).contains(&v) && u.abs() < 4.8;
            let firebox_open = (17.2..21.8).contains(&v) && u.abs() < 2.6;
            let platform = (13.5..16.0).contains(&v) && u.abs() < 6.4;
            let post = (3.0..13.5).contains(&v) && u.abs() < 2.3;
            let base = (0.0..3.5).contains(&v) && u.abs() < 5.6;
            if firebox_open {
                sheet.set(x as usize, y as usize, if s.dark { 0.08 } else { 0.20 });
                continue;
            }
            if !(finial || roof || firebox_wall || platform || post || base) { continue; }
            let lit = u > 0.3 || (roof && v > 26.0);
            let alpha = if lit { if s.dark { 0.68 } else { 0.82 } } else if order(x, y) < 0.55 { 0.44 } else { 0.24 };
            sheet.set(x as usize, y as usize, alpha);
        }
    }
    sheet.image()
}

/// A weathered zen boulder resting in the gravel.
fn draw_stone(s: &Style, r: f32) -> Arc<RenderImage> {
    let (wide, tall) = ((r * 2.8) as i32 + 4, (r * 1.6) as i32 + 4);
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    let (cx, cy) = (wide as f32 / 2.0, tall as f32 - 2.0);
    let inside = |x: f32, y: f32| {
        let (dx, dy) = ((x - cx) / (r * 1.25), (cy - y) / (r * 1.15));
        if dy < 0.0 { return false; }
        let shape = dx * dx + dy * dy + 0.18 * (noise(x / 5.0, 1440) - 0.5);
        shape < 1.0
    };
    for y in 0..tall {
        for x in 0..wide {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            if !inside(fx, fy) { continue; }
            let edge = !inside(fx, fy - 1.0) || !inside(fx + 1.0, fy) || !inside(fx - 1.0, fy);
            let lit = fx > cx - 1.0 && fy < cy - r * 0.4;
            let alpha = if edge {
                if s.dark { 0.66 } else { 0.82 }
            } else if order(x, y) < if lit { 0.60 } else { 0.32 } {
                0.38
            } else {
                0.18
            };
            sheet.set(x as usize, y as usize, alpha);
        }
    }
    sheet.image()
}

/// Framed maples on the edges, leaving the torii, lantern, and Fuji vista unobstructed.
fn maples(land: &Land, from: f32, to: f32) -> Vec<Tree> {
    let list: &[(f32, f32, Kind, u8)] = if land.full {
        &[
            (-420.0, 66.0, Kind::Round, 0), (-342.0, 51.0, Kind::Round, 1), (-286.0, 60.0, Kind::Round, 2),
            (218.0, 57.0, Kind::Round, 1), (356.0, 72.0, Kind::Round, 0), (432.0, 54.0, Kind::Round, 3),
        ]
    } else {
        &[(-82.0, 42.0, Kind::Round, 0), (54.0, 39.0, Kind::Round, 2)]
    };
    list.iter().filter(|t| t.0 >= from - 30.0 && t.0 <= to + 30.0)
        .map(|&(x, tall, kind, seed)| Tree { x, root: -4.0, tall, kind, seed })
        .collect()
}

impl Theme for Zen {
    fn key(&self) -> &'static str { "zen" }
    fn title(&self) -> &'static str { mark!("Jardín zen") }
    fn view(&self) -> f32 { -18.0 }
    fn fair(&self) -> bool { false }

    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        if layer == GROUND { return gravel_floor(s, at); }
        let (tx, td) = torii_at(s.land.full);
        let (tw, th) = torii_size(s.land.full);
        let (lx, ld) = lantern_at(s.land.full);
        let hidden = move |x: f32, d: f32| {
            ((x - tx).abs() < tw as f32 * 0.34 && (td - th as f32..=td).contains(&d))
                || ((x - lx).abs() < 8.0 && (ld - 32.0..=ld).contains(&d))
        };
        if layer == NEAR { raked_garden(s, at, &hidden) } else { hill_piece(s, layer, at, &hidden) }
    }

    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { maples(land, from, to) }
    fn tree(&self, s: &Style, t: &Tree) -> Arc<RenderImage> { foliage::crown(s, t, &MAPLE) }
    fn tufts(&self, land: &Land, from: f32, to: f32) -> Vec<Tuft> {
        land.tufts(from, to).into_iter().filter(|t| hash(t.x as i32, 1451) < 0.22).collect()
    }
    fn tuft(&self, s: &Style, kind: u8) -> Arc<RenderImage> {
        // Low moss/bamboo shoots along the edge.
        let mut sheet = Sheet::new(TUFT[0] as usize, TUFT[1] as usize, s.ink, s.dark, s.scale);
        for n in 0..3i32 {
            let x = (TUFT[0] / 2.0 + (n - 1) as f32 * 2.5) as usize;
            let h = 4 + ((kind as i32 + n) % 4);
            for up in 0..h { sheet.set(x, (TUFT[1] as i32 - 1 - up) as usize, if up % 2 == 0 { 0.42 } else { 0.24 }); }
        }
        sheet.image()
    }

    fn prop(&self, s: &Style, n: u16) -> Arc<RenderImage> {
        match n {
            TORII => draw_torii(s, s.land.full),
            LANTERN => draw_lantern(s),
            _ => draw_stone(s, (n - ROCK).max(5) as f32),
        }
    }

    fn touched(&self, land: &Land, x: f32, d: f32) -> Option<u16> {
        let (lx, ld) = lantern_at(land.full);
        if (x - lx).abs() < 14.0 && (ld - 36.0..=ld + 4.0).contains(&d) { return Some(LANTERN); }
        let (tx, td) = torii_at(land.full);
        let (tw, th) = torii_size(land.full);
        if (x - tx).abs() < tw as f32 / 2.0 && (td - th as f32..=td + 4.0).contains(&d) { return Some(TORII); }
        None
    }

    fn busy(&self, t: f32, touched: &Touched) -> bool {
        touched.values().any(|&(_, when)| t - when < 4.0)
    }

    fn cast(&self, c: &mut Cast) {
        let (t, still, dark, full) = (if c.still { 3.5 } else { c.t }, c.still, c.style.dark, c.style.land.full);
        // Zen stones in the raked gravel.
        for &(sx, sd, r) in stones(full) {
            if sx + r * 2.0 < c.from || sx - r * 2.0 > c.to { continue; }
            let key = ROCK + r.round() as u16;
            let (w, h) = ((r.round() * 2.8) as f32 + 4.0, (r.round() * 1.6) as f32 + 4.0);
            c.shots.stands.push(Put::whole((c.prop)(key), (sx - w / 2.0).round(), (sd - h + 3.0).round(), w, h));
        }
        // Vermilion Torii gate.
        let (tx, td) = torii_at(full);
        let (tw, th) = torii_size(full);
        if tx + tw as f32 / 2.0 > c.from && tx - tw as f32 / 2.0 < c.to {
            c.shots.stands.push(Put::whole((c.prop)(TORII), (tx - tw as f32 / 2.0).round(), td - th as f32, tw as f32, th as f32));
            if let Some(&(_, when)) = c.touched.get(&TORII) {
                let ago = t - when;
                if !still && (0.0..4.0).contains(&ago) {
                    for n in 0..16 {
                        let own = |salt: i32| hash(n, 1470 + salt);
                        let life = ((ago - 0.3 * own(0)) / 3.4).clamp(0.0, 1.0);
                        if life <= 0.0 || life >= 1.0 { continue; }
                        let x = tx + (own(1) - 0.5) * 32.0 + 42.0 * life + 6.0 * (life * 9.0 + own(2) * TAU).sin();
                        let d = td - th as f32 * 0.72 + (th as f32 * 0.72) * life;
                        let level = 0.88 * smooth(life / 0.12) * smooth((1.0 - life) / 0.25);
                        c.shots.dots.push(Dot { x: x.round(), d: d.round(), size: [2.0, 1.5], colour: Some(tone(MAPLE[(n % 3) as usize], dark)), level, round: false });
                    }
                }
            }
        }
        // Stone lantern with warm glowing wick.
        let (lx, ld) = lantern_at(full);
        let (lw, lh) = (LANTERN_SIZE.0 as f32, LANTERN_SIZE.1 as f32);
        if lx + lw > c.from && lx - lw < c.to {
            c.shots.stands.push(Put::whole((c.prop)(LANTERN), (lx - lw / 2.0).round(), ld - lh, lw, lh));
            let pulse = c.touched.get(&LANTERN).map(|&(_, when)| t - when).filter(|a| !still && (0.0..3.6).contains(a))
                .map_or(0.0, |a| smooth(a / 0.2) * smooth((3.6 - a) / 1.2));
            let warmth = (0.30 + 0.70 * c.night + 0.45 * pulse) * (0.90 + 0.10 * (t * 5.2).sin());
            let fy = ld - 19.5;
            foliage::glow(&mut c.shots.dots, lx, fy, 13.0 + 8.0 * pulse, tone(CANDLE, dark), 0.76 * warmth);
            c.shots.dots.push(Dot { x: (lx - 1.5).round(), d: (fy - 1.5).round(), size: [3.0, 3.0], colour: Some(tone(CANDLE, dark)), level: (0.92 * warmth).min(1.0), round: false });
        }

        // Sparse peaceful drifting maple petals.
        foliage::falling(c, &Drift { count: if full { 36 } else { 18 }, speed: 11.0, sway: 10.0, aside: 95.0, size: 2.5, level: if dark { 0.58 } else { 0.68 } }, &MAPLE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zen_elements_respond_and_frame_cleanly() {
        let land = Land::new(true, 650.0);
        assert!(hill_top(&land, 0, peak_at(true).0).is_some());
        assert_eq!(Zen.touched(&land, lantern_at(true).0, -18.0), Some(LANTERN));
        assert_eq!(Zen.touched(&land, torii_at(true).0, -28.0), Some(TORII));
    }
}
