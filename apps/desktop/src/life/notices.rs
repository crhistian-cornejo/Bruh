//! «Avisarme cuando termine»: the notice of the system when it is not in sight, as `AppDelegate` gives it.
use crate::room::Room;
use gpui::*;

/// Whether this system can show one for Bruh: on the Mac only an app in its bundle can.
pub fn native() -> bool {
    #[cfg(target_os = "macos")]
    return objc2_foundation::NSBundle::mainBundle().bundleIdentifier().is_some();
    #[cfg(not(target_os = "macos"))]
    true
}
/// Something of a conversation the user should know.
pub fn announce(room: &mut Room, chat: String, title: String, line: String, window: &mut Window, cx: &mut Context<Room>) {
    // In sight, or in a live conversation, where he says it himself.
    let seen = window.is_window_active() && (room.chat.as_deref() == Some(chat.as_str()) || crate::aside::shown(room).as_deref() == Some(chat.as_str()));
    if seen || room.body.calling() || room.desk.read(|s| s.prefs.quiet) { return; }
    // What ended is told with its first sentence, as his bubble words it.
    let told = ["Terminé.", "No pude terminar."].iter().any(|&es| [bruh_lang::Lang::Es, bruh_lang::Lang::En, bruh_lang::Lang::Zh].iter().any(|&lang| bruh_lang::in_lang(lang, es) == line)).then(|| crate::float::notice_of(room, &chat)).flatten();
    let title = if title.is_empty() { "Bruh".into() } else { title };
    cx.show_system_notification(SystemNotification { tag: chat.into(), title: title.into(), body: told.unwrap_or(line).into(), actions: vec![] });
}
