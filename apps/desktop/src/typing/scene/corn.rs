//! Popcorn over the field: a row of grains on its edge that pop under the pointer, and all of them when the message is sent. They land on
//! the edge, in a heap no higher than three, or go past it. No piece knows of another: where it lands is worked out before it leaves.
use super::*;
use crate::landscape::hash;
use std::{f32::consts::TAU, sync::Arc};

pub const LASTS: f32 = 3.6;
/// How long a grain that the pointer popped is in the air, and how many may.
pub const LEAPS: f32 = 1.15;
const MOST: usize = 8;
/// Points from one grain to the next, and the size of a grain and of what comes out of it.
const APART: f32 = 11.0;
const GRAIN: f32 = 11.0;
const CORN: f32 = 25.0;
const WEIGHT: f32 = 1350.0;
/// How many pieces leave at most, whatever the width of the field.
const PIECES: usize = 110;
/// How many drawings of each there are, and how many turns of each drawing.
const KINDS: usize = 4;
const TURNS: usize = 12;

/// The drawings, made once the scene is set and let go with it.
pub struct Sprites { corn: Vec<Arc<RenderImage>>, grain: Arc<RenderImage> }
impl Sprites {
    pub fn new(scale: f32) -> Sprites {
        let made = |side: f32, seed: Option<i32>| {
            let side = (side * scale).round().max(4.0) as u32;
            let whole = image::RgbaImage::from_fn(side, side, |x, y| image::Rgba(pixel(seed, (x as f32 + 0.5) / side as f32 * 2.0 - 1.0, (y as f32 + 0.5) / side as f32 * 2.0 - 1.0, 2.0 / side as f32)));
            let turns = if seed.is_some() { TURNS } else { 6 };
            Arc::new(RenderImage::new((0..turns).map(|n| {
                let mut turned = water::turn(&whole, n as f32 / turns as f32 * if seed.is_some() { TAU } else { TAU / 2.0 }).into_raw();
                crate::face::straight(&mut turned);
                image::Frame::new(image::RgbaImage::from_raw(side, side, turned).expect("the same size"))
            }).collect::<Vec<_>>()))
        };
        Sprites { corn: (0..KINDS as i32).map(|k| made(CORN, Some(k))).collect(), grain: made(GRAIN, None) }
    }
    pub fn all(self) -> Vec<Arc<RenderImage>> { self.corn.into_iter().chain([self.grain]).collect() }
}
/// They are drawn away from the window, which would stop for a moment.
pub(super) fn fetch(scene: &Scene, window: &Window, cx: &mut Context<Room>) {
    if std::mem::replace(&mut scene.0.borrow_mut().pictures.popping, true) { return; }
    let (scale, mine) = (window.scale_factor(), scene.clone());
    cx.spawn(async move |room, cx| {
        let made = cx.background_executor().spawn(async move { Sprites::new(scale) }).await;
        mine.0.borrow_mut().pictures.corn = Some(made);
        let _ = room.update(cx, |_, cx| cx.notify());
    }).detach();
}
/// A point of a drawing between -1 and 1, as BGRA with the colour multiplied by its alpha. Corn is some balls together, a grain an egg.
fn pixel(seed: Option<i32>, x: f32, y: f32, step: f32) -> [u8; 4] {
    let balls: Vec<(f32, f32, f32)> = match seed {
        None => vec![(0.0, 0.0, 0.88)],
        Some(k) => { let count = 5 + k % 2; std::iter::once((0.0, 0.0, 0.44)).chain((0..count).map(|n| { let of = |salt: i32| hash(n + k * 19, salt); let turn = (n as f32 + 0.45 * of(1)) / count as f32 * TAU; let far = 0.42 + 0.10 * of(2); (turn.cos() * far, turn.sin() * far, 0.33 + 0.13 * of(3)) })).collect() }
    };
    let squash = if seed.is_none() { 1.42 } else { 1.0 };
    // The ball nearest to the eye there, and how much of the point is covered.
    let (mut high, mut face, mut cover) = (-1.0f32, (0.0, 0.0, 1.0), 0.0f32);
    for &(cx, cy, r) in &balls {
        let (dx, dy) = ((x - cx) / r, (y * squash - cy) / r);
        let d = dx.hypot(dy);
        cover = cover.max(((1.0 - d) * r / step + 0.5).clamp(0.0, 1.0));
        if d < 1.0 { let up = (1.0 - d * d).sqrt(); if up * r + r * 0.4 > high { high = up * r + r * 0.4; face = (dx, dy, up); } }
    }
    if cover <= 0.0 { return [0; 4]; }
    let light = (0.62 + 0.42 * (-0.45 * face.0 - 0.62 * face.1 + 0.64 * face.2)).clamp(0.42, 1.06);
    // The shade of the corn is warm and light, not grey: over a clear window grey looks like stones.
    let light = if seed.is_some() { [0.78, 0.70, 0.58].map(|low| low + (1.06 - low) * (light - 0.42) / 0.64) } else { [light; 3] };
    let (base, shine) = match seed {
        // The heart of the corn keeps the colour of its skin.
        Some(k) => { let skin = smooth(1.0 - (x * 1.7 - 0.25).hypot(y * 1.7 + 0.2 * (k - 1) as f32) * 1.9); (mix3([252.0, 243.0, 220.0], [226.0, 160.0, 62.0], skin * 0.85), 0.0) }
        None => ([240.0, 164.0, 38.0], (1.0 - (face.0 + 0.35).hypot(face.1 + 0.45) * 2.8).max(0.0)),
    };
    let c = [0, 1, 2].map(|n| ((base[n] * light[n]).min(255.0) + (255.0 - base[n] * light[n]).max(0.0) * shine * 0.8) * cover);
    [c[2] as u8, c[1] as u8, c[0] as u8, (cover * 255.0) as u8]
}
fn smooth(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { [0, 1, 2].map(|n| a[n] + (b[n] - a[n]) * t) }

/// The grains on the edge: how many, and where each is.
fn grains(wide: f32) -> usize { (((wide - 28.0) / APART) as usize).min(PIECES) }
fn grain(n: usize, wide: f32) -> (f32, f32) {
    let left = (wide - (grains(wide).max(1) - 1) as f32 * APART) / 2.0;
    (left + n as f32 * APART + (hash(n as i32, 41) - 0.5) * 5.0, -GRAIN * 0.30 - 1.6 * hash(n as i32, 42))
}
/// The pointer over the edge pops the grain under it. Says whether it did.
pub fn touch(s: &mut Live, at: Point<Pixels>, wide: f32) -> bool {
    let (x, y) = (f32::from(at.x), f32::from(at.y));
    if !(-18.0..8.0).contains(&y) || s.popped.len() >= MOST { return false; }
    let Some(n) = (0..grains(wide)).find(|&n| (grain(n, wide).0 - x).abs() < 6.0) else { return false };
    if s.popped.iter().any(|p| p.0 == n || since(p.1) < 0.09) { return false; }
    s.popped.push((n, Instant::now()));
    true
}

/// A piece in the air: from where, when and how fast it leaves, and where it stays if it falls on the edge.
#[derive(Clone, Copy, Debug)]
pub struct Piece { from: f32, leaves: f32, v: (f32, f32), spin: f32, lands: Option<(f32, f32)>, goes: f32 }
/// All those of a field so wide. The heap grows by columns, in the order in which they land.
pub fn pieces(wide: f32, seed: i32) -> Vec<Piece> {
    let count = grains(wide);
    let all = if count == 0 { 0 } else { PIECES.min(count * 2) };
    let mut out: Vec<Piece> = (0..all).map(|n| {
        let of = |salt: i32| hash(n as i32 + seed * 71, salt);
        let from = grain(n % count, wide).0;
        // First a few, then almost all at once.
        Piece { from, leaves: 0.10 + 1.15 * (0.5 + 0.5 * (of(1) * 2.0 - 1.0).powi(3)), v: ((of(2) - 0.5) * 210.0, 330.0 + 330.0 * of(3)), spin: (of(4) - 0.5) * 2.6, lands: None, goes: 2.55 + 0.75 * of(5) }
    }).collect();
    out.sort_by(|a, b| (a.leaves + 2.0 * a.v.1 / WEIGHT).total_cmp(&(b.leaves + 2.0 * b.v.1 / WEIGHT)));
    let mut heap = vec![0u8; (wide / (CORN * 0.62)).ceil() as usize + 1];
    for p in &mut out {
        let x = p.from + p.v.0 * 2.0 * p.v.1 / WEIGHT;
        if !(10.0..wide - 10.0).contains(&x) { continue; }
        let column = (x / (CORN * 0.62)) as usize;
        if heap[column] >= 3 { continue; }
        let up = CORN * 0.40 + heap[column] as f32 * CORN * 0.46;
        heap[column] += 1;
        // When it comes down to the height it stays at.
        p.lands = Some((p.leaves + (p.v.1 + (p.v.1 * p.v.1 - 2.0 * WEIGHT * up).max(0.0).sqrt()) / WEIGHT, up));
    }
    out
}
impl Piece {
    /// Where its middle is `t` seconds into the show, up from the edge; how turned, how big and how much of it is seen.
    pub fn at(&self, t: f32) -> Option<(f32, f32, f32, f32, f32)> {
        let air = t - self.leaves;
        if air < 0.0 { return None; }
        let grown = ease_out((air / 0.12).min(1.0)) * 0.55 + 0.45;
        if let Some((when, up)) = self.lands && t >= when {
            // A hop, and it stays until it goes.
            let (since, gone) = (t - when, ((t - self.goes) / 0.28).clamp(0.0, 1.0));
            if gone >= 1.0 { return None; }
            let hop = (since * 13.0).sin().abs() * 7.0 * (-since * 7.0).exp();
            return Some((self.from + self.v.0 * (when - self.leaves), up + hop, self.spin * (when - self.leaves), 1.0 - gone, 1.0));
        }
        let up = self.v.1 * air - WEIGHT * air * air / 2.0;
        let seen = 1.0 - ((-up - 60.0) / 130.0).clamp(0.0, 1.0);
        (seen > 0.0).then(|| (self.from + self.v.0 * air, up, self.spin * air, grown, seen))
    }
}

pub(super) fn under(_: &Live, pen: &Pen, _: f32, show: Option<f32>, window: &mut Window, _: &mut App) {
    // The heat under them, while they pop.
    let Some(t) = show else { return };
    let warm = ease_out((t / 0.3).min(1.0)) * (1.0 - ease_in_out(((t - 1.3) / 1.3).clamp(0.0, 1.0)));
    if warm <= 0.0 { return; }
    let glow = pen.tone(0xF26A21, 0xFFA45C).opacity(warm * (0.50 + 0.05 * (t * 17.0).sin()));
    window.paint_quad(fill(pen.field, linear_gradient(0.0, linear_color_stop(glow, 0.0), linear_color_stop(glow.opacity(0.0), 0.85))).corner_radii(px(pen.radius)));
}
pub(super) fn over(s: &Live, pen: &Pen, set: f32, show: Option<f32>, window: &mut Window, _: &mut App) {
    let Some(sprites) = &s.pictures.corn else { return };
    let (wide, _) = pen.size();
    let mut put = |x: f32, up: f32, turns: f32, side: f32, seen: f32, what: Option<usize>| {
        let (image, count) = match what { Some(k) => (&sprites.corn[k % KINDS], TURNS), None => (&sprites.grain, 6) };
        // A picture cannot be seen through: what goes gets smaller.
        let side = px(side * seen);
        if side < px(0.5) { return; }
        let at = Bounds::centered_at(pen.field.origin + point(px(x), px(-up)), size(side, side));
        let _ = window.paint_image(at, at, Corners::default(), image.clone(), (turns.rem_euclid(1.0) * count as f32) as usize % count, false);
    };
    let popping = show.map(|t| (t, pieces(wide, s.show.as_ref().map_or(0, |s| s.seed))));
    // The grains that are still there: those whose turn has not come.
    let set = if show.is_some() { 1.0 } else { set };
    let count = grains(wide);
    for n in 0..count {
        if s.popped.iter().any(|p| p.0 == n) { continue; }
        let (x, y) = grain(n, wide);
        if let Some((t, all)) = &popping && all.iter().any(|p| (p.from - x).abs() < 0.01 && p.leaves <= *t) { continue; }
        // They fall into their row, from the left.
        let come = ((set * 1.6 - n as f32 / count as f32 * 0.6).clamp(0.0, 1.0)).powi(2);
        let shake = popping.as_ref().map_or(0.0, |(t, _)| (t * 60.0 + n as f32 * 2.0).sin() * 0.8 * (t * 3.0).min(1.0));
        put(x + shake, -y + (1.0 - come) * 26.0, hash(n as i32, 43), GRAIN, come, None);
    }
    for (n, at) in &s.popped {
        let of = |salt: i32| hash(*n as i32, salt);
        let one = Piece { from: grain(*n, wide).0, leaves: 0.0, v: ((of(44) - 0.5) * 150.0, 300.0 + 140.0 * of(45)), spin: 1.4 * (of(46) - 0.5), lands: None, goes: 9.0 };
        if let Some((x, up, turn, big, seen)) = one.at(since(*at)) { put(x, up, turn, CORN * big, seen * set, Some(*n)); }
    }
    if let Some((t, all)) = popping { for (n, p) in all.iter().enumerate() { if let Some((x, up, turn, big, seen)) = p.at(t) { put(x, up, turn, CORN * big, seen, Some(n)); } } }
}
