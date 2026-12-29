//! The picker only stages a GIF. The usual Send action owns the draft, quote and attachments. In the chat a GIF plays a few times
//! and rests on its first frame, so that a conversation at rest asks for no frames; the pointer over it plays it again.
use super::{At, chat};
use crate::{look::*, room::Room, speech::tip::tip};
use bruh_core::crew::gifs::{self, Gif};
use gpui::{prelude::*, *};
use gpui_component::{Sizable, input::Input};
use std::{collections::{HashMap, HashSet}, sync::{Arc, LazyLock}, time::{Duration, Instant}};

type Reel = LazyLock<Vec<Arc<Image>>>;
fn reel(of: fn(&Gif) -> &'static [u8]) -> Vec<Arc<Image>> { gifs::ALL.iter().map(|g| Arc::new(Image::from_bytes(ImageFormat::Webp, of(g).to_vec()))).collect() }
static MOVING: Reel = LazyLock::new(|| reel(|g| g.bytes));
static STILL: Reel = LazyLock::new(|| reel(|g| g.still));
/// Three whole loops, to end where it began.
const PLAY: Duration = Duration::from_millis((gifs::LOOP * 3000.0) as u64);

/// Since when each GIF of a message plays (`None` until it is ready), and the one under the pointer in the picker.
#[derive(Default)]
pub struct Stickers { since: HashMap<String, (usize, Option<Instant>)>, over: Option<usize>, /// The ones a chat has asked for, until they are looked at again.
    asked: HashSet<usize> }

impl Stickers {
    /// The frames of one are heavy: they go when nothing is playing them.
    /// One of a message that has not been seen yet is not playing: it is read when it is.
    fn put_away(&self, cx: &mut App) {
        for (n, film) in MOVING.iter().enumerate() {
            let busy = self.since.values().any(|(m, t)| *m == n && t.is_some_and(|t| t.elapsed() < PLAY));
            if !busy && self.over != Some(n) { film.clone().remove_asset(cx); }
        }
    }
}

fn index(gif: &Gif) -> usize { gifs::ALL.iter().position(|g| g.id == gif.id).unwrap_or(0) }

/// The GIF of a message.
pub(super) fn sticker(room: &mut Room, message: &str, gif: &Gif, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let n = index(gif);
    // Both are read from the start, so that changing one for the other never leaves a hole.
    let mut shown = STILL[n].clone().use_render_image(window, cx);
    let since = room.parts.crew.stickers.since.entry(message.to_owned()).or_insert((n, None)).1;
    let mut moving = false;
    // Who leaves the chat before it is ready would leave it here for ever.
    if since.is_none() && room.parts.crew.stickers.asked.insert(n) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PLAY * 2).await;
            let _ = this.update(cx, |room, cx| { let s = &mut room.parts.crew.stickers; s.asked.remove(&n); s.put_away(cx); });
        }).detach();
    }
    // One that comes while the window is behind waits to be seen.
    if !cx.reduce_motion() && window.is_window_active() && since.is_none_or(|t| t.elapsed() < PLAY) && let Some(film) = MOVING[n].clone().use_render_image(window, cx) {
        (shown, moving) = (Some(film), true);
        if since.is_none() {
            room.parts.crew.stickers.since.insert(message.to_owned(), (n, Some(Instant::now())));
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PLAY).await;
                let _ = this.update(cx, |room, cx| {
                    room.parts.crew.stickers.put_away(cx);
                    cx.notify();
                });
            }).detach();
        }
    }
    let key = message.to_owned();
    div().id(SharedString::from(format!("sticker-{message}"))).aria_label(gif.caption()).w(px(160.0)).h(px(120.0)).flex_none()
        .children(shown.map(|picture| {
            let picture = img(ImageSource::Render(picture)).size_full().object_fit(ObjectFit::Contain);
            // Only with a name it moves, and with a new one it starts again.
            if moving { picture.id(SharedString::from(format!("agent-gif-{message}"))).into_any_element() } else { picture.into_any_element() }
        }))
        .on_hover(cx.listener(move |room, on: &bool, _, cx| {
            let seen = room.parts.crew.stickers.since.get_mut(&key);
            if *on && let Some((_, since)) = seen && since.is_some_and(|t| t.elapsed() >= PLAY) { *since = None; cx.notify(); }
        })).into_any_element()
}

pub(super) fn toggle(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let crew = &mut room.parts.crew;
    let Some(fields) = &crew.fields else { return };
    crew.picking = !crew.picking;
    // Picking one closes the picker with the pointer still over it.
    if crew.stickers.over.take().is_some() { crew.stickers.put_away(cx); }
    if crew.picking {
        fields.search.update(cx, |f, cx| { f.set_value("", window, cx); f.focus(window, cx); });
    } else {
        fields.message.update(cx, |f, cx| f.focus(window, cx));
    }
    cx.notify();
}

fn pick(room: &mut Room, gif: &Gif, window: &mut Window, cx: &mut Context<Room>) {
    let At::Chat(id) = room.parts.crew.at.clone() else { return };
    match gif.attach(&room.desk.home) {
        Ok(file) => { chat::attach(room, &id, vec![file], cx); toggle(room, window, cx); }
        Err(e) => room.say(Err(e), cx),
    }
}

pub(super) fn first(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if !room.parts.crew.picking { return; }
    let Some(fields) = room.parts.crew.fields() else { return };
    let query = fields.search.read(cx).value();
    if let Some(gif) = gifs::search(&query).next() { pick(room, gif, window, cx); }
}

pub(super) fn button(room: &Room, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let active = room.parts.crew.picking;
    let button = div().id("agent-gif").size(px(29.0)).flex_none().cursor_pointer().rounded_full().flex().items_center().justify_center()
        .aria_label(t!("Buscar GIF")).text_size(px(10.0)).font_weight(FontWeight::BOLD).text_color(if active { l.paper } else { l.ink })
        .bg(l.ink.opacity(if active { 1.0 } else { 0.08 })).when(!active, |d| d.hover(move |h| h.bg(l.ink.opacity(0.14))))
        .child("GIF").on_click(cx.listener(|room, _, window, cx| toggle(room, window, cx)));
    tip("tip agent-gif", t!("Buscar GIF")).child(button).into_any_element()
}

pub(super) fn picker(room: &Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if !room.parts.crew.picking { return None; }
    let l = Look::of(cx);
    let field = room.parts.crew.fields()?.search.clone();
    let query = field.read(cx).value();
    let search = div().flex().items_center().h(px(32.0)).px(px(8.0)).gap(px(6.0)).child(glyph("search", 16.0, l.soft))
        .child(div().min_w_0().flex_1().child(Input::new(&field).xsmall().appearance(false).bordered(false).text_size(px(14.0)).aria_label(t!("Buscar GIF"))))
        .child(crate::feel::stir("close-gifs", div().id("close-gifs").cursor_pointer().aria_label(t!("Cerrar")).size(px(24.0)).rounded_full().flex().items_center().justify_center()
            .hover(move |d| d.bg(l.ink.opacity(0.08))).child(glyph("x", 14.0, l.soft))
            .on_click(cx.listener(|room, _, window, cx| toggle(room, window, cx)))));
    let mut grid = div().w_full().grid().grid_cols(6);
    let mut empty = true;
    for gif in gifs::search(&query) {
        empty = false;
        let n = index(gif);
        // Twelve moving at once are a noise: only the one under the pointer does.
        let still = STILL[n].clone().use_render_image(window, cx);
        let film = (room.parts.crew.stickers.over == Some(n)).then(|| MOVING[n].clone().use_render_image(window, cx)).flatten();
        let name = if film.is_some() { "gif-film" } else { "gif-image" };
        let tile = div().id(("pick-gif", n)).cursor_pointer().aria_label(gif.caption()).w_full().h(px(62.0)).rounded(px(10.0))
            .flex().justify_center().items_center().hover(move |d| d.bg(l.ink.opacity(0.07)))
            .on_hover(cx.listener(move |room, on: &bool, _, cx| { let over = &mut room.parts.crew.stickers.over; if *on { *over = Some(n) } else if *over == Some(n) { *over = None; room.parts.crew.stickers.put_away(cx); } cx.notify(); }))
            .children(film.or(still).map(|picture| img(ImageSource::Render(picture)).w_full().h(px(60.0)).object_fit(ObjectFit::Contain).id((name, n))))
            .on_click(cx.listener(move |room, _, window, cx| pick(room, gif, window, cx)));
        grid = grid.child(div().min_w_0().child(tip(SharedString::from(format!("tip-gif-{n}")), gif.caption()).child(tile)));
    }
    if empty { grid = div().w_full().h(px(62.0)).flex().justify_center().items_center().text_color(l.soft).text_size(px(13.0)).child(t!("No hay GIF para esa búsqueda.")); }
    Some(div().w_full().flex().flex_col().border_b_1().border_color(l.ink.opacity(0.1)).pb(px(5.0))
        .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" { toggle(room, window, cx); cx.stop_propagation(); }))
        .child(search).child(grid).into_any_element())
}
