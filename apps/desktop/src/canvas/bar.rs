//! The tools at the bottom of the canvas, the zoom and what went wrong, at the top.
use super::{camera, gesture::Tool, menus, view::{come, floating, hover, menu_button, paint}, *};
use crate::{look::*, room::Room, speech::Edge};
use bruh_core::board::{Kind, design::Format};

/// Between one group of tools and the next there is air, not a line.
fn apart() -> Div { div().w(px(8.0)) }
fn icon(name: &'static str, ink: Hsla, s: f32, on: bool) -> Div { div().size(px(30.0 * s)).flex().items_center().justify_center().child(glyph(name, 18.0 * s, ink).fixed(!on)) }

/// What comes after choosing a tool is done on the canvas, so its keys go there.
fn refocus(room: &Room, window: &mut Window, cx: &mut Context<Room>) { if let Some(focus) = room.parts.canvas.ui.focus.clone() { focus.focus(window, cx); } }
/// One of the tools: what a press does, stays lit while it is the one in hand.
fn held(room: &Room, id: &'static str, icon_name: &'static str, name: &'static str, keys: &'static str, tool: Tool, cx: &mut Context<Room>) -> AnyElement {
    let p = paint(cx);
    let on = room.parts.canvas.ui.tool == tool;
    let button = hover(id, name, keys, Edge::Center, cx, move |s| icon(icon_name, p.primary, s, true).rounded(crate::look::corner::BUTTON).when(on, |d| d.bg(p.primary.opacity(0.11))));
    button.click(cx.listener(move |room, _, window, cx| { room.parts.canvas.ui.tool = tool; refocus(room, window, cx); cx.notify(); })).done().into_any_element()
}
/// One of the things that can be put on it.
fn adds(id: &'static str, icon_name: &'static str, name: &'static str, kind: Kind, format: Format, edge: Edge, cx: &mut Context<Room>) -> AnyElement {
    let ink = paint(cx).primary;
    hover(id, name, "", edge, cx, move |s| icon(icon_name, ink, s, true))
        .click(cx.listener(move |room, _, window, cx| {
            room.parts.canvas.ui.tool = Tool::Select;
            refocus(room, window, cx);
            if let Some(s) = &mut room.parts.canvas.studio { s.add(kind, format, None, None); }
            cx.notify();
        })).done().into_any_element()
}

/// From here everything that can be added is in sight, and what is seen or heard has its own bar at the right.
const SPREAD: f32 = 640.0;
/// What that bar takes of the right of a surface, with the air at its sides.
pub fn column(wide: f32) -> f32 { if wide >= SPREAD { 62.0 } else { 0.0 } }
/// The bar at the right: pictures, videos and what is made with them, or brought from a file.
pub fn media(cx: &mut Context<Room>) -> Div {
    let ink = paint(cx).primary;
    floating(19.0, cx).flex().flex_col().items_center().gap(px(1.0)).p(px(4.0)).occlude()
        .child(adds("canvas-add-image", "image", t!("Imagen"), Kind::Image, Format::Page, Edge::Aside, cx))
        .child(adds("canvas-add-video", "film", t!("Vídeo"), Kind::Video, Format::Page, Edge::Aside, cx))
        .child(adds("canvas-add-character", "square-user", t!("Personaje"), Kind::Character, Format::Page, Edge::Aside, cx))
        .child(adds("canvas-add-film", "layers", t!("Montaje"), Kind::Film, Format::Page, Edge::Aside, cx))
        .child(div().h(px(8.0)))
        .child(hover("canvas-bring", t!("Traer un archivo…"), "", Edge::Aside, cx, move |s| icon("file-plus", ink, s, true)).click(cx.listener(|room, _, _, cx| super::refs::pick_files(room, cx))).done())
}

/// The floating bar: the tools of the hand, what can be put on the canvas and the history. `wide` is the room there is.
pub fn draw(room: &mut Room, wide: f32, cx: &mut Context<Room>) -> Div {
    let p = paint(cx);
    let s = room.parts.canvas.studio.as_ref().unwrap();
    let (past, future) = (!s.history.past.is_empty(), !s.history.future.is_empty());
    let mac = cfg!(target_os = "macos");
    let times = cx.entity().downgrade();
    let step = |id: &'static str, symbol: &'static str, name: &'static str, keys: &'static str, on: bool, cx: &mut Context<Room>, run: fn(&mut Room, &mut Context<Room>)| {
        let ink = p.primary.opacity(if on { 1.0 } else { 0.3 });
        let button = hover(id, name, keys, Edge::Center, cx, move |s| icon(symbol, ink, if on { s } else { 1.0 }, on));
        if on { button.click(cx.listener(move |room, _, _, cx| { run(room, cx); cx.notify(); })).done().into_any_element() } else { button.done().into_any_element() }
    };
    let undo = step("canvas-undo", "arrow.uturn.backward", t!("Deshacer"), if mac { "⌘Z" } else { "Ctrl+Z" }, past, cx, |room, _| { if let Some(s) = &mut room.parts.canvas.studio { s.undo(); } });
    let redo = step("canvas-redo", "arrow.uturn.forward", t!("Rehacer"), if mac { "⇧⌘Z" } else { t!("Ctrl+Mayús+Z") }, future, cx, |room, _| { if let Some(s) = &mut room.parts.canvas.studio { s.redo(); } });
    let mut bar = floating(19.0, cx).flex().items_center().gap(px(1.0)).p(px(4.0)).occlude()
        .child(held(room, "canvas-select", "cursorarrow", t!("Seleccionar"), "V", Tool::Select, cx))
        .child(held(room, "canvas-hand", "hand", t!("Mano"), "H", Tool::Hand, cx));
    // With little room what is added goes under one button; the rest is left to the keys and the menu of the canvas.
    if wide < SPREAD {
        bar = bar.child(menu_button("canvas-add", t!("Añadir"), Edge::Center, false, cx, move |_, cx| times.update(cx, |room, cx| menus::offers(room, None, None, cx)).unwrap_or_default(), icon("plus", p.primary, 1.0, true)));
    } else {
        bar = bar.child(held(room, "canvas-frame", "frame-corners", t!("Marco"), "F", Tool::Frame, cx)).child(apart())
            .child(adds("canvas-add-page", "app-window", t!("Página"), Kind::Page, Format::Page, Edge::Center, cx))
            .child(adds("canvas-add-phone", "smartphone", t!("Móvil"), Kind::Page, Format::Phone, Edge::Center, cx))
            .child(adds("canvas-add-component", "square.on.square.dashed", t!("Componente"), Kind::Page, Format::Component, Edge::Center, cx)).child(apart())
            .child(adds("canvas-add-note", "text-align-start", t!("Nota"), Kind::Text, Format::Page, Edge::Center, cx));
    }
    if wide >= 230.0 { bar = bar.child(apart()).child(undo).child(redo); }
    bar
}

/// How near it is seen, and the two ways to change it.
pub fn zoom(room: &mut Room, cx: &mut Context<Room>) -> Div {
    let p = paint(cx);
    let z = room.parts.canvas.ui.camera.goal().z;
    let mac = cfg!(target_os = "macos");
    let step = |id: &'static str, symbol: &'static str, name: &'static str, keys: &'static str, factor: f32, cx: &mut Context<Room>| {
        hover(id, name, keys, Edge::Trailing, cx, move |s| div().size(px(26.0 * s)).flex().items_center().justify_center().child(glyph(symbol, 14.0 * s, p.primary)))
            .click(cx.listener(move |room, _, _, cx| { zoom_by(room, factor, cx); cx.notify(); })).done().into_any_element()
    };
    let out = step("canvas-out", "minus", t!("Alejar"), if mac { "⌘−" } else { "Ctrl+−" }, 0.8, cx);
    let into = step("canvas-in", "plus", t!("Acercar"), if mac { "⌘+" } else { "Ctrl++" }, 1.25, cx);
    let all = hover("canvas-all", t!("Ver todo"), "⇧1", Edge::Trailing, cx, move |s| {
        div().w(px(44.0 * s)).h(px(26.0 * s)).flex().items_center().justify_center()
            .text_size(px(11.5 * s)).font_weight(FontWeight::MEDIUM).child(format!("{} %", (z * 100.0).round() as i32))
    }).click(cx.listener(|room, _, _, cx| { fit_all(room, cx); cx.notify(); })).done();
    floating(15.0, cx).flex().items_center().p(px(2.0)).occlude().child(out).child(all).child(into)
}

/// Around the middle of what is seen.
pub fn zoom_by(room: &mut Room, factor: f32, cx: &mut Context<Room>) {
    let ui = &mut room.parts.canvas.ui;
    let size = ui.bounds.size;
    let middle = (f32::from(size.width) / 2.0, f32::from(size.height) / 2.0);
    let to = ui.camera.goal().zoomed(middle, factor);
    ui.camera.go(to, if cx.reduce_motion() { 0.0 } else { 0.18 });
}
pub fn fit_all(room: &mut Room, cx: &mut Context<Room>) { fit(room, false, cx) }
/// Only what is chosen; with nothing chosen, all of it.
pub fn fit_chosen(room: &mut Room, cx: &mut Context<Room>) { fit(room, true, cx) }
fn fit(room: &mut Room, only: bool, cx: &mut Context<Room>) {
    let state = &mut room.parts.canvas;
    let Some(s) = &state.studio else { return };
    let chosen = if only { s.chosen() } else { vec![] };
    let boxes: Vec<(f64, f64, f64, f64)> = s.board.pieces.iter().filter(|p| !p.hidden && (chosen.is_empty() || chosen.contains(&p.id))).map(|p| (p.x, p.y, p.w, p.h)).collect();
    let size = state.ui.bounds.size;
    let wide = f32::from(size.width);
    let to = camera::beside(&boxes, (wide - column(wide - state.ui.aside), f32::from(size.height)), state.ui.aside);
    state.ui.camera.go(to, if cx.reduce_motion() { 0.0 } else { 0.2 });
}

pub fn notice(room: &mut Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let said = room.parts.canvas.studio.as_ref()?.notice.clone();
    if said.is_empty() { return None; }
    let ink = paint(cx).primary;
    let close = hover("canvas-notice-off", t!("Quitar el aviso"), "", Edge::Center, cx, move |s| div().size(px(18.0 * s)).flex().items_center().justify_center().child(glyph("xmark", 12.0 * s, ink).bold(true)))
        .click(cx.listener(|room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.notice.clear(); } cx.notify(); })).done();
    let card = floating(14.0, cx).max_w(px(460.0)).min_w_0().flex().items_center().gap(px(8.0)).pl(px(13.0)).pr(px(7.0)).py(px(6.0)).occlude()
        .child(div().min_w_0().text_size(px(12.0)).line_clamp(2).child(said.clone())).child(close);
    Some(come(SharedString::from(format!("canvas-notice-{said}")), -6.0, card, cx))
}
