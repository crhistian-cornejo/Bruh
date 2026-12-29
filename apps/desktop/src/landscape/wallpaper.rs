//! A still print of the world, in the physical pixels of the desktop.
use super::{engrave::{self, Style, TILE}, newyear, theme::{Cast, Landscape, Put, Shots}, world::Land};
use gpui::RenderImage;
use image::{Rgba, RgbaImage};
use std::collections::HashMap;

fn rgb(word: u32) -> [u8; 3] {
    [(word >> 16) as u8, (word >> 8) as u8, word as u8]
}

struct Print {
    sheet: RgbaImage,
    left: f32,
    ground: f32,
    scale: f32,
}

impl Print {
    fn pixel(&self, x: f32, d: f32) -> (i64, i64) {
        (((x - self.left) * self.scale).round() as i64, ((d + self.ground) * self.scale).round() as i64)
    }

    fn blend(&mut self, x: i64, y: i64, ink: [u8; 3], alpha: u8) {
        let pixel = self.sheet.get_pixel_mut(x as u32, y as u32);
        let a = u32::from(alpha);
        for (dst, src) in pixel.0[..3].iter_mut().zip(ink) {
            *dst = ((u32::from(src) * a + u32::from(*dst) * (255 - a) + 127) / 255) as u8;
        }
    }

    // The engraving's dots are solid squares. Expand those directly on the pixel grid,
    // also respecting the destination size and crop of props such as shafts or silhouettes.
    fn picture(&mut self, image: &RenderImage, x: f32, d: f32, size: Option<[f32; 2]>, part: Option<[f32; 4]>) {
        let Some(bytes) = image.as_bytes(0) else { return };
        let source = image.size(0);
        let (sw, sh) = (source.width.0 as i64, source.height.0 as i64);
        let [w, h] = size.unwrap_or([sw as f32, sh as f32]);
        let (ox, oy) = self.pixel(x, d);
        let (end_x, end_y) = self.pixel(x + w, d + h);
        let [cx, cy, cw, ch] = part.unwrap_or([x, d, w, h]);
        let (left, top) = self.pixel(cx, cy);
        let (right, bottom) = self.pixel(cx + cw, cy + ch);
        for py in top.max(oy).max(0)..bottom.min(end_y).min(self.sheet.height() as i64) {
            let row = (py - oy) * sh / (end_y - oy) * sw;
            for px in left.max(ox).max(0)..right.min(end_x).min(self.sheet.width() as i64) {
                let i = (row + (px - ox) * sw / (end_x - ox)) as usize * 4;
                if bytes[i + 3] != 0 {
                    self.blend(px, py, [bytes[i + 2], bytes[i + 1], bytes[i]], bytes[i + 3]);
                }
            }
        }
    }

    fn put(&mut self, prop: &Put) {
        self.picture(&prop.image, prop.x, prop.d, Some([prop.wide, prop.tall]), prop.part);
    }
}

pub(crate) fn render(which: Landscape, ink: [u8; 3], dark: bool, paper: [u32; 2], size: (u32, u32)) -> RgbaImage {
    let (width, height) = size;
    let mut sheet = RgbaImage::new(width, height);
    if width == 0 || height == 0 { return sheet; }
    let [top, bottom] = paper.map(rgb);
    for (y, row) in sheet.rows_mut().enumerate() {
        let t = y as f32 / height.saturating_sub(1).max(1) as f32;
        let [r, g, b] = std::array::from_fn(|i| (top[i] as f32 + (bottom[i] as f32 - top[i] as f32) * t).round() as u8);
        for pixel in row { *pixel = Rgba([r, g, b, 255]); }
    }

    let scale = (height as f32 / 650.0).min(width as f32 / 540.0).round().max(1.0);
    let (wide, tall) = (width as f32 / scale, height as f32 / scale);
    let theme = which.theme();
    let left = (theme.view() - wide / 2.0).round();
    let right = left + wide;
    let ground = (tall * 0.82).round();
    let mut print = Print { sheet, scale, left, ground };
    let land = Land { close: wide < newyear::CLOSE, ..Land::new(wide >= 450.0, ground) };
    let style = Style { land, dark, ink, scale: 1, theme: which, words: [0; 3], len: (tall - ground).ceil() as i32 };
    let orb = (left + wide * 0.74, tall * 0.22 - ground + if dark { 0.0 } else { theme.sinks() });
    let radius = engrave::ORB / 2.0;
    print.picture(&theme.orb(&style, dark), orb.0 - radius, orb.1 - radius, None, None);

    let mut props = HashMap::new();
    let mut prop = |n| props.entry(n).or_insert_with(|| theme.prop(&style, n)).clone();
    let mut cast = Cast { style: &style, t: 3.0, night: if dark { 1.0 } else { 0.0 }, still: true,
        from: left, to: right, top: -ground, moon: dark.then_some(orb), orb: Some(orb),
        wind: &Default::default(), touched: &Default::default(), stir: None, prop: &mut prop, shots: Shots::default() };
    theme.cast(&mut cast);
    let shots = cast.shots;
    for layer in 0..engrave::LAYERS {
        if layer == engrave::GROUND {
            for tree in theme.trees(&land, left - 32.0, right + 32.0) {
                let half = engrave::tree_half(tree.kind, tree.tall) as f32;
                print.picture(&theme.tree(&style, &tree), tree.x - half, tree.root - tree.tall, None, None);
            }
            for p in &shots.stands { print.put(p); }
        }
        for at in (left / TILE as f32).floor() as i32..(right / TILE as f32).ceil() as i32 {
            if let Some(piece) = theme.piece(&style, layer, at) {
                print.picture(&piece.image, (at * TILE) as f32, piece.d as f32, None, None);
            }
        }
    }
    for tuft in theme.tufts(&land, left - 10.0, right + 10.0) {
        print.picture(&theme.tuft(&style, tuft.kind), tuft.x - engrave::TUFT[0] / 2.0, tuft.root - engrave::TUFT[1], None, None);
    }
    for p in &shots.air { print.put(p); }
    for dot in shots.dots {
        let (x, y) = print.pixel(dot.x, dot.d);
        let w = (dot.size[0] * scale).round().max(1.0) as i64;
        let h = (dot.size[1] * scale).round().max(1.0) as i64;
        for py in y.max(0)..(y + h).min(height as i64) {
            for px in x.max(0)..(x + w).min(width as i64) {
                let dx = (2 * (px - x) + 1) as f32 / w as f32 - 1.0;
                let dy = (2 * (py - y) + 1) as f32 / h as f32 - 1.0;
                if !dot.round || dx * dx + dy * dy <= 1.0 {
                    print.blend(px, py, dot.colour.map_or(ink, rgb), (255.0 * dot.level).round() as u8);
                }
            }
        }
    }
    for p in &shots.sky { print.put(p); }
    print.sheet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_engraving_fits_a_desktop() {
        for which in super::super::THEMES {
            let image = render(which, [236; 3], true, [0x181818; 2], (1024, 640));
            assert!(image.pixels().all(|p| p[3] == 255), "{which:?}");
            assert!(image.pixels().filter(|p| p[0] != 24).count() > 100, "{which:?}");
        }
    }

    #[test]
    fn opaque_paper_and_red_engraving_in_both_orientations() {
        for size in [(320, 180), (180, 320)] {
            let image = render(Landscape::Usual, [255, 0, 0], false, [0x102030, 0x304050], size);
            assert_eq!(image.dimensions(), size);
            assert_eq!(image.get_pixel(0, 0).0, [16, 32, 48, 255]);
            assert!(image.rows().last().unwrap().any(|p| p.0 == [48, 64, 80, 255]));
            assert!(image.pixels().all(|p| p[3] == 255));
            assert!(image.pixels().any(|p| p[0] > p[2]));
        }
    }
}
