//! A voice note, heard in its own balloon from its beginning to its end; pressed again it waits where it was. Without a player of
//! Bruh's own (`bruh_voice::note`, on the Mac) it opens with the app of the system.
use crate::{cards, room::Room};
use gpui::*;
use std::path::Path;

#[cfg(target_os = "macos")]
use bruh_voice::note::{Note, plain};

/// The one that is heard. `turn` tells it from the one that was pressed before.
#[cfg(target_os = "macos")]
struct Playing { path: String, note: Option<Note>, turn: usize }
#[cfg(target_os = "macos")]
#[derive(Default)]
struct Player { now: Option<Playing>, turn: usize }
#[cfg(target_os = "macos")]
impl Global for Player {}

/// How much of it has been heard and whether it sounds now, if it is the last one that was pressed.
pub fn heard(path: &str, cx: &App) -> Option<(f32, bool)> {
    #[cfg(target_os = "macos")]
    {
        let p = cx.try_global::<Player>()?.now.as_ref().filter(|p| p.path == path)?;
        // Being got ready it is already on its way.
        let Some(note) = &p.note else { return Some((0.0, true)) };
        return Some(((note.time() / note.length().max(0.1)).min(1.0) as f32, note.playing()));
    }
    #[cfg(not(target_os = "macos"))]
    { let _ = (path, cx); None }
}
pub fn stop(cx: &mut App) {
    #[cfg(target_os = "macos")]
    { cx.default_global::<Player>().now = None; }
    #[cfg(not(target_os = "macos"))]
    let _ = cx;
}

/// Plays it, or leaves it waiting if it was playing. One at a time.
#[cfg(not(target_os = "macos"))]
pub fn toggle(path: &str, _: WeakEntity<Room>, cx: &mut App) { cards::files::open(Path::new(path), cx) }
#[cfg(target_os = "macos")]
pub fn toggle(path: &str, room: WeakEntity<Room>, cx: &mut App) {
    let player = cx.default_global::<Player>();
    if let Some(p) = player.now.as_ref().filter(|p| p.path == path) {
        match &p.note {
            Some(note) if note.playing() => note.pause(),
            Some(note) => { note.play(); let turn = p.turn; follow(turn, room.clone(), cx); }
            // Pressed again before it began.
            None => player.now = None,
        }
        let _ = room.update(cx, |_, cx| cx.notify());
        return;
    }
    player.turn += 1;
    let turn = player.turn;
    player.now = Some(Playing { path: path.to_owned(), note: None, turn });
    let _ = room.update(cx, |_, cx| cx.notify());
    let path = path.to_owned();
    cx.spawn(async move |cx| {
        let ready = { let path = path.clone(); cx.background_executor().spawn(async move { plain(Path::new(&path), 48_000) }).await };
        cx.update(|cx| {
            let made = ready.and_then(Note::new);
            let player = cx.default_global::<Player>();
            // Another one was pressed meanwhile: what was made goes.
            let Some(p) = player.now.as_mut().filter(|p| p.turn == turn) else { return };
            match made {
                Ok(note) => { note.play(); p.note = Some(note); follow(turn, room.clone(), cx); }
                Err(_) => { player.now = None; cards::files::open(Path::new(&path), cx); }
            }
            let _ = room.update(cx, |_, cx| cx.notify());
        });
    }).detach();
}
/// The only frames it asks for are these, while it sounds.
#[cfg(target_os = "macos")]
fn follow(turn: usize, room: WeakEntity<Room>, cx: &mut App) {
    cx.spawn(async move |cx| loop {
        cx.background_executor().timer(std::time::Duration::from_millis(90)).await;
        let on = cx.update(|cx| {
            let player = cx.default_global::<Player>();
            let Some(note) = player.now.as_ref().filter(|p| p.turn == turn).and_then(|p| p.note.as_ref()) else { return false };
            let on = note.playing();
            // At its end it goes back to its beginning by itself, which is not the same as waiting in the middle.
            if !on && note.time() <= 0.0 { player.now = None; }
            on
        });
        if room.update(cx, |_, cx| cx.notify()).is_err() || !on { return; }
    }).detach();
}
