//! Balloons: a tilled valley with a river, far mountains at its end and, over it, hot air balloons at different heights, from one
//! that shows its gores and its wicker to others that are hardly a drop. They hang in the air: nothing here moves.
//!
//! The colour is only that of the balloons, cut as cloth is engraved: strokes that go round it in the shade. By night the burner of
//! some is lit and they shine from inside.
use super::{
    downs::{self, Face, Hill},
    engrave::{self, Columns, GROUND, Piece, Sheet, Style, order},
    foliage::{self, Tone, tone},
    pet::rod,
    theme::{Cast, Put, Theme},
    world::{FAR, Kind, Land, NEAR, Tree, hash, noise, smooth},
};
use gpui::RenderImage;
use std::{f32::consts::PI, sync::Arc};

pub struct Balloons;

const MADDER: Tone = (0xC2614A, 0xB24A35);
const CREAM: Tone = (0xE6D6B4, 0xF1E2BF);
const OCHRE: Tone = (0xD9A24A, 0xD0922F);
const SLATE: Tone = (0x5F82A3, 0x486C8E);
const SAGE: Tone = (0x86A080, 0x6B8A67);
const FLAME: u32 = 0xFFCB73;
/// What the shade of the cloth goes to.
const DUSK: Tone = (0x15171C, 0x2B2622);

/// How the cloth is sewn.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Cloth { Gores, Belt, Bands, Chevrons }
/// One of them: its cloth, its two colours, the half of its width and whether its burner is lit at night.
struct Balloon { cloth: Cloth, tones: [Tone; 2], round: f32, lit: bool }
const ALL: [Balloon; 8] = [
    Balloon { cloth: Cloth::Gores, tones: [MADDER, CREAM], round: 40.0, lit: true },
    Balloon { cloth: Cloth::Chevrons, tones: [OCHRE, CREAM], round: 27.0, lit: true },
    Balloon { cloth: Cloth::Belt, tones: [SLATE, CREAM], round: 19.0, lit: false },
    Balloon { cloth: Cloth::Bands, tones: [SAGE, CREAM], round: 12.0, lit: true },
    Balloon { cloth: Cloth::Gores, tones: [OCHRE, MADDER], round: 8.0, lit: false },
    Balloon { cloth: Cloth::Belt, tones: [MADDER, CREAM], round: 5.5, lit: true },
    Balloon { cloth: Cloth::Gores, tones: [MADDER, CREAM], round: 18.0, lit: true },
    Balloon { cloth: Cloth::Belt, tones: [SLATE, CREAM], round: 10.0, lit: false },
];

/// Where one hangs: which it is and the middle of its cloth, with `d` as a part of the height there is or in points.
type Hung = (u16, f32, f32);
/// Clear of the words and of the field under them: the big ones over and beside the greeting, the small ones low, over the hills.
const WIDE: [Hung; 9] = [
    (0, -346.0, 0.78), (1, 338.0, 0.60), (3, -520.0, 0.42), (7, -236.0, 0.185), (2, 566.0, 0.62), (4, 214.0, 0.195), (5, 92.0, 0.165), (5, -128.0, 0.155), (1, -700.0, 0.66),
];
const SMALL: [Hung; 5] = [(6, 24.0, -53.0), (7, -20.0, -36.0), (5, 57.0, -44.0), (3, -112.0, -58.0), (4, 122.0, -52.0)];
/// In a strip there is no room but for the ones that are far.
const LOW: [Hung; 6] = [(3, -262.0, -62.0), (4, -196.0, -52.0), (5, -318.0, -44.0), (3, 236.0, -64.0), (5, 296.0, -50.0), (4, 420.0, -60.0)];
/// Those of this land, for a sky whose top is at `top`.
fn hung(land: &Land, top: f32) -> impl Iterator<Item = Hung> {
    let (list, part) = if !land.full { (&SMALL[..], 1.0) } else if top > -240.0 { (&LOW[..], 1.0) } else { (&WIDE[..], top) };
    list.iter().map(move |&(n, x, d)| (n, x, (d * part).round()))
}

impl Balloon {
    /// From the middle of its cloth: up to its crown, down to its mouth, and to the foot of its basket.
    const MOUTH: f32 = 1.26;
    fn basket(&self) -> (f32, f32, f32) { (1.60 * self.round + 1.0, 1.60 * self.round + (0.27 * self.round).max(2.5) + 1.0, (0.14 * self.round).max(1.5)) }
    fn size(&self) -> (i32, i32) { (2 * (self.round.ceil() as i32 + 2), (self.round + self.basket().1).ceil() as i32 + 3) }
    /// Half of its width at `v` over its middle, both as parts of its half: round above, drawn in to the mouth below.
    fn half(v: f32) -> f32 {
        const FROM: f32 = -0.22;
        if !(-Balloon::MOUTH..=1.0).contains(&v) { return 0.0; }
        if v >= FROM { return (1.0 - v * v).sqrt(); }
        let long = Balloon::MOUTH + FROM;
        let t = (FROM - v) / long;
        let (a, b, ga, gb) = (0.9755, 0.19, FROM / 0.9755 * long, -0.62);
        (2.0 * t.powi(3) - 3.0 * t * t + 1.0) * a + (t.powi(3) - 2.0 * t * t + t) * ga + (3.0 * t * t - 2.0 * t.powi(3)) * b + (t.powi(3) - t * t) * gb
    }
    /// Which of its two colours is at `turn` round it and `v` up, and whether a seam is there.
    fn sewn(&self, turn: f32, v: f32, half: f32) -> (usize, bool) {
        let count = if self.round > 15.0 { 8.0 } else { 5.0 };
        let gore = (turn / PI + 0.5) * count + if self.round > 15.0 { 0.0 } else { 0.5 };
        let part = gore.rem_euclid(1.0);
        // As wide as a dot wherever it is.
        let seam = self.round > 15.0 && part * half * self.round * turn.cos().max(0.05) * PI / count < 0.9;
        let which = match self.cloth {
            Cloth::Gores => gore.floor() as i32 & 1,
            Cloth::Belt => i32::from((-0.12..0.20).contains(&v) || v > 0.84),
            Cloth::Bands => ((v + 1.3) / 0.36).floor() as i32 & 1,
            Cloth::Chevrons => { let point = (part - 0.5).abs() * 0.52; i32::from((-0.30..-0.06).contains(&(v - point)) || (0.10..0.34).contains(&(v - point)) || v > 0.88) }
        };
        (which as usize, seam)
    }
    fn draw(&self, s: &Style) -> Arc<RenderImage> {
        let (wide, tall) = self.size();
        let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
        let (r, dusk) = (self.round, tone(DUSK, s.dark));
        let (high, low, half_basket) = self.basket();
        let near = r > 15.0;
        for y in 0..tall {
            for x in 0..wide {
                let (dx, up) = (x as f32 + 0.5 - wide as f32 / 2.0, r + 1.0 - (y as f32 + 0.5));
                let (px, py, v) = (x as usize, y as usize, up / r);
                let half = Balloon::half(v);
                if dx.abs() < half * r {
                    let turn = (dx / (half * r)).clamp(-1.0, 1.0).asin();
                    let (which, seam) = self.sewn(turn, v, half);
                    let face = turn.cos() * (1.0 - (v.max(-0.5) * 0.8).powi(2)).max(0.0).sqrt();
                    // Its light is high at the right.
                    let light = (0.12 + 0.52 * turn.sin() * half + 0.42 * v.max(-0.8) + 0.52 * face).clamp(0.0, 1.0);
                    // Strokes that go round the cloth and sag as it turns.
                    let round = up + 0.26 * r * half * turn.cos();
                    let stroke = near && round.rem_euclid(3.0) < 1.0;
                    let shade = if stroke { 0.62 * (1.0 - smooth(light / 0.62)) } else { 0.0 } + if order(x, y) > light * 1.9 + 0.10 { 0.24 } else { 0.0 };
                    let edge = half * r - dx.abs() < 1.0 || Balloon::half((up + 1.0) / r) * r <= dx.abs();
                    let mut colour = tone(self.tones[which], s.dark);
                    // By night the cloth is dim, but for what the burner gives it from inside.
                    let inside = if s.dark && self.lit { smooth(1.0 - (dx / r).hypot(v + 0.95) / 1.75) } else { 0.0 };
                    if s.dark { colour = mix(colour, dusk, 0.34 * (1.0 - inside)); colour = mix(colour, FLAME, 0.52 * inside); }
                    else if light > 0.80 && order(x, y) < (light - 0.80) * 3.0 { colour = mix(colour, 0xFFFFFF, 0.30); }
                    let shade = shade * (1.0 - 0.7 * inside) + if seam { 0.26 } else { 0.0 } + if edge { 0.34 } else { 0.0 };
                    sheet.tint(px, py, mix(colour, dusk, shade.min(0.74)), 0.97);
                    continue;
                }
                let v = -up;
                // The burner under the mouth, the ropes and the wicker.
                if near && dx.abs() < 0.05 * r + 0.4 && (Balloon::MOUTH * r..1.40 * r).contains(&v) { if s.dark && self.lit { sheet.tint(px, py, FLAME, 0.95); } else { sheet.set(px, py, 0.5); } continue; }
                if (high..low).contains(&v) && dx.abs() < half_basket {
                    let rim = v < high + 1.0 || (dx.abs() > half_basket - 1.0 && near);
                    sheet.set(px, py, if rim || !near { 0.86 } else if (x + y) % 2 == 0 { 0.66 } else { 0.40 });
                    continue;
                }
                if (Balloon::MOUTH * r..high).contains(&v) {
                    let rope = |a: f32, b: f32| rod((dx.abs(), v), (a * r, Balloon::MOUTH * r), (b, high), 0.5) < 0.0;
                    if rope(0.18, (half_basket - 0.5).max(0.5)) { sheet.set(px, py, if near { 0.56 } else { 0.40 }); }
                }
            }
        }
        sheet.image()
    }
}
/// One colour with `much` of another.
fn mix(a: u32, b: u32, much: f32) -> u32 {
    let part = |shift: u32| { let (a, b) = ((a >> shift & 255) as f32, (b >> shift & 255) as f32); ((a + (b - a) * much.clamp(0.0, 1.0)).round() as u32) << shift };
    part(16) | part(8) | part(0)
}

/// The hills of the valley: they open in the middle, where the river comes from.
fn crest(land: &Land, layer: usize, x: f32) -> f32 {
    let (k, side) = (land.k, |from: f32, over: f32| smooth((x.abs() - from) / over));
    -match (land.full, layer) {
        (true, 1) => 10.0 + k * (44.0 + 16.0 * downs::swell(x, 120.0, 1821) + 104.0 * side(90.0, 520.0) * (0.62 + 0.38 * noise(x / 170.0, 1823))),
        (true, _) => 24.0 + 16.0 * k + 6.0 * downs::swell(x, 90.0, 1825) + 40.0 * k * side(150.0, 420.0) * (0.5 + 0.5 * noise(x / 140.0, 1827)),
        (false, 1) => 24.0 + 6.0 * downs::swell(x, 50.0, 1829) + 26.0 * side(26.0, 90.0),
        (false, _) => 14.0 + 5.0 * downs::swell(x, 44.0, 1831) + 9.0 * side(50.0, 90.0),
    }
}
/// The river on the near land: how far a point is from its middle, in halves of its width there. It winds and widens as it comes.
fn river(land: &Land, x: f32, d: f32) -> f32 {
    let deep = (d - crest(land, NEAR, x)).max(0.0);
    let (at, swing, long, wide) = if land.full { (26.0, 40.0, 38.0, 2.5 + 0.60 * deep) } else { (-2.0, 13.0, 13.0, 1.5 + 0.42 * deep) };
    let part = deep / long;
    (x - at - swing * part.min(1.4) * (part * 5.2).sin() - 0.9 * deep) / wide
}
/// Hedgerow trees, small and mostly round, none in the water.
fn woods(land: &Land, from: f32, to: f32) -> Vec<Tree> {
    land.trees(from, to).into_iter().filter_map(|mut t| {
        if hash(t.x as i32, 1841) > 0.62 || (t.x - 26.0).abs() < if land.full { 70.0 } else { 34.0 } { return None; }
        if hash(t.x as i32, 1842) < 0.62 { t.kind = Kind::Round; }
        t.tall = ((t.tall * 0.58).clamp(12.0, 30.0) / 3.0).round() * 3.0;
        t.root = (crest(land, NEAR, t.x) + 6.0 + (hash(t.x as i32, 1843) * 8.0).floor()).min(-3.0).round();
        Some(t)
    }).collect()
}

impl Theme for Balloons {
    fn key(&self) -> &'static str { "balloons" }
    fn title(&self) -> &'static str { mark!("Globos") }
    fn view(&self) -> f32 { 10.0 }

    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        if layer == GROUND { return engrave::piece(s, layer, at); }
        let land = s.land;
        // The mountains of always close the valley, far behind it.
        if layer == FAR { return engrave::range(s, layer, at, &|cols: &Columns, _, x| (crest(&land, 1, x as f32 + 0.5) - 2.0).min(cols.edge[(x - cols.from) as usize].0), &|_, _| false); }
        let trees = woods(&land, (at * engrave::TILE) as f32 - 30.0, ((at + 1) * engrave::TILE) as f32 + 30.0);
        let k = if land.full { land.k } else { 0.6 };
        let top = |x: f32| crest(&land, layer, x);
        let cut = |x: f32| if layer == NEAR { downs::foot(x) } else { downs::foot(x).min(crest(&land, NEAR, x) - 1.0) };
        let hidden = |x: f32, d: f32| trees.iter().any(|t| t.hides(x, d));
        // The river is the bare paper between its two banks, with a few level strokes.
        let water = |x: f32, d: f32| {
            let (off, next) = (river(&land, x, d).abs(), river(&land, x + 1.0, d).abs().max(river(&land, x - 1.0, d).abs()));
            if off >= 1.0 { return None; }
            Some(if next >= 1.0 { 1.5 } else if (d.floor() as i32).rem_euclid(4) == 0 && noise(x / 5.0 + d * 1.7, 1845) > 0.52 { 0.80 } else { 0.0 })
        };
        let (ink, mist) = if layer == NEAR { (0.31, 70.0) } else { (0.24, 78.0 * k) };
        downs::print(s, at, &Hill { ink, mist, seed: 1850 + 20 * layer as i32, face: Face::Plots, top: &top, cut: &cut, hidden: &hidden, over: if layer == NEAR { Some(&water) } else { None }, work: None })
    }
    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { woods(land, from, to) }

    fn prop(&self, s: &Style, n: u16) -> Arc<RenderImage> { ALL[n as usize % ALL.len()].draw(s) }
    fn cast(&self, c: &mut Cast) {
        // The far ones first, so that a near one is in front.
        let mut all: Vec<Hung> = hung(&c.style.land, c.top).collect();
        all.sort_by(|a, b| ALL[a.0 as usize].round.total_cmp(&ALL[b.0 as usize].round));
        for (n, x, d) in all {
            let (own, (wide, tall)) = (&ALL[n as usize], ALL[n as usize].size());
            let left = x - wide as f32 / 2.0;
            if left > c.to || left + (wide as f32) < c.from { continue; }
            c.shots.stands.push(Put::whole((c.prop)(n), left, d - own.round - 1.0, wide as f32, tall as f32));
            if own.lit && c.night > 0.0 { foliage::glow(&mut c.shots.dots, x, d + 0.9 * own.round, own.round * 1.5, FLAME, 0.34 * c.night); }
        }
    }
    fn covers(&self, land: &Land, top: f32, x: f32, d: f32) -> bool {
        hung(land, top).any(|(n, bx, bd)| { let r = ALL[n as usize].round; let half = Balloon::half((bd - d) / r); half > 0.0 && (x - bx).abs() < half * r + 2.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::landscape::theme::Landscape;
    #[test]
    fn a_balloon_is_round_above_drawn_in_below_and_fits_its_picture() {
        // No step where the sphere becomes the mouth.
        for n in -125..99 { let v = n as f32 / 100.0; assert!((Balloon::half(v) - Balloon::half(v + 0.01)).abs() < 0.15, "{v}"); }
        assert!(Balloon::half(0.0) > 0.99 && Balloon::half(-1.2) < 0.30 && Balloon::half(1.1) == 0.0 && Balloon::half(-1.3) == 0.0);
        for dark in [true, false] {
            let s = Style { land: Land::new(true, 650.0), dark, ink: [120; 3], scale: 1, theme: Landscape::Balloons, words: [0; 3], len: 128 };
            for own in &ALL {
                let (image, (w, h)) = (own.draw(&s), own.size());
                let dots = image.as_bytes(0).unwrap();
                let seen = |x: i32, y: i32| dots[((y * w + x) * 4 + 3) as usize] > 0;
                assert!((0..h).all(|y| !seen(0, y) && !seen(w - 1, y)) && (0..w).all(|x| !seen(x, h - 1)), "{}", own.round);
                // Its cloth hides what is behind it.
                assert!(dots[(((own.round as i32 + 1) * w + w / 2) * 4 + 3) as usize] > 240);
            }
        }
    }
    #[test]
    fn they_leave_the_words_and_each_other_free_and_no_star_shines_through() {
        for foot in [420.0f32, 650.0, 900.0] {
            let land = Land::new(true, foot);
            let all: Vec<Hung> = hung(&land, -foot).collect();
            for &(n, x, d) in &all {
                let own = &ALL[n as usize];
                // At the sides of the greeting, or low and small under it.
                assert!(x.abs() - own.round >= 290.0 || (own.round <= 10.0 && d > -0.32 * foot), "{foot} {x}");
                assert!(d + own.basket().1 < crest(&land, NEAR, x), "{foot} {x}");
                assert!(Balloons.covers(&land, -foot, x, d) && !Balloons.covers(&land, -foot, x, d - own.round - 4.0));
            }
            for (n, a) in all.iter().enumerate() { for b in &all[n + 1..] { assert!((a.1 - b.1).hypot(a.2 - b.2) > 2.0 * (ALL[a.0 as usize].round + ALL[b.0 as usize].round), "{foot} {a:?} {b:?}"); } }
        }
        // The small chat and a strip have theirs, all under their top.
        for (land, top) in [(Land::new(false, 300.0), -79.0), (Land::new(true, 350.0), -112.0)] {
            assert!(hung(&land, top).count() >= 4 && hung(&land, top).all(|(n, _, d)| d - ALL[n as usize].round > top));
        }
    }
}
