//! Water where the nearest hill would be: a lake or the sea, from its far shore down to the meadow. It is cut in dashes, short and
//! close together far away and long and apart near the eye; what glitters on it and what it gives back are dots of the frame.
use super::{engrave::{Columns, Piece, Sheet, Style, TILE}, theme::Dot, world::{hash, noise}};

/// The line of the far shore, as `d`.
pub fn shore(full: bool) -> f32 { if full { -47.0 } else { -31.0 } }
/// Where a range behind the water stops at a column: at the range in front of it, or at the far shore.
pub fn cut(cols: &Columns, layer: usize, x: i32) -> f32 {
    let line = shore(cols.full);
    if layer == 0 { line.min(cols.top(1, x) - 2.0) } else { line }
}

/// One piece of the water, with the low land of its far side. `hidden` is what floats in front.
pub fn piece(s: &Style, at: i32, hidden: &dyn Fn(f32, f32) -> bool) -> Option<Piece> { open(s, at, true, hidden) }
/// The sea: the same water, with nothing but the line of the horizon at its far side.
pub fn sea(s: &Style, at: i32, hidden: &dyn Fn(f32, f32) -> bool) -> Option<Piece> { open(s, at, false, hidden) }
fn open(s: &Style, at: i32, banked: bool, hidden: &dyn Fn(f32, f32) -> bool) -> Option<Piece> {
    let from = at * TILE;
    let cols = Columns::new(&s.land, from);
    let line = shore(s.land.full) as i32;
    let (top, low) = (line - 8, -2);
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in from..from + TILE {
        let fx = x as f32 + 0.5;
        let (edge, blade) = cols.edge[(x - cols.from) as usize];
        // A bank of trees too far to be told apart.
        let bank = if !banked { 1.0 } else { 1.0 + 5.5 * noise(fx / 46.0, 801) * noise(fx / 7.0, 802) + 1.6 * hash(x.div_euclid(2), 803) * noise(fx / 30.0, 804) };
        for d in top..low {
            let fd = d as f32 + 0.5;
            if fd >= edge - blade || hidden(fx, fd) { continue; }
            let deep = fd - line as f32;
            let alpha = if deep < 0.0 {
                if -deep > bank { continue; }
                if s.dark { 0.20 } else { 0.42 }
            } else {
                // Rows that part as they come nearer.
                let row = (deep.max(0.0) * 2.3).sqrt();
                let first = (((deep - 1.0).max(0.0)) * 2.3).sqrt();
                if row.floor() == first.floor() && deep >= 1.0 { continue; }
                let n = row.floor();
                let long = 5.0 + 3.2 * n;
                if noise(fx / long + n * 5.3, 811 + n as i32) < 0.47 + 0.02 * n { continue; }
                (if s.dark { 0.30 } else { 0.34 }) * (1.0 - 0.035 * n)
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}

/// Dashes of light that come and go on the water between `from` and `to`.
pub fn glitter(dots: &mut Vec<Dot>, t: f32, from: f32, to: f32, full: bool) {
    let (line, tall) = (shore(full), -shore(full) - 9.0);
    for n in 0..150 {
        let own = |salt: i32| hash(n, 820 + salt);
        let x = ((own(0) - 0.5) * 2400.0).round();
        if x < from || x > to { continue; }
        let near = own(1);
        let level = (t * (0.5 + 0.9 * own(2)) + own(3) * 6.3).sin().max(0.0).powi(3);
        if level > 0.04 { dots.push(Dot { x: x + (t * 0.35 + own(4) * 6.3).sin() * 3.0, d: (line + 3.0 + near * tall).round(), size: [(2.0 + 6.0 * near).round(), 1.0], colour: None, level: level * 0.40, round: false }); }
    }
}
/// What a light at `x` over the water leaves on it: a road of dashes that the ripples break, wider near the eye. `width` is how
/// wide the light is.
pub fn mirror(dots: &mut Vec<Dot>, t: f32, x: f32, width: f32, from: f32, colour: Option<u32>, level: f32, seed: i32) {
    if level < 0.02 { return; }
    let rows = ((-7.0 - from) / 3.0) as i32;
    for n in 0..rows {
        let near = n as f32 / rows.max(1) as f32;
        let sway = (t * (1.1 + 0.5 * hash(n, seed)) + hash(n, seed + 1) * 6.3).sin();
        let long = (width * (0.35 + 0.65 * hash(n, seed + 2)) * (0.6 + 0.6 * near) * (0.75 + 0.25 * sway)).max(1.5);
        dots.push(Dot { x: x - long / 2.0 + sway * (1.0 + 2.5 * near), d: (from + n as f32 * 3.0).round(), size: [long, 1.0], colour, level: level * (0.95 - 0.55 * near) * (0.7 + 0.3 * sway), round: false });
    }
}

/// The same lake frozen: a bright bank of snow at its far side, the ice nearly bare, long scratches of skates and a few cracks.
pub fn ice(s: &Style, at: i32, hidden: &dyn Fn(f32, f32) -> bool) -> Option<Piece> {
    let from = at * TILE;
    let cols = Columns::new(&s.land, from);
    let line = shore(s.land.full) as i32;
    let (top, low) = (line - 8, -2);
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in from..from + TILE {
        let fx = x as f32 + 0.5;
        let (edge, _) = cols.edge[(x - cols.from) as usize];
        let bank = 2.0 + 3.4 * noise(fx / 58.0, 821) + 1.4 * noise(fx / 11.0, 822);
        for d in top..low {
            let fd = d as f32 + 0.5;
            if fd >= edge || hidden(fx, fd) { continue; }
            let deep = fd - line as f32;
            let alpha = if deep < 0.0 {
                // Drifts: a line on top and, by day, their shade.
                if -deep > bank { continue; }
                if -deep > bank - 1.0 { 0.42 } else if s.dark { 0.30 * (0.5 + 0.5 * noise(fx / 7.0, 823)) } else if (x + d) % 3 == 0 { 0.16 } else { continue }
            } else if deep < 1.0 { if s.dark { 0.16 } else { 0.34 } } else {
                // Curves of skates that cross each other, and the sheen of the ice in long level strokes.
                let mark = (0..7).any(|n| {
                    let (wide, middle) = (90.0 + 130.0 * hash(n, 824), (hash(n, 825) - 0.5) * 1700.0);
                    let u = (fx - middle) / wide;
                    u.abs() < 1.0 && (deep - 6.0 - 26.0 * hash(n, 826) - 7.0 * (u * 2.2 + n as f32).sin()).abs() < 0.5 && noise(fx / 9.0, 830 + n) > 0.25
                });
                let row = (deep * 1.9).sqrt();
                let sheen = row.floor() != ((deep - 1.0) * 1.9).max(0.0).sqrt().floor() && noise(fx / 24.0 + row.floor() * 4.1, 837) > 0.66;
                if mark { if s.dark { 0.34 } else { 0.32 } } else if sheen { if s.dark { 0.20 } else { 0.22 } } else { continue }
            };
            sheet.set((x - from) as usize, (d - top) as usize, alpha * s.quiet(fx, fd));
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}
