//! Bruh: how big everything in a window is drawn. The window keeps its size on the screen: inside, a logical pixel is `zoom` points,
//! so GPUI is told of a smaller (or larger) window with a denser screen, and draws letters and lines sharp at their new size. What
//! AppKit is told, or tells, is always in points. The same function is in gpui_platform_windows.
use gpui::{Pixels, PlatformInput, Point, ScrollDelta};
use objc2::runtime::AnyObject;
use std::{ffi::c_void, ptr::NonNull};

/// The zoom of the window of this `NSView`, one of GPUI's. On the main thread; it is done once GPUI has nothing of it borrowed.
pub fn set(view: NonNull<c_void>, zoom: f32) {
    crate::window::set_zoom(unsafe { view.cast::<AnyObject>().as_ref() }, zoom);
}

/// What the mouse did, from points to the logical pixels of the window. What is scrolled goes with the fingers, whatever the zoom.
pub(crate) fn input(mut input: PlatformInput, zoom: f32) -> PlatformInput {
    if zoom == 1.0 {
        return input;
    }
    let shrink = |at: &mut Point<Pixels>| *at = at.map(|v| v / zoom);
    match &mut input {
        PlatformInput::MouseDown(e) => shrink(&mut e.position),
        PlatformInput::MouseUp(e) => shrink(&mut e.position),
        PlatformInput::MousePressure(e) => shrink(&mut e.position),
        PlatformInput::MouseMove(e) => shrink(&mut e.position),
        PlatformInput::MouseExited(e) => shrink(&mut e.position),
        PlatformInput::Pinch(e) => shrink(&mut e.position),
        PlatformInput::Scroll(e) => {
            shrink(&mut e.position);
            if let ScrollDelta::Pixels(delta) = &mut e.delta {
                shrink(delta);
            }
        }
        _ => {}
    }
    input
}

#[cfg(test)]
mod tests {
    use super::input;
    use gpui::{MouseMoveEvent, PlatformInput, ScrollDelta, ScrollEvent, point, px};
    #[test]
    fn the_mouse_and_the_fingers_are_told_in_the_pixels_of_the_window() {
        let moved = PlatformInput::MouseMove(MouseMoveEvent { position: point(px(300.0), px(150.0)), ..Default::default() });
        let PlatformInput::MouseMove(e) = input(moved, 1.5) else { unreachable!() };
        assert_eq!(e.position, point(px(200.0), px(100.0)));
        let turn = |delta| PlatformInput::Scroll(ScrollEvent { position: point(px(75.0), px(0.0)), delta, ..Default::default() });
        let PlatformInput::Scroll(e) = input(turn(ScrollDelta::Pixels(point(px(0.0), px(30.0)))), 0.75) else { unreachable!() };
        assert_eq!((e.position.x, e.delta.pixel_delta(px(1.0)).y), (px(100.0), px(40.0)));
        // Lines are lines at any size.
        let PlatformInput::Scroll(e) = input(turn(ScrollDelta::Lines(point(0.0, 3.0))), 0.75) else { unreachable!() };
        assert!(matches!(e.delta, ScrollDelta::Lines(p) if p.y == 3.0));
    }
}
