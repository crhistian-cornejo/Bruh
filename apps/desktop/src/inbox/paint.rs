//! Continuous solid grain wash rising softly from the foot of an empty inbox or detail pane, matching the notch's tactile
//! surface grain with a gentle living drift while visible. And behind the head, a strip of the engraved land.
use crate::{
    landscape::Band,
    room::Room,
    scenery::{
        beat,
        dither::lit,
        grain::{grit, sample_triad, smooth, triad},
        power,
    },
};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::Duration};

#[derive(Default)]
pub struct Pictures {
    wash: Option<(Key, Arc<RenderImage>)>,
    band: Option<(Band, Arc<RenderImage>)>,
    making: Option<(Band, Task<()>)>,
    gone: Option<Arc<RenderImage>>,
}
type Key = (u32, u32, u16, u32, i32);

/// How much of the foot wash is lit at normalised `(x, y)` in `[0, 1]`, rising softly from `y = 1` and thinning to zero
/// towards the top and both sides.
fn glow_at(x: f32, y: f32, t: f32) -> f32 {
    let side = (1.0 - (x * 2.0 - 1.0).abs().powi(4)).max(0.0);
    let phase = 1.4 + f64::from(t * 0.24);
    let field = lit(f64::from(x * 2.0 - 1.0), f64::from(y * 2.0 - 1.0), phase) as f32;
    let sway = 0.58 * (x * 5.2 + y * 3.4 - t * 0.36).sin() + 0.42 * (x * 3.1 - y * 4.5 + t * 0.25).cos();
    let rise = y.clamp(0.0, 1.0).powf(1.55);
    (field * rise * side * 1.32 * (0.93 + 0.07 * sway)).clamp(0.0, 1.0)
}

#[cfg(test)]
fn glow(x: f32, y: f32) -> f32 {
    glow_at(x, y, 0.0)
}

fn make(width: f32, height: f32, scale: f32, ink: Hsla, t: f32) -> Option<Arc<RenderImage>> {
    let (w, h) = ((width * scale).ceil().max(1.0) as u32, (height * scale).ceil().max(1.0) as u32);
    let dark = ink.l > 0.5;
    let stops = triad(ink, dark);
    let strength = (ink.a * if dark { 1.12 } else { 1.25 }).clamp(0.0, 1.0);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let inv_w = 1.0 / w as f32;
    let inv_h = 1.0 / h as f32;
    let half_w = (w as i32) / 2;

    for py in 0..h {
        let ny = (py as f32 + 0.5) * inv_h;
        // Upper rim is always empty, skip quickly.
        if ny < 0.08 { continue; }
        let gy = (h - 1 - py) as i32;
        let row = (py * w) as usize * 4;
        for px in 0..w {
            let nx = (px as f32 + 0.5) * inv_w;
            let level = glow_at(nx, ny, t);
            if level <= 0.002 { continue; }

            // Anchor physical pixel grain to the bottom-centre so resizing width never slides the texture.
            let gx = px as i32 - half_w;
            let g_a = grit(gx, gy, 0x243f_6a88);
            let g_b = grit(gx, gy, 0x85a3_08d3);

            let edge = (1.0 - level).min(level * 2.6).clamp(0.0, 1.0);
            let dispersed = (level + g_a * 0.18 * edge).clamp(0.0, 1.0);
            let alpha = (smooth(0.015, 0.96, dispersed) * strength).clamp(0.0, 1.0);
            if alpha <= 0.003 { continue; }

            let fold = 0.6 * (nx * 4.6 - ny * 3.8 + t * 0.28).sin() + 0.4 * (nx * 2.8 + ny * 3.1 - t * 0.21).cos();
            let pos = (1.0 - dispersed) * 1.45 + 0.25 + fold * 0.42 + g_b * 0.22;
            let mut c = sample_triad(&stops, pos);
            let tooth = g_a * if dark { 0.064 } else { 0.052 };
            c[0] = (c[0] + tooth).clamp(0.0, 1.0);
            c[1] = (c[1] + tooth).clamp(0.0, 1.0);
            c[2] = (c[2] + tooth).clamp(0.0, 1.0);

            let at = row + px as usize * 4;
            // GPUI expects BGRA8 with straight alpha.
            pixels[at] = (c[2] * 255.0).round() as u8;
            pixels[at + 1] = (c[1] * 255.0).round() as u8;
            pixels[at + 2] = (c[0] * 255.0).round() as u8;
            pixels[at + 3] = (alpha * 255.0).round() as u8;
        }
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(w, h, pixels)?)])))
}

/// The solid grain wash rising from the foot of a place `width` wide, `height` tall.
pub fn wash(kept: &mut Pictures, width: f32, height: f32, ink: Hsla, strength: f32, window: &mut Window, cx: &mut App) -> Div {
    // In steps, so a window being resized does not make one for every point.
    let width = (width / 40.0).ceil().max(1.0) * 40.0;
    let scale = window.scale_factor().clamp(1.0, 2.0);
    let alive = !cx.reduce_motion() && window.is_visible() && !power::saving() && !power::resting();
    let t = if alive {
        beat::again("inbox-foot-grain".into(), 8.0, window, cx);
        (beat::clock() % 7200.0) as f32
    } else {
        0.0
    };
    let ink = ink.opacity(strength);
    let c: Rgba = ink.into();
    let colour_key = u32::from_be_bytes([(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, (ink.a * 255.0) as u8]);
    let key: Key = (width as u32, height as u32, (scale * 100.0).round() as u16, colour_key, (t * 8.0).round() as i32);
    if kept.wash.as_ref().is_none_or(|(k, _)| *k != key) {
        if let Some(new) = make(width, height, scale, ink, t) {
            if let Some((_, old)) = kept.wash.replace((key, new)) {
                let _ = window.drop_image(old);
            }
        }
    }
    let image = kept.wash.as_ref().map(|s| s.1.clone());
    div().w(px(width)).h(px(height)).flex_none().child(canvas(|_, _, _| {}, move |b, _, window, _| {
        if let Some(image) = image { let _ = window.paint_image(b, b, Corners::default(), image, 0, false); }
    }).size_full())
}

/// The strip of land behind the head, printed away from the thread that draws. While a new one is made the one there was stays,
/// and a window being resized asks once it rests: a task replaced is a task dropped.
pub fn band(kept: &mut Pictures, wanted: Band, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if let Some(old) = kept.gone.take() { let _ = window.drop_image(old); }
    let have = kept.band.as_ref().is_some_and(|b| b.0 == wanted);
    if have { kept.making = None; } else if kept.making.as_ref().is_none_or(|m| m.0 != wanted) {
        let (spec, rest) = (wanted.clone(), kept.band.is_some());
        let task = cx.spawn(async move |room, cx| {
            if rest { cx.background_executor().timer(Duration::from_millis(120)).await; }
            let drawn = spec.clone();
            let image = cx.background_spawn(async move { drawn.print() }).await;
            let _ = room.update(cx, |room, cx| {
                let pictures = &mut room.parts.inbox.view.pictures;
                pictures.gone = pictures.band.replace((spec, image)).map(|b| b.1);
                pictures.making = None;
                cx.notify();
            });
        });
        kept.making = Some((wanted, task));
    }
    let (spec, image) = kept.band.as_ref()?;
    let (image, wide, tall) = (image.clone(), spec.wide as f32, spec.tall as f32);
    let picture = div().w(px(wide)).h(px(tall)).child(canvas(|_, _, _| {}, move |b, _, window, _| { let _ = window.paint_image(b, b, Corners::default(), image.clone(), 0, false); }).size_full());
    let strip = div().absolute().top_0().left_0().right_0().h(px(tall)).overflow_hidden().child(picture);
    // It comes in with the page; for who asked for less motion it is just there.
    Some(if cx.reduce_motion() { strip.into_any_element() } else { strip.with_animation("bandeja-franja", Animation::new(Duration::from_millis(280)).with_easing(crate::feel::ease_out), |d, t| d.opacity(t)).into_any_element() })
}

#[cfg(test)]
mod tests {
    use super::{glow, glow_at};
    #[test]
    fn the_weave_rises_from_the_foot() {
        assert_eq!((glow(0.5, 0.0), glow(0.0, 1.0), glow(1.0, 1.0)), (0.0, 0.0, 0.0));
        let at = |y: f32| (1..20).map(|i| glow(i as f32 / 20.0, y)).sum::<f32>();
        assert!(at(1.0) > at(0.6) && at(0.6) > at(0.2));
        // Subtle drift moves smoothly over time.
        assert!((glow_at(0.45, 0.85, 0.0) - glow_at(0.45, 0.85, 3.0)).abs() > 0.005);
    }
}
