//! The field full of water: a surface that the pointer pushes, light that comes down and a school of fish, all of it one shader of the
//! renderers (the mark `WATER`, vendor/gpui_platform_apple/src/glass.rs). Sending the message, Orejas leaps out of it and dives again.
use super::*;
use crate::landscape::hash;
use bruh_figure::{Mood, Pose, Renderer};
use std::sync::Arc;

pub const LASTS: f32 = 3.1;
const WATER: f32 = 0.131_421;
const WATER_DARK: f32 = 0.231_421;
/// How much the box goes over the field for the waves, the same as in the shader.
const CREST: f32 = 16.0;
/// When she comes out and when she is back in, how high she goes and how big she is.
const LEAP: (f32, f32) = (0.35, 1.45);
const HIGH: f32 = 128.0;
const BIG: f32 = 92.0;
/// Where she comes out and goes in, of the width of the field.
const PATH: (f32, f32) = (0.24, 0.72);
const DRAINS: f32 = 0.6;

/// How full it is, how rough, and where and how hard it is pushed `t` seconds into the show.
fn swell(t: f32, wide: f32) -> (f32, f32, f32, f32) {
    let hit = |at: f32| if t < at { 0.0 } else { (-(t - at) * 3.2).exp() };
    // It gathers under her before she comes out.
    let gathers = (t / LEAP.0).clamp(0.0, 1.0);
    let (x, push) = if t < LEAP.0 { (PATH.0, 1.5 * ease_out(gathers)) } else if t < LEAP.1 { (PATH.0, 1.5 * (-(t - LEAP.0) * 5.0).exp() * ((t - LEAP.0) * 11.0).cos()) } else { (PATH.1, -1.7 * (-(t - LEAP.1) * 3.6).exp() * ((t - LEAP.1) * 10.0).cos()) };
    let full = 1.0 - ease_in_out(((t - (LASTS - DRAINS)) / DRAINS).clamp(0.0, 1.0));
    (full, (0.25 + hit(LEAP.0) + 1.1 * hit(LEAP.1)).min(1.3), x * wide, push)
}
/// Where her middle is, from the left and over the rest of the water, and how far through the leap she is.
fn leap(t: f32, wide: f32) -> Option<(f32, f32, f32)> {
    // She is under the water a little before and after.
    let u = (t - LEAP.0) / (LEAP.1 - LEAP.0);
    (-0.12..=1.12).contains(&u).then(|| (wide * (PATH.0 + (PATH.1 - PATH.0) * u), HIGH * 4.0 * u * (1.0 - u) - 6.0, u.clamp(0.0, 1.0)))
}

pub(super) fn under(s: &Live, pen: &Pen, set: f32, show: Option<f32>, window: &mut Window, _: &mut App) {
    let (wide, _) = pen.size();
    let at = s.pointer.map_or(wide / 2.0, |p| p.x.into());
    let (full, rough, x, push) = match show { Some(t) => swell(t, wide), None => (set, 0.35 * s.lively() * if pen.still { 0.0 } else { 1.0 }, at, -0.55 * s.push) };
    if full <= 0.004 { return; }
    // Orejas is behind the water, so that its own waves are what covers her as she comes out and goes in.
    if let (Some((x, up, u)), Some(cat)) = (show.and_then(|t| leap(t, wide)), s.pictures.cat.as_ref()) {
        let mask = Bounds::from_corners(pen.field.origin - point(px(BIG), px(HIGH + BIG * 2.0)), pen.field.bottom_right() + point(px(BIG), px(-1.0)));
        let at = Bounds::centered_at(pen.field.origin + point(px(x), px(-up)), size(px(BIG), px(BIG)));
        let n = ((u * cat.len() as f32) as usize).min(cat.len() - 1);
        window.with_content_mask(Some(ContentMask { bounds: mask.intersect(&window.content_mask().bounds) }), |window| { let _ = window.paint_image(at, at, Corners::default(), cat[n].clone(), 0, false); });
    }
    let scale = window.scale_factor().clamp(0.5, 7.0);
    let carried = Hsla { h: if pen.dark { WATER_DARK } else { WATER }, s: (pen.radius * scale).round() + scale / 8.0, l: s.phase, a: 0.0 };
    let told = Hsla { h: rough, s: x / wide.max(1.0), l: push, a: full };
    let over = pen.field.extend(Edges { top: px(CREST), ..Edges::default() });
    window.paint_quad(quad(over, px(0.0), told, px(0.0), carried, BorderStyle::Solid));
}

/// A drop that jumps `n`th of a splash: where it is from where it fell, how big and how much it is seen.
fn drop_at(n: i32, seed: i32, t: f32, strong: f32) -> Option<(f32, f32, f32, f32)> {
    let of = |salt: i32| hash(n + seed * 97, salt);
    let life = 0.55 + 0.75 * of(1);
    let t = t - 0.10 * of(2);
    if !(0.0..life).contains(&t) { return None; }
    let (vx, vy) = ((of(3) - 0.5) * 300.0 * strong, (150.0 + 300.0 * of(4).powf(1.6)) * strong);
    Some((vx * t, vy * t - 460.0 * t * t, 1.4 + 2.6 * of(5) * of(6), (1.0 - t / life).min(0.35) / 0.35))
}
pub(super) fn over(s: &Live, pen: &Pen, _: f32, show: Option<f32>, window: &mut Window, _: &mut App) {
    let Some(t) = show else { return };
    let (wide, _) = pen.size();
    let seed = s.show.as_ref().map_or(0, |s| s.seed);
    let to = |x: f32, y: f32| pen.field.origin + point(px(x), px(y));
    let (light, deep) = (pen.tone(0xBFF0FC, 0x5FB6D6), pen.tone(0x3FA9C9, 0x8CCDE4));
    for (at, count, strong, x) in [(LEAP.0 - 0.05, 70, 0.85, PATH.0), (LEAP.1 - 0.04, 110, 1.0, PATH.1)] {
        for n in 0..count {
            let Some((dx, up, side, seen)) = drop_at(n, seed + (x * 10.0) as i32, t - at, strong) else { continue };
            let x = x * wide + dx + (hash(n, seed) - 0.5) * 46.0;
            // Back in the water it is no longer a drop.
            if up < 0.0 && (0.0..wide).contains(&x) { continue; }
            dot(to(x, -up), side, if n % 3 == 0 { light } else { deep }.opacity(0.9 * seen), window);
        }
    }
    // She drips.
    for n in 0..26 {
        let born = LEAP.0 + 0.10 + (LEAP.1 - LEAP.0 - 0.15) * n as f32 / 26.0;
        let (Some((x, up, _)), age) = (leap(born, wide), t - born) else { continue };
        if !(0.0..0.7).contains(&age) { continue; }
        let up = up - BIG * 0.30 - 420.0 * age * age;
        if up > 0.0 { dot(to(x + (hash(n, 71) - 0.5) * BIG * 0.6, -up), 1.6 + 1.4 * hash(n, 72), light.opacity(0.85), window); }
    }
}

/// How many pictures of her there are, from looking up to looking down.
const TURNS: usize = 13;
/// Her head, asked for once and drawn away from the window. Without a graphics card that draws her there is only the splash.
pub(super) fn fetch(scene: &Scene, window: &Window, cx: &mut Context<Room>) {
    if std::mem::replace(&mut scene.0.borrow_mut().pictures.asked, true) || cx.reduce_motion() { return; }
    let (side, mine) = ((BIG * window.scale_factor()).round() as u32, scene.clone());
    cx.spawn(async move |_, cx| {
        let made = cx.background_executor().spawn(async move { portraits(side) }).await;
        mine.0.borrow_mut().pictures.cat = made;
    }).detach();
}
fn portraits(side: u32) -> Option<Vec<Arc<RenderImage>>> {
    let mut renderer = Renderer::new().ok()?;
    let pose = Pose { mood: Mood::Delighted, look: [0.35, -0.1], head: true, still: true, ..Pose::default() };
    let (w, h) = (480u32, 504u32);
    let whole = image::RgbaImage::from_raw(w, h, renderer.render(&bruh_figure::uniforms(&pose, 1.0), w, h).ok()?)?;
    let cut = 360;
    let head = image::imageops::crop_imm(&whole, (w - cut) / 2, (h - cut) / 2, cut, cut).to_image();
    let small = image::imageops::resize(&head, side, side, image::imageops::FilterType::Triangle);
    Some((0..TURNS).map(|n| {
        let lean = (n as f32 / (TURNS - 1) as f32 - 0.5) * 1.5;
        let mut turned = turn(&small, lean).into_raw();
        crate::face::straight(&mut turned);
        Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(side, side, turned).expect("the same size"))]))
    }).collect())
}
/// A picture turned around its middle, in radians, with its colours still multiplied by their alpha.
pub(super) fn turn(from: &image::RgbaImage, by: f32) -> image::RgbaImage {
    let (w, h) = from.dimensions();
    let (cx, cy, (sin, cos)) = (w as f32 / 2.0, h as f32 / 2.0, by.sin_cos());
    image::RgbaImage::from_fn(w, h, |x, y| {
        let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
        let (u, v) = (dx * cos + dy * sin + cx - 0.5, dy * cos - dx * sin + cy - 0.5);
        let (left, top) = (u.floor(), v.floor());
        let get = |x: f32, y: f32| if x >= 0.0 && y >= 0.0 && x < w as f32 && y < h as f32 { from.get_pixel(x as u32, y as u32).0 } else { [0; 4] };
        let near = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(a, b)| (get(left + a, top + b), (1.0 - (u - left - a).abs()) * (1.0 - (v - top - b).abs())));
        image::Rgba([0, 1, 2, 3].map(|c| near.iter().map(|(p, much)| p[c] as f32 * much).sum::<f32>().round() as u8))
    })
}
#[cfg(test)]
pub fn told(t: f32, wide: f32) -> ((f32, f32, f32, f32), Option<(f32, f32, f32)>) { (swell(t, wide), leap(t, wide)) }
#[cfg(test)]
pub fn drops(t: f32) -> usize { (0..110).filter(|n| drop_at(*n, 3, t, 1.0).is_some()).count() }
