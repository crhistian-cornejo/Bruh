//! «cmd+shift+s» as a key and its modifiers, and which of them only move or look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    /// Command on the Mac, Control on Windows: the one of the shortcuts.
    pub cmd: bool,
    pub shift: bool,
    pub alt: bool,
    /// Control on the Mac. On Windows it is already `cmd`.
    pub ctrl: bool,
    /// The key of Windows. The Mac has none.
    pub win: bool,
}
impl Mods {
    pub const NONE: Mods = Mods { cmd: false, shift: false, alt: false, ctrl: false, win: false };
    pub const CMD: Mods = Mods { cmd: true, ..Mods::NONE };
    fn only_shift(self) -> bool {
        Mods { shift: false, ..self } == Mods::NONE
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Letter(char),
    Return,
    Tab,
    Space,
    Delete,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    F(u8),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chord {
    pub key: Key,
    pub mods: Mods,
    pub name: String,
}
fn special(name: &str) -> Option<Key> {
    Some(match name {
        "return" | "enter" | "intro" => Key::Return,
        "tab" => Key::Tab,
        "space" | "espacio" => Key::Space,
        "delete" | "backspace" => Key::Delete,
        "escape" | "esc" => Key::Escape,
        "left" => Key::Left,
        "right" => Key::Right,
        "up" => Key::Up,
        "down" => Key::Down,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "f1" | "f2" | "f3" | "f4" | "f5" | "f6" | "f11" => Key::F(name[1..].parse().ok()?),
        _ => return None,
    })
}
pub fn chord(text: &str) -> Option<Chord> {
    chord_on(text, cfg!(windows))
}
/// On Windows «cmd» and «ctrl» are the same key, so that a model that thinks of a Mac gets the shortcut it meant.
pub fn chord_on(text: &str, windows: bool) -> Option<Chord> {
    let (mut mods, mut found) = (Mods::NONE, None);
    for part in text.to_lowercase().split('+').filter(|p| !p.is_empty()).map(str::trim) {
        match part {
            "cmd" | "command" | "⌘" => mods.cmd = true,
            "shift" | "mayus" | "⇧" => mods.shift = true,
            "alt" | "option" | "opt" | "⌥" => mods.alt = true,
            "ctrl" | "control" | "⌃" if windows => mods.cmd = true,
            "ctrl" | "control" | "⌃" => mods.ctrl = true,
            "win" | "windows" | "super" | "⊞" if windows => mods.win = true,
            _ => {
                let mut letters = part.chars();
                let key = special(part).or_else(|| letters.next().filter(|_| letters.next().is_none()).map(Key::Letter))?;
                if found.replace((key, part.to_owned())).is_some() {
                    return None;
                }
            }
        }
    }
    found.map(|(key, name)| Chord { key, mods, name })
}
/// Keys that write nothing wherever the cursor is.
pub fn moves(name: &str) -> bool {
    ["left", "right", "up", "down", "home", "end", "pageup", "pagedown", "tab", "esc", "escape"].contains(&name)
}
/// Keys that only move or look. Any other combination is asked every time.
pub fn harmless(name: &str, mods: Mods) -> bool {
    // With the key of Windows, or Alt there, the arrows and Escape already do things to the whole computer.
    if mods.win {
        return false;
    }
    if moves(name) {
        return true;
    }
    if mods.cmd && !mods.ctrl && !mods.alt {
        return ["a", "c", "f", "g", "l", "t", "n", "r", "z", "+", "-", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"].contains(&name);
    }
    mods.only_shift() && name.chars().count() == 1
}
pub fn edits(name: &str, mods: Mods) -> bool {
    mods == Mods::CMD && ["s", "v", "x", "b", "i", "u", "w"].contains(&name)
}
