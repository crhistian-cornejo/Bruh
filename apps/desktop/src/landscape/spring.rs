//! Spring: the usual land in flower. Groves of blossom among the pines, an old cherry tree that lets its petals go, flowers in the
//! grass with butterflies over them by day, and a child that flies a kite. A click on the tree shakes it; on the child, the kite dances.
use super::{engrave::{self, Piece, Sheet, Style, TUFT}, foliage::{self, Dress, Drift, Old, Tone, tone}, newyear::art as people, theme::{Cast, Dot, Put, Theme, Touched}, world::{Kind, Land, Tree, Tuft, hash, smooth}};
use gpui::RenderImage;
use std::{f32::consts::{PI, TAU}, sync::Arc};

pub struct Spring;
/// Blossom, from its shade to its light.
const BLOSSOM: [Tone; 3] = [(0xD9849F, 0xB85A7C), (0xEFA3B8, 0xCB7391), (0xFAD0DA, 0xDC95AB)];
/// The flowers of the grass: poppy, buttercup, violet and daisy.
const FLOWERS: [Tone; 4] = [(0xF08C74, 0xC2553B), (0xF3CB6B, 0xBC8A1C), (0xB7A5EE, 0x7A64BE), (0xF6E9E4, 0xA98F86)];
const KITE: [Tone; 2] = [(0xEE7F68, 0xC04F38), (0xF5CE78, 0xCB9425)];

fn cherry(full: bool) -> Old { if full { Old { x: 176.0, root: -4.0, tall: 118.0, seed: 3, lean: -0.10 } } else { Old { x: 112.0, root: -4.0, tall: 70.0, seed: 3, lean: -0.10 } } }
/// The child and, over it, where its kite flies.
fn child(full: bool) -> (f32, f32) { if full { (-262.0, -5.0) } else { (-128.0, -5.0) } }
fn woods(land: &Land, from: f32, to: f32) -> Vec<Tree> {
    let c = cherry(land.full);
    foliage::woods(land, from, to, &[(c.x, c.tall * 0.42), (child(land.full).0, 9.0)], |t, own| if own < 0.46 { foliage::into(t, Kind::Round) })
}
/// The kite now: it draws eights in the sky, and faster ones for a while after a click.
fn kite(full: bool, top: f32, t: f32, ago: Option<f32>) -> (f32, f32) {
    let (x, d) = child(full);
    let dance = ago.map_or(0.0, |a| (PI * (a / 3.0).min(1.0)).sin());
    let high = ((-top) * 0.62).clamp(80.0, 430.0);
    let away = if full { -118.0 } else { -20.0 };
    (x + away + 24.0 * (t * 0.43).sin() + 30.0 * dance * (t * 4.2).sin(), d - high + 12.0 * (t * 0.86).sin() + 20.0 * dance * (t * 8.4).sin())
}
const TREE: u16 = 0;
const CHILD: u16 = 1;

impl Theme for Spring {
    fn key(&self) -> &'static str { "spring" }
    fn title(&self) -> &'static str { mark!("Primavera") }
    fn view(&self) -> f32 { 122.0 }
    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        let (from, to) = ((at * engrave::TILE) as f32 - 40.0, ((at + 1) * engrave::TILE) as f32 + 40.0);
        foliage::piece(s, layer, at, &woods(&s.land, from, to), &cherry(s.land.full).hides(true))
    }
    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { woods(land, from, to) }
    fn tree(&self, s: &Style, t: &Tree) -> Arc<RenderImage> { foliage::crown(s, t, &BLOSSOM) }
    /// Half of the tufts are in flower: ten more for each colour.
    fn tufts(&self, land: &Land, from: f32, to: f32) -> Vec<Tuft> {
        let mut all = land.tufts(from, to);
        for t in &mut all { let own = hash(t.x as i32, 991); if own < 0.62 { t.kind += 10 * (1 + (own / 0.62 * 3.99) as u8); } }
        all
    }
    fn tuft(&self, s: &Style, kind: u8) -> Arc<RenderImage> {
        if kind < 10 { return engrave::tuft(s, kind); }
        let colour = tone(FLOWERS[(kind / 10 - 1) as usize % 4], s.dark);
        let mut sheet = Sheet::new(TUFT[0] as usize, TUFT[1] as usize, s.ink, s.dark, s.scale);
        let blades = 3 + kind as i32 % 3;
        for n in 0..blades {
            let spread = n as f32 - (blades - 1) as f32 / 2.0;
            let long = 5.0 + (hash(n, 120 + kind as i32) * 6.0).floor();
            let mut tip = (0, 0);
            for up in 0..long as i32 {
                let u = up as f32 / long;
                tip = ((TUFT[0] / 2.0 + spread * 1.5 + spread * 2.4 * u * u).floor().max(1.0) as usize, (TUFT[1] as i32 - 1 - up) as usize);
                sheet.set(tip.0, tip.1, 0.40 - 0.14 * u);
            }
            if n % 2 == 0 {
                // Four petals round a heart.
                for (dx, dy) in [(0i32, -1i32), (-1, 0), (1, 0), (0, 1)] { sheet.tint((tip.0 as i32 + dx) as usize, (tip.1 as i32 + dy).max(0) as usize, colour, 0.86); }
                sheet.tint(tip.0, tip.1, tone(FLOWERS[1], s.dark), 0.95);
            }
        }
        sheet.image()
    }
    fn prop(&self, s: &Style, n: u16) -> Arc<RenderImage> {
        if n == TREE { return foliage::old(s, &cherry(s.land.full), &Dress::Leaves(&BLOSSOM, 0.86)); }
        people::person(s, true, 2, n - CHILD)
    }
    fn touched(&self, land: &Land, x: f32, d: f32) -> Option<u16> {
        let c = child(land.full);
        if (x - c.0).abs() < 11.0 && (c.1 - 24.0..=c.1 + 3.0).contains(&d) { return Some(CHILD); }
        cherry(land.full).under(x, d).then_some(TREE)
    }
    fn busy(&self, t: f32, touched: &Touched) -> bool { touched.values().any(|&(_, when)| t - when < 3.0) }

    fn cast(&self, c: &mut Cast) {
        let (t, still, dark, full) = (if c.still { 2.0 } else { c.t }, c.still, c.style.dark, c.style.land.full);
        let ago = |n: u16| c.touched.get(&n).map(|&(_, when)| c.t - when).filter(|a| !still && *a >= 0.0);
        let (shaken, dance) = (ago(TREE).filter(|a| *a < foliage::SHAKES), ago(CHILD).filter(|a| *a < 3.0));
        let tree = cherry(full);
        if tree.left() < c.to { c.shots.stands.push(tree.put((c.prop)(TREE))); foliage::shed(c, &tree, 16, 2.5, &BLOSSOM, shaken); }
        foliage::falling(c, &Drift { count: if full { 92 } else { 64 }, speed: 13.0, sway: 9.0, aside: 130.0, size: 2.5, level: if dark { 0.66 } else { 0.78 } }, &BLOSSOM);

        // The child holds the thread with both hands, and jumps when the kite dances.
        let (x, root) = child(full);
        if x > c.from + 10.0 {
            let (w, h) = people::person_size(true);
            let hop = dance.map_or(0.0, |a| 4.0 * (a * 7.0).sin().max(0.0) * smooth((3.0 - a) / 0.6));
            let arms = if dance.is_some_and(|a| (a * 2.2).fract() < 0.5) { people::WAVE } else { people::HOLD };
            c.shots.stands.push(Put::whole((c.prop)(CHILD + arms), x - w as f32 / 2.0, root - h as f32 - hop, w as f32, h as f32));
            let (kx, kd) = kite(full, c.top, t, dance);
            let s = c.style;
            foliage::thread(&mut c.shots.dots, (x, root - people::reach(true, 2) - hop), (kx, kd + 9.0), 26.0, |x, d| if dark { 0.30 } else { 0.42 } * s.quiet(x, d));
            let level = s.quiet(kx, kd).max(0.3);
            let mut dot = |x: f32, d: f32, size: [f32; 2], colour: Option<u32>, level: f32| c.shots.dots.push(Dot { x: (x * 2.0).round() / 2.0, d: (d * 2.0).round() / 2.0, size, colour, level, round: false });
            // A diamond in two colours with its cross, leaning into the wind.
            let lean = 0.22 * (t * 0.43).cos();
            for row in -9..=10 {
                let up = row as f32 + 0.5;
                let half = if up < 0.0 { 6.5 * (1.0 + up / 9.5) } else { 6.5 * (1.0 - up / 11.0) };
                if half < 0.5 { continue; }
                let mid = kx - up * lean;
                for (side, from) in [(0, mid - half), (1, mid)] { dot(from, kd + up, [half, 1.0], Some(tone(KITE[(side + usize::from(up > 0.0)) % 2], dark)), 0.90 * level); }
            }
            // Its tail follows with bows.
            for k in 1..15 {
                let u = k as f32;
                let (tx, td) = (kx - 10.0 * lean + (t * 2.4 - u * 0.55).sin() * (0.8 + 0.34 * u), kd + 10.0 + 3.0 * u);
                dot(tx, td, [1.0, 1.5], None, 0.5 * level);
                if k % 4 == 0 { for side in [-2.5, 1.0] { dot(tx + side, td, [2.0, 2.0], Some(tone(KITE[k / 4 % 2], dark)), 0.85 * level); } }
            }
        }

        // Butterflies go from flower to flower while there is light.
        let day = 1.0 - c.night;
        if day > 0.05 {
            for n in 0..if full { 7 } else { 3 } {
                let own = |salt: i32| hash(n, 1001 + salt);
                let home = (own(0) - 0.5) * if full { 1100.0 } else { 300.0 };
                let (x, d) = (home + 34.0 * (t * 0.31 + own(1) * TAU).sin() + 9.0 * (t * 1.3 + own(2) * TAU).sin(), -24.0 - 16.0 * own(3) + 9.0 * (t * 0.9 + own(4) * TAU).sin() + 2.0 * (t * 5.0 + n as f32).sin());
                if x < c.from || x > c.to { continue; }
                let colour = tone(FLOWERS[(own(5) * 2.99) as usize], dark);
                let open = if still { 1.0 } else { (t * 9.0 + own(6) * TAU).sin().abs() };
                let wing = 1.0 + (2.5 * open).round();
                for (side, w) in [(-wing, wing), (1.0, wing)] {
                    c.shots.dots.push(Dot { x: (x + side).round(), d: (d - 1.0 - open).round(), size: [w, 2.0], colour: Some(colour), level: 0.9 * day, round: false });
                    c.shots.dots.push(Dot { x: (x + side * 0.8).round(), d: (d + 1.0 - open).round(), size: [(w * 0.7).round().max(1.0), 1.5], colour: Some(colour), level: 0.7 * day, round: false });
                }
                c.shots.dots.push(Dot { x: x.round(), d: d.round() - 1.0, size: [1.0, 3.0], colour: Some(if dark { 0xEFEFEF } else { 0x3A3330 }), level: 0.8 * day, round: false });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_kite_flies_over_its_child_and_inside_the_sky() {
        for (full, top) in [(true, -650.0), (true, -330.0), (false, -330.0)] {
            for n in 0..200 {
                let (x, d) = kite(full, top, n as f32 * 0.4, (n % 3 == 0).then_some(1.5));
                assert!(d > top + 20.0 && d < child(full).1 - 40.0 && (x - child(full).0).abs() < 190.0, "{full} {top}: {x} {d}");
            }
        }
    }
    #[test]
    fn there_is_blossom_among_the_pines_and_room_for_the_old_tree() {
        let land = Land::new(true, 650.0);
        let all = woods(&land, -900.0, 900.0);
        let round = all.iter().filter(|t| t.kind == Kind::Round).count();
        assert!(round * 3 > all.len() && round < all.len());
        assert!(all.iter().all(|t| (t.x - cherry(true).x).abs() > 40.0));
        assert!(Spring.tufts(&land, -600.0, 600.0).iter().any(|t| t.kind >= 10));
        assert_eq!((Spring.touched(&land, 176.0, -60.0), Spring.touched(&land, child(true).0, -10.0), Spring.touched(&land, 0.0, -10.0)), (Some(TREE), Some(CHILD), None));
    }
}
