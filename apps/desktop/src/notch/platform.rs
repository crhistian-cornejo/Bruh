//! Where the notch sits on each system, and the window settings GPUI does not offer. On the Mac it reads the camera housing from
//! `NSScreen`, raises a panel without a title bar over the menu bar on every Space and places it in AppKit's coordinates. On Windows
//! it is a topmost tool window that never takes the keyboard, moved with `SetWindowPos`. Adapted from monoBOT's `notch/platform.rs` (MIT).
use super::rules::{Contour, Frame, Screen};
use gpui::*;

/// A screen the notch can be on.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub screen: Screen,
    /// Its top left in GPUI's coordinates.
    pub origin: Point<Pixels>,
    pub id: Option<DisplayId>,
    pub uuid: String,
    pub primary: bool,
    /// AppKit's frame of the screen, from the bottom left.
    #[cfg(target_os = "macos")]
    pub native: Option<(f64, f64, f64, f64)>,
}

fn plain(display: &dyn PlatformDisplay, primary: bool) -> Display {
    let bounds = display.bounds();
    Display {
        screen: Screen { width: f32::from(bounds.size.width), ..Screen::default() }, origin: bounds.origin, id: Some(display.id()),
        uuid: display.uuid().map(|u| u.to_string()).unwrap_or_default(), primary,
        #[cfg(target_os = "macos")]
        native: None,
    }
}
/// Every screen, the main one first.
pub fn displays(cx: &App) -> Vec<Display> {
    let primary = cx.primary_display().map(|d| d.id());
    let mut all: Vec<Display> = cx.displays().iter().map(|d| { let found = plain(&**d, Some(d.id()) == primary); #[cfg(target_os = "macos")] let found = mac::measure(found); found }).collect();
    all.sort_by_key(|d| !d.primary);
    all
}
/// The one the user chose, else the one with a camera, else the main one.
pub fn chosen(cx: &App, wanted: &str) -> Display {
    let all = displays(cx);
    all.iter().find(|d| d.uuid == wanted).or_else(|| all.iter().find(|d| super::rules::camera(&d.screen).is_some())).or_else(|| all.first()).cloned().unwrap_or_else(|| Display {
        screen: Screen { width: 1440.0, ..Screen::default() }, origin: point(px(0.0), px(0.0)), id: None, uuid: String::new(), primary: true,
        #[cfg(target_os = "macos")]
        native: None,
    })
}
/// Whether the system said how it is. While a screen comes or goes there is a moment in which AppKit does not know it yet.
#[cfg(target_os = "macos")]
pub fn measured(display: &Display) -> bool { display.native.is_some() }
#[cfg(not(target_os = "macos"))]
pub fn measured(display: &Display) -> bool { display.id.is_some() }
/// A point of AppKit's as one of this screen, from its top left; `None` on another screen.
#[cfg(target_os = "macos")]
pub fn on_screen(display: &Display, (x, y): (f64, f64)) -> Option<(f32, f32)> {
    let (left, low, wide, tall) = display.native?;
    (x >= left && x <= left + wide && y >= low && y <= low + tall + 1.0).then(|| ((x - left) as f32, (low + tall - y) as f32))
}
#[cfg(not(target_os = "macos"))]
pub fn on_screen(_: &Display, _: (f64, f64)) -> Option<(f32, f32)> { None }
/// The window's own settings, once, as soon as it exists.
pub fn style(window: &Window) {
    #[cfg(target_os = "macos")]
    mac::style(window);
    #[cfg(windows)]
    win::style(window);
}
/// Moves and sizes the window to `frame`, from the screen's top left.
pub fn place(window: &mut Window, cx: &mut App, display: &Display, frame: Frame) {
    #[cfg(target_os = "macos")]
    mac::place(window, cx, display, frame);
    #[cfg(windows)]
    win::place(window, cx, display, frame);
    #[cfg(not(any(target_os = "macos", windows)))]
    { let _ = (cx, display); window.resize(size(px(frame.width), px(frame.height))); }
}

#[cfg(target_os = "macos")]
pub use mac::{PointerWatch, Responsive, back_to_front, browsing_spaces, responsive, watch_files, watch_pointer};
#[cfg(not(target_os = "macos"))]
pub fn browsing_spaces() -> bool { false }
/// Elsewhere the notch only knows of files once they are over it.
#[cfg(not(target_os = "macos"))]
pub struct FileWatch;
#[cfg(target_os = "macos")]
pub use mac::FileWatch;
#[cfg(not(target_os = "macos"))]
pub fn watch_files(_: futures::channel::mpsc::UnboundedSender<Option<(f64, f64)>>) -> Option<FileWatch> { None }
#[cfg(not(target_os = "macos"))]
pub fn back_to_front() {}
/// Windows tells its windows where the pointer is even while another app is in front, so nothing has to be watched.
#[cfg(not(target_os = "macos"))]
pub struct PointerWatch;
#[cfg(not(target_os = "macos"))]
impl PointerWatch {
    pub fn inside(&self) -> bool { false }
    pub fn set_area(&self, _: Option<(Frame, Contour)>, _: bool) {}
}
#[cfg(not(target_os = "macos"))]
pub fn watch_pointer(_: &Window, _: futures::channel::mpsc::UnboundedSender<bool>) -> Option<PointerWatch> { None }
#[cfg(not(target_os = "macos"))]
pub struct Responsive;
#[cfg(not(target_os = "macos"))]
pub fn responsive() -> Option<Responsive> { None }

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use objc2::{MainThreadMarker, msg_send, rc::Retained, runtime::{AnyObject, NSObjectProtocol, ProtocolObject}};
    use objc2_app_kit::{NSApplicationActivationOptions, NSEvent, NSEventMask, NSPasteboard, NSPasteboardNameDrag, NSPasteboardTypeFileURL, NSRunningApplication, NSWorkspace, NSScreen, NSView, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask};
    use objc2_foundation::{NSActivityOptions, NSPoint, NSProcessInfo, NSRect, NSSize, NSString};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::{cell::{Cell, RefCell}, ptr::NonNull, rc::Rc};

    thread_local! {
        /// Who was in front when the files began to move.
        static FRONT: RefCell<Option<Retained<NSRunningApplication>>> = const { RefCell::new(None) };
    }
    /// Gives the front back to it. Dragged from Bruh itself, there is nobody to give it to.
    pub fn back_to_front() {
        if let Some(app) = FRONT.take() { app.activateWithOptions(NSApplicationActivationOptions::empty()); }
    }
    /// Follows files dragged in other apps: where they are, in AppKit's coordinates, and `None` once they are let go. It looks at
    /// whether there are files and never at which. Without a drag nothing here runs but one comparison for each press.
    pub fn watch_files(told: futures::channel::mpsc::UnboundedSender<Option<(f64, f64)>>) -> Option<FileWatch> {
        // SAFETY: a constant of AppKit.
        let board = NSPasteboard::pasteboardWithName(unsafe { NSPasteboardNameDrag });
        // What the pasteboard said when the button went down, and whether this drag has files once it is known.
        let (before, files) = (Cell::new(board.changeCount()), Cell::new(None::<bool>));
        let mask = NSEventMask::LeftMouseDown | NSEventMask::LeftMouseDragged | NSEventMask::LeftMouseUp;
        let heard = block2::RcBlock::new(move |event: NonNull<NSEvent>| {
            // SAFETY: AppKit lends the event for the length of the call.
            let kind = unsafe { event.as_ref() }.r#type();
            if kind == objc2_app_kit::NSEventType::LeftMouseDragged {
                if files.get().is_none() && board.changeCount() != before.get() {
                    // SAFETY: a constant of AppKit.
                    let has = board.types().is_some_and(|t| t.containsObject(unsafe { NSPasteboardTypeFileURL }));
                    files.set(Some(has));
                    if has { FRONT.set(NSWorkspace::sharedWorkspace().frontmostApplication()); }
                }
                if files.get() == Some(true) { let at = NSEvent::mouseLocation(); let _ = told.unbounded_send(Some((at.x, at.y))); }
            } else {
                before.set(board.changeCount());
                if files.take() == Some(true) { let _ = told.unbounded_send(None); }
            }
        });
        NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &heard).map(FileWatch)
    }
    pub struct FileWatch(Retained<AnyObject>);
    impl Drop for FileWatch {
        // SAFETY: it came from NSEvent's monitor method.
        fn drop(&mut self) { unsafe { NSEvent::removeMonitor(&self.0) }; }
    }

    /// Over the menu bar and its menus, as the hardware notch is.
    const LEVEL: isize = 24 + 3;

    /// Mission Control has a Spaces bar. Its shield alone also appears in App Exposé.
    /// During a sideways slide the Dock copies stationary panels and the window server
    /// shows the menu bars of adjacent desktops together, even on a single display.
    fn spaces_visible(screens: usize, windows: impl Iterator<Item = (String, isize)>) -> bool {
        let mut bars = 0;
        for (owner, layer) in windows {
            match (owner.as_str(), layer) {
                ("WindowManager" | "Dock", 14) | ("Dock", LEVEL) => return true,
                ("Window Server", 24) => {
                    bars += 1;
                    if bars > screens { return true; }
                }
                _ => {}
            }
        }
        false
    }

    /// Only on entry and when the opening delay expires. No window titles or pixels needed.
    pub fn browsing_spaces() -> bool {
        use objc2_foundation::{NSArray, NSDictionary, NSNumber, ns_string};
        #[link(name = "CoreGraphics", kind = "framework")]
        unsafe extern "C" { fn CGWindowListCopyWindowInfo(option: u32, window: u32) -> *mut AnyObject; }
        let Some(mtm) = MainThreadMarker::new() else { return false };
        // SAFETY: on-screen windows only. The copied CFArray of CFDictionary is toll-free
        // bridged to NSArray of NSDictionary and transfers one retain to the caller.
        let list = unsafe { Retained::<NSArray<NSDictionary<NSString, AnyObject>>>::from_raw(CGWindowListCopyWindowInfo(1, 0).cast()) };
        let Some(list) = list else { return false };
        spaces_visible(NSScreen::screens(mtm).count(), list.iter().filter_map(|row| {
            let layer = row.objectForKey(ns_string!("kCGWindowLayer"))?.downcast::<NSNumber>().ok()?.integerValue();
            if !matches!(layer, 14 | 24 | LEVEL) { return None; }
            let owner = row.objectForKey(ns_string!("kCGWindowOwnerName"))?.downcast::<NSString>().ok()?;
            Some((owner.to_string(), layer))
        }))
    }

    #[cfg(test)]
    mod tests {
        use super::{LEVEL, spaces_visible};

        #[test]
        fn only_the_spaces_bar_or_a_desktop_slide_blocks_hover() {
            let showing = |screens, windows: &[(&str, isize)]| spaces_visible(screens, windows.iter().map(|&(owner, layer)| (owner.to_owned(), layer)));
            assert!(showing(1, &[("WindowManager", 14)]));
            assert!(showing(1, &[("Dock", 14)]));
            assert!(showing(1, &[("Dock", LEVEL)]));
            let bars = [("Window Server", 24), ("Window Server", 24)];
            assert!(showing(1, &bars));
            assert!(!showing(2, &bars));
            assert!(!showing(1, &[("Dock", 20), ("WindowManager", 19), ("Window Server", 24), ("Bruh", LEVEL), ("Other", 14)]));
            assert!(!showing(1, &[]));
        }
    }

    fn view(window: &Window) -> Option<*mut AnyObject> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
        Some(handle.ns_view.as_ptr() as *mut AnyObject)
    }
    fn ns_window(window: &Window) -> Option<Retained<NSWindow>> {
        // SAFETY: GPUI's AppKit handle points at its live content view, on the thread of the interface.
        unsafe { &*view(window)?.cast::<NSView>() }.window()
    }
    /// What AppKit knows of the screen: its camera housing and its menu bar.
    pub(super) fn measure(mut display: Display) -> Display {
        let (Some(mtm), Some(id)) = (MainThreadMarker::new(), display.id) else { return display };
        let screens = NSScreen::screens(mtm);
        let number = |screen: &NSScreen| -> u64 {
            let found = screen.deviceDescription().objectForKey(&NSString::from_str("NSScreenNumber"));
            // SAFETY: that entry is an NSNumber with the display's id.
            found.map(|n| unsafe { let id: u32 = msg_send![&*n, unsignedIntValue]; id as u64 }).unwrap_or(0)
        };
        let Some(screen) = screens.iter().find(|s| number(s) == u64::from(id)) else { return display };
        let (frame, visible) = (screen.frame(), screen.visibleFrame());
        let top = frame.origin.y + frame.size.height;
        let safe = screen.safeAreaInsets().top;
        let (left, right) = if safe > 0.0 { (screen.auxiliaryTopLeftArea().size.width, screen.auxiliaryTopRightArea().size.width) } else { (0.0, 0.0) };
        display.screen = Screen { width: frame.size.width as f32, safe_top: safe as f32, left_area: left as f32, right_area: right as f32, menu_bar: (top - (visible.origin.y + visible.size.height)).max(0.0) as f32 };
        display.native = Some((frame.origin.x, frame.origin.y, frame.size.width, frame.size.height));
        display
    }
    /// No title bar, no shadow, above the menu bar on every Space and over full-screen apps, out of Mission Control and the window
    /// cycle, and without the keyboard unless a field asks for it.
    pub(super) fn style(window: &Window) {
        let Some(panel) = ns_window(window) else { return };
        panel.setStyleMask(panel.styleMask() & !(NSWindowStyleMask::Titled | NSWindowStyleMask::FullSizeContentView | NSWindowStyleMask::Resizable));
        panel.setHasShadow(false);
        // SAFETY: both take a BOOL; GPUI's PopUp is an NSPanel.
        unsafe {
            let _: () = msg_send![&*panel, setRestorable: false];
            let _: () = msg_send![&*panel, setBecomesKeyOnlyIfNeeded: true];
            // A resized layer is drawn inside AppKit's transaction: with two drawables both still held, that draw waited up to
            // a second for one to come back. A third is always free.
            if let Some(view) = view(window) {
                let layer: *mut AnyObject = msg_send![view, layer];
                if !layer.is_null() { let _: () = msg_send![layer, setMaximumDrawableCount: 3usize]; }
            }
        }
        panel.setLevel(LEVEL);
        panel.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::IgnoresCycle);
    }
    pub(super) fn place(window: &mut Window, cx: &mut App, display: &Display, frame: Frame) {
        let (Some(panel), Some((x, y, _, height))) = (ns_window(window), display.native) else { window.resize(size(px(frame.width), px(frame.height))); return };
        // AppKit counts from the screen's bottom left. A borderless window is never pushed below the menu bar.
        let rect = NSRect::new(NSPoint::new(x + f64::from(frame.x), y + height - f64::from(frame.y) - f64::from(frame.height)), NSSize::new(f64::from(frame.width), f64::from(frame.height)));
        panel.setFrame_display(rect, true);
        window.bounds_changed(cx);
    }

    /// AppKit sends no hover to a panel while another app is in front.
    /// Use the actual outline, including the corners, for click-through.
    pub fn watch_pointer(window: &Window, hovered: futures::channel::mpsc::UnboundedSender<bool>) -> Option<PointerWatch> {
        let panel = ns_window(window)?;
        let ignore = panel.clone();
        ignore.setIgnoresMouseEvents(true);
        let areas: Rc<Cell<Option<(Frame, Contour)>>> = Rc::new(Cell::new(None));
        let inner = areas.clone();
        let probe: Rc<dyn Fn() -> bool> = Rc::new(move || {
            let (pointer, frame) = (NSEvent::mouseLocation(), panel.frame());
            let (x, y) = (pointer.x - frame.origin.x, frame.origin.y + frame.size.height - pointer.y);
            inner.get().is_some_and(|(area, contour)| contour.contains(area, x as f32, y as f32))
        });
        let was = Cell::new((false, false));
        // Keep receiving the button-up even when a drag leaves the outline.
        let dragging = Rc::new(Cell::new(false));
        let check = {
            let (probe, held) = (probe.clone(), dragging.clone());
            Rc::new(move || {
                let now = (probe(), held.get());
                let old = was.replace(now);
                if now != old { ignore.setIgnoresMouseEvents(!now.0 && !now.1); }
                if now.0 != old.0 { let _ = hovered.unbounded_send(now.0); }
            })
        };
        let mask = NSEventMask::MouseMoved | NSEventMask::LeftMouseDragged;
        let (outside, look) = (check.clone(), check.clone());
        let global = block2::RcBlock::new(move |_: NonNull<NSEvent>| outside());
        let local = block2::RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent { check(); event.as_ptr() });
        let mut monitors = Vec::new();
        monitors.extend(NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global));
        // SAFETY: the handler hands every event back unchanged.
        monitors.extend(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) });
        Some(PointerWatch { monitors, probe, areas, dragging, look })
    }
    pub struct PointerWatch { monitors: Vec<Retained<AnyObject>>, probe: Rc<dyn Fn() -> bool>, areas: Rc<Cell<Option<(Frame, Contour)>>>, dragging: Rc<Cell<bool>>, look: Rc<dyn Fn()> }
    impl PointerWatch {
        /// Whether it is on the notch.
        pub fn inside(&self) -> bool { (self.probe)() }
        pub fn set_area(&self, new: Option<(Frame, Contour)>, dragging: bool) {
            // It may have moved from under a pointer that rests.
            let held = self.dragging.replace(dragging);
            if self.areas.replace(new) != new || held != dragging { (self.look)(); }
        }
    }
    impl Drop for PointerWatch {
        fn drop(&mut self) {
            // SAFETY: each one came from NSEvent's monitor methods.
            for monitor in &self.monitors { unsafe { NSEvent::removeMonitor(monitor) }; }
        }
    }
    /// Keeps the app out of App Nap while the notch is in use: an inactive app's timers and frames are otherwise held back.
    pub struct Responsive(Retained<ProtocolObject<dyn NSObjectProtocol>>);
    impl Drop for Responsive {
        // SAFETY: the activity came from this process's beginActivity.
        fn drop(&mut self) { unsafe { NSProcessInfo::processInfo().endActivity(&self.0) }; }
    }
    pub fn responsive() -> Option<Responsive> {
        let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep | NSActivityOptions::LatencyCritical;
        Some(Responsive(NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &NSString::from_str("The notch is in use"))))
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::{ffi::c_void, sync::atomic::{AtomicIsize, Ordering}};
    use windows_sys::Win32::{
        Foundation::HWND,
        Graphics::Dwm::DwmSetWindowAttribute,
        UI::{Accessibility::{HWINEVENTHOOK, SetWinEventHook}, WindowsAndMessaging::*},
    };

    static NOTCH: AtomicIsize = AtomicIsize::new(0);

    fn hwnd(window: &Window) -> Option<HWND> {
        let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
        Some(handle.hwnd.get() as HWND)
    }
    /// The taskbar and other topmost windows come forward on top of it: it goes back up.
    unsafe extern "system" fn raise(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
        let ours = NOTCH.load(Ordering::Relaxed);
        // SAFETY: a plain call; a window that is gone only makes it fail.
        if ours != 0 { unsafe { SetWindowPos(ours as HWND, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) }; }
    }
    pub(super) fn style(window: &Window) {
        let Some(window) = hwnd(window) else { return };
        let attribute = |what: u32, value: u32| {
            // SAFETY: a live window and a value of the size it says.
            unsafe { DwmSetWindowAttribute(window, what, (&value as *const u32).cast::<c_void>(), 4) };
        };
        // Square, with no border and nothing drawn by the system around it.
        attribute(33, 1);
        attribute(34, 0xFFFF_FFFE);
        attribute(2, 1);
        // SAFETY: a live window of this thread.
        unsafe {
            let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
            SetWindowLongPtrW(window, GWL_EXSTYLE, style | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize);
            if NOTCH.swap(window as isize, Ordering::Relaxed) == 0 {
                // EVENT_SYSTEM_FOREGROUND, delivered out of context.
                SetWinEventHook(3, 3, std::ptr::null_mut(), Some(raise), 0, 0, 0);
            }
        }
    }
    pub(super) fn place(window: &mut Window, cx: &mut App, display: &Display, frame: Frame) {
        let Some(own) = hwnd(window) else { return };
        let scale = window.scale_factor();
        let device = |v: f32| (v * scale).round() as i32;
        // SAFETY: a live window of this thread.
        unsafe { SetWindowPos(own, HWND_TOPMOST, device(f32::from(display.origin.x) + frame.x), device(f32::from(display.origin.y) + frame.y), device(frame.width), device(frame.height), SWP_NOACTIVATE | SWP_NOOWNERZORDER) };
        window.bounds_changed(cx);
    }
}
