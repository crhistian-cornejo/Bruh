//! Bruh: a picture of what a window shows, as GPUI draws it. It asks the system for nothing, so it needs no permission to look at
//! the screen; what is not of GPUI, such as a page of the browser, is not in it.
use image::RgbaImage;
use objc2::runtime::AnyObject;
use std::{cell::RefCell, ffi::c_void, ptr::NonNull};

pub(crate) type Done = Box<dyn FnOnce(RgbaImage)>;
thread_local! { static ASKED: RefCell<Option<(usize, Done)>> = const { RefCell::new(None) }; }

/// The next drawing of this `NSWindow` is given to `done`, on the main thread. A second request takes the place of the first.
pub fn next(window: NonNull<c_void>, done: impl FnOnce(RgbaImage) + 'static) {
    ASKED.with(|asked| *asked.borrow_mut() = Some((window.as_ptr() as usize, Box::new(done))));
}
/// Who waits for a picture of this window, once.
pub(crate) fn asked(window: *mut AnyObject) -> Option<Done> {
    ASKED.with(|asked| asked.borrow_mut().take_if(|(wanted, _)| *wanted == window as usize)).map(|(_, done)| done)
}
/// Gives a picture made elsewhere to who waits for one of this window.
pub fn hand(window: NonNull<c_void>, picture: RgbaImage) {
    if let Some(done) = asked(window.as_ptr().cast()) { done(picture) }
}
