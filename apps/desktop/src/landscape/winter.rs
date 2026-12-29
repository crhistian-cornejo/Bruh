//! Winter, with nothing to celebrate: a frozen lake under the snowed mountains, people who skate on it, a cabin whose chimney smokes
//! among firs and, by night, an aurora that waves over it all. A click on one who skates makes them spin; on the cabin, its lamps.
use super::{christmas::{self, Form, House, PUFF, art as snowed, house}, engrave::{self, GROUND, Piece, Sheet, Style, order}, foliage::{Tone, tone}, pet::rod, theme::{Cast, Dot, Put, Theme, Touched}, water, world::{Kind, Land, NEAR, Tree, Tuft, hash, noise, smooth}};
use gpui::RenderImage;
use std::{f32::consts::TAU, sync::Arc};

pub struct Winter;
const SCARF: [Tone; 3] = [(0xEE8468, 0xC04F38), (0xF2BE68, 0xC4882A), (0x86CFC2, 0x2F8A7C)];
/// The lights of the north, from the foot of a curtain to its top: where each stroke of light ends, its colour and how strong it is.
const AURORA: [(f32, u32, f32); 7] = [(0.05, 0xB4F0CE, 0.20), (0.15, 0x98E6C4, 0.38), (0.28, 0x7EDABD, 0.31), (0.43, 0x74C6C6, 0.23), (0.60, 0x7FAEDC, 0.155), (0.79, 0x8E98E0, 0.090), (1.0, 0xA18BE0, 0.040)];

const CABIN: House = house(-246.0, -5.0, Form::Side, 44, 19, 17, true);
const HUT: House = house(-134.0, -5.0, Form::Gable, 26, 14, 14, true);
fn cabin(full: bool) -> &'static House { if full { &CABIN } else { &HUT } }
type Fir = (f32, f32, f32, Kind);
const FIRS: [Fir; 17] = [
    (-690.0, -4.0, 60.0, Kind::Spruce), (-655.0, -5.0, 42.0, Kind::Fir), (-560.0, -4.0, 54.0, Kind::Spruce), (-478.0, -4.0, 66.0, Kind::Spruce), (-452.0, -5.0, 45.0, Kind::Fir), (-430.0, -4.0, 27.0, Kind::Young),
    (-318.0, -5.0, 54.0, Kind::Fir), (-298.0, -5.0, 78.0, Kind::Spruce), (-282.0, -4.0, 33.0, Kind::Young), (-206.0, -4.0, 45.0, Kind::Spruce),
    (330.0, -4.0, 30.0, Kind::Young), (356.0, -5.0, 60.0, Kind::Fir), (384.0, -4.0, 87.0, Kind::Spruce), (412.0, -5.0, 51.0, Kind::Fir), (446.0, -4.0, 69.0, Kind::Spruce), (600.0, -4.0, 57.0, Kind::Fir), (648.0, -4.0, 72.0, Kind::Spruce),
];
const FEW: [Fir; 5] = [(-172.0, -4.0, 48.0, Kind::Spruce), (-108.0, -5.0, 36.0, Kind::Fir), (130.0, -4.0, 30.0, Kind::Young), (148.0, -5.0, 57.0, Kind::Spruce), (170.0, -4.0, 39.0, Kind::Fir)];
fn firs(land: &Land, from: f32, to: f32) -> Vec<Tree> {
    let own = if land.full { &FIRS[..] } else { &FEW[..] };
    own.iter().filter(|f| f.0 >= from && f.0 <= to).map(|&(x, root, tall, kind)| Tree { x, root, tall, kind, seed: (x as i32).rem_euclid(251) as u8 }).collect()
}

/// Who skates: the middle of its way, how far to each side, its line on the ice, how long a lap takes, whether it is near, its scarf.
struct Skater { middle: f32, reach: f32, d: f32, lap: f32, near: bool, scarf: u16 }
const ALL: [Skater; 5] = [
    Skater { middle: 40.0, reach: 170.0, d: -13.0, lap: 26.0, near: true, scarf: 0 }, Skater { middle: 12.0, reach: 120.0, d: -31.0, lap: 31.0, near: false, scarf: 1 }, Skater { middle: 180.0, reach: 110.0, d: -26.0, lap: 23.0, near: false, scarf: 2 },
    Skater { middle: -90.0, reach: 72.0, d: -20.0, lap: 21.0, near: true, scarf: 2 }, Skater { middle: 520.0, reach: 60.0, d: -22.0, lap: 24.0, near: false, scarf: 0 },
];
const TWO: [Skater; 2] = [Skater { middle: 26.0, reach: 76.0, d: -12.0, lap: 21.0, near: true, scarf: 0 }, Skater { middle: 0.0, reach: 66.0, d: -22.0, lap: 26.0, near: false, scarf: 1 }];
fn skaters(full: bool) -> &'static [Skater] { if full { &ALL } else { &TWO } }
impl Skater {
    /// Where it is at `t`, how fast it goes to the right, from -1 to 1. It slows at the ends to turn.
    fn at(&self, n: usize, t: f32) -> (f32, f32) { let a = t / self.lap * TAU + n as f32 * 2.1; (self.middle + self.reach * a.sin() + 6.0 * (a * 3.0).sin(), a.cos()) }
}
const SKATER: u16 = 400;
/// Pushing with one foot, gliding, turning with the arms open and spinning with them up, in two frames.
const POSES: u16 = 5;
const SPINS: f32 = 2.6;
fn size(near: bool) -> (i32, i32) { if near { (26, 27) } else { (17, 17) } }
fn skater(s: &Style, near: bool, pose: u16, left: bool, scarf: u16) -> Arc<RenderImage> {
    let (wide, tall) = size(near);
    let k = if near { 1.0 } else { 0.62 };
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    let thin = if near { 0.0 } else { 0.25 };
    // Facing right: hips, neck and head, and then its limbs as elbows and ends.
    let (hips, neck, head) = match pose { 0 => ((-1.0, 9.0), (2.8, 15.4), (4.4, 18.4)), 1 => ((-0.6, 9.4), (2.0, 16.0), (3.2, 19.2)), _ => ((0.0, 9.8), (0.0, 16.8), (0.0, 20.0)) };
    type Bend = [(f32, f32); 2];
    let (legs, arms): ([Bend; 2], [Bend; 2]) = match pose {
        0 => ([[(1.8, 5.2), (0.8, 0.8)], [(-4.4, 6.6), (-8.6, 4.4)]], [[(-1.2, 12.0), (-4.6, 13.4)], [(5.6, 12.2), (8.2, 14.0)]]),
        1 => ([[(0.6, 5.0), (0.4, 0.8)], [(-2.0, 5.0), (-4.2, 1.6)]], [[(-0.6, 12.0), (-3.4, 10.4)], [(4.2, 12.2), (6.0, 10.6)]]),
        2 => ([[(-1.2, 5.0), (-1.4, 0.8)], [(1.6, 5.2), (2.6, 0.8)]], [[(-3.8, 14.6), (-7.4, 15.4)], [(3.8, 14.6), (7.4, 15.4)]]),
        3 => ([[(0.0, 5.0), (0.0, 0.8)], [(2.6, 6.4), (0.6, 4.2)]], [[(-2.4, 19.0), (-0.8, 23.4)], [(2.4, 19.0), (0.8, 23.4)]]),
        _ => ([[(0.0, 5.0), (0.0, 0.8)], [(-2.6, 6.4), (-0.6, 4.2)]], [[(-1.6, 19.4), (-1.6, 23.2)], [(1.6, 19.4), (1.6, 23.2)]]),
    };
    let body = |p: (f32, f32)| {
        let limb = |from: (f32, f32), b: &Bend, r: f32| rod(p, from, b[0], r + thin).min(rod(p, b[0], b[1], r - 0.1 + thin));
        let coat = rod(p, hips, (neck.0, neck.1 - 1.4), 2.1).min(rod(p, (hips.0, hips.1 - 0.6), (hips.0, hips.1 + 1.0), 2.5));
        let skull = (p.0 - head.0).hypot(p.1 - head.1) - 2.2;
        // A cap with its bobble.
        let bobble = (p.0 - head.0 + 0.4).hypot(p.1 - head.1 - 2.9) - 1.0;
        let blade = legs.iter().map(|l| rod(p, (l[1].0 - 1.6, l[1].1 - 0.5), (l[1].0 + 2.0, l[1].1 - 0.4), 0.45 + thin)).fold(9.0, f32::min);
        coat.min(skull).min(bobble).min(blade).min(limb(hips, &legs[0], 1.05)).min(limb(hips, &legs[1], 1.05)).min(limb(neck, &arms[0], 0.8)).min(limb(neck, &arms[1], 0.8))
    };
    let trail = |p: (f32, f32)| {
        let knot = rod(p, (neck.0 - 1.5, neck.1 + 0.2), (neck.0 + 1.5, neck.1 + 0.2), 0.8 + thin);
        let tail = match pose { 0 => rod(p, neck, (neck.0 - 6.4, neck.1 + 0.8), 0.8 + thin), 1 => rod(p, neck, (neck.0 - 5.0, neck.1 - 1.0), 0.8 + thin), 2 => rod(p, neck, (neck.0 + 1.6, neck.1 - 4.4), 0.8 + thin), 3 => rod(p, neck, (neck.0 - 6.0, neck.1 + 0.4), 0.8 + thin), _ => rod(p, neck, (neck.0 + 6.0, neck.1 + 0.4), 0.8 + thin) };
        knot.min(tail)
    };
    for y in 0..tall {
        for x in 0..wide {
            let across = (x as f32 + 0.5 - wide as f32 / 2.0) / k;
            let p = (if left { -across } else { across }, (tall as f32 - y as f32 - 0.5) / k);
            if trail(p) < 0.0 { sheet.tint(x as usize, y as usize, tone(SCARF[scarf as usize], s.dark), 0.95); continue; }
            let deep = -body(p);
            if deep <= 0.0 { continue; }
            sheet.set(x as usize, y as usize, if s.dark { if deep < 0.9 { 0.80 } else if order(x, y) < 0.5 { 0.50 } else { 0.32 } } else if deep < 0.9 { 0.92 } else { 0.74 });
        }
    }
    sheet.image()
}

/// The aurora at `t`: two curtains whose folds go along slowly, made of upright strokes that are brightest near their foot.
fn aurora(c: &mut Cast, t: f32) {
    let (high, full) = (-c.top, c.style.land.full);
    let step = if full { 4.0 } else { 3.0 };
    for (n, (at, tall, drift)) in [(0.63, 0.26, 0.050), (0.78, 0.17, -0.036)].into_iter().enumerate() {
        let seed = 1041 + 10 * n as i32;
        for k in (c.from / step).floor() as i32..=(c.to / step).ceil() as i32 {
            let x = k as f32 * step;
            // Folds: where it turns towards the eye it is brighter.
            let fold = (x / 150.0 + t * drift * 2.0 + n as f32 * 2.0).sin() + 0.5 * (x / 61.0 - t * drift * 3.1).sin();
            let strong = smooth(noise(x / 170.0 + t * drift, seed) * 1.7 - 0.35) * (0.45 + 0.55 * noise(x / 11.0 + t * 0.21, seed + 1)) * (0.72 + 0.18 * fold);
            if strong < 0.05 { continue; }
            let foot = c.top + high * (1.0 - at) + 20.0 * fold;
            let long = high * tall * (0.55 + 0.6 * noise(x / 23.0 + t * 0.11, seed + 2));
            // From nothing at its ends, so that no fold is cut.
            let strong = (strong - 0.05) * 1.25;
            let mut from = 0.0;
            for (to, colour, much) in AURORA {
                let (d, tall) = (foot - long * to, long * (to - from));
                from = to;
                if d < c.top { continue; }
                let level = strong * much * c.night * c.style.quiet(x, d).powf(1.4);
                if level > 0.008 { c.shots.dots.push(Dot { x, d, size: [step - 1.0, tall], colour: Some(colour), level, round: false }); }
            }
        }
    }
}

impl Theme for Winter {
    fn key(&self) -> &'static str { "winter" }
    fn title(&self) -> &'static str { mark!("Invierno") }
    fn view(&self) -> f32 { -88.0 }
    fn sinks(&self) -> f32 { 40.0 }
    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        let from = at * engrave::TILE;
        let (trees, h) = (firs(&s.land, from as f32 - 40.0, (from + engrave::TILE) as f32 + 40.0), *cabin(s.land.full));
        let hidden = move |x: f32, d: f32| trees.iter().any(|t| t.hides(x, d)) || h.hides(x, d);
        if layer == GROUND { snowed::piece(s, layer, from, &hidden) } else if layer == NEAR { water::ice(s, at, &hidden) } else { snowed::snowed(s, layer, from, &water::cut, &hidden) }
    }
    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { firs(land, from, to) }
    fn tree(&self, s: &Style, t: &Tree) -> Arc<RenderImage> { snowed::fir(s, t.kind, t.seed, t.tall) }
    fn tufts(&self, land: &Land, from: f32, to: f32) -> Vec<Tuft> { land.tufts(from, to).into_iter().filter(|t| hash(t.x as i32, 431) < 0.34).collect() }
    fn orb(&self, s: &Style, night: bool) -> Arc<RenderImage> { snowed::orb(s, night) }
    fn fair(&self) -> bool { false }
    /// The skaters go by quickly enough to be followed closer.
    fn busy(&self, t: f32, touched: &Touched) -> bool { touched.iter().any(|(n, &(_, when))| *n >= SKATER && t - when < SPINS) }
    fn prop(&self, s: &Style, n: u16) -> Arc<RenderImage> {
        if n == 0 { return snowed::house(s, cabin(s.land.full)); }
        if n < SKATER { return snowed::puff(s, n - PUFF); }
        let n = n - SKATER;
        skater(s, n % 2 == 1, n / 4 % POSES, n / 2 % 2 == 1, n / (4 * POSES))
    }
    fn touched(&self, land: &Land, x: f32, d: f32) -> Option<u16> {
        if cabin(land.full).under(x, d) { return Some(0); }
        // They do not stay still to be pointed at: the nearest one of the ice under the click.
        if !(water::shore(land.full) - 20.0..-2.0).contains(&d) { return None; }
        let mut near: Vec<_> = skaters(land.full).iter().enumerate().filter(|(_, k)| (x - k.middle).abs() < k.reach + 16.0 && (k.d - 26.0..k.d + 4.0).contains(&d)).collect();
        near.sort_by(|a, b| (a.1.d - d).abs().total_cmp(&(b.1.d - d).abs()));
        near.first().map(|(n, _)| SKATER + *n as u16)
    }

    fn cast(&self, c: &mut Cast) {
        let (t, still, full) = (if c.still { 14.5 } else { c.t }, c.still, c.style.land.full);
        if c.night > 0.02 { aurora(c, t); }
        let h = cabin(full);
        let (w, tall) = h.size();
        if h.left() + w as f32 > c.from { c.shots.stands.push(Put::whole((c.prop)(0), h.left(), h.top(), w as f32, tall as f32)); christmas::hearth(c, 0, h); }
        // The ones farther away first.
        let mut order: Vec<_> = skaters(full).iter().enumerate().collect();
        order.sort_by(|a, b| a.1.d.total_cmp(&b.1.d));
        for (n, k) in order {
            let (x, speed) = k.at(n, t);
            let (w, h) = size(k.near);
            if x + w as f32 <= c.from || x - w as f32 >= c.to { continue; }
            let spun = c.touched.get(&(SKATER + n as u16)).map(|&(_, when)| c.t - when).filter(|a| !still && (0.0..SPINS).contains(a));
            let (pose, left) = if let Some(a) = spun { let beat = (a * 9.0) as u16; (if a < 0.2 || a > SPINS - 0.3 { 2 } else { 3 + beat % 2 }, beat % 4 > 1) }
                else if speed.abs() < 0.22 { (2, speed < 0.0) } else { (if (t * 0.62 + n as f32 * 0.37).fract() < 0.45 { 0 } else { 1 }, speed < 0.0) };
            c.shots.stands.push(Put::whole((c.prop)(SKATER + u16::from(k.near) + 2 * u16::from(left) + 4 * pose + 4 * POSES * k.scarf), (x - w as f32 / 2.0).round(), k.d - h as f32, w as f32, h as f32));
            // What the ice gives back of it, and the powder its blades raise as it pushes.
            let part = if k.near { 1.0 } else { 0.62 };
            for r in 0..3 { c.shots.dots.push(Dot { x: (x - (4.0 - r as f32) * part).round(), d: k.d + 1.0 + 2.0 * r as f32, size: [((8.0 - 2.0 * r as f32) * part).round(), 1.0], colour: None, level: 0.24 - 0.06 * r as f32, round: false }); }
            if pose == 0 || pose > 2 { for g in 0..5 { let of = hash(g + (t * 6.0) as i32 * 7, 1061 + n as i32); c.shots.dots.push(Dot { x: x - speed.signum() * (5.0 + 8.0 * of) * part, d: k.d - 1.0 - 3.0 * hash(g, 1062) * of, size: [1.0, 1.0], colour: None, level: 0.5 * (1.0 - of), round: false }); } }
        }
        let trees = firs(&c.style.land, c.from, c.to);
        christmas::weather(c, &trees);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_skates_stays_on_the_ice_and_turns_slowly() {
        for full in [true, false] {
            for (n, k) in skaters(full).iter().enumerate() {
                assert!(k.d > water::shore(full) + 6.0 && k.d < -9.0);
                for i in 0..400 {
                    let ((a, _), (b, _)) = (k.at(n, i as f32 * 0.1), k.at(n, i as f32 * 0.1 + 0.1));
                    assert!((a - b).abs() < 6.5, "{}", a - b);
                }
            }
        }
    }
    #[test]
    fn whole_in_every_pose() {
        let s = Style { land: Land::new(true, 650.0), dark: true, ink: [255; 3], scale: 1, theme: crate::landscape::theme::Landscape::Winter, words: [0; 3], len: 128 };
        for near in [true, false] { for left in [true, false] { for pose in 0..POSES {
            let (w, h) = size(near);
            let a: Vec<u8> = skater(&s, near, pose, left, 0).as_bytes(0).unwrap().chunks(4).map(|c| c[3]).collect();
            assert!((0..h).all(|y| a[(y * w) as usize] == 0 && a[(y * w + w - 1) as usize] == 0) && (0..w).all(|x| a[x as usize] == 0), "{near} {pose}");
        } } }
        assert_eq!(Winter.touched(&s.land, CABIN.x, -10.0), Some(0));
        assert!(Winter.touched(&s.land, 40.0, -20.0).is_some_and(|n| n >= SKATER));
    }
}
