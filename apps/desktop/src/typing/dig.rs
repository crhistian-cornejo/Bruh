//! «Investigar a fondo», from «+» and «@»: the message goes with the way of doing it, and the model of the conversation plans, Perplexity
//! looks and the user sees the questions before anything is spent (`bruh_core::crew::deep`).
use crate::room::{Room, settings::Page};
use bruh_core::crew::deep;
use gpui::{prelude::*, *};

/// Why it cannot go with who answers now.
fn against(room: &Room) -> Option<&'static str> {
    let (engine, project, access) = room.front().map_or_else(|| (room.new.engine.clone(), room.new.project.is_some(), room.new.access), |c| (c.engine.clone(), c.project.is_some(), c.access));
    (!deep::may(engine.client, project, access)).then(|| t!("Este modelo no puede investigar a fondo. Elige otro, como Claude o Codex."))
}
pub fn toggle(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.dig { room.dig = false; return cx.notify(); }
    if !room.desk.digs() {
        room.notice = Some(t!("Para investigar a fondo, inicia sesión en Perplexity con su programa.").into());
        return room.configure(Some(Page::Connectors), window, cx);
    }
    match against(room) {
        Some(why) => room.notice = Some(why.into()),
        None => { (room.dig, room.goal, room.comparing, room.notice) = (true, false, false, None); room.fields.text.update(cx, |f, cx| f.focus(window, cx)); }
    }
    cx.notify();
}
/// Whether the message waits: the model was changed after turning it on. What was written stays.
pub fn held(room: &mut Room, cx: &mut Context<Room>) -> bool {
    let why = if room.dig { against(room) } else { None };
    if let Some(why) = why { room.notice = Some(why.into()); cx.notify(); }
    why.is_some()
}
/// The message about to be sent takes it, once.
pub fn sent(room: &mut Room, chat: &str, words: &str) { if std::mem::take(&mut room.dig) { room.desk.brief(chat, words, deep::BRIEF.into()); } }
