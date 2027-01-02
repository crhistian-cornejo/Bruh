//! What Return does with what is written, alone and with ⌘ or ⌥, as the user chose it. It only matters while a task is at work:
//! without one, all of them send it, but for the one that parts the line.
use super::*;
use crate::room::settings::kit;
use bruh_lang::mark;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does { /** Into the task at work. */ Add, /** Stops it and goes now. */ Cut, /** When it ends. */ Queue, /** Another line. */ Line }
impl Does {
    const ALL: [Does; 4] = [Does::Add, Does::Cut, Does::Queue, Does::Line];
    fn title(self) -> &'static str { match self { Does::Add => mark!("Añadir a la tarea"), Does::Cut => mark!("Interrumpir"), Does::Queue => mark!("Dejar en cola"), Does::Line => mark!("Salto de línea") } }
    fn key(self) -> &'static str { match self { Does::Add => "add", Does::Cut => "cut", Does::Queue => "queue", Does::Line => "line" } }
}
/// Return, and with what.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum With { Nothing, Main, Alt }
impl With {
    pub const PLAIN: &'static str = "enterDoes";
    pub const MAIN: &'static str = "enterMainDoes";
    pub const ALT: &'static str = "enterAltDoes";
    pub fn pref(self) -> &'static str { match self { With::Nothing => With::PLAIN, With::Main => With::MAIN, With::Alt => With::ALT } }
    fn usual(self) -> Does { match self { With::Nothing => Does::Add, With::Main => Does::Queue, With::Alt => Does::Cut } }
    fn read(self, kept: &str) -> Does { Does::ALL.into_iter().find(|d| d.key() == kept).unwrap_or(self.usual()) }
}
pub fn does(room: &Room, with: With) -> Does { with.read(&room.body.prefs.text(with.pref())) }

/// Return in the field, before it has it: only what the field does not know how to do by itself.
pub fn key(room: &mut Room, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let m = &stroke.modifiers;
    if stroke.key != "enter" || m.shift || m.function || !room.fields.text.focus_handle(cx).is_focused(window) || menu::is_open(cx) || picker::is_open(room) { return false; }
    let with = match (m.secondary(cx), m.alt) { (false, false) if !m.platform && !m.control => With::Nothing, (true, false) => With::Main, (false, true) if !m.platform && !m.control => With::Alt, _ => return false };
    match does(room, with) {
        Does::Line => room.fields.text.update(cx, |f, cx| f.insert("\n", window, cx)),
        what if with == With::Alt => room.send_as(what, window, cx),
        _ => return false,
    }
    true
}
/// The rows of the settings.
pub fn rows(room: &mut Room, lit: impl Fn(&Room, &'static str) -> bool, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let main = if cfg!(target_os = "macos") { mark!("⌘ Intro") } else { mark!("Ctrl Intro") };
    let alt = if cfg!(target_os = "macos") { mark!("⌥ Intro") } else { mark!("Alt Intro") };
    [(With::Nothing, "enter-plain", mark!("Intro"), t!("Mientras una tarea trabaja. Sin ninguna, envía.")), (With::Main, "enter-main", main, ""), (With::Alt, "enter-alt", alt, "")].into_iter().map(|(with, id, name, note)| {
        let options = Does::ALL.into_iter().map(|d| (d.key().into(), bruh_lang::tr(d.title()).into())).collect();
        let control = kit::menu(id, with.pref(), options, does(room, with).key().into(), cx, |room, key, choice, cx| { room.body.prefs.set(key, choice); cx.notify(); });
        kit::row(bruh_lang::tr(name), note, None, Some(control), lit(room, name), cx).into_any_element()
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::{Does, With};
    #[test]
    fn what_was_kept_is_read_and_the_rest_is_the_usual() {
        assert_eq!([With::Nothing, With::Main, With::Alt].map(|w| w.read("")), [Does::Add, Does::Queue, Does::Cut]);
        for with in [With::Nothing, With::Main, With::Alt] { for does in Does::ALL { assert_eq!(with.read(does.key()), does); } }
    }
}
