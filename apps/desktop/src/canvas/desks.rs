//! Each conversation has its canvas. The one in front is `State.studio`; the others wait aside, and what was being made in them
//! goes on. Whoever comes back with something made asks for its canvas by name, whichever is in front by then.
use super::*;

/// How many are kept in memory with nothing going on in them.
const IDLE: usize = 4;

/// The canvas of what is in front, while it is on.
pub(crate) fn wanted(room: &Room) -> Option<String> {
    match &room.chat { Some(id) => room.desk.canvas_of(id).filter(|k| k.on).map(|k| k.board), None => room.new.canvas.clone() }
}

/// Runs something with that canvas in front, and leaves everything as it was. `None` when it is no longer in memory.
pub(crate) fn on<R>(room: &mut Room, board: &str, cx: &mut Context<Room>, run: impl FnOnce(&mut Room, &mut Context<Room>) -> R) -> Option<R> {
    let state = &mut room.parts.canvas;
    if state.studio.as_ref().is_some_and(|s| s.board.id == board) { return Some(run(room, cx)); }
    let at = state.parked.iter().position(|s| s.board.id == board)?;
    let aside = state.parked.remove(at);
    // What waits to be written of the one in front goes on waiting.
    let (front, saving) = (state.studio.replace(aside), state.saving.take());
    let out = run(room, cx);
    if room.parts.canvas.studio.as_ref().is_some_and(|s| s.dirty) { write_now(room); reread(room, cx); }
    let state = &mut room.parts.canvas;
    if let Some(aside) = std::mem::replace(&mut state.studio, front) { state.parked.push(aside); }
    state.saving = saving;
    Some(out)
}
/// The same for what comes back from another thread.
pub(crate) fn within<R>(this: &WeakEntity<Room>, cx: &mut AsyncApp, board: &str, run: impl FnOnce(&mut Room, &mut Context<Room>) -> R) -> Option<R> {
    this.update(cx, |room, cx| on(room, board, cx, run)).ok().flatten()
}

/// Reads a canvas from the disk into memory, aside. Its `ready` says when it is there.
pub(crate) fn load(room: &mut Room, board: &str, place: Option<String>, cx: &mut Context<Room>) {
    let state = &room.parts.canvas;
    if state.studio.iter().chain(&state.parked).any(|s| s.board.id == board) { return; }
    let home = room.desk.home.clone();
    let mut made = Studio::new(home.clone(), place);
    made.board.id = board.to_owned();
    room.parts.canvas.parked.push(Box::new(made));
    making::look_for_clients(cx);
    let id = board.to_owned();
    cx.spawn(async move |this, cx| {
        let found = cx.background_executor().spawn({ let id = id.clone(); async move { store::load(&home, &id) } }).await;
        within(&this, cx, &id, |room, cx| {
            let Some(s) = &mut room.parts.canvas.studio else { return };
            if let Some(found) = found.filter(|_| s.board.pieces.is_empty()) { s.board = found; s.aim = Some(studio::Aim::Fit(true)); }
            s.ready = true;
            cx.notify();
        });
        // What was being written while it was read.
        let _ = this.update(cx, team::follow);
    }).detach();
}

/// Puts a canvas in front. The one that leaves waits aside with its history and what it was making.
pub(crate) fn bring(room: &mut Room, board: &str, place: Option<String>, cx: &mut Context<Room>) {
    if room.parts.canvas.studio.as_ref().is_some_and(|s| s.board.id == board) { return; }
    if room.parts.canvas.studio.as_ref().is_some_and(|s| s.dirty) || room.parts.canvas.saving.is_some() { write_now(room); reread(room, cx); }
    load(room, board, place, cx);
    let state = &mut room.parts.canvas;
    let Some(at) = state.parked.iter().position(|s| s.board.id == board) else { return };
    let mut next = state.parked.remove(at);
    next.aim = Some(studio::Aim::Fit(true));
    if let Some(mut old) = state.studio.replace(next) {
        old.stop_looking();
        // One with nothing on it and nothing on the way is not worth keeping.
        if !old.board.pieces.is_empty() || !old.works.is_empty() || !old.ready { state.parked.push(old); }
    }
    // The first ones are those that have waited the longest.
    let mut spare = state.parked.iter().filter(|s| s.idle()).count().saturating_sub(IDLE);
    state.parked.retain(|s| { let go = spare > 0 && s.idle(); if go { spare -= 1; } !go });
    let ui = &mut state.ui;
    (ui.boxed, ui.naming, ui.layer, ui.drag, ui.hover, ui.aimed, ui.part, ui.wire, ui.over, ui.grip) = (None, None, None, None, None, None, None, None, None, None);
    (ui.linking, ui.space, ui.detailed, ui.tool) = (false, false, false, gesture::Tool::Select);
    cx.notify();
}

/// The canvas is on while it is on screen: putting the panel away turns it off in its conversation, and going to one that has it on brings it.
pub(super) fn follow(room: &mut Room, cx: &mut Context<Room>) {
    // The settings and the other pages only cover what there was.
    if matches!(room.side, Some(Side::Settings | Side::Routines)) || room.parts.stage.page != crate::stage::Page::Chat { return; }
    let now = (room.chat.clone(), room.side == Some(Side::Canvas));
    let was = room.parts.canvas.was.replace(now.clone());
    // Sent, its canvas is of the conversation and no longer of the next one.
    if let (Some(id), Some(draft)) = (&room.chat, &room.parts.canvas.draft) {
        if room.desk.canvas_of(id).is_some_and(|k| k.board == *draft) { (room.parts.canvas.draft, room.new.canvas) = (None, None); }
    }
    let same = was.as_ref().is_some_and(|w| w.0 == now.0);
    match (now.1, wanted(room).is_some()) {
        (true, false) => show(room, cx),
        (false, true) if same && was.is_some_and(|w| w.1) => match &room.chat { Some(id) => room.desk.turn_canvas(id, false, bruh_core::model::id), None => room.new.canvas = None },
        (false, true) if !same && room.side.is_none() => { room.side = Some(Side::Canvas); room.parts.canvas.was = Some((now.0, true)); cx.notify(); }
        _ => {}
    }
}
/// The versions that waited for a picture or a clip, in any canvas.
pub(super) fn settle(room: &mut Room, cx: &mut Context<Room>) {
    let state = &room.parts.canvas;
    let due: Vec<String> = state.studio.iter().chain(&state.parked).filter(|s| s.due.is_some()).map(|s| s.board.id.clone()).collect();
    for board in due { on(room, &board, cx, marks::settle); }
}
/// The conversations whose canvas is making something now.
pub(crate) fn making(room: &Room) -> std::collections::HashSet<String> {
    let state = &room.parts.canvas;
    let busy: Vec<&str> = state.studio.iter().chain(&state.parked).filter(|s| s.works.values().any(|w| !w.bad)).map(|s| s.board.id.as_str()).collect();
    if busy.is_empty() { return Default::default(); }
    room.desk.read(|s| s.chats.iter().filter(|c| c.canvas.as_ref().is_some_and(|k| busy.contains(&k.board.as_str()))).map(|c| c.id.clone()).collect())
}
