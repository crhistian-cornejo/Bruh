//! New Year's Eve on a lake: a boat whose people light paper lanterns and let them go, hundreds more of them that rose before from
//! the far shore, and over the mountains the fireworks, each of which the water gives back. The lanterns are the one warm light, as
//! the lamps of Christmas are; only the fireworks bring other colours, for as long as they burn.
//!
//! Everything is a matter of the second it is, so nothing is kept from one frame to the next. The people and the boat are drawn in
//! `newyear/art.rs` and the fireworks burn in `newyear/fire.rs`.
pub(super) mod art;
pub(super) mod fire;
use super::{christmas::lit, engrave::{self, GROUND, Piece, Style}, theme::{Cast, Dot, Put, Theme, Touched}, water, world::{Kind, Land, NEAR, Tree, hash, smooth}};
use gpui::RenderImage;
use std::sync::Arc;

pub struct NewYear;

/// By night and by day: the paper with the flame behind it, its open mouth, and the flame.
const PAPER: (u32, u32) = (0xE8964A, 0xC97A2B);
const MOUTH: (u32, u32) = (0xFFD08A, 0xE09A3E);
const FLAME: (u32, u32) = (0xFFF3D0, 0x8E4A12);
fn tone(pair: (u32, u32), dark: bool) -> u32 { if dark { pair.0 } else { pair.1 } }

/// A boat: the middle of its water line and how big it is. Its lanterns go to the side it is on, away from the words.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Boat { pub x: f32, pub d: f32, pub big: bool }
const BOATS: [Boat; 3] = [Boat { x: 262.0, d: -30.0, big: false }, Boat { x: -214.0, d: -12.0, big: true }, Boat { x: -520.0, d: -31.0, big: false }];
const LONE: [Boat; 1] = [Boat { x: -98.0, d: -9.0, big: true }];
/// Narrower than this the big boat would be cut by the edge: they come closer.
pub const CLOSE: f32 = 620.0;
const NEARER: [Boat; 2] = [Boat { x: 116.0, d: -30.0, big: false }, Boat { x: -96.0, d: -12.0, big: true }];
pub fn boats(land: &Land) -> &'static [Boat] { if !land.full { &LONE } else if land.close { &NEARER } else { &BOATS } }
impl Boat {
    /// How far up or down it is on the water now.
    fn rides(&self, t: f32) -> f32 { (t * 1.15 + self.x).sin() * if self.big { 1.1 } else { 0.6 } }
    fn left(&self) -> f32 { self.x - art::hull(self.big).0 as f32 / 2.0 }
    fn top(&self) -> f32 { self.d - art::hull(self.big).1 as f32 }
    fn hides(&self, x: f32, d: f32) -> bool {
        art::hull_hides(self.big, x - self.left(), d - self.top())
            || art::crew(self.big).iter().any(|p| (x - self.x - p.0).abs() < if self.big { 3.0 } else { 1.6 } && d < self.d - 8.0 && d > self.top() + art::deck(self.big, p.0) - if self.big { 17.0 } else { 9.0 })
    }
    fn under(&self, x: f32, d: f32) -> bool { (x - self.x).abs() < art::hull(self.big).0 as f32 / 2.0 && (self.top() - 22.0..=self.d + 3.0).contains(&d) }
}

/// The turn of one of the crew: it lights a lantern, holds it while it fills, lets it go and watches it leave.
const TURN: f32 = 19.0;
const FILLS: f32 = 3.4;
const WATCHES: f32 = 3.0;
/// How long a lantern is in the sky.
const FLIES: f32 = 50.0;
/// Which turn it is for the one numbered `who`, and how far into it.
fn turn(who: i32, t: f32) -> (i32, f32) { let at = t + TURN * hash(who, 831) + 3.0; let n = (at / TURN).floor(); (n as i32, at - n * TURN) }
/// How a lantern let go at `x`, `d` has moved `ago` seconds later: aside, up, and how much of its size it still has.
fn flight(ago: f32, own: f32, side: f32) -> (f32, f32, f32) {
    // Heavy at first, it takes a breath to gather speed; then the air carries it off.
    let up = 13.5 * (ago - 1.6 * (1.0 - (-ago / 1.6).exp())) * (0.85 + 0.3 * own);
    let aside = side * (0.24 * ago * ago * (0.7 + 0.6 * own)).min(5.5 * ago) + 5.0 * (ago * 0.42 + own * 6.3).sin() * smooth(ago / 6.0);
    (aside, up, 1.0 - 0.62 * smooth(ago / 42.0))
}

/// The light around one, in steps too faint to be told apart: how far each goes and how much it adds.
const GLOW: [(f32, f32); 6] = [(0.75, 0.045), (1.05, 0.035), (0.90, 0.035), (1.25, 0.025), (1.50, 0.02), (1.80, 0.015)];
/// A paper lantern `tall` points high, whose mouth is at `x`, `d`: a round crown, its widest under it, and narrower at the open mouth; brighter towards the flame.
fn lantern(dots: &mut Vec<Dot>, x: f32, d: f32, tall: f32, lean: f32, dark: bool, level: f32) {
    if level < 0.03 { return; }
    let (paper, mouth, flame) = (tone(PAPER, dark), tone(MOUTH, dark), tone(FLAME, dark));
    let half = |v: f32| (v * 2.0).round() / 2.0;
    let (x, d) = (half(x), half(d));
    // Its light in the air around.
    if dark { for (r, much) in GLOW.iter().take(if tall > 8.0 { 6 } else { 2 }).map(|g| (tall * g.0, g.1)) { dots.push(Dot { x: x - r, d: d - tall * 0.42 - r, size: [2.0 * r, 2.0 * r], colour: Some(paper), level: level * much, round: true }); } }
    if tall < 4.5 {
        lit(dots, x - tall * 0.3, d - tall, [half(tall * 0.6).max(1.0), half(tall).max(1.0)], Some(if tall < 3.0 { mouth } else { paper }), level * 0.85);
        if tall >= 3.0 { lit(dots, x - 0.5, d - 1.5, [1.0, 1.0], Some(flame), level); }
        return;
    }
    let step = if tall > 12.0 { 1.5 } else { 1.0 };
    let rows = (tall / step).round() as i32;
    for n in 0..rows {
        let v = (n as f32 + 0.5) / rows as f32;
        let wide = tall * if v < 0.30 { 0.74 * (1.0 - (1.0 - v / 0.30).powi(2) * 0.86).sqrt() } else { 0.74 - 0.20 * smooth((v - 0.30) / 0.7) };
        let wide = half(wide).max(1.0);
        let at = half(x - wide / 2.0 - lean * (1.0 - v));
        let y = d - tall + n as f32 * step;
        // Paper over a flame: by night it glows from below, by day it is a stain with its edge.
        let strong = if dark { 0.34 + 0.52 * v * v } else { 0.30 + 0.34 * v };
        if n >= rows - 2 { lit(dots, at, y, [wide, step], Some(mouth), level * 0.95); continue; }
        lit(dots, at, y, [wide, step], Some(paper), level * strong);
        // The ribs at its sides.
        for edge in [at, at + wide - 0.5] { lit(dots, edge, y, [0.5, step], Some(if dark { mouth } else { flame }), level * if dark { 0.30 } else { 0.55 }); }
    }
    lit(dots, x - 1.0, d - step - 1.5, [2.0, 2.5], Some(flame), level);
}

/// The pines of its own shore, at the sides, that frame the lake.
const SHORE: [(f32, f32, f32, Kind); 11] = [
    (-398.0, -4.0, 63.0, Kind::Spruce), (-421.0, -5.0, 45.0, Kind::Fir), (-446.0, -4.0, 72.0, Kind::Spruce), (-470.0, -4.0, 30.0, Kind::Young), (-640.0, -4.0, 60.0, Kind::Spruce),
    (396.0, -5.0, 42.0, Kind::Fir), (420.0, -4.0, 69.0, Kind::Spruce), (441.0, -4.0, 33.0, Kind::Young), (468.0, -5.0, 57.0, Kind::Fir), (610.0, -4.0, 63.0, Kind::Spruce), (636.0, -4.0, 39.0, Kind::Fir),
];
const SHORE_SMALL: [(f32, f32, f32, Kind); 4] = [(154.0, -4.0, 45.0, Kind::Spruce), (171.0, -4.0, 30.0, Kind::Fir), (184.0, -4.0, 39.0, Kind::Spruce), (-186.0, -4.0, 36.0, Kind::Spruce)];
fn pines(land: &Land, from: f32, to: f32) -> Vec<Tree> {
    let own = if land.full { &SHORE[..] } else { &SHORE_SMALL[..] };
    own.iter().filter(|f| f.0 >= from && f.0 <= to).map(|&(x, root, tall, kind)| Tree { x, root, tall, kind, seed: (x as i32).rem_euclid(4) as u8 }).collect()
}

/// The props: the hulls, and from `CREW` the people, by who they are and what their arms do; the little ones after the big ones.
const HULL: u16 = 0;
const CREW: u16 = 10;
/// What a click began: from `SKY` up, a place of the sky, in cells; below, the boat it was on.
const SKY: u16 = 4096;
const CELL: (f32, f32) = (24.0, 16.0);
fn cell(x: f32, d: f32) -> Option<u16> {
    let (across, up) = ((x / CELL.0).floor() + 64.0, (-d / CELL.1).floor());
    ((0.0..128.0).contains(&across) && (0.0..64.0).contains(&up)).then(|| SKY + across as u16 * 64 + up as u16)
}
fn uncell(n: u16) -> (f32, f32) { let n = n - SKY; (((n / 64) as f32 - 64.0 + 0.5) * CELL.0, -((n % 64) as f32 + 0.5) * CELL.1) }

impl Theme for NewYear {
    fn key(&self) -> &'static str { "newyear" }
    fn title(&self) -> &'static str { mark!("Año Nuevo") }
    fn view(&self) -> f32 { -92.0 }

    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        if layer == GROUND { return engrave::piece(s, layer, at); }
        let (from, to) = ((at * engrave::TILE) as f32, ((at + 1) * engrave::TILE) as f32);
        let (trees, boats) = (pines(&s.land, from - 40.0, to + 40.0), boats(&s.land));
        let hidden = move |x: f32, d: f32| trees.iter().any(|t| t.hides(x, d)) || boats.iter().any(|b| b.hides(x, d));
        if layer == NEAR { water::piece(s, at, &hidden) } else { engrave::range(s, layer, at, &water::cut, &hidden) }
    }
    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { pines(land, from, to) }
    /// It is always the night of the last day: by day, a moon printed on the paper.
    fn orb(&self, s: &Style, _night: bool) -> Arc<RenderImage> { engrave::orb(s, true) }
    fn fair(&self) -> bool { false }
    fn busy(&self, t: f32, touched: &Touched) -> bool { fire::burning(t) || touched.values().any(|&(_, when)| t - when < fire::WHOLE) }

    fn prop(&self, s: &Style, n: u16) -> Arc<RenderImage> {
        if n < CREW { return art::boat(s, n == HULL); }
        let n = n - CREW;
        art::person(s, n / 40 == 0, n % 40 / art::ARMS, n % art::ARMS)
    }
    /// A boat cheers and sends a rocket; the open sky answers with a firework right there.
    fn touched(&self, land: &Land, x: f32, d: f32) -> Option<u16> {
        if let Some(n) = boats(land).iter().position(|b| b.under(x, d)) { return Some(n as u16); }
        if land.top(1, x).is_some_and(|top| d < top - 24.0) { cell(x, d) } else { None }
    }

    fn cast(&self, c: &mut Cast) {
        let (t, still, dark, full) = (c.t, c.still, c.style.dark, c.style.land.full);
        let (line, boats) = (water::shore(full), boats(&c.style.land));
        let dots = &mut c.shots.dots;
        // What is on the water is kept apart, for the boats and the pines to stand before it.
        let wet = &mut Vec::new();

        // The town of the far shore: its windows, and each one's thread on the water.
        for n in 0..90 {
            let own = |salt: i32| hash(n, 840 + salt);
            // They gather in two places and leave the middle to the dark.
            let x = ((if own(0) < 0.5 { -300.0 } else { 330.0 }) + (own(1) - 0.5) * 300.0 * (0.5 + own(2))).round() * if full { 1.0 } else { 0.42 };
            if x < c.from || x > c.to { continue; }
            let glow = if still { 0.8 } else { 0.72 + 0.28 * (t * (0.6 + own(3)) + own(4) * 6.3).sin() };
            lit(dots, x, line - 1.5 - (3.0 * own(5)).round(), [1.5, 1.5], Some(tone(MOUTH, dark)), glow * if dark { 0.62 } else { 0.7 });
            for k in 0..3 { if own(6 + k) > 0.35 { lit(wet, x + ((t * 0.9 + own(9 + k) * 6.3).sin() * 1.2).round(), line + 2.0 + 3.0 * k as f32, [2.0, 1.0], Some(tone(PAPER, dark)), glow * (0.34 - 0.09 * k as f32)); } }
        }
        if !still { water::glitter(wet, t, c.from, c.to, full); }

        // The lanterns that left before, from everywhere, small with distance and slower the higher they are.
        let high = -c.top;
        for n in 0..if full { 120 } else { 34 } {
            let own = |salt: i32| hash(n, 860 + salt);
            let home = (own(0) - 0.5) * if full { 1900.0 } else { 520.0 };
            let life = (own(1) + t * (0.007 + 0.006 * own(2)) * 420.0 / high.max(200.0)).rem_euclid(1.0);
            let x = home + 14.0 * (t * 0.11 + own(3) * 6.3).sin() + life * 40.0 * home.signum();
            if x < c.from || x > c.to { continue; }
            let d = line - 6.0 - (high * 0.92 + line) * (1.0 - (1.0 - life).powf(1.35));
            let near = own(4) * own(4);
            let tall = (if full { 2.6 + 7.4 * near } else { 1.8 + 4.2 * near }) * (1.0 - 0.45 * life);
            let flicker = if still { 1.0 } else { 0.88 + 0.12 * (t * (2.0 + 2.0 * own(5)) + own(6) * 6.3).sin() };
            let level = smooth(life / 0.08) * smooth((1.0 - life) / 0.22) * flicker * (0.72 + 0.28 * near) * c.style.quiet(x, d);
            lantern(dots, x, d, tall, 0.0, dark, level * if dark { 0.92 } else { 0.85 });
        }

        // The boats, who is in them and what they let go.
        let mut reflected = Vec::new();
        for (b, boat) in boats.iter().enumerate() {
            let (wide, tall) = art::hull(boat.big);
            if boat.x + wide as f32 / 2.0 + 60.0 < c.from || boat.x - wide as f32 / 2.0 - 60.0 > c.to { continue; }
            let ride = if still { 0.0 } else { boat.rides(t) };
            let cheer = c.touched.get(&(b as u16)).map(|&(_, when)| t - when).filter(|ago| !still && (0.0..3.2).contains(ago));
            let side = if boat.x < 0.0 { -1.0 } else { 1.0 };
            let size = if boat.big { if full { 15.0 } else { 12.0 } } else { 6.5 };
            let first = CREW + if boat.big { 0 } else { 40 };
            for (k, &(px, kind)) in art::crew(boat.big).iter().enumerate() {
                let who = b as i32 * 10 + k as i32;
                let (now, into) = turn(who, t);
                let deck = boat.top() + art::deck(boat.big, px) + ride;
                let hand = deck - art::reach(boat.big, kind);
                let arms = if cheer.is_some_and(|ago| (ago * 3.0 + k as f32 * 0.4).fract() < 0.5) { art::WAVE } else if cheer.is_some() || into < FILLS { art::HOLD }
                    else if into < FILLS + WATCHES { if ((into - FILLS) * 1.6).fract() < 0.6 { art::WAVE } else { art::HOLD } } else { art::REST };
                let (w, h) = art::person_size(boat.big);
                c.shots.stands.push(Put::whole((c.prop)(first + kind * art::ARMS + arms), boat.x + px - w as f32 / 2.0, deck - h as f32, w as f32, h as f32));
                if into < FILLS {
                    // It opens as it fills with warm air, and lights the face of who holds it.
                    let full_of = smooth(into / (FILLS * 0.8));
                    lantern(dots, boat.x + px, hand + 1.0, size * (0.55 + 0.45 * full_of), 0.0, dark, smooth(into / 0.7));
                    if dark { for g in 0..7 { lit(dots, boat.x + px + (hash(g, 851) - 0.5) * 7.0, hand + 3.0 + 9.0 * hash(g, 852), [1.0, 1.0], Some(tone(PAPER, dark)), 0.42 * full_of); } }
                    reflected.push((boat.x + px, size, 0.40 * full_of));
                }
                // The last ones it let go are still up there.
                for back in 0..=(FLIES / TURN) as i32 + 1 {
                    let ago = into - FILLS + back as f32 * TURN;
                    if !(0.0..FLIES).contains(&ago) { continue; }
                    let own = hash(who * 97 + now - back, 853);
                    let (aside, up, part) = flight(ago, own, side);
                    let (x, d) = (boat.x + px + aside, boat.top() + art::deck(boat.big, px) - art::reach(boat.big, kind) + 1.0 - up);
                    let flicker = if still { 1.0 } else { 0.92 + 0.08 * (t * 3.1 + own * 40.0).sin() };
                    let level = flicker * smooth((FLIES - ago) / 9.0) * smooth((d - c.top - 8.0) / 60.0) * c.style.quiet(x, d);
                    lantern(dots, x, d, size * part, 1.4 * (ago * 0.8 + own * 6.3).sin(), dark, level);
                    if ago < 14.0 { reflected.push((x, size * part, 0.34 * (1.0 - ago / 14.0))); }
                }
            }
            c.shots.stands.push(Put::whole((c.prop)(HULL + u16::from(!boat.big)), boat.left().round(), boat.top() + ride, wide as f32, tall as f32));
            // Its own shadow in the water, in broken lines.
            for n in 0..5 {
                let long = wide as f32 * (0.66 - 0.10 * n as f32) * (0.9 + 0.1 * (t * 1.3 + n as f32).sin());
                if boat.d + 1.0 + 2.0 * (n as f32) < -5.0 { lit(dots, boat.x - long / 2.0 + 2.0 * (t * 0.9 + n as f32 * 1.7).sin(), boat.d + 1.0 + 2.0 * n as f32, [long, 1.0], None, 0.26 - 0.045 * n as f32); }
            }
            if let Some(&(times, when)) = c.touched.get(&(b as u16)) && !still {
                fire::shot(dots, wet, &fire::Shot { ago: t - when, x: boat.x + side * 46.0, d: (c.top * 0.62).min(line - 90.0), from: (boat.x, boat.top()), big: if full { 74.0 } else { 40.0 }, seed: 900 + times as i32 }, t, c.style, line);
            }
        }
        for (n, (x, wide, level)) in reflected.into_iter().enumerate() { water::mirror(wet, if still { 0.0 } else { t }, x, wide * 0.7, line + 14.0, Some(tone(PAPER, dark)), level, 870 + n as i32); }

        // The fireworks, and those someone asked for with a click.
        fire::show(dots, wet, t, still, (c.from, c.to, c.top), c.style, line);
        if !still {
            for (&n, &(times, when)) in c.touched.iter().filter(|(n, _)| **n >= SKY) {
                let (x, d) = uncell(n);
                fire::shot(dots, wet, &fire::Shot { ago: t - when + fire::RISES * 0.62, x, d, from: (x * 0.96, line), big: if full { 66.0 } else { 36.0 }, seed: n as i32 + times as i32 * 7 }, t, c.style, line);
            }
        }
        let trees = pines(&c.style.land, c.from - 40.0, c.to + 40.0);
        dots.extend(wet.drain(..).filter(|q| [0.0, 0.5, 1.0].map(|k| q.x + q.size[0] * k).iter().all(|&x| !trees.iter().any(|t| t.hides(x, q.d)) && !boats.iter().any(|b| b.hides(x, q.d)))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_lantern_leaves_slowly_goes_up_and_away_from_the_words() {
        let all: Vec<_> = (0..50).map(|n| flight(n as f32, 0.5, -1.0)).collect();
        assert!(all[0].1 == 0.0 && all[1].1 < 5.0 && all.windows(2).all(|w| w[1].1 > w[0].1 && w[1].2 <= w[0].2));
        // By the time it is as high as the greeting it is well to its side.
        let at = all.iter().find(|f| f.1 > 180.0).unwrap();
        assert!(at.0 < -18.0, "{at:?}");
    }
    #[test]
    fn each_of_the_crew_has_its_own_moment() {
        for t in [0.0, 7.0, 41.0] {
            let holding = (10..15).filter(|&who| turn(who, t).1 < FILLS).count();
            assert!(holding < 4, "{t}");
            // Before it began there were lanterns in the sky already.
            assert!(turn(12, t).0 <= 4);
        }
    }
    #[test]
    fn a_click_is_a_boat_or_a_place_in_the_sky_and_comes_back_near_it() {
        let land = Land::new(true, 650.0);
        for (n, b) in boats(&land).iter().enumerate() { assert_eq!(NewYear.touched(&land, b.x, b.d - 6.0), Some(n as u16)); }
        assert_eq!(NewYear.touched(&land, 0.0, -10.0), None);
        for (x, d) in [(-400.0, -400.0), (12.0, -520.0), (730.0, -333.0)] {
            let (bx, bd) = uncell(NewYear.touched(&land, x, d).unwrap());
            assert!((bx - x).abs() <= CELL.0 && (bd - d).abs() <= CELL.1);
        }
        assert_eq!(cell(9000.0, -300.0), None);
    }
    #[test]
    fn the_boats_float_on_the_water_apart_from_the_pines() {
        for (full, close) in [(true, false), (true, true), (false, false)] {
            let land = Land { close, ..Land::new(full, 650.0) };
            for b in boats(&land) {
                // Whole in a column of 380 points, which is what an open side leaves.
                assert!(!close || b.x.abs() + art::hull(b.big).0 as f32 / 2.0 < 180.0);
                assert!(b.d > water::shore(full) && b.d < -8.0);
                let half = art::hull(b.big).0 as f32 / 2.0;
                assert!(pines(&land, -900.0, 900.0).iter().all(|t| (t.x - b.x).abs() > half));
            }
        }
    }
}
