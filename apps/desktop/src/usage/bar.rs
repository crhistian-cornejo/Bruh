//! His face in the menu bar (`installStatusItem`), in the notification area on Windows. A click opens the usage of the models and
//! the other button, his menu. What is clicked comes out of a channel, so nothing is looked at while nobody does.
use std::sync::Mutex;

/// A row of the menu: its words, what it is and whether it is ticked. An empty one is a line.
pub type Row = (&'static str, u32, bool);
#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// Where the face is: its middle and its bottom, from the top left of the screen.
    Click(f32, f32),
    Pick(u32),
}
static ROWS: Mutex<Vec<Row>> = Mutex::new(Vec::new());
static HEARD: Mutex<Option<futures::channel::mpsc::UnboundedSender<Event>>> = Mutex::new(None);
fn tell(event: Event) { if let Some(to) = &*HEARD.lock().unwrap() { let _ = to.unbounded_send(event); } }
/// What the menu says the next time it opens.
pub fn rows(rows: Vec<Row>) { *ROWS.lock().unwrap() = rows; }
pub fn listen(to: futures::channel::mpsc::UnboundedSender<Event>) { *HEARD.lock().unwrap() = Some(to); }

#[cfg(target_os = "macos")]
mod system {
    use super::{Event, ROWS, tell};
    use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::AnyObject, sel};
    use objc2_app_kit::{NSApplication, NSBitmapImageRep, NSCellImagePosition, NSDeviceRGBColorSpace, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSFont, NSFontWeightMedium, NSImage, NSMenu, NSMenuItem, NSScreen, NSStatusBar, NSStatusItem};
    use objc2_foundation::{NSObject, NSSize, NSString};

    define_class!(
        // SAFETY: NSObject has no rules for its subclasses, and this one keeps nothing.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "BruhBarTarget"]
        struct Target;
        impl Target {
            #[unsafe(method(press:))]
            fn press(&self, sender: &AnyObject) { press(self, sender) }
            #[unsafe(method(pick:))]
            fn pick(&self, sender: &NSMenuItem) { tell(Event::Pick(sender.tag() as u32)); }
        }
    );
    thread_local!(static ITEM: std::cell::RefCell<Option<Retained<NSStatusItem>>> = const { std::cell::RefCell::new(None) });

    fn press(target: &Target, _: &AnyObject) {
        let mtm = MainThreadMarker::from(target);
        let Some(item) = ITEM.with(|i| i.borrow().clone()) else { return };
        let other = NSApplication::sharedApplication(mtm).currentEvent().is_some_and(|e| e.r#type() == NSEventType::RightMouseUp || e.modifierFlags().contains(NSEventModifierFlags::Control));
        let Some(button) = item.button(mtm) else { return };
        if !other {
            if let (Some(window), Some(screen)) = (button.window(), NSScreen::screens(mtm).firstObject()) {
                let frame = window.frame();
                tell(Event::Click((frame.origin.x + frame.size.width / 2.0) as f32, (screen.frame().size.height - frame.origin.y) as f32));
            }
            return;
        }
        let menu = NSMenu::new(mtm);
        for (title, tag, on) in ROWS.lock().unwrap().clone() {
            if title.is_empty() { menu.addItem(&NSMenuItem::separatorItem(mtm)); continue; }
            // SAFETY: the target answers to `pick:` and lives as long as the program.
            unsafe {
                let row = NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(title), Some(sel!(pick:)), &NSString::from_str(""));
                row.setTarget(Some(target));
                row.setTag(tag as isize);
                row.setState(on as isize);
                menu.addItem(&row);
            }
        }
        // The menu is only lent to the icon, so a normal click still opens the panel.
        item.setMenu(Some(&menu));
        // SAFETY: a press of its own button, on the main thread.
        unsafe { button.performClick(None) };
        item.setMenu(None);
    }

    /// The middle of the face, in points from the top left of the first screen: where he runs to when he hides in the bar.
    pub fn middle() -> Option<(f32, f32)> {
        let mtm = MainThreadMarker::new()?;
        let window = ITEM.with(|i| i.borrow().clone())?.button(mtm)?.window()?;
        let (frame, screen) = (window.frame(), NSScreen::screens(mtm).firstObject()?.frame());
        // Before the bar gives it room it has no width.
        if frame.size.width <= 4.0 { return None; }
        Some(((frame.origin.x + frame.size.width / 2.0) as f32, (screen.size.height - frame.origin.y - frame.size.height / 2.0) as f32))
    }

    /// Tells of every click that is neither on the icon, which closes the panel by itself, nor where `inside` says. Of those of
    /// the other apps the system only tells a monitor of its own.
    pub fn outside(inside: impl Fn(f64, f64) -> bool + 'static, tell: futures::channel::mpsc::UnboundedSender<()>) -> Outside {
        let heard = std::rc::Rc::new(move || {
            let at = NSEvent::mouseLocation();
            if !over_icon() && !inside(at.x, at.y) { let _ = tell.unbounded_send(()); }
        });
        let mask = NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
        let far = heard.clone();
        let global = block2::RcBlock::new(move |_: std::ptr::NonNull<NSEvent>| far());
        let local = block2::RcBlock::new(move |event: std::ptr::NonNull<NSEvent>| -> *mut NSEvent { heard(); event.as_ptr() });
        let mut all = Vec::new();
        all.extend(NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global));
        // SAFETY: the handler hands every event back unchanged.
        all.extend(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) });
        Outside(all)
    }
    pub struct Outside(Vec<Retained<AnyObject>>);
    // SAFETY: each one came from NSEvent's monitor methods.
    impl Drop for Outside { fn drop(&mut self) { for one in &self.0 { unsafe { NSEvent::removeMonitor(one) }; } } }
    pub fn over_icon() -> bool {
        let Some(window) = MainThreadMarker::new().and_then(|mtm| ITEM.with(|i| i.borrow().clone())?.button(mtm)?.window()) else { return false };
        let (at, f) = (NSEvent::mouseLocation(), window.frame());
        // The very top of the screen is still the icon.
        at.x >= f.origin.x && at.x <= f.origin.x + f.size.width && at.y >= f.origin.y && at.y <= f.origin.y + f.size.height + 1.0
    }
    /// What the panel hangs from.
    pub fn button() -> Option<*mut AnyObject> { Some(Retained::as_ptr(&ITEM.with(|i| i.borrow().clone())?.button(MainThreadMarker::new()?)?) as *mut AnyObject) }

    /// A press of the icon, as a click does, and what of the panel is in sight: for the scripts.
    #[cfg(feature = "puppet")]
    pub fn poke() { if let Some(button) = button() { unsafe { let _: () = msg_send![button, performClick: std::ptr::null_mut::<AnyObject>()]; } } }
    /// A click that lands on nothing of ours, told to this app alone.
    #[cfg(feature = "puppet")]
    pub fn elsewhere() {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(NSEventType::LeftMouseDown, objc2_foundation::NSPoint::new(0.0, 0.0), NSEventModifierFlags::empty(), 0.0, 0, None, 0, 1, 1.0);
        if let Some(event) = event { NSApplication::sharedApplication(mtm).postEvent_atStart(&event, false); }
    }
    #[cfg(feature = "puppet")]
    pub fn sight() -> Vec<String> {
        let Some(mtm) = MainThreadMarker::new() else { return vec![] };
        NSApplication::sharedApplication(mtm).windows().iter().filter(|w| w.isVisible()).map(|w| { let f = w.frame(); format!("{} {}x{}{}", w.class().name().to_string_lossy(), f.size.width, f.size.height, if w.isKeyWindow() { " key" } else { "" }) }).collect()
    }

    pub struct Bar { target: Retained<Target>, mtm: MainThreadMarker }
    impl Bar {
        pub fn new() -> Option<Bar> {
            let mtm = MainThreadMarker::new()?;
            // SAFETY: a plain NSObject.
            let target: Retained<Target> = unsafe { msg_send![Target::alloc(mtm), init] };
            let item = NSStatusBar::systemStatusBar().statusItemWithLength(-1.0);
            item.setAutosaveName(Some(&NSString::from_str("BruhNative")));
            if let Some(button) = item.button(mtm) {
                // SAFETY: the target answers to `press:` and is kept with the bar.
                unsafe {
                    button.setTarget(Some(&target));
                    button.setAction(Some(sel!(press:)));
                    button.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(11.5, NSFontWeightMedium)));
                }
                button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
                button.setImagePosition(NSCellImagePosition::ImageLeading);
            }
            ITEM.with(|i| *i.borrow_mut() = Some(item));
            Some(Bar { target, mtm })
        }
        /// `picture` is RGBA of `side` by `side`. In one ink it is a template, which the system paints like the icons beside it.
        pub fn show(&self, picture: &[u8], side: usize, template: bool, title: &str, tip: &str) {
            let Some(item) = ITEM.with(|i| i.borrow().clone()) else { return };
            let Some(button) = item.button(self.mtm) else { return };
            // SAFETY: a bitmap of its own memory, filled with exactly its size.
            unsafe {
                let Some(rep) = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bitmapFormat_bytesPerRow_bitsPerPixel(
                    NSBitmapImageRep::alloc(), std::ptr::null_mut(), side as isize, side as isize, 8, 4, true, false, NSDeviceRGBColorSpace, objc2_app_kit::NSBitmapFormat::AlphaNonpremultiplied, (side * 4) as isize, 32) else { return };
                std::ptr::copy_nonoverlapping(picture.as_ptr(), rep.bitmapData(), side * side * 4);
                let size = NSSize::new(side as f64 / 2.0, side as f64 / 2.0);
                rep.setSize(size);
                let image = NSImage::initWithSize(NSImage::alloc(), size);
                image.addRepresentation(&rep);
                image.setTemplate(template);
                image.setAccessibilityDescription(Some(&NSString::from_str("Bruh")));
                button.setImage(Some(&image));
            }
            button.setTitle(&NSString::from_str(title));
            button.setToolTip(Some(&NSString::from_str(tip)));
        }
    }
    impl Drop for Bar {
        fn drop(&mut self) {
            let _ = &self.target;
            if let Some(item) = ITEM.with(|i| i.borrow_mut().take()) { NSStatusBar::systemStatusBar().removeStatusItem(&item); }
        }
    }
}

#[cfg(windows)]
mod system {
    use super::{Event, ROWS, tell};
    use std::sync::{Mutex, atomic::{AtomicIsize, Ordering}, mpsc};
    use windows_sys::Win32::{Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM}, Graphics::Gdi::{CreateBitmap, DeleteObject}, System::Threading::GetCurrentThreadId, UI::{Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect, Shell_NotifyIconW}, WindowsAndMessaging::*}};

    const CLICKED: u32 = WM_APP + 1;
    const CHANGED: u32 = WM_APP + 2;
    static NEXT: Mutex<Option<(Vec<u8>, usize, String)>> = Mutex::new(None);
    /// The window the icon hangs from, to ask where it is.
    static WINDOW: AtomicIsize = AtomicIsize::new(0);

    unsafe extern "system" fn hear(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        // SAFETY: the messages of the icon of this window, on its own thread.
        unsafe {
            if message == CLICKED && (l as u32 == WM_LBUTTONUP || l as u32 == WM_RBUTTONUP) {
                let mut at = POINT { x: 0, y: 0 };
                GetCursorPos(&mut at);
                if l as u32 == WM_LBUTTONUP { tell(Event::Click(at.x as f32, at.y as f32)); return 0; }
                let menu = CreatePopupMenu();
                for (title, tag, on) in ROWS.lock().unwrap().clone() {
                    let words: Vec<u16> = title.encode_utf16().chain([0]).collect();
                    if title.is_empty() { AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null()); } else { AppendMenuW(menu, MF_STRING | if on { MF_CHECKED } else { 0 }, tag as usize, words.as_ptr()); }
                }
                // Without this the menu would not close when clicking elsewhere.
                SetForegroundWindow(window);
                let tag = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, window, std::ptr::null());
                DestroyMenu(menu);
                if tag > 0 { tell(Event::Pick(tag as u32)); }
                return 0;
            }
            DefWindowProcW(window, message, w, l)
        }
    }
    /// An icon from RGBA with plain alpha.
    unsafe fn icon(picture: &[u8], side: usize) -> HICON {
        let bgra: Vec<u8> = picture.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        let mask = vec![0u8; side * side / 8 + side * 2];
        // SAFETY: bitmaps of exactly their size, freed once the icon has its copy.
        unsafe {
            let (colour, mask) = (CreateBitmap(side as i32, side as i32, 1, 32, bgra.as_ptr() as *const _), CreateBitmap(side as i32, side as i32, 1, 1, mask.as_ptr() as *const _));
            let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: colour };
            let icon = CreateIconIndirect(&info);
            DeleteObject(colour as _);
            DeleteObject(mask as _);
            icon
        }
    }

    /// The middle of the icon, in pixels of the screen; folded away with the others, Windows says where the arrow is or nothing.
    pub fn middle() -> Option<(f32, f32)> {
        let window = WINDOW.load(Ordering::Relaxed) as HWND;
        if window.is_null() { return None; }
        // SAFETY: a question about our own icon, with both structures of their size.
        unsafe {
            let mut ours: NOTIFYICONIDENTIFIER = std::mem::zeroed();
            (ours.cbSize, ours.hWnd, ours.uID) = (size_of::<NOTIFYICONIDENTIFIER>() as u32, window, 1);
            let mut at: RECT = std::mem::zeroed();
            (Shell_NotifyIconGetRect(&ours, &mut at) == 0).then(|| ((at.left + at.right) as f32 / 2.0, (at.top + at.bottom) as f32 / 2.0))
        }
    }

    pub struct Bar { thread: u32 }
    impl Bar {
        pub fn new() -> Option<Bar> {
            let (send, ready) = mpsc::channel();
            std::thread::Builder::new().name("bandeja".into()).spawn(move || {
                // SAFETY: the window and its icon belong to this thread, which takes them away when it ends.
                unsafe {
                    let class: Vec<u16> = "BruhBandeja".encode_utf16().chain([0]).collect();
                    let mut kind: WNDCLASSW = std::mem::zeroed();
                    kind.lpfnWndProc = Some(hear);
                    kind.lpszClassName = class.as_ptr();
                    RegisterClassW(&kind);
                    let window = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
                    WINDOW.store(window as isize, Ordering::Relaxed);
                    let mut data: NOTIFYICONDATAW = std::mem::zeroed();
                    (data.cbSize, data.hWnd, data.uID, data.uCallbackMessage) = (size_of::<NOTIFYICONDATAW>() as u32, window, 1, CLICKED);
                    let mut added = false;
                    let mut message: MSG = std::mem::zeroed();
                    // The queue exists before anyone is told where to write.
                    PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
                    let _ = send.send(GetCurrentThreadId());
                    PostThreadMessageW(GetCurrentThreadId(), CHANGED, 0, 0);
                    while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                        if message.message != CHANGED { DispatchMessageW(&message); continue; }
                        let Some((picture, side, tip)) = NEXT.lock().unwrap().take() else { continue };
                        let old = data.hIcon;
                        data.hIcon = icon(&picture, side);
                        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
                        data.szTip = [0; 128];
                        for (to, c) in data.szTip.iter_mut().zip(tip.encode_utf16().take(127)) { *to = c; }
                        Shell_NotifyIconW(if added { NIM_MODIFY } else { NIM_ADD }, &data);
                        added = true;
                        if !old.is_null() { DestroyIcon(old); }
                    }
                    WINDOW.store(0, Ordering::Relaxed);
                    Shell_NotifyIconW(NIM_DELETE, &data);
                    DestroyWindow(window);
                }
            }).ok()?;
            Some(Bar { thread: ready.recv().ok()? })
        }
        /// The area of Windows has no room for words beside the icon: the percentage goes in its tip.
        pub fn show(&self, picture: &[u8], side: usize, _template: bool, title: &str, tip: &str) {
            *NEXT.lock().unwrap() = Some((picture.to_vec(), side, format!("{tip}{title}")));
            // SAFETY: a message to our own thread.
            unsafe { PostThreadMessageW(self.thread, CHANGED, 0, 0); }
        }
    }
    impl Drop for Bar { fn drop(&mut self) { unsafe { PostThreadMessageW(self.thread, WM_QUIT, 0, 0); } } }
}

pub use system::{Bar, middle};
#[cfg(target_os = "macos")]
pub use system::{Outside, button, outside, over_icon};
#[cfg(all(target_os = "macos", feature = "puppet"))]
pub use system::{elsewhere, poke, sight};
