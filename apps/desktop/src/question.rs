//! What is asked before doing something that cannot be taken back, over the window and in its own style, not the one of the system.
//! One at a time: it is asked from anywhere with what happens if the answer is yes.
use crate::{look::*, room::Room};
use bruh_ui::components::{Cut, Dialog, Key, Question, key};
use gpui::{prelude::*, *};

type Then = Box<dyn FnOnce(&mut Room, &mut Window, &mut Context<Room>)>;
pub struct Asked { sign: &'static str, title: SharedString, says: Vec<SharedString>, code: Option<SharedString>, yes: SharedString, loses: bool, then: Then }
impl Asked {
    /// `yes` is what the key that does it says.
    pub fn new(sign: &'static str, title: impl Into<SharedString>, yes: impl Into<SharedString>, then: impl FnOnce(&mut Room, &mut Window, &mut Context<Room>) + 'static) -> Asked {
        Asked { sign, title: title.into(), says: vec![], code: None, yes: yes.into(), loses: false, then: Box::new(then) }
    }
    pub fn says(mut self, words: impl Into<SharedString>) -> Asked { self.says.push(words.into()); self }
    /// The exact text it is about, as a command.
    pub fn code(mut self, words: impl Into<SharedString>) -> Asked { self.code = Some(words.into()); self }
    /// Something is lost with it.
    pub fn loses(mut self) -> Asked { self.loses = true; self }
}
#[derive(Default)]
pub struct State { asked: Option<Asked>, seat: Option<(FocusHandle, Option<FocusHandle>)> }

pub fn ask(room: &mut Room, asked: Asked, window: &mut Window, cx: &mut Context<Room>) {
    let before = match room.parts.question.seat.take() { Some((_, before)) => before, None => window.focused(cx) };
    let seat = cx.focus_handle();
    seat.focus(window, cx);
    room.parts.question = State { asked: Some(asked), seat: Some((seat, before)) };
    cx.notify();
}
/// Puts it away, and the keyboard goes back where it was.
fn answer(room: &mut Room, yes: bool, window: &mut Window, cx: &mut Context<Room>) {
    let State { asked, seat } = std::mem::take(&mut room.parts.question);
    if let Some(before) = seat.and_then(|s| s.1) { before.focus(window, cx); }
    if let Some(asked) = asked.filter(|_| yes) { (asked.then)(room, window, cx); }
    cx.notify();
}
/// Escape. False when nothing was being asked.
pub fn leave(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let any = room.parts.question.asked.is_some();
    if any { answer(room, false, window, cx); }
    any
}
pub fn over(room: &Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let (l, a) = (Look::of(cx), room.parts.question.asked.as_ref()?);
    let seat = room.parts.question.seat.as_ref()?.0.clone();
    let says = a.says.iter().cloned().fold(Question::new(a.sign, a.title.clone()).ink(if a.loses { l.bad } else { l.ink }), Question::says);
    let card = says.when_some(a.code.clone(), |q, code| q.with(code_box("question-code", code, &l)))
        .key(key("question-no", t!("Cancelar"), Key::Keep, Cut::FULL, cx).on_click(cx.listener(|room, _, window, cx| answer(room, false, window, cx))))
        .key(key("question-yes", a.yes.clone(), if a.loses { Key::Loses } else { Key::Yes }, Cut::FULL, cx).on_click(cx.listener(|room, _, window, cx| answer(room, true, window, cx))));
    let card = div().track_focus(&seat).w_full().max_w(px(380.0)).occlude().child(card)
        .on_key_down(cx.listener(move |room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "enter" && !e.keystroke.modifiers.modified() && seat.is_focused(window) { cx.stop_propagation(); answer(room, true, window, cx); }));
    Some(Dialog::new("question", card, cx).middle().dim(if l.paper.l < 0.5 { 0.42 } else { 0.18 }).on_leave(cx.listener(|room, _, window, cx| answer(room, false, window, cx))).into_any_element())
}
/// The exact text one decides on: whole, in its own letter, and scrolled when it is long.
pub fn code_box(id: impl Into<ElementId>, words: impl Into<SharedString>, l: &Look) -> AnyElement {
    div().id(id).w_full().max_h(px(130.0)).overflow_y_scroll().px(px(9.0)).py(px(7.0)).rounded(px(7.0)).bg(l.ink.opacity(0.055)).font_family(crate::speech::MONO).text_size(px(11.5)).line_height(px(16.0)).child(words.into()).into_any_element()
}

/// Of the script: `question terminal`, `question command` and `question full` ask without having to get there.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "question" { return false; }
    let asked = match rest {
        "full" => { room.choose_access(bruh_core::model::Access::Full, cx); return true; }
        "command" => Asked::new("terminal", t!("¿Volver a ejecutar este comando?"), t!("Reintentar"), |_, _, _| {}).code("cargo test --workspace --locked"),
        _ => Asked::new("terminal", t!("¿Cerrar esta terminal?"), t!("Cerrar y detener"), |_, _, _| {}).says(t!("Lo que está en marcha en ella se detendrá.")).loses(),
    };
    ask(room, asked, window, cx);
    true
}
