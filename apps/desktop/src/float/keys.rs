//! The keys that work from anywhere, as on the Mac (`registerShortcut`): which are they is in `hotkeys`, and here they are asked of
//! the system, so no permission is needed. They are taken again when the user changes them and let go while some are being recorded.
use crate::hotkeys::{self, Act, EVERYWHERE, Keys as Combo};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

fn number(act: Act) -> u32 { EVERYWHERE.iter().position(|&a| a == act).map_or(0, |i| i as u32 + 1) }
/// The ones another app already has, by number, for Ajustes › Atajos to say it.
static TAKEN: AtomicU32 = AtomicU32::new(0);
pub fn taken(act: Act) -> bool { TAKEN.load(Ordering::Relaxed) & (1 << number(act)) != 0 }
/// The chat has a second choice on the Mac, ⌃ ⌥ B: whether it is the one that could be had.
static SECOND: AtomicBool = AtomicBool::new(false);
pub fn second() -> bool { SECOND.load(Ordering::Relaxed) }
/// The key of the keyboard behind a name, for the system: letters, figures, arrows and the like. Signs move from one keyboard to another.
pub fn code(key: &str) -> Option<u32> {
    #[cfg(target_os = "macos")]
    const NAMES: [(&str, u32); 64] = [("a", 0), ("s", 1), ("d", 2), ("f", 3), ("h", 4), ("g", 5), ("z", 6), ("x", 7), ("c", 8), ("v", 9), ("b", 11), ("q", 12), ("w", 13), ("e", 14), ("r", 15), ("y", 16), ("t", 17), ("1", 18), ("2", 19), ("3", 20), ("4", 21), ("6", 22),
        ("5", 23), ("9", 25), ("7", 26), ("8", 28), ("0", 29), ("o", 31), ("u", 32), ("i", 34), ("p", 35), ("enter", 36), ("l", 37), ("j", 38), ("k", 40), ("n", 45), ("m", 46), ("tab", 48), ("space", 49), ("backspace", 51), ("home", 115), ("pageup", 116), ("delete", 117), ("end", 119), ("pagedown", 121),
        ("left", 123), ("right", 124), ("down", 125), ("up", 126), ("f1", 122), ("f2", 120), ("f3", 99), ("f4", 118), ("f5", 96), ("f6", 97), ("f7", 98), ("f8", 100), ("f9", 101), ("f10", 109), ("f11", 103), ("f12", 111), ("f13", 105), ("f14", 107), ("f15", 113)];
    #[cfg(not(target_os = "macos"))]
    const NAMES: [(&str, u32); 25] = [("space", 0x20), ("enter", 0x0D), ("tab", 0x09), ("backspace", 0x08), ("delete", 0x2E), ("home", 0x24), ("end", 0x23), ("pageup", 0x21), ("pagedown", 0x22), ("left", 0x25), ("up", 0x26), ("right", 0x27), ("down", 0x28),
        ("f1", 0x70), ("f2", 0x71), ("f3", 0x72), ("f4", 0x73), ("f5", 0x74), ("f6", 0x75), ("f7", 0x76), ("f8", 0x77), ("f9", 0x78), ("f10", 0x79), ("f11", 0x7A), ("f12", 0x7B)];
    #[cfg(not(target_os = "macos"))]
    if let [c @ (b'a'..=b'z' | b'0'..=b'9')] = key.as_bytes() { return Some(c.to_ascii_uppercase() as u32); }
    NAMES.iter().find(|n| n.0 == key).map(|n| n.1)
}
/// The last one pressed, until it is looked at. There is only one Bruh to hear them.
static PRESSED: AtomicU32 = AtomicU32::new(0);
fn hear(id: u32) { PRESSED.store(id, Ordering::Relaxed); }

#[cfg(target_os = "macos")]
mod system {
    use std::ffi::c_void;
    #[repr(C)] struct Spec { class: u32, kind: u32 }
    #[repr(C)] #[derive(Clone, Copy)] struct Id { signature: u32, id: u32 }
    type Handler = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> *mut c_void;
        fn InstallEventHandler(target: *mut c_void, handler: Handler, count: usize, specs: *const Spec, data: *mut c_void, out: *mut *mut c_void) -> i32;
        fn RemoveEventHandler(handler: *mut c_void) -> i32;
        fn RegisterEventHotKey(code: u32, modifiers: u32, id: Id, target: *mut c_void, options: u32, out: *mut *mut c_void) -> i32;
        fn UnregisterEventHotKey(key: *mut c_void) -> i32;
        fn GetEventParameter(event: *mut c_void, name: u32, kind: u32, actual: *mut u32, size: usize, out_size: *mut usize, data: *mut c_void) -> i32;
    }
    /// `BRUH`, the signature the Mac app uses.
    const OURS: u32 = 0x4252_5548;
    unsafe extern "C" fn heard(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
        let mut id = Id { signature: 0, id: 0 };
        // 'bruh' of kEventParamDirectObject `----` as `hkid`.
        let got = unsafe { GetEventParameter(event, u32::from_be_bytes(*b"----"), u32::from_be_bytes(*b"hkid"), std::ptr::null_mut(), size_of::<Id>(), std::ptr::null_mut(), &mut id as *mut _ as *mut c_void) };
        if got != 0 || id.signature != OURS { return -9874; }
        super::hear(id.id);
        0
    }
    pub struct Held { handler: *mut c_void, keys: Vec<*mut c_void> }
    pub fn hold(wanted: &[(u32, super::Combo)]) -> Held {
        // SAFETY: Carbon, on the thread of the interface; what is registered here is released on drop.
        unsafe {
            let target = GetApplicationEventTarget();
            let spec = Spec { class: u32::from_be_bytes(*b"keyb"), kind: 5 };
            let mut handler = std::ptr::null_mut();
            InstallEventHandler(target, heard, 1, &spec, std::ptr::null_mut(), &mut handler);
            let mut keys = vec![];
            let mut ask = |code: u32, mods: u32, id: u32| {
                let mut key = std::ptr::null_mut();
                let had = RegisterEventHotKey(code, mods, Id { signature: OURS, id }, target, 0, &mut key) == 0;
                if had { keys.push(key); }
                had
            };
            let mut taken = 0u32;
            super::SECOND.store(false, super::Ordering::Relaxed);
            for (id, k) in wanted {
                let Some(code) = super::code(&k.key) else { continue };
                let mods = k.cmd as u32 * 0x100 | k.shift as u32 * 0x200 | k.alt as u32 * 0x800 | k.ctrl as u32 * 0x1000;
                if ask(code, mods, *id) { continue; }
                // Only for who never chose them.
                let second = *id == super::number(super::Act::Chat) && !super::hotkeys::own(super::Act::Chat) && ask(11, 0x1800, *id);
                if second { super::SECOND.store(true, super::Ordering::Relaxed); } else { taken |= 1 << id; }
            }
            super::TAKEN.store(taken, super::Ordering::Relaxed);
            Held { handler, keys }
        }
    }
    impl Drop for Held {
        fn drop(&mut self) {
            unsafe {
                for key in self.keys.drain(..) { UnregisterEventHotKey(key); }
                if !self.handler.is_null() { RemoveEventHandler(self.handler); }
            }
        }
    }
}

#[cfg(windows)]
mod system {
    use windows_sys::Win32::{System::Threading::GetCurrentThreadId, UI::{Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, UnregisterHotKey}, WindowsAndMessaging::{GetMessageW, MSG, PostThreadMessageW, WM_HOTKEY, WM_QUIT}}};
    /// A thread of its own hears them, asleep until one comes.
    pub struct Held { thread: u32 }
    pub fn hold(wanted: &[(u32, super::Combo)]) -> Held {
        let wanted = wanted.to_vec();
        let (send, ready) = std::sync::mpsc::channel();
        std::thread::Builder::new().name("teclas".into()).spawn(move || {
            // SAFETY: the keys belong to this thread and are let go by it.
            unsafe {
                let mut taken = 0u32;
                for (id, k) in &wanted {
                    let Some(code) = super::code(&k.key) else { continue };
                    let mods = [(k.ctrl, MOD_CONTROL), (k.shift, MOD_SHIFT), (k.alt, MOD_ALT), (k.cmd, MOD_WIN)].into_iter().filter(|m| m.0).fold(MOD_NOREPEAT, |all, m| all | m.1);
                    if RegisterHotKey(std::ptr::null_mut(), *id as i32, mods, code) == 0 { taken |= 1 << id; }
                }
                super::TAKEN.store(taken, super::Ordering::Relaxed);
                let _ = send.send(GetCurrentThreadId());
                let mut message: MSG = std::mem::zeroed();
                while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 { if message.message == WM_HOTKEY { super::hear(message.wParam as u32); } }
                for id in 1..=7 { UnregisterHotKey(std::ptr::null_mut(), id); }
            }
        }).expect("a thread for the keys");
        Held { thread: ready.recv().unwrap_or(0) }
    }
    impl Drop for Held { fn drop(&mut self) { if self.thread != 0 { unsafe { PostThreadMessageW(self.thread, WM_QUIT, 0, 0); } } } }
}

pub struct Keys { held: Option<system::Held>, turn: u32 }
impl Keys {
    pub fn new() -> Keys { PRESSED.store(0, Ordering::Relaxed); let mut all = Keys { held: None, turn: 0 }; all.take(); all }
    fn take(&mut self) {
        // The ones before are let go first, or they would be the other app that has them.
        self.held = None;
        self.turn = hotkeys::turn();
        let wanted: Vec<(u32, Combo)> = EVERYWHERE.iter().filter_map(|&act| hotkeys::of(act).map(|k| (number(act), k))).collect();
        self.held = Some(system::hold(&wanted));
    }
    pub fn pressed(&mut self) -> Option<Act> {
        if hotkeys::paused() { self.held = None; } else if self.held.is_none() || self.turn != hotkeys::turn() { self.take(); }
        match PRESSED.swap(0, Ordering::Relaxed) { 0 => None, n => EVERYWHERE.get(n as usize - 1).copied() }
    }
}
