//! The widgets of the desktop and the windows they live in (WidgetDeck.swift).
use super::{kit::{self, Act}, now::Now, stage::{self, Show}, words};
use crate::{look::{Look, glyph}, room::Room};
use gpui::{prelude::*, *};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tile { Disc, Card, Words }
impl Tile {
    pub const ALL: [Tile; 3] = [Tile::Disc, Tile::Card, Tile::Words];
    pub fn name(self) -> &'static str { match self { Tile::Disc => mark!("Disco"), Tile::Card => mark!("Reproductor"), Tile::Words => mark!("Letra") } }
    pub fn size(self) -> (f32, f32) { match self { Tile::Disc => (184.0, 184.0), Tile::Card | Tile::Words => (344.0, 164.0) } }
}
/// Where a widget starts when nobody moved it: a column at the top left, 24 from the edges and 16 apart.
pub fn column(tile: Tile) -> (f32, f32) { (24.0, Tile::ALL.iter().take_while(|t| **t != tile).fold(24.0, |y, t| y + t.size().1 + 16.0)) }

#[derive(Default)]
pub struct State { windows: HashMap<Tile, AnyWindowHandle>, read: bool, pub tiles: Vec<Tile>, pub floating: bool, pub locked: bool }
impl State {
    pub fn showing(&self) -> bool { !self.windows.is_empty() }
}

/// The widgets that were there come back.
pub fn wake(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.tunes.deck.read { return }
    let kept: Vec<String> = room.body.prefs.get("musicTiles").unwrap_or_default();
    let deck = &mut room.parts.tunes.deck;
    (deck.read, deck.floating, deck.locked) = (true, room.body.prefs.on("musicTilesFloat", false), room.body.prefs.on("musicLockTile", false));
    deck.tiles = Tile::ALL.into_iter().filter(|t| kept.iter().any(|k| k == t.name())).collect();
    if !deck.tiles.is_empty() { cx.defer_in_room(); }
}
trait Later { fn defer_in_room(&mut self); }
impl Later for Context<'_, Room> {
    /// The windows open once the room is drawn: opening one inside it would read it while it is being written.
    fn defer_in_room(&mut self) { let room = self.weak_entity(); self.defer(move |cx| { let _ = room.update(cx, settle); }); }
}

pub fn toggle(room: &mut Room, tile: Tile, cx: &mut Context<Room>) {
    crate::typing::touch::click();
    let deck = &mut room.parts.tunes.deck;
    if deck.tiles.contains(&tile) { deck.tiles.retain(|t| *t != tile); } else { deck.tiles.push(tile); }
    let mut names: Vec<&str> = deck.tiles.iter().map(|t| t.name()).collect();
    names.sort_unstable();
    room.body.prefs.set("musicTiles", names);
    cx.defer_in_room();
    cx.notify();
}
pub fn float(room: &mut Room, on: bool, cx: &mut Context<Room>) {
    room.parts.tunes.deck.floating = on;
    room.body.prefs.set("musicTilesFloat", on);
    for window in room.parts.tunes.deck.windows.values() { let _ = window.update(cx, |_, window, _| place(window, on)); }
    cx.notify();
}

/// Opens the windows that are missing and closes the ones that are not wanted.
fn settle(room: &mut Room, cx: &mut Context<Room>) {
    for tile in Tile::ALL {
        let wanted = room.parts.tunes.deck.tiles.contains(&tile);
        if !wanted {
            if let Some(window) = room.parts.tunes.deck.windows.remove(&tile) { let _ = window.update(cx, |_, window, _| window.remove_window()); }
        } else if !room.parts.tunes.deck.windows.contains_key(&tile) {
            open(room, tile, cx);
        }
    }
    cx.notify();
}
fn open(room: &mut Room, tile: Tile, cx: &mut Context<Room>) {
    let (w, h) = tile.size();
    let kept: Option<(f32, f32)> = room.body.prefs.get(&format!("musicTile.{}", tile.name()));
    let Some(display) = cx.primary_display() else { return };
    let area = display.bounds();
    // Where it was left, if that is still on the screen.
    let (x, y) = kept.filter(|(x, y)| area.contains(&point(px(x + w / 2.0), px(y + h / 2.0)))).unwrap_or_else(|| { let (x, y) = column(tile); (f32::from(area.origin.x) + x, f32::from(area.origin.y) + y + 28.0) });
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(x), px(y)), size(px(w), px(h))))), display_id: Some(display.id()), titlebar: None, focus: false, show: true, kind: WindowKind::PopUp, is_movable: true, is_resizable: false, is_minimizable: false, window_background: WindowBackgroundAppearance::Transparent, ..WindowOptions::default() };
    let (act, floating, me) = (cx.weak_entity(), room.parts.tunes.deck.floating, cx.entity());
    // The room is being written now: the window opens right after.
    cx.spawn(async move |this, cx| {
        let opening = cx.update(|cx| cx.open_window(options, move |window, cx| {
            place(window, floating);
            cx.new(|cx| {
                let watch = cx.observe(&me, |_, _, cx| cx.notify());
                let moved = cx.observe_window_bounds(window, move |face: &mut Face, window, cx| {
                    let at = window.bounds().origin;
                    let _ = face.room.update(cx, |room, _| room.body.prefs.set(&format!("musicTile.{}", tile.name()), (f32::from(at.x), f32::from(at.y))));
                });
                Face { room: act, tile, over: false, menu: None, _subs: [watch, moved] }
            })
        }));
        if let Ok(window) = opening.await { let _ = this.update(cx, |room, _| { room.parts.tunes.deck.windows.insert(tile, window.into()); }); }
    }).detach();
}

/// Over the icons of the desktop and under every window; or over them all.
#[cfg(target_os = "macos")]
fn place(window: &Window, floating: bool) {
    use objc2::{msg_send, runtime::AnyObject};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" { fn CGWindowLevelForKey(key: i32) -> i32; }
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return };
    let view = handle.ns_view.as_ptr() as *mut AnyObject;
    // SAFETY: GPUI gives the view of a window that is alive, on the thread of the interface. 18 is the key of the desktop icons.
    unsafe {
        let host: *mut AnyObject = msg_send![view, window];
        if host.is_null() { return }
        let level: isize = if floating { 3 } else { CGWindowLevelForKey(18) as isize + 1 };
        let _: () = msg_send![host, setLevel: level];
        let behavior: usize = if floating { 1 | 1 << 8 | 1 << 6 } else { 1 | 1 << 4 | 1 << 6 };
        let _: () = msg_send![host, setCollectionBehavior: behavior];
        let _: () = msg_send![host, setHasShadow: true];
    }
}
#[cfg(windows)]
fn place(window: &Window, floating: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else { return };
    let host = handle.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    // SAFETY: the window is alive and belongs to this thread.
    unsafe {
        let style = GetWindowLongPtrW(host, GWL_EXSTYLE);
        SetWindowLongPtrW(host, GWL_EXSTYLE, style | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize);
        SetWindowPos(host, if floating { HWND_TOPMOST } else { HWND_BOTTOM }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// One widget of the desktop.
struct Face { room: Act, tile: Tile, over: bool, menu: Option<Point<Pixels>>, _subs: [Subscription; 2] }
impl Render for Face {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(shot) = self.room.update(cx, |room, _| super::now(room).map(|n| (n, room.parts.tunes.view.look))).ok().flatten() else { return div().into_any_element() };
        let (tile, over, room) = (self.tile, self.over, self.room.clone());
        let art = art(tile, &shot.0, shot.1, 1.0, over, &room, window, cx);
        let menu = self.menu.map(|at| {
            let (l, floating) = (Look::of(cx), room.clone());
            let on = room.upgrade().is_some_and(|r| r.read(cx).parts.tunes.deck.floating);
            let row = |id: &'static str, words: &'static str, ticked: bool| div().id(id).flex().items_center().gap(px(6.0)).px(px(8.0)).py(px(3.0)).rounded(px(5.0)).cursor_pointer().hover(|s| s.bg(l.lift))
                .child(div().w(px(14.0)).children(ticked.then(|| glyph("check", 14.0, l.ink)))).child(words);
            let out = room.clone();
            deferred(anchored().position(at).snap_to_window().child(div().occlude().p(px(4.0)).rounded(px(9.0)).bg(l.card).border_1().border_color(l.line).text_size(px(12.0)).text_color(l.ink)
                .child(row("tile-float", t!("Encima de las ventanas"), on).on_click(cx.listener(move |face, _, _, cx| { face.menu = None; let _ = floating.update(cx, |room, cx| float(room, !on, cx)); cx.notify(); })))
                .child(row("tile-remove", t!("Quitar widget"), false).on_click(cx.listener(move |face, _, _, cx| { face.menu = None; let _ = out.update(cx, |room, cx| toggle(room, tile, cx)); })))
                .on_mouse_down_out(cx.listener(|face, _, _, cx| { face.menu = None; cx.notify(); }))))
        });
        div().id("tile").size_full().child(art).children(menu)
            .on_hover(cx.listener(|face, on: &bool, _, cx| { face.over = *on; cx.notify(); }))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
            .on_mouse_down(MouseButton::Right, cx.listener(|face, e: &MouseDownEvent, _, cx| { face.menu = Some(e.position); cx.notify(); }))
            .into_any_element()
    }
}

/// What a widget shows, at `s` times its size: whole on the desktop, small in the shelf.
#[allow(clippy::too_many_arguments)]
pub fn art(tile: Tile, now: &Now, look: Show, s: f32, over: bool, room: &Act, window: &mut Window, cx: &mut App) -> Div {
    let (w, h) = tile.size();
    let id: &'static str = match (tile, now.seen) { (Tile::Disc, true) => "tile-disc", (Tile::Card, true) => "tile-card", (Tile::Words, true) => "tile-words", (Tile::Disc, false) => "shelf-disc", (Tile::Card, false) => "shelf-card", (Tile::Words, false) => "shelf-words" };
    let content: AnyElement = match tile {
        Tile::Disc => {
            let look = if look == Show::Cover { Show::Vinyl } else { look };
            let cover = stage::cover_stage(id, now, look, 158.0 * s, window, cx);
            let controls = over.then(|| div().absolute().inset_0().flex().items_center().justify_center().child(kit::transport(id, now, 15.0, room, window, cx)));
            div().size_full().relative().flex().items_center().justify_center().child(div().when(over, |d| d.opacity(0.45)).child(cover)).children(controls).into_any_element()
        }
        Tile::Card => {
            let cover = stage::cover_stage(id, now, look, 112.0 * s, window, cx);
            let column = if now.seen {
                div().flex_1().min_w_0().flex().flex_col().gap(px(3.0)).child(kit::names("tile-names", now, 15.0, false, window, cx)).child(div().flex_1().min_h(px(2.0)))
                    .child(div().w_full().flex().justify_center().child(kit::transport("tile", now, 13.0, room, window, cx))).children(kit::song_line("tile-line", now, white(), true, room, window, cx))
            } else { small_column(now, s) };
            div().size_full().p(px(16.0 * s)).flex().items_center().gap(px(14.0 * s)).child(cover).child(column).into_any_element()
        }
        Tile::Words if now.lyrics.cues.is_empty() => {
            let status = if now.song.is_none() { t!("Pon algo y aquí sale la letra").to_owned() } else if now.lyrics.status.is_empty() { t!("Sin letra").into() } else { now.lyrics.status.clone() };
            div().size_full().p(px(18.0 * s)).flex().flex_col().items_center().justify_center().gap(px(6.0 * s))
                .child(titles(now, 16.0 * s).items_center())
                .child(div().text_size(px(12.0 * s)).line_height(px(15.0 * s)).text_color(white().opacity(0.65)).child(status)).into_any_element()
        }
        Tile::Words => div().size_full().p(px(16.0 * s)).child(words::sung(id, now, 20.0 * s, 3, window, cx)).into_any_element(),
    };
    div().w(px(w * s)).h(px(h * s)).flex_none().relative().overflow_hidden().rounded(px(26.0 * s)).text_color(white()).text_size(px(13.0 * s))
        .child(stage::light(id, now.tones, now.moves(cx), 26.0 * s, window, cx))
        .child(div().absolute().inset_0().child(content))
        .child(div().absolute().inset_0().rounded(px(26.0 * s)).border_1().border_color(white().opacity(0.13)))
}
fn titles(now: &Now, size: f32) -> Div {
    div().w_full().flex().flex_col().gap(px(size * 0.06))
        .child(div().max_w_full().truncate().text_size(px(size)).line_height(px(size * 1.25)).font_weight(FontWeight::BOLD).child(now.heading.0.clone()))
        .child(div().max_w_full().truncate().text_size(px(size * 0.82)).line_height(px(size)).font_weight(FontWeight::MEDIUM).text_color(white().opacity(0.72)).child(now.heading.1.clone()))
}
/// The right half of the player widget seen from far: its names, its controls and its line.
fn small_column(now: &Now, s: f32) -> Div {
    let playing = now.playing();
    let mark = |what, size: f32| super::glyphs::mark(what, size, white());
    let along = now.song.as_ref().map_or(0.0, |song| (song.time() / song.duration.max(1.0)).clamp(0.0, 1.0) as f32);
    use super::glyphs::Mark;
    div().flex_1().min_w_0().h(px(112.0 * s)).flex().flex_col().justify_between()
        .child(titles(now, 15.0 * s))
        .child(div().flex().justify_center().items_center().gap(px(18.0 * s)).child(mark(Mark::Back, 18.0 * s)).child(mark(if playing { Mark::Pause } else { Mark::Play }, 24.0 * s)).child(mark(Mark::Forward, 18.0 * s)))
        .child(div().w_full().h(px(5.0 * s)).rounded_full().bg(white().opacity(0.18)).child(div().w(relative(along)).h_full().rounded_full().bg(white())))
}

/// Over the middle of the screen for six seconds, to see how it looks.
pub fn rehearse(room: &Act, cx: &mut App) {
    let Some(display) = cx.primary_display() else { return };
    let area = display.bounds();
    let tall = if room.upgrade().is_some_and(|r| r.read(cx).music.as_ref().is_some_and(|m| m.view.lyrics.cues.is_empty())) { 222.0 } else { 276.0 };
    let at = point(area.origin.x + (area.size.width - px(380.0)) / 2.0, area.origin.y + (area.size.height - px(tall)) / 2.0);
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(Bounds::new(at, size(px(380.0), px(tall))))), display_id: Some(display.id()), titlebar: None, focus: false, show: true, kind: WindowKind::PopUp, is_movable: false, is_resizable: false, is_minimizable: false, window_background: WindowBackgroundAppearance::Transparent, ..WindowOptions::default() };
    let room = room.clone();
    cx.spawn(async move |cx| {
        let opening = cx.update(|cx| cx.open_window(options, move |_, cx| cx.new(|_| Guest { room })));
        let Ok(window) = opening.await else { return };
        cx.background_executor().timer(std::time::Duration::from_secs(6)).await;
        let _ = window.update(cx, |_, window, _| window.remove_window());
    }).detach();
}
struct Guest { room: Act }
impl Render for Guest {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((now, look)) = self.room.update(cx, |room, _| super::now(room).map(|n| (n, room.parts.tunes.view.look))).ok().flatten() else { return div().into_any_element() };
        let room = self.room.clone();
        let words = (!now.lyrics.cues.is_empty()).then(|| div().h(px(42.0)).w_full().child(words::sung("guest-words", &now, 16.0, 1, window, cx)));
        div().size_full().relative().overflow_hidden().rounded(px(30.0)).text_color(white()).text_size(px(13.0))
            .child(div().absolute().inset_0().opacity(0.86).child(stage::light("guest-light", now.tones, now.moves(cx), 30.0, window, cx)))
            .child(div().relative().size_full().p(px(18.0)).flex().flex_col().justify_center().gap(px(12.0))
                .child(div().flex().items_center().gap(px(14.0)).child(stage::cover_stage("guest-cover", &now, look, 84.0, window, cx)).child(kit::names("guest-names", &now, 17.0, false, window, cx).flex_1().min_w_0()))
                .children(words)
                .children(kit::song_line("guest-line", &now, white(), true, &room, window, cx))
                .child(div().flex().justify_center().child(kit::transport("guest", &now, 15.0, &room, window, cx))))
            .child(div().absolute().inset_0().rounded(px(30.0)).border_1().border_color(white().opacity(0.16)))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Tile, column};
    #[test]
    fn the_widgets_start_in_a_column() { assert_eq!((column(Tile::Disc), column(Tile::Card), column(Tile::Words)), ((24.0, 24.0), (24.0, 224.0), (24.0, 404.0))); }
}
