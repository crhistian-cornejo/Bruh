//! Orders of the script for the window: `card`, `card music`, `grow`, `shrink`, `away`, `browse`.
use super::*;
use gpui::Focusable as _;
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    match what {
        "card" => open(room, match rest { "threads" => Page::Threads, "music" => Page::Music, "agents" => Page::Agents, "inbox" => Page::Inbox, "archived" => Page::Archived, "automations" => Page::Automations, "pulls" => Page::Pulls, "usage" => Page::Usage, _ => Page::Chat }, window, cx),
        // Behaves as with a person before it: the window takes the keyboard.
        // In sight, over the rest, but without the keyboard: what only happens when the system draws it.
        "sight" => { room.parts.stage.quiet = false; if let Some(n) = room.parts.stage.native { soon(cx, move || native::show_behind_splash(n)) } }
        "loud" => room.parts.stage.quiet = false,
        // Another app comes to the front.
        #[cfg(target_os = "macos")]
        "behind" => soon(cx, || unsafe { use objc2::{class, msg_send, runtime::AnyObject}; let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication]; let _: () = msg_send![app, deactivate]; }),
        // `spot x y w h`: the big window by hand.
        "spot" => { let n: Vec<f32> = rest.split(' ').filter_map(|n| n.parse().ok()).collect(); if let (Some(w), [x, y, ww, h]) = (room.parts.stage.native, &n[..]) { let r = Rect { x: *x, y: *y, w: *ww, h: *h }; soon(cx, move || native::frame(w, r)); } }
        "grow" => grow(room, window, cx),
        "hot" => { use crate::hotkeys::*; if let Some(act) = EVERYWHERE.iter().chain(&INSIDE).find(|a| rest.ends_with(&format!("{a:?}").to_lowercase())) { room.record(*act, cx) } }
        // As a click in the Dock does, through the delegate the system asks.
        #[cfg(target_os = "macos")]
        "reopen" => soon(cx, || unsafe { use objc2::{class, msg_send, runtime::AnyObject}; let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication]; let delegate: *mut AnyObject = msg_send![app, delegate]; let _: bool = msg_send![delegate, applicationShouldHandleReopen: app, hasVisibleWindows: true]; }),
        "shrink" => shrink(room, true, window, cx),
        "away" => away(room, window, cx),
        // The size the hand would give the small chat.
        "pull" => { let n: Vec<f32> = rest.split('x').filter_map(|n| n.parse().ok()).collect(); room.parts.stage.own = (n.len() == 2).then(|| (n[0], n[1])); place(room, cx) }
        "zoom" => { crate::zoom::choose(rest.parse().unwrap_or(100.0)); zoomed(room, cx) }
        "browse" => room.parts.stage.browsing = rest != "no",
        "where" => { let s = &room.parts.stage; eprintln!("ventana {:?} {:?} moviéndose={} él={:?}", s.shape, s.native.map(native::now), s.moving, float::spot(room, cx).map(|s| s.frame));
            #[cfg(target_os = "macos")]
            eprintln!("cristal de la ventana grande: {:?}", s.native.map(native::frosted));
            eprintln!("teclado: delante={:?} campo={} lado={:?}", s.native.map(native::has), room.fields.text.read(cx).focus_handle(cx).is_focused(window), room.side.map(crate::sides::kind)); }
        _ => return false,
    }
    true
}
