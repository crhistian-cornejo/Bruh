//! A theme in small, for the settings: the same drawings, put together once into one picture. What moves in it is painted over that,
//! and only while the pointer is on it.
use super::{engrave::{self, Style, TILE}, sky, theme::{Cast, Dot, Landscape, Put, Shots, Touched}, wind::Wind, world::Land};
use gpui::RenderImage;
use std::{collections::HashMap, sync::Arc};

/// The size the picture is drawn at, in points.
pub const WIDE: f32 = 146.0;
pub const TALL: f32 = 94.0;
/// Where the line of the pet is in it.
const GROUND: f32 = 79.0;

/// Ink on a clear sheet, one picture over another.
pub(super) struct Canvas { pub sheet: image::RgbaImage, pub scale: f32 }
impl Canvas {
    pub fn over(&mut self, x: i64, y: i64, src: [u8; 4], part: f32) {
        if x < 0 || y < 0 || x >= self.sheet.width() as i64 || y >= self.sheet.height() as i64 { return; }
        let to = self.sheet.get_pixel_mut(x as u32, y as u32);
        let (a, b) = (src[3] as f32 / 255.0 * part, to.0[3] as f32 / 255.0);
        let all = a + b * (1.0 - a);
        if all <= 0.0 { return; }
        for k in 0..3 { to.0[k] = ((src[k] as f32 * a + to.0[k] as f32 * b * (1.0 - a)) / all).round() as u8; }
        to.0[3] = (all * 255.0).round() as u8;
    }
    /// A drawing at half its size with its middle at `x`, `y` points: each dot of it is four of the drawing put together.
    pub fn small(&mut self, image: &RenderImage, x: f32, y: f32) {
        let Some(bytes) = image.as_bytes(0) else { return };
        let size = image.size(0);
        let (wide, tall) = (size.width.0 as i64, size.height.0 as i64);
        let (x, y) = ((x * self.scale).round() as i64 - wide / 4, (y * self.scale).round() as i64 - tall / 4);
        for py in 0..tall / 2 {
            for px in 0..wide / 2 {
                let (mut ink, mut alpha) = ([0u32; 3], 0u32);
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let i = (((py * 2 + dy) * wide + px * 2 + dx) * 4) as usize;
                    let a = bytes[i + 3] as u32;
                    for k in 0..3 { ink[k] += bytes[i + k] as u32 * a; }
                    alpha += a;
                }
                if alpha == 0 { continue; }
                let [b, g, r] = ink.map(|v| (v / alpha) as u8);
                self.over(x + px, y + py, [b, g, r, (alpha / 4) as u8], 1.0);
            }
        }
    }
    /// A drawing with its corner at `x`, `y` points, as many pixels to a point as the sheet.
    pub fn picture(&mut self, image: &RenderImage, x: f32, y: f32) { self.raised(image, x, y, |_| 0) }
    /// The same with each column of it raised by `lift` pixels of its column in the sheet.
    pub fn raised(&mut self, image: &RenderImage, x: f32, y: f32, lift: impl Fn(i64) -> i64) {
        let Some(bytes) = image.as_bytes(0) else { return };
        let size = image.size(0);
        let (wide, tall) = (size.width.0 as i64, size.height.0 as i64);
        let (x, y) = ((x * self.scale).round() as i64, (y * self.scale).round() as i64);
        for px in 0..wide {
            let up = lift(x + px);
            for py in 0..tall {
                let i = ((py * wide + px) * 4) as usize;
                if bytes[i + 3] > 0 { self.over(x + px, y + py - up, [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]], 1.0); }
            }
        }
    }
}

/// Where the left side of the picture is in the world.
fn from(which: Landscape) -> f32 { which.theme().view() - WIDE / 2.0 }

fn style(which: Landscape, ink: [u8; 3], dark: bool, scale: usize) -> Style {
    Style { land: Land::new(false, TALL), dark, ink, scale, theme: which, words: [0; 3], len: 24 }
}

/// One still frame of the theme's own things.
fn cast(which: Landscape, s: &Style, t: f32, still: bool, prop: &mut dyn FnMut(u16) -> Arc<RenderImage>) -> Shots {
    let (theme, wind, touched) = (which.theme(), Wind::default(), Touched::default());
    let night = if s.dark { 1.0 } else { 0.0 };
    let from = from(which);
    let mut cast = Cast { style: s, t, night, still, from, to: from + WIDE, top: -GROUND, moon: None, orb: None, wind: &wind, touched: &touched, stir: None, prop, shots: Shots::default() };
    theme.cast(&mut cast);
    cast.shots
}

/// The still picture, clear where there is nothing.
pub fn thumbnail(which: Landscape, ink: [u8; 3], dark: bool, scale: usize) -> Arc<RenderImage> {
    let theme = which.theme();
    let s = style(which, ink, dark, scale);
    let mut all = Canvas { sheet: image::RgbaImage::new((WIDE as usize * scale) as u32, (TALL as usize * scale) as u32), scale: scale as f32 };
    let left = from(which);
    let (x, y) = if which == Landscape::Usual { (116.0, 23.0) } else { (26.0, 21.0) };
    all.small(&theme.orb(&s, dark), x, y);
    let mut printed: HashMap<u16, Arc<RenderImage>> = HashMap::new();
    let shots = cast(which, &s, 3.0, true, &mut |n| printed.entry(n).or_insert_with(|| theme.prop(&s, n)).clone());
    for layer in 0..engrave::LAYERS {
        if layer == engrave::GROUND {
            for tree in theme.trees(&s.land, left - 24.0, left + WIDE + 24.0) {
                let half = engrave::tree_half(tree.kind, tree.tall) as f32;
                all.picture(&theme.tree(&s, &tree), (tree.x - half - left).round(), GROUND + tree.root - tree.tall);
            }
            for p in &shots.stands { all.picture(&p.image, (p.x - left).round(), GROUND + p.d); }
        }
        let tiles = (left / TILE as f32).floor() as i32..=((left + WIDE) / TILE as f32).floor() as i32;
        for at in tiles {
            if let Some(piece) = theme.piece(&s, layer, at) { all.picture(&piece.image, (at * TILE) as f32 - left.round(), GROUND + piece.d as f32); }
        }
    }
    for tuft in theme.tufts(&s.land, left - 10.0, left + WIDE + 10.0) {
        all.picture(&theme.tuft(&s, tuft.kind), (tuft.x - engrave::TUFT[0] / 2.0 - left).round(), GROUND + tuft.root - engrave::TUFT[1]);
    }
    for Put { image, x, d, .. } in &shots.air { all.picture(image, x - left, GROUND + d); }
    Arc::new(RenderImage::new(vec![image::Frame::new(all.sheet)]))
}

/// The lights and what is in the air at second `t`, in points of the picture: they are painted over it, so that they can live.
pub fn afloat(which: Landscape, ink: [u8; 3], dark: bool, t: f32, still: bool) -> Vec<Dot> {
    let left = from(which);
    // Only the dots are wanted: its drawings are in the still picture already, so none is printed again.
    let none = engrave::Sheet::new(1, 1, ink, dark, 1).image();
    let mut dots = cast(which, &style(which, ink, dark, 1), t, still, &mut |_| none.clone()).dots;
    // Where the theme has nothing of its own in the air, the fireflies or the seeds of always.
    if which.theme().fair() && !still {
        dots.extend(sky::motes(t, dark, false).map(|(x, d, size, level)| Dot { x: x + which.theme().view(), d, size, colour: None, level, round: true }));
    }
    for dot in &mut dots { dot.x -= left; dot.d += GROUND; }
    dots.retain(|d| d.x >= 1.0 && d.x < WIDE - 2.0 && d.d >= 1.0 && d.d < TALL - 2.0);
    dots
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_theme_has_its_small_picture() {
        for which in super::super::theme::ALL {
            for dark in [true, false] {
                let picture = thumbnail(which, [255; 3], dark, 2);
                let bytes = picture.as_bytes(0).unwrap();
                assert_eq!(bytes.len(), (WIDE * 2.0 * TALL * 2.0 * 4.0) as usize);
                assert!(bytes.chunks(4).filter(|c| c[3] > 20).count() > 2000, "{which:?} {dark}");
                assert!(afloat(which, [255; 3], dark, 1.0, true).iter().all(|d| d.x < WIDE && d.d < TALL));
            }
        }
    }
}
