//! The small pieces a screen is put together with. They take their colours from `theme` and give under the finger as `motion` says.
use crate::{icons::{Symbol, icon}, motion::{Tap, tap, tint}, theme::{Look, ground}, tips::Named as _};
use gpui::{prelude::*, *};
use std::time::Duration;

/// An icon at its size in points, as `Image(systemName:)` in a font of that size.
pub fn glyph(name: &str, size: f32, color: Hsla) -> Symbol { icon(name).size(px(size)).text_color(color) }

/// A round button of one icon.
pub fn round(id: impl Into<ElementId>, name: &str, tip: &'static str, cx: &App) -> Tap {
    let (l, name) = (Look::of(cx), name.to_owned());
    tap(id, move |p, _, _| {
        div().size(relative(p.scale)).flex().items_center().justify_center().rounded_full().bg(l.lift.opacity(p.light)).text_color(tint(l.soft, l.ink, p.light))
            .child(icon(&name).size(px(18.0 * p.scale)))
    })
        .size(px(28.0)).says(tip, "").aria_label(tip)
}
/// A button with words. `strong` is the one that is expected.
pub fn button(id: impl Into<ElementId>, words: impl Into<SharedString>, strong: bool, cx: &App) -> Tap {
    let (l, words) = (Look::of(cx), words.into());
    let said = words.clone();
    let (fill, on_fill) = (l.main, l.on_main);
    tap(id, move |p, _, _| div().h(px(30.0 * p.scale)).px(px(13.0 * p.scale)).flex().items_center().justify_center().rounded_full().text_size(px(13.0 * p.scale)).font_weight(FontWeight::MEDIUM)
        .map(|d| if strong { d.bg(fill.opacity(1.0 - 0.1 * p.light)).text_color(on_fill) } else { d.bg(tint(l.lift, l.line, p.light)).text_color(l.ink) }).child(words))
        .h(px(30.0)).aria_label(said)
}
/// A small label with an icon that opens something.
pub fn chip(id: impl Into<ElementId>, name: &str, words: impl Into<SharedString>, on: bool, cx: &App) -> Tap {
    let (l, name, words) = (Look::of(cx), name.to_owned(), words.into());
    tap(id, move |p, _, _| {
        div().h(px(26.0 * p.scale)).px(px(9.0 * p.scale)).flex().items_center().gap(px(5.0)).rounded_full().text_size(px(12.5 * p.scale)).text_color(tint(l.soft, l.ink, p.light)).bg(l.lift.opacity(p.light))
            .child(icon(&name).size(px(16.0 * p.scale))).child(words)
    }).lit(on).h(px(26.0))
}
/// Gives under the finger, as the controls of Bruh do.
pub fn press(d: Stateful<Div>) -> Stateful<Div> { d.cursor_pointer().active(|s| s.opacity(0.72).mt(px(1.0))) }

/// Comes in from a little below, and stays still for who asked for less motion.
pub fn rise<E: IntoElement + Styled + 'static>(id: impl Into<ElementId>, what: E, cx: &App) -> AnyElement {
    if cx.reduce_motion() { return what.into_any_element(); }
    what.with_animation(id, Animation::new(Duration::from_millis(260)).with_easing(|t| { let t = 1.0 - t; 1.0 - t * t * t }), |e, t| e.opacity(t).mt(px((1.0 - t) * 10.0))).into_any_element()
}
/// The dot of what is at work: it breathes.
pub fn dot(id: impl Into<ElementId>, color: Hsla, alive: bool, cx: &App) -> AnyElement {
    let d = div().size(px(7.0)).flex_none().rounded_full().bg(color);
    if !alive || cx.reduce_motion() { return d.into_any_element(); }
    d.with_animation(id, Animation::new(Duration::from_millis(1400)).repeat(), |e, t| e.opacity(0.35 + 0.65 * (0.5 + 0.5 * (t * std::f32::consts::TAU).cos()))).into_any_element()
}
pub fn title(words: impl Into<SharedString>, cx: &App) -> Div { div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(Look::of(cx).soft).child(words.into()) }
pub fn note(words: impl Into<SharedString>, cx: &App) -> Div { div().text_size(px(12.5)).line_height(px(18.0)).text_color(Look::of(cx).soft).child(words.into()) }
pub fn card(cx: &App) -> Div { let l = Look::of(cx); div().flex().flex_col().gap(px(8.0)).p(px(12.0)).rounded(px(16.0)).bg(l.card).border_1().border_color(l.line) }

/// A card that floats: its ground, round corners and a hairline of ink of this strength. Its shadow is the caller's.
pub fn floating(l: &Look, radius: f32, line: f32) -> Div { div().rounded(px(radius)).bg(ground(l)).border_1().border_color(l.ink.opacity(line)) }
