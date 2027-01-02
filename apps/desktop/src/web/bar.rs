//! What goes over the page: where it goes, how wide it is seen and the design mode. In a narrow panel it is two lines, so the
//! address can always be read.
use super::{Skin, hole, outbox};
use crate::{feel::tap, look::*, room::Room, scenery::main_colours, speech::tip::Named as _};
use gpui::{prelude::*, *};
use gpui_component::Sizable;
use serde_json::json;

/// A phone and a tablet as they are measured on the web. Without a width, the whole panel.
const WIDTHS: [(&str, Option<f32>); 3] = [("smartphone", Some(390.0)), ("ipad", Some(820.0)), ("monitor", None)];

/// Keep a usable address even with comments waiting to be sent.
fn split_tools(wide: f32, notes: bool) -> bool { wide < if notes { 536.0 } else { 410.0 } }

fn address(room: &Room, start: bool, cx: &App) -> Div {
    let l = Look::of(cx);
    div().min_w_0().flex_1().h(px(if start { 36.0 } else { 30.0 })).px(px(10.0)).flex().items_center().rounded(crate::look::corner::ROW)
        .bg(l.ink.opacity(0.055)).border_1().border_color(if room.web.error.is_some() { l.bad } else { l.ink.opacity(0.07) })
        .child(plain_input(&room.fields.address).small().px_0().aria_label(t!("Dirección web")))
}

fn start(room: &mut Room, wide: f32, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let webs = super::launch::rows(room, true, cx);
    let narrow = wide < 340.0;
    let ready = !room.fields.address.read(cx).value().trim().is_empty();
    let go = button("web-open", t!("Abrir"), ready, cx).on_click(cx.listener(|room, _, window, cx| {
        let to = room.fields.address.read(cx).value().to_string();
        if to.trim().is_empty() { room.fields.address.update(cx, |f, cx| f.focus(window, cx)); }
        else { room.visit(&to, window, cx); }
    }));
    let field = div().flex().items_center().gap(px(8.0)).child(address(room, true, cx)).child(go);
    let wrong = room.web.error.clone();
    div().id("web-start").flex_1().min_h_0().overflow_y_scroll()
        .child(div().min_h_full().flex().flex_col().items_center().justify_center().px(px(if narrow { 12.0 } else { 24.0 })).py(px(18.0))
            .child(div().w_full().max_w(px(400.0)).flex().flex_col().gap(px(12.0)).pb(px(if narrow { 0.0 } else { 44.0 }))
                .child(div().flex().items_center().gap(px(9.0)).child(glyph("globe", 22.0, l.ink))
                    .child(div().text_size(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Abrir una página"))))
                .child(field)
                .when(!webs.is_empty(), |d| d.child(div().flex().flex_col().gap(px(6.0)).children(webs)))
                .children(wrong.map(|why| div().text_size(px(12.5)).line_height(px(18.0)).text_color(l.bad).child(why)))))
        .into_any_element()
}

pub fn page(room: &mut Room, wide: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let me = cx.entity().downgrade();
    room.web.wake(window);
    room.web.dress(skin(cx));
    if !room.web.opened() { return start(room, wide, cx); }
    let notes = !room.web.notes.is_empty();
    let split = split_tools(wide, notes);
    let shut = round("web-shut", "x", t!("Cerrar la página"), cx).on_click(cx.listener(|room, _, window, cx| {
        room.web.close();
        room.open_web(window, cx);
    }));
    let row = || div().flex().items_center().gap(px(4.0));
    let nav = row().child(step(room, false, cx)).child(step(room, true, cx));
    let reload = round("web-reload", "rotate-cw", t!("Recargar"), cx).on_click(cx.listener(|room, _, _, _| room.web.reload()));
    let field = address(room, false, cx);
    let tools = row().flex_none().children(outbox::tools(room, cx)).child(designer(room, notes && wide < 300.0, cx));
    let view_widths = (wide >= 360.0).then(|| widths(room, wide, false, cx));
    let bar = div().flex_none().flex().flex_col().gap(px(6.0)).px(px(10.0)).pt(px(8.0)).pb(px(8.0))
        .map(|d| if split {
            d.child(nav.child(field)).child(row().child(reload).children(view_widths).child(div().flex_1()).child(tools).child(shut))
        } else { d.child(nav.child(reload).child(field).children(view_widths).child(tools).child(shut)) })
        .when_some(room.web.error.clone(), |d, msg| d.child(div().text_size(px(12.0)).text_color(l.bad).child(msg)));
    let whole = div().flex_1().min_h_0().flex().flex_col().child(bar);
    // Narrower than the panel, what is left at the sides is a ground apart from the page.
    whole.child(div().flex_1().min_h_0().border_t_1().border_color(l.line).when(room.web.wide.is_some(), |d| d.bg(l.ink.opacity(0.05)))
        .child(hole(move |b, cx| { let _ = me.update(cx, |room, cx| if !crate::parts::covered(room, cx) { room.web.place(b) }); }))).into_any_element()
}
fn step(room: &Room, forward: bool, cx: &mut Context<Room>) -> AnyElement {
    let (id, name, words) = if forward { ("web-forward", "chevron-right", t!("Adelante")) } else { ("web-back", "chevron-left", t!("Atrás")) };
    if !room.web.can(forward) { return div().size(px(28.0)).flex_none().flex().items_center().justify_center().child(glyph(name, 18.0, Look::of(cx).soft.opacity(0.4))).into_any_element(); }
    round(id, name, words, cx).on_click(cx.listener(move |room, _, _, cx| { room.web.step(forward); cx.notify(); })).into_any_element()
}
/// How wide it is seen, in the capsule of the tabs of the panel.
pub(crate) fn widths(room: &Room, wide: f32, label: bool, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let night = l.paper.l < 0.5;
    let chosen = if night { l.ink.opacity(0.17) } else { l.float };
    let choices = div().flex().flex_none().gap(px(1.0)).p(px(2.0)).rounded(crate::look::corner::TILE).bg(l.ink.opacity(0.055)).children(WIDTHS.map(|(name, to)| {
        let on = room.web.wide == to;
        let words = match name { "smartphone" => t!("Ver como en un móvil, 390 px"), "ipad" => t!("Ver como en una tableta, 820 px"), _ => t!("Ver en todo el panel") };
        tap(name, move |p, _, _| div().w(px(30.0 * p.scale)).h(px(24.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON)
            .when(on, |d| d.bg(chosen).when(!night, |d| d.shadow(vec![shadow(0.12, 1.5, 0.5)]))).child(glyph(name, 16.0 * p.scale, l.ink.opacity(if on { 1.0 } else { 0.65 }))))
            .w(px(30.0)).h(px(24.0)).says(words, "").aria_label(words)
            .on_click(cx.listener(move |room, _, _, cx| { room.web.wide = to; cx.notify(); }))
    }));
    div().flex().flex_none().items_center().gap(px(8.0))
        .when(label, |d| d.child(div().text_size(px(12.0)).text_color(l.soft).child(format!("{:.0} px", room.web.wide.unwrap_or(wide)))))
        .child(choices)
}
/// The design mode: lit while it is on.
fn designer(room: &Room, short: bool, cx: &mut Context<Room>) -> impl IntoElement + use<> {
    let (l, on) = (Look::of(cx), room.web.designing);
    let (fill, over) = main_colours(cx);
    let ink = if on { over } else { l.ink };
    tap("web-design", move |p, _, _| div().h(px(28.0 * p.scale)).map(|d| if short { d.w(px(28.0 * p.scale)).justify_center() } else { d.pl(px(9.0 * p.scale)).pr(px(11.0 * p.scale)) }).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON).text_size(px(12.5 * p.scale)).font_weight(FontWeight::MEDIUM).text_color(ink)
        .bg(if on { fill.opacity(1.0 - 0.1 * p.light) } else { crate::feel::tint(l.lift, l.line, p.light) }).child(glyph("square-mouse-pointer", 16.0 * p.scale, ink)).when(!short, |d| d.child(t!("Señalar"))))
        .h(px(28.0)).says(if on { t!("Dejar de señalar") } else { t!("Señalar, comentar y probar cambios") }, "").aria_label(t!("Señalar"))
        .on_click(cx.listener(move |room, _, _, cx| { room.web.design(!on); cx.notify(); }))
}

/// The colours of the app for the card that lives in the page, and its words.
fn skin(cx: &App) -> Skin {
    let l = Look::of(cx);
    let (fill, over) = main_colours(cx);
    let float = Hsla { a: 1.0, ..ground(&l) };
    let look = json!({"main": css(fill), "on-main": css(over), "float": css(float), "ink": css(l.ink), "soft": css(l.soft), "faint": css(l.faint), "line": css(l.line), "lift": css(l.ink.opacity(0.07)), "edge": css(l.ink.opacity(0.22)), "wrong": css(l.bad), "good": css(l.good),
        "font": "-apple-system, BlinkMacSystemFont, 'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif"});
    let still = cx.reduce_motion();
    Skin { key: format!("{look} {still} {}", bruh_lang::now().code()), look, still, words: json!({
        "comment": t!("Comentario"), "comment_hint": t!("Comenta esto…"), "changes": t!("Cambios"), "parent": t!("Elegir el elemento que lo contiene (↑)"), "resolve": t!("Marcar como resuelto"), "drop": t!("Borrar"), "shut": t!("Cerrar (Esc)"), "undo": t!("Deshacer este cambio"), "sent": t!("En el chat"), "chat": t!("Llevar al chat"),
        "text": t!("Texto"), "color": t!("Color"), "ground": t!("Fondo"), "none": t!("Ninguno"), "letter": t!("Tipografía"), "size": t!("Tamaño"), "weight": t!("Peso"), "padding": t!("Relleno"), "padding_y": t!("Relleno arriba y abajo"), "padding_x": t!("Relleno a los lados"),
        "gap": t!("Separación"), "margin": t!("Margen"), "margin_below": t!("Margen abajo"), "radius": t!("Esquinas"), "align": t!("Alineación"), "left": t!("A la izquierda"), "center": t!("Al centro"), "right": t!("A la derecha"), "justify": t!("Justificado"),
    }) }
}
fn css(c: Hsla) -> String { let c: Rgba = c.into(); let n = |v: f32| (v * 255.0).round() as u8; format!("rgba({}, {}, {}, {:.3})", n(c.r), n(c.g), n(c.b), c.a) }

#[cfg(test)]
mod tests {
    #[test]
    fn address_has_room_when_comments_appear() {
        assert!(super::split_tools(240.0, false));
        assert!(!super::split_tools(460.0, false));
        assert!(super::split_tools(460.0, true));
        assert!(!super::split_tools(560.0, true));
    }

    #[test]
    fn a_colour_is_said_as_the_page_reads_it() { assert_eq!(super::css(gpui::rgba(0x1b1b1b80).into()), "rgba(27, 27, 27, 0.502)"); }
}
