//! The live conversation of all of Bruh. He swallows the big window and goes up to talk; what is said goes to a conversation of its
//! own, so the thread in front is never touched, and when it ends he gives the window back as it was. Who wants it in the open
//! chat, as it was before, says so in Ajustes → En vivo.
use super::{State, float, jump, stage, stage_him};
use crate::{room::Room, stage::{Shape, swallow}};
use bruh_core::desk::New;
use gpui::*;
use std::time::Duration;

/// Where the conversation goes: `CHAT` for the open chat, anything else for his own.
pub const PLACE: &str = "call.place";
pub const CHAT: &str = "chat";

#[derive(Default)]
pub struct Own {
    /// This conversation is one of these.
    pub on: bool,
    /// He has yet to begin to go up.
    pub rising: bool,
    /// He has the big window, and which app had the front once it was away.
    window: Option<i32>,
    /// It ended because nobody talked: nobody said to come back either.
    cut: bool,
    /// How many times he was waited for to be on the edge of the window.
    tries: u8,
    /// The conversation made for it.
    chat: Option<String>,
}

/// The user wants it in the chat that is open.
pub fn in_chat(room: &Room) -> bool { room.body.prefs.text(PLACE) == CHAT }
/// He is in one now and it is seen up there, or is about to be: the field of the big window goes on being for writing.
pub fn above(room: &Room) -> bool { let s = &room.parts.call; s.own.on && room.line.phase.is_some() && room.parts.stage.shape != Shape::Card }

/// The conversation to talk in. His own is a new one, in the project in front so that what he is asked to do is done there.
pub fn begin(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> String {
    let own = !in_chat(room);
    // Without him on the desktop there is nobody to go up: it is seen in the window.
    room.parts.call.own = Own { on: own && float::on(room, cx), ..Own::default() };
    if let Some(id) = room.chat.clone().filter(|_| !own) { return id; }
    let project = room.of(|c| c.project.clone()).unwrap_or_else(|| room.new.project.clone());
    let id = room.desk.start(if own { New { project, engine: room.new.engine.clone(), access: room.new.access, ..New::default() } } else { room.new.clone() });
    room.parts.call.own.chat = own.then(|| id.clone());
    if !room.parts.call.own.on { room.show(Some(id.clone()), window, cx); }
    id
}
/// Why it ended, as the user is told.
pub fn ended(room: &mut Room, reason: &str) { room.parts.call.own.cut = reason == bruh_voice::silence(); }

/// It begins: the window goes into him, and he goes up.
pub fn take(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    // The big window is there and he is not on its edge yet: he comes first, from wherever he was put away.
    if room.parts.stage.shape == Shape::Room && !swallow::can(room, cx) && room.parts.call.own.tries < 6 {
        (room.parts.call.own.rising, room.parts.call.own.tries) = (true, room.parts.call.own.tries + 1);
        if float::hidden(room, cx) { float::reveal(room, cx); }
        let wait = Duration::from_millis(if float::flying(room, cx) { 1350 } else { 250 });
        room.parts.call.rising = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(wait).await;
            // Away from the task that is running, which this one takes the place of.
            let _ = this.update_in(cx, |_, window, cx| cx.defer_in(window, |room, window, cx| if room.line.phase.is_some() { take(room, window, cx) }));
        }));
        return;
    }
    if !swallow::can(room, cx) {
        // From the small chat, from the edge of the screen or from nowhere, as always.
        jump(room, window, cx);
        room.parts.call.own.rising = room.body.prefs.on("live.stage", true);
        stage_him(room, true, window, cx);
        // Nowhere to go up from: he is up already, or was moved.
        if room.parts.call.rising.is_none() { room.parts.call.own.rising = false; }
        return;
    }
    room.parts.call.own.rising = true;
    swallow::swallow(room, window, cx, |room, ahead, window, cx| {
        room.parts.call.own.window = Some(ahead);
        // They hung up while he was at it.
        if room.line.phase.is_none() { room.parts.call.own.rising = false; return give_back(room, window, cx); }
        if room.body.prefs.on("live.stage", true) { stage_him(room, true, window, cx) } else { room.parts.call.own.rising = false; float::go_home(room, cx); }
    });
}
/// It ends: the window comes out of him where it was, unless the user is already with another app or it was cut.
pub fn give_back(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let State { own, .. } = &mut room.parts.call;
    own.rising = false;
    // Still on its way in: `take` comes back here when it is.
    if room.parts.stage.shape == Shape::Room && room.parts.stage.moving && own.window.is_none() { return; }
    let (had, cut, chat) = (own.window.take(), own.cut, own.chat.take());
    own.on = false;
    // Nothing was said: nothing stays.
    if let Some(id) = chat.filter(|id| room.chat.as_ref() != Some(id) && room.desk.read(|s| s.chat(id).is_some_and(|c| c.items.is_empty()))) { let _ = room.desk.delete(&id, true); }
    let back = had.is_some_and(|then| back(cut, room.parts.stage.shape, swallow::elsewhere(then)));
    if !back { return stage_him(room, false, window, cx); }
    room.parts.call.rising = None;
    float::unstage(room, cx);
    stage::grow(room, window, cx);
}
/// Whether he gives the window back.
fn back(cut: bool, shape: Shape, elsewhere: bool) -> bool { !cut && shape == Shape::Away && !elsewhere }

/// A click on him in one of these is for the conversation he is in, and not for the one that was in front.
pub fn told_apart(room: &Room) -> Option<String> { room.parts.call.own.chat.clone().filter(|_| room.line.phase.is_some() && room.parts.stage.shape == Shape::Away) }

#[cfg(test)]
mod tests {
    use super::{Shape, back};
    #[test]
    fn the_window_comes_back_only_to_who_left_it() {
        assert!(back(false, Shape::Away, false));
        // Cut for silence, opened again meanwhile, or with the user in another app.
        assert!(!back(true, Shape::Away, false) && !back(false, Shape::Room, false) && !back(false, Shape::Card, false) && !back(false, Shape::Away, true));
    }
}
