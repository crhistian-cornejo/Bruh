//! His icon in the Dock of the Mac is always the one of the system (`AppIcon.icon`), which follows light, dark, clear and tinted by
//! itself. The only thing of ours is the number of what waits for the user.
use crate::room::Room;
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use objc2_foundation::NSString;

/// The number that is shown now.
#[derive(Default)]
pub struct State { asks: Option<usize> }

pub fn changed(room: &mut Room) {
    let asks = room.desk.read(|s| s.approvals.len());
    if std::mem::replace(&mut room.parts.dock.asks, Some(asks)) == Some(asks) { return; }
    let Some(mtm) = MainThreadMarker::new() else { return };
    let label = if asks > 0 {
        Some(asks.to_string())
    } else if std::env::var_os("BRUH_DEV").is_some() {
        Some("DEV".to_owned())
    } else {
        None
    };
    NSApplication::sharedApplication(mtm).dockTile().setBadgeLabel(label.as_deref().map(NSString::from_str).as_deref());
}
