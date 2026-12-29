//! What GPUI does not do with a window: put it exactly somewhere, let clicks through it, keep it off the focus, and ask the
//! system where the pointer is even when no window of Bruh is under it. Screen units are points on the Mac and pixels on
//! Windows, both from the top left.
use super::place::{Rect, Screen};
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// An NSWindow or a HWND. Only for the thread of the interface.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Native(usize);
impl Native {
    /// The NSWindow or the HWND, for `Seat::over`.
    #[allow(dead_code)]
    pub fn raw(self) -> usize { self.0 }
}

#[cfg(target_os = "macos")]
mod system {
    use super::*;
    use objc2::{Encode, Encoding, class, msg_send, runtime::AnyObject};
    #[repr(C)] #[derive(Clone, Copy)] struct Point { x: f64, y: f64 }
    #[repr(C)] #[derive(Clone, Copy)] struct Size { w: f64, h: f64 }
    #[repr(C)] #[derive(Clone, Copy)] struct Frame { at: Point, size: Size }
    #[repr(C)] #[derive(Clone, Copy)] struct Insets { top: f64, left: f64, bottom: f64, right: f64 }
    // SAFETY: the layouts of CGPoint, CGSize, CGRect and NSEdgeInsets.
    unsafe impl Encode for Point { const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]); }
    unsafe impl Encode for Size { const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]); }
    unsafe impl Encode for Frame { const ENCODING: Encoding = Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]); }
    unsafe impl Encode for Insets { const ENCODING: Encoding = Encoding::Struct("NSEdgeInsets", &[f64::ENCODING, f64::ENCODING, f64::ENCODING, f64::ENCODING]); }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, kind: u32) -> f64;
        fn CGDisplayIsAsleep(display: u32) -> i32;
        fn CGMainDisplayID() -> u32;
        fn CGSessionCopyCurrentDictionary() -> *mut AnyObject;
        fn CFRelease(object: *const std::ffi::c_void);
    }

    fn screens_of() -> Vec<*mut AnyObject> {
        // SAFETY: AppKit, asked on the thread of the interface.
        unsafe {
            let all: *mut AnyObject = msg_send![class!(NSScreen), screens];
            let count: usize = msg_send![all, count];
            (0..count).map(|i| { let s: *mut AnyObject = msg_send![all, objectAtIndex: i]; s }).collect()
        }
    }
    /// The height of the first screen, from which Cocoa counts upwards.
    fn floor() -> f64 { screens_of().first().map(|s| { let f: Frame = unsafe { msg_send![*s, frame] }; f.size.h }).unwrap_or(0.0) }
    fn down(f: Frame, floor: f64) -> Rect { Rect { x: f.at.x as f32, y: (floor - f.at.y - f.size.h) as f32, w: f.size.w as f32, h: f.size.h as f32 } }

    pub fn native(window: &Window) -> Option<Native> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
        let view = handle.ns_view.as_ptr() as *mut AnyObject;
        // SAFETY: GPUI gives the view of a window that is alive.
        let host: *mut AnyObject = unsafe { msg_send![view, window] };
        (!host.is_null()).then_some(Native(host as usize))
    }
    fn of(n: Native) -> *mut AnyObject { n.0 as *mut AnyObject }
    /// A panel with no frame nor shadow, over the rest, in every space and beside apps in full screen. `level` above 25, the one
    /// of the status bar.
    pub fn dress(n: Native, level: isize) {
        let w = of(n);
        // SAFETY: the window is alive: whoever closes it forgets its handle first.
        unsafe {
            let _: () = msg_send![w, setStyleMask: (1usize << 7)];
            let _: () = msg_send![w, setHasShadow: false];
            let _: () = msg_send![w, setHidesOnDeactivate: false];
            let _: () = msg_send![w, setLevel: 25 + level];
            let _: () = msg_send![w, setCollectionBehavior: (1usize | 1 << 4 | 1 << 6 | 1 << 8)];
            let _: () = msg_send![w, setAnimationBehavior: 2isize];
            let _: () = msg_send![w, setAcceptsMouseMovedEvents: true];
        }
    }
    pub fn place(n: Native, r: Rect) {
        let f = Frame { at: Point { x: r.x as f64, y: floor() - (r.y + r.h) as f64 }, size: Size { w: r.w as f64, h: r.h as f64 } };
        // SAFETY: a live window.
        unsafe { let _: () = msg_send![of(n), setFrame: f, display: true]; }
    }
    pub fn through(n: Native, on: bool) { unsafe { let _: () = msg_send![of(n), setIgnoresMouseEvents: on]; } }
    /// Where the system has it, whatever it was told.
    pub fn now(n: Native) -> Rect { let f: Frame = unsafe { msg_send![of(n), frame] }; Rect { x: f.at.x as f32, y: (floor() - f.at.y - f.size.h) as f32, w: f.size.w as f32, h: f.size.h as f32 } }
    /// Just over the window of the chat, at its level and going where it goes: his hands show over its edge.
    pub fn sit(n: Native, r: Rect, over: usize) {
        let (w, over) = (of(n), over as *mut AnyObject);
        // SAFETY: both windows are alive: the owner of the chat lets him go before closing it.
        unsafe {
            let parent: *mut AnyObject = msg_send![w, parentWindow];
            // The system takes him along with the chat: only what is not there yet is moved.
            if parent == over { let now = now(n); if (now.x - r.x).abs() + (now.y - r.y).abs() + (now.w - r.w).abs() + (now.h - r.h).abs() > 0.5 { place(n, r) } return; }
            if !parent.is_null() { let _: () = msg_send![parent, removeChildWindow: w]; }
            let level: isize = msg_send![over, level];
            let _: () = msg_send![w, setLevel: level];
            let _: () = msg_send![w, setCollectionBehavior: 1usize << 6];
            place(n, r);
            let number: isize = msg_send![over, windowNumber];
            let _: () = msg_send![w, orderWindow: 1isize, relativeTo: number];
            // A child only of a window in sight: adopting it would otherwise bring it up.
            let visible: bool = msg_send![over, isVisible];
            if visible { let _: () = msg_send![over, addChildWindow: w, ordered: 1isize]; }
        }
    }
    /// Back over everything.
    pub fn rise(n: Native, level: isize) {
        let w = of(n);
        // SAFETY: a live window.
        unsafe {
            let parent: *mut AnyObject = msg_send![w, parentWindow];
            if !parent.is_null() { let _: () = msg_send![parent, removeChildWindow: w]; }
        }
        dress(n, level);
        front(n);
    }
    pub fn front(n: Native) { unsafe { let _: () = msg_send![of(n), orderFrontRegardless]; } }
    /// The words under a pointer that rests on him, or none.
    pub fn tip(n: Native, words: &str) {
        // SAFETY: a live window, and the view GPUI put in it.
        unsafe {
            let view: *mut AnyObject = msg_send![of(n), contentView];
            if view.is_null() { return; }
            let words = (!words.is_empty()).then(|| objc2_foundation::NSString::from_str(words));
            let _: () = msg_send![view, setToolTip: words.as_deref()];
        }
    }
    /// He is touched and never written in: the keyboard stays in the chat. As the panel of the Mac app, which cannot take it.
    pub fn mute(n: Native) { unsafe { let _: () = msg_send![of(n), setIdentifier: &*objc2_foundation::NSString::from_str("mute")]; } }
    /// A panel that takes the keyboard only when one writes in it, never for a click on a button.
    pub fn keys_if_needed(n: Native) { unsafe { let _: () = msg_send![of(n), setBecomesKeyOnlyIfNeeded: true]; } }
    pub fn out(n: Native) { unsafe { let _: () = msg_send![of(n), orderOut: std::ptr::null::<AnyObject>()]; } }
    /// The window of the chat: brought back, with the app in front.
    pub fn bring(n: Native) {
        unsafe {
            let _: () = msg_send![of(n), makeKeyAndOrderFront: std::ptr::null::<AnyObject>()];
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let _: () = msg_send![app, activateIgnoringOtherApps: true];
        }
    }
    pub fn shown(n: Native) -> bool { unsafe { msg_send![of(n), isVisible] } }
    /// Whether anything of the window can be seen: not all covered, not on another Space and the display on. Over the menu bar
    /// macOS may call a window in sight occluded, as the vendored GPUI knows.
    pub fn on_screen(n: Native) -> bool {
        // SAFETY: a live window.
        unsafe {
            let state: usize = msg_send![of(n), occlusionState];
            let level: isize = msg_send![of(n), level];
            state & (1 << 1) != 0 || level >= 25 && shown(n) && CGDisplayIsAsleep(CGMainDisplayID()) == 0
        }
    }
    /// Whether a hand at that point would touch this window: nothing of anybody is over it there.
    pub fn on_top(window: usize, p: (f32, f32)) -> bool {
        let at = Point { x: p.0 as f64, y: floor() - p.1 as f64 };
        // SAFETY: AppKit, asked on the thread of the interface, and a live window.
        unsafe {
            let first: isize = msg_send![class!(NSWindow), windowNumberAtPoint: at, belowWindowWithWindowNumber: 0isize];
            let own: isize = msg_send![window as *mut AnyObject, windowNumber];
            first == own
        }
    }
    /// The lock screen covers everything.
    pub fn locked() -> bool {
        // SAFETY: a dictionary of ours to release, read as the NSDictionary it also is.
        unsafe {
            let session = CGSessionCopyCurrentDictionary();
            if session.is_null() { return false; }
            let key = objc2_foundation::NSString::from_str("CGSSessionScreenIsLocked");
            let value: *mut AnyObject = msg_send![session, objectForKey: &*key];
            let locked = !value.is_null() && { let on: bool = msg_send![value, boolValue]; on };
            CFRelease(session.cast_const().cast());
            locked
        }
    }
    pub fn pointer() -> (f32, f32) { let p: Point = unsafe { msg_send![class!(NSEvent), mouseLocation] }; (p.x as f32, (floor() - p.y) as f32) }
    /// Whether the left and the right buttons are held.
    pub fn buttons() -> (bool, bool) { let b: usize = unsafe { msg_send![class!(NSEvent), pressedMouseButtons] }; (b & 1 != 0, b & 2 != 0) }
    pub fn screens() -> Vec<Screen> { screens_of().into_iter().map(screen).collect() }
    /// The built-in screen, the one with the notch.
    pub fn notched() -> Option<Screen> {
        screens_of().into_iter().find(|s| { let notch: Insets = unsafe { msg_send![*s, safeAreaInsets] }; notch.top > 0.0 }).map(screen)
    }
    fn screen(s: *mut AnyObject) -> Screen {
        let floor = floor();
        // SAFETY: a screen AppKit just gave.
        unsafe {
            let (full, visible, notch): (Frame, Frame, Insets) = (msg_send![s, frame], msg_send![s, visibleFrame], msg_send![s, safeAreaInsets]);
            let (full, mut usable) = (down(full, floor), down(visible, floor));
            // Under the notch too.
            let top = usable.y.max(full.y + notch.top as f32);
            usable.h -= top - usable.y;
            usable.y = top;
            Screen::new(full, usable, 1.0)
        }
    }
    /// Under the Dock, always.
    pub fn floor_of(screen: &Screen) -> f32 { screen.floor }
    /// Seconds since the user last did something.
    pub fn idle() -> f64 { unsafe { CGEventSourceSecondsSinceLastEventType(0, !0) } }
    /// The same without counting the pointer going by: buttons, keys and the wheel.
    pub fn pressed() -> f64 {
        const TOLD: [u32; 11] = [1, 2, 3, 4, 6, 7, 10, 11, 12, 22, 25];
        // SAFETY: it only reads what the system counts.
        TOLD.iter().map(|&kind| unsafe { CGEventSourceSecondsSinceLastEventType(0, kind) }).fold(f64::MAX, f64::min)
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use windows_sys::Win32::{Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM}, Graphics::Dwm::DwmSetWindowAttribute, Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO}, System::{SystemInformation::GetTickCount}, UI::{HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI}, Input::KeyboardAndMouse::{GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_LBUTTON, VK_RBUTTON}, Shell::{DefSubclassProc, SetWindowSubclass}, WindowsAndMessaging::*}};

    pub fn native(window: &Window) -> Option<Native> {
        let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
        Some(Native(handle.hwnd.get() as usize))
    }
    fn of(n: Native) -> HWND { n.0 as HWND }
    /// A click on him does not take the keyboard from whoever has it.
    unsafe extern "system" fn quiet(window: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
        if message == WM_MOUSEACTIVATE { return MA_NOACTIVATE as LRESULT; }
        unsafe { DefSubclassProc(window, message, w, l) }
    }
    pub fn dress(n: Native, _level: isize) {
        // SAFETY: the window is alive and belongs to this thread.
        unsafe {
            let style = GetWindowLongPtrW(of(n), GWL_EXSTYLE);
            SetWindowLongPtrW(of(n), GWL_EXSTYLE, style | (WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST) as isize);
            SetLayeredWindowAttributes(of(n), 0, 255, LWA_ALPHA);
            SetWindowSubclass(of(n), Some(quiet), 1, 0);
            // Square, with no border and nothing drawn by the system around it: Windows 11 puts a thin line on top of what is clear.
            for (what, value) in [(33u32, 1u32), (34, 0xFFFF_FFFE), (2, 1)] { DwmSetWindowAttribute(of(n), what, (&value as *const u32).cast(), 4); }
        }
    }
    pub fn place(n: Native, r: Rect) { unsafe { SetWindowPos(of(n), HWND_TOPMOST, r.x.round() as i32, r.y.round() as i32, r.w.round() as i32, r.h.round() as i32, SWP_NOACTIVATE); } }
    pub fn through(n: Native, on: bool) {
        unsafe {
            let style = GetWindowLongPtrW(of(n), GWL_EXSTYLE);
            SetWindowLongPtrW(of(n), GWL_EXSTYLE, if on { style | WS_EX_TRANSPARENT as isize } else { style & !(WS_EX_TRANSPARENT as isize) });
        }
    }
    pub fn mute(_: Native) {}
    pub fn now(n: Native) -> Rect { rect_of(of(n)).unwrap_or_default() }
    pub fn tip(_: Native, _: &str) {}
    pub fn keys_if_needed(_: Native) {}
    pub fn notched() -> Option<Screen> { None }
    pub fn front(n: Native) { unsafe { ShowWindow(of(n), SW_SHOWNA); SetWindowPos(of(n), HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
    pub fn out(n: Native) { unsafe { ShowWindow(of(n), SW_HIDE); } }
    /// Just over the window of the chat in the order, and out of the ones that stay on top.
    pub fn sit(n: Native, r: Rect, over: usize) {
        let (w, over) = (of(n), over as HWND);
        // SAFETY: two live windows.
        unsafe {
            if GetWindowLongPtrW(w, GWL_EXSTYLE) & WS_EX_TOPMOST as isize != 0 { SetWindowPos(w, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
            // Windows puts a window behind the one named, so the one named is whoever is just over the chat.
            let above = GetWindow(over, GW_HWNDPREV);
            let (after, keep) = if above == w { (std::ptr::null_mut(), SWP_NOZORDER) }
                else if above.is_null() || GetWindowLongPtrW(above, GWL_EXSTYLE) & WS_EX_TOPMOST as isize != 0 { (HWND_TOP, 0) }
                else { (above, 0) };
            SetWindowPos(w, after, r.x.round() as i32, r.y.round() as i32, r.w.round() as i32, r.h.round() as i32, SWP_NOACTIVATE | keep);
        }
    }
    pub fn rise(n: Native, _level: isize) { front(n) }
    pub fn bring(n: Native) { unsafe { ShowWindow(of(n), if IsIconic(of(n)) != 0 { SW_RESTORE } else { SW_SHOW }); SetForegroundWindow(of(n)); } }
    pub fn shown(n: Native) -> bool { unsafe { IsWindowVisible(of(n)) != 0 && IsIconic(of(n)) == 0 } }
    pub fn on_screen(n: Native) -> bool { shown(n) }
    pub fn on_top(window: usize, p: (f32, f32)) -> bool {
        // SAFETY: only asks; a point with nothing under it gives none.
        unsafe { GetAncestor(WindowFromPoint(POINT { x: p.0.round() as i32, y: p.1.round() as i32 }), GA_ROOT) == window as HWND }
    }
    pub fn locked() -> bool { false }
    pub fn pointer() -> (f32, f32) { let mut p = POINT { x: 0, y: 0 }; unsafe { GetCursorPos(&mut p) }; (p.x as f32, p.y as f32) }
    pub fn buttons() -> (bool, bool) { unsafe { (GetAsyncKeyState(VK_LBUTTON as i32) < 0, GetAsyncKeyState(VK_RBUTTON as i32) < 0) } }
    fn rect_of(w: HWND) -> Option<Rect> {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: a window that is gone only makes it fail.
        (unsafe { GetWindowRect(w, &mut r) } != 0).then(|| Rect { x: r.left as f32, y: r.top as f32, w: (r.right - r.left) as f32, h: (r.bottom - r.top) as f32 })
    }
    fn is(w: HWND, names: &[&str]) -> bool {
        let mut name = [0u16; 32];
        // SAFETY: as many letters as it is told.
        let n = unsafe { GetClassNameW(w, name.as_mut_ptr(), name.len() as i32) };
        let name = String::from_utf16_lossy(&name[..n.max(0) as usize]);
        names.contains(&name.as_str())
    }
    /// The bars of every screen. They are looked for only once in a while: a new one comes when the shell starts again or a
    /// screen is plugged in.
    fn bars() -> Vec<HWND> {
        thread_local! { static BARS: std::cell::RefCell<(Option<std::time::Instant>, Vec<usize>)> = Default::default(); }
        BARS.with(|b| {
            let (at, list) = &mut *b.borrow_mut();
            if at.is_none_or(|t| t.elapsed().as_secs() >= 2) {
                *at = Some(std::time::Instant::now());
                list.clear();
                for name in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
                    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
                    let mut last: HWND = std::ptr::null_mut();
                    // SAFETY: a name that ends in zero, and the window it gave before.
                    loop { last = unsafe { FindWindowExW(std::ptr::null_mut(), last, name.as_ptr(), std::ptr::null()) }; if last.is_null() { break; } list.push(last as usize); }
                }
            }
            list.iter().map(|w| *w as HWND).collect()
        })
    }
    /// The top of the taskbar when it runs along the bottom of this screen, wherever it is on its way up or down.
    pub fn floor_of(screen: &Screen) -> f32 {
        // SAFETY: questions about windows, which may be gone.
        let bars: Vec<Rect> = bars().into_iter().filter(|w| unsafe { IsWindowVisible(*w) } != 0).filter_map(rect_of).collect();
        let front = unsafe { GetForegroundWindow() };
        // A film or a game over everything. A maximized window is not one, and neither are the desktop nor the shell.
        let covered = !front.is_null() && unsafe { IsZoomed(front) } == 0 && rect_of(front).is_some_and(|r| r.x <= screen.full.x && r.y <= screen.full.y && r.right() >= screen.full.right() && r.bottom() >= screen.full.bottom())
            && !is(front, &["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Windows.UI.Core.CoreWindow", "XamlExplorerHostIslandWindow"]);
        super::super::place::floor(screen.full, &bars, covered, screen.unit)
    }
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> i32 {
        unsafe {
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(monitor, &mut info) == 0 { return 1; }
            let (mut x, mut y) = (96u32, 96u32);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let rect = |r: RECT| Rect { x: r.left as f32, y: r.top as f32, w: (r.right - r.left) as f32, h: (r.bottom - r.top) as f32 };
            let mut screen = Screen::new(rect(info.rcMonitor), rect(info.rcWork), x as f32 / 96.0);
            screen.floor = floor_of(&screen);
            let list = &mut *(list as *mut Vec<Screen>);
            // The main one goes first, as on the Mac.
            if info.dwFlags & MONITORINFOF_PRIMARY != 0 { list.insert(0, screen) } else { list.push(screen) }
        }
        1
    }
    pub fn screens() -> Vec<Screen> {
        let mut list: Vec<Screen> = Vec::new();
        // SAFETY: the callback only writes in the list, which lives through the call.
        unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), &mut list as *mut _ as LPARAM) };
        list
    }
    pub fn idle() -> f64 {
        unsafe {
            let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
            if GetLastInputInfo(&mut last) == 0 { return 0.0; }
            GetTickCount().wrapping_sub(last.dwTime) as f64 / 1000.0
        }
    }
    /// Windows does not tell the pointer apart.
    pub fn pressed() -> f64 { idle() }
}
pub use system::*;
