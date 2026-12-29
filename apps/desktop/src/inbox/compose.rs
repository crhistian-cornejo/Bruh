//! What Bruh writes with and what acts: the card of his composer, his glass capsules, the field where he is asked about some and
//! the word that offers the way back.
use super::*;
use super::bubble::{Style, bubble, skin};
use crate::speech::tip::tip;
use gpui_component::{Sizable, input::Textarea};

/// The card of the composer of the chat: round, on the colour of the field, with its light along the top.
pub fn card(l: &Look, cx: &App) -> Div {
    div().relative().w_full().flex().flex_col().gap(px(5.0)).p(px(7.0)).rounded(px(crate::dressing::field(crate::typing::pill::COMPOSER))).bg(ground(l)).border_1().border_color(l.ink.opacity(0.1))
        .child(div().absolute().inset_0().rounded(px(crate::dressing::field(21.0))).bg(crate::scenery::field(0.05, cx)))
        .child(crate::finish::lip(crate::dressing::field(crate::typing::pill::COMPOSER), -1.0, crate::finish::edge_light(l)))
}
/// The field of a chat, as its app has it: one line that grows, everything beside the words. White by day, to stand out from the ground.
pub fn line(l: &Look) -> Div {
    div().relative().w_full().flex().flex_col().gap(px(5.0)).p(px(5.0)).rounded(px(20.0)).border_1().border_color(l.ink.opacity(0.12))
        .bg(if l.paper.l < 0.5 { l.ink.opacity(0.07) } else { white() })
}
/// A capsule of glass that holds round buttons, as the head of the side panel.
pub fn capsule(l: &Look) -> Div {
    div().relative().flex().flex_none().items_center().gap(px(1.0)).p(px(2.0)).rounded_full().bg(l.ink.opacity(0.055)).border_1().border_color(l.ink.opacity(0.05))
}
/// The white of what is chosen inside a capsule.
pub fn disc(l: &Look) -> Div {
    let dark = l.paper.l < 0.5;
    div().rounded_full().bg(if dark { l.ink.opacity(0.14) } else { white() }).shadow(vec![shadow(if dark { 0.3 } else { 0.1 }, 3.0, 1.0)])
}
/// The sign of a button: an icon, or Bruh himself where he is who acts.
pub const BRUH: &str = "bruh";
fn sign(icon: &str, size: f32, ink: Hsla) -> AnyElement {
    if icon == BRUH { crate::speech::brand::logo(None, size + 2.0).into_any_element() } else { glyph(icon, size, ink).into_any_element() }
}
/// A round button of one icon, its name in a tip.
pub fn act(id: SharedString, icon: &str, words: &'static str, l: &Look, run: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static) -> AnyElement {
    let button = crate::feel::stir(id.clone(), div().id(id.clone()).size(px(26.0)).flex_none().rounded_full().flex().items_center().justify_center().cursor_pointer()
        .hover(|d| d.bg(l.ink.opacity(0.08))).active(|d| d.opacity(0.6)).child(sign(icon, 13.0, l.ink)).on_click(run));
    tip(SharedString::from(format!("tip {id}")), words).below().child(button).into_any_element()
}
/// What can be done with these, each as it stands. `more`, what only some have.
pub fn deeds(key: &str, ids: &[String], tab: Tab, more: super::sweep::More, l: &Look, cx: &mut Context<Room>) -> Div {
    let id = |what: &str| SharedString::from(format!("bandeja-{what}-{key}"));
    let all = || ids.to_vec();
    // Loose: the head they stand in is already their frame.
    let mut row = div().flex().flex_none().items_center().gap(px(1.0));
    if tab != Tab::Needs {
        let a = all();
        return row.child(act(id("reabrir"), "rotate-ccw", t!("Devolver a Entrada"), l, cx.listener(move |room, _, _, cx| super::deed(room, &a, Deed::Reopen, cx))));
    }
    let (a, b, c, d) = (all(), all(), all(), all());
    row = row.child(act(id("luego"), "clock", t!("Ver después"), l, cx.listener(move |room, _, _, cx| super::deed(room, &b, Deed::Later, cx))))
        .child(act(id("archivar"), "archive", t!("Archivar"), l, cx.listener(move |room, _, _, cx| super::deed(room, &a, Deed::Done, cx))))
        .child(act(id("silenciar"), "ban", t!("Silenciar"), l, cx.listener(move |room, _, _, cx| super::deed(room, &c, Deed::Mute, cx))))
        .children(more.clean.map(|real| { let e = all(); act(id("limpiar"), "trash", if real { t!("Limpiar en su app") } else { t!("Limpiar") }, l, cx.listener(move |room, _, _, cx| super::sweep::open_ids(room, &e, cx))) }))
        .children(more.spare.then(|| { let f = all(); act(id("perdonar"), "shield-check", t!("No es basura"), l, cx.listener(move |room, _, _, cx| super::deed(room, &f, Deed::Spare, cx))) }))
        .child(act(id("preguntar"), BRUH, t!("Preguntar a Bruh"), l, cx.listener(move |room, _, window, cx| super::ask(room, d.clone(), window, cx))));
    row
}

/// A button with its words, filled when it is the expected one.
pub fn button(id: SharedString, icon: Option<&str>, words: &str, strong: bool, dim: bool, l: &Look, cx: &App) -> Stateful<Div> {
    let (fill, on) = crate::scenery::main_colours(cx);
    let ink = if strong { on } else { l.ink };
    div().id(id).h(px(28.0)).flex_none().flex().items_center().gap(px(6.0)).px(px(11.0)).rounded_full().cursor_pointer().text_size(text::NOTE).line_height(px(16.0)).font_weight(FontWeight::MEDIUM)
        .map(|d| if strong { d.bg(fill).text_color(on) } else { d.bg(l.ink.opacity(0.07)).hover(|d| d.bg(l.ink.opacity(0.12))) })
        .when(dim, |d| d.opacity(0.4).cursor_default())
        .children(icon.map(|i| sign(i, 11.0, ink))).child(words.to_owned())
}

/// A message as its app shows one: `mine` on the right and filled, the other on the left and soft.
pub fn said(source: Source, mine: bool, inner: impl IntoElement, l: &Look, cx: &App) -> Div {
    let style = Style::of(source);
    let bubble = bubble(style, skin(style, mine, false, l, cx), mine, true, (13.0, 7.0), inner);
    div().w_full().flex().flex_none().pb(px(5.0)).when(mine, |d| d.justify_end()).child(div().min_w_0().max_w(relative(0.9)).child(bubble.text_size(text::BODY).line_height(px(19.0))))
}

/// «Preguntar»: Bruh's composer asks about these, and what he says comes over it as a message of his.
pub fn asking(room: &mut Room, l: &Look, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let ask = room.parts.inbox.ask.as_ref()?;
    let p = ask.open.value(&room.parts.inbox.clock).clamp(0.0, 1.0);
    let (field, busy, answer) = (ask.field.clone(), ask.busy, ask.answer.clone());
    let n = ask.ids.len();
    let empty = field.read(cx).value().trim().is_empty();
    let reply = match &answer {
        _ if busy => Some(div().flex().items_center().gap(px(7.0)).text_color(l.soft).child(crate::scenery::loops::spinner("bandeja-pensando", l.soft)).child(t!("Pensando…")).into_any_element()),
        Some(Ok(reply)) => Some(div().id("bandeja-respuesta").max_h(px(150.0)).overflow_y_scroll().child(if reply.text.is_empty() { t!("Listo.").to_owned() } else { reply.text.clone() }).into_any_element()),
        Some(Err(why)) => Some(div().text_color(l.bad).child(why.clone()).into_any_element()),
        None => None,
    };
    let drafts = answer.as_ref().and_then(|a| a.as_ref().ok()).map_or(0, |r| r.drafts.len());
    room.parts.inbox.send.tone = None;
    let send = room.parts.inbox.send.button(!empty && !busy, false, t!("Preguntar").into(), "↩", window, cx)
        .on_click(cx.listener(|room, _, window, cx| super::wish(room, window, cx)));
    let row = div().relative().flex().items_center().gap(px(8.0))
        .child(button("bandeja-ask-cancel".into(), None, if answer.is_some() { t!("Cerrar") } else { t!("Cancelar") }, false, false, l, cx).on_click(cx.listener(|room, _, window, cx| super::unask(room, window, cx))))
        .child(div().flex_1().min_w_0().truncate().text_size(text::SMALL).text_color(l.faint).child(if n == 1 { t!("Sobre 1 mensaje").to_owned() } else { tf!("Sobre {n} mensajes", n = n) }))
        .when(drafts > 0, |d| d.child(button("bandeja-ask-review".into(), Some("reply"), &if drafts == 1 { t!("Ver el borrador").to_owned() } else { tf!("Ver {n} borradores", n = drafts) }, true, false, l, cx)
            .on_click(cx.listener(|room, _, window, cx| super::review(room, window, cx)))))
        .child(send);
    let busy = room.parts.inbox.ask.as_ref().is_some_and(|a| a.busy);
    let alive = room.parts.inbox.alive.get(super::ASK).filter(|a| busy || !a.busy()).and_then(|a| a.frame(a.age()));
    let card = card(l, cx).children(alive.map(|frame| crate::alive::light(frame, 21.0, cx)))
        .child(div().relative().px(px(6.0)).child(Textarea::new(&field).xsmall().appearance(false).bordered(false).text_size(text::LEAD))).child(row);
    let reply = reply.map(|inner| div().w_full().flex().items_end().gap(px(7.0)).child(crate::scenery::emblem::emblem(24.0)).child(div().flex_1().min_w_0().child(said(Source::Agents, false, inner, l, cx))));
    Some(div().relative().top(px((1.0 - p) * 10.0)).opacity(p).w_full().flex_none().flex().flex_col().gap(px(6.0)).text_size(text::BODY).children(reply).child(card).into_any_element())
}

/// The word at the foot, with the way back.
pub fn toast(room: &mut Room, over: Option<f32>, l: &Look, cx: &mut Context<Room>) -> Option<AnyElement> {
    let s = &room.parts.inbox;
    let toast = s.toast.as_ref()?;
    let t = toast.shown.value(&s.clock).clamp(0.0, 1.0);
    let dark = l.paper.l < 0.5;
    let keys = if cfg!(target_os = "macos") { "⌘Z" } else { "Ctrl Z" };
    let undo = toast.undo.is_some().then(|| div().id("bandeja-undo").flex().flex_none().items_center().gap(px(6.0)).px(px(10.0)).h(px(26.0)).rounded_full().cursor_pointer().font_weight(FontWeight::MEDIUM)
        .bg(l.ink.opacity(0.08)).hover(|d| d.bg(l.ink.opacity(0.14)))
        .child(t!("Deshacer")).child(div().text_color(l.faint).font_weight(FontWeight::NORMAL).child(keys))
        .on_click(cx.listener(|room, _, _, cx| super::undo(room, cx))));
    // It rises at the foot of the list, clear of the header and of where one answers.
    Some(div().absolute().left_0().map(|d| match over { Some(w) => d.w(px(w)), None => d.right_0() }).bottom(px(14.0 - (1.0 - t) * 10.0)).flex().justify_center().px(px(12.0)).opacity(t)
        .child(floating(l, 18.0, 0.1).occlude().max_w_full().shadow(vec![shadow(if dark { 0.45 } else { 0.14 }, 14.0, 5.0)]).min_h(px(36.0)).py(px(4.0)).flex().items_center().gap(px(9.0)).pl(px(13.0)).pr(px(if undo.is_some() { 5.0 } else { 14.0 })).text_size(text::NOTE).line_height(px(16.0))
            // What was done in several apps does not fit in a line, and where it was done is not cut.
            .child(div().flex_none().child(if toast.failed { glyph("circle-alert", 14.0, l.bad) } else { glyph("check", 14.0, l.ink) })).child(div().min_w_0().line_clamp(4).child(toast.words.clone())).children(undo))
        .into_any_element())
}
