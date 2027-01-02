//! The window of the chat. There is only one, and it changes: put away, a card beside his head, or a big window with him holding on
//! to its edge. The small chat grows into the big one and going back undoes the same trip. From `AppDelegate+Room.swift`.
pub mod dive;
pub mod geometry;
mod native;
pub mod swallow;
#[cfg(target_os = "macos")]
pub mod under;
#[cfg(feature = "puppet")]
mod puppet;

use crate::room::BackIn as _;
use crate::{feel::Moving, float::{self, Native, Rect, Screen, Seat, Touch}, look::Look, room::{Room, Side}, sides::geometry::glide};
use bruh_figure::Hold;
use bruh_system::chime::Chime;
use geometry::Arrow;
use gpui::{prelude::*, *};
use serde_json::json;
use std::{path::PathBuf, time::{Duration, Instant}};

actions!(stage, [Shut, Grow]);

const TRIP: f32 = 0.2;
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Shape { #[default] Away, Card, Room }
impl Shape {
    /// The card has its own shaped NSPopover. The rectangular material belongs
    /// exclusively to the big window, and only when its background lets it show.
    fn needs_glass(self, covered: bool) -> bool { self == Self::Room && !covered }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page { #[default] Chat, Threads, Music, Agents, Inbox, Archived, Automations, Pulls, Usage }

/// What this part keeps in the window.
pub struct State {
    native: Option<Native>,
    pub shape: Shape, pub page: Page,
    /// All the conversations, in the place of the one in hand, and the connectors.
    pub browsing: bool, pub choosing: bool,
    /// Each trip has its number: another one that starts cuts it.
    trip: u64, pub moving: bool,
    /// How much what is drawn shows, and how big it is laid out while the window goes over it.
    pub glow: f32, pub lay: Option<Size<Pixels>>,
    /// Whether the glass is there: under a landscape it rests.
    frost: bool,
    pub arrow: Option<Arrow>, card: Rect,
    /// The corner he holds on to, and where his middle is while he is dragged along the edge.
    right: bool, slide: Option<f32>,
    /// How big the user pulled the small chat, in points, and which edge is in his hand now, with how far from it he took it.
    own: Option<(f32, f32)>, pull: Option<((i8, i8), (f32, f32))>,
    kept: Option<Rect>, saving: Option<Task<()>>, at: PathBuf,
    /// Whether the big window is the one that was left: then it comes back with the app.
    left: bool, hush: bool,
    /// The conversation it showed, to come back to it.
    talk: Option<String>,
    /// A page that comes or goes: which one leaves and how far it is.
    pub turn: Option<(View, Moving)>,
    /// In the page of the music instead of on the edge.
    dive: dive::Dive,
    quiet: bool, _held: Vec<Subscription>,
}
impl Default for State {
    fn default() -> State {
        State { native: None, shape: Shape::Away, page: Page::Chat, browsing: false, choosing: false, trip: 0, moving: false, glow: 1.0, lay: None, frost: false, arrow: None, card: Rect::default(), right: true, slide: None, own: None, pull: None, kept: None, saving: None, left: false, hush: false, talk: None,
            at: PathBuf::new(), turn: None, dive: dive::Dive::default(), quiet: cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some(), _held: vec![] }
    }
}
/// What the card shows. The chat is on the left of all and what it opens, on its right.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum View { #[default] Chat, Threads, List, Connectors, Music, Agents, Inbox, Archived, Automations, Pulls, Usage, Aside }
impl State {
    pub fn view(&self) -> View { match self.page { Page::Threads => View::Threads, Page::Music => View::Music, Page::Agents => View::Agents, Page::Inbox => View::Inbox, Page::Archived => View::Archived, Page::Automations => View::Automations, Page::Pulls => View::Pulls, Page::Usage => View::Usage, Page::Chat if self.choosing => View::Connectors, Page::Chat if self.browsing => View::List, Page::Chat => View::Chat } }
    /// The big one, or on its way to it: no need to say again who he is.
    pub fn roomy(&self) -> bool { self.shape == Shape::Room }
    /// Where the small chat is, while it shows.
    pub fn card_rect(&self) -> Option<Rect> { (self.shape == Shape::Card).then_some(self.card) }
    fn card_at(&self, trip: u64) -> Option<(Rect, Arrow)> {
        if self.trip != trip { return None; }
        Some((self.card_rect()?, self.arrow?))
    }
    /// The big window, not minimized nor hidden (a script never shows it).
    pub fn in_sight(&self) -> bool { self.quiet || self.native.is_some_and(float::shown) }
    fn middle(&self, width: f32) -> f32 { self.slide.unwrap_or_else(|| geometry::along(if self.right { width } else { 0.0 }, width)) }
}

/// Once, with the window just made and still out of sight.
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let keys = if cfg!(target_os = "macos") { "cmd-w" } else { "ctrl-w" };
    cx.bind_keys([KeyBinding::new(keys, Shut, None)]);
    let moved = cx.observe_window_bounds(window, |room, window, cx| follow(room, window, cx));
    let me = cx.weak_entity();
    // Its red button puts it away; Bruh goes on, on the desktop.
    window.on_window_should_close(cx, move |window, cx| { let _ = me.update(cx, |room, cx| away(room, window, cx)); false });
    // Back in front with nothing chosen, what is written is for the chat.
    let woke = cx.observe_window_activation(window, |room, window, cx| {
        let elsewhere = matches!(room.side, Some(Side::Settings | Side::Web | Side::Terminal | Side::Canvas));
        if window.is_window_active() && room.parts.stage.shape != Shape::Away && !elsewhere && window.focused(cx).is_none() { room.fields.text.update(cx, |f, cx| f.focus(window, cx)); }
    });
    let heard = float::watch(room, window, cx, touched);
    let s = &mut room.parts.stage;
    s._held = [Some(moved), Some(woke), heard].into_iter().flatten().collect();
    s.native = float::native(window);
    if let Some(n) = s.native { native::glass(n); crate::zoom::wear(n); }
    s.at = room.desk.home.join("ventana.json");
    let mut back = false;
    let mut talk = None;
    if let Some(v) = std::fs::read(&s.at).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) {
        let n = |k: usize| v["frame"][k].as_f64().map(|n| n as f32);
        if let (Some(x), Some(y), Some(w), Some(h)) = (n(0), n(1), n(2), n(3)) { s.kept = Some(Rect { x, y, w, h }); }
        s.right = v["right"].as_bool().unwrap_or(true);
        s.own = v["card"][0].as_f64().zip(v["card"][1].as_f64()).map(|(w, h)| (w as f32, h as f32));
        back = v["open"].as_bool().unwrap_or(false);
        talk = v["chat"].as_str().map(str::to_owned);
    }
    // Quitting is not putting it away: what was moved in the last half second is written too, before the app goes.
    cx.on_app_quit(|room, _| {
        let s = &mut room.parts.stage;
        if let Some(n) = s.native.filter(|_| s.shape == Shape::Room && !s.moving) { s.kept = Some(native::now(n)); }
        let _ = bruh_core::store::write(&s.at, left(s).as_bytes());
        async {}
    }).detach();
    // Once the window is made and he is on the desktop: it opens where it was, with no sound, as if it had never gone.
    if back { cx.defer_in(window, move |room, window, cx| {
        if let Some(id) = talk.filter(|id| room.desk.read(|s| s.chat(id).is_some())) { room.show(Some(id), window, cx); }
        let loud = std::mem::replace(&mut room.parts.stage.hush, true); grow(room, window, cx); room.parts.stage.hush = loud;
    }); }
}
/// Another conversation is in front.
pub fn talks(room: &mut Room, cx: &App) { let s = &mut room.parts.stage; if s.talk != room.chat { s.talk = room.chat.clone(); if s.left { keep(s, cx); } } }
/// What is written of the window.
fn left(s: &State) -> String {
    let (frame, card) = (s.kept.map(|r| [r.x, r.y, r.w, r.h]), s.own.map(|(w, h)| [w, h]));
    json!({"frame": frame, "right": s.right, "card": card, "open": s.left, "chat": s.talk}).to_string()
}

/// Keeps where the window was left, off the thread of the interface.
fn keep(s: &State, cx: &App) {
    let (at, words) = (s.at.clone(), left(s));
    cx.background_executor().spawn(async move { let _ = bruh_core::store::write(&at, words.as_bytes()); }).detach();
}

/// He was touched, or asked for something from his menu.
fn touched(room: &mut Room, touch: &Touch, window: &mut Window, cx: &mut Context<Room>) {
    match touch {
        Touch::Click(_) => match room.parts.stage.shape {
            Shape::Away => { if let Some(chat) = crate::callcard::told_apart(room) { room.show(Some(chat), window, cx); } open(room, Page::Chat, window, cx) }
            Shape::Card => away(room, window, cx), Shape::Room => shrink(room, true, window, cx) },
        // With the chat open he takes it along, and in the big one he goes along the edge without letting go of it.
        Touch::Drag(spot) => match room.parts.stage.shape {
            Shape::Room if !room.parts.stage.moving => {
                let Some(w) = room.parts.stage.native.map(native::now) else { return };
                room.parts.stage.slide = Some(geometry::along((spot.frame.mid().0 - w.x) / spot.unit, w.w / spot.unit));
                sit(room, cx);
            }
            Shape::Card => anchor(room, spot, cx),
            _ => {}
        },
        Touch::Drop(spot) => match room.parts.stage.shape { Shape::Room => let_go(room, window, cx), Shape::Card => anchor(room, spot, cx), Shape::Away => {} },
        Touch::Open(chat) => { if let Some(chat) = chat { room.show(Some(chat.clone()), window, cx); } open(room, Page::Chat, window, cx) }
        Touch::Away => if room.parts.stage.shape == Shape::Card { away(room, window, cx) },
        Touch::Agents => open(room, Page::Agents, window, cx),
        Touch::Review => crate::life::company::look(room, window, cx),
        Touch::Usage => crate::usage::toggle(room, cx),
    }
}

/// Escape puts away what is nearest: what is being said or read, what is chosen, the page, the panel and then the small chat.
pub fn escape(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.scenery.onboarding.is_some() || crate::question::leave(room, window, cx) { return; }
    if room.dictated.is_some() { room.dictate(cx); }
    else if room.reading.is_some() { room.body.voice().stop_reading(); }
    else if room.parts.stage.browsing || room.parts.stage.choosing { (room.parts.stage.browsing, room.parts.stage.choosing) = (false, false); }
    else if crate::palette::leave(room, window, cx) || crate::recent::leave(room, cx) || crate::aside::leave(room, window, cx) {}
    else if crate::inbox::back(room, window, cx) || crate::archive::back(room, window, cx) || crate::room::settings::automations::page::back(room, window, cx) || crate::pulls::back(room, window, cx) {}
    else if crate::crew::helpers::inside(room).is_some() { crate::crew::leave(room, window, cx); }
    else if crate::outputs::escape(room, cx) {}
    else if room.side == Some(Side::Home) && room.parts.sides.deck.search.iter().any(|s| s.as_ref().is_some_and(|f| !f.read(cx).value().is_empty())) {
        for f in room.parts.sides.deck.search.clone().into_iter().flatten() { f.update(cx, |i, cx| i.set_value("", window, cx)); }
    }
    else if room.panel_expanded() {
        let who = room.whose();
        if let Some(ws) = room.parts.sides.deck.workspaces.get_mut(&who) { ws.expanded = None; }
    }
    else if room.parts.stage.shape == Shape::Card { away(room, window, cx); }
    // From the one beside it, back to the list alone.
    else if room.side.is_none() && crate::sides::list_beside(room) { open(room, Page::Threads, window, cx); }
    else { room.side = None; }
    cx.notify();
}
/// Moves a window of another part, with nothing of GPUI borrowed.
#[cfg(target_os = "macos")]
pub fn put(n: float::Native, r: Rect) { native::frame(n, r); native::key(n); }
#[cfg(target_os = "macos")]
pub fn key(n: float::Native) { native::key(n); }
/// Any click in the window of the chat: from there on what is written is for it.
pub fn clicked(room: &Room, cx: &mut Context<Room>) { let s = &room.parts.stage; if let Some(n) = s.native.filter(|_| s.shape == Shape::Room) { soon(cx, move || native::touched(n)); } }
/// Runs what draws at once when nothing of GPUI is borrowed.
fn soon(cx: &mut Context<Room>, what: impl FnOnce() + 'static) { cx.spawn(async move |_, _| what()).detach(); }

/// The big window in front with the keyboard, asked a few times: the first may come before the system has it as an app of the Dock.
fn insist(n: float::Native, cx: &mut Context<Room>) {
    cx.spawn(async move |this, cx| for wait in [0u64, 50, 120, 250, 500] {
        cx.background_executor().timer(Duration::from_millis(wait)).await;
        let open = this.read_with(cx, |room, _| room.parts.stage.shape == Shape::Room).unwrap_or(false);
        if !open || native::take(n) { return; }
    }).detach();
}

/// Recheck the current shape after yielding. A delayed update from the big
/// window must never put a rectangular blur behind the popover's clear rim.
pub fn frost(room: &mut Room, cx: &mut Context<Room>) {
    let on = room.parts.stage.shape.needs_glass(crate::scenery::covers(cx));
    let s = &mut room.parts.stage;
    let Some(n) = s.native.filter(|_| s.frost != on) else { return };
    s.frost = on;
    cx.spawn(async move |this, cx| {
        let latest = this.read_with(cx, |room, cx| room.parts.stage.shape.needs_glass(crate::scenery::covers(cx)));
        if latest.ok() == Some(on) { native::frost(n, on); }
    }).detach();
}
/// A move queued by the small chat may run after it grew or closed. Apply
/// only the current placement, without interrupting a fade already in progress.
fn move_card(n: Native, trip: u64, frame: Rect, arrow: Arrow, cx: &mut Context<Room>) {
    cx.spawn(async move |this, cx| {
        let current = this.read_with(cx, |room, _| room.parts.stage.card_at(trip)).ok().flatten();
        if current == Some((frame, arrow)) { native::card(n, frame, arrow); }
    }).detach();
}
/// Beside his head, with the arrow in it. The window of the chat goes with him.
fn anchor(room: &mut Room, spot: &float::Spot, cx: &mut Context<Room>) {
    let s = &mut room.parts.stage;
    let Some(n) = s.native else { return };
    let (frame, arrow) = geometry::anchor(spot, s.page == Page::Chat, s.own, crate::zoom::now());
    if s.card == frame && s.arrow == Some(arrow) { return; }
    (s.card, s.arrow) = (frame, Some(arrow));
    move_card(n, s.trip, frame, arrow, cx);
    cx.notify();
}

/// Shows a page: in the big window if it is open, or in the card beside him.
pub fn open(room: &mut Room, page: Page, window: &mut Window, cx: &mut Context<Room>) {
    let s = &mut room.parts.stage;
    let Some(n) = s.native else { return };
    let (before, quiet) = (s.shape, s.quiet);
    if before != Shape::Away && s.page != page { room.body.chimes.play(Chime::Page); }
    let s = &mut room.parts.stage;
    s.page = page;
    // Before anyone chooses what goes beside it.
    room.follow_front(cx);
    if page == Page::Inbox { crate::inbox::shown(room, window, cx); }
    if page == Page::Pulls { crate::pulls::shown(room, window, cx); }
    if page == Page::Usage { crate::usage::shown(room, window, cx); }
    if before == Shape::Room {
        if room.side == Some(Side::Settings) { room.leave_settings(window, cx); }
        else if page == Page::Chat { room.fields.text.update(cx, |f, cx| f.focus(window, cx)); }
        if quiet { soon(cx, move || native::show(n, true)) } else { insist(n, cx) }
        return cx.notify();
    }
    if float::hidden(room, cx) { float::reveal(room, cx); }
    // Without him on the desktop there is nothing to go beside: the big one is the chat.
    let Some(spot) = float::spot(room, cx).or_else(|| float::home(room, cx).and_then(|_| float::spot(room, cx))) else { return grow(room, window, cx) };
    if before == Shape::Away { room.body.chimes.play(Chime::Open); }
    let s = &mut room.parts.stage;
    let (frame, arrow) = geometry::anchor(&spot, page == Page::Chat, s.own, crate::zoom::now());
    (s.shape, s.card, s.arrow, s.glow, s.lay, s.moving) = (Shape::Card, frame, Some(arrow), 1.0, None, false);
    if before == Shape::Card { move_card(n, s.trip, frame, arrow, cx); return cx.notify(); }
    s.trip += 1;
    let (round, still) = (s.trip, cx.reduce_motion());
    // These pages keep the keyboard they took.
    if !matches!(page, Page::Threads | Page::Inbox | Page::Archived | Page::Automations | Page::Pulls | Page::Usage) { room.fields.text.update(cx, |f, cx| f.focus(window, cx)); }
    cx.notify();
    cx.spawn_in(window, async move |this, cx| {
        let Ok(Some((frame, arrow))) = this.read_with(cx, |room, _| room.parts.stage.card_at(round)) else { return };
        native::fade(n, if still { 1.0 } else { 0.0 });
        native::card(n, frame, arrow);
        native::show(n, quiet);
        if still { return; }
        run(cx, 0.12, |t, cx| { let here = this.read_with(cx, |room, _| room.parts.stage.trip == round).unwrap_or(false); if here { native::fade(n, t); } here }).await;
    }).detach();
}

/// Puts the chat away. He stays, on the desktop.
pub fn away(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    crate::hello::gone(cx);
    let s = &mut room.parts.stage;
    let Some(n) = s.native else { return };
    match s.shape {
        Shape::Away => {}
        Shape::Room => shrink(room, false, window, cx),
        Shape::Card => {
            (s.shape, s.browsing, s.choosing, s.turn) = (Shape::Away, false, false, None);
            s.trip += 1;
            // Never leave the microphone open behind a closed chat.
            if room.dictated.is_some() { room.dictate(cx); }
            room.body.chimes.play(Chime::Close);
            soon(cx, move || native::out(n));
            cx.notify();
        }
    }
}

fn screen_of(r: Rect) -> Option<Screen> { let all = float::screens(); let (x, y) = r.mid(); all.iter().find(|s| s.full.has((x, y))).or(all.first()).copied() }
fn hold(edge: f32, duck: f32, middle: f32, width: f32, hands: bool) -> Hold { Hold { edge, duck, side: if middle > width / 2.0 { -1.0 } else { 1.0 }, hands } }

/// The small chat grows into a window and he gets smaller and holds on to its edge.
pub fn grow(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let s = &room.parts.stage;
    let Some(n) = s.native else { return };
    if s.shape == Shape::Room { return if s.quiet { soon(cx, move || native::show(n, true)) } else { insist(n, cx) }; }
    let spot = float::spot(room, cx);
    let Some(screen) = spot.as_ref().and_then(|s| screen_of(s.frame)).or_else(|| float::screens().first().copied()) else { return };
    let rail = room.parts.sides.marks.rail;
    let s = &mut room.parts.stage;
    let to = s.kept.and_then(|k| geometry::kept(k, &float::screens(), &screen)).unwrap_or_else(|| geometry::fresh(rail, &screen));
    let zoom = crate::zoom::now();
    let to = geometry::enough(to, zoom, &screen);
    // From the card, from him, or without either of them from close to its own place.
    let from = if s.shape == Shape::Card { s.card } else { spot.map(|s| s.frame.grown(-30.0 * s.unit, -30.0 * s.unit)).unwrap_or_else(|| to.grown(-to.w * 0.03, -to.h * 0.03)) };
    let (still, quiet, u) = (cx.reduce_motion(), s.quiet, screen.unit);
    let start = spot.map(|s| s.frame);
    s.trip += 1;
    s.left = true;
    s.card = from;
    (s.shape, s.moving, s.arrow, s.slide) = (Shape::Room, true, None, None);
    (s.glow, s.lay) = (if still { 1.0 } else { 0.0 }, Some(size(px(to.w / u / zoom), px(to.h / u / zoom))));
    let (round, middle) = (s.trip, s.middle(to.w / u));
    let (seat, edge, duck) = geometry::seat(to, middle, &screen);
    let hush = s.hush;
    if !still && !hush { room.body.chimes.play(Chime::Page); }
    room.fields.text.update(cx, |f, cx| f.focus(window, cx));
    cx.notify();
    cx.spawn_in(window, async move |this, cx| {
        native::least(n, 1.0, 1.0);
        native::room(n, if still { to } else { from });
        native::fade(n, 1.0);
        native::show(n, quiet);
        if !quiet { let _ = this.update(cx, |_, cx| insist(n, cx)); }
        let done = still || run(cx, TRIP, |t, cx| {
            let here = this.update(cx, |room, cx| {
                if room.parts.stage.trip != round { return false; }
                room.parts.stage.glow = (t * 1.6).min(1.0);
                if let Some(start) = start { float::seat(room, Some(Seat { frame: start.toward(seat, t), hold: hold(84.0 + (edge - 84.0) * t, duck * t, middle, to.w / u, t > 0.8), over: n.raw(), inside: 0.0 }), cx); }
                cx.notify();
                true
            }).unwrap_or(false);
            if here { native::frame(n, from.toward(to, t)); }
            here
        }).await;
        if !done { return; }
        let least = geometry::least(crate::zoom::now());
        native::least(n, least.0, least.1);
        let _ = this.back_in(cx, |room, window, cx| {
            let s = &mut room.parts.stage;
            (s.moving, s.lay, s.glow) = (false, None, 1.0);
            sit(room, cx);
            remember(room, window, cx);
            cx.notify();
        });
    }).detach();
}

/// The Dock, or opening the app while it runs, as Swift's `reveal`: the big chat if it is open, else he comes out.
pub fn reopen(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.stage.shape == Shape::Room { open(room, room.parts.stage.page, window, cx) }
    else if float::home(room, cx).is_some() { float::reveal(room, cx) }
    else { grow(room, window, cx) }
}

/// Closes the big chat. `small` goes back to the one beside him, at the place it came from.
pub fn shrink(room: &mut Room, small: bool, window: &mut Window, cx: &mut Context<Room>) {
    let s = &room.parts.stage;
    let Some(n) = s.native.filter(|_| s.shape == Shape::Room) else { return };
    // Without him there is no small one to go back to.
    let small = small && float::home(room, cx).is_some();
    let from = native::now(n);
    let Some(screen) = screen_of(from) else { return };
    let (place, still, u) = (float::home(room, cx), cx.reduce_motion(), screen.unit);
    let start = float::spot(room, cx).map(|s| s.frame);
    let s = &mut room.parts.stage;
    if !s.moving { s.kept = Some(from); }
    s.left = false;
    keep(s, cx);
    // The small chat opens where the big one ends.
    let mut to = if small { s.card } else { from.grown(-from.w * 0.03, -from.h * 0.03) };
    let far = to.right() < screen.usable.x || to.x > screen.usable.right() || to.bottom() < screen.usable.y || to.y > screen.usable.bottom();
    if small && (far || to.w <= 0.0) { to = from.grown(-from.w * 0.2, -from.h * 0.1); }
    let (middle, page) = (s.middle(from.w / u), s.page);
    let (_, edge, duck) = geometry::seat(from, middle, &screen);
    s.trip += 1;
    let round = s.trip;
    // The text is not broken again while the window closes over it.
    (s.moving, s.slide, s.lay) = (true, None, Some(size(px(from.w / u / crate::zoom::now()), px(from.h / u / crate::zoom::now()))));
    if room.dictated.is_some() { room.dictate(cx); }
    if !small { room.body.chimes.play(Chime::Close); }
    cx.notify();
    cx.spawn_in(window, async move |this, cx| {
        native::least(n, 1.0, 1.0);
        let done = still || run(cx, TRIP, |t, cx| {
            let here = this.update(cx, |room, cx| {
                if room.parts.stage.trip != round { return false; }
                room.parts.stage.glow = (1.0 - t * 1.8).max(0.0);
                if let (Some(a), Some(b)) = (start, place) { float::seat(room, Some(Seat { frame: a.toward(b, t), hold: hold(edge + (84.0 - edge) * t, duck * (1.0 - t), middle, from.w / u, false), over: n.raw(), inside: 0.0 }), cx); }
                cx.notify();
                true
            }).unwrap_or(false);
            if here { native::frame(n, from.toward(to, t)); if !small { native::fade(n, 1.0 - t * 1.6); } }
            here
        }).await;
        if !done { return; }
        // He is let go while the window is still: tied to it, the system would take him along when it jumps to where the card is, and
        // he would stay on its corner. The untying takes a turn of the system.
        if this.update(cx, |room, cx| float::seat(room, None, cx)).is_err() { return; }
        cx.background_executor().timer(Duration::from_millis(16)).await;
        // Asked back in that moment, there is another trip.
        if !this.read_with(cx, |room, _| room.parts.stage.trip == round).unwrap_or(false) { return; }
        native::out(n);
        let _ = this.back_in(cx, |room, window, cx| {
            let s = &mut room.parts.stage;
            (s.shape, s.moving, s.lay, s.glow) = (Shape::Away, false, None, 1.0);
            // What was open beside the chat does not come back with it.
            room.side = None;
            if small { open(room, page, window, cx); }
            cx.notify();
        });
        // Behind the last drawing of the window, so it is not seen to jump.
        if !small { native::fade(n, 1.0); }
        let gone = native::leave();
        // The one that takes the front takes the keyboard too, a moment later: the card asks for it back.
        if small {
            if gone { cx.background_executor().timer(Duration::from_millis(60)).await; }
            let (here, quiet) = this.read_with(cx, |room, _| (room.parts.stage.shape == Shape::Card, room.parts.stage.quiet)).unwrap_or((false, true));
            if here { native::show(n, quiet); }
        }
        rest(&this, gone, cx).await;
    }).detach();
}
/// With nobody else in this desktop it stays in the Dock until another app is in front.
async fn rest(this: &WeakEntity<Room>, gone: bool, cx: &mut AsyncWindowContext) {
    if gone { return; }
    loop {
        cx.background_executor().timer(Duration::from_millis(400)).await;
        let big = this.read_with(cx, |room, _| room.parts.stage.shape == Shape::Room).unwrap_or(true);
        if big || native::leave() { return; }
    }
}

/// One frame for both the launch silk and the workspace that will appear under it.
pub(crate) fn intro_frame(room: &Room, screen: Screen) -> Rect {
    if room.parts.stage.shape == Shape::Room && let Some(n) = room.parts.stage.native {
        return native::now(n);
    }
    let rail = room.parts.sides.marks.rail;
    let zoom = crate::zoom::now();
    let u = screen.unit;
    let mut to = geometry::enough(geometry::fresh(rail, &screen), zoom, &screen);
    // Give the blurred fresh app generous breathing room around the 620x560 onboarding card when the display allows.
    let want_w = (1020.0 * u).min(screen.usable.w - 36.0 * u);
    let want_h = (680.0 * u).min(screen.usable.h - (geometry::RISE + 28.0) * u);
    if want_w > to.w { to.w = want_w.round(); }
    if want_h > to.h { to.h = want_h.round(); }
    let below = (((screen.usable.h / u) - (to.h / u + geometry::RISE)) * 0.5).max(0.0);
    to.x = (screen.usable.mid().0 - to.w * 0.5).round();
    to.y = (screen.usable.bottom() - (below + to.h / u) * u).round();

    to
}

/// Opens the fresh main app window cleanly on the active display behind the opaque start splash,
/// so when the splash silk contracts into the onboarding card, the freshly-opened blurred app is
/// already live behind it. Returns the exact window rect in screen units.
pub fn open_for_onboarding(room: &mut Room, screen: Screen, behind_splash: bool, window: &mut Window, cx: &mut Context<Room>) -> Option<Rect> {
    let n = room.parts.stage.native?;
    // When replaying splash + onboarding from an already-open main window, preserve its exact frame.
    if room.parts.stage.shape == Shape::Room {
        let cur = native::now(n);
        if behind_splash && !room.parts.stage.quiet {
            window.defer(cx, move |_, cx| {
                cx.spawn(async move |_| native::show_behind_splash(n)).detach();
            });
        }
        return Some(cur);
    }
    let to = intro_frame(room, screen);
    let zoom = crate::zoom::now();
    let s = &mut room.parts.stage;
    s.trip += 1;
    s.left = true;
    s.kept = Some(to);
    (s.shape, s.moving, s.arrow, s.slide, s.glow, s.lay) = (Shape::Room, false, None, None, 1.0, None);
    let quiet = s.quiet;
    let least = geometry::least(zoom);
    let actual = to;
    cx.notify();
    window.defer(cx, move |_, cx| {
        cx.spawn(async move |_| {
            native::least(n, least.0, least.1);
            native::room(n, actual);
            native::fade(n, 1.0);
            if quiet { native::show(n, true); }
            else if behind_splash { native::show_behind_splash(n); }
            else { native::show(n, false); }
        }).detach();
    });
    Some(to)
}

/// Brings the main window to the front with keyboard focus as the start splash hands off to onboarding.
pub fn focus_onboarding(room: &mut Room, cx: &mut Context<Room>) {
    let s = &room.parts.stage;
    if s.shape != Shape::Room || s.quiet { return; }
    if let Some(n) = s.native { insist(n, cx); }
}

/// Computes Bruh's seated position on the top edge of the main window without applying it yet.
pub fn seat_of(room: &Room) -> Option<Seat> {
    let s = &room.parts.stage;
    let n = s.native.filter(|_| s.shape == Shape::Room && !s.moving)?;
    let w = native::now(n);
    let screen = screen_of(w)?;
    let (width, middle) = (w.w / screen.unit, s.middle(w.w / screen.unit));
    let (frame, edge, duck) = geometry::seat(w, middle, &screen);
    let (frame, edge) = dive::way(&s.dive, w, screen.unit * crate::zoom::now(), frame, edge);
    let duck = duck * (1.0 - s.dive.at * 3.0).max(0.0);
    let (hands, inside) = (s.dive.at < 0.12, dive::depth(&s.dive));
    Some(Seat { frame, hold: hold(edge, duck, middle, width, hands), over: n.raw(), inside })
}

/// Completes first-launch onboarding with Bruh's signature arrival from the side notch onto the app window.
pub fn arrive_from_notch(room: &mut Room, cx: &mut Context<Room>) {
    let seat = seat_of(room);
    float::arrive_from_notch(room, seat, cx);
}

/// Re-seats Bruh onto the main window after a standalone onboarding replay.
pub fn reseat(room: &mut Room, cx: &mut Context<Room>) { sit(room, cx); }

/// Where he is when the big chat is open.
fn sit(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.scenery.onboarding.is_some() { return; }
    let s = &room.parts.stage;
    let Some(n) = s.native.filter(|_| s.shape == Shape::Room && !s.moving) else { return };
    let w = native::now(n);
    let Some(screen) = screen_of(w) else { return };
    let (width, middle) = (w.w / screen.unit, s.middle(w.w / screen.unit));
    let (frame, edge, duck) = geometry::seat(w, middle, &screen);
    let (frame, edge) = dive::way(&s.dive, w, screen.unit * crate::zoom::now(), frame, edge);
    let duck = duck * (1.0 - s.dive.at * 3.0).max(0.0);
    let (hands, inside) = (s.dive.at < 0.12, dive::depth(&s.dive));
    float::seat(room, Some(Seat { frame, hold: hold(edge, duck, middle, width, hands), over: n.raw(), inside }), cx);
}
/// He goes to the nearest corner and stays there the next times.
fn let_go(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let s = &mut room.parts.stage;
    let (Some(n), Some(from)) = (s.native, s.slide) else { return };
    let w = native::now(n);
    let Some(screen) = screen_of(w) else { return };
    let width = w.w / screen.unit;
    s.right = from > width / 2.0;
    let to = geometry::along(if s.right { width } else { 0.0 }, width);
    keep(s, cx);
    if cx.reduce_motion() { s.slide = None; return sit(room, cx); }
    s.trip += 1;
    let round = s.trip;
    cx.spawn_in(window, async move |this, cx| {
        let done = run(cx, TRIP, |t, cx| this.update(cx, |room, cx| { if room.parts.stage.trip != round { return false; } room.parts.stage.slide = Some(from + (to - from) * t); sit(room, cx); true }).unwrap_or(false)).await;
        if done { let _ = this.update(cx, |room, cx| { room.parts.stage.slide = None; sit(room, cx); }); }
    }).detach();
}
/// The big window was moved or changed size by hand: he goes with it.
fn follow(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.stage.shape != Shape::Room || room.parts.stage.moving { return; }
    sit(room, cx);
    remember(room, window, cx);
}
/// Moving and zooming send many notices: it is kept once they stop.
fn remember(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let wait = cx.background_executor().timer(Duration::from_millis(500));
    room.parts.stage.saving = Some(cx.spawn_in(window, async move |this, cx| {
        wait.await;
        let _ = this.update(cx, |room, cx| { let s = &mut room.parts.stage; if let Some(n) = s.native.filter(|_| s.shape == Shape::Room && !s.moving) { s.kept = Some(native::now(n)); keep(s, cx); } });
    }));
}

/// A trip that goes with the clock. A frame that took long delays it instead of skipping part of it. `false` if it was cut.
async fn run(cx: &mut AsyncWindowContext, seconds: f32, mut step: impl FnMut(f32, &mut AsyncWindowContext) -> bool) -> bool {
    let (mut time, mut last) = (0.0f32, Instant::now());
    loop {
        if !step(glide(time / seconds), cx) { return false; }
        if time >= seconds { return true; }
        cx.background_executor().timer(Duration::from_micros(8300)).await;
        time += last.elapsed().as_secs_f32().min(1.0 / 40.0);
        last = Instant::now();
    }
}

/// What the hand takes to make the small chat bigger or smaller: its edges and corners, but the one with the arrow. Two clicks
/// give it back its own size.
pub fn edges(room: &Room, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let s = &room.parts.stage;
    let Some(arrow) = s.arrow.filter(|_| s.shape == Shape::Card) else { return vec![] };
    use geometry::{RIM, Side, rim};
    let held = match arrow.side { Side::Left => (-1, 0), Side::Right => (1, 0), Side::Top => (0, -1), Side::Bottom => (0, 1) };
    let unit = float::spot(room, cx).map_or(1.0, |s| s.unit);
    let mut all: Vec<AnyElement> = vec![];
    // A little out of the line and a little in; the corners go over the sides.
    let (out, wide, corner) = ((rim() - 4.0).max(0.0), 8.0, 16.0);
    for edge in [(-1i8, 0i8), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
        if held.0 != 0 && edge.0 == held.0 || held.1 != 0 && edge.1 == held.1 { continue; }
        let cursor = match edge { (_, 0) => CursorStyle::ResizeLeftRight, (0, _) => CursorStyle::ResizeUpDown, (a, b) if a == b => CursorStyle::ResizeUpLeftDownRight, _ => CursorStyle::ResizeUpRightDownLeft };
        let thick = if edge.0 != 0 && edge.1 != 0 { corner } else { wide };
        let d = div().id(SharedString::from(format!("edge {} {}", edge.0, edge.1))).absolute().cursor(cursor).occlude();
        let d = match edge.0 { -1 => d.left(px(out)).w(px(thick)), 1 => d.right(px(out)).w(px(thick)), _ => d.left(px(out + corner)).right(px(out + corner)) };
        let d = match edge.1 { -1 => d.top(px(out)).h(px(thick)), 1 => d.bottom(px(out)).h(px(thick)), _ => d.top(px(out + corner)).bottom(px(out + corner)) };
        all.push(d.on_mouse_down(MouseButton::Left, cx.listener(move |room, e: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            let s = &mut room.parts.stage;
            if e.click_count == 2 { crate::typing::touch::align(); (s.own, s.pull) = (None, None); keep(&room.parts.stage, cx); return place(room, cx); }
            let (p, r) = (float::pointer(), s.card);
            let rim = RIM * unit;
            let line = (if edge.0 < 0 { r.x + rim } else { r.right() - rim }, if edge.1 < 0 { r.y + rim } else { r.bottom() - rim });
            s.pull = Some((edge, (p.0 - line.0, p.1 - line.1)));
            cx.notify();
        })).into_any_element());
    }
    if s.pull.is_some() {
        let me = cx.entity().downgrade();
        all.push(canvas(|_, _, _| {}, move |_, _, window, _| {
            let (held, done) = (me.clone(), me.clone());
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = held.update(cx, |room, cx| if e.pressed_button == Some(MouseButton::Left) { pull(room, cx) } else { drop_edge(room, cx) }); });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = done.update(cx, |room, cx| drop_edge(room, cx)); });
        }).absolute().size_0().into_any_element());
    }
    all
}
fn pull(room: &mut Room, cx: &mut Context<Room>) {
    let Some(((edge, off), spot)) = room.parts.stage.pull.zip(float::spot(room, cx)) else { return };
    let (p, s) = (float::pointer(), &mut room.parts.stage);
    s.own = Some(geometry::pulled(&spot, s.page == Page::Chat, s.own, edge, (p.0 - off.0, p.1 - off.1), crate::zoom::now()));
    anchor(room, &spot, cx);
}
fn drop_edge(room: &mut Room, cx: &mut Context<Room>) { if room.parts.stage.pull.take().is_some() { keep(&room.parts.stage, cx); cx.notify(); } }
/// Another zoom was chosen: the small chat takes its size, and the big one keeps its own while what it shows fits.
pub fn zoomed(room: &mut Room, cx: &mut Context<Room>) {
    let s = &room.parts.stage;
    let Some(n) = s.native else { return };
    crate::zoom::wear(n);
    match s.shape {
        Shape::Away => {}
        Shape::Card => place(room, cx),
        // On its way, the end of the trip does the same.
        Shape::Room if s.moving => {}
        Shape::Room => soon(cx, move || {
            let (zoom, now) = (crate::zoom::now(), native::now(n));
            let least = geometry::least(zoom);
            native::least(n, least.0, least.1);
            if let Some(to) = screen_of(now).map(|s| geometry::enough(now, zoom, &s)).filter(|to| *to != now) { native::frame(n, to); }
        }),
    }
    cx.notify();
}
fn place(room: &mut Room, cx: &mut Context<Room>) { if let Some(spot) = float::spot(room, cx) { anchor(room, &spot, cx); } cx.notify(); }

/// The light round the card where there is no popover of the system under it, which brings its own.
pub fn rim(arrow: Option<Arrow>, cx: &App) -> AnyElement {
    if cfg!(target_os = "macos") { return Empty.into_any_element(); }
    let l = Look::of(cx);
    let ink = if l.ink.l > 0.5 { white().opacity(0.15) } else { white().opacity(0.6) };
    canvas(|_, _, _| {}, move |b, _, window, _| {
        let mut path = PathBuilder::stroke(px(1.0));
        // The outline is counted in points.
        let zoom = crate::zoom::now();
        let at = |x: f32, y: f32| point(b.origin.x + px(x / zoom), b.origin.y + px(y / zoom));
        for p in native::outline(f32::from(b.size.width) * zoom, f32::from(b.size.height) * zoom, arrow) {
            match p { native::Pen::Move(x, y) => path.move_to(at(x, y)), native::Pen::Line(x, y) => path.line_to(at(x, y)), native::Pen::Curve(c) => path.cubic_bezier_to(at(c[4], c[5]), at(c[0], c[1]), at(c[2], c[3])) }
        }
        path.close();
        if let Ok(path) = path.build() { window.paint_path(path, ink); }
    }).absolute().inset_0().into_any_element()
}
/// The big window and its place so far under the bar of the system, and the move itself, for `bench duck`.
#[cfg(feature = "puppet")]
impl Room {
    pub fn ducking(&self, under: f32) -> Option<(Native, Rect)> {
        let n = self.parts.stage.native?;
        let now = native::now(n);
        let screen = screen_of(now)?;
        Some((n, Rect { y: screen.usable.y + under * screen.unit, ..now }))
    }
}
#[cfg(feature = "puppet")]
pub fn carry(n: Native, to: Rect) { native::frame(n, to) }
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool { puppet::order(room, what, rest, window, cx) }

#[cfg(test)]
mod tests {
    // Named one by one: a glob would bring the `test` of GPUI over the usual one.
    use super::{Arrow, Shape, State, geometry};
    #[test]
    fn pending_card_moves_expire_on_close_or_growth() {
        let arrow = Arrow { side: geometry::Side::Bottom, at: 120.0 };
        let mut state = State { shape: Shape::Card, arrow: Some(arrow), trip: 2, ..State::default() };
        assert_eq!(state.card_at(2), Some((state.card, arrow)));
        assert_eq!(state.card_at(1), None);
        for shape in [Shape::Away, Shape::Room] {
            state.shape = shape;
            assert_eq!(state.card_at(2), None);
        }
    }
    #[test]
    fn the_popover_never_inherits_the_opaque_window_rectangle() {
        for covered in [false, true] {
            assert_eq!(Shape::Room.needs_glass(covered), !covered);
            assert!(!Shape::Away.needs_glass(covered));
            assert!(!Shape::Card.needs_glass(covered));
        }
    }
}
