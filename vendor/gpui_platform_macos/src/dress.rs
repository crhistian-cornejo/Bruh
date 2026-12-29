//! Bruh: the app draws its own pointer. The cursor stays the system's, so it is as quick as always and asks for no frame of the
//! window: only its picture is another. The same few names are in gpui_platform_windows.
use gpui::CursorStyle;
use objc2::{MainThreadMarker, msg_send, runtime::AnyObject};
use objc2_app_kit::{NSApplication, NSCursor, NSEvent, NSWindow};
use std::{cell::Cell, ffi::c_void, ptr::null_mut};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Left,
    Right,
}

#[derive(Clone, Copy)]
pub struct Dress {
    /// The pointer of the window in front is now of this style.
    pub told: fn(CursorStyle),
    /// A mouse button went down, or came up.
    pub pressed: fn(Button, bool),
    /// The pointer moved inside a window of the app (in logical points).
    pub moved: fn(f32, f32),
    /// Vertical scroll delta inside a window of the app.
    pub scrolled: fn(f32),
    /// External files entered or left a drag over a window of the app.
    pub file_drag: fn(bool),
    /// The `NSCursor` for a style, which has to live as long as the app. Null leaves the system's.
    pub cut: fn(CursorStyle) -> *mut c_void,
}
thread_local! {
    static WORN: Cell<Option<Dress>> = const { Cell::new(None) };
    static STYLE: Cell<CursorStyle> = const { Cell::new(CursorStyle::Arrow) };
    static LAST: Cell<*mut AnyObject> = const { Cell::new(null_mut()) };
}

/// Puts it on, or gives the system's back. On the main thread, as all of this.
pub fn wear(dress: Option<Dress>) {
    WORN.set(dress);
    again();
}
/// The picture of the pointer changed: it is asked for now, without waiting for the mouse to move.
pub fn again() {
    // SAFETY: on the main thread, and every cursor given lives as long as the app.
    unsafe {
        let now = objc2::rc::Retained::as_ptr(&NSCursor::currentCursor()).cast_mut().cast::<AnyObject>();
        let style = STYLE.get();
        // Out of the windows, over another app or over a web page inside, the pointer is not ours to change.
        let ours = (now == LAST.get() || now == crate::window::native_cursor(style)) && inside();
        let next = cursor(style);
        if ours && now != next {
            let _: () = msg_send![next, set];
        }
        crate::window::invalidate_active_window_cursor();
    }
}
/// Whether the mouse is over a window of the app that takes it. It leaves in the middle of a change, and the change goes on.
pub fn inside() -> bool {
    let Some(main) = MainThreadMarker::new() else { return false };
    let number = NSWindow::windowNumberAtPoint_belowWindowWithWindowNumber(NSEvent::mouseLocation(), 0, main);
    NSApplication::sharedApplication(main).windowWithWindowNumber(number).is_some()
}
/// Whether the left button is down, whoever was told.
pub fn held() -> bool {
    NSEvent::pressedMouseButtons() & 1 == 1
}
/// Whether the right button is down, whoever was told.
pub fn held_right() -> bool {
    NSEvent::pressedMouseButtons() & 2 == 2
}
pub(crate) fn told(style: CursorStyle) {
    if STYLE.replace(style) != style && let Some(dress) = WORN.get() {
        (dress.told)(style);
    }
}
pub(crate) fn pressed(button: Button, down: bool) {
    if let Some(dress) = WORN.get() {
        (dress.pressed)(button, down);
    }
}
pub(crate) fn moved(x: f32, y: f32) {
    if let Some(dress) = WORN.get() {
        (dress.moved)(x, y);
    }
}
pub(crate) fn scrolled(dy: f32) {
    if let Some(dress) = WORN.get() {
        (dress.scrolled)(dy);
    }
}
pub(crate) fn file_drag(on: bool) {
    if let Some(dress) = WORN.get() {
        (dress.file_drag)(on);
    }
}
/// # Safety
///
/// Must be called on the AppKit main thread.
pub(crate) unsafe fn cursor(style: CursorStyle) -> *mut AnyObject {
    let own = WORN.get().map_or(null_mut(), |dress| (dress.cut)(style)).cast::<AnyObject>();
    let cursor = if own.is_null() { unsafe { crate::window::native_cursor(style) } } else { own };
    if style == STYLE.get() {
        LAST.set(cursor);
    }
    cursor
}
