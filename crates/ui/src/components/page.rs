//! What a page of options is made of: cards of rows, each with its name, what it does and its control at the right.
use crate::{controls::glyph, theme::Look};
use gpui::{prelude::*, *};

/// The setting the search has just led to, for the cards that are one whole, and the page that has to go down to it.
#[derive(Default)]
pub struct Lit(pub Option<&'static str>, pub Option<ScrollHandle>);
impl Global for Lit {}
/// Goes in what is lit: brings it into sight if it is out of it. Again in each frame, as what is over it may still be arriving.
fn seek(cx: &App) -> Option<impl IntoElement + use<>> {
    let scroll = cx.try_global::<Lit>()?.1.clone()?;
    Some(canvas(move |at, window, _| {
        let (page, was) = (scroll.bounds(), scroll.offset());
        if at.top() >= page.top() && at.bottom() <= page.bottom() { return; }
        let to = (was.y - (at.top() - page.top() - px(16.0))).clamp(-scroll.max_offset().y.max(px(0.0)), px(0.0));
        if (to - was.y).abs() > px(0.5) { scroll.set_offset(point(was.x, to)); window.on_next_frame(|window, _| window.refresh()); }
    }, |_, _, _, _| ()).absolute().inset_0())
}
/// A card with its name over it, a line between its rows and a note under it.
pub fn group(title: impl Into<SharedString>, extra: Option<AnyElement>, rows: Vec<AnyElement>, note: &str, cx: &App) -> Div {
    group_with(title, None, extra, rows, note, cx)
}
/// The same card with a brand or section icon beside its title.
pub fn group_icon(title: impl Into<SharedString>, icon: AnyElement, extra: Option<AnyElement>, rows: Vec<AnyElement>, note: &str, cx: &App) -> Div {
    group_with(title, Some(icon), extra, rows, note, cx)
}
fn group_with(title: impl Into<SharedString>, icon: Option<AnyElement>, extra: Option<AnyElement>, rows: Vec<AnyElement>, note: &str, cx: &App) -> Div {
    let l = Look::of(cx);
    let mut card = div().w_full().flex().flex_col().rounded(px(12.0)).bg(l.ink.opacity(0.035)).overflow_hidden();
    for (i, row) in rows.into_iter().enumerate() {
        if i > 0 { card = card.child(div().h(px(1.0)).mx(px(16.0)).bg(l.ink.opacity(0.06))); }
        card = card.child(row);
    }
    titled(title, icon, extra, card, note, cx)
}
/// A name over something that is not a card of rows, with the same note under it.
pub fn section(title: impl Into<SharedString>, extra: Option<AnyElement>, body: Div, note: &str, cx: &App) -> Div { titled(title, None, extra, body, note, cx) }
fn titled(title: impl Into<SharedString>, icon: Option<AnyElement>, extra: Option<AnyElement>, body: Div, note: &str, cx: &App) -> Div {
    let (l, title): (Look, SharedString) = (Look::of(cx), title.into());
    let found = cx.try_global::<Lit>().is_some_and(|lit| lit.0.is_some_and(|name| name == title.as_ref() || bruh_lang::tr(name) == title.as_ref()));
    div().relative().w_full().flex().flex_col().children(found.then(|| seek(cx)).flatten())
        .when(!title.is_empty() || icon.is_some() || extra.is_some(), |d| d.child(div().flex().items_center().gap(px(8.0)).px(px(16.0)).min_h(px(28.0)).pb(px(8.0)).children(icon).child(div().flex_1().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::MEDIUM).child(title)).children(extra)))
        .child(body.when(found, |d| d.rounded(px(12.0)).bg(blue(cx).opacity(0.18))))
        .when(!note.is_empty(), |d| d.child(div().px(px(16.0)).pt(px(8.0)).line_height(px(16.0)).text_size(px(12.0)).text_color(l.soft).child(kept_together(note))))
}
/// The last word never goes alone to a line of its own, as the text of the Mac does.
fn kept_together(words: &str) -> SharedString {
    match words.rsplit_once(' ') { Some((rest, last)) if rest.contains(' ') => format!("{rest}\u{a0}{last}").into(), _ => words.to_owned().into() }
}
/// A row of a card. `lit` when the search has just found it.
pub fn row(title: impl Into<SharedString>, note: impl Into<SharedString>, art: Option<AnyElement>, control: Option<AnyElement>, lit: bool, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    let (title, note): (SharedString, SharedString) = (title.into(), note.into());
    let note = kept_together(&note);
    // In a narrow window the controls go under the words before they squeeze them into a column of a word or two.
    let explained = control.is_some() && !note.is_empty();
    div().relative().children(lit.then(|| seek(cx)).flatten()).w_full().min_h(px(48.0)).flex().flex_wrap().items_center().gap(px(8.0)).px(px(16.0)).py(px(10.0)).when(lit, |d| d.rounded(px(12.0)).bg(blue(cx).opacity(0.18)))
        .children(art)
        .child(div().flex_1().min_w(px(if explained { 184.0 } else { 80.0 })).when(control.is_some(), |d| d.mr(px(12.0))).flex().flex_col().gap(px(2.0)).child(div().text_size(px(13.0)).line_height(px(16.0)).child(title)).when(!note.is_empty(), |d| d.child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(note))))
        .children(control).into_any_element()
}
/// Cards in lines of `across`, those of a line as tall as the tallest.
pub fn cards(across: usize, all: Vec<AnyElement>) -> Div {
    let mut out = div().w_full().flex().flex_col().gap(px(12.0));
    let mut all = all.into_iter().peekable();
    while all.peek().is_some() {
        let mut line = div().w_full().flex().gap(px(12.0));
        for _ in 0..across.max(1) { line = line.child(div().flex_1().min_w_0().flex().children(all.next())); }
        out = out.child(line);
    }
    out
}
/// One of a few answers that exclude each other, when what each one means matters more than its name.
pub fn choice(id: impl Into<ElementId>, symbol: &str, title: &'static str, note: impl Into<SharedString>, on: bool, ink: Hsla, cx: &App) -> Stateful<Div> {
    let l = Look::of(cx);
    div().id(id).focusable().tab_stop(true).aria_label(title).aria_selected(on).w_full().p(px(16.0)).flex().flex_col().gap(px(12.0)).rounded(px(12.0))
        .bg(ink.opacity(if on { 0.10 } else { 0.035 })).focus_visible(move |s| s.bg(l.ink.opacity(0.18)))
        .when(!on, |d| d.cursor_pointer().hover(move |s| s.bg(ink.opacity(0.07))).active(move |s| s.bg(ink.opacity(0.12))))
        .child(div().h(px(20.0)).flex().items_center().justify_between().child(glyph(symbol, 20.0, ink)).when(on, |d| d.child(glyph("check", 16.0, ink))))
        .child(div().flex().flex_col().gap(px(4.0))
            .child(div().text_size(px(13.0)).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).text_color(ink).child(title))
            .child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(note.into())))
}
/// The blue of the system, by night and by day.
pub fn blue(cx: &App) -> Hsla { rgb(if Look::of(cx).paper.l < 0.5 { 0x0A84FF } else { 0x007AFF }).into() }
/// The keys of a shortcut, each on its cap.
pub fn keys(keys: &str, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    // «No tiene» is not a key, in any language.
    if keys.starts_with("No ") || keys == bruh_lang::tr("No tiene") { return div().text_size(px(12.0)).text_color(l.soft).child(keys.to_owned()).into_any_element(); }
    div().flex().gap(px(3.0)).children(keys.split(' ').map(|k| div().min_w(px(22.0)).h(px(22.0)).px(px(6.0)).flex().items_center().justify_center().rounded(px(6.0)).bg(l.ink.opacity(0.07)).border_1().border_color(l.ink.opacity(0.10)).text_size(px(11.5)).font_weight(FontWeight::MEDIUM).child(k.to_owned())).collect::<Vec<_>>()).into_any_element()
}
/// Something that is already in order.
pub fn done(words: &'static str, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    div().flex().items_center().gap(px(5.0)).text_color(l.soft).child(glyph("check", 14.0, l.soft)).child(div().text_size(px(12.5)).child(words)).into_any_element()
}
