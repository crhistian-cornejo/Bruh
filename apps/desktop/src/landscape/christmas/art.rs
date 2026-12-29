//! The drawings of Christmas, cut as the land is. In the dark the ink is light, so it is laid where the snow is; by day the snow is
//! the paper and the ink is its shade. The lamps are not here: they are light put over these, each at its moment.
use super::{Form, House};
use crate::landscape::{engrave::{self, Columns, GROUND, ORB, Piece, Sheet, Style, TILE, gone, order, sign}, pet::rod, world::{FAR, Kind, NEAR, Tree, cloud, fraction, hash, noise, smooth}};
use gpui::RenderImage;
use std::sync::Arc;

/// One of two inks, by the light there is.
fn by(s: &Style, night: f32, day: f32) -> f32 { if s.dark { night } else { day } }

/// A piece of the snowed land; `hidden` says what stands in front of the ranges.
pub fn piece(s: &Style, layer: usize, from: i32, hidden: &dyn Fn(f32, f32) -> bool) -> Option<Piece> { snowed(s, layer, from, &Columns::cut, hidden) }
/// The same for a land that stops somewhere else: at a frozen lake.
pub fn snowed(s: &Style, layer: usize, from: i32, cut_at: &dyn Fn(&Columns, usize, i32) -> f32, hidden: &dyn Fn(f32, f32) -> bool) -> Option<Piece> {
    let cols = Columns::new(&s.land, from);
    if layer == GROUND { return Some(field(s, &cols, from)); }
    let ridge = s.land.ridge(layer)?;
    let xs = from..from + TILE;
    // By day the far range stands against a breath of sky, or its snow would be lost in the paper.
    let air = if !s.dark && layer == FAR && s.land.full { 44.0 } else { 0.0 };
    let low = xs.clone().map(|x| cut_at(&cols, layer, x)).fold(f32::MIN, f32::max).ceil() as i32 + 1;
    let top = xs.clone().map(|x| cols.top(layer, x)).fold(f32::MAX, f32::min).floor() as i32 - 12 - air as i32;
    if low <= top { return None; }
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    let (k, hill) = (s.land.k, layer == NEAR);
    for x in xs.clone() {
        let fx = x as f32 + 0.5;
        let (line, cut) = (cols.top(layer, x), cut_at(&cols, layer, x));
        let slope = (cols.top(layer, x + 7) - cols.top(layer, x - 7)) / 14.0;
        let lit = (slope * 1.5).clamp(-1.0, 1.0) * 0.5 + 0.5;
        let dir = if slope > 0.0 { 1.0 } else { -1.0 };
        // How far down from the crest the snow lies: the higher the summit, the farther.
        let reach = if layer == FAR { 16.0 + 92.0 * k * smooth((-line - 90.0 * k) / (160.0 * k)) } else { 12.0 + 40.0 * k * smooth((-line - 40.0 * k) / (90.0 * k)) };
        if air > 0.0 {
            for d in (line - air) as i32..line.floor() as i32 {
                let up = (line - (d as f32 + 0.5)) / air;
                if up <= 0.02 || order(x, d) > 0.32 * (1.0 - up).max(0.0).powf(1.5) { continue; }
                sheet.set((x - from) as usize, (d - top) as usize, 0.17 * s.quiet(fx, d as f32));
            }
        }
        for d in line.floor() as i32..low {
            let fd = d as f32 + 0.5;
            if fd < line || fd >= cut || hidden(fx, fd) { continue; }
            let deep = fd - line;
            let edge = reach * (0.35 + 1.3 * cloud((fx - dir * deep * 0.7) / 8.0, deep / 22.0, ridge.seed + 31));
            // Gullies of bare rock run down from the summit and cut the snow.
            let rib = cloud((fx - dir * deep * 0.75) / 5.5, deep / 34.0, ridge.seed + 9);
            let alpha = if deep < 1.0 {
                ridge.ink * 1.5
            } else if hill {
                // The nearest hill is all snow: a few strokes along its slope give it its round.
                let wobble = (noise(fx / 23.0, 611) - 0.5) * 3.0;
                let stroke = [7.0f32, 17.0, 30.0].iter().enumerate().any(|(n, at)| (deep - at - wobble).abs() < 0.5 && noise(fx / 17.0 + n as f32 * 3.1, 612 + n as i32) > 0.57);
                if stroke {
                    ridge.ink * by(s, 0.85, 0.7)
                } else if order(x, d) < if s.dark { (0.06 + 0.24 * lit) * (-deep / 28.0).exp() } else { 0.26 * (1.0 - lit) * (-deep / 24.0).exp() } {
                    ridge.ink * by(s, 0.95, 0.75)
                } else {
                    continue;
                }
            } else if deep < edge && !(rib < 0.34 && deep > 3.0) {
                // Snow: by night it is what shines, more on the side of the moon; by day the bare paper with a little shade at the other.
                let thin = 1.0 - 0.35 * smooth(deep / edge.max(1.0) * 1.6 - 0.6);
                if order(x, d) > if s.dark { (0.10 + 0.46 * lit) * thin } else { 0.50 * (1.0 - lit) * thin } { continue; }
                // Toward its foot the mist takes it too, and the village stands out.
                ridge.ink * by(s, 1.05, 0.8) * (0.55 + 0.45 * (-(deep / ridge.mist).powf(1.35)).exp())
            } else {
                let rock = cloud((fx + deep * 0.7) / 13.0, deep / 21.0, ridge.seed) * 0.5 + rib * 0.5;
                let mist = (-(deep / ridge.mist).powf(1.35)).exp();
                let gully = if deep < edge { 0.26 } else { 0.0 };
                let dense = if s.dark { (0.16 * lit + 0.56 * rock - 0.30) * mist } else { (0.26 * (1.0 - lit) + 0.86 * rock + gully - 0.06) * mist };
                if !sign(x, d, dense.min(0.74)) { continue; }
                ridge.ink * (0.25 + 0.75 * mist) * by(s, 1.0, 1.25)
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    // The woods so far that they are only teeth, each with snow on its tip.
    if layer == 1 && s.land.full {
        const APART: i32 = 5;
        for n in (from - 8).div_euclid(APART)..(from + TILE + 8).div_euclid(APART) {
            let mid = n * APART + (hash(n, 111) * 3.0) as i32;
            let wood = noise(mid as f32 / 130.0, 112);
            if wood < 0.52 || hash(n, 113) > (wood - 0.4) * 2.2 || mid < cols.from || mid >= cols.from + TILE + 2 * Columns::MORE { continue; }
            let tall = 5.0 + (hash(n, 114) * 6.0).floor();
            let root = cols.top(layer, mid) + 5.0 + (hash(n, 115) * 7.0).floor();
            let first = (root - tall) as i32;
            for d in first..root as i32 {
                let t = (d as f32 + 0.5 - (root - tall)) / tall;
                let half = 0.4 + tall * 0.27 * t;
                for x in mid - 3..=mid + 3 {
                    if !xs.contains(&x) || (x - mid).abs() as f32 > half || d as f32 + 0.5 >= cut_at(&cols, layer, x) || d < top { continue; }
                    let capped = d - first < 2 || (d - first) % 3 == 0 && (x - mid).abs() > 0;
                    let tone = if capped { by(s, 1.6, 0.25) } else if x > mid { by(s, 0.75, 1.15) } else { by(s, 0.5, 0.9) };
                    sheet.set((x - from) as usize, (d - top) as usize, ridge.ink * tone * s.quiet(x as f32 + 0.5, d as f32));
                }
            }
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}

/// Where the footprints cross the snow, at `x`: from the lit door to the tree.
fn trail(x: f32) -> Option<f32> { (-218.0..=152.0).contains(&x).then(|| 13.0 + 6.0 * (x / 67.0).sin() + 2.0 * (x / 29.0).sin()) }

/// The snow of the ground: its edge, long drifts that lie along it, and down to the foot of the window less of everything.
fn field(s: &Style, cols: &Columns, from: i32) -> Piece {
    let (top, low) = (-16, s.len.max(24));
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in from..from + TILE {
        let fx = x as f32 + 0.5;
        let (edge, blade) = cols.edge[(x - cols.from) as usize];
        // Only the longest dry blades come out of it.
        let blade = if blade > 3.5 { blade } else { 0.0 };
        for d in top..low {
            let fd = d as f32 + 0.5;
            if fd < edge - blade { continue; }
            let alpha = if fd < edge {
                0.24
            } else if fd < edge + 1.0 {
                by(s, 0.40, 0.34)
            } else {
                let fall = gone((fd - edge) / (low as f32 - edge));
                if order(x, d) > fall * 1.5 { continue; }
                let weight = 0.4 + 0.6 * fall;
                let near = 1.0 - ((fd - edge) / 60.0).clamp(0.0, 1.0);
                let row = d.div_euclid(7);
                if d.rem_euclid(7) == 3 && noise(fx / 27.0 + row as f32 * 3.7, 621) > by(s, 0.64, 0.56) {
                    by(s, 0.28, 0.24) * weight
                } else if order(x + 3, d + 5) < if s.dark { 0.02 + 0.07 * near + 0.11 * smooth((cloud(fx / 34.0, fd / 10.0, 5) - 0.45) * 3.0) } else { 0.13 * smooth((cloud(fx / 34.0, fd / 10.0, 5) - 0.48) * 4.0) } {
                    by(s, 0.22, 0.21) * weight
                } else {
                    continue;
                }
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
        // Steps, one foot and then the other: each a hollow with its lit lip.
        if s.land.full && x.rem_euclid(14) < 3 && let Some(way) = trail(fx) {
            let d = (way + if x.div_euclid(14).rem_euclid(2) == 0 { -3.0 } else { 2.0 }).round() as i32;
            let (at, middle) = (x.rem_euclid(14), x.rem_euclid(14) == 1);
            for (row, alpha) in [(d - 1, if middle { by(s, 0.0, 0.34) } else { 0.0 }), (d, by(s, 0.10, 0.46)), (d + 1, if at == 1 { by(s, 0.20, 0.46) } else { by(s, 0.44, 0.20) }), (d + 2, if middle { by(s, 0.44, 0.0) } else { 0.0 })] {
                if alpha > 0.0 && row > top && row < low { sheet.set((x - from) as usize, (row - top) as usize, alpha * s.quiet(fx, row as f32)); }
            }
        }
    }
    Piece { image: sheet.image(), d: top, tall: low - top }
}

/// A fir with snow on every floor of its branches; a bare tree with snow along them.
pub fn fir(s: &Style, kind: Kind, seed: u8, tall: f32) -> Arc<RenderImage> {
    let half = engrave::tree_half(kind, tall);
    let (wide, high) = ((half * 2) as usize, tall as usize);
    let mut sheet = Sheet::new(wide, high, s.ink, s.dark, s.scale);
    let floors = (tall / match kind { Kind::Young => 5.0, Kind::Fir => 5.5, _ => 7.0 }).round().max(3.0);
    for y in 0..high {
        let t = (y as f32 + 0.5) / tall;
        for x in 0..wide {
            let dx = x as f32 + 0.5 - half as f32;
            let Some(deep) = Tree::inside(kind, seed, tall, dx, t) else { continue };
            let (lit, weave) = (dx > 0.3, order(x as i32, y as i32));
            let alpha = if kind == Kind::Bare {
                // What has nothing over it carries snow.
                if y > 0 && Tree::inside(kind, seed, tall, dx, (y as f32 - 0.5) / tall).is_none() { by(s, 0.58, 0.16) } else { by(s, 0.24, 0.42) }
            } else {
                // The floor of branches this row is of, and where in it: its wide foot holds the snow, under it is its shade.
                let at = t * floors + seed as f32 * 0.17;
                let open = fraction(at);
                let ragged = noise(x as f32 / 1.7 + at.floor() * 9.0, seed as i32 + 40);
                // Snow lies on the ends of each floor and runs in toward the trunk as far as it fell.
                let lies = open > 0.46 && (deep < 1.6 + 4.6 * ragged * smooth((open - 0.46) * 3.0) || open > 0.88 && ragged > 0.55);
                if lies || y < 3 {
                    if s.dark { if weave < 0.84 { 0.60 } else { 0.34 } } else if deep < 1.0 || open > 0.9 { 0.40 } else { 0.0 }
                } else if open < 0.18 && t > 0.14 {
                    by(s, 0.08, 0.50)
                } else if deep < 1.0 {
                    by(s, if lit { 0.40 } else { 0.30 }, if lit { 0.38 } else { 0.52 })
                } else if weave < if lit == s.dark { 0.60 } else { 0.38 } {
                    by(s, 0.28, 0.36)
                } else {
                    by(s, 0.12, 0.17)
                }
            };
            sheet.set(x, y, alpha);
        }
    }
    sheet.image()
}

// MARK: The houses

/// The width and the height of the drawing of a house.
pub fn house_size(h: &House) -> (i32, i32) { (h.wide + 6, if h.form == Form::Church { 60 } else { h.wall + h.roof + if h.chimney { 7 } else { 2 } }) }
/// The first and last column of its walls.
const EAVE: i32 = 3;
/// The church's tower, from the left of its drawing.
const TOWER: std::ops::Range<i32> = 2..15;
const BELFRY: i32 = 38;
/// The row where its roof ends.
fn eaves(h: &House) -> i32 { house_size(h).1 - h.wall - 1 }
/// From which column to which its roof goes on row `y`.
fn roof(h: &House, y: i32) -> Option<(f32, f32)> {
    let (eave, wide) = (eaves(h), house_size(h).0 as f32);
    let ridge = eave - h.roof;
    if !(ridge..=eave).contains(&y) { return None; }
    let t = (y - ridge) as f32 / h.roof as f32;
    Some(match h.form {
        Form::Gable => (wide / 2.0 * (1.0 - t) - if t < 0.1 { 1.0 } else { 0.0 }, wide / 2.0 * (1.0 + t) + if t < 0.1 { 1.0 } else { 0.0 }),
        Form::Side => { let in_ = (1.0 - t) * (2.0 + h.roof as f32 * 0.55); (in_, wide - in_) }
        // The nave begins at the tower.
        Form::Church => (TOWER.end as f32 - 1.0, wide - (1.0 - t) * (2.0 + h.roof as f32 * 0.55)),
    })
}
/// The door: its first column.
fn door(h: &House) -> Option<i32> {
    let wide = house_size(h).0;
    match h.form { Form::Side => (h.wide >= 26).then_some(wide / 2 - 2), Form::Gable => Some(if h.wide >= 22 { wide / 2 - 2 } else { wide - 10 }), Form::Church => Some(TOWER.start + 4) }
}
/// Its windows: column, row, width and height in its drawing. The lamps of the scene light these.
pub fn windows(h: &House) -> Vec<[i32; 4]> {
    let (wide, high) = house_size(h);
    let (eave, tall) = (eaves(h), (h.wall - 7).clamp(5, 7));
    let row = eave + 4;
    match h.form {
        Form::Side => if h.wide >= 30 { vec![[6, row, 5, tall], [wide - 11, row, 5, tall]] } else if h.wide >= 26 { vec![[6, row, 5, tall], [wide - 11, row, 5, tall]] } else { vec![[wide / 2 - 2, row, 5, tall]] },
        Form::Gable => {
            let mut all = vec![[wide / 2 - 2, eave - h.roof / 2 - 1, 3, 3]];
            all.push([6, row, 5, tall]);
            if h.wide >= 22 { all.push([wide - 11, row, 5, tall]); }
            all
        }
        Form::Church => vec![[6, high - 33, 5, 9], [19, row, 5, 8], [28, row, 5, 8], [37, row, 5, 8]],
    }
}
/// The top of the chimney, at its middle.
pub fn chimney(h: &House) -> (f32, f32) {
    let (wide, _) = house_size(h);
    let x = if h.form == Form::Gable { (wide as f32 * 0.74).round() } else { (wide as f32 * 0.72).round() };
    (x, (eaves(h) - h.roof) as f32 + if h.form == Form::Gable { 1.0 } else { -5.0 })
}
/// Whether this point of its drawing covers what is behind.
pub fn house_hides(h: &House, x: f32, y: f32) -> bool {
    let (wide, high) = house_size(h);
    let (x, y) = (x.floor() as i32, y.floor() as i32);
    if y >= high || y < 0 { return false; }
    if h.form == Form::Church && TOWER.contains(&x) && y >= high - BELFRY - 1 { return true; }
    if h.form == Form::Church && y >= high - BELFRY - 19 && y < high - BELFRY { return (x - (TOWER.start + TOWER.end) / 2).abs() as f32 <= 6.5 * (y - (high - BELFRY - 19)) as f32 / 19.0; }
    if y > eaves(h) { return (EAVE..wide - EAVE).contains(&x); }
    roof(h, y).is_some_and(|(l, r)| (x as f32 + 0.5) >= l && (x as f32 + 0.5) < r)
}

pub fn house(s: &Style, h: &House) -> Arc<RenderImage> {
    let (wide, high) = house_size(h);
    let eave = eaves(h);
    let seed = h.x as i32;
    let mut sheet = Sheet::new(wide as usize, high as usize, s.ink, s.dark, s.scale);
    let openings = windows(h);
    let way = door(h).map(|x| [x, high - (h.wall - 3).clamp(6, 10), 5, (h.wall - 3).clamp(6, 10)]);
    let open = |x: i32, y: i32| openings.iter().chain(way.iter()).any(|w| (w[0] - 1..=w[0] + w[2]).contains(&x) && (w[1] - 1..=w[1] + w[3]).contains(&y));
    let mut set = |x: i32, y: i32, alpha: f32| if x >= 0 && y >= 0 { sheet.set(x as usize, y as usize, alpha) };
    // The walls, of upright boards, darker under the eave; the side of the moon is lit.
    for y in eave + 1..high {
        for x in EAVE..wide - EAVE {
            if open(x, y) { continue; }
            let right = x > wide / 2;
            let alpha = if x == EAVE || x == wide - EAVE - 1 {
                by(s, 0.42, 0.58)
            } else if y <= eave + 2 {
                by(s, 0.0, 0.50)
            } else if (x - EAVE) % 3 == 0 {
                by(s, if right { 0.30 } else { 0.18 }, if right { 0.28 } else { 0.40 })
            } else if order(x, y) < if s.dark { if right { 0.3 } else { 0.0 } } else if right { 0.14 } else { 0.36 } {
                by(s, 0.14, 0.22)
            } else {
                0.0
            };
            set(x, y, alpha);
        }
    }
    // The roof, under its snow.
    for y in eave - h.roof..=eave {
        let Some((l, r)) = roof(h, y) else { continue };
        for x in 0..wide {
            let fx = x as f32 + 0.5;
            if fx < l || fx >= r { continue; }
            let (from_l, from_r) = (fx - l, r - fx);
            let alpha = if h.form == Form::Gable {
                // Snow along both slopes; between them, the boards of the gable.
                if from_l < 1.0 || from_r < 1.0 { by(s, 0.66, 0.60) }
                else if from_l < 3.6 || from_r < 3.6 { if s.dark { 0.64 } else { 0.0 } }
                else if from_l < 4.6 || from_r < 4.6 { by(s, 0.0, 0.50) }
                else if open(x, y) { continue }
                else if y == eave { by(s, 0.55, 0.55) }
                else if y % 3 == 0 { by(s, 0.22, 0.36) }
                else { 0.0 }
            } else if y == eave {
                by(s, 0.66, 0.64)
            } else if from_l < 1.2 || from_r < 1.2 || y == eave - h.roof {
                by(s, 0.62, 0.56)
            } else if s.dark {
                if order(x, y) < if fx > wide as f32 / 2.0 { 0.84 } else { 0.60 } { 0.60 } else { 0.32 }
            } else if order(x, y) < 0.34 * (1.0 - smooth(from_l / (r - l).max(1.0) * 2.4)) {
                0.30
            } else {
                0.0
            };
            set(x, y, alpha);
        }
    }
    // Icicles.
    for x in 1..wide - 1 {
        if hash(x + seed, 71) > 0.76 && !(h.form == Form::Church && TOWER.contains(&x)) && roof(h, eave).is_some_and(|(l, r)| x as f32 >= l && (x as f32) < r - 1.0) {
            for y in eave + 1..eave + 2 + (hash(x + seed, 72) * 2.4) as i32 { set(x, y, by(s, 0.52, 0.44)); }
        }
    }
    if h.form == Form::Church {
        let mid = (TOWER.start + TOWER.end) / 2;
        for y in high - BELFRY..high {
            for x in TOWER {
                if open(x, y) { continue; }
                let alpha = if x == TOWER.start || x == TOWER.end - 1 { by(s, 0.46, 0.60) }
                    else if y == high - BELFRY || y == high - BELFRY + 1 { by(s, 0.60, 0.50) }
                    else if (x - TOWER.start) % 3 == 0 { by(s, if x > mid { 0.26 } else { 0.16 }, if x > mid { 0.28 } else { 0.40 }) }
                    else { 0.0 };
                set(x, y, alpha);
            }
        }
        // The spire, snow on the side of the moon.
        let apex = high - BELFRY - 19;
        for y in apex..high - BELFRY {
            let half = 7.0 * (y - apex) as f32 / 19.0;
            for x in TOWER.start - 1..TOWER.end + 1 {
                let dx = (x - mid) as f32;
                if dx.abs() > half + 0.2 { continue; }
                let alpha = if dx.abs() > half - 1.0 { by(s, 0.60, 0.60) } else if dx > 0.0 { if order(x, y) < 0.75 { by(s, 0.48, 0.0) } else { by(s, 0.24, 0.0) } } else if order(x, y) < 0.4 { by(s, 0.18, 0.40) } else { by(s, 0.05, 0.18) };
                set(x, y, alpha);
            }
        }
        for y in apex - 4..apex { set(mid, y, 0.56); }
        set(mid - 1, apex - 3, 0.44);
        set(mid + 1, apex - 3, 0.44);
        // A clock under the spire's window.
        let (cx, cy) = (mid, high - 20);
        for y in cy - 3..=cy + 3 {
            for x in cx - 3..=cx + 3 {
                let far = ((x - cx) as f32).hypot((y - cy) as f32);
                if (far - 2.7).abs() < 0.6 { set(x, y, by(s, 0.46, 0.55)); }
            }
        }
        set(cx, cy, 0.5);
        set(cx, cy - 1, 0.5);
        set(cx + 1, cy, 0.5);
    }
    // The chimney and its cap of snow.
    if h.chimney {
        let (cx, cy) = chimney(h);
        let (cx, cy) = (cx as i32, cy as i32);
        for y in cy..cy + 8 {
            for x in cx - 2..cx + 2 {
                if h.form != Form::Gable && roof(h, y).is_some_and(|(l, r)| x as f32 >= l && (x as f32) < r - 1.0) && y > cy + 5 { continue; }
                let alpha = if y == cy { by(s, 0.66, 0.52) } else if x == cx - 2 || x == cx + 1 { by(s, 0.36, 0.56) } else if (x + y) % 2 == 0 { by(s, 0.20, 0.34) } else { by(s, 0.0, 0.12) };
                set(x, y, alpha);
            }
        }
    }
    // Windows with their frame, the cross and the snow on the sill; by day the glass is dark.
    for w in &openings {
        let [x0, y0, ww, wh] = *w;
        for y in y0 - 1..=y0 + wh {
            for x in x0 - 1..=x0 + ww {
                let frame = x < x0 || x >= x0 + ww || y < y0 || y >= y0 + wh;
                let cross = !frame && ww > 3 && (x == x0 + ww / 2 || y == y0 + wh / 2);
                let alpha = if y == y0 + wh { by(s, 0.66, 0.60) } else if frame { by(s, 0.48, 0.62) } else if cross { by(s, 0.26, 0.20) } else if order(x, y) < 0.7 { by(s, 0.0, 0.46) } else { by(s, 0.0, 0.28) };
                set(x, y, alpha);
            }
        }
    }
    // The door and its wreath.
    if let Some([x0, y0, ww, wh]) = way {
        for y in y0 - 1..high {
            for x in x0 - 1..=x0 + ww {
                let frame = x < x0 || x >= x0 + ww || y < y0;
                let arch = y == y0 && (x == x0 || x == x0 + ww - 1);
                let alpha = if frame || arch { by(s, 0.44, 0.58) } else if (x - x0) % 2 == 1 { by(s, 0.08, 0.52) } else { by(s, 0.0, 0.34) };
                if y < y0 + wh { set(x, y, alpha); }
            }
        }
        let (mx, my) = (x0 + 2, y0 + 3);
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, 1), (1, 1), (-1, -1), (1, -1)] { set(mx + dx, my + dy, by(s, 0.52, 0.10)); }
    }
    // Snow heaped against the wall.
    for x in 0..wide {
        let heap = (noise(x as f32 / 4.0 + seed as f32, 631) * 3.0) as i32;
        if heap > 0 && (x < EAVE + 2 || x > wide - EAVE - 3) { for y in high - heap..high { set(x, y, if y == high - heap { by(s, 0.58, 0.44) } else { by(s, 0.34, 0.0) }); } }
    }
    sheet.image()
}

// MARK: The decorated fir

pub fn grand_wide(tall: i32) -> i32 { (tall as f32 * 0.60) as i32 + 10 }
/// The row of the star.
pub const STAR: f32 = 8.0;
/// Its lights around its middle: where, how big and how strong.
pub const STAR_SHAPE: [(f32, f32, f32, f32, f32); 9] = [
    (-1.5, -1.5, 3.0, 3.0, 0.98), (-0.5, -6.0, 1.0, 4.5, 0.80), (-0.5, 1.5, 1.0, 3.0, 0.70), (-6.0, -0.5, 4.5, 1.0, 0.80), (1.5, -0.5, 4.5, 1.0, 0.80),
    (-3.0, -3.0, 1.5, 1.5, 0.55), (1.5, -3.0, 1.5, 1.5, 0.55), (-3.0, 1.5, 1.5, 1.5, 0.55), (1.5, 1.5, 1.5, 1.5, 0.55),
];
/// Where the crown begins and ends, and how many floors it has.
fn crown(tall: i32) -> (f32, f32, i32) { (13.0, tall as f32 - 9.0, if tall > 80 { 7 } else { 5 }) }
/// The floor `n` of branches: its top, its foot and half of its width.
fn floor(tall: i32, n: i32) -> (f32, f32, f32) {
    let (top, foot, floors) = crown(tall);
    let step = (foot - top) / (floors as f32 + 0.55);
    let apex = top + n as f32 * step - if n > 0 { step * 0.15 } else { 0.0 };
    (apex, top + (n as f32 + 1.55) * step, 6.0 + (tall as f32 * 0.30 - 6.0) * ((n + 1) as f32 / floors as f32).powf(0.9))
}
/// The lower edge of a floor at `dx`: its tips hang lower than its middle, in points and notches.
fn hem(tall: i32, n: i32, dx: f32) -> f32 {
    let (_, foot, half) = floor(tall, n);
    foot - 4.2 * (1.0 - (dx / half).powi(2)).max(0.0) + 2.4 * ((dx.abs() * 0.62 + n as f32).sin().abs() - 0.5)
}
/// The floor in front at this point, if it is of the tree.
fn bough(tall: i32, dx: f32, y: f32) -> Option<i32> {
    (0..crown(tall).2).find(|&n| {
        let (apex, _, half) = floor(tall, n);
        let edge = hem(tall, n, dx);
        y >= apex && y <= edge && dx.abs() <= half * (0.08 + 0.92 * ((y - apex) / (floor(tall, n).1 - apex)).clamp(0.0, 1.0).powf(1.15))
    })
}
pub fn grand_hides(tall: i32, x: f32, y: f32) -> bool {
    let dx = x - grand_wide(tall) as f32 / 2.0;
    bough(tall, dx, y).is_some() || y > crown(tall).1 - 4.0 && y < tall as f32 && dx.abs() < 3.0
}
/// Where its lamps hang, as points of its drawing from the top one down.
pub fn garland(tall: i32) -> Vec<(f32, f32)> {
    let (top, foot, _) = crown(tall);
    let (mid, swags) = (grand_wide(tall) as f32 / 2.0, if tall > 80 { 4 } else { 3 });
    let mut all = Vec::new();
    for n in 0..swags {
        let height = top + (foot - top) * (0.24 + 0.70 * n as f32 / swags as f32);
        let reach = tall as f32 * 0.30 * ((height - top) / (foot - top)).powf(0.8) + 3.0;
        let way = if n % 2 == 0 { 1.0 } else { -1.0 };
        let count = (reach * 2.0 / if tall > 80 { 7.0 } else { 5.0 }).round().max(2.0) as i32;
        for k in 0..=count {
            let u = k as f32 / count as f32;
            let x = mid + (u * 2.0 - 1.0) * reach * way;
            let y = height - 4.0 + u * 8.0 + 4.5 * (std::f32::consts::PI * u).sin();
            if bough(tall, x - mid, y).is_some() { all.push((x.round() - 1.0, y.round() - 1.0)); }
        }
    }
    all
}

pub fn grand(s: &Style, tall: i32) -> Arc<RenderImage> {
    let wide = grand_wide(tall);
    let mid = wide as f32 / 2.0;
    let foot = crown(tall).1;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    // Two parcels under the lowest branches.
    let parcels = [[(mid - tall as f32 * 0.22) as i32, tall - 9, 11, 9], [(mid + tall as f32 * 0.09) as i32, tall - 7, 9, 7]];
    let in_parcel = |x: i32, y: i32| parcels.iter().any(|p| (p[0]..p[0] + p[2]).contains(&x) && (p[1]..p[1] + p[3]).contains(&y));
    for y in 0..tall {
        let fy = y as f32 + 0.5;
        for x in 0..wide {
            if in_parcel(x, y) { continue; }
            let dx = x as f32 + 0.5 - mid;
            let Some(n) = bough(tall, dx, fy) else {
                if fy > foot - 4.0 && dx.abs() < 2.6 { sheet.set(x as usize, y as usize, if x % 2 == 0 { by(s, 0.30, 0.54) } else { by(s, 0.14, 0.30) }); }
                continue;
            };
            let edge = hem(tall, n, dx);
            let contour = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)].iter().any(|&(ax, ay)| bough(tall, dx + ax, fy + ay).is_none());
            let load = 2.6 + 3.2 * noise(dx / 3.0 + n as f32 * 7.0, 641);
            let weave = order(x, y);
            // Needles as short strokes that go out and down.
            let needle = (x + if dx > 0.0 { -y } else { y } + n * 2).rem_euclid(4) == 0;
            let alpha = if fy > edge - load {
                if s.dark { if weave < 0.86 { 0.58 } else { 0.32 } } else if contour || fy > edge - 1.0 { 0.52 } else { 0.0 }
            } else if n > 0 && fy - hem(tall, n - 1, dx) < 3.6 && fy > hem(tall, n - 1, dx) && dx.abs() < floor(tall, n - 1).2 {
                by(s, 0.03, 0.56)
            } else if contour {
                by(s, 0.46, 0.58)
            } else if needle {
                by(s, if dx > 0.0 { 0.32 } else { 0.22 }, if dx > 0.0 { 0.34 } else { 0.46 })
            } else if weave < 0.24 {
                by(s, 0.16, 0.26)
            } else {
                by(s, 0.06, 0.09)
            };
            sheet.set(x as usize, y as usize, alpha);
        }
    }
    // The thread of the garland and its beads; the light in them is of the scene.
    let lamps = garland(tall);
    for pair in lamps.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if (a.1 - b.1).abs() > 9.0 || (a.0 - b.0).abs() > 10.0 { continue; }
        for k in 1..6 { if k % 2 == 1 { sheet.set((a.0 + (b.0 - a.0) * k as f32 / 6.0 + 0.5) as usize, (a.1 + (b.1 - a.1) * k as f32 / 6.0 + 1.5) as usize, by(s, 0.40, 0.55)); } }
    }
    for &(x, y) in &lamps { for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { sheet.set(x as usize + dx, y as usize + dy, by(s, 0.34, 0.66)); } }
    // Glass balls, each a ring with its shine.
    for (k, n) in [1, 3, 3, 4, 5, 6, 6, 2].into_iter().enumerate() {
        if n >= crown(tall).2 { continue; }
        let half = floor(tall, n).2;
        let dx = ((hash(k as i32, 651) - 0.5) * 1.3 * half).round();
        let (cx, cy) = ((mid + dx) as i32, (hem(tall, n, dx) - 8.0 - 3.0 * hash(k as i32, 652)) as i32);
        if bough(tall, dx, cy as f32).is_none() { continue; }
        for y in cy - 2..=cy + 2 {
            for x in cx - 2..=cx + 2 {
                let far = ((x - cx) as f32).hypot((y - cy) as f32);
                if far > 2.3 || x < 0 || y < 0 { continue; }
                let shine = x == cx + 1 && y == cy - 1;
                sheet.set(x as usize, y as usize, if far > 1.2 { by(s, 0.62, 0.68) } else if shine { by(s, 0.66, 0.02) } else { by(s, 0.12, 0.22) });
            }
        }
    }
    for p in parcels {
        for y in p[1]..p[1] + p[3] {
            for x in p[0]..p[0] + p[2] {
                let frame = x == p[0] || x == p[0] + p[2] - 1 || y == p[1] || y == p[1] + p[3] - 1;
                let ribbon = x == p[0] + p[2] / 2 || y == p[1] + p[3] / 2;
                sheet.set(x as usize, y as usize, if frame { by(s, 0.54, 0.62) } else if ribbon { by(s, 0.50, 0.50) } else if order(x, y) < 0.3 { by(s, 0.20, 0.26) } else { by(s, 0.04, 0.05) });
            }
        }
        // Its bow.
        for (dx, dy) in [(-2, -2), (-1, -1), (1, -1), (2, -2), (-1, -2), (1, -2)] { sheet.set((p[0] + p[2] / 2 + dx) as usize, (p[1] + dy) as usize, by(s, 0.52, 0.58)); }
    }
    sheet.image()
}

// MARK: Smoke, sleigh and sky

pub fn puff_size(stage: u16) -> f32 { (5.0 + stage as f32 * 2.0).round() }
/// A round of smoke: bigger and thinner the older it is.
pub fn puff(s: &Style, stage: u16) -> Arc<RenderImage> {
    let n = puff_size(stage) as i32;
    let mut sheet = Sheet::new(n as usize, n as usize, s.ink, s.dark, s.scale);
    let r = n as f32 / 2.0;
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
            let edge = r * (0.66 + 0.5 * cloud(x as f32 / 2.4, y as f32 / 2.4, 700 + stage as i32)) - dx.hypot(dy);
            if edge <= 0.0 || order(x, y) > 0.9 - 0.11 * stage as f32 { continue; }
            sheet.set(x as usize, y as usize, (by(s, 0.46, 0.46) - 0.052 * stage as f32) * if edge < 1.2 && dy < 0.0 { 1.3 } else { 1.0 });
        }
    }
    sheet.image()
}

pub const SLEIGH_SIZE: [f32; 2] = [68.0, 24.0];
/// Two reindeer and who they pull, flying to the left. `shadow` is the same against the moon.
pub fn sleigh(s: &Style, shadow: bool) -> Arc<RenderImage> {
    let [wide, high] = SLEIGH_SIZE;
    let mut sheet = Sheet::new(wide as usize, high as usize, s.ink, s.dark, s.scale);
    for y in 0..high as usize {
        for x in 0..wide as usize {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let deer = |o: f32, lift: f32| {
                let q = (p.0 - o, p.1 + lift);
                [
                    rod(q, (6.5, 12.0), (12.5, 12.5), 2.4), rod(q, (6.5, 11.5), (4.0, 7.5), 1.25), rod(q, (4.0, 7.0), (3.2, 6.8), 1.5), rod(q, (3.2, 7.0), (1.2, 8.2), 0.8),
                    rod(q, (4.2, 5.6), (5.8, 1.6), 0.6), rod(q, (5.0, 3.8), (7.4, 2.6), 0.5), rod(q, (3.4, 5.4), (2.4, 2.4), 0.55), rod(q, (13.6, 11.4), (15.2, 10.0), 0.8),
                    rod(q, (7.0, 13.5), (3.0, 16.0), 0.75), rod(q, (3.0, 16.0), (1.4, 18.6), 0.6), rod(q, (8.0, 13.5), (7.2, 17.0), 0.75), rod(q, (7.2, 17.0), (4.8, 18.4), 0.6),
                    rod(q, (11.5, 13.5), (15.0, 16.2), 0.8), rod(q, (15.0, 16.2), (18.0, 17.0), 0.6), rod(q, (12.0, 13.5), (12.4, 17.2), 0.75), rod(q, (12.4, 17.2), (15.0, 19.6), 0.6),
                ].into_iter().fold(f32::MAX, f32::min)
            };
            let sleigh = [
                // Runner, curled at the front, and its struts.
                rod(p, (43.0, 20.5), (62.0, 20.5), 0.7), rod(p, (43.0, 20.5), (40.5, 19.0), 0.7), rod(p, (40.5, 19.0), (40.8, 17.0), 0.65), rod(p, (47.0, 20.5), (48.0, 17.0), 0.55), rod(p, (58.0, 20.5), (57.0, 17.0), 0.55),
                // The body, the back that curls, who drives and the sack.
                rod(p, (45.0, 14.6), (58.0, 15.2), 2.7), rod(p, (43.0, 11.5), (45.0, 14.5), 1.1), rod(p, (60.0, 10.5), (59.0, 15.0), 1.3), rod(p, (60.0, 10.5), (62.0, 9.4), 0.8),
                rod(p, (50.5, 10.2), (51.0, 12.5), 2.5), rod(p, (49.8, 6.6), (49.8, 6.8), 1.8), rod(p, (50.0, 5.2), (53.2, 3.0), 0.9), rod(p, (53.8, 3.2), (53.8, 3.4), 1.0), rod(p, (49.0, 10.0), (45.0, 10.8), 0.7),
                rod(p, (56.6, 8.6), (57.2, 9.4), 3.6), rod(p, (58.6, 5.2), (59.6, 4.0), 0.9),
            ].into_iter().fold(f32::MAX, f32::min);
            // The reins sag from the hands to the first of them.
            let reins = if p.0 > 9.0 && p.0 < 45.0 { let u = (p.0 - 9.0) / 36.0; (p.1 - (10.2 + 1.0 * u + 2.0 * (std::f32::consts::PI * u).sin())).abs() - 0.45 } else { 1.0 };
            if deer(0.0, 0.0).min(deer(20.0, -0.6)).min(sleigh) >= 0.0 && reins >= 0.0 { continue; }
            if shadow { sheet.solid(x, y, 0.0); } else { sheet.set(x, y, 0.60); }
        }
    }
    sheet.image()
}

/// The winter moon, full and ringed; by day a low sun cut with lines.
pub fn orb(s: &Style, night: bool) -> Arc<RenderImage> {
    let n = ORB as i32;
    let mut sheet = Sheet::new(n as usize, n as usize, s.ink, s.dark, s.scale);
    let round = if night { 21.0 } else { 17.0 };
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - ORB / 2.0, y as f32 + 0.5 - ORB / 2.0);
            let far = dx.hypot(dy);
            let turn = dy.atan2(dx) / std::f32::consts::TAU;
            let alpha = if night {
                if far < round {
                    let sea = smooth((cloud((dx + 40.0) / 8.0, (dy + 40.0) / 8.0, 17) - 0.46) * 3.2);
                    let limb = smooth((far - round * 0.55) / (round * 0.45));
                    if far > round - 1.0 { 0.52 } else if order(x, y) < 0.80 - 0.50 * sea - 0.18 * limb { 0.44 } else { 0.17 }
                } else if (far - 31.0).abs() < 0.8 { if order(x, y) < 0.6 { 0.17 } else { 0.0 } }
                else if (far - 43.0).abs() < 0.7 { if order(x, y) < 0.34 { 0.11 } else { 0.0 } }
                else if far > round + 1.6 && far < 29.0 && order(x, y) < 0.22 * (1.0 - (far - round) / 8.0) { 0.12 }
                else { 0.0 }
            } else if far < round - 1.0 {
                // Lines across the disc, as an engraver cuts a pale sun.
                if y % 3 == 0 { 0.30 } else { 0.015 }
            } else if far < round { 0.46 }
            else if (far - 25.0).abs() < 0.7 { if fraction(turn * 24.0) < 0.62 { 0.24 } else { 0.0 } }
            else if (30.0..if (turn * 12.0).round() as i32 % 2 == 0 { 40.0 } else { 35.0 }).contains(&far) && (fraction(turn * 12.0 + 0.5) - 0.5).abs() * far * std::f32::consts::TAU / 12.0 < 0.65 { 0.24 * (1.0 - (far - 30.0) / 14.0) }
            else { 0.0 };
            sheet.set(x as usize, y as usize, alpha);
        }
    }
    sheet.image()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::landscape::{theme::Landscape, world::Land};
    fn style(dark: bool, full: bool) -> Style { Style { land: Land::new(full, 650.0), dark, ink: [255; 3], scale: 1, theme: Landscape::Christmas, words: [300, -360, 150], len: 128 } }
    fn alphas(image: &RenderImage) -> Vec<u8> { image.as_bytes(0).unwrap().chunks(4).map(|c| c[3]).collect() }
    #[test]
    fn the_winter_land_is_as_quiet_as_the_other() {
        for (dark, full) in [(true, true), (false, true), (true, false), (false, false)] {
            let s = style(dark, full);
            let mut ink = 0;
            for layer in 0..engrave::LAYERS {
                for at in -3..3 {
                    let Some(p) = piece(&s, layer, at * TILE, &|_, _| false) else { continue };
                    let all = alphas(&p.image);
                    assert!(all.iter().all(|&v| v <= 140), "{dark} {layer} {at}");
                    ink += all.iter().map(|&v| v as u64).sum::<u64>();
                }
            }
            // Not denser than the usual land by much, so that the words above read as well.
            let usual: u64 = (0..engrave::LAYERS).flat_map(|l| (-3..3).map(move |a| (l, a))).filter_map(|(l, a)| engrave::piece(&s, l, a)).map(|p| alphas(&p.image).iter().map(|&v| v as u64).sum::<u64>()).sum();
            assert!(ink > 10_000 && ink < usual * 8 / 5, "{dark} {full}: {ink} against {usual}");
        }
    }
    #[test]
    fn the_windows_and_the_garland_are_inside_their_drawings() {
        for full in [true, false] {
            for h in super::super::village(full) {
                let (wide, high) = house_size(h);
                for w in windows(h) { assert!(w[0] > 0 && w[1] > 0 && w[0] + w[2] < wide && w[1] + w[3] < high, "{h:?} {w:?}"); }
                if h.chimney { let (x, y) = chimney(h); assert!(x > 2.0 && x < wide as f32 - 2.0 && y >= 0.0, "{h:?} {x} {y}"); }
            }
            let tree = super::super::grand(full);
            let lamps = garland(tree.tall);
            assert!(lamps.len() > 8 && lamps.iter().all(|l| l.0 > 0.0 && l.1 > STAR && l.0 < grand_wide(tree.tall) as f32 - 2.0 && l.1 < tree.tall as f32 - 6.0));
        }
    }
}
