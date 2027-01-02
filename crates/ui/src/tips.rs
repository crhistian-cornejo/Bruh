//! The name of a small control, soon after the pointer rests on it (`Tip.swift`). One label for the whole window, over everything.
//! Use `speech::tip("id", "Copiar").keys("⌘C").edge(Edge::Leading).child(button)`.
use crate::{controls::floating, motion::ease_out, theme::{Look, shadow}};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc, time::{Duration, Instant}};

/// What the app says of the edge of its window: how much of it is not to be written on. It changes with the zoom, so it is asked each time.
static FRAME: std::sync::OnceLock<fn(&App) -> f32> = std::sync::OnceLock::new();
pub fn stay_clear_of(frame: fn(&App) -> f32) { let _ = FRAME.set(frame); }
fn frame(cx: &App) -> f32 { FRAME.get().map_or(0.0, |f| f(cx)) }

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Edge { Leading, #[default] Center, Trailing, /// At its left, level with it: for the ones in a column at the right of a window.
    Aside }

#[derive(Clone)]
struct Shown { key: SharedString, text: SharedString, keys: SharedString, rect: Bounds<Pixels>, edge: Edge, below: bool, from: Instant }
#[derive(Default)]
struct Tips { current: Option<Shown>, gone: Option<Instant>, there: bool }
impl Global for Tips {}

/// Said by a control each time it is drawn: when the one that has the label stops being there, the label goes with it.
fn here(key: &str, cx: &mut App) {
    let tips = cx.default_global::<Tips>();
    if tips.current.as_ref().is_some_and(|s| s.key.as_str() == key) { tips.there = true; }
}

/// The next one comes without waiting when another has just gone.
pub fn delay(since_last: Option<Duration>) -> Duration { Duration::from_millis(if since_last.is_some_and(|d| d < Duration::from_millis(600)) { 50 } else { 450 }) }
/// A long path keeps its start and its end.
pub fn fit(text: &str, limit: usize) -> String {
    let all: Vec<char> = text.chars().collect();
    if all.len() <= limit || limit <= 2 { return text.to_owned(); }
    let end = (limit - 1) * 2 / 3;
    all[..limit - 1 - end].iter().collect::<String>() + "…" + &all[all.len() - end..].iter().collect::<String>()
}

fn enter(key: SharedString, text: SharedString, keys: SharedString, rect: Bounds<Pixels>, edge: Edge, below: bool, cx: &mut App) {
    if cx.default_global::<Tips>().current.as_ref().is_some_and(|s| s.key == key) { return; }
    let tips = cx.default_global::<Tips>();
    let visible = tips.current.as_ref().is_some_and(|s| s.from <= Instant::now());
    let wait = delay(if visible { Some(Duration::ZERO) } else { tips.gone.map(|g| g.elapsed()) });
    tips.current = Some(Shown { key, text, keys, rect, edge, below, from: Instant::now() + wait });
    cx.spawn(async move |cx| { cx.background_executor().timer(wait + Duration::from_millis(5)).await; cx.update(|cx| cx.refresh_windows()); }).detach();
}
fn leave(key: &str, cx: &mut App) {
    let tips = cx.default_global::<Tips>();
    if tips.current.as_ref().is_some_and(|s| s.key.as_str() == key) {
        if tips.current.take().is_some_and(|s| s.from <= Instant::now()) { tips.gone = Some(Instant::now()); }
        cx.refresh_windows();
    }
}
/// Puts one up at once: for the pictures.
pub fn show(text: &str, keys: &str, rect: Bounds<Pixels>, edge: Edge, cx: &mut App) {
    cx.default_global::<Tips>().current = Some(Shown { key: "puppet".into(), text: text.to_owned().into(), keys: keys.to_owned().into(), rect, edge, below: false, from: Instant::now() });
}

/// For something inside a sentence, from the paint of its words.
pub fn over_words(hit: &Hitbox, key: &str, words: String, window: &mut Window, cx: &mut App) {
    if words.is_empty() { return; }
    let (hit, key): (Hitbox, SharedString) = (hit.clone(), format!("{key} {:?}", hit.bounds.origin).into());
    here(&key, cx);
    window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble { return; }
        let edge = if hit.bounds.center().x > window.viewport_size().width / 2.0 { Edge::Trailing } else { Edge::Leading };
        if hit.is_hovered(window) { enter(key.clone(), words.clone().into(), "".into(), hit.bounds, edge, false, cx) } else { leave(&key, cx) }
    });
}

#[derive(IntoElement)]
pub struct Tip { id: SharedString, text: SharedString, keys: SharedString, edge: Edge, below: bool, quiet: bool, held: Vec<AnyElement> }
/// Wraps a control and names it under the pointer.
pub fn tip(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Tip { Tip { id: id.into(), text: text.into(), keys: "".into(), edge: Edge::Center, below: false, quiet: false, held: vec![] } }
impl Tip {
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Tip { self.keys = keys.into(); self }
    /// The side it lines up with, so it never leaves the window.
    pub fn edge(mut self, edge: Edge) -> Tip { self.edge = edge; self }
    /// Under its control, for the ones at the top of a window.
    pub fn below(mut self) -> Tip { self.below = true; self }
    /// Nothing to say now: what it opens is already open.
    pub fn quiet(mut self, on: bool) -> Tip { self.quiet = on; self }
}
impl ParentElement for Tip { fn extend(&mut self, all: impl IntoIterator<Item = AnyElement>) { self.held.extend(all) } }
impl RenderOnce for Tip {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let rect: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let (seen, over, pressed, drawn) = (rect.clone(), self.id.clone(), self.id.clone(), self.id.clone());
        let (id, text, keys, edge, below, quiet) = (self.id.clone(), self.text, self.keys, self.edge, self.below, self.quiet);
        div().id(SharedString::from(format!("tip {}", self.id))).relative().flex_none()
            .on_hover(move |on, _, cx| if *on && !quiet && !text.is_empty() { enter(id.clone(), text.clone(), keys.clone(), rect.get(), edge, below, cx) } else { leave(&over, cx) })
            .capture_any_mouse_down(move |_, _, cx| leave(&pressed, cx))
            .children(self.held)
            .child(canvas(move |b, _, cx| { seen.set(b); here(&drawn, cx); }, |_, _, _, _| {}).absolute().inset_0())
    }
}

/// Some keys as each system writes them: `hot("⇧⌘D")`.
pub fn hot(keys: &str) -> String { if cfg!(target_os = "macos") { keys.to_owned() } else { keys.replace("⌘", "Ctrl+").replace("⇧", t!("Mayús+")).replace(&format!("{}Ctrl+", t!("Mayús+")), &format!("Ctrl+{}", t!("Mayús+"))) } }
/// A name with its keys, for `sides::action`.
pub fn named(name: &str, keys: &str) -> String { format!("{name}  {}", hot(keys)) }

/// The little card of a name, with its keys apart.
pub fn face(l: &Look, text: &str, keys: &str) -> Div {
    floating(l, 7.0, 0.14).h(px(23.0)).px(px(8.0)).flex().items_center().gap(px(6.0)).shadow(vec![shadow(0.2, 8.0, 2.0)])
        .text_size(px(11.0)).font_weight(FontWeight::MEDIUM).text_color(l.ink).whitespace_nowrap().child(fit(text, 44))
        .when(!keys.is_empty(), |d| d.child(div().h(px(14.0)).px(px(4.0)).flex().items_center().rounded(px(4.0)).bg(l.ink.opacity(0.1)).text_size(px(10.0)).text_color(l.soft).child(keys.replace("⌘ ", "⌘"))))
}

/// The label, if one is due. For the `over` of this part.
pub fn label(window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let shown = cx.default_global::<Tips>().current.clone()?;
    let since = Instant::now().checked_duration_since(shown.from)?;
    let t = if cx.reduce_motion() { 1.0 } else { ease_out((since.as_secs_f32() / 0.12).min(1.0)) };
    if t < 1.0 { window.request_animation_frame(); }
    let l = Look::of(cx);
    let below = shown.below || f32::from(shown.rect.top()) < 33.0;
    let x = match shown.edge { Edge::Leading => shown.rect.left(), Edge::Center => shown.rect.center().x, Edge::Trailing => shown.rect.right(), Edge::Aside => shown.rect.left() - px(8.0) };
    let y = if shown.edge == Edge::Aside { shown.rect.center().y } else if below { shown.rect.bottom() + px(6.0) } else { shown.rect.top() - px(6.0) };
    let corner = match (below, shown.edge) { (_, Edge::Aside) => Anchor::RightCenter, (false, Edge::Leading) => Anchor::BottomLeft, (false, Edge::Center) => Anchor::BottomCenter, (false, Edge::Trailing) => Anchor::BottomRight, (true, Edge::Leading) => Anchor::TopLeft, (true, Edge::Center) => Anchor::TopCenter, (true, Edge::Trailing) => Anchor::TopRight };
    // Painted after everything else, so it knows whether its control still is.
    let key = shown.key.clone();
    let watch = canvas(|_, _, _| (), move |_, _, _, cx| {
        let tips = cx.default_global::<Tips>();
        if !std::mem::take(&mut tips.there) && key.as_str() != "puppet" { cx.defer(move |cx| leave(&key, cx)); }
    }).absolute().size_0();
    let label = face(&l, &shown.text, &shown.keys).relative().child(watch).opacity(t);
    Some(deferred(anchored().anchor(corner).position(point(x, y)).snap_to_window_with_margin(px(4.0 + frame(cx))).child(label)).with_priority(3).into_any_element())
}

// MARK: On any control

struct Rest { rect: Bounds<Pixels>, at: Point<Pixels>, from: Instant }
#[derive(IntoElement)]
struct Says { words: SharedString, keys: SharedString, aside: bool }
/// `.says("Copiar", "⌘C")` on anything with an id: its name over its middle, never over its neighbours nor out of the window, and
/// under it when there is no room above. In every window, with nothing to put in it.
pub trait Named: ParentElement + Sized {
    fn says(self, words: impl Into<SharedString>, keys: impl Into<SharedString>) -> Self { self.child(Says { words: words.into(), keys: keys.into(), aside: false }) }
    /// At its left and level with it, for a whole row of a column at the right: over its middle it would hide the row above.
    fn says_aside(self, words: impl Into<SharedString>) -> Self { self.child(Says { words: words.into(), keys: "".into(), aside: true }) }
}
impl<E: ParentElement> Named for E {}

/// Where the label goes and by which corner. What is long, as an edge to drag or a whole row, says it by the pointer.
fn beside(rect: Bounds<Pixels>, at: Point<Pixels>, top: f32) -> (Point<Pixels>, Anchor) {
    let x = if rect.size.width > px(260.0) { at.x } else { rect.center().x };
    let (over, under) = if rect.size.height > px(90.0) { (at.y - px(8.0), at.y + px(18.0)) } else { (rect.top() - px(6.0), rect.bottom() + px(6.0)) };
    if over < px(top + 27.0) { (point(x, under), Anchor::TopCenter) } else { (point(x, over), Anchor::BottomCenter) }
}
impl RenderOnce for Says {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let rest = window.use_keyed_state("says", cx, |_, _| None::<Rest>);
        let quiet = self.words.is_empty();
        let label = rest.read(cx).as_ref().filter(|_| !quiet).and_then(|r| Some((r.rect, r.at, Instant::now().checked_duration_since(r.from)?))).map(|(rect, at, since)| {
            let t = if cx.reduce_motion() { 1.0 } else { ease_out((since.as_secs_f32() / 0.12).min(1.0)) };
            if t < 1.0 { window.request_animation_frame(); }
            let margin = 4.0 + frame(cx);
            let (spot, corner) = if self.aside { (point(rect.left() - px(18.0), rect.center().y), Anchor::RightCenter) } else { beside(rect, at, margin) };
            let l = Look::of(cx);
            deferred(anchored().anchor(corner).position(spot).snap_to_window_with_margin(px(margin)).child(face(&l, &self.words, &self.keys).opacity(t))).with_priority(3)
        });
        let watch = canvas(|b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal), move |b, hit, window, cx| {
            if quiet { return; }
            // What it names went from under a pointer that did not move.
            if rest.read(cx).is_some() && !hit.is_hovered(window) { let rest = rest.clone(); cx.defer(move |cx| hush(&rest, cx)); }
            let (moved, pressed, turned, left) = (rest.clone(), rest.clone(), rest.clone(), rest);
            let over = hit.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble { return; }
                if !over.is_hovered(window) || e.pressed_button.is_some() { return hush(&moved, cx); }
                if moved.read(cx).is_some() { return; }
                let wait = delay(cx.default_global::<Tips>().gone.map(|g| g.elapsed()));
                let from = Instant::now() + wait;
                moved.update(cx, |r, _| *r = Some(Rest { rect: b, at: e.position, from }));
                let me = moved.downgrade();
                cx.spawn(async move |cx| { cx.background_executor().timer(wait + Duration::from_millis(3)).await; let _ = me.update(cx, |r, cx| if r.as_ref().is_some_and(|r| r.from == from) { cx.notify() }); }).detach();
            });
            window.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| if phase == DispatchPhase::Capture { hush(&pressed, cx) });
            window.on_mouse_event(move |_: &ScrollEvent, phase, _, cx| if phase == DispatchPhase::Capture { hush(&turned, cx) });
            window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| if phase == DispatchPhase::Capture { hush(&left, cx) });
        });
        div().absolute().inset_0().child(watch.absolute().inset_0()).children(label)
    }
}
fn hush(rest: &Entity<Option<Rest>>, cx: &mut App) {
    if rest.read(cx).is_none() { return; }
    let seen = rest.update(cx, |r, cx| { cx.notify(); r.take() }).is_some_and(|r| r.from <= Instant::now());
    // Asked only when there is one: who touches this tells everyone who looks at it.
    if seen { cx.default_global::<Tips>().gone = Some(Instant::now()); }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_keys_of_each_system() { assert_eq!(super::hot("⇧⌘D"), if cfg!(target_os = "macos") { "⇧⌘D" } else { "Ctrl+Mayús+D" }); }
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{beside, delay, fit};
    use gpui::{Anchor, Bounds, point, px, size};
    #[test]
    fn a_label_goes_over_the_middle_of_its_control() {
        let button = |x: f32, y: f32| Bounds::new(point(px(x), px(y)), size(px(28.0), px(28.0)));
        assert_eq!(beside(button(100.0, 200.0), point(px(125.0), px(225.0)), 4.0), (point(px(114.0), px(194.0)), Anchor::BottomCenter));
        // At the top of the window there is no room over it.
        assert_eq!(beside(button(100.0, 10.0), point(px(101.0), px(11.0)), 4.0), (point(px(114.0), px(44.0)), Anchor::TopCenter));
        // The edge of a panel, as tall as the window, says it where the pointer is.
        let edge = Bounds::new(point(px(600.0), px(0.0)), size(px(11.0), px(700.0)));
        assert_eq!(beside(edge, point(px(603.0), px(350.0)), 4.0).0.y, px(342.0));
    }
    use std::time::Duration;
    #[test]
    fn waits_and_fits_as_in_swift() {
        assert_eq!(delay(None), Duration::from_millis(450));
        assert_eq!(delay(Some(Duration::from_millis(100))), Duration::from_millis(50));
        assert_eq!(fit("abcdefghij", 7), "ab…ghij");
        assert_eq!(fit("corto", 44), "corto");
    }
}
