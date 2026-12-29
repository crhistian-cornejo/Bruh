//! The list of layers at the left of the canvas: the pieces from the one on top to the one at the bottom, with what hides and
//! locks each one. Its selection is the one of the canvas.
use super::{menus, studio::Pick, view::{self, Panel, hover, paint}, *};
use crate::{look::*, room::Room, speech::{Edge, tip}};
use gpui_component::{Sizable, input::Input};

pub const WIDE: f32 = 208.0;
const ROW: f32 = 28.0;

/// The one being carried to another place in the order.
#[derive(Clone)]
pub struct Carried { id: String, name: SharedString }
struct Ghost { name: SharedString }
impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = Look::of(cx);
        div().h(px(ROW)).max_w(px(WIDE)).px(px(10.0)).flex().items_center().rounded(corner::ROW).bg(l.float).border_1().border_color(l.ink.opacity(0.11)).text_size(text::NOTE).text_color(l.ink).child(div().truncate().child(self.name.clone()))
    }
}

/// The name being written in a row of the list.
pub fn named(room: &mut Room, cx: &mut Context<Room>) {
    let Some(id) = room.parts.canvas.ui.layer.take() else { return };
    let Some(field) = room.parts.canvas.ui.fields.as_ref().map(|f| f.layer.clone()) else { return };
    let said = field.read(cx).value().trim().to_string();
    if let Some(s) = &mut room.parts.canvas.studio { if !said.is_empty() { s.update(&id, Some(t!("Cambiar el nombre")), |p| p.name = said); } }
    cx.notify();
}
fn name_start(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) {
    let Some(name) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(id)).map(|p| p.name.clone()) else { return };
    let Some(field) = room.parts.canvas.ui.fields.as_ref().map(|f| f.layer.clone()) else { return };
    field.update(cx, |f, cx| { f.set_value(name, window, cx); f.focus(window, cx); });
    room.parts.canvas.ui.layer = Some(id.to_owned());
    cx.notify();
}

/// The eye or the lock of a row. At rest it shows only when it says something.
fn flag(id: String, group: SharedString, icon: &'static str, name: &'static str, keys: &'static str, on: bool, ink: Hsla, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    let key = SharedString::from(id);
    tip(key.clone(), name).keys(keys).edge(Edge::Center).child(div().id(key).size(px(24.0)).flex_none().focusable().tab_stop(true).focus_visible(move |s| s.opacity(1.0).bg(ink.opacity(0.18))).flex().items_center().justify_center().rounded(corner::SMALL).cursor_pointer()
        .when(!on, |d| d.opacity(0.0).group_hover(group, |s| s.opacity(1.0))).hover(move |s| s.bg(ink.opacity(0.10))).active(|s| s.opacity(0.7))
        .aria_label(name).child(glyph(icon, 13.0, ink.opacity(if on { 0.95 } else { 0.7 })))
        .on_mouse_down(MouseButton::Left, |_, window, cx| { window.prevent_default(); cx.stop_propagation() })
        .on_click(move |e, window, cx| { cx.stop_propagation(); run(e, window, cx) }))
}

pub fn draw(room: &mut Room, cx: &mut Context<Room>) -> Div {
    let (l, p) = (Look::of(cx), paint(cx));
    let close = hover("canvas-layers-close", t!("Ocultar capas"), "", Edge::Center, cx, move |s| div().size(px(24.0 * s)).flex().items_center().justify_center().child(glyph("panel-left", 15.0 * s, p.ink)))
        .click(cx.listener(|room, _, _, cx| view::toggle(room, Panel::Layers, cx))).done();
    let head = div().h(px(36.0)).flex_none().pl(px(14.0)).pr(px(8.0)).flex().items_center().gap(px(6.0))
        .child(div().flex_1().min_w_0().truncate().text_size(text::NOTE).font_weight(FontWeight::SEMIBOLD).child(t!("Capas"))).child(close);
    let mut list = div().id("canvas-layers-rows").flex_1().min_h_0().flex().flex_col().gap(px(1.0)).px(px(6.0)).pb(px(8.0)).overflow_y_scroll();
    let Some(s) = &room.parts.canvas.studio else { return div() };
    if s.board.pieces.is_empty() {
        list = list.child(div().px(px(8.0)).py(px(6.0)).text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(t!("Sin capas todavía")));
    }
    let chosen = s.chosen();
    let renaming = room.parts.canvas.ui.layer.clone();
    let rows: Vec<_> = s.board.pieces.iter().rev().map(|x| (x.id.clone(), x.kind, SharedString::from(x.name.clone()), x.hidden, x.locked)).collect();
    for (id, kind, name, hidden, locked) in rows {
        let on = chosen.contains(&id);
        let group = SharedString::from(format!("layer-{id}"));
        let ink = p.ink.opacity(if hidden { 0.42 } else { 1.0 });
        let field = (renaming.as_deref() == Some(id.as_str())).then(|| room.parts.canvas.ui.fields.as_ref().map(|f| f.layer.clone())).flatten();
        let label = match field {
            Some(field) => div().flex_1().min_w_0().text_size(text::NOTE)
                .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" {
                    cx.stop_propagation();
                    room.parts.canvas.ui.layer = None;
                    if let Some(focus) = room.parts.canvas.ui.focus.clone() { focus.focus(window, cx); }
                    cx.notify();
                }))
                .child(Input::new(&field).xsmall().appearance(false).bordered(false).px_0().text_size(text::NOTE)).into_any_element(),
            None => div().flex_1().min_w_0().truncate().text_size(text::NOTE).when(on, |d| d.font_weight(FontWeight::MEDIUM)).text_color(ink).child(name.clone()).into_any_element(),
        };
        let (of, a, b, carried, menu, drop) = (id.clone(), id.clone(), id.clone(), Carried { id: id.clone(), name: name.clone() }, id.clone(), id.clone());
        let (hide, lock) = (
            flag(format!("layer-eye-{id}"), group.clone(), if hidden { "eye-off" } else { "eye" }, if hidden { t!("Mostrar") } else { t!("Ocultar") }, if cfg!(target_os = "macos") { "⇧⌘H" } else { "" }, hidden, p.ink,
                cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.hide(std::slice::from_ref(&a), !hidden); } cx.notify(); })),
            flag(format!("layer-lock-{id}"), group.clone(), if locked { "lock" } else { "lock-open" }, if locked { t!("Desbloquear") } else { t!("Bloquear") }, if cfg!(target_os = "macos") { "⇧⌘L" } else { "" }, locked, p.ink,
                cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.lock(std::slice::from_ref(&b), !locked); } cx.notify(); })),
        );
        list = list.child(div().id(group.clone()).group(group).h(px(ROW)).flex_none().pl(px(8.0)).pr(px(3.0)).flex().items_center().gap(px(7.0)).rounded(corner::ROW).cursor_pointer()
            .map(|d| if on { d.bg(p.ink.opacity(0.10)) } else { d.hover(move |s| s.bg(p.ink.opacity(0.055))) })
            .focusable().tab_stop(true).aria_label(name.clone()).aria_selected(on).focus_visible(move |s| s.bg(p.ink.opacity(0.18)))
            .child(glyph(kind.symbol(), 13.0, l.soft.opacity(if hidden { 0.5 } else { 1.0 })).flex_none()).child(label).child(hide).child(lock)
            .on_click(cx.listener(move |room, e: &ClickEvent, window, cx| {
                if room.parts.canvas.ui.layer.as_deref() == Some(of.as_str()) { return; }
                if e.click_count() == 2 { return name_start(room, &of, window, cx); }
                super::inspector::commit(room, cx);
                if let Some(focus) = room.parts.canvas.ui.focus.clone() { focus.focus(window, cx); }
                let more = e.modifiers().shift || e.modifiers().platform || e.modifiers().control;
                if let Some(s) = &mut room.parts.canvas.studio { if more { s.also(&of) } else { s.select(Some(Pick::of(&of))) } }
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(move |room, e: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                let Some(s) = &mut room.parts.canvas.studio else { return };
                let entries = if s.many.contains(&menu) { menus::group(room, None, cx) } else { s.select(Some(Pick::of(&menu))); menus::actions(room, &menu, cx) };
                crate::typing::menu::open(entries, Bounds::new(e.position, size(px(1.0), px(1.0))), true, window, cx);
                cx.notify();
            }))
            .on_drag(carried, |c, _, _, cx| cx.new(|_| Ghost { name: c.name.clone() }))
            .drag_over::<Carried>(move |s, _, _, _| s.bg(p.ink.opacity(0.14)))
            .on_drop(cx.listener(move |room, c: &Carried, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.carry(&c.id, &drop); } cx.notify(); })));
    }
    div().h_full().w(px(WIDE)).flex_none().flex().flex_col().child(head).child(list)
}
