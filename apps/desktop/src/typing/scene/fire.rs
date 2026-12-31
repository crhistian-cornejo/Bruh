//! The New Year in the field: a warm light while «feliz año» is written, and some fireworks over the chat when it leaves. They are the
//! ones of the landscape of New Year's Eve (landscape/newyear/fire.rs), bigger and quicker.
use super::*;
use crate::landscape::{hash, shell};

pub const LASTS: f32 = 3.6;
/// How much quicker than those of the landscape they go.
const PACE: f32 = 1.55;
/// When each leaves, where it opens (from the middle, of half the field; and over it, in points) and how big it is.
const SHELLS: [(f32, f32, f32, f32); 5] = [(0.0, -0.05, 250.0, 104.0), (0.22, -0.72, 200.0, 82.0), (0.42, 0.70, 224.0, 90.0), (0.72, -0.40, 306.0, 78.0), (0.94, 0.34, 176.0, 96.0)];
/// The colours of their light on the field, by night and by day.
const LIGHTS: [(u32, u32); 5] = [(0xF8D27A, 0xE9B94A), (0xF0825F, 0xF0A088), (0xEE93B4, 0xF0A9C2), (0x7FD6C6, 0x8AD5C8), (0xB3A2F2, 0xBDB0F2)];

fn wash(pen: &Pen, colour: Hsla, window: &mut Window) {
    if colour.a <= 0.004 { return; }
    window.paint_quad(fill(pen.field, linear_gradient(180.0, linear_color_stop(colour, 0.0), linear_color_stop(colour.opacity(0.0), 0.9))).corner_radii(px(pen.radius)));
}
pub(super) fn under(_: &Live, pen: &Pen, set: f32, show: Option<f32>, window: &mut Window, _: &mut App) {
    wash(pen, pen.tone(0xF2B04A, 0xF2C566).opacity(set * if pen.dark { 0.24 } else { 0.34 }), window);
    let Some(t) = show else { return };
    // Each lights the field as it opens.
    for (n, (at, ..)) in SHELLS.iter().enumerate() {
        let lit = t - at - crate::landscape::RISES / PACE;
        if lit > 0.0 { let (night, day) = LIGHTS[n]; wash(pen, pen.tone(night, day).opacity((-lit * 3.4).exp() * 0.42), window); }
    }
}
pub(super) fn over(s: &Live, pen: &Pen, _: f32, show: Option<f32>, window: &mut Window, _: &mut App) {
    let (Some(t), Some(show)) = (show, s.show.as_ref()) else { return };
    let field = show.from.unwrap_or(pen.field);
    let (half, top) = (f32::from(field.size.width) / 2.0, f32::from(field.origin.y));
    // Lower in a low window: they never go behind the header.
    let sky = ((top - 60.0) / 410.0).clamp(0.45, 1.0);
    let mut dots = Vec::with_capacity(4096);
    for (n, (at, x, up, big)) in SHELLS.iter().enumerate() {
        let from = half - 22.0;
        shell(&mut dots, (t - at) * PACE, (x * half, -up * sky), (from * (1.0 - 0.5 * hash(n as i32, 9)), 0.0), big * sky, show.seed + n as i32 * 7, pen.dark);
    }
    let origin = field.origin + point(px(half), px(0.0));
    // The air lights up around each as it opens.
    for (n, (at, x, up, big)) in SHELLS.iter().enumerate() {
        let lit = t - at - crate::landscape::RISES / PACE;
        if !(0.0..1.0).contains(&lit) { continue; }
        let (night, day) = LIGHTS[n];
        let colour = pen.tone(night, day).opacity((-lit * 4.5).exp() * if pen.dark { 0.50 } else { 0.42 });
        halo(origin + point(px(x * half), px(-up * sky)), big * sky * 0.8, colour, window);
    }
    for d in dots {
        let at = Bounds::new(origin + point(px(d.x), px(d.d)), size(px(d.size[0]), px(d.size[1])));
        let round = if d.round { at.size.width.min(at.size.height) / 2.0 } else { px(0.0) };
        window.paint_quad(fill(at, Hsla::from(rgb(d.colour.unwrap_or(0xF8D27A))).opacity(d.level)).corner_radii(round));
    }
}
