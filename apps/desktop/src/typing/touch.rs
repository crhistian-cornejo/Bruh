//! What the finger feels on the trackpad (`Touch` in `Feel.swift`). With a mouse, and on Windows, nothing happens.
#![allow(dead_code)]

/// Something falls into its place.
pub fn align() { tap(1) }
/// Something changes of level: a switch, a stop of a track, the end of the way.
pub fn click() { tap(2) }

#[cfg(target_os = "macos")]
fn tap(pattern: isize) {
    use objc2::{msg_send, runtime::{AnyClass, AnyObject}};
    // Only from the interface thread, which is where a hand is ever answered.
    unsafe {
        let Some(manager) = AnyClass::get(c"NSHapticFeedbackManager") else { return };
        let performer: *mut AnyObject = msg_send![manager, defaultPerformer];
        // NSHapticFeedbackPerformanceTimeNow is 1.
        if !performer.is_null() { let _: () = msg_send![performer, performFeedbackPattern: pattern, performanceTime: 1usize]; }
    }
}
#[cfg(windows)]
fn tap(_: isize) {}
#[cfg(not(any(target_os = "macos", windows)))]
fn tap(_: isize) {}
