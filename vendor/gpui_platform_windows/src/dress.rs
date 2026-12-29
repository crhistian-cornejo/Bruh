//! Bruh: the app draws its own pointer, as in gpui_platform_macos. The window keeps the system's cursor to tell one style from
//! another, and what is worn is changed only when it is given to `SetCursor`.
use gpui::CursorStyle;
use std::{cell::Cell, ffi::c_void, ptr::null_mut};
use windows::Win32::{
    Foundation::POINT,
    System::Threading::GetCurrentThreadId,
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, GetCapture, VK_LBUTTON, VK_RBUTTON},
        WindowsAndMessaging::{
            GetCursor, GetCursorPos, GetSystemMetrics, GetWindowThreadProcessId, HCURSOR,
            SM_SWAPBUTTON, SetCursor, WindowFromPoint,
        },
    },
};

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
    /// The `HCURSOR` for a style, which has to live as long as the app. Null leaves the system's.
    pub cut: fn(CursorStyle) -> *mut c_void,
}
thread_local! {
    static WORN: Cell<Option<Dress>> = const { Cell::new(None) };
    static STYLE: Cell<CursorStyle> = const { Cell::new(CursorStyle::Arrow) };
    static LAST: Cell<*mut c_void> = const { Cell::new(null_mut()) };
}

/// Puts it on, or gives the system's back. On the thread of the windows, as all of this.
pub fn wear(dress: Option<Dress>) {
    WORN.set(dress);
    again();
}
/// The picture of the pointer changed: it is asked for now, without waiting for the mouse to move.
pub fn again() {
    let system = crate::load_cursor(STYLE.get());
    // SAFETY: both only ask and set the cursor of this thread, and every one given lives as long as the app.
    let now = unsafe { GetCursor() }.0;
    // Hidden, out of the windows or over a web page inside, the pointer is not ours to change.
    if !now.is_null() && (now == LAST.get() || system.is_some_and(|s| s.0 == now)) && inside() {
        let next = worn(system);
        if next.is_some_and(|n| n.0 != now) {
            unsafe { SetCursor(next) };
        }
    }
}
/// Whether the mouse is over a window of this thread, or held by one. It leaves in the middle of a change, and the change goes on.
pub fn inside() -> bool {
    let mut at = POINT::default();
    // SAFETY: they only ask, and the point is written in a variable of ours.
    unsafe {
        !GetCapture().is_invalid()
            || GetCursorPos(&mut at).is_ok() && GetWindowThreadProcessId(WindowFromPoint(at), None) == GetCurrentThreadId()
    }
}
/// Whether the primary (left) button is down, whoever was told.
pub fn held() -> bool {
    let key = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { VK_RBUTTON } else { VK_LBUTTON };
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}
/// Whether the secondary (right) button is down, whoever was told.
pub fn held_right() -> bool {
    let key = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { VK_LBUTTON } else { VK_RBUTTON };
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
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
/// What goes on the screen for the cursor the window has. None is a hidden one, and stays so.
pub(crate) fn worn(system: Option<HCURSOR>) -> Option<HCURSOR> {
    let system = system?;
    let own = WORN.get().map_or(null_mut(), |dress| (dress.cut)(STYLE.get()));
    let cursor = if own.is_null() { system } else { HCURSOR(own) };
    LAST.set(cursor.0);
    Some(cursor)
}
