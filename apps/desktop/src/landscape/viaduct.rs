//! Viaduct: a railway carried on tall stone arches from one hill to another, with a very small train crossing it. The far hills and
//! the sky are seen through the openings. The colour is only that of the coaches and, by night, of their windows.
//!
//! All of it is printed with the land, as part of the nearest hill: nothing here moves or asks for a frame.
use super::{
    downs::{self, Face, Hill, Mark, Work},
    engrave::{self, GROUND, Piece, Style, order},
    foliage::{Tone, tone},
    pet::rod,
    theme::Theme,
    world::{FAR, Kind, Land, NEAR, Tree, cloud, hash, noise, smooth},
};

pub struct Viaduct;

const COACH: Tone = (0xB4604A, 0x97402F);
const ROOF: Tone = (0x8A4A3C, 0x5E2A21);
const PANE: Tone = (0xFFD58A, 0xF3DDA6);

/// The measures of the bridge, in points: the top of its parapet as `d`, from one pier to the next, half a pier at its narrowest,
/// and how much there is over the crown of an arch.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Bridge { top: f32, pitch: f32, pier: f32, crown: f32 }
/// Where a dot of the bridge is.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stone { Parapet(f32), Cornice, Wall(f32), Ring(f32, f32), Impost, Pier(f32, f32), Reveal }
impl Bridge {
    fn of(land: &Land) -> Bridge {
        if land.full { Bridge { top: -(48.0 + 74.0 * land.k).round(), pitch: 42.0, pier: 4.0, crown: 11.0 } } else { Bridge { top: -46.0, pitch: 25.0, pier: 2.4, crown: 8.0 } }
    }
    /// Half of an opening at its widest.
    fn round(&self) -> f32 { self.pitch / 2.0 - self.pier }
    /// Whether the opening of an arch is at `dx` from its middle and `h` under the parapet.
    fn open(&self, dx: f32, h: f32) -> bool {
        let (r, spring) = (self.round(), self.crown + self.round());
        // The piers are wider towards their foot.
        if h < spring { dx.hypot(h - spring) < r } else { dx.abs() < r - (h - spring) * 0.02 }
    }
    /// What there is at a point: `None` is the air, over the bridge or through it.
    fn at(&self, x: f32, d: f32) -> Option<Stone> {
        let h = d - self.top;
        if h < 0.0 { return None; }
        if h < 3.0 { return Some(Stone::Parapet(h)); }
        if h < 4.0 { return Some(Stone::Cornice); }
        let dx = x.rem_euclid(self.pitch) - self.pitch / 2.0;
        let (r, spring) = (self.round(), self.crown + self.round());
        if self.open(dx, h) {
            // Seen a little from the right: the thickness of each pier shows at one side of the opening, and is in the shade.
            return (!self.open(dx - self.pitch * 0.085, h - 1.0)).then_some(Stone::Reveal);
        }
        let far = dx.hypot(h - spring);
        if h < spring && far < r + self.pitch * 0.06 { return Some(Stone::Ring(far - r, (h - spring).atan2(dx))); }
        if (spring..spring + 1.6).contains(&h) { return Some(Stone::Impost); }
        // From the middle of the pier.
        let from = if dx > 0.0 { dx - self.pitch / 2.0 } else { dx + self.pitch / 2.0 };
        Some(if h < spring { Stone::Wall(from) } else { Stone::Pier(from, self.pier + (h - spring) * 0.02) })
    }
    fn mark(&self, s: &Style, x: f32, d: f32) -> Option<Mark> {
        let stone = self.at(x, d)?;
        let (h, k) = (d - self.top, self.pitch / 42.0);
        let (ix, row) = (x.floor() as i32, (h / 4.0).floor());
        // By night the ink is the light and by day the shade.
        let by = |light: f32| if s.dark { light } else { 1.0 - light };
        let grain = |light: f32| if order(ix, d.floor() as i32) < by(light) { 0.40 } else { 0.13 };
        // A joint of the courses, seldom whole.
        let joint = h.rem_euclid(4.0) < 1.0 && cloud(x / 7.0, row, 1701) > 0.42 || (x + row * 5.0).rem_euclid(9.0) < 1.0 && hash((x / 9.0) as i32, row as i32) > 0.55;
        let foot = 1.0 - 0.35 * smooth((h - 40.0 * k) / (70.0 * k));
        Some(Mark::Ink(foot * match stone {
            Stone::Parapet(h) => if h < 1.0 { 0.62 } else { grain(0.72) },
            Stone::Cornice => 0.56,
            Stone::Ring(deep, turn) => if deep < 1.0 { 0.60 } else if (turn * self.round() / 3.4).rem_euclid(1.0) < 0.28 { 0.46 } else { grain(0.78) },
            Stone::Impost => 0.54,
            // Over each pier a strip stands out of the wall.
            Stone::Wall(from) => if (from.abs() - self.pier * 0.8).abs() < 0.5 { 0.44 } else if joint { 0.36 } else { grain(0.50) },
            Stone::Pier(from, half) => if half - from.abs() < 1.0 { if from > 0.0 { 0.60 } else { 0.48 } } else if joint { 0.40 } else { grain(0.42 + 0.34 * from / half) },
            Stone::Reveal => if s.dark { if order(ix, d.floor() as i32) < 0.34 { 0.24 } else { 0.10 } } else if order(ix, d.floor() as i32) < 0.80 { 0.52 } else { 0.26 },
        }))
    }
}

/// The train: where the front of its engine is, how many coaches it takes and how many puffs its smoke has. It runs to the right.
struct Train { nose: f32, rail: f32, coaches: i32, puffs: i32 }
/// From the front of the engine to the first coach, and from a coach to the next.
const ENGINE: f32 = 29.0;
const COUPLED: f32 = 19.0;
impl Train {
    fn of(land: &Land) -> Train { Train { nose: if land.full { 132.0 } else { 68.0 }, rail: Bridge::of(land).top, coaches: if land.full { 5 } else { 2 }, puffs: if land.full { 17 } else { 11 } } }
    /// How high its smoke gets.
    const HIGH: f32 = 40.0;
    /// And how far back all of it reaches.
    const LONG: f32 = 170.0;
    fn mark(&self, s: &Style, x: f32, d: f32) -> Option<Mark> {
        // Back from the front of the engine and up from the rail.
        let (u, v) = (self.nose - x, self.rail - d);
        if !(0.0..Train::HIGH).contains(&v) || !(-1.0..Train::LONG).contains(&u) { return None; }
        let dark = s.dark;
        let iron = |lit: bool| Some(Mark::Ink(if lit { 0.92 } else if dark { 0.50 } else { 0.80 }));
        // The boiler with its chimney and its dome, the cab and the tender.
        if v < 10.0 && u < ENGINE - 1.0 {
            if rod((u, v), (2.6, 3.8), (13.0, 3.8), 2.5) < 0.0 { return iron(v > 5.0 || u < 1.4); }
            if (3.0..5.0).contains(&u) && v > 5.0 || (2.4..5.6).contains(&u) && v > 9.0 || (8.4..10.6).contains(&u) && (5.0..7.6).contains(&v) { return iron(true); }
            if (12.6..18.6).contains(&u) && v < 8.4 { return if (14.4..16.8).contains(&u) && (4.6..6.8).contains(&v) { Some(Mark::Tint(tone(PANE, dark), 0.95)) } else { iron(v > 7.4) }; }
            if (20.0..27.6).contains(&u) && v < 5.4 { return iron(v > 4.4); }
            if v < 1.4 && u > 0.0 { return iron(false); }
        }
        let back = u - ENGINE;
        if back >= 0.0 && back < self.coaches as f32 * COUPLED && v < 8.0 {
            let own = back.rem_euclid(COUPLED);
            if own >= COUPLED - 2.0 { return (v < 2.0).then_some(Mark::Ink(0.5)); }
            let round = own < 1.0 || own >= COUPLED - 3.0;
            if v >= 7.0 { return (!round).then_some(Mark::Tint(tone(ROOF, dark), 0.95)); }
            let pane = (3.0..5.0).contains(&v) && (own - 1.0).rem_euclid(3.0) < 2.0 && (1.0..COUPLED - 3.0).contains(&own);
            return Some(if pane { Mark::Tint(tone(PANE, dark), 0.95) } else { Mark::Tint(tone(if v < 1.0 || v >= 6.0 { ROOF } else { COACH }, dark), 0.92) });
        }
        // The smoke lies back over the coaches, wider and thinner the older it is.
        let mut best = (0.0f32, 0.0f32);
        for n in 0..self.puffs {
            let age = n as f32;
            // They leave the chimney close together and part as they swell.
            let middle = (4.0 + 1.5 * age + 0.32 * age * age, 11.0 + 3.7 * age.powf(0.52) + 1.4 * (hash(n, 1711) - 0.5));
            let deep = 1.5 + 0.46 * age - (u - middle.0).hypot((v - middle.1) * 1.2) - 1.3 * cloud(u / 2.6 + 40.0, v / 2.6, 1712) * (age / 6.0).min(1.0);
            if deep > best.0 { best = (deep, 1.0 - age / (self.puffs as f32 + 0.5)); }
        }
        let (deep, young) = best;
        if deep <= 0.0 { return None; }
        // A line on its back and a grain under it, as in the clouds.
        if deep < 1.0 { return Some(Mark::Ink(0.08 + 0.34 * young)); }
        (order(x.floor() as i32, d.floor() as i32) < 0.14 + 0.62 * young).then_some(Mark::Ink(0.10 + 0.30 * young))
    }
}

/// The crest of a hill. The nearest ones open in a valley for the piers and, at both sides, rise over the rails and take them.
fn crest(land: &Land, layer: usize, x: f32) -> Option<f32> {
    let (k, full, deck) = (land.k, land.full, -Bridge::of(land).top);
    let out = |from: f32, over: f32| smooth((x.abs() - from) / over);
    Some(-match (full, layer) {
        (true, FAR) => k * (74.0 + 74.0 * downs::swell(x, 210.0, 1721) + 104.0 * out(150.0, 420.0) * (0.55 + 0.45 * noise(x / 160.0, 1723))),
        (true, 1) => k * (34.0 + 42.0 * downs::swell(x, 150.0, 1725) + 62.0 * out(210.0, 330.0) * (0.45 + 0.55 * noise(x / 130.0, 1727))),
        (true, _) => 9.0 + 26.0 * k * downs::swell(x, 104.0, 1729) + deck * 1.12 * smooth((x.abs() - if x < 0.0 { 330.0 } else { 392.0 }) / 190.0) * (0.86 + 0.28 * noise(x / 120.0, 1731)),
        (false, FAR) => return None,
        (false, 1) => 17.0 + 26.0 * downs::swell(x, 76.0, 1733) + 16.0 * out(70.0, 110.0),
        (false, _) => 7.0 + 11.0 * downs::swell(x + 20.0, 46.0, 1735) + deck * 1.15 * smooth((x.abs() - if x < 0.0 { 96.0 } else { 74.0 }) / 58.0),
    })
}
/// Those of always stood on these hills: low ones in the valley, so that the arches are seen whole, and none where the hill meets
/// the bridge.
fn woods(land: &Land, from: f32, to: f32) -> Vec<Tree> {
    let deck = Bridge::of(land).top;
    land.trees(from, to).into_iter().filter_map(|mut t| {
        let own = |salt: i32| hash(t.x as i32, 1741 + salt);
        let (keep, round, root) = (own(0), own(1), own(2));
        let ground = crest(land, NEAR, t.x)?;
        // Over the rails on both of its sides: none of it is in front of the bridge.
        let side = Tree::spread(t.kind, t.tall) + 2.0;
        let over = [-side, side].iter().all(|by| crest(land, NEAR, t.x + by).is_some_and(|d| d < deck));
        if !over {
            if keep > 0.55 || ground < deck + if land.full { 34.0 } else { 22.0 } { return None; }
            if round < 0.6 { t.kind = Kind::Round; }
            t.tall = t.tall.min(if land.full { 21.0 } else { 15.0 });
        }
        t.root = (ground + 5.0 + (root * 4.0).floor()).min(-2.0).round();
        Some(t)
    }).collect()
}

impl Theme for Viaduct {
    fn key(&self) -> &'static str { "viaduct" }
    fn title(&self) -> &'static str { mark!("Viaducto") }
    fn view(&self) -> f32 { 30.0 }

    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        if layer == GROUND { return engrave::piece(s, layer, at); }
        let land = s.land;
        crest(&land, layer, 0.0)?;
        let (bridge, train, k) = (Bridge::of(&land), Train::of(&land), if land.full { land.k } else { 0.5 });
        let trees = woods(&land, (at * engrave::TILE) as f32 - 30.0, ((at + 1) * engrave::TILE) as f32 + 30.0);
        let top = |x: f32| crest(&land, layer, x).unwrap_or(0.0);
        let cut = |x: f32| (layer + 1..=NEAR).filter_map(|near| crest(&land, near, x)).fold(downs::foot(x), |low, near| low.min(near - if layer + 1 == NEAR { 0.0 } else { 2.0 }));
        // Through the openings the far hills are seen; behind the stone, and behind the iron, they are not.
        let hidden = |x: f32, d: f32| trees.iter().any(|t| t.hides(x, d)) || layer < NEAR && (bridge.at(x, d).is_some() || d > bridge.top - 9.0 && train.mark(s, x, d).is_some());
        let work = |x: f32, d: f32| if trees.iter().any(|t| t.hides(x, d)) { None } else { train.mark(s, x, d).or_else(|| bridge.mark(s, x, d)) };
        let (ink, mist) = match layer { FAR => (0.19, 84.0 * k), 1 => (0.23, 58.0 * k), _ => (0.31, 64.0 * k) };
        downs::print(s, at, &Hill {
            ink, mist, seed: 1750 + 20 * layer as i32, face: Face::Pasture, top: &top, cut: &cut, hidden: &hidden, over: None,
            work: (layer == NEAR).then(|| Work { at: &work, top: bridge.top - Train::HIGH }),
        })
    }
    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { woods(land, from, to) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::landscape::theme::Landscape;
    fn style(full: bool, dark: bool) -> Style { Style { land: Land::new(full, 650.0), dark, ink: if dark { [236; 3] } else { [30; 3] }, scale: 1, theme: Landscape::Viaduct, words: [0; 3], len: 128 } }
    #[test]
    fn the_bridge_is_open_under_its_arches_and_both_hills_take_the_rails() {
        // From the lowest window to a tall one, and the small chat.
        for land in [Land::new(true, 300.0), Land::new(true, 420.0), Land::new(true, 900.0), Land::new(false, 300.0)] {
            let bridge = Bridge::of(&land);
            let (middle, spring) = (bridge.pitch / 2.0, bridge.top + bridge.crown + bridge.round());
            assert_eq!((bridge.at(middle, spring), bridge.at(middle, bridge.top - 1.0)), (None, None));
            assert!(matches!(bridge.at(0.0, spring + 8.0), Some(Stone::Pier(..))) && matches!(bridge.at(middle, bridge.top + 6.0), Some(Stone::Wall(_) | Stone::Ring(..))));
            let ends = if land.full { [-620.0, 640.0] } else { [-170.0, 150.0] };
            assert!(ends.iter().all(|&x| crest(&land, NEAR, x).unwrap() < bridge.top), "{land:?}");
            // In the middle there is a valley to cross.
            assert!((-20..=20).all(|n| crest(&land, NEAR, n as f32 * 3.0).unwrap() > spring));
        }
    }
    #[test]
    fn the_train_is_whole_on_the_bridge_and_no_tree_is_in_front_of_it() {
        for full in [true, false] {
            let s = style(full, true);
            let (bridge, train) = (Bridge::of(&s.land), Train::of(&s.land));
            let tail = train.nose - ENGINE - train.coaches as f32 * COUPLED;
            for n in 0..=(train.nose - tail) as i32 { assert!(crest(&s.land, NEAR, tail + n as f32).unwrap() > bridge.top + 4.0); }
            assert!(train.mark(&s, train.nose - ENGINE - 8.0, bridge.top - 2.0).is_some_and(|m| matches!(m, Mark::Tint(..))));
            assert!(woods(&s.land, tail, train.nose).iter().all(|t| t.root - t.tall > bridge.top));
            // Its smoke ends before the limits that spare looking for it.
            let far = |x: f32, d: f32| train.mark(&s, x, d).is_none();
            assert!((0..Train::HIGH as i32).all(|v| far(train.nose - Train::LONG + 1.0, bridge.top - v as f32 - 0.5)) && (0..Train::LONG as i32).all(|u| far(train.nose - u as f32, bridge.top - Train::HIGH + 0.5)));
        }
    }
    #[test]
    fn it_is_printed_by_day_and_by_night_with_its_colour() {
        for (full, dark) in [(true, true), (true, false), (false, true), (false, false)] {
            let s = style(full, dark);
            let piece = Viaduct.piece(&s, NEAR, 0).unwrap();
            let dots = piece.image.as_bytes(0).unwrap();
            assert!(dots.chunks(4).filter(|c| c[3] > 40).count() > 2500, "{full} {dark}");
            // Blue goes first: the coaches are the only thing that is red.
            assert!(dots.chunks(4).filter(|c| c[3] > 200 && c[2] as i32 - c[0] as i32 > 40).count() > 80, "{full} {dark}");
        }
    }
}
