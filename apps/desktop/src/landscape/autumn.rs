//! Autumn: the same woods turned to rust and amber. An old oak drops its leaves on the grass, a stag and a doe graze by it and look
//! up now and then, there are bales in the field and, every so often, geese go over in a V. A click shakes the oak or calls the deer.
use super::{engrave::{self, Piece, Sheet, Style, order}, foliage::{self, Dress, Drift, Old, Tone, tone}, pet::rod, theme::{Cast, Put, Theme, Touched}, world::{Kind, Land, Tree, Tuft, hash}};
use gpui::RenderImage;
use std::sync::Arc;

pub struct Autumn;
/// Leaves, from the darkest to the lightest: rust, copper and amber.
const LEAVES: [Tone; 3] = [(0xB9553A, 0x9A4127), (0xDB8347, 0xBE6527), (0xEFB662, 0xCB9030)];
const STRAW: Tone = (0xE2BC76, 0xB3893C);

fn oak(full: bool) -> Old { if full { Old { x: -186.0, root: -4.0, tall: 122.0, seed: 8, lean: 0.08 } } else { Old { x: -112.0, root: -4.0, tall: 72.0, seed: 8, lean: 0.08 } } }
/// The deer: the middle, whether it has antlers and whether it looks left.
const HERD: [(f32, bool, bool); 2] = [(-66.0, true, true), (-34.0, false, false)];
const ALONE: [(f32, bool, bool); 1] = [(-46.0, true, true)];
fn herd(full: bool) -> &'static [(f32, bool, bool)] { if full { &HERD } else { &ALONE } }
/// The bales: the middle and how big.
const BALES: [(f32, f32); 5] = [(206.0, 11.0), (236.0, 11.0), (221.0, 11.0), (292.0, 9.0), (-418.0, 9.0)];
const BALE: [(f32, f32); 1] = [(128.0, 9.0)];
fn bales(full: bool) -> &'static [(f32, f32)] { if full { &BALES } else { &BALE } }
fn bale_root(full: bool, n: usize) -> f32 { if full && n == 2 { -23.0 } else { -4.0 } }

fn woods(land: &Land, from: f32, to: f32) -> Vec<Tree> {
    let o = oak(land.full);
    let mut clear = vec![(o.x, o.tall * 0.42)];
    clear.extend(herd(land.full).iter().map(|h| (h.0, 18.0)));
    clear.extend(bales(land.full).iter().map(|b| (b.0, b.1 + 3.0)));
    foliage::woods(land, from, to, &clear, |t, own| if own < 0.52 { foliage::into(t, Kind::Round) } else if own < 0.62 { foliage::into(t, Kind::Bare) })
}

const TREE: u16 = 0;
const BALED: u16 = 10;
const DEER: u16 = 40;
const GOOSE: u16 = 60;
/// What a deer does: grazes, chews with its head half way, or looks up.
const LOOKS: f32 = 3.4;
fn pose(n: usize, t: f32, ago: Option<f32>) -> u16 {
    if ago.is_some_and(|a| a < LOOKS) { return 2; }
    let at = (t + 11.0 * n as f32).rem_euclid(17.0);
    if at < 5.0 { 2 } else if at < 5.5 || at > 16.5 { 1 } else { 0 }
}
const DEER_SIZE: (i32, i32) = (34, 34);
fn deer(s: &Style, pose: u16, stag: bool, left: bool) -> Arc<RenderImage> {
    let (wide, tall) = DEER_SIZE;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    // Looking right, from the ground up. The neck turns at the chest.
    let (chest, head, nose) = ((4.5, 14.0), [(11.5, 5.0), (13.0, 13.0), (9.0, 21.5)][pose as usize], [(12.6, 1.6), (15.4, 10.6), (13.0, 20.4)][pose as usize]);
    let shape = |p: (f32, f32)| {
        let body = rod(p, (-6.0, 13.0), (3.6, 13.0), 3.5).min(rod(p, (-7.4, 13.8), (-6.0, 12.6), 3.0));
        let neck = rod(p, chest, head, 1.7);
        let skull = rod(p, head, nose, 1.25).min(rod(p, (head.0 - 0.8, head.1 + 0.8), (head.0 - 2.8, head.1 + 2.2), 0.7));
        let legs = [(-7.6, -8.4, 11.0), (-5.4, -4.8, 10.5), (2.8, 2.4, 10.5), (4.8, 5.6, 11.0)].iter().map(|l: &(f32, f32, f32)| rod(p, (l.0, l.2), (l.1, 0.6), 0.75)).fold(9.0, f32::min);
        let tail = rod(p, (-10.0, 15.2), (-11.0, 13.4), 0.9);
        let mut all = body.min(neck).min(skull).min(legs).min(tail);
        if stag {
            for side in [-1.4f32, 1.2] {
                let (a, b) = ((head.0 - 0.4, head.1 + 1.0), (head.0 - 1.6 + side * 2.0, head.1 + 7.4));
                let m = ((a.0 + b.0) / 2.0 + side, (a.1 + b.1) / 2.0);
                all = all.min(rod(p, a, m, 0.5)).min(rod(p, m, b, 0.5)).min(rod(p, m, (m.0 + side * 1.6 + 0.6, m.1 + 2.6), 0.5));
            }
        }
        all
    };
    for y in 0..tall {
        for x in 0..wide {
            let across = x as f32 + 0.5 - wide as f32 / 2.0;
            let p = (if left { -across } else { across }, tall as f32 - y as f32 - 0.5);
            if shape(p) >= 0.0 { continue; }
            let edge = shape((p.0, p.1 + 1.0)) >= 0.0 || shape((p.0 + if left { -1.0 } else { 1.0 }, p.1)) >= 0.0;
            // Light along its back, and a pale spot under the tail.
            let alpha = if s.dark { if edge { 0.78 } else if order(x, y) < 0.5 { 0.44 } else { 0.28 } } else if edge { 0.84 } else if order(x, y) < 0.6 { 0.70 } else { 0.52 };
            if p.0 < -9.0 && p.1 > 11.0 && s.dark { sheet.set(x as usize, y as usize, 0.92); } else { sheet.set(x as usize, y as usize, alpha); }
        }
    }
    sheet.image()
}
/// A round bale seen from its end: straw rolled up.
fn bale(s: &Style, r: f32) -> Arc<RenderImage> {
    let n = (r * 2.0) as i32 + 2;
    let mut sheet = Sheet::new(n as usize, n as usize, s.ink, s.dark, s.scale);
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - n as f32 / 2.0, y as f32 + 0.5 - n as f32 / 2.0);
            let far = dx.hypot(dy) + 0.7 * (hash(x * 31 + y, 1021) - 0.5);
            if far > r { continue; }
            let roll = (far / 2.6 - dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0);
            let lit = 0.5 + (dx - dy) / r * 0.35;
            let alpha = if far > r - 1.1 { 0.80 } else if roll < 0.42 { 0.34 + 0.44 * lit } else if order(x, y) < 0.4 { 0.28 } else { 0.14 };
            sheet.tint(x as usize, y as usize, tone(STRAW, s.dark), alpha);
        }
    }
    sheet.image()
}

/// The geese: every so often, and how far across they are, from 0 to 1.
const EVERY: f32 = 71.0;
const TAKES: f32 = 34.0;
fn geese(t: f32) -> Option<f32> { let at = (t - 9.0).rem_euclid(EVERY) / TAKES; (t > 9.0 && at < 1.0).then_some(at) }

impl Theme for Autumn {
    fn key(&self) -> &'static str { "autumn" }
    fn title(&self) -> &'static str { mark!("Otoño") }
    fn view(&self) -> f32 { -122.0 }
    fn sinks(&self) -> f32 { 20.0 }
    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        let (from, to, full) = ((at * engrave::TILE) as f32 - 40.0, ((at + 1) * engrave::TILE) as f32 + 40.0, s.land.full);
        let tree = oak(full).hides(true);
        foliage::piece(s, layer, at, &woods(&s.land, from, to), &|x, d| tree(x, d) || bales(full).iter().enumerate().any(|(n, b)| (x - b.0).hypot(d - bale_root(full, n) + b.1) < b.1) || herd(full).iter().any(|h| (x - h.0).abs() < 9.0 && (-21.0..-13.0).contains(&d)))
    }
    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { woods(land, from, to) }
    fn tree(&self, s: &Style, t: &Tree) -> Arc<RenderImage> { foliage::crown(s, t, &LEAVES) }
    /// Dry grass, higher.
    fn tufts(&self, land: &Land, from: f32, to: f32) -> Vec<Tuft> { land.tufts(from, to) }
    fn prop(&self, s: &Style, n: u16) -> Arc<RenderImage> {
        match n {
            TREE => foliage::old(s, &oak(s.land.full), &Dress::Leaves(&LEAVES, 0.62)),
            n if n >= GOOSE => engrave::bird(s, (n - GOOSE) as usize),
            n if n >= DEER => { let n = n - DEER; deer(s, n % 3, n / 3 % 2 == 1, n / 6 == 1) }
            n => bale(s, (n - BALED) as f32),
        }
    }
    fn touched(&self, land: &Land, x: f32, d: f32) -> Option<u16> {
        if let Some(n) = herd(land.full).iter().position(|h| (x - h.0).abs() < 15.0 && (-34.0..0.0).contains(&d)) { return Some(DEER + n as u16); }
        oak(land.full).under(x, d).then_some(TREE)
    }
    fn busy(&self, t: f32, touched: &Touched) -> bool { touched.values().any(|&(_, when)| t - when < 3.0) }

    fn cast(&self, c: &mut Cast) {
        let (t, still, dark, full) = (c.t, c.still, c.style.dark, c.style.land.full);
        let ago = |n: u16| c.touched.get(&n).map(|&(_, when)| t - when).filter(|a| !still && *a >= 0.0);
        let shaken = ago(TREE).filter(|a| *a < foliage::SHAKES);
        let poses: Vec<u16> = herd(full).iter().enumerate().map(|(n, _)| if still { [2, 0][n % 2] } else { pose(n, t, ago(DEER + n as u16)) }).collect();
        for (n, b) in bales(full).iter().enumerate() {
            let size = b.1 * 2.0 + 2.0;
            c.shots.stands.push(Put::whole((c.prop)(BALED + b.1 as u16), b.0 - size / 2.0, bale_root(full, n) - size + 1.0, size, size));
        }
        let tree = oak(full);
        c.shots.stands.push(tree.put((c.prop)(TREE)));
        for (&(x, stag, left), pose) in herd(full).iter().zip(poses) {
            let (w, h) = (DEER_SIZE.0 as f32, DEER_SIZE.1 as f32);
            c.shots.stands.push(Put::whole((c.prop)(DEER + pose + 3 * u16::from(stag) + 6 * u16::from(left)), x - w / 2.0, -4.0 - h, w, h));
        }
        foliage::shed(c, &tree, 20, 3.0, &LEAVES, shaken);
        foliage::falling(c, &Drift { count: if full { 104 } else { 60 }, speed: 17.0, sway: 12.0, aside: 170.0, size: 3.0, level: if dark { 0.70 } else { 0.76 } }, &LEAVES);

        // The geese, one behind another at both sides of the first.
        if let Some(at) = if still { Some(0.24) } else { geese(t) } {
            let wide = c.to - c.from + 260.0;
            let way = c.to + 130.0 - wide * at;
            for n in 0..11i32 {
                let (row, side) = ((n + 1) / 2, if n % 2 == 0 { 1.0 } else { -1.0 });
                let own = hash(n, 1031);
                let (x, d) = (way + 15.0 * row as f32 + 3.0 * (t * 0.7 + own * 6.3).sin(), c.top * 0.84 - 26.0 * at + side * 7.5 * row as f32 + 2.0 * (t * 0.9 + own * 9.0).sin());
                let [w, h] = engrave::BIRD;
                if x < c.from + 30.0 || x > c.to - 30.0 { continue; }
                let beat = if still { n as u16 % 3 } else { [0, 1, 2, 1][((t * 5.0 + own * 4.0) as usize) % 4] };
                c.shots.sky.push(Put::whole((c.prop)(GOOSE + beat), x - w / 2.0, d - h / 2.0, w, h));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_deer_graze_look_up_now_and_then_and_when_they_are_called() {
        let up = (0..1700).filter(|&n| pose(0, n as f32 * 0.1, None) == 2).count();
        assert!((300..700).contains(&up));
        assert_eq!(pose(0, 9.0, Some(0.5)), 2);
        let land = Land::new(true, 650.0);
        assert_eq!((Autumn.touched(&land, -66.0, -12.0), Autumn.touched(&land, -186.0, -80.0), Autumn.touched(&land, 40.0, -12.0)), (Some(DEER), Some(TREE), None));
    }
    #[test]
    fn the_geese_come_and_go() {
        assert!(geese(0.0).is_none() && geese(10.0).is_some() && geese(50.0).is_none() && geese(82.0).is_some());
    }
    #[test]
    fn everything_has_its_own_ground() {
        for full in [true, false] {
            let all = woods(&Land::new(full, 650.0), -900.0, 900.0);
            for (x, room) in bales(full).iter().map(|b| (b.0, b.1)).chain(herd(full).iter().map(|h| (h.0, 14.0))) { assert!(all.iter().all(|t| (t.x - x).abs() > room)); }
        }
    }
}
