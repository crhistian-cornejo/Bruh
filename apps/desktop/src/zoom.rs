//! How big everything in the window of the chat is drawn, the small one and the big one: letters, icons and air alike. The window
//! keeps its size on the screen and what is in it is laid out again, as in a browser. It is done under GPUI (`zoom.rs` of each
//! platform), so nothing in here needs to know of it but what the system places by itself: a page, a phone, the arrow of the card.
use gpui::{Bounds, Pixels};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use wry::{Rect, WebView, dpi::{LogicalPosition, LogicalSize}};

/// Where it is kept, in percent.
pub const KEY: &str = "zoom";
pub const USUAL: u32 = 100;
pub const STEPS: [u32; 7] = [75, 80, 90, USUAL, 110, 125, 150];
static NOW: AtomicU32 = AtomicU32::new(USUAL);

/// The step nearest to what was kept: a file written by hand, or by another version, never leaves the window out of reach.
pub fn step(kept: f64) -> u32 { STEPS.into_iter().min_by(|a, b| (*a as f64 - kept).abs().total_cmp(&(*b as f64 - kept).abs())).unwrap_or(USUAL) }
pub fn percent() -> u32 { NOW.load(Relaxed) }
/// How many points of the screen a pixel of the window is.
pub fn now() -> f32 { percent() as f32 / 100.0 }
pub fn choose(kept: f64) { NOW.store(step(kept), Relaxed); }
/// Gives it to the window, which draws itself again.
pub fn wear(n: crate::float::Native) {
    #[cfg(target_os = "macos")]
    if let Some(window) = std::ptr::NonNull::new(n.raw() as *mut std::ffi::c_void) { gpui_platform_macos::zoom::set(window, now()); }
    #[cfg(windows)]
    gpui_platform_windows::zoom::set(n.raw() as *mut std::ffi::c_void, now());
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = n;
}
/// A place in the window as the system counts it.
pub fn points(at: Bounds<Pixels>) -> [f64; 4] { [at.origin.x, at.origin.y, at.size.width, at.size.height].map(|v| (f32::from(v) * now()) as f64) }
pub fn rect(at: Bounds<Pixels>) -> Rect { let [x, y, w, h] = points(at); Rect { position: LogicalPosition::new(x, y).into(), size: LogicalSize::new(w, h).into() } }
/// Puts a page there, with its letters as big as the ones around it.
pub fn seat(view: &WebView, at: Bounds<Pixels>) { let _ = view.zoom(now() as f64); let _ = view.set_bounds(rect(at)); }

#[cfg(test)]
mod tests {
    use super::{STEPS, step};
    #[test]
    fn what_was_kept_is_always_a_step_in_reach() {
        for s in STEPS { assert_eq!(step(s as f64), s); }
        assert_eq!((step(0.0), step(1000.0), step(103.0)), (75, 150, 100));
        assert_eq!((STEPS[0], STEPS[STEPS.len() - 1]), (75, 150));
    }
}
