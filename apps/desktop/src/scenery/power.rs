//! Whether the computer asks to spend little: on low battery saver, or hot. What moves for its own sake stops then.
use std::{cell::Cell, time::{Duration, Instant}};

/// Asked many times a second: the system is only asked every few.
pub fn saving() -> bool {
    thread_local!(static LAST: Cell<Option<(Instant, bool)>> = const { Cell::new(None) });
    LAST.with(|last| match last.get() {
        Some((when, answer)) if when.elapsed() < Duration::from_secs(5) => answer,
        _ => { let answer = ask(); last.set(Some((Instant::now(), answer))); answer }
    })
}

/// How long without a hand on the computer until what moves for its own sake sits still.
const REST: f64 = 30.0;
/// Whether nobody has touched the computer for a while: there is nobody to move for. Not for what says that something is at work.
pub fn resting() -> bool {
    #[cfg(feature = "puppet")]
    if let Some(told) = std::env::var_os("BRUH_REST") { return told == "1"; }
    crate::float::idle() > REST
}

#[cfg(target_os = "macos")]
fn ask() -> bool {
    use objc2::{class, msg_send, runtime::{AnyObject, Bool}};
    // SAFETY: NSProcessInfo is always there, and both are plain readings of it.
    unsafe {
        let info: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
        let low: Bool = msg_send![info, isLowPowerModeEnabled];
        let heat: isize = msg_send![info, thermalState];
        // 2 is serious and 3 is critical.
        low.as_bool() || heat >= 2
    }
}

#[cfg(windows)]
fn ask() -> bool {
    #[repr(C)]
    #[derive(Default)]
    struct Status { line: u8, battery: u8, percent: u8, saver: u8, left: u32, full: u32 }
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetSystemPowerStatus(status: *mut Status) -> i32; }
    let mut status = Status::default();
    // SAFETY: it only fills the struct it is given, which has the layout of SYSTEM_POWER_STATUS.
    let done = unsafe { GetSystemPowerStatus(&mut status) };
    done != 0 && status.saver == 1
}

#[cfg(not(any(target_os = "macos", windows)))]
fn ask() -> bool { false }

#[cfg(test)]
mod tests {
    #[test]
    fn it_can_be_asked() { let _ = super::ask(); }
}
