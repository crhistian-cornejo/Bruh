//! The keys and the menu of the app, and what the keys from anywhere open: `AppDelegate+Shortcuts.swift`, `main.swift` and the
//! keys of `RoomView.swift`. On Windows, Ctrl where the Mac has ⌘.
use crate::{NewChat, Quit, TogglePanel, float, room::{Room, Side}, sides, stage::{self, Page, Shape}};
use gpui::*;
use gpui_component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};

actions!(shortcuts, [ToggleDone, Canvas, Inbox, Minimize, Zoom]);

/// The window there is, for what comes with no window of its own, as an item of the menu.
struct Main { room: WeakEntity<Room>, window: AnyWindowHandle }
impl Global for Main {}

/// Something for the room, with its window. Later: what asks may be inside it.
pub fn ask(cx: &mut App, what: impl FnOnce(&mut Room, &mut Window, &mut Context<Room>) + 'static) {
    let Some((room, window)) = cx.try_global::<Main>().map(|m| (m.room.clone(), m.window)) else { return };
    cx.defer(move |cx| { let _ = window.update(cx, |_, window, cx| { let _ = room.update(cx, |room, cx| { what(room, window, cx); cx.notify(); }); }); });
}

/// To the clipboard, with the sound that says it is there: a menu closes before showing anything.
pub fn copy(text: impl Into<String>, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.into()));
    ask(cx, |room, _, _| room.body.chimes.play(bruh_system::chime::Chime::Copy));
}

/// The keys of the chat that the other parts do not bind, and the menus of the bar of the Mac.
pub fn install(room: &Entity<Room>, window: &mut Window, cx: &mut App) {
    cx.set_global(Main { room: room.downgrade(), window: window.window_handle() });
    #[cfg(target_os = "macos")]
    cx.bind_keys([KeyBinding::new("cmd-m", Minimize, None)]);
    cx.on_action(|_: &ToggleDone, cx| ask(cx, |room, window, cx| room.toggle_done(window, cx)));
    cx.on_action(|_: &Canvas, cx| ask(cx, |room, _, cx| room.open_canvas(cx)));
    // In the window its key goes in and back, as its row of the rail does: it never puts the window away.
    cx.on_action(|_: &Inbox, cx| ask(cx, |room, window, cx| {
        let there = room.parts.stage.shape == Shape::Room && room.parts.stage.page == Page::Inbox && room.side != Some(Side::Settings);
        page(room, if there { Page::Chat } else { Page::Inbox }, window, cx)
    }));
    // Also with nothing chosen in the window: then no part of it hears them.
    cx.on_action(|_: &NewChat, cx| ask(cx, crate::card::new_chat));
    cx.on_action(|_: &crate::StopTask, cx| ask(cx, |room, window, cx| room.halt(window, cx)));
    crate::recent::install(cx);
    crate::palette::install(cx);
    cx.on_action(|_: &TogglePanel, cx| ask(cx, |room, _, cx| if room.parts.stage.roomy() && room.side != Some(Side::Settings) { crate::outputs::toggle(room, cx) }));
    cx.on_action(|_: &sides::trail::Back, cx| ask(cx, |room, window, cx| sides::trail::go(room, sides::trail::Way::Back, window, cx)));
    cx.on_action(|_: &sides::trail::Ahead, cx| ask(cx, |room, window, cx| sides::trail::go(room, sides::trail::Way::Ahead, window, cx)));
    cx.on_action(|_: &Minimize, cx| ask(cx, |_, window, _| window.minimize_window()));
    cx.on_action(|_: &Zoom, cx| ask(cx, |_, window, _| window.zoom_window()));
    crate::hotkeys::load(&room.read(cx).body.prefs);
    crate::hotkeys::bind(cx);
}
/// The menus of the bar of the Mac, with the keys each thing has now.
pub fn menus(cx: &mut App) {
    cx.set_menus([
        Menu::new("Bruh").items([MenuItem::action(t!("Ajustes…"), sides::OpenSettings), MenuItem::separator(), MenuItem::action(t!("Salir de Bruh"), Quit)]),
        Menu::new(t!("Edición")).items([MenuItem::os_action(t!("Deshacer"), Undo, OsAction::Undo), MenuItem::os_action(t!("Rehacer"), Redo, OsAction::Redo), MenuItem::separator(),
            MenuItem::os_action(t!("Cortar"), Cut, OsAction::Cut), MenuItem::os_action(t!("Copiar"), Copy, OsAction::Copy), MenuItem::os_action(t!("Pegar"), Paste, OsAction::Paste),
            MenuItem::os_action(t!("Seleccionar todo"), SelectAll, OsAction::SelectAll)]),
        Menu::new(t!("Ventana")).items([MenuItem::action(t!("Cerrar"), stage::Shut), MenuItem::action(t!("Minimizar"), Minimize), MenuItem::action(t!("Ampliar"), Zoom)]),
    ]);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act { Close, Open, Call }
/// The keys of the chat and of Music: what shows that page closes, and otherwise it comes to it.
pub fn act(shape: Shape, shown: Page, wanted: Page, in_front: bool, settings: bool) -> Act {
    match shape {
        Shape::Room if in_front && shown == wanted && !settings => Act::Close,
        Shape::Card if shown == wanted => Act::Close,
        Shape::Away => Act::Call,
        _ => Act::Open,
    }
}
pub fn page(room: &mut Room, wanted: Page, window: &mut Window, cx: &mut Context<Room>) {
    match act(room.parts.stage.shape, room.parts.stage.page, wanted, window.is_window_active(), room.side == Some(Side::Settings)) {
        Act::Close => stage::away(room, window, cx),
        Act::Call => { float::reveal(room, cx); stage::open(room, wanted, window, cx) }
        Act::Open => stage::open(room, wanted, window, cx),
    }
}

impl Room {
    /// ⌘ Escape: stops what is answering where the user is, the question beside or the agent in front before the conversation.
    pub fn halt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let busy = |id: &String| self.desk.read(|s| s.live.contains_key(id));
        let beside = crate::aside::shown(self).filter(busy);
        let here = self.parts.stage.page == Page::Chat;
        let stopped = if self.parts.stage.page == Page::Agents || crate::crew::helpers::inside(self).is_some() { crate::crew::halt(self) }
            else if let Some(id) = beside.filter(|_| here && (crate::aside::focused(self, window, cx) || !self.live())) { self.desk.stop(&id); true }
            else if here && self.answering_here() { self.stop(cx); true }
            else { false };
        if stopped { self.body.chimes.play(bruh_system::chime::Chime::Stop); cx.notify(); }
    }
    /// ⌘D: archives the open conversation.
    pub fn toggle_done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.chat.clone() else { return };
        self.archive_chat(&id, false, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{Act, Page, Shape, act};
    #[test]
    fn the_same_keys_open_and_close() {
        assert_eq!(act(Shape::Card, Page::Chat, Page::Chat, false, false), Act::Close);
        assert_eq!(act(Shape::Card, Page::Chat, Page::Music, false, false), Act::Open);
        assert_eq!(act(Shape::Room, Page::Music, Page::Music, true, false), Act::Close);
        // Behind another app, or with the settings over it, it comes forward instead.
        assert_eq!(act(Shape::Room, Page::Music, Page::Music, false, false), Act::Open);
        assert_eq!(act(Shape::Room, Page::Chat, Page::Chat, true, true), Act::Open);
        assert_eq!(act(Shape::Away, Page::Chat, Page::Chat, false, false), Act::Call);
    }
}
