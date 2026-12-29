//! The mouse and the keyboard. Here the keys go to whatever is in front, so that is looked at again before each piece.
use super::eye;
use crate::keys::{Chord, Key};
use crate::platform::{App, Input, Point};
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardLayout, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, MapVirtualKeyExW, SendInput, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE,
    VK_F1, VK_HOME, VK_LBUTTON, VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT, VK_PRIOR, VK_RBUTTON, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
    VkKeyScanExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowThreadProcessId, SM_SWAPBUTTON, SetCursorPos,
};

fn pause(millis: u64) {
    std::thread::sleep(Duration::from_millis(millis));
}
fn mouse() -> POINT {
    let mut at = POINT::default();
    let _ = unsafe { GetCursorPos(&mut at) };
    at
}
fn send(all: &[INPUT]) -> bool {
    unsafe { SendInput(all, size_of::<INPUT>() as i32) == all.len() as u32 }
}
fn button(flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, mouseData: data as u32, ..Default::default() } } }
}
fn key(code: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: code, wScan: scan, dwFlags: flags, ..Default::default() } } }
}
/// A key of the keyboard, down or up.
fn stroke(code: VIRTUAL_KEY, up: bool) -> INPUT {
    // The arrows and their neighbours share numbers with the keypad.
    let far = [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_LWIN].contains(&code);
    let flags = if far { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) } | if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    key(code, unsafe { MapVirtualKeyExW(u32::from(code.0), MAPVK_VK_TO_VSC, None) } as u16, flags)
}

/// What the user pressed, counted by its edges. Whoever presses for Bruh holds this meanwhile, so his own are not taken for the user's.
#[derive(Default)]
struct Seen {
    begun: bool,
    down: [bool; 3],
    counts: [u32; 3],
}
static SEEN: Mutex<Seen> = Mutex::new(Seen { begun: false, down: [false; 3], counts: [0; 3] });
impl Seen {
    fn look(&mut self, mine: bool) {
        for (i, code) in [VK_LBUTTON, VK_RBUTTON, VK_ESCAPE].into_iter().enumerate() {
            // The last bit says that it was pressed since the last time, even if it is up again.
            let state = unsafe { GetAsyncKeyState(i32::from(code.0)) };
            let down = state < 0;
            if (down || state & 1 != 0) && !self.down[i] && self.begun && !mine {
                self.counts[i] += 1;
            }
            self.down[i] = down;
        }
        self.begun = true;
    }
}
pub fn input() -> Input {
    let (mut seen, at) = (SEEN.lock().unwrap(), mouse());
    seen.look(false);
    Input { mouse: Point { x: f64::from(at.x), y: f64::from(at.y) }, clicks: seen.counts[0] + seen.counts[1], escapes: seen.counts[2] }
}
/// Puts the pointer there, does something and leaves the pointer where the user had it.
fn over(at: Point, work: impl FnOnce() -> bool) -> bool {
    let mut seen = SEEN.lock().unwrap();
    seen.look(false);
    let (before, there) = (mouse(), POINT { x: at.x.round() as i32, y: at.y.round() as i32 });
    let moved = unsafe { SetCursorPos(there.x, there.y) }.is_ok();
    pause(10);
    // If the user moved it meanwhile, the click would land in another place.
    let done = moved && mouse() == there && work();
    pause(30);
    let _ = unsafe { SetCursorPos(before.x, before.y) };
    seen.look(true);
    done
}
pub fn click(at: Point, right: bool, twice: bool) -> bool {
    // For someone who uses the mouse with the left hand the buttons are the other way round.
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let (down, up) = if right != swapped { (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP) } else { (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) };
    let once = [button(down, 0), button(up, 0)];
    over(at, || send(&if twice { [once, once].concat() } else { once.to_vec() }))
}
pub fn scroll(at: Point, up: bool, distance: f64) -> bool {
    // A notch moves about a hundred points, and many apps only understand whole ones.
    let notches = (distance / 100.0).round().max(1.0) as i32;
    over(at, || {
        (0..notches).all(|_| {
            pause(12);
            send(&[button(MOUSEEVENTF_WHEEL, if up { 120 } else { -120 })])
        })
    })
}
fn ahead(app: &App) -> bool {
    eye::front().is_some_and(|w| eye::pid(w) == app.pid)
}
pub fn write(app: &App, text: &str) -> bool {
    let letters: Vec<char> = text.replace("\r\n", "\n").chars().collect();
    for piece in letters.chunks(16) {
        let mut all = Vec::with_capacity(piece.len() * 4);
        for letter in piece {
            match letter {
                '\n' | '\r' => all.extend([stroke(VK_RETURN, false), stroke(VK_RETURN, true)]),
                '\t' => all.extend([stroke(VK_TAB, false), stroke(VK_TAB, true)]),
                // The letter itself, whatever keyboard there is.
                _ => all.extend(letter.encode_utf16(&mut [0; 2]).iter().flat_map(|unit| {
                    [key(VIRTUAL_KEY(0), *unit, KEYEVENTF_UNICODE), key(VIRTUAL_KEY(0), *unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]
                })),
            }
        }
        if !ahead(app) || !send(&all) {
            return false;
        }
        pause(6);
    }
    true
}
pub fn keys(app: &App, chord: &Chord) -> bool {
    let Some(code) = code(chord.key) else { return false };
    let mods = [(chord.mods.win, VK_LWIN), (chord.mods.cmd || chord.mods.ctrl, VK_CONTROL), (chord.mods.alt, VK_MENU), (chord.mods.shift, VK_SHIFT)];
    let mut all: Vec<VIRTUAL_KEY> = mods.into_iter().filter(|m| m.0).map(|m| m.1).collect();
    all.push(code);
    // In one go, so nothing of the user gets in between and no key stays down.
    let strokes: Vec<INPUT> = all.iter().map(|k| stroke(*k, false)).chain(all.iter().rev().map(|k| stroke(*k, true))).collect();
    let mut seen = SEEN.lock().unwrap();
    seen.look(false);
    let done = ahead(app) && send(&strokes);
    if code == VK_ESCAPE {
        pause(10);
        seen.look(true);
    }
    done
}
pub fn code(key: Key) -> Option<VIRTUAL_KEY> {
    Some(match key {
        Key::Return => VK_RETURN,
        Key::Tab => VK_TAB,
        Key::Space => VK_SPACE,
        Key::Delete => VK_BACK,
        Key::Escape => VK_ESCAPE,
        Key::Left => VK_LEFT,
        Key::Right => VK_RIGHT,
        Key::Up => VK_UP,
        Key::Down => VK_DOWN,
        Key::Home => VK_HOME,
        Key::End => VK_END,
        Key::PageUp => VK_PRIOR,
        Key::PageDown => VK_NEXT,
        Key::F(n) => VIRTUAL_KEY(VK_F1.0 + u16::from(n.checked_sub(1)?)),
        Key::Letter(letter) => {
            let mut units = [0u16; 2];
            let &[unit] = &*letter.encode_utf16(&mut units) else { return None };
            // The keyboard of the app in front: each one may have its own. One that needs Shift for the letter would be another shortcut.
            let found = unsafe { VkKeyScanExW(unit, GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None))) };
            VIRTUAL_KEY(u16::try_from(found).ok().filter(|f| f >> 8 == 0)?)
        }
    })
}
