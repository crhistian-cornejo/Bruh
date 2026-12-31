//! His icon in the Dock of the Mac is always the one of the system (`AppIcon.icon`), which follows light, dark, clear and tinted by
//! itself. The only thing of ours is the number of what waits for the user.
use crate::room::Room;
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use objc2_foundation::NSString;

/// The number that is shown now.
#[derive(Default)]
pub struct State { asks: usize }

pub fn changed(room: &mut Room) {
    let asks = room.desk.read(|s| s.approvals.len());
    if std::mem::replace(&mut room.parts.dock.asks, asks) == asks { return; }
    let Some(mtm) = MainThreadMarker::new() else { return };
    NSApplication::sharedApplication(mtm).dockTile().setBadgeLabel((asks > 0).then(|| NSString::from_str(&asks.to_string())).as_deref());
}
