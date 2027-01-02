//! What is attached and is not here yet: a file of another disk, or one that iCloud has to bring. It is copied away from the window,
//! which goes on; a message sent meanwhile waits for it, and nothing goes without its file.
use crate::{cards::files, room::Room, typing::enter::Does};
use bruh_core::coming::Coming;
use gpui::*;
use std::path::PathBuf;

/// The message that waits: how it was to go with the task at work, its conversation and its window.
pub struct Held { does: Does, chat: Option<String>, window: AnyWindowHandle }

pub fn bring(room: &mut Room, from: PathBuf, one: Coming, cx: &mut Context<Room>) {
    room.parts.typing.coming.push(one.clone());
    let desk = room.desk.clone();
    cx.spawn(async move |this, cx| {
        let (by, to) = (desk.clone(), one.clone());
        let done = cx.background_executor().spawn(async move { by.attach_to(&from, &to) }).await;
        let _ = this.update(cx, |room, cx| {
            // It was taken away while it came.
            let Some(at) = room.parts.typing.coming.iter().position(|c| c.is(&one)) else { return desk.unattach(&one) };
            room.parts.typing.coming.remove(at);
            match done { Ok(path) => room.files.push(path), Err(why) => { room.parts.typing.held = None; room.notice = Some(why); } }
            if room.parts.typing.coming.is_empty() { release(room, cx); }
            cx.notify();
        });
    }).detach();
}
/// Whether the message has to wait. It is left as it is, and it goes by itself.
pub fn waits(room: &mut Room, does: Does, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if room.parts.typing.coming.is_empty() { return false; }
    room.parts.typing.held = Some(Held { does, chat: room.chat.clone(), window: window.window_handle() });
    room.notice = Some(t!("Se envía en cuanto llegue el archivo.").into());
    cx.notify();
    true
}
pub fn release(room: &mut Room, cx: &mut Context<Room>) {
    let Some(held) = room.parts.typing.held.take() else { return };
    room.notice = None;
    // The user went to another conversation: it was not for that one.
    if held.chat != room.chat { return; }
    let me = cx.entity();
    cx.defer(move |cx| { let _ = held.window.update(cx, |_, window, cx| me.update(cx, |room, cx| room.send_as(held.does, window, cx))); });
}
/// The user takes it away before it comes. A message that waited for it waits for them.
pub fn forget(room: &mut Room, one: &Coming) {
    room.parts.typing.coming.retain(|c| !c.is(one));
    if room.parts.typing.held.take().is_some() { room.notice = None; }
}
/// What did not come to this conversation is said, with why.
pub fn tell(room: &mut Room) {
    let Some(lost) = room.chat.as_ref().and_then(|c| room.desk.missed(c)) else { return };
    room.notice = match &lost[..] {
        [] => return,
        [(name, why)] => Some(format!("{}: {why}", files::middle(name, 60))),
        [(_, why), ..] => Some(tf!("No se descargaron {n}: {why}", n = lost.len(), why = why)),
    };
}
/// How much of it is here.
pub fn said(one: &Coming, mine: bool) -> String {
    match one.weighs() {
        Some(all) => tf!("{had} de {all}", had = files::weight(one.had().min(all)), all = files::weight(all)),
        None if mine => t!("Copiando…").into(),
        None if one.had() > 0 => files::weight(one.had()),
        None => t!("Bajando…").into(),
    }
}
