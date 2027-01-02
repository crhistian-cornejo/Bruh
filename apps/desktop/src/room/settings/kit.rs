//! What the pages are made of, as `SettingsKit.swift`: cards of rows, each with its name, what it does and its control at the right.
use super::super::*;
pub use bruh_ui::components::{Lit, blue as accent, cards, choice, done, group, group_icon, keys as caps, row, section};
use bruh_ui::components::{Tone, chosen as closed};
use crate::feel::{Tap, tap};
use gpui_component::input::InputState;
use crate::typing::menu::{self, Entry};

/// How wide the column of a page is, `most` at its widest: what is laid out in cards has to know it before it is drawn.
pub fn column(window: &Window, most: f32) -> f32 { (f32::from(window.viewport_size().width) - crate::sides::geometry::BAR - 48.0).clamp(200.0, most) }
/// A list with nothing in it yet: what will come, said once and in the middle, so that it is not taken for one more setting.
pub fn empty(symbol: &'static str, title: &'static str, note: &'static str, _: &App) -> AnyElement { EmptyState::new(symbol, title).note(note).art(crate::scenery::cloth::Sign::small(symbol)).into_any_element() }
/// Takes one thing out of a list. Nothing around it until the pointer comes: a column of filled buttons weighs more than the list.
pub fn remove(id: impl Into<ElementId>, symbol: &'static str, cx: &App) -> Tap {
    let l = Look::of(cx);
    tap(id, move |p, _, _| div().size_full().flex().items_center().justify_center().rounded(crate::look::corner::ROW).bg(l.ink.opacity(if p.held { 0.14 } else { 0.08 * p.light }))
        .child(glyph(symbol, 16.0 * p.scale, crate::feel::tint(l.soft, l.ink, p.light)))).size(px(28.0)).mr(px(-6.0)).flex_none()
}

/// The switch of the Mac, with the sound of one.
pub fn switch(id: impl Into<SharedString>, on: bool, _: &mut Window, cx: &mut Context<Room>, set: impl Fn(&mut Room, bool, &mut Window, &mut Context<Room>) + 'static) -> AnyElement {
    Switch::new(id.into(), on).colour(accent(cx))
        .on_change(cx.listener(move |room, on: &bool, window, cx| { crate::typing::touch::click(); room.body.chimes.play(if *on { Chime::On } else { Chime::Off }); set(room, *on, window, cx); cx.notify(); }))
        .into_any_element()
}
/// The grey buttons at the right of the rows.
pub fn button(id: impl Into<ElementId>, words: impl Into<SharedString>, red: bool, cx: &App) -> Button {
    let button = Button::new(id, words).frame(Frame::ROW).tone(Tone::Grey);
    if red { button.ink(Look::of(cx).bad) } else { button }
}
/// The one that ends a form, in the ink of the text.
pub fn strong(id: impl Into<ElementId>, words: impl Into<SharedString>, _: &App) -> Button { Button::new(id, words).frame(Frame::DONE).tone(Tone::Ink) }
/// The chosen one, with its menu. Nothing around it until the pointer comes.
pub fn menu(id: &'static str, key: &'static str, options: Vec<(SharedString, SharedString)>, now: SharedString, cx: &mut Context<Room>, set: fn(&mut Room, &'static str, &str, &mut Context<Room>)) -> AnyElement {
    let me = cx.entity().downgrade();
    let words = options.iter().find(|o| o.0 == now).map(|o| o.1.clone()).unwrap_or_default();
    let entries = move |_: &mut Window, _: &mut App| options.iter().map(|(value, title)| {
        let (me, chosen) = (me.clone(), value.clone());
        Entry::row(title.clone(), move |_, cx| { let _ = me.update(cx, |room, cx| { set(room, key, &chosen, cx); cx.notify(); }); }).on(*value == now)
    }).collect();
    menu::trigger(id, true, entries, closed(SharedString::from(format!("{id}-face")), words, (id == "project").then_some("folder"), cx)).mr(px(-8.0)).into_any_element()
}
/// The same for the menus that are not of one setting.
pub fn chosen(id: &'static str, words: SharedString, cx: &App) -> Tap { closed(SharedString::from(format!("{id}-face")), words, None, cx) }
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
impl Room {
    /// A switch that only keeps what it says, until its engine reads it.
    pub(super) fn kept(&mut self, key: &'static str, usual: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        switch(key, self.body.prefs.on(key, usual), window, cx, move |room, on, _, _| { room.body.prefs.set(key, on); if key == "verbose" { room.remeasure(); room.remote.whole(on); } if key == crate::speech::IN_ONE { room.remeasure(); } if key == "flow" { room.desk.connections.flow(on); } })
    }
}
/// A field on a row, with the look of the buttons.
pub fn field(state: &Entity<InputState>, width: f32, cx: &App) -> TextField { TextField::new(state, cx).framed(cx).w(px(width)).align(if width < 100.0 { TextAlign::Right } else { TextAlign::Left }) }
