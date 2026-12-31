//! The field as a pane of glass: it cracks as «sin errores» is written, once more with each click, and on sending it breaks. The pieces
//! take the letters with them, and the field is whole behind.
use super::*;
use crate::landscape::hash;
use gpui_component::input::TextareaState;
use std::f32::consts::TAU;

pub const LASTS: f32 = 1.9;
/// How long a crack takes to open, and how many fit.
pub const OPENS: f32 = 0.22;
pub const MOST: usize = 5;
/// A letter that was sent and the top left of its place in the field.
pub struct Letter { pub what: SharedString, pub at: (f32, f32), pub high: f32 }
type P = (f32, f32);

/// The letters of the field as they are, no more than those of a short message.
pub fn letters(state: &TextareaState, field: Bounds<Pixels>) -> Vec<Letter> {
    let words = state.value();
    words.char_indices().filter(|(_, c)| !c.is_whitespace()).take(LONGEST).filter_map(|(n, c)| {
        let b = state.range_to_bounds(&(n..n + c.len_utf8()))?;
        let at = b.origin - field.origin;
        field.contains(&b.center()).then(|| Letter { what: c.to_string().into(), at: (at.x.into(), at.y.into()), high: b.size.height.into() })
    }).collect()
}

/// The lines of a crack: its rays, broken here and there, and the threads between them. `open` is how far it has gone.
pub fn crack((x, y): P, seed: i32, open: f32) -> (Vec<Vec<P>>, Vec<Vec<P>>) {
    let of = |n: i32, salt: i32| hash(n + seed * 53, salt);
    let count = 9 + (of(0, 1) * 4.0) as i32;
    // Where a ray is at each of its joints.
    let ray = |n: i32| -> Vec<(f32, f32, f32)> {
        let n = n.rem_euclid(count);
        let long = (34.0 + 92.0 * of(n, 2).powi(2)) * open;
        (0..=5).map(|k| {
            let far = long * k as f32 / 5.0;
            let turn = (n as f32 + 0.62 * (of(n, 3) - 0.5)) / count as f32 * TAU + if k > 0 { 0.16 * (of(n * 7 + k, 4) - 0.5) } else { 0.0 };
            (x + turn.cos() * far, y + turn.sin() * far, far)
        }).collect()
    };
    let rays: Vec<Vec<_>> = (0..count).map(ray).collect();
    let on = |n: i32, far: f32| -> Option<P> {
        let ray = &rays[n.rem_euclid(count) as usize];
        let k = ray.windows(2).position(|w| (w[0].2..=w[1].2).contains(&far))?;
        let t = (far - ray[k].2) / (ray[k + 1].2 - ray[k].2).max(0.01);
        Some((ray[k].0 + (ray[k + 1].0 - ray[k].0) * t, ray[k].1 + (ray[k + 1].1 - ray[k].1) * t))
    };
    let mut threads = vec![];
    for (ring, far) in [7.0f32, 16.0, 28.0, 43.0].into_iter().enumerate() {
        for n in 0..count {
            if of(n + ring as i32 * 31, 5) < 0.16 + 0.14 * ring as f32 { continue; }
            let away = |k: i32| far * open * (0.86 + 0.28 * of(k.rem_euclid(count) + ring as i32 * 17, 6));
            if let (Some(a), Some(b)) = (on(n, away(n)), on(n + 1, away(n + 1))) { threads.push(vec![a, b]); }
        }
    }
    (rays.into_iter().map(|r| r.into_iter().map(|p| (p.0, p.1)).collect()).collect(), threads)
}
/// Whether a point is on the pane, whose corners are round.
fn within((x, y): P, (w, h): (f32, f32), r: f32) -> bool {
    let (dx, dy) = (((x - w / 2.0).abs() - w / 2.0 + r).max(0.0), ((y - h / 2.0).abs() - h / 2.0 + r).max(0.0));
    x >= 0.0 && y >= 0.0 && x <= w && y <= h && dx.hypot(dy) <= r
}
fn lines(all: &[Vec<P>], wide: f32, colour: Hsla, pen: &Pen, window: &mut Window) {
    let mut path = PathBuilder::stroke(px(wide));
    let mut any = false;
    for line in all { for pair in line.windows(2) {
        if !within(pair[0], pen.size(), pen.radius) || !within(pair[1], pen.size(), pen.radius) { continue; }
        for (n, p) in pair.iter().enumerate() { let at = pen.field.origin + point(px(p.0), px(p.1)); if n == 0 { path.move_to(at) } else { path.line_to(at) } }
        any = true;
    } }
    if any && let Ok(path) = path.build() { window.paint_path(path, colour); }
}

/// The first crack comes by itself, away from the words; the others are of the pointer.
pub(super) fn under(s: &Live, pen: &Pen, set: f32, show: Option<f32>, window: &mut Window, _: &mut App) {
    if show.is_some() || set <= 0.0 { return; }
    let (w, h) = pen.size();
    let own = [(0.80, 0.24, 11, 0.0), (0.56, 0.62, 23, 0.35)].map(|(x, y, seed, late)| ((x * w, y * h), seed, ((set - late) / (1.0 - late)).clamp(0.0, 1.0)));
    let hits = s.hits.iter().enumerate().map(|(n, h)| ((h.0, h.1), 40 + n as i32, if pen.still { 1.0 } else { ease_out((since(h.2) / OPENS).min(1.0)) }));
    let (mut rays, mut threads) = (vec![], vec![]);
    for (at, seed, open) in own.into_iter().chain(hits) { if open > 0.0 { let (a, b) = crack(at, seed, open); rays.extend(a); threads.extend(b); } }
    // A soft edge of light under a fine line, as a crack has.
    let ink = pen.tone(0xCDEFFA, 0x4E7F92);
    lines(&rays, 2.4, ink.opacity(0.10 * set), pen, window);
    lines(&threads, 0.8, ink.opacity(0.34 * set), pen, window);
    lines(&rays, 0.9, ink.opacity(0.62 * set), pen, window);
}

/// A piece of the broken pane: its three or four corners.
type Piece = Vec<P>;
/// The pane in pieces: a net whose knots are moved a little, some of its cells whole and the others cut in two.
pub fn pieces((w, h): (f32, f32), r: f32, seed: i32) -> Vec<Piece> {
    let (columns, rows) = (((w / 46.0).round() as i32).clamp(4, 18), ((h / 30.0).round() as i32).clamp(2, 6));
    let knot = |x: i32, y: i32| {
        let of = |salt: i32| hash(x * 37 + y * 101 + seed, salt) - 0.5;
        let (dx, dy) = (if x > 0 && x < columns { of(1) * 0.86 } else { 0.0 }, if y > 0 && y < rows { of(2) * 0.80 } else { 0.0 });
        let (x, y) = ((x as f32 + dx) * w / columns as f32, (y as f32 + dy) * h / rows as f32);
        // The corners of the pane are round.
        let (mx, my) = (x.clamp(r, w - r), y.clamp(r.min(h / 2.0), h - r.min(h / 2.0)));
        let far = (x - mx).hypot(y - my);
        if far <= r { (x, y) } else { (mx + (x - mx) * r / far, my + (y - my) * r / far) }
    };
    (0..rows).flat_map(|y| (0..columns).flat_map(move |x| {
        let [a, b, c, d] = [knot(x, y), knot(x + 1, y), knot(x + 1, y + 1), knot(x, y + 1)];
        match (hash(x * 13 + y * 7 + seed, 3) * 10.0) as i32 { 0..4 => vec![vec![a, b, c], vec![a, c, d]], 4..8 => vec![vec![a, b, d], vec![b, c, d]], _ => vec![vec![a, b, c, d]] }
    })).collect()
}
fn middle(p: &Piece) -> P { let n = p.len() as f32; (p.iter().map(|p| p.0).sum::<f32>() / n, p.iter().map(|p| p.1).sum::<f32>() / n) }
/// How fast the break goes over the pane, in points per second, and how long before it falls a piece is seen cracked.
const RUNS: f32 = 1500.0;
const CRACKS: f32 = 0.10;
/// Until when the letters may be where they were, over what the field says when it is empty.
pub const COVERS: f32 = 0.55;
/// How a piece has gone `t` seconds after the blow at `from`: how far, how turned, how flat it is seen and how much of it.
struct Fall { by: P, turn: f32, flat: f32, seen: f32 }
fn fall(at: P, from: P, n: i32, t: f32) -> Option<Fall> {
    let (dx, dy) = (at.0 - from.0, at.1 - from.1);
    let far = dx.hypot(dy);
    let t = t - far / RUNS;
    if t <= 0.0 { return Some(Fall { by: (0.0, 0.0), turn: 0.0, flat: 1.0, seen: 1.0 }); }
    let of = |salt: i32| hash(n, salt);
    let push = 190.0 / (1.0 + far / 130.0);
    let (vx, vy) = (dx / far.max(1.0) * push + (of(11) - 0.5) * 90.0, -40.0 - 150.0 * of(12) + dy / far.max(1.0) * push * 0.4);
    let life = 1.0 + 0.3 * of(13);
    let seen = 1.0 - ((t - life * 0.62) / (life * 0.38)).clamp(0.0, 1.0);
    (seen > 0.0).then(|| Fall { by: (vx * t, vy * t + 760.0 * t * t), turn: (of(14) - 0.5) * 9.0 * t, flat: ((of(15) * 7.0 + 1.5) * t).cos(), seen })
}

pub(super) fn over(s: &Live, pen: &Pen, _: f32, show: Option<f32>, window: &mut Window, cx: &mut App) {
    let (Some(t), Some(show)) = (show, s.show.as_ref()) else { return };
    let field = show.from.unwrap_or(pen.field);
    let (w, h) = (f32::from(field.size.width), f32::from(field.size.height));
    // The blow is on the button that sends.
    let from = (w - 22.0, h - 22.0);
    let to = |p: P| field.origin + point(px(p.0), px(p.1));
    let all: Vec<(Piece, P, Fall)> = pieces((w, h), pen.radius, show.seed).into_iter().enumerate().filter_map(|(n, p)| { let m = middle(&p); fall(m, from, n as i32 + show.seed, t).map(|f| (p, m, f)) }).collect();
    // It is seen through: a path for each of the lights it catches, one for the edges that face the light and one for the others.
    let clear = pen.tone(0xDDF4FC, 0xFFFFFF);
    let tones = if pen.dark { [0.05, 0.13, 0.34] } else { [0.30, 0.62, 0.92] }.map(|k| clear.opacity(k));
    let (mut fills, mut any) = ([(); 3].map(|_| PathBuilder::fill()), [false; 3]);
    let (mut bright, mut dim) = (PathBuilder::stroke(px(1.1)), PathBuilder::stroke(px(0.7)));
    let mut edged = [false; 2];
    for (n, (piece, mid, f)) in all.iter().enumerate() {
        let whole = f.by == (0.0, 0.0);
        if whole && (mid.0 - from.0).hypot(mid.1 - from.1) > RUNS * (t + CRACKS) { continue; }
        let (sin, cos) = f.turn.sin_cos();
        // It gets smaller as it goes, instead of clearer: a path has only one colour.
        let corners: Vec<P> = piece.iter().map(|p| {
            let (x, y) = ((p.0 - mid.0) * f.seen, (p.1 - mid.1) * f.seen * f.flat);
            (mid.0 + f.by.0 + x * cos - y * sin, mid.1 + f.by.1 + x * sin + y * cos)
        }).collect();
        if !whole {
            let tone = (n + usize::from(f.flat < 0.0)) % 3;
            any[tone] = true;
            for (k, p) in corners.iter().enumerate() { if k == 0 { fills[tone].move_to(to(*p)) } else { fills[tone].line_to(to(*p)) } }
            fills[tone].close();
        }
        let now = middle(&corners);
        for (k, a) in corners.iter().enumerate() {
            let b = corners[(k + 1) % corners.len()];
            // The light comes from the top left.
            let lit = !whole && (a.0 + b.0) / 2.0 - now.0 + ((a.1 + b.1) / 2.0 - now.1) * 1.4 < 0.0;
            let path = if lit { &mut bright } else { &mut dim };
            path.move_to(to(*a));
            path.line_to(to(b));
            edged[usize::from(lit)] = true;
        }
    }
    for (n, path) in fills.into_iter().enumerate() { if any[n] && let Ok(path) = path.build() { window.paint_path(path, tones[n]); } }
    let edge = pen.tone(0xE6F8FF, 0x5F93A8);
    for (path, any, much) in [(dim, edged[0], if pen.dark { 0.20 } else { 0.34 }), (bright, edged[1], if pen.dark { 0.78 } else { 0.72 })] { if any && let Ok(path) = path.build() { window.paint_path(path, edge.opacity(much)); } }
    // Each letter goes with the piece it was on.
    let font = window.text_style().font();
    for (n, letter) in show.letters.iter().enumerate() {
        let Some((_, _, f)) = all.iter().min_by(|a, b| { let d = |m: P| (m.0 - letter.at.0).hypot(m.1 - letter.at.1); d(a.1).total_cmp(&d(b.1)) }) else { break };
        // Its piece may have gone already.
        let own = fall(letter.at, from, n as i32 / 3 + show.seed, t);
        let seen = own.map_or(0.0, |o| o.seen).min(f.seen);
        if seen <= 0.02 { continue; }
        let run = TextRun { len: letter.what.len(), font: font.clone(), color: pen.look.ink.opacity(seen), background_color: None, underline: None, strikethrough: None };
        let line = window.text_system().shape_line(letter.what.clone(), LETTER, &[run], None);
        let _ = line.paint(to((letter.at.0 + f.by.0, letter.at.1 + f.by.1)), px(letter.high), TextAlign::Left, None, window, cx);
    }
}
#[cfg(test)]
pub fn left(t: f32, size: (f32, f32)) -> usize { pieces(size, 20.0, 5).iter().enumerate().filter(|(n, p)| fall(middle(p), (size.0 - 22.0, size.1 - 22.0), *n as i32 + 5, t).is_some()).count() }
