//! The notch: who is at work, and what plays. He dances at the left of the camera and the song goes at the right with its wave, both
//! wings alike; under the pointer it opens into the player. Without a camera it is a pill under the edge. While «Se esconde en» is
//! the notch, it is also where he hides. It lives in a window of its own that never takes the keyboard. Based on the notch of
//! monoBOT (MIT). A call hangs from Bruh, in `callcard`, and so does a permission while he is on the desktop: when he is not, or he
//! hides here, it comes out of this.
mod ask;
pub(crate) mod crew;
mod draw;
mod feed;
mod island;
mod lyric;
mod paint;
mod platform;
mod player;
#[cfg(feature = "puppet")]
mod puppet;
pub mod rules;
#[cfg(test)]
mod tests;
mod tray;
mod weave;
pub(crate) mod work;

use crate::room::BackIn as _;
use crate::room::Room;
use gpui::{prelude::*, *};
use island::Notch;
use std::{cell::RefCell, rc::Rc, time::{Duration, Instant}};

type Shown = Rc<RefCell<Option<WindowHandle<Notch>>>>;

#[derive(Default)]
pub struct State {
    /// Kept apart so that closing the main window can close it too.
    window: Shown,
    view: Option<WeakEntity<Notch>>,
    opening: Option<Task<()>>,
    kept: feed::Kept,
    /// Who is at work.
    round: work::Round,
    /// What `callcard` last said: he is up under it, and what waits for a yes here.
    up: bool, asks: Vec<bruh_core::model::Approval>,
    subs: Vec<Subscription>,
    /// When its screen was last looked at, and the looks that follow a change of it.
    looked: Option<Instant>, settling: Option<Task<()>>,
    /// Files dragged over the screen, the screen they are looked for on, and whether they are close.
    watch: Option<platform::FileWatch>, hearing: Option<Task<()>>, drag: Option<platform::Display>, near: bool,
}

/// The preference of its settings: on by itself where there is a camera to dress.
pub use tray::wanted as takes_files;
pub fn wanted(room: &Room, cx: &App) -> bool { room.body.prefs.on("notchMusic", camera(cx)) }
/// Who works, up there. On by itself on any screen: without a camera to dress it is the pill, and it is only there while someone works.
pub fn tells_work(room: &Room) -> bool { room.body.prefs.on("notchWork", true) }
/// Whether a screen has a camera in it. The window asks with each thing it hears, and a screen is not plugged in that often.
fn camera(cx: &App) -> bool {
    use std::time::{Duration, Instant};
    thread_local!(static LAST: std::cell::Cell<Option<(Instant, bool)>> = const { std::cell::Cell::new(None) });
    match LAST.get() {
        Some((when, yes)) if when.elapsed() < Duration::from_secs(3) => yes,
        _ => { let yes = platform::displays(cx).iter().any(|d| rules::camera(&d.screen).is_some()); LAST.set(Some((Instant::now(), yes))); yes }
    }
}
fn scale(room: &Room) -> f32 { rules::corner_scale(&room.body.prefs.text("notchCorners")) }
/// A script draws it without ever showing it, so nothing lands over the user's own notch.
pub fn scripted() -> bool { cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some() }

pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let me = cx.entity();
    let heard = cx.observe_in(&me, window, |room, _, window, cx| live(room, window, cx));
    let (main, shown) = (window.window_handle().window_id(), room.parts.notch.window.clone());
    let gone = cx.on_window_closed(move |cx, id| if id == main && let Some(notch) = shown.borrow_mut().take() { let _ = notch.update(cx, |_, window, _| window.remove_window()); });
    let (plugged, woken) = (cx.weak_entity(), cx.weak_entity());
    let screens = cx.observe_displays(move |_, cx| { let _ = plugged.update(cx, screen_changed); });
    let wake = cx.on_system_wake(move |cx| { let _ = woken.update(cx, screen_changed); });
    room.parts.notch.subs = vec![heard, gone, screens, wake];
    if !scripted() {
        let (send, mut drags) = futures::channel::mpsc::unbounded();
        room.parts.notch.watch = platform::watch_files(send);
        room.parts.notch.hearing = room.parts.notch.watch.is_some().then(|| cx.spawn_in(window, async move |room, cx| while let Some(at) = futures::StreamExt::next(&mut drags).await {
            let _ = room.back_in(cx, |room, window, cx| dragged(room, at, window, cx));
        }));
    }
    live(room, window, cx);
}

/// A screen came, went or changed. The camera and the menu bar are known a little after its size, so it is looked at again.
fn screen_changed(room: &mut Room, cx: &mut Context<Room>) {
    follow_screen(room, cx);
    room.parts.notch.settling = Some(cx.spawn(async move |room, cx| for wait in [400, 1600, 4000] {
        cx.background_executor().timer(Duration::from_millis(wait)).await;
        if room.update(cx, follow_screen).is_err() { return; }
    }));
}
/// Its window can be there for hours, so it does not keep the measures it was opened with.
fn follow_screen(room: &mut Room, cx: &mut Context<Room>) {
    // A script says which screen it is on.
    if scripted() { return; }
    room.parts.notch.looked = Some(Instant::now());
    let Some(handle) = *room.parts.notch.window.borrow() else { return };
    let display = platform::chosen(cx, &room.body.prefs.text("notchScreen"));
    if !platform::measured(&display) { return; }
    let _ = handle.update(cx, |notch, window, cx| notch.refit(display, window, cx));
}

/// Files move over the screen in another app, or were let go. Close to the notch, it opens for them, even where there was none.
fn dragged(room: &mut Room, at: Option<(f64, f64)>, window: &mut Window, cx: &mut Context<Room>) {
    let near = if let Some(at) = at {
        if !tray::wanted(room, cx) { return; }
        if room.parts.notch.drag.is_none() { room.parts.notch.drag = Some(platform::chosen(cx, &room.body.prefs.text("notchScreen"))); }
        let was = room.parts.notch.near;
        room.parts.notch.drag.as_ref().and_then(|d| platform::on_screen(d, at).map(|(x, y)| rules::lured(&d.screen, was, x, y))).unwrap_or(false)
    } else { room.parts.notch.drag = None; false };
    if std::mem::replace(&mut room.parts.notch.near, near) == near { return; }
    if near && room.parts.notch.view.is_none() { return open(room, window, cx); }
    // Let go over it, its own window hears of the drop a moment later.
    let Some(view) = room.parts.notch.view.clone() else { return };
    if near { let _ = view.update(cx, |notch, cx| notch.lure(true, cx)); return; }
    cx.spawn(async move |_, cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(160)).await;
        let _ = view.update(cx, |notch, cx| notch.lure(false, cx));
    }).detach();
}

/// What plays and its preferences, taken each time the window hears of something. Its own window is only there while it has
/// something to show.
fn live(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let (music, hides, takes) = (wanted(room, cx), crate::float::in_notch(room), tray::wanted(room, cx));
    // The players are asked for this too, or it would only know of a song with the page of the music open.
    if !scripted() && let Some(m) = &mut room.music { m.follow(music); }
    let mut kept = std::mem::take(&mut room.parts.notch.kept);
    let tune = if music { feed::tune(room, &mut kept) } else { None };
    room.parts.notch.kept = kept;
    let mut round = std::mem::take(&mut room.parts.notch.round);
    work::follow(room, &mut round);
    // The phone has an island too, whatever is chosen for this one.
    room.remote.round(work::told(&round));
    room.parts.notch.round = round.clone();
    if !tells_work(room) { round = Default::default(); }
    let review = round.last().filter(|j| !work::seen(room, &j.place)).cloned();
    let view = room.parts.notch.view.clone();
    if view.is_none() && room.parts.notch.opening.is_none() && !scripted() && (hides || !round.is_empty() || takes && !tray::kept(room).is_empty() || !room.parts.notch.asks.is_empty() || tune.as_ref().is_some_and(feed::Tune::playing)) { open(room, window, cx); }
    let Some(view) = view else { return };
    // The system only tells of a new size: a menu bar or a camera known late would never be heard of.
    if room.parts.notch.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) { follow_screen(room, cx); }
    let lyrics = room.body.prefs.on("notchLyrics", true);
    let needed = view.update(cx, |notch, cx| { notch.take(tune, lyrics, hides, cx); if !notch.staged { notch.follow_work(round, review, cx); } if notch.takes != takes && !notch.staged { notch.takes = takes; if !takes { notch.set_tray(false, cx); } notch.settle(cx); } notch.needed() || notch.target() != notch.shown }).unwrap_or(false);
    if !needed && !scripted() { close(room, cx); }
}
/// Notifies the notch view when a file thumbnail finishes loading, if the notch window is currently open.
pub(crate) fn notify_tray(room: &Room, cx: &mut App) {
    if let Some(view) = &room.parts.notch.view {
        let _ = view.update(cx, |_, cx| cx.notify());
    }
}

/// With him up under it for a call, the pill makes way.
pub fn elsewhere(room: &mut Room, up: bool, cx: &mut Context<Room>) {
    if std::mem::replace(&mut room.parts.notch.up, up) == up { return; }
    if let Some(view) = &room.parts.notch.view { let _ = view.update(cx, |notch, cx| { notch.avatar_up = up; if up { notch.set_open(false, cx); notch.set_work(false, cx); } notch.settle(cx); }); }
}
/// What waits for a yes and has nobody else to come out of; nothing when it is asked somewhere else.
pub fn ask(room: &mut Room, asks: Vec<bruh_core::model::Approval>, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.notch.asks == asks { return; }
    room.parts.notch.asks = asks.clone();
    if let Some(view) = &room.parts.notch.view { let _ = view.update(cx, |notch, cx| notch.asks(asks, cx)); }
    live(room, window, cx);
}
fn open(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) { open_on(room, platform::chosen(cx, &room.body.prefs.text("notchScreen")), window, cx) }
fn open_on(room: &mut Room, display: platform::Display, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.notch.view.is_some() || room.parts.notch.opening.is_some() { return; }
    let rest = rules::frame(&display.screen, rules::Shape::Playing);
    let bounds = Bounds::new(display.origin + point(px(rest.x), px(rest.y)), size(px(rest.width), px(rest.height)));
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), display_id: display.id, titlebar: None, focus: false, show: !scripted(), kind: WindowKind::PopUp, is_movable: false, is_resizable: false, is_minimizable: false, inactive_frame_interval: None, window_background: WindowBackgroundAppearance::Transparent, ..WindowOptions::default() };
    let (me, main, corners, script) = (cx.weak_entity(), window.window_handle(), scale(room), scripted());
    let opening = cx.open_window(options, move |window, cx| cx.new(|cx| Notch::new(me, main, display, corners, script, window, cx)));
    let shown = room.parts.notch.window.clone();
    room.parts.notch.opening = Some(cx.spawn_in(window, async move |room, cx| {
        let Ok(handle) = opening.await else { return };
        let _ = room.back_in(cx, |room, window, cx| {
            let Ok(view) = handle.entity(cx) else { return };
            *shown.borrow_mut() = Some(handle);
            room.parts.notch.view = Some(view.downgrade());
            room.parts.notch.opening = None;
            let up = room.parts.notch.up;
            let asks = room.parts.notch.asks.clone();
            let (files, takes, near) = (tray::kept(room), tray::wanted(room, cx), room.parts.notch.near);
            if let Some(view) = &room.parts.notch.view { let _ = view.update(cx, |notch, cx| { (notch.avatar_up, notch.tray.files, notch.takes) = (up, files, takes); notch.asks(asks, cx); if near { notch.lure(true, cx); } }); }
            live(room, window, cx);
        });
    }));
}
fn close(room: &mut Room, cx: &mut Context<Room>) {
    (room.parts.notch.view, room.parts.notch.opening) = (None, None);
    let handle = room.parts.notch.window.borrow_mut().take();
    if let Some(handle) = handle { let _ = handle.update(cx, |_, window, _| window.remove_window()); }
}

#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool { puppet::order(room, what, rest, window, cx) }
