//! Small things the pages of the agents share: the ring of work, the balloons, the panels, their buttons and the floating head.
use crate::{feel::{follow, lift, tap, Tap}, look::*, speech::beat, typing::menu::{self, Entry}};
use gpui::{prelude::*, *};
use std::{f32::consts::TAU, sync::OnceLock, time::Instant};

/// A turn of the ring takes this long (`Loops.swift`).
const TURN: f64 = 1.05;
/// Where the comet of the ring begins and how bright it is from there, as fractions of the circle.
const COMET: [(f32, f32); 5] = [(0.14, 0.0), (0.42, 0.35), (0.70, 0.82), (0.85, 1.0), (0.94, 1.0)];

pub fn comet_alpha(at: f32) -> f32 {
    if at < COMET[0].0 || at > COMET[4].0 { return 0.0; }
    for pair in COMET.windows(2) { let ((a, va), (b, vb)) = (pair[0], pair[1]); if at <= b { return va + (vb - va) * (at - a) / (b - a); } }
    1.0
}
fn turned() -> f32 { static FROM: OnceLock<Instant> = OnceLock::new(); ((FROM.get_or_init(Instant::now).elapsed().as_secs_f64() % TURN) / TURN) as f32 }

/// The ring that turns while something works.
pub fn spinner(size: f32, width: f32, tint: Hsla, track: Hsla) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, cx| crate::pane::spark::paint(b, window, cx, move |b, window, cx| {
        let t = if cx.reduce_motion() { 0.0 } else { turned() };
        let (mid, radius) = (b.center(), (size - width) / 2.0);
        let at = |turn: f32| mid + point(px(radius * (turn * TAU).cos()), px(radius * (turn * TAU).sin()));
        let mut arc = |from: f32, to: f32, color: Hsla| {
            let mut path = PathBuilder::stroke(px(width));
            path.move_to(at(from));
            let steps = (((to - from) * 96.0).ceil() as usize).max(1);
            for n in 1..=steps { path.line_to(at(from + (to - from) * n as f32 / steps as f32)); }
            if let Ok(path) = path.build() { window.paint_path(path, color); }
        };
        arc(0.0, 1.0, track);
        const PIECES: usize = 36;
        let (from, to) = (COMET[0].0, COMET[4].0);
        for n in 0..PIECES {
            let (a, c) = (from + (to - from) * n as f32 / PIECES as f32, from + (to - from) * (n + 1) as f32 / PIECES as f32);
            arc(a + t, c + t, tint.opacity(comet_alpha((a + c) / 2.0)));
        }
        // The round end of the comet.
        let end = at(to + t);
        window.paint_quad(fill(Bounds::new(end - point(px(width / 2.0), px(width / 2.0)), size_of(width)), tint).corner_radii(px(width / 2.0)));
        beat(30, window, cx);
    })).size(px(size)).flex_none()
}
fn size_of(side: f32) -> Size<Pixels> { gpui::size(px(side), px(side)) }

/// How lit a diagonal of the square of dots is, from its place in the turn.
#[cfg_attr(not(test), allow(dead_code))]
pub fn dot_light(turn: f32, band: usize) -> f32 {
    let wave = 0.5 + 0.5 * ((turn - (band + 1) as f32 / 5.0) * TAU).cos();
    0.14 + 0.62 * wave * wave
}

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

/// The room of a panel inside a form.
pub fn inset(l: &Look) -> Div { div().w_full().p(px(12.0)).rounded(px(17.0)).bg(l.ink.opacity(0.055)).border_1().border_color(l.ink.opacity(0.075)) }
pub fn hairline(l: &Look) -> Div { div().w_full().h(px(1.0)).flex_none().bg(l.ink.opacity(0.1)) }

/// The small grey button of the system.
pub fn button(id: impl Into<ElementId>, words: impl Into<SharedString>, color: Hsla, cx: &App) -> Tap {
    let (l, words) = (Look::of(cx), words.into());
    tap(id, move |p, _, _| div().h(px(20.0)).px(px(10.0)).flex().items_center().justify_center().rounded(px(5.0)).bg(l.ink.opacity(0.08 + 0.05 * p.light))
        .text_size(px(11.0)).line_height(px(14.0)).text_color(color).child(words)).h(px(20.0))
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
pub fn prominent(id: impl Into<ElementId>, words: impl Into<SharedString>, window: &Window, cx: &App) -> Tap {
    let ((fill, rest, color), words) = (filled(window, cx), words.into());
    tap(id, move |p, _, _| div().h(px(20.0)).px(px(10.0)).flex().items_center().justify_center().rounded(px(5.0)).bg(fill.opacity(if rest < 1.0 { rest + 0.05 * p.light } else { 1.0 - 0.14 * p.light }))
        .text_size(px(11.0)).line_height(px(14.0)).text_color(color).child(words)).h(px(20.0))
}

/// A page that scrolls over its foot: it fades out there instead of being cut, and only on the side where there is more.
pub fn faded(key: &'static str, list: Stateful<Div>, window: &mut Window, cx: &mut App) -> Div {
    let scroll = window.use_keyed_state(key, cx, |_, _| ScrollHandle::new()).read(cx).clone();
    let list = list.flex_1().min_h_0().overflow_y_scroll().track_scroll(&scroll);
    crate::frost::fade_edges(list, move |_| {
        let at = f32::from(-scroll.offset().y);
        let more = f32::from(scroll.max_offset().y) - at;
        (px(if at > 2.0 { 16.0 } else { 0.0 }), px(if more > 2.0 { 22.0 } else { 0.0 }))
    }).flex_1().min_h_0().flex().flex_col()
}

/// A choice of the form: its picture, its name and the two arrows. It opens a menu under it.
pub fn menu_field(id: &'static str, title: String, picture: Option<AnyElement>, entries: impl Fn(&mut Window, &mut App) -> Vec<Entry> + 'static, cx: &App) -> Stateful<Div> {
    let l = Look::of(cx);
    let face = div().h(px(24.0)).max_w(px(240.0)).px(px(10.0)).flex().items_center().gap(px(6.0)).rounded_full().bg(l.ink.opacity(0.08))
        .children(picture).child(div().min_w_0().truncate().text_size(px(12.5)).line_height(px(16.0)).child(title))
        .child(glyph("chevrons-up-down", 12.0, l.soft));
    menu::trigger(id, true, entries, face)
}

/// A switch of the system, in the ink of the text.
pub fn switch(id: &'static str, on: bool, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let l = Look::of(cx);
    let t = follow(id, if on { 1.0 } else { 0.0 }, lift(), window, cx);
    div().id(id).w(px(44.0)).h(px(20.0)).flex_none().relative().rounded_full().bg(l.ink.opacity(0.10 + 0.10 * t.clamp(0.0, 1.0)))
        .child(div().absolute().top(px(1.0)).left(px(1.0 + 16.0 * t)).w(px(26.0)).h(px(18.0)).rounded_full().bg(if l.ink.l > 0.5 { l.ink } else { l.paper }).shadow_sm())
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
