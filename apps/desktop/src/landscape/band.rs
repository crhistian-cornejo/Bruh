//! A long low strip of the engraved land, for the head of a page: the same drawings, printed once into one still picture, faded to
//! nothing downwards and at its sides, and quieter behind whatever is to be read over it.
use super::{engrave::{self, Style, TILE}, theme::{Cast, Landscape, Put, Shots, Touched}, thumbnail::Canvas, wind::Wind, world::{Land, NEAR, hash, smooth}};
use gpui::RenderImage;
use std::{collections::HashMap, sync::Arc};

/// The strength of the whole strip against the land of a new chat: there is text all over it.
const STRENGTH: f32 = 0.96;
/// How far in from each side the land comes to be whole.
const SIDES: f32 = 56.0;
/// How much of the land is left right behind what is read, and how far around that it comes back.
const HUSH: f32 = 0.3;
const AROUND: f32 = 22.0;
/// Over how many points the land climbs towards where the strip gets low.
const CLIMB: f32 = 150.0;

/// A place to keep calm: its middle, half its width and half its height, in points, and how much of the land stays.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Calm { pub x: i32, pub y: i32, pub half: i32, pub tall: i32, pub bare: bool }

/// All that decides the picture: the same one is never printed twice. Sizes in points.
#[derive(Clone, PartialEq, Debug)]
pub struct Band {
    pub theme: Landscape, pub ink: [u8; 3], pub dark: bool, pub scale: usize,
    pub wide: i32, pub tall: i32,
    /// Where the middle of the land stands: it opens there, under the title.
    pub middle: i32,
    /// Half of the width of the column that is under the title: a grove stands at each of its sides.
    pub half: i32,
    /// From `x` on the strip may only be `low` points high: what stands under it there is not to be drawn over.
    pub low: Option<(i32, i32)>,
    /// Where the moon or the sun stands, if there is room for it.
    pub orb: Option<i32>,
    pub calm: Vec<Calm>,
    /// Round corners at the top, for the small chat.
    pub round: i32,
}

impl Band {
    /// Where the meadow would be: low, so that the three ranges and their woods stand in the strip. The meadow itself is left out,
    /// its long flat lines read as noise between the controls.
    fn ground(&self) -> f32 { (self.tall as f32 - 24.0).max(64.0) }
    fn floor(&self, x: f32) -> f32 {
        let tall = self.tall as f32;
        let Some((from, low)) = self.low else { return tall };
        tall + (low as f32 - tall) * smooth((x - (from as f32 - 56.0)) / 56.0)
    }
    /// How many points the land is raised at `x`, to show its crests where the strip is low.
    fn climb(&self, x: f32) -> f32 {
        let Some((from, _)) = self.low else { return 0.0 };
        (self.ground() - 92.0).max(0.0) * smooth((x - (from as f32 - CLIMB)) / CLIMB)
    }
    /// How much of the print is left at a point.
    fn seen(&self, x: f32, y: f32) -> f32 {
        let wide = self.wide as f32;
        let side = smooth(x.min(wide - x) / (wide * 0.08).min(SIDES));
        let floor = self.floor(x);
        let down = smooth((floor - y) / (floor * 0.46));
        let mut level = STRENGTH * side * down;
        for c in &self.calm {
            // How far outside of the place, with its corners round.
            let (dx, dy) = (((x - c.x as f32).abs() - c.half as f32).max(0.0), ((y - c.y as f32).abs() - c.tall as f32).max(0.0));
            let keep = if c.bare { 0.0 } else { HUSH };
            level *= keep + (1.0 - keep) * smooth(dx.hypot(dy) / AROUND);
        }
        let r = self.round as f32;
        if r > 0.0 {
            let (dx, dy) = ((r - x).max(x - (wide - r)).max(0.0), (r - y).max(0.0));
            level *= ((r - 3.0 - dx.hypot(dy)) / 8.0).clamp(0.0, 1.0);
        }
        level
    }

    /// Prints it. It takes some milliseconds: away from the thread that draws.
    pub fn print(&self) -> Arc<RenderImage> {
        let theme = self.theme.theme();
        let (scale, wide, tall) = (self.scale, self.wide.max(1) as f32, self.tall.max(1) as f32);
        let ground = self.ground().round();
        // The three ranges of the big land, and in a narrow page the two of the small chat: its summits are closer together.
        let land = Land::new(self.wide >= 420, 350.0);
        let s = Style { land, dark: self.dark, ink: self.ink, scale, theme: self.theme, words: [0; 3], len: 24 };
        let mut all = Canvas { sheet: image::RgbaImage::new((self.wide.max(1) as usize * scale) as u32, (self.tall.max(1) as usize * scale) as u32), scale: scale as f32 };
        // `x` of the world at the left of the picture.
        let left = -self.middle as f32;
        let lifted = |x: f32| self.climb(x).round();
        let climb = |column: i64| (self.climb(column as f32 / scale as f32) * scale as f32).round() as i64;

        // The sky: stars by night, a cloud here and there, and the moon or the sun.
        let ink = [self.ink[2], self.ink[1], self.ink[0]];
        let dot = |all: &mut Canvas, x: f32, y: f32, [w, h]: [f32; 2], colour: [u8; 3], round: bool, level: f32| {
            let k = scale as f32;
            let (left, top, rx, ry) = (x * k, y * k, w * k / 2.0, h * k / 2.0);
            for py in top.round() as i64..(top + 2.0 * ry).round() as i64 {
                for px in left.round() as i64..(left + 2.0 * rx).round() as i64 {
                    // A flake of snow is round, the pane of a window is not.
                    if round && ((px as f32 + 0.5 - left - rx) / rx).hypot((py as f32 + 0.5 - top - ry) / ry) > 1.1 { continue; }
                    all.over(px, py, [colour[0], colour[1], colour[2], (level.min(1.0) * 255.0) as u8], 1.0);
                }
            }
        };
        if self.dark {
            for n in 0..(wide / 26.0) as i32 {
                let (x, y) = ((hash(n, 301) * wide).round(), (6.0 + hash(n, 302).powf(1.4) * tall * 0.5).round());
                dot(&mut all, x, y, if hash(n, 303) > 0.8 { [1.5, 1.5] } else { [1.0, 1.0] }, ink, false, 0.16 + 0.4 * hash(n, 304));
            }
        }
        // By their place from the middle, so that a wider page only shows more of them.
        for n in -4i32..=4 {
            let x = self.middle as f32 + n as f32 * 285.0 + 90.0 + 60.0 * hash(n, 311);
            if x > wide || x + engrave::CLOUD[0] / 2.0 < 0.0 { continue; }
            let y = 2.0 + (hash(n, 312) * 22.0).round();
            all.small(&engrave::sky_cloud(&s, 41 + 7 * n.rem_euclid(4)), x, y + engrave::CLOUD[1] / 4.0);
        }
        if let Some(x) = self.orb { all.small(&theme.orb(&s, self.dark), x as f32, 26.0); }

        let mut printed: HashMap<u16, Arc<RenderImage>> = HashMap::new();
        let shots = {
            let (wind, touched) = (Wind::default(), Touched::default());
            let mut prop = |n: u16| printed.entry(n).or_insert_with(|| theme.prop(&s, n)).clone();
            let mut cast = Cast { style: &s, t: 3.0, night: if self.dark { 1.0 } else { 0.0 }, still: true, from: left, to: left + wide, top: -ground, moon: None, orb: None, wind: &wind, touched: &touched, stir: None, prop: &mut prop, shots: Shots::default() };
            theme.cast(&mut cast);
            cast.shots
        };
        // Woods and houses only where the strip has its whole height: cut short they would be a fringe hung from the top.
        let whole = |x: f32| self.floor(x) >= tall - 1.0;
        for layer in 0..engrave::LAYERS {
            if layer == engrave::GROUND {
                // The land of a new chat keeps its woods far from the middle, out of a page this low: a grove of them is brought to
                // each side of the column, and stood on the hill that is there.
                // Not over a head alone, where only their trunks would be left.
                let (from, reach) = if land.full { (300.0, 96.0) } else { (130.0, 80.0) };
                let out = (self.half as f32 - 58.0).max(60.0);
                for side in [-1.0, 1.0].into_iter().filter(|_| tall >= 90.0) {
                    // The thickest wood there is on that side, so that neither of the two is a lone tree.
                    let start = (0..8).map(|n| side * (from + n as f32 * 32.0) - if side < 0.0 { reach } else { 0.0 }).max_by_key(|&at| theme.trees(&land, at, at + reach).iter().map(|t| t.tall as i32).sum::<i32>()).unwrap_or(0.0);
                    for mut tree in theme.trees(&land, start, start + reach) {
                        tree.x += side * out - (start + reach / 2.0);
                        tree.root = (land.top(NEAR, tree.x).unwrap_or(0.0) + 8.0).min(-2.0).round();
                        if !whole(tree.x - left) { continue; }
                        let x = (tree.x - engrave::tree_half(tree.kind, tree.tall) as f32 - left).round();
                        all.picture(&theme.tree(&s, &tree), x, ground + tree.root - tree.tall);
                    }
                }
                for p in shots.stands.iter().filter(|p| whole(p.x - left + p.wide)) { all.picture(&p.image, (p.x - left).round(), ground + p.d - lifted(p.x - left + p.wide / 2.0)); }
            }
            if layer == engrave::GROUND { break; }
            for at in (left / TILE as f32).floor() as i32..=((left + wide) / TILE as f32).floor() as i32 {
                if let Some(piece) = theme.piece(&s, layer, at) { all.raised(&piece.image, (at * TILE) as f32 - left, ground + piece.d as f32, climb); }
            }
        }
        for Put { image, x, d, .. } in &shots.air { all.picture(image, x - left, ground + d - lifted(x - left)); }
        // Its lamps, and its snow. By day the white of the snow would be a patch of its own on the paper.
        // Fainter than in a new chat, where no words are under the snow. A lamp goes with its house: none where the houses are left out.
        for d in shots.dots.iter().filter(|d| d.colour.is_none() || whole(d.x - left + 40.0)) {
            let colour = match d.colour { None => ink, Some(c) if !self.dark && c == 0xFFFFFF => continue, Some(c) => [c as u8, (c >> 8) as u8, (c >> 16) as u8] };
            dot(&mut all, (d.x - left).round(), (ground + d.d - lifted(d.x - left)).round(), d.size, colour, d.round, d.level * 0.7);
        }

        let k = scale as f32;
        for (x, y, pixel) in all.sheet.enumerate_pixels_mut() {
            if pixel.0[3] > 0 { pixel.0[3] = (pixel.0[3] as f32 * self.seen((x as f32 + 0.5) / k, (y as f32 + 0.5) / k)).round() as u8; }
        }
        Arc::new(RenderImage::new(vec![image::Frame::new(all.sheet)]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn band(theme: Landscape, dark: bool) -> Band {
        Band { theme, ink: if dark { [236; 3] } else { [30; 3] }, dark, scale: 2, wide: 960, tall: 136, middle: 200, half: 200, low: Some((400, 44)), orb: Some(780), calm: vec![Calm { x: 200, y: 29, half: 40, tall: 12, bare: false }, Calm { x: 30, y: 29, half: 40, tall: 16, bare: true }], round: 0 }
    }
    #[test]
    fn the_strip_has_ink_above_and_none_below_nor_under_what_it_must_leave() {
        for theme in super::super::theme::ALL {
            let mut both = vec![];
            for dark in [true, false] {
                let picture = band(theme, dark).print();
                let bytes = picture.as_bytes(0).unwrap().to_vec();
                let alpha = |x: usize, y: usize| bytes[(y * 1920 + x) * 4 + 3] as u64;
                let sum = |x: std::ops::Range<usize>, y: std::ops::Range<usize>| y.flat_map(|y| x.clone().map(move |x| (x, y))).map(|(x, y)| alpha(x, y)).sum::<u64>();
                assert!(sum(0..1920, 0..160) > 50_000, "{theme:?} {dark}");
                // Gone at its foot and at its sides, and below the low part.
                assert_eq!((sum(0..1920, 270..272), sum(0..1, 0..272), sum(810..1920, 88..272)), (0, 0, 0), "{theme:?} {dark}");
                // Bare where the buttons of the window are.
                assert_eq!(sum(10..130, 30..90), 0);
                // Faint behind the name: x 160..240 and y 17..41, at two pixels a point.
                assert!((34..82).all(|y| (320..480).all(|x| alpha(x, y) < 90)), "{theme:?} {dark}");
                both.push(bytes);
            }
            assert!(both[0] != both[1], "{theme:?}");
        }
    }
}
