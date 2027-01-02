//! Shared surface-anchored solid grain primitive and a notch-style corner wash for floating agent hover cards.
use gpui::*;
use std::sync::{Arc, LazyLock};

#[inline]
pub(crate) fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Fast deterministic hash in [0, 1] anchored to physical pixel coordinates so surface grain never flickers or slides.
#[inline]
pub(crate) fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ seed;
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb_352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846c_a68b);
    ((n ^ (n >> 16)) >> 8) as f32 * (1.0 / 16_777_215.0)
}

/// Triangular-distributed grain in [-1, 1], peaked near zero like film or risograph paper grain, with a subtle 2px micro-clump.
#[inline]
pub(crate) fn grit(x: i32, y: i32, seed: u32) -> f32 {
    let fine = hash(x, y, seed) + hash(x, y, seed ^ 0x517c_c1b7) - 1.0;
    let tooth = hash(x >> 1, y >> 1, seed ^ 0x94d0_49bb) + hash(x >> 1, y >> 1, seed ^ 0x2545_f491) - 1.0;
    fine * 0.72 + tooth * 0.28
}

// A grain occupies one point even on Retina. Doubling each texel keeps the centre of
// each grain sharp through linear filtering. Neither a resize nor parallax moves it.
const PAPER: u32 = 256;
/// The ink of one grain and how much of it there is, out of 255.
fn speck(x: u32, y: u32, dark: bool) -> (u8, f32) {
    let v = grit(x as i32, y as i32, 0x59a3_0f21);
    // A white speck on dark paper needs much less ink than a black one. By night it stays low enough not to turn the shadows grey.
    let strength = match (dark, v > 0.0) { (true, true) => 27.0, (true, false) => 128.0, (false, true) => 118.0, (false, false) => 34.0 };
    (if v > 0.0 { 255 } else { 0 }, v.abs() * strength)
}
fn paper_tile(dark: bool) -> Arc<RenderImage> {
    let tile = image::RgbaImage::from_fn(PAPER * 2, PAPER * 2, |x, y| {
        let (ink, much) = speck(x / 2, y / 2, dark);
        image::Rgba([ink, ink, ink, much.round() as u8])
    });
    Arc::new(RenderImage::new(vec![image::Frame::new(tile)]))
}
/// How strong the paper of a background is, from 0 to 1. None when it has no paper.
pub(super) fn strength(backdrop: super::place::Backdrop, grain: u8) -> Option<f32> {
    use super::place::Backdrop;
    let most = match backdrop {
        Backdrop::Place(_) => 1.0,
        // With no shapes under it, the same grain is seen much more.
        Backdrop::Palette(_) | Backdrop::Theme(_) => 0.4,
        _ => return None,
    };
    Some(most * grain as f32 / 100.0)
}
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
/// The same paper on a picture that leaves the window. `side` is how many pixels a point has there.
pub(super) fn stamp(picture: &mut image::RgbaImage, strength: f32, dark: bool, side: u32) {
    if strength <= 0.0 { return; }
    let specks: Vec<(f32, f32)> = (0..PAPER * PAPER).map(|i| { let (ink, much) = speck(i % PAPER, i / PAPER, dark); (ink as f32, much / 255.0 * strength) }).collect();
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        let (ink, much) = specks[((y / side % PAPER) * PAPER + x / side % PAPER) as usize];
        for c in &mut pixel.0[..3] { *c = (*c as f32 + (ink - *c as f32) * much).round() as u8; }
    }
}

/// Paper sits above the optical blur but below all lettering and controls.
pub(super) fn paper(backdrop: super::place::Backdrop, dark: bool, grain: u8, radius: f32) -> Option<AnyElement> {
    let strength = strength(backdrop, grain).filter(|s| *s > 0.0)?;
    static DAY: LazyLock<Arc<RenderImage>> = LazyLock::new(|| paper_tile(false));
    static NIGHT: LazyLock<Arc<RenderImage>> = LazyLock::new(|| paper_tile(true));
    let sheet = canvas(|_, _, _| (), move |b, _, window, _| {
        let tile = if dark { &NIGHT } else { &DAY };
        let side = px(PAPER as f32);
        let mut y = b.top();
        while y < b.bottom() {
            let mut x = b.left();
            while x < b.right() {
                let part = Bounds::new(point(x, y), size(side, side));
                let corner = |at_edge| if at_edge { px(radius) } else { px(0.0) };
                let corners = Corners {
                    top_left: corner(x == b.left() && y == b.top()),
                    top_right: corner(part.right() >= b.right() && y == b.top()),
                    bottom_left: corner(x == b.left() && part.bottom() >= b.bottom()),
                    bottom_right: corner(part.right() >= b.right() && part.bottom() >= b.bottom()),
                };
                let _ = window.paint_image(b, part, corners, Arc::clone(tile), 0, false);
                x += side;
            }
            y += side;
        }
    }).size_full();
    // A canvas ignores its own opacity: only a div hands it down to what is painted inside.
    Some(div().absolute().inset_0().opacity(strength).child(sheet).into_any_element())
}

/// Builds a subtle three-stop tonal ramp from a single hue/colour so single-tint washes still feel rich and dimensional.
#[cfg(test)]
pub(crate) fn triad(ink: Hsla, dark: bool) -> [[f32; 3]; 3] {
    let sat = ink.s;
    let pick = |turn: f32, s_scale: f32, l: f32| {
        let c = Rgba::from(hsla((ink.h + turn).rem_euclid(1.0), (sat * s_scale).clamp(0.0, 0.92), l, 1.0));
        [c.r, c.g, c.b]
    };
    if sat < 0.08 {
        if dark {
            [[0.84, 0.85, 0.89], [0.64, 0.66, 0.72], [0.46, 0.48, 0.56]]
        } else {
            [[0.36, 0.37, 0.42], [0.48, 0.50, 0.56], [0.60, 0.62, 0.68]]
        }
    } else if dark {
        [
            pick(-0.045, 0.96, (ink.l + 0.14).clamp(0.56, 0.84)),
            pick(0.0, 1.0, ink.l.clamp(0.46, 0.72)),
            pick(0.075, 0.88, (ink.l - 0.10).clamp(0.36, 0.60)),
        ]
    } else {
        [
            pick(-0.04, 0.95, (ink.l - 0.06).clamp(0.34, 0.58)),
            pick(0.0, 1.0, ink.l.clamp(0.42, 0.64)),
            pick(0.07, 0.86, (ink.l + 0.08).clamp(0.48, 0.72)),
        ]
    }
}

#[inline]
pub(crate) fn sample_triad(stops: &[[f32; 3]; 3], pos: f32) -> [f32; 3] {
    let p = pos.clamp(0.0, 2.0);
    let (a, b, f) = if p < 1.0 { (stops[0], stops[1], p) } else { (stops[1], stops[2], p - 1.0) };
    let f = f * f * (3.0 - 2.0 * f);
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
}

// MARK: Top-right solid grain corner wash for the floating agent hover card

#[derive(Clone, PartialEq)]
struct PopoverKey {
    pw: u32,
    ph: u32,
    scale: u16,
    stops: [[u8; 3]; 3],
    dark: bool,
    tick: i32,
}

#[derive(Default)]
struct PopoverCache {
    made: Option<(PopoverKey, Arc<RenderImage>)>,
}

/// Renders a luminous, notch-style solid grain wash hugging the top-right corner of the agent hover card and melting cleanly
/// into the card surface well before the lower text and token chart.
#[cfg(test)]
pub(crate) fn render_popover_corner(pw: u32, ph: u32, scale: f32, stops: [[f32; 3]; 3], dark: bool, t: f32) -> image::RgbaImage { wash(pw, ph, scale, stops, dark, t, false) }
/// `bold` has stronger ink and grain, and a corner as wide as that of a tall card, for one that is low.
fn wash(pw: u32, ph: u32, scale: f32, stops: [[f32; 3]; 3], dark: bool, t: f32, bold: bool) -> image::RgbaImage {
    let inv = 1.0 / scale;
    let (w, h) = (pw as f32 * inv, ph as f32 * inv);
    let span_x = (w * 0.82).min(192.0).max(48.0);
    let span_y = if bold { 104.0 } else { (h * 0.58).min(132.0).max(44.0) };
    let strength = match (bold, dark) { (true, true) => 0.86, (true, false) => 0.8, (false, true) => 0.68, (false, false) => 0.36 };
    let rough = if bold { 2.1 } else { 1.0 };
    let mut bytes = vec![0u8; (pw * ph * 4) as usize];

    for py in 0..ph {
        let y = (py as f32 + 0.5) * inv;
        if y > span_y + 10.0 { break; }
        let gy = py as i32;
        let row = (py * pw) as usize * 4;
        for px in 0..pw {
            // Distance inward from the top-right corner.
            let x = (pw - 1 - px) as f32 * inv + 0.5 * inv;
            if x > span_x + 10.0 { continue; }

            let sway = 0.58 * (x * 0.028 + y * 0.038 + t * 0.44).sin()
                + 0.42 * (x * 0.019 - y * 0.048 - t * 0.31).cos();
            let rx = (x / (span_x + sway * 9.0).max(20.0)).clamp(0.0, 1.5);
            let ry = (y / (span_y - sway * 6.0).max(20.0)).clamp(0.0, 1.5);
            // Smooth curved corner pool: rich in the top-right, dissolving softly along the top and right edges.
            let d = (rx * rx + ry * ry).sqrt();
            if d >= 1.15 { continue; }
            let bell = (-(d * 1.95).powi(2)).exp();
            let tail = smooth(1.12, 0.0, d).powf(1.85);
            let level = ((0.58 * bell + 0.42 * tail) * (0.93 + 0.07 * sway)).clamp(0.0, 1.0);
            if level <= 0.002 { continue; }

            let gx = (pw - 1 - px) as i32;
            let g_a = grit(gx, gy, 0x243f_6a88);
            let g_b = grit(gx, gy, 0x85a3_08d3);
            let edge = (1.0 - level).min(level * 2.8).clamp(0.0, 1.0);
            let dispersed = (level + g_a * 0.17 * rough * edge).clamp(0.0, 1.0);
            let alpha = (smooth(0.015, 0.96, dispersed) * strength).clamp(0.0, 1.0);
            if alpha <= 0.003 { continue; }

            let warp = 0.55 * (y * 0.032 - t * 0.27).sin() + 0.45 * (x * 0.026 + t * 0.21).cos();
            let fold = 0.62 * (x * 0.036 - y * 0.042 + t * 0.36 + warp * 0.85).sin()
                + 0.38 * (x * 0.020 + y * 0.030 - t * 0.24).cos();
            let pos = (1.0 - dispersed) * 1.55 + 0.20 + fold * 0.48 + g_b * 0.22;
            let mut c = sample_triad(&stops, pos);
            let lum = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            let grain = rough * g_a * (0.048 + 0.058 * smooth(0.06, 0.55, lum));
            c[0] = (c[0] + grain).clamp(0.0, 1.0);
            c[1] = (c[1] + grain).clamp(0.0, 1.0);
            c[2] = (c[2] + grain).clamp(0.0, 1.0);

            let at = row + px as usize * 4;
            bytes[at] = (c[2] * 255.0).round() as u8;
            bytes[at + 1] = (c[1] * 255.0).round() as u8;
            bytes[at + 2] = (c[0] * 255.0).round() as u8;
            bytes[at + 3] = (alpha * 255.0).round() as u8;
        }
    }
    image::RgbaImage::from_raw(pw, ph, bytes).expect("exact popover corner buffer")
}

/// Paints a notch-style solid grain wash in the top-right corner of a floating agent card, clipped cleanly to its radius.
pub(crate) fn paint_popover_corner(id: SharedString, stops: [[f32; 3]; 3], dark: bool, radius: Pixels) -> AnyElement {
    corner(id, stops, dark, radius, true, false)
}
/// The one of a low card, that has to be seen. It keeps still: what moves in it is somebody.
pub(crate) fn paint_bold_corner(id: SharedString, stops: [[f32; 3]; 3], dark: bool, radius: Pixels) -> AnyElement { corner(id, stops, dark, radius, false, true) }

// A gallery shares the hover card texture, but should not redraw every thumbnail on each beat.
pub(crate) fn paint_corner(id: SharedString, stops: [[f32; 3]; 3], dark: bool, radius: Pixels, animate: bool) -> AnyElement { corner(id, stops, dark, radius, animate, false) }
fn corner(id: SharedString, stops: [[f32; 3]; 3], dark: bool, radius: Pixels, animate: bool, bold: bool) -> AnyElement {
    div().absolute().inset_0().rounded(radius).overflow_hidden().child(
        canvas(|_, _, _| {}, move |b, _, window, cx| {
            let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
            if w <= 1.0 || h <= 1.0 { return; }
            let scale = window.scale_factor().clamp(1.0, 2.0);
            let pw = (w * scale).ceil().max(1.0) as u32;
            let ph = (h * scale).ceil().max(1.0) as u32;
            let still = !animate || cx.reduce_motion();
            let t = if still { 0.0 } else {
                super::beat::again(ElementId::Name(format!("popover-grain-beat-{id}").into()), 18.0, window, cx);
                (super::beat::clock() % 7200.0) as f32
            };
            let q = |c: [f32; 3]| [(c[0] * 255.0).round() as u8, (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8];
            let key = PopoverKey {
                pw,
                ph,
                scale: (scale * 100.0).round() as u16,
                stops: [q(stops[0]), q(stops[1]), q(stops[2])],
                dark,
                tick: (t * 18.0).round() as i32,
            };
            let state = window.use_keyed_state(ElementId::Name(format!("popover-grain-{id}").into()), cx, |_, _| PopoverCache::default());
            let (image, old) = state.update(cx, |cache, _| {
                if let Some((saved, img)) = &cache.made && *saved == key {
                    return (img.clone(), None);
                }
                let img = Arc::new(RenderImage::new(vec![image::Frame::new(wash(pw, ph, scale, stops, dark, t, bold))]));
                let old = cache.made.replace((key, img.clone())).map(|(_, prev)| prev);
                (img, old)
            });
            let _ = window.paint_image(b, b, Corners::all(radius), image, 0, false);
            if let Some(old) = old { let _ = window.drop_image(old); }
        }).size_full(),
    ).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{grit, render_popover_corner, triad};
    use gpui::rgb;

    #[test]
    fn paper_keeps_one_grain_per_point_in_both_appearances() {
        for dark in [false, true] {
            let tile = super::paper_tile(dark);
            let pixels = tile.as_bytes(0).unwrap();
            let stride = super::PAPER as usize * 8;
            for pair in pixels.chunks_exact(stride * 2) {
                assert_eq!(&pair[..stride], &pair[stride..]);
                for point in pair.chunks_exact(8) { assert_eq!(&point[..4], &point[4..]); }
            }
            assert!(pixels.chunks_exact(4).any(|p| p[0] == 0 && p[3] > 20));
            assert!(pixels.chunks_exact(4).any(|p| p[0] == 255 && p[3] > 20));
        }
    }

    #[test]
    fn the_paper_of_a_picture_follows_its_strength() {
        let noise = |grain, dark| {
            let flat = image::RgbaImage::from_pixel(256, 256, image::Rgba([if dark { 60 } else { 210 }, 90, 120, 255]));
            let mut picture = flat.clone();
            super::stamp(&mut picture, super::strength(super::super::place::Backdrop::Place(super::super::place::PLACES[0]), grain).unwrap(), dark, 2);
            assert!(picture.pixels().all(|p| p[3] == 255) && picture.get_pixel(0, 0) == picture.get_pixel(1, 1));
            picture.pixels().zip(flat.pixels()).map(|(a, b)| a[0].abs_diff(b[0]) as u64).sum::<u64>()
        };
        for dark in [false, true] {
            let steps = [0, 25, 50, 90, 100].map(|g| noise(g, dark));
            assert!(steps[0] == 0 && steps.windows(2).all(|w| w[0] < w[1]), "{steps:?}");
        }
    }
    #[test]
    fn grit_is_bounded_and_deterministic() {
        for y in -10..10 {
            for x in -10..10 {
                let g = grit(x, y, 0x243f_6a88);
                assert!((-1.0..=1.0).contains(&g), "out of range: {g}");
                assert_eq!(g, grit(x, y, 0x243f_6a88));
            }
        }
    }

    #[test]
    fn popover_corner_hugs_top_right_leaves_bottom_clear_and_drifts() {
        let stops = triad(rgb(0xFF55A8).into(), true);
        let a = render_popover_corner(504, 420, 2.0, stops, true, 0.0);
        let b = render_popover_corner(504, 420, 2.0, stops, true, 3.0);
        assert!(a.get_pixel(498, 6).0[3] > 120);
        assert_eq!(a.get_pixel(20, 400).0[3], 0);
        let diff = a.as_raw().chunks_exact(4).zip(b.as_raw().chunks_exact(4)).filter(|(p, q)| p != q).count();
        assert!(diff > 500, "expected subtle drift across frames, got {diff}");
    }
}
