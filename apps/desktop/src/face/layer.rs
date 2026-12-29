//! Him straight into a layer of its own in the window, under what GPUI draws (Mac). CoreAnimation composites the IOSurface as it
//! is, so a new picture of him costs the window nothing: no layout, no frame of GPUI nor tick of its display link.
use bruh_figure::{Buffer, io_surface};
use gpui::Window;
use objc2::{class, msg_send, rc::{Allocated, Retained}, runtime::AnyObject};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub struct Layer { host: Retained<AnyObject>, picture: Retained<AnyObject>, scale: f64, frame: NSRect }
// SAFETY: a CALayer may be changed from any thread inside a transaction, and only the drawing thread changes these.
unsafe impl Send for Layer {}

impl Layer {
    /// Filling the window, under the view of GPUI. Only on the thread of the interface.
    pub fn under(window: &Window) -> Option<Layer> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
        let view = handle.ns_view.as_ptr() as *mut AnyObject;
        // SAFETY: the view of a live window and the view that holds it; a layer set before `wantsLayer` is ours to change.
        unsafe {
            let content: *mut AnyObject = msg_send![view, superview];
            if content.is_null() { return None; }
            let bounds: NSRect = msg_send![content, bounds];
            let host: Retained<AnyObject> = msg_send![class!(CALayer), new];
            let picture: Retained<AnyObject> = msg_send![class!(CALayer), new];
            let _: () = msg_send![&*host, addSublayer: &*picture];
            let under: Allocated<AnyObject> = msg_send![class!(NSView), alloc];
            let under: Retained<AnyObject> = msg_send![under, initWithFrame: bounds];
            let _: () = msg_send![&*under, setLayer: &*host];
            let _: () = msg_send![&*under, setWantsLayer: true];
            // As wide and as tall as the window, whatever size it takes.
            let _: () = msg_send![&*under, setAutoresizingMask: 2usize | 16];
            let _: () = msg_send![content, addSubview: &*under, positioned: -1isize, relativeTo: std::ptr::null::<AnyObject>()];
            Some(Layer { host, picture, scale: window.scale_factor() as f64, frame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0)) })
        }
    }
    /// The picture of `size` pixels, at the top of the window, as wide as it and in its own proportions. `false` without IOSurface.
    pub fn show(&mut self, buffer: &Buffer, (width, height): (u32, u32)) -> bool {
        let Some(surface) = io_surface(buffer) else { return false };
        // SAFETY: an IOSurface is an object a layer takes as contents, and the buffer keeps it alive.
        unsafe {
            let _: () = msg_send![class!(CATransaction), begin];
            let _: () = msg_send![class!(CATransaction), setDisableActions: true];
            let whole: NSRect = msg_send![&*self.host, bounds];
            let tall = (whole.size.width * height as f64 / width as f64 * self.scale).round() / self.scale;
            let frame = NSRect::new(NSPoint::new(0.0, whole.size.height - tall + crate::float::cut(tall as f32, whole.size.height as f32) as f64), NSSize::new(whole.size.width, tall));
            if frame != self.frame { self.frame = frame; let _: () = msg_send![&*self.picture, setFrame: frame]; }
            let _: () = msg_send![&*self.picture, setContents: surface as *const AnyObject];
            let _: () = msg_send![class!(CATransaction), commit];
        }
        true
    }
    pub fn clear(&mut self) {
        // SAFETY: a layer of ours.
        unsafe {
            let _: () = msg_send![class!(CATransaction), begin];
            let _: () = msg_send![&*self.picture, setContents: std::ptr::null::<AnyObject>()];
            let _: () = msg_send![class!(CATransaction), commit];
        }
    }
}
