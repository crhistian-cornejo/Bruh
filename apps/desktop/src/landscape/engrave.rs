//! The land set in signs of three by five dots that only give the texture: every outline is cut dot by dot, so a ridge is a line and
//! a pine has branches. What is lit or near is dense, what is far fades into the mist. Each range is printed apart, in pieces of a
//! fixed width of the world, and each tree, tuft and thing of the sky is a small picture of its own: moving is only placing them.
use super::{theme::Landscape, world::{FAR, Kind, Land, NEAR, Tree, cloud, fraction, hash, noise, smooth}};
use gpui::RenderImage;
use std::sync::Arc;

/// From nothing to full, each row of three dots as bits.
const SIGNS: [[u8; 5]; 10] = [
    // No bars: rows of them would read as stripes.
    [0, 0, 0, 0, 0], [0, 0, 0b010, 0, 0], [0, 0b100, 0, 0b001, 0], [0b001, 0, 0b100, 0, 0b010], [0, 0b101, 0, 0b010, 0b100],
    [0b010, 0b101, 0, 0b101, 0b010], [0b101, 0b010, 0b101, 0b010, 0b101], [0b101, 0b111, 0b010, 0b111, 0b101], [0b111, 0b101, 0b111, 0b101, 0b111], [0b111, 0b111, 0b111, 0b111, 0b111],
];
/// The width of a piece of the world, in points.
pub const TILE: i32 = 256;
/// The three ranges and, over them, the meadow.
pub const LAYERS: usize = 4;
pub const GROUND: usize = 3;

/// All that decides a drawing. The width of the window is not part of it.
#[derive(Clone, PartialEq, Debug)]
pub struct Style {
    pub land: Land, pub dark: bool, pub ink: [u8; 3], pub scale: usize,
    /// Whose land it is: another theme is printed anew.
    pub theme: Landscape,
    /// The greeting and its pills, as half a width, their top as `d` and their height: the land is quieter behind them.
    pub words: [i32; 3],
    /// How far below the line of the cat the meadow takes to be gone.
    pub len: i32,
}
impl Style {
    /// How much of a point may be seen: less behind the words.
    pub fn quiet(&self, x: f32, d: f32) -> f32 {
        let [half, top, tall] = self.words.map(|v| v as f32);
        if half <= 0.0 { return 1.0; }
        let far = (x.abs() - half).max(0.0).hypot((top - d).max(d - top - tall).max(0.0));
        0.15 + 0.85 * smooth(far / 76.0)
    }
}

/// A picture in the ink, with soft dots.
pub struct Sheet { wide: usize, tall: usize, dot: usize, ink: [u8; 3], under: u8, weight: f32, bytes: Vec<u8> }
impl Sheet {
    /// Sizes in points; `scale` is how many pixels a point has.
    pub fn new(wide: usize, tall: usize, ink: [u8; 3], dark: bool, scale: usize) -> Sheet {
        // Black reads heavier on white than white on black.
        let under = if dark { 28 } else { 244 };
        Sheet { wide, tall, dot: scale, ink, under, weight: if dark { 1.0 } else { 0.86 }, bytes: vec![0; wide * tall * scale * scale * 4] }
    }
    pub fn set(&mut self, x: usize, y: usize, alpha: f32) {
        let alpha = (alpha * self.weight * 255.0) as u8;
        if alpha >= 3 { self.put(x, y, self.ink, alpha); }
    }
    /// The tone that `set(level)` would show over the window, but hiding what is behind: for who stands in front of the land.
    pub fn solid(&mut self, x: usize, y: usize, level: f32) {
        let level = level * self.weight;
        let mixed = self.ink.map(|ink| (self.under as f32 + (ink as f32 - self.under as f32) * level) as u8);
        self.put(x, y, mixed, 242);
    }
    /// A dot of a colour of its own among the ink: a leaf, a petal, a scarf.
    pub fn tint(&mut self, x: usize, y: usize, colour: u32, alpha: f32) {
        let alpha = (alpha.min(1.0) * 255.0) as u8;
        if alpha >= 3 { self.put(x, y, [(colour >> 16) as u8, (colour >> 8) as u8, colour as u8], alpha); }
    }
    fn put(&mut self, x: usize, y: usize, rgb: [u8; 3], alpha: u8) {
        if x >= self.wide || y >= self.tall { return; }
        let (d, wide) = (self.dot, self.wide * self.dot);
        // The pictures of GPUI are blue first.
        for py in y * d..(y + 1) * d { for px in x * d..(x + 1) * d { let i = (py * wide + px) * 4; self.bytes[i..i + 4].copy_from_slice(&[rgb[2], rgb[1], rgb[0], alpha]); } }
    }
    pub fn image(self) -> Arc<RenderImage> {
        let (w, h) = ((self.wide * self.dot) as u32, (self.tall * self.dot) as u32);
        let picture = image::RgbaImage::from_raw(w, h, self.bytes).unwrap_or_else(|| image::RgbaImage::new(1, 1));
        Arc::new(RenderImage::new(vec![image::Frame::new(picture)]))
    }
}

/// The dots in order, as a threshold from 0 to 1: thinning by it leaves no clumps.
pub(super) fn order(x: i32, y: i32) -> f32 { crate::scenery::dither::bayer(x.rem_euclid(8) as usize, y.rem_euclid(8) as usize) }

/// The sign of its place says whether a dot of this density shows. The grid belongs to the world, so it never crawls.
pub(super) fn sign(x: i32, d: i32, dense: f32) -> bool {
    let (row, sub) = (d.div_euclid(6), d.rem_euclid(6) as usize);
    // Every other row begins half a sign later, and the grid is not seen.
    let across = x + 2 * row.rem_euclid(2);
    let (cell, at) = (across.rem_euclid(4), across.div_euclid(4));
    if cell == 3 || sub == 5 { return false; }
    let level = ((dense + (hash(at, row) - 0.5) * 0.12).clamp(0.0, 1.0) * (SIGNS.len() - 1) as f32).round() as usize;
    SIGNS[level][sub] & (0b100 >> cell) != 0
}

/// What the ranges need to know of a piece of the world, asked once for each column.
pub(super) struct Columns { pub from: i32, pub full: bool, pub edge: Vec<(f32, f32)>, tops: [Vec<f32>; 3] }
impl Columns {
    pub const MORE: i32 = 12;
    pub fn new(land: &Land, from: i32) -> Columns {
        let xs = || (from - Self::MORE..from + TILE + Self::MORE).map(|x| x as f32 + 0.5);
        Columns { from: from - Self::MORE, full: land.full, edge: xs().map(Land::edge).collect(), tops: [0, 1, 2].map(|n| xs().map(|x| land.top(n, x).unwrap_or(f32::MAX)).collect()) }
    }
    pub fn top(&self, n: usize, x: i32) -> f32 { self.tops[n][(x - self.from) as usize] }
    /// Where range `n` stops at `x`: at the meadow, or a little before a nearer range, which leaves a thin air around it.
    pub fn cut(&self, n: usize, x: i32) -> f32 {
        let (edge, blade) = self.edge[(x - self.from) as usize];
        (n + 1..3).fold(edge - blade, |low, near| low.min(self.top(near, x) - 2.0))
    }
}

/// One piece of one layer and where it goes, as `d` of its first row. `None` where there is nothing.
pub struct Piece { pub image: Arc<RenderImage>, pub d: i32, pub tall: i32 }
pub fn piece(s: &Style, layer: usize, at: i32) -> Option<Piece> {
    if layer == GROUND { let from = at * TILE; return meadow(s, &Columns::new(&s.land, from), from); }
    let trees = s.land.trees((at * TILE) as f32 - 30.0, ((at + 1) * TILE) as f32 + 30.0);
    range(s, layer, at, &Columns::cut, &|x, d| trees.iter().any(|t| t.hides(x, d)))
}
/// One piece of a range. Another land says where it stops at a column (`cut`) and what of its own stands in front (`hidden`).
pub(super) fn range(s: &Style, layer: usize, at: i32, cut_at: &dyn Fn(&Columns, usize, i32) -> f32, hidden: &dyn Fn(f32, f32) -> bool) -> Option<Piece> {
    let from = at * TILE;
    let cols = Columns::new(&s.land, from);
    let xs = from..from + TILE;
    let ridge = s.land.ridge(layer)?;
    let low = xs.clone().map(|x| cut_at(&cols, layer, x)).fold(f32::MIN, f32::max).ceil() as i32 + 1;
    let top = xs.clone().map(|x| cols.top(layer, x)).fold(f32::MAX, f32::min).floor() as i32 - 12;
    if low <= top { return None; }
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    // Snow only on the summits of the farthest range.
    let snow = (s.land.full && layer == FAR).then(|| 100.0 * s.land.k + 180.0 * s.land.k * 0.56);
    for x in xs.clone() {
        let fx = x as f32 + 0.5;
        let (line, cut) = (cols.top(layer, x), cut_at(&cols, layer, x));
        // The moon is at the right: what falls to that side is lit.
        let slope = (cols.top(layer, x + 7) - cols.top(layer, x - 7)) / 14.0;
        let lit = (slope * 1.5).clamp(-1.0, 1.0) * 0.5 + 0.5;
        let dir = if slope > 0.0 { 1.0 } else { -1.0 };
        for d in line.floor() as i32..low {
            let fd = d as f32 + 0.5;
            if fd < line || fd >= cut { continue; }
            if hidden(fx, fd) { continue; }
            let deep = fd - line;
            let cap = snow.and_then(|level| {
                let high = ((-line - level) / (46.0 * s.land.k)).clamp(0.0, 1.0);
                (high > 0.0 && deep < (5.0 + 30.0 * cloud(fx / 9.0, deep / 16.0, 71)) * high).then_some(())
            });
            let alpha = if deep < 1.0 {
                // The outline, in one stroke.
                ridge.ink * if cap.is_some() { 1.5 } else { 1.15 }
            } else if cap.is_some() {
                // Snow is an even grain, not signs: by night more of it where the moon falls, by day the paper is left bare there.
                if order(x, d) > if s.dark { 0.14 + 0.44 * lit } else { 0.30 * (1.0 - lit) } { continue; }
                ridge.ink * if s.dark { 1.1 } else { 0.8 }
            } else {
                // Gullies run down the face, away from its summit.
                let rib = cloud((fx - dir * deep * 0.75) / 6.5, deep / 40.0, ridge.seed + 9);
                let rock = cloud((fx + deep * 0.7) / 13.0, deep / 21.0, ridge.seed) * 0.5 + rib * 0.5;
                let mist = (-(deep / ridge.mist).powf(1.35)).exp();
                // Never the full block: a patch of them reads as print.
                if !sign(x, d, ((0.46 * lit + 0.74 * rock - 0.12) * mist).min(0.74)) { continue; }
                ridge.ink * (0.25 + 0.75 * mist)
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    // Woods so far that they are only small teeth along the middle range.
    if layer == 1 && s.land.full {
        const APART: i32 = 5;
        for n in (from - 8).div_euclid(APART)..(from + TILE + 8).div_euclid(APART) {
            let mid = n * APART + (hash(n, 111) * 3.0) as i32;
            let wood = noise(mid as f32 / 130.0, 112);
            if wood < 0.52 || hash(n, 113) > (wood - 0.4) * 2.2 || mid < cols.from || mid >= cols.from + TILE + 2 * Columns::MORE { continue; }
            let tall = 5.0 + (hash(n, 114) * 6.0).floor();
            let root = cols.top(layer, mid) + 5.0 + (hash(n, 115) * 7.0).floor();
            for d in (root - tall) as i32..root as i32 {
                let t = (d as f32 + 0.5 - (root - tall)) / tall;
                let half = 0.4 + tall * 0.27 * t;
                for x in mid - 3..=mid + 3 {
                    if !xs.contains(&x) || (x - mid).abs() as f32 > half || d as f32 + 0.5 >= cut_at(&cols, layer, x) || d < top { continue; }
                    let fx = x as f32 + 0.5;
                    sheet.set((x - from) as usize, (d - top) as usize, ridge.ink * if x > mid { 0.95 } else { 0.7 } * s.quiet(fx, d as f32));
                }
            }
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}

/// The meadow: blades over its edge and, down to the foot of the window, signs that get fewer and fainter until there are none.
fn meadow(s: &Style, cols: &Columns, from: i32) -> Option<Piece> {
    let (top, low) = (-16, s.len.max(24));
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in from..from + TILE {
        let fx = x as f32 + 0.5;
        let (edge, blade) = cols.edge[(x - cols.from) as usize];
        for d in top..low {
            let fd = d as f32 + 0.5;
            if fd < edge - blade { continue; }
            let alpha = if fd < edge { 0.30 } else {
                let fall = gone((fd - edge) / (low as f32 - edge));
                // Fewer dots on the way down, not only fainter ones.
                if order(x, d) > fall * 1.5 { continue; }
                let deep = ((fd - edge) / 46.0).clamp(0.0, 1.0);
                // Long soft banks of light and shade, as on a field.
                let bank = cloud(fx / 34.0, fd / 10.0, 5) * 0.34 + cloud(fx / 120.0, fd / 22.0, 6) * 0.22;
                if !sign(x, d, (0.72 - bank - 0.2 * deep) * (0.7 + 0.3 * fall)) { continue; }
                // Mostly by their number: paler as well, and they would be gone long before the foot of the window.
                0.29 * (1.0 - 0.35 * deep) * (0.4 + 0.6 * fall)
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}
/// From all to nothing with no step at either end; `t` goes from 0 to 1.
pub fn gone(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); (1.0 - t).powf(1.7) * (1.0 - 0.25 * smooth(t * 2.0)) }

/// The most a tree may lean, in points at its tip.
pub const BEND: i32 = 8;
/// A tree at rest, centred on its trunk. Wind does not draw it again: its rows are slid (`lean`).
pub fn tree(s: &Style, kind: Kind, seed: u8, tall: f32) -> Arc<RenderImage> {
    let half = tree_half(kind, tall);
    let (wide, high) = ((half * 2) as usize, tall as usize);
    let mut sheet = Sheet::new(wide, high, s.ink, s.dark, s.scale);
    for y in 0..high {
        let t = (y as f32 + 0.5) / tall;
        for x in 0..wide {
            let dx = x as f32 + 0.5 - half as f32;
            let Some(deep) = Tree::inside(kind, seed, tall, dx, t) else { continue };
            // Lit from the side of the moon, a weave inside: as the cat.
            let lit = dx > 0.3;
            let weave = order(x as i32, y as i32);
            let alpha = match kind {
                Kind::Bare => 0.34,
                _ if deep < 1.0 && lit => 0.44,
                _ if deep < 1.0 => 0.30,
                Kind::Round => if weave < if lit { 0.7 } else { 0.42 } { 0.30 } else { 0.12 },
                _ => if weave < if lit { 0.62 } else { 0.36 } { 0.31 } else { 0.14 },
            };
            sheet.set(x, y, alpha);
        }
    }
    sheet.image()
}
pub fn tree_half(kind: Kind, tall: f32) -> i32 { Tree::spread(kind, tall).ceil() as i32 + 1 }
/// A plant `high` rows tall leaning `bend` points at its tip: the runs of rows that slide together, as first row, how many and
/// by how much. The foot stays; the tip goes farthest.
pub fn lean(high: i32, bend: i32) -> impl Iterator<Item = (i32, i32, i32)> {
    let slide = move |row: i32| (bend as f32 * (1.0 - (row as f32 + 0.5) / high as f32).powi(2)).round() as i32;
    let mut from = 0;
    std::iter::from_fn(move || {
        if from >= high { return None; }
        let (first, by) = (from, slide(from));
        while from < high && slide(from) == by { from += 1; }
        Some((first, from - first, by))
    })
}

/// A tuft of grass at rest; it leans as the trees do.
pub const TUFT: [f32; 2] = [18.0, 14.0];
pub fn tuft(s: &Style, kind: u8) -> Arc<RenderImage> {
    let mut sheet = Sheet::new(TUFT[0] as usize, TUFT[1] as usize, s.ink, s.dark, s.scale);
    let blades = 3 + kind as i32 % 3;
    for n in 0..blades {
        let spread = n as f32 - (blades - 1) as f32 / 2.0;
        let long = 5.0 + (hash(n, 120 + kind as i32) * 8.0).floor();
        for up in 0..long as i32 {
            let u = up as f32 / long;
            let x = TUFT[0] / 2.0 + spread * 1.5 + spread * 2.4 * u * u;
            sheet.set(x.floor().max(0.0) as usize, (TUFT[1] as i32 - 1 - up) as usize, 0.40 - 0.14 * u);
        }
    }
    sheet.image()
}

/// The bank of mist that lies between two ranges; its two ends meet, so it can be laid one after another.
pub const MIST: [f32; 2] = [768.0, 56.0];
pub fn mist(s: &Style, seed: i32) -> Arc<RenderImage> {
    let (wide, tall) = (MIST[0] as i32, MIST[1] as i32);
    // Noise that comes round: its knots are counted round the bank.
    let ring = |x: f32, knots: i32, seed: i32| { let at = x / wide as f32 * knots as f32; let (i, f) = (at.floor() as i32, smooth(fraction(at))); hash(i.rem_euclid(knots), seed) * (1.0 - f) + hash((i + 1).rem_euclid(knots), seed) * f };
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    for x in 0..wide {
        let fx = x as f32;
        // It rises and sinks, and swells and thins, as it goes.
        let middle = tall as f32 * 0.5 + (ring(fx, 5, seed) - 0.5) * 22.0 + (ring(fx, 17, seed + 3) - 0.5) * 8.0;
        let thick = 4.0 + 15.0 * smooth((ring(fx, 9, seed + 1) - 0.25) / 0.6);
        let strong = smooth((ring(fx, 4, seed + 2) * 0.7 + ring(fx, 13, seed + 4) * 0.5 - 0.3) / 0.5);
        for y in 0..tall {
            let from = (y as f32 + 0.5 - middle) / thick;
            let body = (-from * from * 1.6).exp() * strong * smooth((y.min(tall - 1 - y)) as f32 / 8.0);
            if order(x, y) > body * 0.46 { continue; }
            sheet.set(x as usize, y as usize, if s.dark { 0.085 } else { 0.075 });
        }
    }
    sheet.image()
}

/// A slow cloud, flat below and round above.
pub const CLOUD: [f32; 2] = [200.0, 50.0];
pub fn sky_cloud(s: &Style, seed: i32) -> Arc<RenderImage> {
    let mut sheet = Sheet::new(CLOUD[0] as usize, CLOUD[1] as usize, s.ink, s.dark, s.scale);
    // Heaps that overlap on one floor, the tallest near the middle: one body, not a row of domes.
    let heaps = 4 + (hash(seed, 1) * 3.0) as i32;
    let step = 20.0 + hash(seed, 2) * 6.0;
    let balls: Vec<[f32; 3]> = (0..heaps).map(|n| {
        let from = n as f32 - (heaps - 1) as f32 / 2.0;
        let x = CLOUD[0] / 2.0 + from * step + (hash(n, seed) - 0.5) * 8.0;
        let r = 11.0 + 13.0 * (1.0 - (from / heaps as f32 * 1.8).powi(2)).max(0.0) * (0.6 + 0.4 * hash(n, seed + 1));
        [x, 42.0 - r * 0.45, r]
    }).collect();
    let floor = 42.0;
    // How deep a point is inside, in points.
    let inside = |x: f32, y: f32| balls.iter().map(|b| b[2] - (x - b[0]).hypot(y - b[1])).fold(-99.0, f32::max).min(floor - y) + (cloud(x / 7.0, y / 5.0, seed + 2) - 0.5) * 2.0;
    for y in 0..CLOUD[1] as i32 {
        for x in 0..CLOUD[0] as i32 {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let ends = smooth(fx.min(CLOUD[0] - fx) / 40.0);
            let deep = inside(fx, fy);
            // As in an engraving: a line along its top, a little grain under it, and two broken strokes for its floor.
            let alpha = if deep > 0.0 && deep < 1.0 && fy < floor - 5.0 {
                0.19 * smooth((floor - 5.0 - fy) / 9.0)
            } else if deep >= 1.0 && order(x, y) < 0.26 * smooth((floor - fy) / 18.0) * (1.0 - smooth((deep - 2.0) / 12.0) * 0.6) {
                0.13
            } else if y == floor as i32 - 4 && inside(fx, floor - 6.0) > 0.0 && noise(fx / 11.0, seed + y) > 0.3 {
                0.12
            } else { continue };
            sheet.set(x as usize, y as usize, alpha * ends);
        }
    }
    sheet.image()
}

/// The moon by night and the sun by day, each with its halo, in a square.
pub const ORB: f32 = 112.0;
pub fn orb(s: &Style, night: bool) -> Arc<RenderImage> {
    let n = ORB as i32;
    let mut sheet = Sheet::new(n as usize, n as usize, s.ink, s.dark, s.scale);
    let round = 21.0;
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - ORB / 2.0, y as f32 + 0.5 - ORB / 2.0);
            let far = dx.hypot(dy);
            let glow = (1.0 - (far - round) / (ORB / 2.0 - round)).clamp(0.0, 1.0);
            let alpha = if night {
                if far < round {
                    let night = (((dx + 13.0).hypot(dy - 4.0) - 15.0) / 15.0).clamp(0.0, 1.0);
                    let sea = (cloud((dx + 40.0) / 9.0, (dy + 40.0) / 9.0, 17) - 0.45).max(0.0) * 1.3;
                    if far > round - 1.0 && night > 0.5 { 0.5 } else if night - sea + 0.08 > order(x, y) { 0.40 } else { 0.08 }
                } else if far < round + 1.5 { 0.0 } else if order(x, y) < glow * glow * 0.55 { 0.05 + 0.08 * glow } else { 0.0 }
            } else {
                let turn = dy.atan2(dx) / std::f32::consts::TAU * 16.0;
                let ray = fraction(turn + 0.5) - 0.5;
                let long = if (turn.round() as i32).rem_euclid(2) == 0 { 36.0 } else { 31.0 };
                if far < round - 1.2 { if order(x, y) < 0.10 + 0.22 * smooth(far / round) { 0.16 } else { 0.025 } }
                else if far < round { 0.42 }
                else if (25.0..long).contains(&far) && ray.abs() * far * std::f32::consts::TAU / 16.0 < 0.8 { 0.30 * (1.0 - (far - 25.0) / 16.0) }
                else if order(x, y) < glow * glow * glow * 0.4 { 0.09 * glow } else { 0.0 }
            };
            sheet.set(x as usize, y as usize, alpha);
        }
    }
    sheet.image()
}

/// Small drawings in dots: `#` is full ink of `alpha`.
fn drawn(s: &Style, rows: &[&str], alpha: f32) -> Arc<RenderImage> {
    let mut sheet = Sheet::new(rows[0].len(), rows.len(), s.ink, s.dark, s.scale);
    for (y, row) in rows.iter().enumerate() { for (x, c) in row.bytes().enumerate() { if c != b' ' { sheet.set(x, y, alpha * if c == b'#' { 1.0 } else { 0.55 }); } } }
    sheet.image()
}
pub const BIRD: [f32; 2] = [11.0, 6.0];
pub fn bird(s: &Style, pose: usize) -> Arc<RenderImage> {
    let poses: [[&str; 6]; 3] = [
        ["+         +", "##       ##", "  ##   ##  ", "   ## ##   ", "     #     ", "           "],
        ["           ", "           ", " +##   ##+ ", "+   # #   +", "     #     ", "           "],
        ["           ", "           ", "   ## ##   ", "  ##   ##  ", "##   #   ##", "+         +"],
    ];
    drawn(s, &poses[pose % 3], 0.42)
}
/// Where the land of a range lies, roughly: nothing of the sky goes into it.
pub fn under_land(land: &Land, x: f32, d: f32) -> bool { (0..=NEAR).filter_map(|n| land.top(n, x)).any(|top| d > top - 7.0) }

#[cfg(test)]
mod tests {
    use super::*;
    fn style(full: bool) -> Style { Style { land: Land::new(full, 650.0), dark: true, ink: [255; 3], scale: 1, theme: Landscape::Usual, words: [300, -360, 150], len: 128 } }
    fn alphas(p: &Piece) -> Vec<u8> { p.image.as_bytes(0).unwrap().chunks(4).map(|c| c[3]).collect() }
    #[test]
    fn a_piece_is_always_the_same_and_quiet() {
        for full in [true, false] {
            let s = style(full);
            let mut drawn = 0;
            for layer in 0..LAYERS {
                for at in -3..3 {
                    let (Some(a), Some(b)) = (piece(&s, layer, at), piece(&s, layer, at)) else { continue };
                    assert_eq!(alphas(&a), alphas(&b));
                    // Never stronger than what is read over it.
                    assert!(alphas(&a).iter().all(|&v| v <= 120), "{layer} {at}");
                    drawn += alphas(&a).iter().filter(|&&v| v > 0).count();
                }
            }
            assert!(drawn > 10_000);
        }
    }
    #[test]
    fn the_meadow_melts_with_no_step() {
        let s = style(true);
        let p = piece(&s, GROUND, 1).unwrap();
        let all = alphas(&p);
        // Ink of each band of eight rows from the line of the cat down.
        let bands: Vec<f32> = (0..16).map(|b| (0..8).flat_map(|r| { let y = (b * 8 + r - p.d) as usize; all[y * TILE as usize..(y + 1) * TILE as usize].iter().map(|&v| v as f32) }).sum::<f32>() / (8 * TILE) as f32).collect();
        // Long: there is still ground half way down, and nothing where it ends.
        assert!(bands[0] > 10.0 && bands[7] > 0.5 && bands[15] < 0.5, "{bands:?}");
        // The first band has the line and the blades; from there on, no band loses at a stroke what is left.
        assert!(bands[1..].windows(2).all(|w| w[1] <= w[0] + 1.5 && w[0] - w[1] < 0.6 * bands[1]), "{bands:?}");
    }
    #[test]
    fn a_tree_leans_from_its_tip_and_stays_at_its_foot() {
        for (high, bend) in [(48, 6), (48, -8), (14, 3), (20, 0)] {
            let all: Vec<_> = lean(high, bend).collect();
            assert_eq!((all.first().unwrap().0, all.iter().map(|r| r.1).sum::<i32>()), (0, high));
            assert!((all.first().unwrap().2 - bend).abs() <= 1 && all.last().unwrap().2 == 0, "{all:?}");
            assert!(all.windows(2).all(|w| w[0].0 + w[0].1 == w[1].0 && w[0].2.abs() >= w[1].2.abs()));
        }
        let s = style(true);
        for kind in [Kind::Spruce, Kind::Fir, Kind::Young, Kind::Round, Kind::Bare] {
            let image = tree(&s, kind, 1, 48.0);
            let (w, bytes) = (tree_half(kind, 48.0) as usize * 2, image.as_bytes(0).unwrap());
            // Nothing reaches the sides of its picture, and it stands.
            assert!((0..48).all(|y| bytes[y * w * 4 + 3] == 0 && bytes[(y * w + w - 1) * 4 + 3] == 0), "{kind:?}");
            assert!((0..w).any(|x| bytes[(47 * w + x) * 4 + 3] > 0), "{kind:?}");
        }
    }
    /// The mountains of always, through the theme that stands for them, against what they were before there were themes. The
    /// sums of the ink of every drawing; a hair of room for the rounding of another machine.
    #[test]
    fn the_usual_land_is_what_it_was() {
        let was: [(bool, bool, [u64; 4]); 4] = [
            (true, true, [2570065, 1242454, 13505, 192401]), (true, false, [2096008, 1060412, 11576, 163381]),
            (false, true, [1114685, 809572, 13505, 192401]), (false, false, [956271, 691459, 11576, 163381]),
        ];
        let sum = |i: &RenderImage| i.as_bytes(0).unwrap().chunks(4).map(|c| c[3] as u64).sum::<u64>();
        for (full, dark, before) in was {
            let (s, usual) = (Style { dark, ..style(full) }, Landscape::Usual.theme());
            let now = [
                (0..LAYERS).flat_map(|l| (-3..3).map(move |a| (l, a))).filter_map(|(l, a)| usual.piece(&s, l, a)).map(|p| sum(&p.image)).sum(),
                usual.trees(&s.land, -700.0, 700.0).iter().map(|t| sum(&usual.tree(&s, t))).sum(),
                (0..5).map(|k| sum(&usual.tuft(&s, k))).sum(),
                sum(&usual.orb(&s, true)) + sum(&usual.orb(&s, false)) + sum(&sky_cloud(&s, 41)) + sum(&mist(&s, 151)) + sum(&bird(&s, 0)),
            ];
            for (now, before) in now.into_iter().zip(before) { assert!(now.abs_diff(before) <= before / 200, "{full} {dark}: {now} was {before}"); }
        }
    }
}
