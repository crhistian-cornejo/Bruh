//! The light on what is raised and the shade under what floats: a hairline on the top edge and a second and closer shadow. All of
//! it is painted with the box it dresses: nothing here asks for frames.
use crate::theme::{Look, shadow};
use gpui::{prelude::*, *};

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
