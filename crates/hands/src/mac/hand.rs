//! The mouse and the keyboard.
use crate::keys::{Chord, Key, Mods};
use crate::platform::{Input, Point};
use objc2_core_foundation::{CFData, CFRetained, CGPoint};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType, CGMouseButton, CGScrollEventUnit,
    CGWarpMouseCursorPosition,
};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::time::Duration;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: *const c_void;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> *mut c_void;
    fn TISGetInputSourceProperty(source: *mut c_void, key: *const c_void) -> *const CFData;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const c_void,
        key: u16,
        action: u16,
        mods: u32,
        kind: u32,
        options: u32,
        dead: *mut u32,
        most: usize,
        count: *mut usize,
        out: *mut u16,
    ) -> i32;
    fn CFRelease(value: *const c_void);
}
const ESCAPE: u16 = 53;
fn pause(millis: u64) {
    std::thread::sleep(Duration::from_millis(millis));
}
fn mouse() -> Option<CGPoint> {
    CGEvent::new(None).map(|e| CGEvent::location(Some(&e)))
}

/// Clicks of Bruh himself, so they are not taken for the user's.
static MINE: AtomicU32 = AtomicU32::new(0);
static ESCAPES: Mutex<(bool, u32)> = Mutex::new((false, 0));
fn count() -> u32 {
    [CGEventType::LeftMouseDown, CGEventType::RightMouseDown]
        .iter()
        .map(|k| CGEventSource::counter_for_event_type(CGEventSourceStateID::CombinedSessionState, *k))
        .sum()
}
pub fn input() -> Input {
    let at = mouse().unwrap_or(CGPoint::ZERO);
    let down = CGEventSource::key_state(CGEventSourceStateID::CombinedSessionState, ESCAPE);
    let mut escapes = ESCAPES.lock().unwrap();
    if down && !escapes.0 {
        escapes.1 += 1;
    }
    escapes.0 = down;
    Input { mouse: Point { x: at.x, y: at.y }, clicks: count().wrapping_sub(MINE.load(SeqCst)), escapes: escapes.1 }
}
pub fn click(at: Point, right: bool, twice: bool) -> bool {
    let (before, point) = (mouse(), CGPoint { x: at.x, y: at.y });
    let (down, up, button) = if right {
        (CGEventType::RightMouseDown, CGEventType::RightMouseUp, CGMouseButton::Right)
    } else {
        (CGEventType::LeftMouseDown, CGEventType::LeftMouseUp, CGMouseButton::Left)
    };
    let mut done = true;
    'all: for turn in 1..=if twice { 2 } else { 1 } {
        for kind in [down, up] {
            let Some(event) = CGEvent::new_mouse_event(None, kind, point, button) else {
                done = false;
                break 'all;
            };
            CGEvent::set_integer_value_field(Some(&event), CGEventField::MouseEventClickState, turn);
            if kind == down {
                MINE.fetch_add(1, SeqCst);
            }
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
            pause(25);
        }
    }
    // The user's own pointer goes back to where it was.
    before.map(|b| CGWarpMouseCursorPosition(b));
    done
}
pub fn scroll(at: Point, up: bool, distance: f64) -> bool {
    let (before, point) = (mouse(), CGPoint { x: at.x, y: at.y });
    CGWarpMouseCursorPosition(point);
    let (mut left, mut done) = (distance.round() as i32, true);
    while left > 0 && done {
        let step = left.min(60);
        left -= step;
        let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, if up { step } else { -step }, 0, 0);
        done = event.is_some();
        if let Some(event) = event {
            CGEvent::set_location(Some(&event), point);
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        }
        pause(12);
    }
    before.map(|b| CGWarpMouseCursorPosition(b));
    done
}
/// The text goes to the app itself, whatever keyboard there is.
pub fn write(pid: u32, text: &str) -> bool {
    for part in pieces(text) {
        for down in [true, false] {
            let Some(event) = CGEvent::new_keyboard_event(None, 0, down) else { return false };
            // SAFETY: the length is the one of the piece, which is copied.
            unsafe { CGEvent::keyboard_set_unicode_string(Some(&event), part.len() as _, part.as_ptr()) };
            CGEvent::post_to_pid(pid as i32, Some(&event));
        }
        pause(12);
    }
    true
}
/// An event carries few letters. Never half of an emoji.
fn pieces(text: &str) -> Vec<Vec<u16>> {
    let (mut all, mut room) = (vec![Vec::new()], [0u16; 2]);
    for letter in text.chars() {
        let units = letter.encode_utf16(&mut room);
        if all.last().is_some_and(|l: &Vec<u16>| l.len() + units.len() > 18) {
            all.push(Vec::new());
        }
        all.last_mut().unwrap().extend_from_slice(units);
    }
    all.retain(|p| !p.is_empty());
    all
}
fn flags(mods: Mods) -> CGEventFlags {
    [
        (mods.cmd, CGEventFlags::MaskCommand),
        (mods.shift, CGEventFlags::MaskShift),
        (mods.alt, CGEventFlags::MaskAlternate),
        (mods.ctrl, CGEventFlags::MaskControl),
    ]
    .into_iter()
    .filter(|m| m.0)
    .fold(CGEventFlags::empty(), |all, m| all | m.1)
}
fn event(chord: &Chord, down: bool) -> Option<CFRetained<CGEvent>> {
    let event = CGEvent::new_keyboard_event(None, code(chord.key)?, down)?;
    CGEvent::set_flags(Some(&event), flags(chord.mods));
    Some(event)
}
pub fn keys(pid: u32, chord: &Chord) -> bool {
    let (Some(down), Some(up)) = (event(chord, true), event(chord, false)) else { return false };
    CGEvent::post_to_pid(pid as i32, Some(&down));
    CGEvent::post_to_pid(pid as i32, Some(&up));
    true
}
/// The shortcut of macOS to lock the screen, which is for the system and not for an app.
pub fn lock() -> bool {
    let chord = Chord { key: Key::Letter('q'), mods: Mods { ctrl: true, ..Mods::CMD }, name: String::new() };
    let (Some(down), Some(up)) = (event(&chord, true), event(&chord, false)) else { return false };
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&down));
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&up));
    true
}
pub fn code(key: Key) -> Option<u16> {
    const F: [u16; 11] = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103];
    Some(match key {
        Key::Return => 36,
        Key::Tab => 48,
        Key::Space => 49,
        Key::Delete => 51,
        Key::Escape => ESCAPE,
        Key::Left => 123,
        Key::Right => 124,
        Key::Down => 125,
        Key::Up => 126,
        Key::Home => 115,
        Key::End => 119,
        Key::PageUp => 116,
        Key::PageDown => 121,
        Key::F(n) => *F.get(usize::from(n).checked_sub(1)?)?,
        Key::Letter(letter) => *letters().get(&letter)?,
    })
}
/// Which key writes each letter on this keyboard. Without knowing it nothing is pressed: where a French one has «a», an American one has «q», and Command with it closes the app.
pub fn letters() -> HashMap<char, u16> {
    static LAST: Mutex<Option<HashMap<char, u16>>> = Mutex::new(None);
    let now = super::on_main(layout).filter(|l| !l.is_empty());
    let mut last = LAST.lock().unwrap();
    if now.is_some() {
        *last = now;
    }
    last.clone().unwrap_or_default()
}
fn layout() -> HashMap<char, u16> {
    let mut all = HashMap::new();
    // SAFETY: this is only asked on the main thread, as the system wants, and the layout lives as long as its source.
    unsafe {
        let source = TISCopyCurrentKeyboardLayoutInputSource();
        if source.is_null() {
            return all;
        }
        if let Some(data) = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData).as_ref() {
            // The keypad writes the same signs, but it is not the one that is wanted.
            for key in (0u16..128).filter(|k| ![65, 69, 78, 81].contains(k) && !(82..=92).contains(k)) {
                let (mut dead, mut count, mut out) = (0u32, 0usize, [0u16; 4]);
                // Shown as on the key, and without waiting for a second one.
                let done =
                    UCKeyTranslate(data.byte_ptr().cast(), key, 3, 0, u32::from(LMGetKbdType()), 1, &mut dead, 4, &mut count, out.as_mut_ptr());
                let text = String::from_utf16_lossy(&out[..count.min(4)]).to_lowercase();
                let mut letters = text.chars();
                if done == 0
                    && let (Some(letter), None) = (letters.next(), letters.next())
                    && !letter.is_control()
                {
                    all.entry(letter).or_insert(key);
                }
            }
        }
        CFRelease(source);
    }
    all
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_goes_in_pieces_without_breaking_an_emoji() {
        let text = "aaaaaaaaaaaaaaaaa😀bbbbb";
        let all = pieces(text);
        assert!(all.iter().all(|p| p.len() <= 18 && String::from_utf16(p).is_ok()));
        assert_eq!(String::from_utf16(&all.concat()).unwrap(), text);
    }
}
