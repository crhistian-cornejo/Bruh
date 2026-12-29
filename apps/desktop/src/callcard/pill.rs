//! The pill under his chin where a live conversation is written: his own colours out of focus under a solid grain, that drift slowly,
//! dark where the words go and lit all round.
use crate::{feel::mix, scenery::grain::{grit, smooth}};
use bruh_figure::Palette;
use gpui::*;
use std::sync::Arc;

pub const ROUND: f32 = 20.0;
/// The most light there is under a word before the grain: with its brightest speck on top, white stays over four and a half to one.
const LIGHT: f32 = 0.12;

/// How far a point is from the edge of the pill, in points and negative inside.
fn edge(x: f32, y: f32, w: f32, h: f32) -> f32 {
    let r = ROUND.min(h / 2.0).min(w / 2.0);
    let (dx, dy) = ((x - w / 2.0).abs() - (w / 2.0 - r), (y - h / 2.0).abs() - (h / 2.0 - r));
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}
fn linear(c: f32) -> f32 { if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }
fn light(c: [f32; 3]) -> f32 { 0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2]) }

/// Its picture at `t` seconds, in the order of colours of GPUI. `lit` is how lively it is: he is talking, or has just finished.
fn picture(pw: u32, ph: u32, scale: f32, colours: [[f32; 3]; 3], lit: f32, t: f32) -> image::RgbaImage {
    let inv = 1.0 / scale;
    let (w, h) = (pw as f32 * inv, ph as f32 * inv);
    let mut bytes = vec![0u8; (pw * ph * 4) as usize];
    let sway = |a: f32, b: f32| (t * a + b).sin();
    // The three run into each other as out of focus, and each one wanders a little round its place.
    let pools = [
        ((0.04 + 0.08 * sway(0.23, 1.7), 0.10 + 0.22 * sway(0.31, 0.6)), 1.00f32, colours[0]),
        ((0.46 + 0.12 * sway(0.29, 0.0), 0.62 + 0.26 * sway(0.21, 2.4)), 1.10, colours[1]),
        ((0.98 + 0.07 * sway(0.27, 3.1), 0.80 + 0.24 * sway(0.33, 2.2)), 1.05, colours[2]),
    ];
    let power = mix(0.80, 1.0, lit);
    for py in 0..ph {
        let y = (py as f32 + 0.5) * inv;
        for px in 0..pw {
            let x = (px as f32 + 0.5) * inv;
            let far = edge(x, y, w, h);
            let inside = (0.5 - far * scale).clamp(0.0, 1.0);
            if inside <= 0.0 { continue; }
            // The grain is of the screen and does not travel with the colours: they pass under it.
            let (gx, gy) = (px as i32 - pw as i32 / 2, py as i32);
            let (a, b) = (grit(gx, gy, 0x51ab_90c7), grit(gx, gy, 0x7f4a_1d35));
            let (mut c, mut all) = ([0.0f32; 3], 0.0f32);
            for ((cx, cy), strong, ink) in pools {
                // Down, less than its height counts: a low pill has the same colours as a tall one.
                let d = ((x / w - cx + a * 0.035) * 2.1).hypot((y / h - cy) * 0.62);
                let much = strong * (-d * d * 1.9).exp() + 0.004;
                for i in 0..3 { c[i] += ink[i] * ink[i] * much; }
                all += much;
            }
            for v in &mut c { *v = ((*v / all).sqrt() * power).clamp(0.0, 1.0); }
            // Dark under the words; at the very edge the colour is let loose.
            // Lights and shadows of its own, so that it is not one flat tone.
            let fold = 0.88 + 0.12 * (x * 0.021 - y * 0.034 + t * 0.35 + (y * 0.05 + t * 0.2).sin()).sin();
            let most = mix(LIGHT * fold, 0.36, smooth(-8.0, 0.5, far));
            let now = light(c);
            if now > most { let k = (most / now).powf(1.0 / 2.2); for v in &mut c { *v *= k; } }
            // Over all that, or the shade would take it away.
            for v in &mut c { *v = (*v + b * 0.085).clamp(0.0, 1.0); }
            // A thread of light round it.
            let rim = smooth(-1.7, -0.5, far) * mix(0.20, 0.34, lit);
            let at = ((py * pw + px) * 4) as usize;
            for i in 0..3 { bytes[at + i] = (mix(c[2 - i], 1.0, rim) * 255.0).round() as u8; }
            bytes[at + 3] = (inside * 247.0).round() as u8;
        }
    }
    image::RgbaImage::from_raw(pw, ph, bytes).expect("exact pill buffer")
}

#[derive(Clone, PartialEq)]
struct Key { size: (u32, u32), lit: u8, tick: i32, colours: [[u8; 3]; 3] }
#[derive(Default)]
struct Kept { made: Option<(Key, Arc<RenderImage>)> }

/// His colours for it, from side to side as in his face, or grey when he is black and white.
pub fn colours(palette: Palette, mono: bool) -> [[f32; 3]; 3] {
    if mono { return [[0.42, 0.42, 0.45], [0.27, 0.27, 0.30], [0.36, 0.36, 0.39]]; }
    let of = |i: usize| [palette[i][0], palette[i][1], palette[i][2]];
    [of(5), of(2), of(3)]
}
/// Paints it in `bounds`. Of another size it is another picture: its corners never stretch.
pub fn paint(bounds: Bounds<Pixels>, colours: [[f32; 3]; 3], lit: f32, t: f32, window: &mut Window, cx: &mut App) {
    let scale = window.scale_factor().clamp(1.0, 2.0);
    let size = ((f32::from(bounds.size.width) * scale).round() as u32, (f32::from(bounds.size.height) * scale).round() as u32);
    if size.0 < 2 || size.1 < 2 { return; }
    // Twelve a second: the pools move slowly and each one is a whole picture.
    let key = Key { size, lit: (lit.clamp(0.0, 1.0) * 12.0).round() as u8, tick: (t * 12.0) as i32, colours: colours.map(|c| c.map(|v| (v * 255.0) as u8)) };
    let state = window.use_keyed_state("callcard-pill", cx, |_, _| Kept::default());
    let (image, old) = state.update(cx, |kept, _| {
        if let Some((is, image)) = &kept.made && *is == key { return (image.clone(), None); }
        let made = Arc::new(RenderImage::new(vec![image::Frame::new(picture(size.0, size.1, scale, colours, lit.clamp(0.0, 1.0), t))]));
        let old = kept.made.replace((key, made.clone())).map(|(_, old)| old);
        (made, old)
    });
    let glow = Rgba { r: colours[1][0], g: colours[1][1], b: colours[1][2], a: mix(0.16, 0.34, lit) };
    window.paint_drop_shadows(bounds, Corners::all(px(ROUND)), &[BoxShadow { color: Hsla::from(glow), offset: point(px(0.0), px(2.0)), blur_radius: px(6.0), spread_radius: px(0.0), inset: false }]);
    let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
    if let Some(old) = old { let _ = window.drop_image(old); }
}

#[cfg(test)]
mod tests {
    use super::{colours, light, picture};
    #[test]
    fn white_words_are_read_over_any_of_his_colours() {
        for palette in bruh_figure::LOOKS {
            for t in [0.0, 4.0, 9.0] {
                let p = picture(300, 92, 1.0, colours(palette, false), 1.0, t);
                // Where the words go: off the edge.
                for y in (13..80).step_by(3) { for x in (14..286).step_by(5) {
                    let [b, g, r, _] = p.get_pixel(x, y).0;
                    let l = light([r, g, b].map(|v| v as f32 / 255.0));
                    assert!(1.05 / (l + 0.05) >= 4.5, "{x} {y}: {l}");
                } }
            }
        }
    }
    #[test]
    fn it_is_whole_and_its_corners_are_clear() {
        let p = picture(300, 92, 1.0, colours(bruh_figure::LOOKS[0], false), 1.0, 0.0);
        let solid = |x: u32, y: u32| p.get_pixel(x, y).0[3];
        assert!(solid(0, 0) == 0 && solid(299, 91) == 0 && solid(150, 1) > 240 && solid(150, 50) > 240);
    }
}
