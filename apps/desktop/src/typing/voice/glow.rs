//! Bottom-up granular colour gradient pulse under the waveform and upward granular swell when dictation finishes.
//! Uses native-pixel solid grain dispersion (same tactile language as `scenery::grain` and `callcard::island`) in the
//! original four voice glow hues (blue, purple, pink, orange).
use crate::{dressing::Turn, feel::{mix, tint}, scenery::grain::{grit, smooth}};
use gpui::{prelude::*, *};
use std::{f32::consts::PI, sync::Arc};

/// Duration of the upward granular swell played when dictation finishes.
pub const SWELL_DURATION: f32 = 0.72;

#[derive(Clone, PartialEq)]
struct InnerKey {
    pw: u32,
    ph: u32,
    scale: u16,
    stops: Vec<[u8; 3]>,
    dark: bool,
    active: bool,
    force: u8,
    swell: Option<u8>,
    tick: i32,
}

#[derive(Default)]
struct InnerCache {
    made: Option<(InnerKey, Arc<RenderImage>)>,
}

/// Smoothly samples an arbitrary multi-stop colour ramp at `pos` in `[0, 1]`.
pub(crate) fn sample_stops(stops: &[[f32; 3]], pos: f32) -> [f32; 3] {
    if stops.is_empty() { return [1.0, 1.0, 1.0]; }
    if stops.len() == 1 { return stops[0]; }
    let x = pos.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let i = (x.floor() as usize).min(stops.len() - 2);
    let f = x - i as f32;
    let f = f * f * (3.0 - 2.0 * f);
    [
        mix(stops[i][0], stops[i + 1][0], f),
        mix(stops[i][1], stops[i + 1][1], f),
        mix(stops[i][2], stops[i + 1][2], f),
    ]
}

fn hsla_to_rgb3(colours: &[Hsla]) -> Vec<[f32; 3]> {
    colours.iter().map(|&c| { let r = Rgba::from(c); [r.r, r.g, r.b] }).collect()
}

fn gradient_hsla(colours: &[Hsla], at: f32) -> Hsla {
    if colours.is_empty() { return white(); }
    if colours.len() == 1 { return colours[0]; }
    let x = at.clamp(0.0, 1.0) * (colours.len() - 1) as f32;
    let i = (x.floor() as usize).min(colours.len() - 2);
    tint(colours[i], colours[i + 1], x - i as f32)
}

/// Renders the inner granular gradient image (BGRA straight alpha, physical pixels):
/// - While `active`: a bottom-up luminous pulse beneath the waveform reacting to `force`.
/// - While `swell_p` is `Some(p)`: a bottom-to-top granular colour wave sweeping across the composer card and dissolving.
pub(crate) fn render_inner(
    pw: u32,
    ph: u32,
    scale: f32,
    stops: &[[f32; 3]],
    dark: bool,
    active: bool,
    force: f32,
    swell_p: Option<f32>,
    t: f32,
) -> image::RgbaImage {
    let inv = 1.0 / scale;
    let (w, h) = (pw as f32 * inv, ph as f32 * inv);
    let mid_x = w * 0.5;
    let cx_px = (pw as i32) / 2;
    let force = force.clamp(0.0, 1.0);

    let (swell_ease, swell_surge, base_fade) = match swell_p {
        Some(p) => {
            let p = p.clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - p).powi(3);
            let surge = (p.powf(0.68) * PI).sin().max(0.0);
            let fade = 1.0 - p.powf(1.55);
            (ease, surge, fade)
        }
        None => (0.0, 0.0, 1.0),
    };

    let pulse_strength = if active {
        (if dark { mix(0.38, 0.78, force) } else { mix(0.24, 0.52, force) }) * base_fade
    } else {
        0.0
    };
    let swell_strength = if swell_surge > 0.002 {
        (if dark { 0.80 } else { 0.58 }) * swell_surge
    } else {
        0.0
    };

    let mut bytes = vec![0u8; (pw * ph * 4) as usize];
    if pulse_strength <= 0.002 && swell_strength <= 0.002 {
        return image::RgbaImage::from_raw(pw, ph, bytes).expect("exact voice inner buffer");
    }

    let half_w = (w * mix(0.46, 0.58, force)).max(36.0);
    let pulse_h = (h * mix(0.36, 0.72, force)).max(16.0);
    let rim_h = mix(8.0, 18.0, force);
    let crest_base = h * (-0.10 + swell_ease * 1.38);
    let band_h = (h * (0.44 + swell_ease * 0.34)).max(20.0);
    let launch_decay = swell_p.map_or(0.0, |p| (1.0 - p.clamp(0.0, 1.0)).powf(1.35));
    let drift = (t * 0.62).sin() * 0.08;

    for py in 0..ph {
        // Distance upward from the bottom edge of the card, in logical pixels.
        let y_bot = (ph as f32 - 1.0 - py as f32 + 0.5) * inv;
        // Skip rows completely above both the active bottom pulse and the rising swell crest.
        let max_active_y = if pulse_strength > 0.002 { pulse_h * 2.15 } else { -1.0 };
        let max_swell_y = if swell_strength > 0.002 { crest_base + band_h * 1.35 } else { -1.0 };
        if y_bot > max_active_y.max(max_swell_y) { continue; }

        let gy_bot = (ph as i32 - 1) - py as i32;
        let row = (py * pw) as usize * 4;

        for px in 0..pw {
            let x = (px as f32 + 0.5) * inv;
            let dx = x - mid_x;
            let nx_card = dx / (w * 0.5).max(1.0);
            let sway = 0.58 * (dx * 0.022 + y_bot * 0.036 + t * 0.55).sin()
                + 0.42 * (dx * 0.015 - y_bot * 0.044 - t * 0.38).cos();

            // 1) Bottom-up pulse directly below the waveform.
            let pulse_a = if pulse_strength > 0.002 && y_bot <= max_active_y {
                let horiz = (-((dx / half_w).abs() * 1.14).powi(2)).exp();
                let v_pool = (-(y_bot / (pulse_h * (0.94 + 0.08 * sway))).powi(2)).exp();
                let v_rim = (-(y_bot / rim_h).powi(2)).exp();
                let level = (horiz * (0.50 * v_pool + 0.62 * v_rim) * (0.94 + 0.06 * sway)).clamp(0.0, 1.0);
                level * pulse_strength
            } else {
                0.0
            };

            // 2) Bottom-to-top granular colour swell on finish.
            let swell_a = if swell_strength > 0.002 {
                // Slight dome arch so the centre lifts ahead of the corners.
                let crest = crest_base * (1.0 - 0.13 * nx_card * nx_card) + sway * 4.0;
                let delta = y_bot - crest;
                let wave = if delta >= 0.0 {
                    (-(delta / (band_h * 0.38)).powi(2)).exp()
                } else {
                    (-(delta / (band_h * 0.86)).powi(2)).exp()
                };
                let launch = (-(y_bot / (h * 0.42).max(16.0)).powi(2)).exp()
                    * (-(nx_card * 0.92).powi(2)).exp()
                    * launch_decay;
                let level = ((wave * 0.94 + launch * 0.44) * (0.94 + 0.06 * sway)).clamp(0.0, 1.0);
                level * swell_strength
            } else {
                0.0
            };

            // Smooth union of pulse and swell envelopes.
            let combined = (1.0 - (1.0 - pulse_a) * (1.0 - swell_a)).clamp(0.0, 1.0);
            if combined <= 0.004 { continue; }

            // Native-pixel anchored grain so resizing never shimmers.
            let gx = px as i32 - cx_px;
            let g_a = grit(gx, gy_bot, 0x243f_6a88);
            let g_b = grit(gx, gy_bot, 0x85a3_08d3);

            // Granular dispersion along soft edges gives the gradient its fine speckled dissolve.
            let edge = (1.0 - combined).min(combined * 2.5).clamp(0.0, 1.0);
            let grain_spread = if swell_strength > pulse_strength { 0.24 } else { 0.20 };
            let dispersed = (combined + g_a * grain_spread * edge).clamp(0.0, 1.0);
            let alpha = smooth(0.015, 0.95, dispersed).clamp(0.0, 1.0);
            if alpha <= 0.003 { continue; }

            // Multi-stop colour gradient flowing horizontally with organic silk folds + grain scatter.
            let u = (x / w.max(1.0)).clamp(0.0, 1.0);
            let warp = 0.55 * (y_bot * 0.032 - t * 0.34).sin() + 0.45 * (dx * 0.020 + t * 0.26).cos();
            let fold = 0.62 * (dx * 0.018 - y_bot * 0.036 + t * 0.42 + warp * 0.85).sin()
                + 0.38 * (dx * 0.011 + y_bot * 0.024 - t * 0.28).cos();
            let pos = (u + drift + fold * 0.09 + g_b * 0.075).clamp(0.0, 1.0);
            let mut c = sample_stops(stops, pos);

            // Fine luminous paper/film tooth over the colours.
            let lum = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            let tooth = g_a * (0.068 + 0.074 * smooth(0.06, 0.58, lum));
            let chroma = g_b * 0.024;
            c[0] = (c[0] + tooth + chroma).clamp(0.0, 1.0);
            c[1] = (c[1] + tooth).clamp(0.0, 1.0);
            c[2] = (c[2] + tooth - chroma).clamp(0.0, 1.0);

            // GPUI RenderImage expects straight alpha in BGRA byte order.
            let at = row + px as usize * 4;
            bytes[at] = (c[2] * 255.0).round() as u8;
            bytes[at + 1] = (c[1] * 255.0).round() as u8;
            bytes[at + 2] = (c[0] * 255.0).round() as u8;
            bytes[at + 3] = (alpha * 255.0).round() as u8;
        }
    }
    image::RgbaImage::from_raw(pw, ph, bytes).expect("exact voice inner buffer")
}

/// Inner granular colour wash clipped cleanly to the composer card's rounded corners.
/// Draws behind the dictated words and monochrome waveform so text stays sharp.
pub(crate) fn inner_layer(
    colours: Vec<Hsla>,
    dark: bool,
    active: bool,
    force: f32,
    swell_p: Option<f32>,
    t: f32,
    radius: f32,
) -> impl IntoElement + use<> {
    let stops = hsla_to_rgb3(&colours);
    canvas(|_, _, _| {}, move |b, _, window, cx| {
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        if w <= 1.0 || h <= 1.0 { return; }
        let scale = window.scale_factor().clamp(1.0, 2.0);
        let pw = (w * scale).ceil().max(1.0) as u32;
        let ph = (h * scale).ceil().max(1.0) as u32;
        let q = |c: &[f32; 3]| [(c[0] * 255.0).round() as u8, (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8];
        let key = InnerKey {
            pw,
            ph,
            scale: (scale * 100.0).round() as u16,
            stops: stops.iter().map(q).collect(),
            dark,
            active,
            force: (force.clamp(0.0, 1.0) * 32.0).round() as u8,
            swell: swell_p.map(|p| (p.clamp(0.0, 1.0) * 60.0).round() as u8),
            tick: (t * 24.0).round() as i32,
        };
        let state = window.use_keyed_state("voice-inner-grain", cx, |_, _| InnerCache::default());
        let (image, old) = state.update(cx, |cache, _| {
            if let Some((saved, img)) = &cache.made && *saved == key {
                return (img.clone(), None);
            }
            let img = Arc::new(RenderImage::new(vec![image::Frame::new(render_inner(
                pw, ph, scale, &stops, dark, active, force, swell_p, t,
            ))]));
            let old = cache.made.replace((key, img.clone())).map(|(_, prev)| prev);
            (img, old)
        });
        let corners = Corners::all(px(radius.min(h / 2.0).min(w / 2.0)));
        let _ = window.paint_image(b, b, corners, image, 0, false);
        if let Some(old) = old { let _ = window.drop_image(old); }
    })
    .absolute()
    .inset_0()
}

/// Outer bottom-up colour underglow and luminous bottom-to-top rim stroke over the composer card.
/// Stays anchored to the bottom edge while speaking (leaving the top calm) and climbs upward on swell.
pub(crate) fn outer_layer(
    colours: Vec<Hsla>,
    dark: bool,
    active: bool,
    force: f32,
    swell_p: Option<f32>,
    t: f32,
) -> impl IntoElement + use<> {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        let (x0, y0, w, h) = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height));
        if w <= 2.0 || h <= 2.0 { return; }
        let r = crate::dressing::eased(crate::typing::pill::COMPOSER);
        let turn_of = Turn::of(r, (w / 2.0).min(h / 2.0));
        let force = force.clamp(0.0, 1.0);
        let drift = (t * 0.62).sin() * 0.08;

        let (swell_ease, swell_surge, base_fade) = match swell_p {
            Some(p) => {
                let p = p.clamp(0.0, 1.0);
                (1.0 - (1.0 - p).powi(3), (p.powf(0.68) * PI).sin().max(0.0), 1.0 - p.powf(1.65))
            }
            None => (0.0, 0.0, 1.0),
        };

        // 1) Soft coloured underglow anchored beneath the bottom edge (kept within the 14px bottom air).
        let under_strength = ((if active { (0.30 + 0.42 * force) * base_fade } else { 0.0 })
            + 0.56 * swell_surge * (1.0 - swell_ease * 0.55))
            .clamp(0.0, 0.95)
            * if dark { 1.0 } else { 0.72 };

        if under_strength > 0.01 {
            let cols = ((w / 18.0).ceil() as usize).clamp(8, 36);
            let out = (6.0 + 4.0 * force + 3.0 * swell_surge).min(12.5);
            let layers = [(out, 0.09), (out * 0.62, 0.16), (out * 0.30, 0.28)];
            for i in 0..cols {
                let ax = w * i as f32 / cols as f32;
                let bx = w * (i + 1) as f32 / cols as f32;
                let u = ((ax + bx) * 0.5 / w).clamp(0.0, 1.0);
                // Taper gently toward the left and right corners.
                let edge_fade = (1.0 - ((u - 0.5) * 2.0).powi(2)).clamp(0.0, 1.0).powf(0.65);
                if edge_fade <= 0.02 { continue; }
                let col = gradient_hsla(&colours, (u + drift).clamp(0.0, 1.0));
                let mask = ContentMask {
                    bounds: Bounds::from_corners(
                        point(px(x0 + ax), px(y0 + h * 0.42)),
                        point(px(x0 + bx + 0.5), px(y0 + h + out + 1.0)),
                    ),
                };
                window.with_content_mask(Some(mask), |window| {
                    for (spread, weight) in layers {
                        let a = under_strength * edge_fade * weight;
                        if a < 0.006 { continue; }
                        let ring = Bounds::new(
                            point(px(x0 - spread * 0.35), px(y0 - spread * 0.2)),
                            size(px(w + spread * 0.7), px(h + spread * 1.15)),
                        );
                        window.paint_quad(quad(
                            ring,
                            px(crate::dressing::undone((r + spread * 0.5).max(0.0))),
                            transparent_black(),
                            px((spread * 0.58).max(1.5)),
                            col.opacity(a),
                            BorderStyle::Solid,
                        ));
                    }
                });
            }
        }

        // 2) Bottom-to-top coloured luminous rim: bright under the waveform, tapering cleanly up the sides.
        let ring = outline(w - 1.5, h - 1.5, turn_of.inside(0.75));
        let pulse_reach = mix(0.46, 0.70, force);
        let pulse_rim = if active { (if dark { 0.78 } else { 0.62 }) * mix(0.65, 1.0, force) * base_fade } else { 0.0 };
        let swell_rim = (if dark { 0.96 } else { 0.78 }) * swell_surge;
        let crest_norm = -0.06 + swell_ease * 1.24;

        for pair in ring.windows(2) {
            let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
            let (mx, my) = ((ax + bx) * 0.5, (ay + by) * 0.5);
            let from_bottom = ((h - my) / h.max(1.0)).clamp(0.0, 1.0);

            let pa = if pulse_rim > 0.008 && from_bottom < pulse_reach {
                pulse_rim * smooth(pulse_reach, 0.0, from_bottom).powf(1.35)
            } else {
                0.0
            };
            let sa = if swell_rim > 0.008 {
                let d = from_bottom - crest_norm;
                let band = if d >= 0.0 { (-(d / 0.22).powi(2)).exp() } else { (-(d / 0.56).powi(2)).exp() };
                swell_rim * band
            } else {
                0.0
            };
            let alpha = (1.0 - (1.0 - pa) * (1.0 - sa)).clamp(0.0, 1.0);
            if alpha < 0.01 { continue; }

            let u = (mx / w.max(1.0)).clamp(0.0, 1.0);
            let col = gradient_hsla(&colours, (u + drift).clamp(0.0, 1.0));
            let long = (bx - ax).hypot(by - ay).max(0.001);
            let (ox, oy) = ((bx - ax) / long * 0.35, (by - ay) / long * 0.35);

            // Soft outer halo pass on the brighter lower/crest portion of the rim.
            if alpha > 0.12 {
                let mut halo = PathBuilder::stroke(px(3.6 + 1.4 * force + 1.8 * swell_surge));
                halo.move_to(point(px(x0 + 0.75 + ax - ox), px(y0 + 0.75 + ay - oy)));
                halo.line_to(point(px(x0 + 0.75 + bx + ox), px(y0 + 0.75 + by + oy)));
                if let Ok(path) = halo.build() { window.paint_path(path, col.opacity(alpha * 0.24)); }
            }

            let mut stroke = PathBuilder::stroke(px(1.35 + 0.45 * swell_surge));
            stroke.move_to(point(px(x0 + 0.75 + ax - ox), px(y0 + 0.75 + ay - oy)));
            stroke.line_to(point(px(x0 + 0.75 + bx + ox), px(y0 + 0.75 + by + oy)));
            if let Ok(path) = stroke.build() { window.paint_path(path, col.opacity(alpha)); }
        }
    })
    .absolute()
    .top(px(-1.0))
    .left(px(-1.0))
    .right(px(-1.0))
    .bottom(px(-1.0))
}

/// The points of a rounded rectangle, close enough for its corners to stay round.
pub(crate) fn outline(w: f32, h: f32, turn: Turn) -> Vec<(f32, f32)> {
    let r = turn.reach;
    let mut all = Vec::new();
    let straight = |all: &mut Vec<(f32, f32)>, a: (f32, f32), b: (f32, f32)| {
        let n = (((b.0 - a.0).abs() + (b.1 - a.1).abs()) / 6.0).ceil().max(1.0) as usize;
        for i in 0..n { let t = i as f32 / n as f32; all.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)); }
    };
    straight(&mut all, (r, 0.0), (w - r, 0.0));
    all.extend(turn.points().rev().map(|(x, y)| (w - x, y)));
    straight(&mut all, (w, r), (w, h - r));
    all.extend(turn.points().map(|(x, y)| (w - x, h - y)));
    straight(&mut all, (w - r, h), (r, h));
    all.extend(turn.points().rev().map(|(x, y)| (x, h - y)));
    straight(&mut all, (0.0, h - r), (0.0, r));
    all.extend(turn.points());
    all.push(all[0]);
    all
}

#[cfg(test)]
mod tests {
    use super::{outline, render_inner, sample_stops};

    #[test]
    fn inner_pulse_hugs_bottom_and_leaves_top_calm() {
        let stops = [[0.0, 0.57, 1.0], [0.86, 0.20, 0.95], [1.0, 0.22, 0.37], [1.0, 0.57, 0.19]];
        let img = render_inner(400, 120, 2.0, &stops, true, true, 0.55, None, 0.0);
        let bottom_mid = img.get_pixel(200, 116).0[3];
        let top_mid = img.get_pixel(200, 4).0[3];
        assert!(bottom_mid > 90 && top_mid < 15, "bottom={bottom_mid} top={top_mid}");
        // Left side stays blue-dominant, right side stays warm orange-dominant (BGRA byte order).
        let left = img.get_pixel(30, 114).0;
        let right = img.get_pixel(370, 114).0;
        assert!(left[0] > left[2], "expected blue-dominant on left: {left:?}");
        assert!(right[2] > right[0], "expected warm orange-dominant on right: {right:?}");
    }

    #[test]
    fn granular_swell_climbs_from_bottom_to_top_and_dissolves() {
        let stops = [[0.0, 0.57, 1.0], [0.86, 0.20, 0.95], [1.0, 0.22, 0.37], [1.0, 0.57, 0.19]];
        let early = render_inner(360, 120, 2.0, &stops, true, false, 0.0, Some(0.15), 0.2);
        let late = render_inner(360, 120, 2.0, &stops, true, false, 0.0, Some(0.62), 0.5);
        let done = render_inner(360, 120, 2.0, &stops, true, false, 0.0, Some(1.0), 0.8);
        assert!(early.get_pixel(180, 108).0[3] > early.get_pixel(180, 12).0[3]);
        assert!(late.get_pixel(180, 16).0[3] > 60, "expected swell wave near top, got {}", late.get_pixel(180, 16).0[3]);
        assert_eq!(done.get_pixel(180, 60).0[3], 0);
    }

    #[test]
    fn sample_stops_reaches_ends_and_rim_closes() {
        let stops = [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0]];
        assert_eq!(sample_stops(&stops, 0.0), [0.0, 0.0, 1.0]);
        assert_eq!(sample_stops(&stops, 1.0), [1.0, 0.0, 0.0]);
        let ring = outline(300.0, 76.0, super::Turn::of(22.0, 38.0));
        assert_eq!(ring.first(), ring.last());
        assert!(ring.iter().all(|(x, y)| (-0.01..=300.01).contains(x) && (-0.01..=76.01).contains(y)));
    }
}
