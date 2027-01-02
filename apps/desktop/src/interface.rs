//! Which of the two interfaces Bruh wears: the new one, with its frame and its tabs, or the classic one. It is changed at once from
//! the settings or the menu of the profile, and whatever is drawn asks here.
use crate::room::Room;
use gpui::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub const PREF: &str = "interfaceNew";
static NEW: AtomicBool = AtomicBool::new(true);

/// Whether it is the new one.
pub fn new() -> bool { NEW.load(Relaxed) }
/// What was chosen the last time, before the first frame.
pub fn choose(new: bool) { NEW.store(new, Relaxed); }
pub fn wear(room: &mut Room, new: bool, cx: &mut Context<Room>) {
    if new == self::new() { return; }
    room.body.prefs.set(PREF, new);
    choose(new);
    cx.refresh_windows();
    cx.notify();
}
