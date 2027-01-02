//! Every key of Bruh in one place: the ones it comes with, the ones the user chose, what each is called and how it is written. The
//! keys from anywhere go to the system (`float::keys`), the rest to GPUI. Only what differs from the original is kept.
use crate::{NewChat, StopTask, TogglePanel, recent, shortcuts, sides, terminal};
use bruh_system::prefs::Prefs;
use gpui::*;
use std::{collections::HashMap, sync::{RwLock, atomic::{AtomicBool, AtomicU32, Ordering}}};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Act { Capture, Chat, Music, Call, Toggle, Play, Previous, Next, New, Done, Rail, Panel, Canvas, Changes, Terminal, Settings, Inbox, Stop, Recent, Search, Back, Ahead, Lane }
pub const EVERYWHERE: [Act; 8] = [Act::Chat, Act::Music, Act::Call, Act::Toggle, Act::Play, Act::Previous, Act::Next, Act::Capture];
pub const INSIDE: [Act; 15] = [Act::New, Act::Search, Act::Recent, Act::Back, Act::Ahead, Act::Stop, Act::Done, Act::Rail, Act::Lane, Act::Panel, Act::Canvas, Act::Inbox, Act::Changes, Act::Terminal, Act::Settings];
impl Act {
    pub fn everywhere(self) -> bool { EVERYWHERE.contains(&self) }
    pub fn name(self) -> &'static str {
        match self {
            Act::Capture => t!("Adjuntar la ventana activa"), Act::Chat => t!("Abrir o cerrar el chat"), Act::Music => t!("Abrir o cerrar Música"), Act::Call => t!("Hablar"), Act::Toggle => t!("Traer o esconder a Bruh"), Act::Play => t!("Reproducir o pausar"),
            Act::Previous => t!("Canción anterior"), Act::Next => t!("Canción siguiente"), Act::New => t!("Conversación nueva"), Act::Done => t!("Archivar conversación"), Act::Rail => t!("Barra lateral"),
            Act::Panel => t!("Panel derecho"), Act::Canvas => t!("Lienzo"), Act::Changes => t!("Cambios"), Act::Terminal => t!("Terminal"), Act::Settings => t!("Ajustes"), Act::Inbox => t!("Bandeja"), Act::Stop => t!("Detener la respuesta"), Act::Recent => t!("Conversación anterior"), Act::Search => t!("Buscar en todo"), Act::Back => t!("Atrás"), Act::Ahead => t!("Adelante"), Act::Lane => t!("Agentes o hilos en la barra"),
        }
    }
    /// Its name in the file of settings.
    fn row(self) -> String { format!("hotkey.{}", format!("{self:?}").to_lowercase()) }
    fn original(self) -> Keys {
        let mac = cfg!(target_os = "macos");
        Keys::read(match self {
            Act::Capture => if mac { "ctrl-alt-cmd-v" } else { "ctrl-shift-alt-v" }, Act::Chat => if mac { "alt-cmd-b" } else { "ctrl-alt-b" }, Act::Music => if mac { "shift-alt-cmd-b" } else { "ctrl-shift-alt-b" }, Act::Call => "alt-space", Act::Toggle => "shift-alt-space",
            Act::Play => "ctrl-alt-cmd-space", Act::Previous => "ctrl-alt-cmd-left", Act::Next => "ctrl-alt-cmd-right",
            Act::New => if mac { "cmd-n" } else { "ctrl-n" }, Act::Done => if mac { "cmd-d" } else { "ctrl-d" }, Act::Rail => if mac { "cmd-b" } else { "ctrl-b" }, Act::Panel => if mac { "shift-cmd-b" } else { "ctrl-shift-b" },
            Act::Canvas => if mac { "cmd-l" } else { "ctrl-l" }, Act::Changes => if mac { "shift-cmd-d" } else { "ctrl-shift-d" }, Act::Terminal => if mac { "cmd-j" } else { "ctrl-j" }, Act::Settings => if mac { "cmd-," } else { "ctrl-," },
            Act::Inbox => if mac { "cmd-i" } else { "ctrl-i" },
            // On Windows, Ctrl and Escape open the menu of the system.
            Act::Stop => if mac { "cmd-escape" } else { "ctrl-." }, Act::Recent => "ctrl-tab", Act::Search => if mac { "cmd-k" } else { "ctrl-k" },
            Act::Back => if mac { "cmd-[" } else { "ctrl-[" }, Act::Ahead => if mac { "cmd-]" } else { "ctrl-]" }, Act::Lane => "alt-s",
        }).expect("the original keys are well written")
    }
    /// What it does inside Bruh. The ones from anywhere are for `float::hub`.
    pub fn action(self) -> Option<Box<dyn Action>> {
        Some(match self {
            Act::New => Box::new(NewChat), Act::Done => Box::new(shortcuts::ToggleDone), Act::Rail => Box::new(sides::ToggleRail), Act::Panel => Box::new(TogglePanel), Act::Canvas => Box::new(shortcuts::Canvas),
            Act::Changes => Box::new(sides::ShowChanges), Act::Terminal => Box::new(terminal::Toggle), Act::Settings => Box::new(sides::OpenSettings), Act::Inbox => Box::new(shortcuts::Inbox), Act::Stop => Box::new(StopTask), Act::Recent => Box::new(recent::Next), Act::Search => Box::new(crate::palette::Open), Act::Back => Box::new(sides::trail::Back), Act::Ahead => Box::new(sides::trail::Ahead), Act::Lane => Box::new(sides::SwapLane), _ => return None,
        })
    }
}
fn binding(keys: &Keys, action: Box<dyn Action>, cx: &App) -> Option<KeyBinding> { KeyBinding::load(&keys.written(), action, None, false, None, cx).ok() }

/// Some keys pressed at once. `cmd` is Win on Windows.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Keys { pub ctrl: bool, pub shift: bool, pub alt: bool, pub cmd: bool, pub key: String }
impl Keys {
    pub fn of(k: &Keystroke) -> Keys { let m = &k.modifiers; Keys { ctrl: m.control, shift: m.shift, alt: m.alt, cmd: m.platform, key: k.key.to_lowercase() } }
    /// What GPUI would not read is as if it was not there: the file may have been touched by hand.
    pub fn read(text: &str) -> Option<Keys> { Keystroke::parse_with_os(text, OperatingSystem::Mac).ok().map(|k| Keys::of(&k)).filter(|k| !k.key.is_empty()) }
    pub fn written(&self) -> String {
        let mut all = String::new();
        for (on, name) in [(self.ctrl, "ctrl-"), (self.shift, "shift-"), (self.alt, "alt-"), (self.cmd, "cmd-")] { if on { all.push_str(name); } }
        all + &self.key
    }
    fn parts(&self) -> Vec<String> {
        let mac = cfg!(target_os = "macos");
        let mut all: Vec<String> = [(self.ctrl, "⌃", "Ctrl"), (self.shift, "⇧", t!("Mayús")), (self.alt, "⌥", "Alt"), (self.cmd, "⌘", "Win")].into_iter().filter(|m| m.0).map(|m| if mac { m.1 } else { m.2 }.to_owned()).collect();
        all.push(match self.key.as_str() { "space" => t!("Espacio").into(), "left" => "←".into(), "right" => "→".into(), "up" => "↑".into(), "down" => "↓".into(), "enter" => if mac { "↩" } else { t!("Intro") }.into(), "tab" => "⇥".into(), "escape" => "esc".into(), "backspace" => "⌫".into(), "delete" => "⌦".into(), "home" => "↖".into(), "end" => "↘".into(), "pageup" => "⇞".into(), "pagedown" => "⇟".into(), other => other.to_uppercase() });
        all
    }
    /// Apart, as the keycaps of the settings.
    pub fn caps(&self) -> String { self.parts().join(" ") }
    /// Together, as a label says them.
    pub fn label(&self) -> String { self.parts().join(if cfg!(target_os = "macos") { "" } else { "+" }) }
    /// Why it cannot be the one of `act`, in words for the user.
    pub fn refused(&self, act: Act) -> Option<String> {
        let command = if cfg!(target_os = "macos") { self.cmd } else { self.ctrl };
        let function = self.key.len() > 1 && self.key.starts_with('f') && self.key[1..].parse::<u8>().is_ok();
        if !function && !(self.cmd || self.ctrl || self.alt) { return Some(if cfg!(target_os = "macos") { t!("Añade ⌘, ⌥ o ⌃.") } else { t!("Añade Ctrl o Alt.") }.into()); }
        // ⌥ and a letter writes signs in many keyboards: inside the chat it would take them from the field.
        // The one of the bar comes so, and only takes it while the bar is divided.
        if !act.everywhere() && act != Act::Lane && !function && self.alt && !self.cmd && !self.ctrl { return Some(t!("Esas escriben signos. Añade otra tecla.").into()); }
        if act.everywhere() && crate::float::keys::code(&self.key).is_none() { return Some(t!("Esa tecla no sirve desde otras apps.").into()); }
        let plain = command && !self.alt && !(self.ctrl && self.cmd);
        let own = ["q", "w", "c", "v", "x", "a", "z", "h", "m", "f", "space", "enter", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];
        // The system goes between apps with it on the Mac. On Windows that is Alt.
        if plain && self.key == "tab" && cfg!(target_os = "macos") { return Some(t!("Esas ya tienen un uso fijo.").into()); }
        if plain && (!self.shift && own.contains(&self.key.as_str()) || self.shift && ["z", "3", "4", "5"].contains(&self.key.as_str())) { return Some(t!("Esas ya tienen un uso fijo.").into()); }
        EVERYWHERE.iter().chain(&INSIDE).find(|&&o| o != act && of(o).as_ref() == Some(self)).map(|o| tf!("Ya es de «{}».", o.name()))
    }
}

/// What the user changed: other keys, or none.
static OWN: RwLock<Option<HashMap<Act, Option<Keys>>>> = RwLock::new(None);
/// Goes up with each change, for who holds the keys of the system to take them again.
static TURN: AtomicU32 = AtomicU32::new(0);
/// While some are being recorded nobody else hears them.
static PAUSED: AtomicBool = AtomicBool::new(false);
pub fn turn() -> u32 { TURN.load(Ordering::Relaxed) }
pub fn paused() -> bool { PAUSED.load(Ordering::Relaxed) }

pub fn own(act: Act) -> bool { OWN.read().unwrap().as_ref().is_some_and(|o| o.contains_key(&act)) }
pub fn of(act: Act) -> Option<Keys> { match OWN.read().unwrap().as_ref().and_then(|o| o.get(&act)) { Some(own) => own.clone(), None => Some(act.original()) } }
/// The ones that work now: the chat may have had to settle for its second choice.
pub fn shown(act: Act) -> Option<Keys> { if act == Act::Chat && !own(act) && crate::float::keys::second() { Keys::read("ctrl-alt-b") } else { of(act) } }
/// As a label says them; nothing when it has none or another app has them.
pub fn label(act: Act) -> String { shown(act).filter(|_| !act.everywhere() || !crate::float::keys::taken(act)).map(|k| k.label()).unwrap_or_default() }

/// Once, before anything is bound.
pub fn load(prefs: &Prefs) {
    let own = EVERYWHERE.iter().chain(&INSIDE).filter_map(|&act| prefs.get::<String>(&act.row()).and_then(|text| if text.is_empty() { Some((act, None)) } else { Keys::read(&text).map(|k| (act, Some(k))) })).collect();
    *OWN.write().unwrap() = Some(own);
    TURN.fetch_add(1, Ordering::Relaxed);
}
#[derive(Clone, PartialEq, Debug)]
pub enum Choice { Original, None, These(Keys) }
/// Changes the ones of `act`, at once and for the next times.
pub fn choose(act: Act, choice: Choice, prefs: &Prefs, cx: &mut App) {
    let choice = match choice { Choice::These(k) if k == act.original() => Choice::Original, other => other };
    let before = of(act).zip(act.action());
    {
        let mut own = OWN.write().unwrap();
        let own = own.get_or_insert_with(HashMap::new);
        match &choice { Choice::Original => { own.remove(&act); } Choice::None => { own.insert(act, None); } Choice::These(k) => { own.insert(act, Some(k.clone())); } }
    }
    match choice { Choice::Original => prefs.forget(&act.row()), Choice::None => prefs.set(&act.row(), ""), Choice::These(k) => prefs.set(&act.row(), k.written()) }
    TURN.fetch_add(1, Ordering::Relaxed);
    // The keymap only grows: the ones before are taken from this action, not from whoever else has them, and all are said again.
    let off = before.and_then(|(keys, action)| binding(&keys, Box::new(Unbind(action.name().into())), cx));
    cx.bind_keys(off);
    bind(cx);
}
pub fn bind(cx: &mut App) {
    let mut all: Vec<KeyBinding> = INSIDE.iter().filter_map(|&act| binding(&of(act)?, act.action()?, cx)).collect();
    // The same with ⇧ goes the other way, unless they are the keys of something else.
    let back = of(Act::Recent).filter(|k| !k.shift).map(|k| Keys { shift: true, ..k }).filter(|k| !INSIDE.iter().any(|&act| of(act).as_ref() == Some(k)));
    all.extend(back.and_then(|k| binding(&k, Box::new(recent::Back), cx)));
    cx.bind_keys(all);
    // The menu bar writes the keys it finds when it is made.
    shortcuts::menus(cx);
}

/// Why the original ones cannot come back: another took them meanwhile.
pub fn back(act: Act) -> Option<String> { act.original().refused(act) }

/// The one being recorded. While it lives the keys do nothing else; letting go of it gives them back.
pub struct Recording { pub act: Act, pub said: Option<String>, _heard: Subscription }
impl Recording {
    pub fn new(act: Act, cx: &mut App, mut heard: impl FnMut(Keys, &mut App) + 'static) -> Recording {
        PAUSED.store(true, Ordering::Relaxed);
        Recording { act, said: None, _heard: cx.intercept_keystrokes(move |e, _, cx| { cx.stop_propagation(); heard(Keys::of(&e.keystroke), cx); }) }
    }
}
impl Drop for Recording { fn drop(&mut self) { PAUSED.store(false, Ordering::Relaxed); } }

#[cfg(test)]
mod tests {
    // By name: `gpui::*` brings a `test` of its own.
    use super::{Act, EVERYWHERE, INSIDE, Keys};
    #[test]
    fn the_original_ones_are_all_different_and_allowed() {
        let all: Vec<Act> = EVERYWHERE.iter().chain(&INSIDE).copied().collect();
        for (i, a) in all.iter().enumerate() { for b in &all[i + 1..] { assert_ne!(a.original(), b.original(), "{a:?} {b:?}"); } }
        for a in all { assert_eq!(a.original().refused(a), None, "{a:?}"); assert_eq!(Keys::read(&a.original().written()), Some(a.original())); }
    }
    #[test]
    fn what_cannot_be_is_said() {
        let of = |t: &str| Keys::read(t).unwrap();
        let main = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
        assert!(of("k").refused(Act::Canvas).is_some());
        assert!(of("alt-k").refused(Act::Canvas).is_some() && of("alt-k").refused(Act::Call).is_none());
        assert!(of(&format!("{main}-c")).refused(Act::Canvas).is_some());
        assert_eq!(of(&format!("{main}-n")).refused(Act::Canvas).as_deref(), Some("Ya es de «Conversación nueva»."));
        assert!(of(&format!("{main}-u")).refused(Act::Canvas).is_none() && of("f6").refused(Act::Canvas).is_none());
        assert!(Keys::read("").is_none());
    }
    #[test]
    #[cfg(target_os = "macos")]
    fn written_as_the_mac_does() { let k = Keys::read("ctrl-alt-cmd-space").unwrap(); assert_eq!((k.label().as_str(), k.caps().as_str()), ("⌃⌥⌘Espacio", "⌃ ⌥ ⌘ Espacio")); assert_eq!(Act::Changes.original().label(), "⇧⌘D"); }
}
