//! What GPUI does not do with the window of the chat: change it from a card with an arrow to a window like the rest and back,
//! with the glass of the system behind, and take Bruh in and out of the Dock. Called with nothing of GPUI borrowed: changing the
//! frame draws at once.
use super::geometry::{Arrow, CORNER, FOOT, REACH, RIM, Side};
use crate::float::{Native, Rect};

/// The outline of the card, from the top left of its window: straight lines and curves, for the glass and for the light of its edge.
#[derive(Clone, Copy, Debug)]
pub enum Pen { Move(f32, f32), Line(f32, f32), Curve([f32; 6]) }
pub fn outline(w: f32, h: f32, arrow: Option<Arrow>) -> Vec<Pen> {
    let (l, t, r, b) = (RIM, RIM, w - RIM, h - RIM);
    // The corners are the continuous ones of the system: they leave the straight a little before a circle would.
    let (far, near) = (CORNER * 1.2, CORNER * 0.42);
    let mut path = vec![Pen::Move(l + far, t)];
    // Each side goes with the clock, and its arrow is drawn across `out`.
    let mut side = |which: Side, from: (f32, f32), to: (f32, f32), out: (f32, f32), corner: (f32, f32)| {
        let way = ((to.0 - from.0).signum() * (to.0 != from.0) as u8 as f32, (to.1 - from.1).signum() * (to.1 != from.1) as u8 as f32);
        if let Some(a) = arrow.filter(|a| a.side == which) {
            let tip = if way.0 != 0.0 { (a.at, from.1) } else { (from.0, a.at) };
            let p = |along: f32, up: f32| (tip.0 + way.0 * along + out.0 * up, tip.1 + way.1 * along + out.1 * up);
            let (a, b) = (p(-FOOT, 0.0), p(-9.2, 3.2));
            path.push(Pen::Line(a.0, a.1));
            let (c, d) = (p(-FOOT + 2.0, 0.6), p(-10.6, 1.9));
            path.push(Pen::Curve([c.0, c.1, d.0, d.1, b.0, b.1]));
            let (e, f) = (p(-3.6, 8.8), p(3.6, 8.8));
            path.push(Pen::Line(e.0, e.1));
            let (g, i) = (p(-1.6, REACH), p(1.6, REACH));
            path.push(Pen::Curve([g.0, g.1, i.0, i.1, f.0, f.1]));
            let (j, k, m, n) = (p(9.2, 3.2), p(10.6, 1.9), p(FOOT - 2.0, 0.6), p(FOOT, 0.0));
            path.push(Pen::Line(j.0, j.1));
            path.push(Pen::Curve([k.0, k.1, m.0, m.1, n.0, n.1]));
        }
        path.push(Pen::Line(to.0, to.1));
        // The corner after it.
        let end = (corner.0 + out_of(to, corner).0 * far, corner.1 + out_of(to, corner).1 * far);
        let (c1, c2) = ((corner.0 - way.0 * near, corner.1 - way.1 * near), (corner.0 + (end.0 - corner.0) / far * near, corner.1 + (end.1 - corner.1) / far * near));
        path.push(Pen::Curve([c1.0, c1.1, c2.0, c2.1, end.0, end.1]));
    };
    side(Side::Top, (l + far, t), (r - far, t), (0.0, -1.0), (r, t));
    side(Side::Right, (r, t + far), (r, b - far), (1.0, 0.0), (r, b));
    side(Side::Bottom, (r - far, b), (l + far, b), (0.0, 1.0), (l, b));
    side(Side::Left, (l, b - far), (l, t + far), (-1.0, 0.0), (l, t));
    path
}
/// The way the outline leaves a corner, turning with the clock.
fn out_of(from: (f32, f32), corner: (f32, f32)) -> (f32, f32) {
    let way = (corner.0 - from.0, corner.1 - from.1);
    if way.0 > 0.1 { (0.0, 1.0) } else if way.0 < -0.1 { (0.0, -1.0) } else if way.1 > 0.0 { (-1.0, 0.0) } else { (1.0, 0.0) }
}

#[cfg(target_os = "macos")]
mod system {
    use super::{super::under, *};
    use objc2::{Encode, Encoding, RefEncode, class, msg_send, runtime::AnyObject};
    #[repr(C)] struct CGPath { _it: [u8; 0] }
    #[repr(C)] struct CGColor { _it: [u8; 0] }
    // SAFETY: only ever behind a pointer.
    unsafe impl RefEncode for CGPath { const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("CGPath", &[])); }
    unsafe impl RefEncode for CGColor { const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("CGColor", &[])); }
    #[repr(C)] #[derive(Clone, Copy)] struct Point { x: f64, y: f64 }
    #[repr(C)] #[derive(Clone, Copy)] struct Size { w: f64, h: f64 }
    #[repr(C)] #[derive(Clone, Copy)] struct Frame { at: Point, size: Size }
    // SAFETY: the layouts of CGPoint, CGSize and CGRect.
    unsafe impl Encode for Point { const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]); }
    unsafe impl Encode for Size { const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]); }
    unsafe impl Encode for Frame { const ENCODING: Encoding = Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]); }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" { fn CGWindowListCopyWindowInfo(option: u32, window: u32) -> *mut AnyObject; }
    const NIL: *mut AnyObject = std::ptr::null_mut();
    fn of(n: Native) -> *mut AnyObject { n.raw() as *mut AnyObject }
    fn app() -> *mut AnyObject { unsafe { msg_send![class!(NSApplication), sharedApplication] } }

    /// The glass behind what GPUI draws, the same of the popovers of the system. Once, with the window just made.
    pub fn glass(n: Native) {
        // SAFETY: AppKit on its thread, with a live window.
        unsafe {
            let w = of(n);
            let host: *mut AnyObject = msg_send![w, contentView];
            let bounds: Frame = msg_send![host, bounds];
            let g: *mut AnyObject = msg_send![class!(NSVisualEffectView), alloc];
            let g: *mut AnyObject = msg_send![g, initWithFrame: bounds];
            let _: () = msg_send![g, setMaterial: 6isize];
            let _: () = msg_send![g, setBlendingMode: 0isize];
            let _: () = msg_send![g, setState: 1isize];
            let _: () = msg_send![g, setHidden: true];
            let _: () = msg_send![g, setAutoresizingMask: 2usize | 16];
            let _: () = msg_send![host, addSubview: g, positioned: -1isize, relativeTo: NIL];
            let _: () = msg_send![g, release];
            let _: () = msg_send![w, setAnimationBehavior: 2isize];
            let _: () = msg_send![w, setHidesOnDeactivate: false];
            let _: () = msg_send![w, setAcceptsMouseMovedEvents: true];
        }
    }
    fn behind(n: Native) -> *mut AnyObject {
        // SAFETY: as above.
        unsafe {
            let host: *mut AnyObject = msg_send![of(n), contentView];
            let all: *mut AnyObject = msg_send![host, subviews];
            let count: usize = msg_send![all, count];
            for i in 0..count { let v: *mut AnyObject = msg_send![all, objectAtIndex: i]; let ours: bool = msg_send![v, isMemberOfClass: class!(NSVisualEffectView)]; if ours { return v; } }
            NIL
        }
    }
    /// Changing the kind of window takes the keyboard from its view.
    unsafe fn restyle(w: *mut AnyObject, mask: usize) {
        unsafe {
            let now: usize = msg_send![w, styleMask];
            if now == mask { return; }
            let first: *mut AnyObject = msg_send![w, firstResponder];
            let _: () = msg_send![w, setStyleMask: mask];
            let _: bool = msg_send![w, makeFirstResponder: first];
        }
    }
    /// Born as a panel that leaves the app in use in front, the window keeps that mark in the system after its style changes, and
    /// the keys went on to the other app however much it was asked for them. There is no public way to take it off.
    unsafe fn leaves_front(w: *mut AnyObject, on: bool) {
        unsafe {
            let knows: bool = msg_send![w, respondsToSelector: objc2::sel!(_setPreventsActivation:)];
            if knows { let _: () = msg_send![w, _setPreventsActivation: on]; }
        }
    }
    /// The small chat: a card with its arrow, over the rest and without taking the front from the app in use.
    pub fn card(n: Native, r: Rect, arrow: Arrow) {
        let w = of(n);
        // SAFETY: as above.
        unsafe {
            restyle(w, 1 << 7);
            leaves_front(w, true);
            let _: () = msg_send![w, setLevel: 25isize];
            // In this desktop, with him, and over an app at full screen.
            let _: () = msg_send![w, setCollectionBehavior: 1usize << 6 | 1 << 8];
            let _: () = msg_send![w, setMovable: false];
            // Its glass, its edge and its shadow are the ones of the popover under it.
            frost(n, false);
            let still: bool = { let work: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace]; msg_send![work, accessibilityDisplayShouldReduceMotion] };
            let r = under::card(n, r, arrow, !still);
            clip(n, Some((r.w, r.h, arrow)));
            frame(n, r);
        }
    }
    unsafe fn drawn(w: f32, h: f32, arrow: Arrow) -> *mut AnyObject {
        unsafe {
            let path: *mut AnyObject = msg_send![class!(NSBezierPath), bezierPath];
            // Cocoa counts from the bottom.
            let at = |x: f32, y: f32| Point { x: x as f64, y: (h - y) as f64 };
            for p in outline(w, h, Some(arrow)) {
                match p {
                    Pen::Move(x, y) => { let _: () = msg_send![path, moveToPoint: at(x, y)]; }
                    Pen::Line(x, y) => { let _: () = msg_send![path, lineToPoint: at(x, y)]; }
                    Pen::Curve(c) => { let _: () = msg_send![path, curveToPoint: at(c[4], c[5]), controlPoint1: at(c[0], c[1]), controlPoint2: at(c[2], c[3])]; }
                }
            }
            let _: () = msg_send![path, closePath];
            path
        }
    }
    /// What GPUI paints keeps to the same outline: a landscape covers its whole rectangle, and `overflow_hidden` does not follow corners.
    unsafe fn clip(n: Native, card: Option<(f32, f32, Arrow)>) {
        unsafe {
            let host: *mut AnyObject = msg_send![of(n), contentView];
            let all: *mut AnyObject = msg_send![host, subviews];
            let (count, glass): (usize, _) = (msg_send![all, count], behind(n));
            let mask = match card { Some((w, h, arrow)) => cut(w, h, arrow), None => NIL };
            for i in 0..count {
                let v: *mut AnyObject = msg_send![all, objectAtIndex: i];
                if v == glass { continue; }
                let layer: *mut AnyObject = msg_send![v, layer];
                if !layer.is_null() { let _: () = msg_send![layer, setMask: mask]; }
            }
        }
    }
    unsafe fn cut(w: f32, h: f32, arrow: Arrow) -> *mut AnyObject {
        unsafe {
            let mask: *mut AnyObject = msg_send![class!(CAShapeLayer), layer];
            let _: () = msg_send![mask, setFrame: Frame { at: Point { x: 0.0, y: 0.0 }, size: Size { w: w as f64, h: h as f64 } }];
            let path = drawn(w, h, arrow);
            let path: *mut CGPath = msg_send![path, CGPath];
            let _: () = msg_send![mask, setPath: path];
            // The line of the border goes along the outline: its outer half is inside too.
            let ink: *mut AnyObject = msg_send![class!(NSColor), blackColor];
            let ink: *mut CGColor = msg_send![ink, CGColor];
            let _: () = msg_send![mask, setStrokeColor: ink];
            let _: () = msg_send![mask, setLineWidth: 1.0f64];
            mask
        }
    }
    /// Whether the big window's material is being drawn, as the system has it.
    #[cfg(feature = "puppet")]
    pub fn frosted(n: Native) -> bool { unsafe { let g = behind(n); if g.is_null() { return false; } let hidden: bool = msg_send![g, isHidden]; !hidden } }
    /// Only the full-size window uses this view. The popover supplies its own glass.
    pub fn frost(n: Native, on: bool) {
        unsafe {
            let g = behind(n);
            if g.is_null() { return; }
            let hidden: bool = msg_send![g, isHidden];
            if hidden == on { let _: () = msg_send![g, setHidden: !on]; }
        }
    }
    /// The big one: a window as any other.
    pub fn room(n: Native, r: Rect) {
        let w = of(n);
        // SAFETY: as above.
        unsafe {
            under::close(n);
            clip(n, None);
            restyle(w, 1 | 2 | 8 | 1 << 15);
            leaves_front(w, false);
            let _: () = msg_send![w, setTitlebarAppearsTransparent: true];
            let _: () = msg_send![w, setTitleVisibility: 1isize];
            let _: () = msg_send![w, setTitlebarSeparatorStyle: 1isize];
            let _: () = msg_send![w, setLevel: 0isize];
            // It stays in the desktop it was left in.
            let _: () = msg_send![w, setCollectionBehavior: 1usize << 2 | 1 << 9];
            let _: () = msg_send![w, setMovable: true];
            let _: () = msg_send![w, setHasShadow: true];
            // Bruh draws its own three buttons: the yellow one goes back to the small chat.
            for kind in 0..3usize { let b: *mut AnyObject = msg_send![w, standardWindowButton: kind]; if !b.is_null() { let _: () = msg_send![b, setHidden: true]; } }
            frame(n, r);
            let _: () = msg_send![w, invalidateShadow];
        }
    }
    /// The least it may be made by hand, in points.
    pub fn least(n: Native, w: f32, h: f32) { unsafe { let _: () = msg_send![of(n), setContentMinSize: Size { w: w as f64, h: h as f64 }]; } }
    fn floor() -> f64 {
        // SAFETY: as above.
        unsafe { let all: *mut AnyObject = msg_send![class!(NSScreen), screens]; let count: usize = msg_send![all, count]; if count == 0 { return 0.0; } let s: *mut AnyObject = msg_send![all, objectAtIndex: 0usize]; let f: Frame = msg_send![s, frame]; f.size.h }
    }
    pub fn frame(n: Native, r: Rect) {
        let f = Frame { at: Point { x: r.x as f64, y: floor() - r.bottom() as f64 }, size: Size { w: r.w as f64, h: r.h as f64 } };
        // SAFETY: as above.
        unsafe { let _: () = msg_send![of(n), setFrame: f, display: true]; }
    }
    pub fn now(n: Native) -> Rect { let f: Frame = unsafe { msg_send![of(n), frame] }; Rect { x: f.at.x as f32, y: (floor() - f.at.y - f.size.h) as f32, w: f.size.w as f32, h: f.size.h as f32 } }
    pub fn fade(n: Native, alpha: f32) { unsafe { let _: () = msg_send![of(n), setAlphaValue: alpha as f64]; } }
    /// In sight. `quiet` leaves the keyboard to who has it.
    pub fn show(n: Native, quiet: bool) { unsafe { if crate::notch::scripted() { let _: () = msg_send![of(n), setIgnoresMouseEvents: true]; } if quiet { let over: *mut AnyObject = msg_send![of(n), parentWindow]; if over.is_null() { let _: () = msg_send![of(n), orderBack: NIL]; } } else { let _: () = msg_send![of(n), makeKeyAndOrderFront: NIL]; } } }
    /// Brings the main window to the front of regular windows without stealing keyboard focus
    /// from the `level = 1000` splash overlay currently covering the display.
    pub fn show_behind_splash(n: Native) { unsafe { let _: () = msg_send![of(n), orderFrontRegardless]; } }
    pub fn key(n: Native) { unsafe { let _: () = msg_send![of(n), makeKeyWindow]; } }
    pub fn out(n: Native) { under::close(n); unsafe { let _: () = msg_send![of(n), orderOut: NIL]; } }
    /// With the big chat open Bruh is one more app, in the Dock and in ⌘ Tab. Else he is only the one on the desktop.
    pub fn dock(on: bool) { let on = on && !crate::notch::scripted(); unsafe { let _: bool = msg_send![app(), setActivationPolicy: if on { 0isize } else { 1 }]; if on { front(); } } }
    /// Out of the Dock without leaving this desktop. An app in front that stops being one of the Dock hands the front to whichever the
    /// system picks, and if that one has its windows in another desktop the screen goes there. So it is given first to the one just
    /// behind, in this same desktop. `false` with nobody here to take it: it has to wait until the user goes elsewhere.
    pub fn leave() -> bool {
        // SAFETY: AppKit on its thread; the list belongs to this function and an array is the same thing in both frameworks.
        unsafe {
            let active: bool = msg_send![app(), isActive];
            if active {
                let list = CGWindowListCopyWindowInfo(1 | 1 << 4, 0);
                if list.is_null() { return false; }
                let count: usize = msg_send![list, count];
                let number = |row: *mut AnyObject, key: &str| -> i64 { let key = objc2_foundation::NSString::from_str(key); let v: *mut AnyObject = msg_send![row, objectForKey: &*key]; if v.is_null() { 0 } else { msg_send![v, longLongValue] } };
                let next = (0..count).find_map(|i| {
                    let row: *mut AnyObject = msg_send![list, objectAtIndex: i];
                    let pid = number(row, "kCGWindowOwnerPID") as i32;
                    if number(row, "kCGWindowLayer") != 0 || pid == std::process::id() as i32 { return None; }
                    let other: *mut AnyObject = msg_send![class!(NSRunningApplication), runningApplicationWithProcessIdentifier: pid];
                    if other.is_null() { return None; }
                    let policy: isize = msg_send![other, activationPolicy];
                    (policy == 0).then_some(other)
                });
                let _: () = msg_send![list, release];
                let Some(next) = next else { return false };
                // Since macOS 14 the front is given, not taken.
                let gives: bool = msg_send![app(), respondsToSelector: objc2::sel!(yieldActivationToApplication:)];
                if gives {
                    let me: *mut AnyObject = msg_send![class!(NSRunningApplication), currentApplication];
                    let _: () = msg_send![app(), yieldActivationToApplication: next];
                    let _: bool = msg_send![next, activateFromApplication: me, options: 0usize];
                } else { let _: bool = msg_send![next, activateWithOptions: 0usize]; }
            }
        }
        dock(false);
        true
    }
    /// The app in front, by its process.
    pub fn ahead() -> i32 {
        // SAFETY: AppKit on its thread.
        unsafe {
            let space: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
            let front: *mut AnyObject = msg_send![space, frontmostApplication];
            if front.is_null() { 0 } else { msg_send![front, processIdentifier] }
        }
    }
    /// What the window shows, as soon as it is drawn again.
    pub fn picture(n: Native, done: impl FnOnce(image::RgbaImage) + 'static) { if let Some(w) = std::ptr::NonNull::new(n.raw() as *mut std::ffi::c_void) { gpui_platform_macos::picture::next(w, done); } }
    /// The same, drawn by who asks: for a window that is out of sight.
    #[cfg(feature = "puppet")]
    pub fn hand(n: Native, picture: image::RgbaImage) { if let Some(w) = std::ptr::NonNull::new(n.raw() as *mut std::ffi::c_void) { gpui_platform_macos::picture::hand(w, picture); } }
    /// In front with the keyboard, as any window just opened. Coming into the Dock takes the system a moment and it may refuse
    /// until then: whether it is done.
    pub fn take(n: Native) -> bool {
        unsafe {
            dock(true);
            let _: () = msg_send![of(n), makeKeyAndOrderFront: NIL];
            has(n)
        }
    }
    pub fn has(n: Native) -> bool { unsafe { let active: bool = msg_send![app(), isActive]; let key: bool = msg_send![of(n), isKeyWindow]; active && key } }
    /// A click in the big window. It was born as a panel that leaves the app in use in front, and the system goes on treating it
    /// so: its first click brings Bruh forward here, or the keys would go on to the other app.
    pub fn touched(n: Native) { if crate::notch::scripted() { return; } unsafe { let active: bool = msg_send![app(), isActive]; let key: bool = msg_send![of(n), isKeyWindow]; if !active { front(); } if !active || !key { let _: () = msg_send![of(n), makeKeyAndOrderFront: NIL]; } } }
    /// A script never comes to the front: what the user types in their own app would land in it.
    pub fn front() { if crate::notch::scripted() { return; } unsafe { let active: bool = msg_send![app(), isActive]; if !active { let _: () = msg_send![app(), activateIgnoringOtherApps: true]; } } }
}

#[cfg(windows)]
mod system {
    use super::*;
    use windows_sys::Win32::{Foundation::{HWND, RECT}, Graphics::{Dwm::DwmSetWindowAttribute, Gdi::{CreateRoundRectRgn, SetWindowRgn}}, UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*}};
    fn of(n: Native) -> HWND { n.raw() as HWND }
    pub fn glass(_: Native) {}
    pub fn frost(_: Native, _: bool) {}
    /// Adds and takes away parts of the two styles of a window.
    unsafe fn restyle(w: HWND, (on, off): (u32, u32), (more, less): (u32, u32)) {
        unsafe {
            let (a, b) = (GetWindowLongPtrW(w, GWL_STYLE), GetWindowLongPtrW(w, GWL_EXSTYLE));
            SetWindowLongPtrW(w, GWL_STYLE, (a | on as isize) & !(off as isize));
            // The taskbar only looks again at a window that was hidden.
            SetWindowLongPtrW(w, GWL_EXSTYLE, (b | more as isize) & !(less as isize));
        }
    }
    /// Nothing of the window outside its card: neither the border, the shadow and the corners of the system, nor those of a landscape.
    unsafe fn shape(w: HWND, card: Option<Rect>) {
        unsafe {
            // Corners, border and what the system draws round it: none for the card, its own for the big one.
            for (what, value) in if card.is_some() { [(33u32, 1u32), (34, 0xFFFF_FFFE), (2, 1)] } else { [(33, 0), (34, 0xFFFF_FFFF), (2, 0)] } { DwmSetWindowAttribute(w, what, (&value as *const u32).cast(), 4); }
            clip(w, card);
        }
    }
    unsafe fn clip(w: HWND, card: Option<Rect>) {
        unsafe {
            let region = card.map_or(std::ptr::null_mut(), |r| {
                let round = (CORNER * 2.0 * GetDpiForWindow(w).max(96) as f32 / 96.0).round() as i32;
                // The far sides are left out by Windows. The region is of the system once it is given.
                CreateRoundRectRgn(0, 0, r.w as i32 + 1, r.h as i32 + 1, round, round)
            });
            SetWindowRgn(w, region, 1);
        }
    }
    unsafe fn carded(w: HWND) -> bool { unsafe { GetWindowLongPtrW(w, GWL_EXSTYLE) & WS_EX_TOOLWINDOW as isize != 0 && GetWindowLongPtrW(w, GWL_STYLE) & WS_THICKFRAME as isize == 0 } }
    pub fn card(n: Native, r: Rect, _: Arrow) {
        let w = of(n);
        // SAFETY: a live window of this thread, here and below.
        unsafe {
            // Already a card: it only goes with him or with the hand that pulls it.
            if carded(w) {
                clip(w, Some(r));
                SetWindowPos(w, HWND_TOPMOST, r.x as i32, r.y as i32, r.w as i32, r.h as i32, SWP_NOACTIVATE);
                return;
            }
            ShowWindow(w, SW_HIDE);
            restyle(w, (0, WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX), (WS_EX_TOOLWINDOW, WS_EX_APPWINDOW));
            shape(w, Some(r));
            SetWindowPos(w, HWND_TOPMOST, r.x as i32, r.y as i32, r.w as i32, r.h as i32, SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }
    pub fn room(n: Native, r: Rect) {
        let w = of(n);
        unsafe {
            ShowWindow(w, SW_HIDE);
            restyle(w, (WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX, 0), (WS_EX_APPWINDOW, WS_EX_TOOLWINDOW));
            shape(w, None);
            SetWindowPos(w, HWND_NOTOPMOST, r.x as i32, r.y as i32, r.w as i32, r.h as i32, SWP_FRAMECHANGED);
        }
    }
    pub fn least(_: Native, _: f32, _: f32) {}
    pub fn frame(n: Native, r: Rect) { unsafe { if carded(of(n)) { clip(of(n), Some(r)); } SetWindowPos(of(n), std::ptr::null_mut(), r.x as i32, r.y as i32, r.w as i32, r.h as i32, SWP_NOACTIVATE | SWP_NOZORDER); } }
    pub fn now(n: Native) -> Rect { let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 }; unsafe { GetWindowRect(of(n), &mut r); } Rect { x: r.left as f32, y: r.top as f32, w: (r.right - r.left) as f32, h: (r.bottom - r.top) as f32 } }
    pub fn fade(n: Native, alpha: f32) {
        unsafe {
            let (w, style) = (of(n), GetWindowLongPtrW(of(n), GWL_EXSTYLE));
            // Only layered while it fades: a layered window costs more to draw.
            if alpha >= 1.0 { if style & WS_EX_LAYERED as isize != 0 { SetWindowLongPtrW(w, GWL_EXSTYLE, style & !(WS_EX_LAYERED as isize)); } return; }
            if style & WS_EX_LAYERED as isize == 0 { SetWindowLongPtrW(w, GWL_EXSTYLE, style | WS_EX_LAYERED as isize); }
            SetLayeredWindowAttributes(w, 0, (alpha.max(0.0) * 255.0) as u8, LWA_ALPHA);
        }
    }
    pub fn show(n: Native, quiet: bool) { unsafe { ShowWindow(of(n), if quiet { SW_SHOWNOACTIVATE } else { SW_SHOW }); if !quiet { SetForegroundWindow(of(n)); } } }
    pub fn show_behind_splash(n: Native) { show(n, true); }
    pub fn out(n: Native) { unsafe { ShowWindow(of(n), SW_HIDE); } }
    pub fn take(n: Native) -> bool { show(n, false); true }
    #[cfg(feature = "puppet")]
    pub fn has(n: Native) -> bool { unsafe { GetForegroundWindow() == of(n) } }
    pub fn leave() -> bool { true }
    pub fn ahead() -> i32 { let mut pid = 0; unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid); } pid as i32 }
    /// GPUI does not give it here: the window goes without one.
    #[cfg(feature = "puppet")]
    pub fn hand(_: Native, _: image::RgbaImage) {}
    pub fn picture(_: Native, _: impl FnOnce(image::RgbaImage) + 'static) {}
    pub fn touched(_: Native) {}
}
pub use system::*;

#[cfg(test)]
mod tests {
    use super::{outline, Arrow, Pen, Side, REACH, RIM};
    #[test]
    fn the_outline_closes_and_keeps_inside_its_window() {
        for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
            let path = outline(416.0, 526.0, Some(Arrow { side, at: 200.0 }));
            let ends: Vec<(f32, f32)> = path.iter().map(|p| match p { Pen::Move(x, y) | Pen::Line(x, y) => (*x, *y), Pen::Curve(c) => (c[4], c[5]) }).collect();
            let (first, last) = (ends[0], ends[ends.len() - 1]);
            assert!((first.0 - last.0).abs() < 0.01 && (first.1 - last.1).abs() < 0.01, "{first:?} {last:?}");
            for (x, y) in &ends { assert!(*x >= RIM - REACH && *x <= 416.0 - RIM + REACH && *y >= RIM - REACH && *y <= 526.0 - RIM + REACH); }
            // One after the other they never jump across the card.
            for (a, b) in ends.iter().zip(&ends[1..]) { assert!((a.0 - b.0).abs() < 0.1 || (a.1 - b.1).abs() < 0.1 || (a.0 - b.0).hypot(a.1 - b.1) < 40.0, "{side:?} {a:?} {b:?}"); }
        }
    }
}
