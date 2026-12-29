//! The line at the top of the canvas: the tabs of the panel, which canvas this is, whose project it is of and how it is seen.
use crate::speech::tip::Named as _;
use super::{menus, view::paint, *};
use crate::{look::*, room::{Room, Side}, sides};
use bruh_core::board::Area;
use gpui_component::{Sizable, input::Input};

/// The narrowest each name gets: its margins and what is not words.
const BOARDS: f32 = 31.0;
const PLACES: f32 = 37.0;
/// What a name needs beside the folder to be read.
const NAMED: f32 = 56.0;
/// The switch of the two workshops, by their icons; with their words it takes this much more.
const SWITCH: f32 = 64.0;
const WORDS: f32 = 66.0;

/// A name with a menu: a capsule of ink under the pointer (`TitleStyle`). `give` is how readily it gives up width.
fn title(id: &'static str, name: &'static str, give: f32, least: f32, pad: f32, cx: &App, entries: impl Fn(&mut Window, &mut App) -> Vec<crate::typing::menu::Entry> + 'static, face: Div) -> impl IntoElement {
    let ink = Look::of(cx).ink;
    let face = face.h(px(28.0)).px(px(pad)).flex().items_center().gap(px(5.0)).min_w(px(least)).overflow_hidden();
    crate::typing::menu::trigger(id, true, entries, face).rounded_full().cursor_pointer().min_w(px(least)).flex_shrink(give)
        .hover(move |s| s.bg(ink.opacity(0.07))).active(move |s| s.bg(ink.opacity(0.13)))
        .says(name, "")
}

/// What fits in the line. Swift let it spill over both sides; here the folder goes first and then the way to present,
/// which keeps its key, so that the tabs and the name of the canvas are always whole enough to be used.
fn fits(tabs: f32, lone: bool, present: bool, wide: f32) -> (bool, bool) {
    let bare = 12.0 + if lone { 38.0 } else { 0.0 } + tabs + 8.0 + SWITCH + BOARDS + 45.0 + 8.0 + 38.0 + sides::geometry::CORNER + 10.0;
    let present = present && wide >= bare + 38.0;
    (wide >= bare + if present { 38.0 } else { 0.0 } + PLACES + 38.0, present)
}

pub fn draw(room: &mut Room, wide: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let p = paint(cx);
    let l = Look::of(cx);
    let s = room.parts.canvas.studio.as_ref().unwrap();
    let opened = s.open.as_ref().map(|o| o.piece.clone());
    let lone = room.parts.canvas.lone;
    // In the narrowest panel the arrow and the air give their place to the name: «…» with an arrow says nothing.
    let tight = wide < 390.0;
    // With nothing at its left, the line starts after the buttons of the window.
    let lead = (sides::LIGHTS - (f32::from(window.viewport_size().width) - wide)).max(12.0);
    let mut line = div().h(px(super::view::HEADER)).flex_none().flex().items_start().gap(px(if tight { 5.0 } else { 8.0 })).pt(px(sides::geometry::ROUND)).pl(px(lead)).pr(px(sides::geometry::CORNER + 10.0))
        .relative().window_control_area(WindowControlArea::Drag)
        .child(div().absolute().left_0().right_0().bottom_0().h(px(1.0)).bg(p.primary.opacity(0.08)));
    if let Some(id) = opened {
        line = line.child(sides::action("canvas-back", "chevron-left", t!("Volver al lienzo  esc"), false, cx).on_click(cx.listener(|room, _, _, cx| {
            if let Some(s) = &mut room.parts.canvas.studio { s.open = None; }
            room.parts.canvas.ui.open.close();
            cx.notify();
        })));
        if let Some(name) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(&id)).map(|p| p.name.clone()) {
            line = line.child(div().h(px(30.0)).flex().items_center().child(name_field(room, &id, &name, 13.0, window, cx))).child(div().flex_1());
        }
        return line.into_any_element();
    }
    if lone { line = line.child(div().h(px(30.0)).flex().items_center().child(sides::rail_button(room, cx))); }
    let (capsule, tabs) = room.tab_capsule(Side::Canvas, wide, cx);
    let s = room.parts.canvas.studio.as_ref().unwrap();
    let (board_title, place) = (s.board.title(), s.board.project.clone());
    let can_present = s.board.pieces.iter().any(|p| p.kind == bruh_core::board::Kind::Page && !p.html.is_empty());
    let me = cx.entity().downgrade();
    let again = me.clone();
    line = line.child(div().h(px(30.0)).flex_none().flex().items_center().child(capsule));
    // Words when they leave the name of the canvas room to be read.
    let spoken = fits(tabs, lone, can_present, wide + 12.0 - lead - NAMED - WORDS).0;
    line = line.child(div().h(px(30.0)).flex_none().flex().items_center().child(workshops(room, spoken, cx)));
    let folder = place.as_ref().map(|p| p.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(p).to_owned());
    let (placed, can_present) = fits(tabs, lone, can_present, wide + 12.0 - lead);
    // Two letters and three dots say nothing: with no room for its name, the folder alone, which says it under the pointer.
    let named = fits(tabs, lone, can_present, wide + 12.0 - lead - NAMED).0;
    let words = if folder.is_some() { t!("Es de este proyecto") } else { t!("Asociarlo a un proyecto") };
    let naming = room.parts.canvas.studio.as_ref().filter(|s| room.parts.canvas.ui.naming.as_deref() == Some(&s.board.id)).and(room.parts.canvas.ui.fields.as_ref()).map(|f| f.name.clone());
    // The name of the canvas keeps its width while the one of the folder can still give its own up.
    let names = div().h(px(30.0)).flex_1().min_w_0().flex().items_center().gap(px(8.0)).when(!tight, |d| d.pr(px(8.0)))
        .child(if let Some(field) = naming {
            div().h(px(28.0)).w(px(240.0)).min_w(px(BOARDS)).flex_shrink(1.0).px(px(if tight { 3.0 } else { 8.0 })).flex().items_center().rounded_full().bg(l.ink.opacity(0.07)).font_weight(FontWeight::SEMIBOLD)
                .on_key_down(cx.listener(|room, e: &KeyDownEvent, _, cx| if e.keystroke.key == "escape" { cx.stop_propagation(); room.parts.canvas.ui.naming = None; cx.notify(); }))
                .child(Input::new(&field).xsmall().appearance(false).bordered(false).px_0().text_size(px(13.0))).into_any_element()
        } else { title("canvas-boards", t!("Tus lienzos"), 1.0, BOARDS, if tight { 3.0 } else { 8.0 }, cx,
            move |_, cx| me.update(cx, |room, cx| menus::boards(room, cx)).unwrap_or_default(),
            div().child(div().min_w_0().truncate().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(board_title))
                .when(!tight, |d| d.child(glyph("chevron.down", 12.0, l.soft).bold(true).flex_none()))).into_any_element() })
        .when(placed, |d| d.child(title("canvas-places", words, 1000.0, PLACES, 8.0, cx,
            move |_, cx| again.update(cx, |room, cx| menus::places(room, cx)).unwrap_or_default(),
            div().text_size(px(12.0)).text_color(l.soft).child(glyph(if folder.is_some() { "folder" } else { "folder-dashed" }, 14.0, p.primary).flex_none())
                .when(named, |d| d.child(div().min_w_0().truncate().child(folder.unwrap_or_else(|| if bruh_lang::now() == bruh_lang::Lang::Es { "Libre".into() } else { t!("Sin proyecto").into() })))))));
    line = line.child(names);
    if can_present {
        line = line.child(sides::action("canvas-present", "sf:play", if cfg!(target_os = "macos") { t!("Presentar  ⌘P") } else { t!("Presentar  Ctrl+P") }, false, cx)
            .on_click(cx.listener(|room, _, _, cx| present(room, cx))));
    }
    line = line.child(sides::action("canvas-alone", if lone { "bubble.left" } else { "maximize-2" }, if lone { t!("Mostrar el chat") } else { t!("Sólo el lienzo") }, false, cx)
        .on_click(cx.listener(|room, _, _, cx| {
            // As in Swift, it only gets wider: what is looked at stays where it was.
            room.parts.canvas.lone = !room.parts.canvas.lone;
            cx.notify();
        })));
    line.into_any_element()
}
/// Designs or pictures and videos: the two workshops of the canvas, with the one in front lit.
fn workshops(room: &Room, spoken: bool, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let now = super::workshop(room);
    let mut row = div().h(px(28.0)).p(px(2.0)).flex().items_center().gap(px(2.0)).rounded_full().bg(l.ink.opacity(0.055));
    for (area, icon) in [(Area::Design, "app-window"), (Area::Media, "image")] {
        let on = now == area;
        let segment = div().id(SharedString::from(format!("canvas-area-{icon}"))).h(px(24.0)).min_w(px(28.0)).px(px(if spoken { 9.0 } else { 0.0 })).flex().items_center().justify_center().rounded_full().cursor_pointer()
            .text_size(px(12.0)).whitespace_nowrap().font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).text_color(l.ink.opacity(if on { 1.0 } else { 0.65 }))
            .map(|d| if on { d.bg(l.ink.opacity(0.11)) } else { d.hover(move |s| s.bg(l.ink.opacity(0.06))) })
            .active(|s| s.opacity(0.75)).aria_label(area.named())
            .map(|d| if spoken { d.child(area.named()) } else { d.child(glyph(icon, 14.0, l.ink.opacity(if on { 1.0 } else { 0.65 }))) })
            .on_click(cx.listener(move |room, _, _, cx| super::turn_to_workshop(room, area, cx)));
        row = row.child(if spoken { segment.into_any_element() } else { segment.says(area.named(), "").into_any_element() });
    }
    row
}
pub fn present(room: &mut Room, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    if let Some(first) = s.first_page() { s.enter(&first); }
    cx.notify();
}

/// A name that is changed where it is read (`NameField`): words until it is pressed, then the field.
pub fn name_field(room: &mut Room, id: &str, name: &str, size: f32, _: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let Some(field) = room.parts.canvas.ui.fields.as_ref().map(|f| f.name.clone()) else { return div().into_any_element() };
    if room.parts.canvas.ui.naming.as_deref() == Some(id) {
        return div().w(px(240.0)).text_size(px(size)).font_weight(FontWeight::SEMIBOLD).child(Input::new(&field).xsmall().appearance(false).bordered(false).text_size(px(size))).into_any_element();
    }
    let (id, name) = (id.to_owned(), name.to_owned());
    let words = name.clone();
    div().id("canvas-name").max_w(px(240.0)).min_w_0().truncate().cursor_text().text_size(px(size)).font_weight(FontWeight::SEMIBOLD).child(name)
        .says(t!("Cambiar el nombre"), "")
        .on_click(cx.listener(move |room, _, window, cx| {
            field.update(cx, |f, cx| { f.set_value(words.clone(), window, cx); f.focus(window, cx); });
            room.parts.canvas.ui.naming = Some(id.clone());
            cx.notify();
        })).into_any_element()
}
