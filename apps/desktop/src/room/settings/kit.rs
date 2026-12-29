//! What the pages are made of, as `SettingsKit.swift`: cards of rows, each with its name, what it does and its control at the right.
use super::super::*;
use crate::feel::{Moving, Tap, ease_out, tap};
use gpui_component::{input::{Input, InputState}, Sizable};
use crate::typing::menu::{self, Entry};

/// The setting the search has just led to, for the cards that are one whole.
#[derive(Default)]
pub struct Lit(pub Option<&'static str>);
impl Global for Lit {}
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
    div().w_full().flex().flex_col()
        .when(!title.is_empty() || icon.is_some() || extra.is_some(), |d| d.child(div().flex().items_center().gap(px(8.0)).px(px(16.0)).min_h(px(28.0)).pb(px(8.0)).children(icon).child(div().flex_1().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::MEDIUM).child(title)).children(extra)))
        .child(body.when(found, |d| d.rounded(px(12.0)).bg(accent(cx).opacity(0.18))))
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
    div().w_full().min_h(px(48.0)).flex().flex_wrap().items_center().gap(px(8.0)).px(px(16.0)).py(px(10.0)).when(lit, |d| d.rounded(px(12.0)).bg(accent(cx).opacity(0.18)))
        .children(art)
        .child(div().flex_1().min_w(px(if explained { 184.0 } else { 80.0 })).when(control.is_some(), |d| d.mr(px(12.0))).flex().flex_col().gap(px(2.0)).child(div().text_size(px(13.0)).line_height(px(16.0)).child(title)).when(!note.is_empty(), |d| d.child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(note))))
        .children(control).into_any_element()
}
/// How wide the column of a page is, `most` at its widest: what is laid out in cards has to know it before it is drawn.
pub fn column(window: &Window, most: f32) -> f32 { (f32::from(window.viewport_size().width) - crate::sides::geometry::BAR - 48.0).clamp(200.0, most) }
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
/// A list with nothing in it yet: what will come, said once and in the middle, so that it is not taken for one more setting.
pub fn empty(symbol: &str, title: &'static str, note: &'static str, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    div().w_full().px(px(24.0)).py(px(28.0)).flex().flex_col().items_center().gap(px(4.0)).child(glyph(symbol, 20.0, l.soft))
        .child(div().pt(px(8.0)).text_size(px(13.0)).line_height(px(16.0)).child(title))
        .when(!note.is_empty(), |d| d.child(div().max_w(px(360.0)).text_center().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(note))).into_any_element()
}
/// Takes one thing out of a list. Nothing around it until the pointer comes: a column of filled buttons weighs more than the list.
pub fn remove(id: impl Into<ElementId>, symbol: &'static str, cx: &App) -> Tap {
    let l = Look::of(cx);
    tap(id, move |p, _, _| div().size_full().flex().items_center().justify_center().rounded(px(8.0)).bg(l.ink.opacity(if p.held { 0.14 } else { 0.08 * p.light }))
        .child(glyph(symbol, 16.0 * p.scale, crate::feel::tint(l.soft, l.ink, p.light)))).size(px(28.0)).mr(px(-6.0)).flex_none()
}

/// The blue of the system.
pub fn accent(cx: &App) -> Hsla { rgb(if Look::of(cx).paper.l < 0.5 { 0x0A84FF } else { 0x007AFF }).into() }

/// Where the knob of each switch is.
#[derive(Default)]
struct Knobs(std::collections::HashMap<SharedString, Moving>);
impl Global for Knobs {}
/// The switch of the Mac, with the sound of one. The knob slides only when it changes.
pub fn switch(id: impl Into<SharedString>, on: bool, window: &mut Window, cx: &mut Context<Room>, set: impl Fn(&mut Room, bool, &mut Window, &mut Context<Room>) + 'static) -> AnyElement {
    let id: SharedString = id.into();
    let l = Look::of(cx);
    let still = cx.reduce_motion();
    let active = window.is_window_active();
    let knob = {
        let goal = if on { 1.0 } else { 0.0 };
        let m = cx.default_global::<Knobs>().0.entry(id.clone()).or_insert_with(|| Moving::new(goal));
        if still { m.jump(goal) } else { m.ease(goal, 0.16, ease_out) }
        if m.moving() { window.request_animation_frame(); }
        m.value()
    };
    let track = if on && active { accent(cx) } else { l.ink.opacity(0.14 + 0.05 * knob) };
    div().id(id).w(px(44.0)).h(px(20.0)).flex_none().relative().rounded_full().bg(track).cursor_pointer()
        .child(div().absolute().top(px(2.0)).left(px(2.0 + 16.0 * knob)).w(px(24.0)).h(px(16.0)).rounded_full().bg(white()).shadow(vec![BoxShadow { color: black().opacity(0.16), offset: point(px(0.0), px(1.0)), blur_radius: px(3.0), spread_radius: px(0.0), inset: false }]))
        .on_click(cx.listener(move |room, _, window, cx| { crate::typing::touch::click(); room.body.chimes.play(if on { Chime::Off } else { Chime::On }); set(room, !on, window, cx); cx.notify(); }))
        .into_any_element()
}
/// The grey buttons at the right of the rows.
pub fn button(id: impl Into<ElementId>, words: impl Into<SharedString>, red: bool, cx: &App) -> Tap {
    let (l, words): (Look, SharedString) = (Look::of(cx), words.into());
    tap(id, move |p, _, _| div().size_full().flex().items_center().justify_center().rounded(px(7.0)).bg(l.ink.opacity(0.08 + 0.04 * p.light + if p.held { 0.05 } else { 0.0 }))
        .text_size(px(12.5 * p.scale)).font_weight(FontWeight::MEDIUM).text_color(if red { l.bad } else { l.ink }).child(words.clone()).px(px(11.0)))
        .h(px(28.0)).min_w(px(28.0)).flex_none()
}
/// The one that ends a form, in the ink of the text.
pub fn strong(id: impl Into<ElementId>, words: impl Into<SharedString>, cx: &App) -> Tap {
    let (l, words): (Look, SharedString) = (Look::of(cx), words.into());
    tap(id, move |p, _, _| div().size_full().flex().items_center().justify_center().rounded(px(7.0)).bg(l.ink.opacity(if p.held { 0.75 } else { 0.92 + 0.08 * p.light }))
        .text_size(px(12.5 * p.scale)).font_weight(FontWeight::SEMIBOLD).text_color(l.paper).child(words.clone()).px(px(13.0)))
        .h(px(28.0)).min_w(px(28.0)).flex_none()
}
/// The chosen one, with its menu. Nothing around it until the pointer comes.
pub fn menu(id: &'static str, key: &'static str, options: Vec<(SharedString, SharedString)>, now: SharedString, cx: &mut Context<Room>, set: fn(&mut Room, &'static str, &str, &mut Context<Room>)) -> AnyElement {
    let l = Look::of(cx);
    let me = cx.entity().downgrade();
    let words = options.iter().find(|o| o.0 == now).map(|o| o.1.clone()).unwrap_or_default();
    let entries = move |_: &mut Window, _: &mut App| options.iter().map(|(value, title)| {
        let (me, chosen) = (me.clone(), value.clone());
        Entry::row(title.clone(), move |_, cx| { let _ = me.update(cx, |room, cx| { set(room, key, &chosen, cx); cx.notify(); }); }).on(*value == now)
    }).collect();
    menu::trigger(id, true, entries, chosen(id, words, l)).mr(px(-8.0)).into_any_element()
}
/// What a menu shows closed: the chosen one, and nothing around it until the pointer comes.
pub fn chosen(id: &'static str, words: SharedString, l: Look) -> Tap {
    tap(SharedString::from(format!("{id}-face")), move |p, _, _| div().h_full().px(px(8.0)).flex().items_center().gap(px(6.0)).rounded(px(7.0)).bg(l.ink.opacity(if p.held { 0.12 } else { 0.07 * p.light }))
        .when(id == "project", |d| d.child(crate::symbols::icon("folder").size(px(18.0)).text_color(l.ink)))
        .child(div().text_size(px(13.0)).whitespace_nowrap().child(words.clone())).child(crate::symbols::icon("chevron-down").size(px(12.0)).text_color(l.soft))).h(px(28.0)).flex_none()
}
/// The navigation and search results share one icon column.
pub fn tile(symbol: &str, cx: &App) -> Div {
    div().size(px(20.0)).flex_none().flex().items_center().justify_center().child(glyph(symbol, 16.0, Look::of(cx).ink))
}
/// The picture of the user, or Bruh's emblem if their account has none.
pub fn owner(size: f32, cx: &App) -> Div {
    if let Some(picture) = crate::owner::picture(size, cx) { return picture; }
    static KEPT: std::sync::OnceLock<std::sync::Arc<Image>> = std::sync::OnceLock::new();
    let emblem = KEPT.get_or_init(|| std::sync::Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!("../../../assets/Emblem.png").to_vec()))).clone();
    div().size(px(size)).flex_none().child(img(emblem).size(px(size)))
}
/// The keys of a shortcut, each on its cap.
pub fn caps(keys: &str, cx: &App) -> AnyElement {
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

impl Room {
    /// A switch that only keeps what it says, until its engine reads it.
    pub(super) fn kept(&mut self, key: &'static str, usual: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        switch(key, self.body.prefs.on(key, usual), window, cx, move |room, on, _, _| { room.body.prefs.set(key, on); if key == "verbose" { room.remeasure(); room.remote.whole(on); } if key == "flow" { room.desk.connections.flow(on); } })
    }
}
/// A field on a row, with the look of the buttons.
pub fn field(state: &Entity<InputState>, width: f32, cx: &App) -> Div {
    let l = Look::of(cx);
    div().w(px(width)).h(px(28.0)).px(px(8.0)).flex().items_center().rounded(px(7.0)).bg(l.ink.opacity(0.05)).border_1().border_color(l.ink.opacity(0.12))
        .child(Input::new(state).appearance(false).bordered(false).xsmall().px_0().h(px(22.0)).text_size(px(12.5)).when(width < 100.0, |i| i.text_right()))
}
