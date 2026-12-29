//! The popover of the system under what GPUI draws. The glass, the arrow, the light of the edge and the shadow of the Swift app are
//! an `NSPopover`, which nobody else can make alike: so there is a real one here, empty, and the window of GPUI goes over it, clear
//! and tied to it. Called with nothing of GPUI borrowed, as everything that moves windows.
use super::geometry::{Arrow, RIM, Side};
use crate::float::{Native, Rect};
use objc2::{Encode, Encoding, class, msg_send, rc::Retained, runtime::AnyObject};
use std::{cell::RefCell, collections::HashMap};

#[repr(C)] #[derive(Clone, Copy)] struct Point { x: f64, y: f64 }
#[repr(C)] #[derive(Clone, Copy)] struct Size { w: f64, h: f64 }
#[repr(C)] #[derive(Clone, Copy)] struct Frame { at: Point, size: Size }
// SAFETY: the layouts of CGPoint, CGSize and CGRect.
unsafe impl Encode for Point { const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]); }
unsafe impl Encode for Size { const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]); }
unsafe impl Encode for Frame { const ENCODING: Encoding = Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]); }

const NIL: *mut AnyObject = std::ptr::null_mut();
/// Over the windows of the rest, as the small chat.
const LEVEL: isize = 25;
/// In this desktop, with him, and over an app at full screen.
const SPACES: usize = 1 << 6 | 1 << 8;

struct Under {
    popover: Retained<AnyObject>,
    /// Where the arrow points: a window of two points that nobody sees, for what has no view of its own to come out of.
    tip: Option<Retained<AnyObject>>,
    at: Option<(Rect, Arrow)>,
    /// The window over it, alive until this one lets go.
    over: Option<Retained<AnyObject>>,
}
thread_local!(static ALL: RefCell<HashMap<usize, Under>> = RefCell::new(HashMap::new()));

unsafe fn own(made: *mut AnyObject) -> Retained<AnyObject> { unsafe { Retained::from_raw(made).expect("AppKit makes its own objects") } }
fn floor() -> f64 {
    // SAFETY: AppKit on its thread.
    unsafe { let all: *mut AnyObject = msg_send![class!(NSScreen), screens]; let first: *mut AnyObject = msg_send![all, firstObject]; if first.is_null() { return 0.0; } let f: Frame = msg_send![first, frame]; f.size.h }
}
fn cocoa(r: Rect) -> Frame { Frame { at: Point { x: r.x as f64, y: floor() - r.bottom() as f64 }, size: Size { w: r.w as f64, h: r.h as f64 } } }
impl Under {
    fn new() -> Under {
        // SAFETY: as above; the popover keeps the controller and this the view.
        unsafe {
            let popover: *mut AnyObject = msg_send![class!(NSPopover), new];
            let view: *mut AnyObject = msg_send![class!(NSView), new];
            let host: *mut AnyObject = msg_send![class!(NSViewController), new];
            let _: () = msg_send![host, setView: view];
            let _: () = msg_send![popover, setContentViewController: host];
            // It never closes by itself: who opened it does it.
            let _: () = msg_send![popover, setBehavior: 0isize];
            let _: () = msg_send![view, release];
            let _: () = msg_send![host, release];
            Under { popover: own(popover), tip: None, at: None, over: None }
        }
    }
    fn window(&self) -> *mut AnyObject {
        // SAFETY: as above.
        unsafe { let host: *mut AnyObject = msg_send![&*self.popover, contentViewController]; let view: *mut AnyObject = msg_send![host, view]; msg_send![view, window] }
    }
    fn frame(&self) -> Option<Rect> {
        let w = self.window();
        if w.is_null() { return None; }
        // SAFETY: the controller's view has a live window on AppKit's thread.
        let f: Frame = unsafe { msg_send![w, frame] };
        Some(Rect { x: f.at.x as f32, y: (floor() - f.at.y - f.size.h) as f32, w: f.size.w as f32, h: f.size.h as f32 })
    }
    fn tip(&mut self, at: Rect) -> *mut AnyObject {
        // SAFETY: a borderless window that is kept here and never released when it closes.
        unsafe {
            let tip = self.tip.get_or_insert_with(|| {
                let w: *mut AnyObject = msg_send![class!(NSWindow), alloc];
                let w: *mut AnyObject = msg_send![w, initWithContentRect: cocoa(at), styleMask: 0usize, backing: 2usize, defer: false];
                let _: () = msg_send![w, setReleasedWhenClosed: false];
                let clear: *mut AnyObject = msg_send![class!(NSColor), clearColor];
                let _: () = msg_send![w, setBackgroundColor: clear];
                let _: () = msg_send![w, setOpaque: false];
                let _: () = msg_send![w, setHasShadow: false];
                let _: () = msg_send![w, setIgnoresMouseEvents: true];
                let _: () = msg_send![w, setLevel: LEVEL];
                let _: () = msg_send![w, setCollectionBehavior: SPACES];
                own(w)
            });
            let _: () = msg_send![&**tip, setFrame: cocoa(at), display: false];
            let _: () = msg_send![&**tip, orderFrontRegardless];
            msg_send![&**tip, contentView]
        }
    }
    /// Shows it out of `view`, or takes it there if it was open, and leaves `n` over it.
    fn show(&mut self, n: Native, view: *mut AnyObject, side: Side, size: (f32, f32), animates: bool) -> Rect {
        // SAFETY: as above, with two live windows.
        unsafe {
            let open: bool = msg_send![&*self.popover, isShown];
            let _: () = msg_send![&*self.popover, setAnimates: animates && !open];
            self.dress(n.raw() as *mut AnyObject);
            let _: () = msg_send![&*self.popover, setContentSize: Size { w: size.0 as f64, h: size.1 as f64 }];
            let area: Frame = msg_send![view, bounds];
            // The side of the view it comes out of is the one across its arrow.
            let edge = match side { Side::Left => 2usize, Side::Right => 0, Side::Top => 1, Side::Bottom => 3 };
            let _: () = msg_send![&*self.popover, showRelativeToRect: area, ofView: view, preferredEdge: edge];
            let w = self.window();
            if w.is_null() { return Rect::default(); }
            let _: () = msg_send![w, setCollectionBehavior: SPACES];
            let over = n.raw() as *mut AnyObject;
            let parent: *mut AnyObject = msg_send![over, parentWindow];
            if parent != w {
                if !parent.is_null() { let _: () = msg_send![parent, removeChildWindow: over]; }
                let _: () = msg_send![over, setHasShadow: false];
                let _: () = msg_send![w, addChildWindow: over, ordered: 1isize];
                self.over = Retained::retain(over);
            }
            self.frame().unwrap_or_default()
        }
    }
    /// Of the light or the dark of what is written on it: by itself it takes the one of the menu bar, or of the computer.
    fn dress(&self, over: *mut AnyObject) {
        // SAFETY: as above.
        unsafe { let look: *mut AnyObject = msg_send![over, effectiveAppearance]; let _: () = msg_send![&*self.popover, setAppearance: look]; }
    }
    fn close(self) {
        // SAFETY: as above. What is over it goes on by itself.
        unsafe {
            let w = self.window();
            if let Some(over) = self.over.as_ref().filter(|_| !w.is_null()) {
                let parent: *mut AnyObject = msg_send![&**over, parentWindow];
                if parent == w { let _: () = msg_send![w, removeChildWindow: &**over]; }
            }
            let _: () = msg_send![&*self.popover, setAnimates: false];
            let _: () = msg_send![&*self.popover, close];
            if let Some(tip) = &self.tip { let _: () = msg_send![&**tip, orderOut: NIL]; }
        }
    }
}
fn with<T>(n: Native, what: impl FnOnce(&mut Under) -> T) -> T {
    // Out of the map while it works: showing a popover moves windows, and that may come back here.
    let mut one = ALL.with(|a| a.borrow_mut().remove(&n.raw())).unwrap_or_else(Under::new);
    let done = what(&mut one);
    ALL.with(|a| a.borrow_mut().insert(n.raw(), one));
    done
}
/// Under a card whose whole window, rim and arrow included, is `r`. Where it ended up: the system may move it to fit.
pub fn card(n: Native, r: Rect, arrow: Arrow, animates: bool) -> Rect {
    with(n, |u| {
        if u.at == Some((r, arrow)) && u.shown() {
            // The system can move the popover away from a screen edge.
            if let Some(actual) = u.frame() { return actual; }
        }
        u.at = Some((r, arrow));
        let (x, y) = match arrow.side { Side::Left => (r.x - 2.0, r.y + arrow.at - 1.0), Side::Right => (r.right(), r.y + arrow.at - 1.0), Side::Top => (r.x + arrow.at - 1.0, r.y - 2.0), Side::Bottom => (r.x + arrow.at - 1.0, r.bottom()) };
        let tip = u.tip(Rect { x, y, w: 2.0, h: 2.0 });
        u.show(n, tip, arrow.side, (r.w - 2.0 * RIM, r.h - 2.0 * RIM), animates)
    })
}
impl Under { fn shown(&self) -> bool { unsafe { msg_send![&*self.popover, isShown] } } }
/// Under a panel of `size` that hangs from a view of the menu bar: where the panel itself goes, without the rim.
pub fn hang(n: Native, view: *mut AnyObject, size: (f32, f32), animates: bool) -> Rect {
    let r = with(n, |u| u.show(n, view, Side::Top, size, animates));
    Rect { x: r.x + RIM, y: r.y + RIM, w: size.0, h: size.1 }
}
/// The colours changed with some open.
pub fn dress() { ALL.with(|a| for one in a.borrow().values() { if let Some(over) = &one.over { one.dress(Retained::as_ptr(over) as *mut AnyObject); } }) }
/// Whether the keyboard went to the popover itself, which has nothing to write in: it is of what is over it.
pub fn keyed(n: Native) -> bool {
    ALL.with(|a| a.borrow().get(&n.raw()).is_some_and(|one| { let w = one.window(); !w.is_null() && unsafe { msg_send![w, isKeyWindow] } }))
}
/// Whether a point of the screen, as AppKit counts them, is on the popover, with its rim and its arrow.
pub fn holds(n: Native, x: f64, y: f64) -> bool {
    ALL.with(|a| a.try_borrow().is_ok_and(|a| a.get(&n.raw()).is_some_and(|one| {
        let w = one.window();
        if w.is_null() { return false; }
        // SAFETY: as above.
        let f: Frame = unsafe { msg_send![w, frame] };
        x >= f.at.x && x <= f.at.x + f.size.w && y >= f.at.y && y <= f.at.y + f.size.h
    })))
}
pub fn close(n: Native) { if let Some(one) = ALL.with(|a| a.borrow_mut().remove(&n.raw())) { one.close(); } }
