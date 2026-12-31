//! The measures and the pieces of the pull requests. Every line of the page is one of these heights and starts at one of these
//! edges, so that the list and what is read beside it are ruled by the same lines.
use super::*;
use bruh_ui::components::Tone;

/// The line of the names and the line of the tools: the same in both columns, so the rule under them is one.
pub const HEAD: f32 = 44.0;
pub const TOOLS: f32 = 44.0;
/// The edge of the bars and the buttons, and what the words inside them add to it.
pub const PAD: f32 = 14.0;
pub const INSET: f32 = 12.0;
/// The bar of a group, a row of the table and a row of two lines.
pub const GROUP: f32 = 30.0;
pub const ROW: f32 = 36.0;
pub const PAIR: f32 = 50.0;
/// The columns of the table that do not give way: which one it is, what it changes and when. Numbers end at the same edge.
pub const NAME: f32 = 124.0;
pub const SIGNED: f32 = 46.0;
pub const WHEN: f32 = 50.0;
/// The drawing at the start of a line, whatever the line is.
pub const ICON: f32 = 15.0;

/// Numbers one under the other.
pub fn figures(d: Div) -> Div { d.font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)]))) }
pub fn rule(l: &Look) -> Hsla { l.ink.opacity(0.08) }
/// The bar that names a group, which folds it.
pub fn group(id: SharedString, title: SharedString, count: usize, shut: bool, cx: &App) -> Stateful<Div> {
    let l = Look::of(cx);
    let ring = crate::scenery::accent(cx);
    press(div().id(id.clone())).focusable().tab_stop(true).aria_label(title.clone()).aria_expanded(!shut)
        .w_full().h(px(GROUP)).flex_none().flex().items_center().gap(px(7.0)).px(px(INSET - 1.5)).rounded(EDGE).border(px(1.5)).border_color(l.ink.opacity(0.0)).bg(l.ink.opacity(0.05)).focus_visible(move |s| s.border_color(ring))
        .text_size(text::BODY).font_weight(FontWeight::MEDIUM).child(title).child(figures(div()).font_weight(FontWeight::NORMAL).text_color(l.soft).child(count.to_string()))
        .child(Chevron::new(SharedString::from(format!("chevron {id}")), !shut).size(8.0).ink(l.soft))
}
/// A row of any of the lists: what is under the pointer, what is chosen and what has the keyboard are told the same way in all.
pub fn line(id: SharedString, words: SharedString, on: bool, cx: &App) -> Stateful<Div> {
    let l = Look::of(cx);
    let (over, ring) = (l.ink.opacity(if on { 0.09 } else { 0.045 }), crate::scenery::accent(cx));
    div().id(id).focusable().tab_stop(true).aria_label(words).aria_selected(on).w_full().flex_none().cursor_pointer().flex().px(px(INSET - 1.5)).rounded(EDGE).border(px(1.5)).border_color(l.ink.opacity(0.0))
        .when(on, |d| d.bg(l.ink.opacity(0.08))).hover(move |s| s.bg(over)).focus_visible(move |s| s.border_color(ring))
}
/// A button that is only its drawing, in the frame of the others.
pub fn tool(id: &'static str, icon: &'static str, words: &'static str, on: bool, cx: &mut Context<Room>, run: impl Fn(&mut Room, Point<Pixels>, &mut Window, &mut Context<Room>) + 'static) -> Div {
    let l = Look::of(cx);
    div().relative().flex_none().child(tip(SharedString::from(format!("tip {id}")), words).edge(Edge::Trailing).below().child(button(id, icon, "", false, cx).aria_label(words).on_click(cx.listener(move |room, e: &ClickEvent, window, cx| run(room, e.position(), window, cx)))))
        .when(on, |d| d.child(div().absolute().top(px(-2.0)).right(px(-2.0)).size(px(7.0)).rounded_full().bg(l.ink).border(px(1.5)).border_color(l.paper)))
}

/// The frame of a button and of what is chosen: square enough to stand in a line with the others, with a hair around it.
pub const BUTTON: f32 = 28.0;
pub const EDGE: Pixels = px(8.0);
pub use bruh_ui::components::raised as ground;
/// How much a button takes, to know whether its words fit.
pub fn takes(words: &str, icon: bool) -> f32 { words.chars().count() as f32 * 7.2 + 22.0 + if icon { 19.0 } else { 0.0 } }
/// A button with its icon, its words or both. `strong` is the one that is expected.
pub fn button(id: impl Into<ElementId>, icon: &'static str, words: impl Into<SharedString>, strong: bool, cx: &App) -> Button {
    Button::new(id, words).icon(icon).frame(Frame::TOOL).tone(if strong { Tone::Main } else { Tone::Outline }).reached(cx)
}
/// One of a few that exclude each other. `framed` for the pages of something; without it, for what is filtered in them.
pub fn choices(all: Vec<(SharedString, SharedString, bool)>, framed: bool, cx: &mut Context<Room>, run: impl Fn(&mut Room, usize, &mut Context<Room>) + 'static) -> Choices {
    Choices::new(all).framed(framed).on_change(cx.listener(move |room, i: &usize, _, cx| run(room, *i, cx)))
}
/// Who someone is: the picture they have in GitHub and, until it comes or without one, their letter.
pub fn face(name: &str, picture: &str, size: f32, cx: &mut App) -> Avatar { Avatar::new(name.to_owned(), size).picture(crate::social::picture(picture, true, cx)) }
/// How it goes, in the drawing and the colour it has everywhere.
pub fn sign(p: &core::Pull, l: &Look) -> (&'static str, Hsla) { sign_of(p.state, p.draft, l) }
pub fn sign_of(state: core::State, draft: bool, l: &Look) -> (&'static str, Hsla) {
    match state { core::State::Merged => ("git-merge", l.hue), core::State::Closed => ("git-pull-request", l.bad), core::State::Open if draft => ("git-pull-request", l.soft), core::State::Open => ("git-pull-request", l.good) }
}
/// What there is when there is nothing to show: why, and what can be done.
pub fn blank(icon: &'static str, title: impl Into<SharedString>, note: impl Into<SharedString>, action: Option<AnyElement>, _: &App) -> AnyElement {
    EmptyState::new(icon, title).note(note).art(crate::scenery::cloth::Sign::page(icon)).action(action).page().into_any_element()
}
/// The same for what went wrong, without the silk: a problem is not dressed up.
pub fn amiss(icon: &'static str, title: impl Into<SharedString>, note: impl Into<SharedString>, action: Option<AnyElement>, _: &App) -> AnyElement {
    EmptyState::new(icon, title).note(note).action(action).page().into_any_element()
}
