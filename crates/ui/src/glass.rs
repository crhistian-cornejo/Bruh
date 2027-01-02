//! Frosted boxes and fading edges, as SwiftUI's materials and gradient masks: an invisible quad with a mark in its border
//! colour, which the renderers vendored with Bruh answer (vendor/gpui_platform_apple/src/glass.rs has the same numbers).
use gpui::*;

const FROST: f32 = 0.707_106_77;
const FROST_END: f32 = 0.577_215_66;
const REVEAL: f32 = 0.618_034;
const FADE_BEGIN: f32 = 0.271_828;
const FADE_END: f32 = 0.314_159;
const FADE_ASIDE: f32 = 0.291_828;
const SWELL: f32 = 0.414_213_57;
const STEP: f32 = 4096.;
const BEAM: f32 = 0.361_803;
const BEAM_DOWN: f32 = 0.461_803;
const BEAM_STRIDE: f32 = 65536.;
/// `.regularMaterial`'s blur, as measured on screen: the sigma of its gaussian, in points.
const BLUR: f32 = 55.0;

/// A square quad with no border: GPUI passes it to the renderer whole, and a renderer that does not know it shows nothing.
/// `a` and `b` are what the mark carries, from 0 to 1.
fn marker(window: &mut Window, bounds: Bounds<Pixels>, kind: f32, a: f32, b: f32) {
    let mark = Hsla { h: kind, s: a.clamp(0.0, 1.0), l: b.clamp(0.0, 1.0), a: 0.0 };
    window.paint_quad(quad(bounds, px(0.0), hsla(0.0, 0.0, 0.0, 0.001), px(0.0), mark, BorderStyle::Solid));
}
/// A length in points, as a mark carries it: in device pixels.
fn length(window: &Window, points: f32) -> f32 { points * window.scale_factor() / STEP }

/// `.regularMaterial` in each appearance, fitted to the real one over flat colours: the tint laid over the blur, and how
/// much the blur's colours are raised first.
fn material(dark: bool) -> (Rgba, f32) { if dark { (rgba(0x343637b0), 2.0) } else { (rgba(0xdfe1e1ad), 1.25) } }

/// Blurs what is behind the box it is put in and lays the material over it: the first child of a box with no fill of its
/// own. `edge` is the width of the box's border, which the glass goes under as it does in SwiftUI. The box's `shadows` are
/// given here, not to the box: they fall outside it only.
pub fn frosted(radius: f32, edge: f32, dark: bool, shadows: Vec<BoxShadow>) -> impl IntoElement {
    let (tint, saturation) = material(dark);
    canvas(|_, _, _| (), move |bounds, _, window, _| {
        let sigma = length(window, BLUR);
        marker(window, bounds, FROST, 0.0, sigma);
        window.paint_drop_shadows(bounds, Corners::all(px(radius)), &shadows);
        let corner = length(window, radius);
        marker(window, bounds, FROST_END, corner, saturation / 16.0);
        window.paint_quad(fill(bounds, tint).corner_radii(px(radius)));
    }).absolute().top(px(-edge)).left(px(-edge)).right(px(-edge)).bottom(px(-edge))
}

/// Blurs a whole box by `points` and lays a colour over it: what goes behind something seen large. `round` are its corners.
pub fn veil(points: f32, tint: Hsla, round: f32) -> impl IntoElement {
    canvas(|_, _, _| (), move |bounds, _, window, _| {
        // It blurs its own box only: taking in the nothing around the small chat would leave its edge see-through.
        if points > 0.2 { let (sigma, corner) = (length(window, points), length(window, round)); marker(window, bounds, FROST, 1.0, sigma); marker(window, bounds, FROST_END, corner, 1.0 / 16.0); }
        window.paint_quad(fill(bounds, tint).corner_radii(px(round)));
    }).absolute().inset_0()
}

/// Reuse the veil's sharp and blurred textures. The wave removes the dimming and blur together.
pub fn lift_veil(points: f32, dim: f32, progress: f32) -> impl IntoElement {
    canvas(|_, _, _| (), move |bounds, _, window, _| {
        if points <= 0.2 || progress >= 1.0 { return; }
        let sigma = length(window, points);
        marker(window, bounds, FROST, 1.0, sigma);
        marker(window, bounds, REVEAL, progress, dim);
    }).absolute().inset_0()
}

/// A round of glass with a tint of its own (`.glassEffect(.regular.tint(…))`): what is behind it, blurred, and the colour.
pub fn tinted(radius: f32, tint: Hsla) -> impl IntoElement {
    canvas(|_, _, _| (), move |bounds, _, window, _| {
        let (sigma, corner) = (length(window, 8.0), length(window, radius));
        marker(window, bounds, FROST, 0.0, sigma);
        marker(window, bounds, FROST_END, corner, 1.0 / 16.0);
        window.paint_quad(fill(bounds, tint).corner_radii(px(radius)));
    }).absolute().inset_0()
}

/// A drop of clear glass, as the bars of the system: what goes behind it is blurred and livelier, with a light along its upper edge and a
/// little shade at its foot. It is lighter than `frosted`, so the background is still felt through it.
pub fn liquid(radius: f32, dark: bool) -> impl IntoElement {
    let shade = |y: f32, blur: f32, spread: f32, color: Hsla, inset: bool| BoxShadow { color, offset: point(px(0.0), px(y)), blur_radius: px(blur), spread_radius: px(spread), inset };
    let (tint, top, foot, rim) = if dark { (hsla(0.0, 0.0, 0.2, 0.42), white().opacity(0.30), white().opacity(0.07), white().opacity(0.14)) } else { (white().opacity(0.5), white().opacity(0.95), black().opacity(0.05), black().opacity(0.09)) };
    div().absolute().inset_0().child(canvas(|_, _, _| (), move |bounds, _, window, _| {
        let (sigma, corner) = (length(window, 14.0), length(window, radius));
        marker(window, bounds, FROST, 0.0, sigma);
        window.paint_drop_shadows(bounds, Corners::all(px(radius)), &[shade(3.0, 12.0, 0.0, black().opacity(if dark { 0.35 } else { 0.10 }), false)]);
        marker(window, bounds, FROST_END, corner, 1.6 / 16.0);
        window.paint_quad(fill(bounds, tint).corner_radii(px(radius)));
    }).absolute().inset_0())
        .child(div().absolute().inset_0().rounded(px(radius)).border(px(0.5)).border_color(rim).shadow(vec![shade(1.0, 1.0, 0.0, top, true), shade(-2.0, 5.0, 0.0, foot, true)]))
}

/// Lets `content` fade out at its top and bottom: `edges` gives each height from the box, read once it is laid out.
pub fn fade_edges(content: impl IntoElement, edges: impl Fn(Bounds<Pixels>) -> (Pixels, Pixels) + 'static) -> Div { fading(content, FADE_BEGIN, edges) }
/// The same at its left and its right, only where a row that scrolls goes on.
pub fn fade_sides(content: impl IntoElement, scroll: ScrollHandle) -> Div {
    fading(content, FADE_ASIDE, move |_| {
        let at = f32::from(-scroll.offset().x);
        let (left, right) = sides(at, f32::from(scroll.max_offset().x) - at);
        (px(left), px(right))
    })
}
/// Fixed subtle fade along the left and/or right edges (used for non-wrapping code panes that extend sideways).
pub fn fade_horizontal(content: impl IntoElement, left: f32, right: f32) -> Div {
    fading(content, FADE_ASIDE, move |_| (px(left), px(right)))
}
/// Goes in the box of a `fade_sides`, after it: brings the item that `wants` names out from under the faded sides, once. Its
/// place is not known until the row is laid out, so it moves on the next frame.
pub fn reveal(scroll: ScrollHandle, wants: std::rc::Rc<std::cell::Cell<Option<usize>>>) -> impl IntoElement {
    canvas(move |_, window, _| {
        let Some(item) = wants.take().and_then(|at| scroll.bounds_for_item(at)) else { return };
        let (row, at) = (scroll.bounds(), scroll.offset());
        let (left, right) = (f32::from(item.left() - row.left()), f32::from(item.right() - row.left()));
        let to = beside(-f32::from(at.x), left, right, f32::from(row.size.width), f32::from(scroll.max_offset().x));
        if (to + f32::from(at.x)).abs() > 0.5 { scroll.set_offset(point(px(-to), at.y)); window.on_next_frame(|window, _| window.refresh()); }
    }, |_, _, _, _| ()).absolute().size_0()
}
/// How far along a row has to be for an item to be clear of its faded sides, moving the least; one that does not fit shows its start.
fn beside(at: f32, left: f32, right: f32, wide: f32, most: f32) -> f32 {
    let to = if right - at > wide - BAND { right - wide + BAND } else { at };
    (if left - to < BAND { left - BAND } else { to }).clamp(0.0, most.max(0.0))
}
/// What is left whole of a box whose ends fade.
fn between(all: Bounds<Pixels>, first: Pixels, last: Pixels, aside: bool) -> Bounds<Pixels> {
    let along = |a: Pixels, b: Pixels| if aside { point(a, b) } else { point(b, a) };
    Bounds::from_corners(all.origin + along(first, px(0.0)), all.bottom_right() - along(last, px(0.0)))
}
fn fading(content: impl IntoElement, begin: f32, edges: impl Fn(Bounds<Pixels>) -> (Pixels, Pixels) + 'static) -> Div {
    let edges = std::rc::Rc::new(edges);
    let mark = |kind: f32, edges: std::rc::Rc<dyn Fn(Bounds<Pixels>) -> (Pixels, Pixels)>| canvas(|_, _, _| (), move |bounds, _, window, _| {
        let (top, bottom) = edges(bounds);
        // What turns where it fades cannot go to a layer over it.
        if kind == FADE_END { faded(); } else { fades(between(bounds, top, bottom, kind == FADE_ASIDE)); }
        if top > px(0.0) || bottom > px(0.0) { let (a, b) = (length(window, top.into()), length(window, bottom.into())); marker(window, bounds, kind, a, b); }
    }).absolute().top_0().left_0().size_full();
    div().relative().child(mark(begin, edges.clone())).child(content).child(mark(FADE_END, edges))
}

thread_local! {
    /// Where the lists being painted do not fade.
    static WHOLE: std::cell::RefCell<Vec<Bounds<Pixels>>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// The edges of a list fade between these two: `whole` is what is left between them.
fn fades(whole: Bounds<Pixels>) { WHOLE.with_borrow_mut(|all| all.push(whole)); }
fn faded() { WHOLE.with_borrow_mut(|all| { all.pop(); }); }
/// Whether all of `at` is where nothing fades, of what is being painted now.
pub fn whole(at: &Bounds<Pixels>) -> bool { WHOLE.with_borrow(|all| clear(at, all)) }
fn clear(at: &Bounds<Pixels>, whole: &[Bounds<Pixels>]) -> bool { whole.iter().all(|w| at.is_contained_within(w)) }

/// How tall the band of a wave is, and how far it pushes at its strongest, in points.
const WAVE: f32 = 280.0;
const PUSH: f32 = 6.5;
/// A wave that bends what is drawn under it, from the foot of the box to its top or, with `down`, the other way. `wave` gives,
/// as it is painted, where across the window it comes from, how far along it is and how much of it there is. Only the band it
/// is at is copied, and nothing is asked of the renderer once it is gone.
pub fn swell(wave: impl Fn(&mut App) -> Option<(bool, f32, f32, f32)> + 'static) -> impl IntoElement {
    canvas(|_, _, _| (), move |bounds, _, window, cx| {
        let Some((down, from, at, much)) = wave(cx) else { return };
        let push = PUSH * much;
        if push < 0.2 { return; }
        // The front is at 0.3 of the band: it starts and ends out of the box.
        let (foot, top) = (f32::from(bounds.size.height), -WAVE);
        let y = if down { top + (foot - top) * at } else { foot + (top - foot) * at };
        let band = Bounds::new(point(bounds.origin.x, bounds.origin.y + px(y)), size(bounds.size.width, px(WAVE)));
        let middle = (from - f32::from(bounds.origin.x)) / f32::from(bounds.size.width).max(1.0);
        let strength = length(window, push) + if down { 0.5 } else { 0.0 };
        window.with_content_mask(Some(ContentMask { bounds }), |window| marker(window, band, SWELL, strength, middle));
    }).size_full()
}

/// How far the light is, in steps, and the scale of the screen in what is left over: a mark has room for two numbers only.
fn carried(at: f32, scale: f32) -> f32 { (at.clamp(0.0, 1.0) * BEAM_STRIDE).round() + (scale / 8.0).min(0.99) }
/// The light of a message over the whole of the box it is put in: up from the field or, with `down`, from the header. `at` is how far
/// it is, `middle` where its centre is across the box, from 0 to 1, and the alpha of `colour` how much of it there is.
pub fn beam(down: bool, at: f32, middle: f32, colour: Hsla) -> impl IntoElement {
    canvas(|_, _, _| (), move |bounds, _, window, _| {
        let mark = Hsla { h: if down { BEAM_DOWN } else { BEAM }, s: carried(at, window.scale_factor()), l: middle, a: 0.0 };
        window.paint_quad(quad(bounds, px(0.0), colour, px(0.0), mark, BorderStyle::Solid));
    }).absolute().inset_0()
}

/// Heights of the two fading bands of a list that scrolls: `above` and `below` are how far it can still go each way.
pub fn bands(above: f32, below: f32) -> (f32, f32) { (if above > 2.0 { 16.0 } else { 0.0 }, if below > 2.0 { 22.0 } else { 0.0 }) }

/// Widths of the two bands of a row. They grow with what is hidden, so the first pixel of a scroll does not jump.
/// The widest that a side fades.
const BAND: f32 = 34.0;
fn sides(before: f32, after: f32) -> (f32, f32) { let band = |more: f32| if more > 1.0 { (more * 1.5).min(BAND) } else { 0.0 }; (band(before), band(after)) }

/// As tall as its rows, up to `limit`; from there on it scrolls, and it fades at the side where there is more (`Well`
/// in Swift's Feel).
pub fn well(id: impl Into<SharedString>, limit: Pixels, rows: Vec<AnyElement>) -> Well { Well { id: id.into(), limit, rows } }
#[derive(IntoElement)]
pub struct Well { id: SharedString, limit: Pixels, rows: Vec<AnyElement> }
impl RenderOnce for Well {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = window.use_keyed_state(ElementId::Name(self.id.clone()), cx, |_, _| ScrollHandle::new()).read(cx).clone();
        let list = div().id(self.id).flex().flex_col().max_h(self.limit).overflow_y_scroll().track_scroll(&scroll).children(self.rows);
        fade_edges(list, move |_| {
            let at = f32::from(-scroll.offset().y);
            let (top, bottom) = bands(at, f32::from(scroll.max_offset().y) - at);
            (px(top), px(bottom))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{BEAM_STRIDE, bands, beside, carried, clear, sides};
    use gpui::{Bounds, point, px, size};
    #[test]
    fn the_light_tells_the_renderer_where_it_is_and_the_scale() {
        // As the renderers read it.
        for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
            for at in [0.0, 0.013, 0.5, 0.9999, 1.0] {
                let mark = carried(at, scale);
                assert!((mark.floor() / BEAM_STRIDE - at).abs() < 0.0001 && (mark.fract() * 8.0 - scale).abs() < 0.05, "{at} {scale}");
            }
        }
    }
    #[test]
    fn an_item_is_clear_of_the_faded_sides() {
        // In the middle, at each end, and one that is clear already.
        assert_eq!(beside(0.0, 300.0, 400.0, 300.0, 900.0), 134.0);
        assert_eq!(beside(500.0, 300.0, 400.0, 300.0, 900.0), 266.0);
        assert_eq!(beside(0.0, 1100.0, 1200.0, 300.0, 900.0), 900.0);
        assert_eq!(beside(120.0, 0.0, 100.0, 300.0, 900.0), 0.0);
        assert_eq!(beside(200.0, 300.0, 400.0, 300.0, 900.0), 200.0);
    }
    #[test]
    fn a_row_fades_at_the_side_where_there_is_more() {
        assert_eq!((sides(0.0, 0.0), sides(0.0, 200.0), sides(200.0, 200.0), sides(8.0, 0.5)), ((0.0, 0.0), (0.0, 34.0), (34.0, 34.0), (12.0, 0.0)));
    }
    #[test]
    fn a_list_fades_only_where_there_is_more() {
        assert_eq!((bands(0.0, 0.0), bands(0.0, 40.0), bands(40.0, 40.0), bands(40.0, 1.0)), ((0.0, 0.0), (0.0, 22.0), (16.0, 22.0), (16.0, 0.0)));
    }
    #[test]
    fn what_fades_stays_in_its_column() {
        let at = |y: f32| Bounds::new(point(px(10.0), px(y)), size(px(12.0), px(12.0)));
        let list = Bounds::new(point(px(0.0), px(20.0)), size(px(100.0), px(200.0)));
        assert!(clear(&at(50.0), &[]) && clear(&at(50.0), &[list]));
        assert!(!clear(&at(15.0), &[list]) && !clear(&at(215.0), &[list]));
        // One list in another has to be clear of both.
        assert!(!clear(&at(50.0), &[list, Bounds::new(point(px(0.0), px(60.0)), size(px(100.0), px(80.0)))]));
    }
}
