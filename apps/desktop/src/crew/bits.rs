//! Small things the pages of the agents share: the balloons, the panels, their buttons and the floating head.
pub use bruh_ui::components::{faded, hairline, inset};
use crate::{look::*, speech::beat, typing::menu::{self, Entry}};
use bruh_ui::components::Tone;
use gpui::{prelude::*, *};

/// «0:07», counted from a moment in seconds since 1970.
pub fn clock(seconds: f64) -> String { let s = seconds.max(0.0) as u64; format!("{}:{:02}", s / 60, s % 60) }
/// The time gone since `from`, drawn again each second while it is in sight.
pub fn elapsed(from: f64) -> impl IntoElement { Elapsed(from) }
#[derive(IntoElement)]
struct Elapsed(f64);
impl RenderOnce for Elapsed {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        beat(1, window, cx);
        div().flex_none().child(clock(bruh_core::model::now() - self.0))
    }
}

/// The small grey button of the system.
pub fn button(id: impl Into<ElementId>, words: impl Into<SharedString>, color: Hsla, _: &App) -> Button {
    Button::new(id, words).frame(Frame::SMALL).tone(Tone::Grey).ink(color)
}

/// The colour of what is chosen (`lookInk`): the one of the landscape or theme, or the blue of the system.
pub fn accent(cx: &App) -> Hsla {
    let chosen = cx.try_global::<crate::scenery::Kept>().and_then(|k| k.choice.backdrop.accent(k.dark));
    rgb(chosen.unwrap_or(if Look::of(cx).ink.l > 0.5 { 0x0A84FF } else { 0x007AFF })).into()
}
/// What a `.borderedProminent` button is filled with and written in: that colour in the window that has the keys, and as
/// any other button in one that does not.
pub fn filled(window: &Window, cx: &App) -> (Hsla, f32, Hsla) {
    let l = Look::of(cx);
    if window.is_window_active() { (accent(cx), 1.0, white()) } else { (l.ink, 0.08, l.ink) }
}
pub fn prominent(id: impl Into<ElementId>, words: impl Into<SharedString>, window: &Window, cx: &App) -> Button {
    Button::new(id, words).frame(Frame::SMALL).tone(if window.is_window_active() { Tone::Fill(accent(cx), white()) } else { Tone::Grey })
}

/// A choice of the form: its picture, its name and the two arrows. It opens a menu under it.
pub fn menu_field(id: &'static str, title: String, picture: Option<AnyElement>, entries: impl Fn(&mut Window, &mut App) -> Vec<Entry> + 'static, cx: &App) -> Stateful<Div> {
    let l = Look::of(cx);
    let face = div().h(px(24.0)).max_w(px(240.0)).px(px(10.0)).flex().items_center().gap(px(6.0)).rounded_full().bg(l.ink.opacity(0.08))
        .children(picture).child(div().min_w_0().truncate().text_size(px(12.5)).line_height(px(16.0)).child(title))
        .child(glyph("chevrons-up-down", 12.0, l.soft));
    menu::trigger(id, true, entries, face)
}

/// The user’s message, with its tail on the right (`Balloon.swift`).
pub fn balloon(fill: Hsla, inner: impl IntoElement) -> Div {
    let shape = canvas(|_, _, _| {}, move |b, _, window, _| {
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let at = |x: f32, y: f32| b.origin + point(px(w - x), px(y));
        let r = 18.0f32.min(h / 2.0);
        let outline = |mut path: PathBuilder| {
            // A cubic that reads as a quarter of a circle.
            let k = r * (1.0 - 0.5523);
            path.move_to(at(r, 0.0));
            path.line_to(at(w - r, 0.0));
            path.cubic_bezier_to(at(w, r), at(w - k, 0.0), at(w, k));
            path.line_to(at(w, h - r));
            path.cubic_bezier_to(at(w - r, h), at(w, h - k), at(w - k, h));
            path.line_to(at(24.0, h));
            path.curve_to(at(5.5, h + 5.0), at(14.0, h + 0.5));
            path.curve_to(at(r * 0.3, h - r * 0.3), at(9.5, h));
            path.cubic_bezier_to(at(0.0, h - r), at(k * 0.3, h - r * 0.55), at(0.0, h - r * 0.75));
            path.line_to(at(0.0, r));
            path.cubic_bezier_to(at(r, 0.0), at(0.0, k), at(k, 0.0));
            path.close();
            path.build()
        };
        if let Ok(path) = outline(PathBuilder::fill()) { window.paint_path(path, fill); }
    }).absolute().size_full();
    div().relative().child(shape).child(div().relative().px(px(13.0)).py(px(8.0)).child(inner))
}
