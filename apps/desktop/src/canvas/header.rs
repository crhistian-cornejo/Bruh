//! What floats at the top of the canvas: there is no header, only a few buttons over the surface, and the way back of an opened piece.
use super::{marks, view::{Panel, floating, hover, paint}, *};
use crate::{look::*, room::Room, sides, speech::{Edge, tip::Named as _}};

/// The empty line at the very top, which moves the window.
const STRIP: f32 = 12.0;
/// The buttons of the corners are as high as the round ones of the window.
const TALL: f32 = 26.0;

/// The line of a piece opened at its size: back, and its name.
pub fn opened(room: &mut Room, id: &str, wide: f32, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let p = paint(cx);
    let name = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(id)).map(|p| p.name.clone());
    div().h(px(super::view::HEADER)).flex_none().flex().items_start().gap(px(8.0)).pt(px(sides::geometry::ROUND)).pl(px(lead(wide, window))).pr(px(sides::geometry::CORNER + 10.0))
        .relative().window_control_area(WindowControlArea::Drag)
        .child(div().absolute().left_0().right_0().bottom_0().h(px(1.0)).bg(p.primary.opacity(0.08)))
        .child(sides::action("canvas-back", "chevron-left", t!("Volver al lienzo  esc"), false, cx).on_click(cx.listener(|room, _, _, cx| {
            if let Some(s) = &mut room.parts.canvas.studio { s.open = None; }
            room.parts.canvas.ui.open.close();
            cx.notify();
        })))
        .children(name.map(|name| div().h(px(30.0)).flex().items_center().child(name_field(room, id, &name, 13.0, window, cx))))
}
/// With nothing at its left, the line starts after the buttons of the window.
fn lead(wide: f32, window: &Window) -> f32 { (if cfg!(target_os = "macos") { sides::LIGHTS } else { 0.0 } - (f32::from(window.viewport_size().width) - wide)).max(12.0) }

/// The buttons of the two corners, over everything that is under them.
pub fn corners(room: &mut Room, wide: f32, layers: bool, window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let p = paint(cx);
    let lone = lone(room);
    let small = |id: &'static str, icon: &'static str, name: &'static str, keys: &'static str, edge: Edge, cx: &App| hover(id, name, keys, edge, cx, move |s| div().size(px(TALL * s)).flex().items_center().justify_center().child(glyph(icon, 15.0 * s, p.primary))).below();
    let group = |cx: &App| floating(15.0, cx).h(px(30.0)).px(px(1.0)).flex().items_center().gap(px(1.0)).occlude();
    let strip = div().id("canvas-strip").absolute().top_0().left_0().right_0().h(px(STRIP)).window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, |e, window, _| if e.click_count == 2 { window.titlebar_double_click() } else { window.start_window_move() });
    let mut left = div().absolute().top(px(sides::geometry::ROUND)).left(px(lead(wide, window))).flex().items_center().gap(px(6.0));
    if !layers { left = left.child(group(cx).child(small("canvas-layers-open", "layers", t!("Mostrar capas"), "", Edge::Leading, cx).click(cx.listener(|room, _, _, cx| super::view::toggle(room, Panel::Layers, cx))).done())); }
    let can_present = room.parts.canvas.studio.as_ref().is_some_and(|s| s.board.pieces.iter().any(|p| p.kind == board::Kind::Page && !p.html.is_empty()));
    let versions = marks::button(room, wide < 360.0, cx);
    let others = if lone && room.parts.canvas.hushed { crate::card::elsewhere(room, cx) } else { None };
    let mut right = group(cx);
    right = right.children(others).children(versions);
    if can_present { right = right.child(small("canvas-present", "play", t!("Presentar"), if cfg!(target_os = "macos") { "⌘P" } else { "Ctrl+P" }, Edge::Trailing, cx).click(cx.listener(|room, _, _, cx| present(room, cx))).done()); }
    if !room.divided() {
        right = right.child(small("canvas-alone", if lone { "panel-left" } else { "maximize-2" }, if lone { t!("Chat al lado") } else { t!("Pantalla completa, con el chat encima") }, "", Edge::Trailing, cx)
            .click(cx.listener(move |room, _, _, cx| turn_lone(room, !lone, cx))).done());
    }
    if room.parts.canvas.studio.as_ref().is_some_and(|s| s.ready && s.open.is_none() && !s.chosen().is_empty()) {
        let on = room.parts.canvas.ui.inspecting;
        right = right.child(small("canvas-inspector", "sliders-horizontal", if on { t!("Ocultar el inspector") } else { t!("Mostrar el inspector") }, "", Edge::Trailing, cx).click(cx.listener(|room, _, _, cx| super::view::toggle(room, Panel::Inspector, cx))).done());
    }
    // The canvas closes from here: the button of the panel of the window is not over it.
    if !lone { right = right.child(small("canvas-close", "xmark", t!("Cerrar el lienzo"), "", Edge::Trailing, cx).click(cx.listener(|room, _, _, cx| { room.side = None; cx.notify(); })).done()); }
    let right = div().absolute().top(px(sides::geometry::ROUND)).right(px(12.0)).child(right);
    vec![strip.into_any_element(), left.into_any_element(), right.into_any_element()]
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
        return div().w(px(240.0)).text_size(px(size)).font_weight(FontWeight::SEMIBOLD).child(plain_input(&field).text_size(px(size))).into_any_element();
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
