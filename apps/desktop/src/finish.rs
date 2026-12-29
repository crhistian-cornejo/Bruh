//! The finish Bruh Native adds where Swift says nothing better, taken from Monocode: a hairline of light on the top edge of
//! what is raised and a second and closer shadow under what floats. All of it is painted with the box it dresses: nothing here
//! asks for frames.
use crate::look::{Look, shadow};
use gpui::{prelude::*, *};

mod morph;
pub use morph::morph;

/// The light a top edge catches, on dark only: on light there is nothing lighter to catch, and white over a hairline or
/// a grey pill takes a point off its shape.
pub fn edge_light(l: &Look) -> Hsla { white().opacity(if l.ink.l > 0.5 { 0.06 } else { 0.0 }) }

/// One point of light along the top of a box with round corners, thinning into them, over its hairline. A child of that box:
/// `radius` is the box's corner and `inset` is -1 when the hairline is the box's own border (a child is placed inside it),
/// 0 when a child draws it.
pub fn lip(radius: f32, inset: f32, light: Hsla) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        if light.a > 0.0 { window.paint_quad(quad(b, px(radius), transparent_black(), Edges { top: px(1.0), ..Edges::default() }, light, BorderStyle::Solid)); }
    }).absolute().top(px(inset)).left(px(inset)).right(px(inset)).bottom(px(inset))
}

/// The other side of `lip`: a shaded edge along the bottom, which gives a coloured tile its thickness.
pub fn foot(radius: f32, shade: Hsla) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| window.paint_quad(quad(b, px(radius), transparent_black(), Edges { bottom: px(1.5), ..Edges::default() }, shade, BorderStyle::Solid)))
        .absolute().top_0().left_0().size_full()
}

/// The face of a chosen tab, pill or row, raised a hair: the light of `tile.surface` in Monocode without its rim, so Swift's
/// colour and shape stay and only the light on it is new. A child of the pill, before its words. `how` (0 to 1) follows a
/// fill that comes in gradually.
pub fn raised(radius: f32, how: f32, l: &Look) -> impl IntoElement {
    let (sheen, light) = (white().opacity(if l.ink.l > 0.5 { 0.022 * how } else { 0.0 }), edge_light(l).opacity(how));
    canvas(|_, _, _| {}, move |b, _, window, _| {
        if sheen.a <= 0.0 { return; }
        let corners = px(radius.min(f32::from(b.size.height) / 2.0));
        window.paint_quad(fill(b, linear_gradient(180.0, linear_color_stop(sheen, 0.0), linear_color_stop(sheen.opacity(0.0), 1.0))).corner_radii(corners));
        window.paint_quad(quad(b, corners, transparent_black(), Edges { top: px(1.0), ..Edges::default() }, light, BorderStyle::Solid));
    }).absolute().top_0().left_0().size_full()
}

/// Swift's shadow and a closer, fainter one that seats the card on what is under it: two layers, as Monocode's popovers.
pub fn seated(main: BoxShadow) -> Vec<BoxShadow> { vec![shadow(0.08, 1.5, 1.0), main] }

/// The light a handle pushed past its limit gets, by how many points `past` it is: none inside the limit, some as soon as
/// it is reached and more the harder it is pushed. Monocode's `resize_limit`.
pub fn strain(past: f32) -> f32 {
    let past = past.abs();
    if past >= 1.0 { 0.35 + 0.65 * (1.0 - (-past / 72.0).exp()) } else { 0.0 }
}
/// That light, along the line of the handle: brightest beside the pointer (`along`, in the window) and running further the
/// more of it there is (`how`, 0 to 1). A child of the handle, over its line.
pub fn limit_glow(along: f32, how: f32, color: Hsla) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        if how <= 0.001 { return; }
        window.with_content_mask(Some(ContentMask { bounds: b }), |window| {
            // A wide faint band, a closer one and the line itself: gradients, where a blur would cost a pass each frame.
            for (across, strength, reach) in [(9.0, 0.05, 110.0), (5.0, 0.10, 140.0), (1.0, 0.55, 170.0)] {
                let reach = reach * (0.6 + 0.4 * how);
                let lit = color.opacity(how * strength);
                let dim = lit.opacity(0.0);
                for (top, from, to) in [(along - reach, dim, lit), (along, lit, dim)] {
                    let band = Bounds::new(point(b.center().x - px(across / 2.0), px(top)), size(px(across), px(reach)));
                    window.paint_quad(fill(band, linear_gradient(180.0, linear_color_stop(from, 0.0), linear_color_stop(to, 1.0))));
                }
            }
        });
    }).absolute().inset_0()
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::strain;

    #[test]
    fn the_light_shows_at_once_at_the_limit_and_grows_either_way() {
        assert_eq!((strain(0.0), strain(0.5), strain(f32::NAN)), (0.0, 0.0, 0.0));
        assert!(strain(2.0) > 0.3 && strain(200.0) > strain(2.0) && strain(200.0) <= 1.0);
        assert_eq!(strain(-200.0), strain(200.0));
    }
}
