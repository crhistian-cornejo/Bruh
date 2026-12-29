//! Bruh: how big everything in a window is drawn, as in gpui_platform_macos. The window keeps its size on the screen and GPUI is told
//! of a denser one. `scale_factor` already has the zoom in it, so what is inside the window needs nothing else; where the window
//! is on the screen is counted with `screen_scale`, which does not.
use gpui::DevicePixels;
use std::{ffi::c_void, rc::Rc};

/// The zoom of this `HWND`, one of GPUI's. On the thread of the windows; it is done once GPUI has nothing of it borrowed.
pub fn set(window: *mut c_void, zoom: f32) {
    let Some(inner) = crate::window_from_hwnd(crate::HWND(window)) else { return };
    let this: Rc<_> = inner.clone();
    inner
        .executor
        .spawn(async move {
            let state = &this.state;
            let before = state.scale_factor.get();
            let after = state.screen_scale() * zoom;
            if this.destroyed.get() || state.zoom.replace(zoom) == zoom {
                return;
            }
            let device = state.logical_size.get().map(|side| DevicePixels((side.as_f32() * before).round() as i32));
            state.scale_factor.set(after);
            state.direct_manipulation.set_scale_factor(after);
            this.handle_size_change(device, after, false);
        })
        .detach();
}
