//! What is selected on the canvas goes with the next message while the chat is beside it (`Atelier.point` and `PointedChip`).
use super::*;
use crate::{look::*, room::{Room, Side}, speech::{Quote, tip}};
use bruh_core::board::{Kind, say, store};

pub struct Pointed { pub title: String, pub element: String, pub symbol: &'static str }

pub fn get(room: &Room) -> Option<Pointed> {
    if room.side != Some(Side::Canvas) { return None; }
    let s = room.parts.canvas.studio.as_ref()?;
    let pick = s.pick.as_ref()?;
    if let Some(piece) = super::composer::asks(room) {
        return Some(Pointed { title: if piece.empty() { piece.name.clone() } else { tf!("Otra versión de {name}", name = piece.name) }, element: String::new(), symbol: piece.kind.symbol() });
    }
    let piece = s.board.piece(&pick.piece).filter(|p| !p.empty() || p.kind == Kind::Page)?;
    let label = piece.label();
    let title = if label.is_empty() { piece.name.clone() } else { format!("{} · {label}", piece.name) };
    let element = match pick.n { None => String::new(), Some(_) if pick.name.is_empty() => format!("<{}>", pick.tag), Some(_) => pick.name.clone() };
    Some(Pointed { title, element, symbol: piece.kind.symbol() })
}

/// The source of the chosen element is asked for as soon as it is chosen, to have it when the message leaves.
pub fn sync(room: &mut Room, cx: &mut Context<Room>) {
    let now = room.parts.canvas.studio.as_ref().and_then(|s| s.pick.clone()).filter(|p| p.n.is_some());
    if room.parts.canvas.ui.part.as_ref().map(|p| &p.0) == now.as_ref() { return; }
    room.parts.canvas.ui.part = now.clone().map(|p| (p, String::new()));
    let Some(pick) = now else { return };
    let Some(html) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(&pick.piece)).map(|p| p.html.clone()) else { return };
    let script = format!("(()=>{{source.x={};return piece('x',{})}})()", serde_json::json!(html), pick.n.unwrap_or(0));
    super::shot::call(room, script, cx, move |room, part, _| {
        if let Some(kept) = room.parts.canvas.ui.part.as_mut().filter(|k| k.0 == pick) { kept.1 = part; }
    });
}

/// The message with the selection after it. Something quoted takes its place.
pub fn take(room: &Room, words: String) -> String {
    if room.parts.speech.quote.is_some() { return words; }
    let Some(shown) = get(room) else { return words };
    let Some(s) = room.parts.canvas.studio.as_ref() else { return words };
    let Some((pick, piece)) = s.pick.as_ref().and_then(|k| Some((k, s.board.piece(&k.piece)?))) else { return words };
    let part = room.parts.canvas.ui.part.as_ref().filter(|p| p.0 == *pick).map_or("", |p| p.1.as_str());
    let folder = store::folder(&s.home, &s.board.id);
    let file = piece.file.as_ref().map(|f| folder.join(f));
    let text = say::selected(&s.board, piece, &shown.element, part, file.as_deref(), &folder.join("lienzo.json"));
    let brief = if shown.element.is_empty() { shown.title } else { tf!("{element} en {title}", element = shown.element, title = shown.title) };
    say::with(&words, &brief, &text)
}
/// A message already sent, shown as it was written with what went with it.
pub fn sent(message: &str) -> Option<(Quote, String)> {
    say::without(message).map(|(shown, words)| (Quote { text: shown, author: "Lienzo".into() }, words))
}

/// Over the field, with a way to leave it out.
pub fn chip(room: &Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let p = get(room)?;
    let l = Look::of(cx);
    let words = if p.element.is_empty() { p.title.clone() } else { p.element.clone() };
    let close = crate::feel::stir("unpoint", div().id("unpoint").size(px(18.0)).flex().items_center().justify_center().rounded(crate::look::corner::SMALL).cursor_pointer().hover(move |s| s.bg(l.ink.opacity(0.10)))
        .child(glyph("xmark", 10.0, l.soft)).aria_label(t!("Quitar la referencia"))
        .on_click(cx.listener(|room, _, _, cx| { if room.parts.canvas.ui.again.take().is_some() { return cx.notify(); } if let Some(s) = &mut room.parts.canvas.studio { s.select(None); } cx.notify(); })));
    let chip = div().flex().flex_none().max_w_full().items_center().gap(px(7.0)).pl(px(10.0)).pr(px(5.0)).h(px(28.0)).rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.08))
        .child(glyph(p.symbol, 14.0, l.ink))
        .child(div().flex_none().max_w(px(220.0)).truncate().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(words))
        .when(!p.element.is_empty(), |d| d.child(div().min_w_0().truncate().text_size(px(12.0)).text_color(l.soft).child(tf!("en {name}", name = p.title))))
        .child(tip("tip unpoint", t!("No enviarlo")).child(close));
    let row = div().flex().min_w_0().child(tip("tip pointed", t!("Va con tu mensaje")).child(chip));
    if cx.reduce_motion() { return Some(row.into_any_element()); }
    Some(crate::feel::arrive("pointed-chip", row, 0.2, point(0.0, 4.0), crate::feel::ease_out).into_any_element())
}
