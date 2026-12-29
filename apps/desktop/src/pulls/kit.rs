//! The measures and the pieces of the pull requests. Every line of the page is one of these heights and starts at one of these
//! edges, so that the list and what is read beside it are ruled by the same lines.
use super::*;
use crate::room::Chevron;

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
        .child(Chevron { key: SharedString::from(format!("chevron {id}")), open: !shut, color: l.soft })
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
pub fn ground(l: &Look) -> Hsla { if l.paper.l < 0.5 { l.lift } else { l.float } }
/// How much a button takes, to know whether its words fit.
pub fn takes(words: &str, icon: bool) -> f32 { words.chars().count() as f32 * 7.2 + 22.0 + if icon { 19.0 } else { 0.0 } }
/// A button with its icon, its words or both. `strong` is the one that is expected.
pub fn button(id: impl Into<ElementId>, icon: &'static str, words: impl Into<SharedString>, strong: bool, cx: &App) -> crate::feel::Tap {
    let (l, words): (Look, SharedString) = (Look::of(cx), words.into());
    let said = words.clone();
    let (fill, on_fill) = crate::scenery::main_colours(cx);
    let ring = l.ink.opacity(0.18);
    tap(id, move |p, _, _| {
        let ink = if strong { on_fill } else { l.ink };
        div().h(px(BUTTON * p.scale)).map(|d| if words.is_empty() { d.w(px(BUTTON * p.scale)).justify_center() } else { d.px(px(10.0 * p.scale)) }).flex().items_center().gap(px(6.0)).rounded(EDGE)
            .text_size(px(12.5 * p.scale)).font_weight(FontWeight::MEDIUM).whitespace_nowrap().text_color(ink).border_1()
            .map(|d| if strong { d.bg(fill.opacity(1.0 - 0.1 * p.light)).border_color(fill.opacity(0.0)) } else { d.bg(ground(&l)).border_color(l.ink.opacity(0.11 + 0.08 * p.light)) })
            .when(!icon.is_empty(), |d| d.child(glyph(icon, 14.0 * p.scale, ink))).when(!words.is_empty(), |d| d.child(words.clone()))
    }).h(px(BUTTON)).rounded(EDGE).focusable().tab_stop(true).focus_visible(move |s| s.bg(ring)).aria_label(said)
}
/// One of a few that exclude each other. `framed` for the pages of something; without it, for what is filtered in them.
pub fn choices(all: Vec<(SharedString, SharedString, bool)>, framed: bool, cx: &mut Context<Room>, run: impl Fn(&mut Room, usize, &mut Context<Room>) + Clone + 'static) -> Div {
    let l = Look::of(cx);
    let night = l.paper.l < 0.5;
    div().flex().flex_none().items_center().gap(px(if framed { 6.0 } else { 2.0 }))
        .children(all.into_iter().enumerate().map(|(i, (id, words, on))| {
            let run = run.clone();
            let (ring, over) = (l.ink.opacity(0.18), l.ink.opacity(0.05));
            press(div().id(ElementId::Name(id))).focusable().tab_stop(true).aria_label(words.clone()).aria_selected(on)
                .h(px(if framed { BUTTON } else { 24.0 })).px(px(if framed { 11.0 } else { 8.0 })).flex().items_center().rounded(if framed { EDGE } else { corner::SMALL }).text_size(px(if framed { 12.5 } else { 12.0 })).whitespace_nowrap().font_weight(FontWeight::MEDIUM)
                .when(framed, |d| d.border_1().border_color(l.ink.opacity(0.11)))
                .map(|d| match (on, framed) {
                    (true, _) => d.bg(l.ink.opacity(if night { 0.17 } else { 0.08 })).text_color(l.ink),
                    // By night a button is a lighter patch: what is not chosen stays as its edge alone.
                    (false, true) => d.when(!night, |d| d.bg(ground(&l))).text_color(l.ink.opacity(if night { 0.7 } else { 0.85 })).hover(move |s| s.border_color(l.ink.opacity(0.2))),
                    (false, false) => d.text_color(l.soft).hover(move |s| s.bg(over)),
                })
                .focus_visible(move |s| s.bg(ring)).child(words)
                .on_click(cx.listener(move |room, _, _, cx| run(room, i, cx)))
        }))
}
/// Who someone is: the picture they have in GitHub. Until it comes, or without one, the first letter of their name on a colour that is
/// always theirs.
pub fn face(name: &str, picture: &str, size: f32, cx: &mut App) -> Div {
    if let Some(art) = crate::social::picture(picture, true, cx) {
        return div().size(px(size)).flex_none().child(img(art).size_full().rounded_full().object_fit(ObjectFit::Cover));
    }
    let night = Look::of(cx).paper.l < 0.5;
    let hue = name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) % 360;
    let (ground, ink) = if night { (hsla(hue as f32 / 360.0, 0.38, 0.30, 1.0), hsla(hue as f32 / 360.0, 0.75, 0.86, 1.0)) } else { (hsla(hue as f32 / 360.0, 0.60, 0.87, 1.0), hsla(hue as f32 / 360.0, 0.70, 0.25, 1.0)) };
    div().size(px(size)).flex_none().flex().items_center().justify_center().rounded_full().bg(ground).text_color(ink).text_size(px(size * 0.52)).line_height(px(size)).font_weight(FontWeight::SEMIBOLD)
        .child(name.chars().next().unwrap_or('?').to_uppercase().to_string())
}
/// How it goes, in the drawing and the colour it has everywhere.
pub fn sign(p: &core::Pull, l: &Look) -> (&'static str, Hsla) { sign_of(p.state, p.draft, l) }
pub fn sign_of(state: core::State, draft: bool, l: &Look) -> (&'static str, Hsla) {
    match state { core::State::Merged => ("git-merge", l.hue), core::State::Closed => ("git-pull-request", l.bad), core::State::Open if draft => ("git-pull-request", l.soft), core::State::Open => ("git-pull-request", l.good) }
}
/// What there is when there is nothing to show: why, and what can be done.
pub fn blank(icon: &'static str, title: impl Into<SharedString>, note: impl Into<SharedString>, action: Option<AnyElement>, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    let note: SharedString = note.into();
    div().size_full().flex().flex_col().items_center().justify_center().gap(px(8.0)).px(px(24.0)).text_center()
        .child(glyph(icon, 26.0, l.soft)).child(div().text_size(text::BODY).font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .when(!note.is_empty(), |d| d.child(div().max_w(px(320.0)).text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft).child(note)))
        .children(action.map(|a| div().pt(px(4.0)).child(a)))
        .into_any_element()
}
