//! What hangs from him while the chat is closed: who speaks and what is said, and whatever waits for a yes. `installLive`,
//! `arrangeCall` and `stage` of AppDelegate+Live.swift; the card and its panel are `Sources/Live/CallPanel.swift`. In a live
//! conversation he goes up under the notch first and what is said hangs under his chin, in a pill with
//! the name of who says it; else the card goes beside him. The live conversation is one for all of Bruh (`own`): it is not in the chat.
mod asks;
pub(crate) use asks::{detail, word};
mod island;
mod own;
pub(crate) use own::{CHAT, PLACE, above, begin, ended, in_chat, told_apart};
mod pill;
mod place;
mod view;
#[cfg(feature = "puppet")]
mod puppet;

use crate::room::BackIn as _;
use crate::{float::{self, Touch}, room::{Room, Side}, stage::{self, Shape}};
use gpui::{prelude::*, *};
use gpui_component::Root;
use place::Anchor;
use std::{cell::RefCell, rc::Rc, time::Duration};
use view::{Card, Scene, Talk};

/// How often it looks again while the characters of a trip still run.
const AFTER_TRIP: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct State {
    /// Kept apart so that closing the main window can close it too.
    window: Rc<RefCell<Option<WindowHandle<Root>>>>,
    view: Option<Entity<Card>>,
    opening: Option<Task<()>>,
    /// Whether a live conversation was on the last time, to see it begin and end.
    live: bool,
    rising: Option<Task<()>>, retry: Option<Task<()>>,
    /// The conversation is of all of Bruh and not of the chat in front.
    own: own::Own,
    /// What a script says of the microphone and of his pointer, without a real call.
    muted: bool, pointing: bool,
    subs: Vec<Subscription>,
}

pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let me = cx.entity();
    let seen = cx.observe_in(&me, window, |room, _, window, cx| sync(room, window, cx));
    let front = cx.observe_window_activation(window, |room, window, cx| sync(room, window, cx));
    // Moved or put away: what hangs from him goes with him.
    let moved = float::watch(room, window, cx, |room, touch, window, cx| if matches!(touch, Touch::Drag(_) | Touch::Drop(_) | Touch::Away) { sync(room, window, cx) });
    let (main, shown) = (window.window_handle().window_id(), room.parts.call.window.clone());
    let gone = cx.on_window_closed(move |cx, id| if id == main && let Some(card) = shown.borrow_mut().take() { let _ = card.update(cx, |_, window, _| window.remove_window()); });
    room.parts.call.subs = [Some(seen), Some(front), moved, Some(gone)].into_iter().flatten().collect();
}
pub fn changed(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) { sync(room, window, cx); }
pub fn over(_: &mut Room, _: &mut Window, _: &mut Context<Room>) -> Option<AnyElement> { None }

/// Something of the window changed: a call that begins or ends takes him up or down, and the card says what there is to say.
fn sync(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let live = room.line.phase.is_some();
    if live != room.parts.call.live {
        room.parts.call.live = live;
        if room.parts.call.own.on { if live { own::take(room, window, cx) } else { own::give_back(room, window, cx) } }
        // Kept in the chat, from the big one he speaks where he is: the words go there.
        else if !room.parts.stage.roomy() {
            if live { jump(room, window, cx); }
            stage_him(room, live, window, cx);
        }
    }
    room.body.in_front(room.chat.as_deref());
    // In a conversation of the chat, at the top he comes down with the big one.
    if room.parts.stage.roomy() && !own::above(room) { room.parts.call.rising = None; float::unstage(room, cx); }
    arrange(room, window, cx);
}

/// The conversation leaves the chat and goes into him.
fn jump(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let chat = room.parts.stage.card_rect();
    if float::hidden(room, cx) {
        if chat.is_some() { stage::away(room, window, cx); }
        return float::reveal(room, cx);
    }
    let Some(chat) = chat else { return };
    stage::away(room, window, cx);
    float::jump(room, chat, cx);
}

/// In a live conversation he goes up to the middle of the top, under the notch, and the words hang below him like an island.
/// When it ends he goes back to where he was, unless the user moved him meanwhile.
fn stage_him(room: &mut Room, on: bool, window: &mut Window, cx: &mut Context<Room>) {
    if !on {
        room.parts.call.rising = None;
        return float::go_down(room, cx);
    }
    if !room.body.prefs.on("live.stage", true) || !float::ready_up(room, cx) { return; }
    // Wait for the trip from the chat, then rise. With the big window in his mouth he goes at once.
    let wait = Duration::from_millis(if float::flying(room, cx) { 1350 } else if float::gulp_ready(room, cx) { 0 } else { 50 });
    room.parts.call.rising = Some(cx.spawn_in(window, async move |this, cx| {
        cx.background_executor().timer(wait).await;
        let _ = this.back_in(cx, |room, window, cx| {
            room.parts.call.own.rising = false;
            if room.line.phase.is_none() { return; }
            float::go_up(room, cx);
            arrange(room, window, cx);
        });
    }));
}

/// The chat shows the same things: its card, or the big window in sight and not in the settings.
pub fn chat_open(room: &Room) -> bool {
    match room.parts.stage.shape {
        Shape::Card => true,
        Shape::Room => room.side != Some(Side::Settings) && room.parts.stage.in_sight(),
        Shape::Away => false,
    }
}

/// Whether what waits for a yes comes out of the notch: with him on the desktop, in the side tab or in the menu bar, it is theirs.
fn from_notch(him: bool, hidden: bool, in_notch: bool) -> bool { !him || hidden && in_notch }
/// The card is for when the chat is closed.
fn arrange(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let live = room.line.phase.is_some();
    // Up there he goes on over the big window, with what the conversation itself asks. The rest is asked in the window.
    let over = own::above(room) && room.parts.stage.shape == Shape::Room;
    let mine = over.then(|| room.body.call.lock().unwrap().as_ref().map(|c| c.0.clone()).unwrap_or_default());
    let asks = room.desk.read(|s| s.approvals.iter().filter(|a| mine.as_ref().is_none_or(|c| *c == a.chat)).cloned().collect::<Vec<_>>());
    // He is on his way up: nothing is said until he is there.
    if live && (room.parts.call.own.rising || room.parts.call.own.on && room.parts.stage.moving && !float::staged(room, cx)) { return hush(room, cx); }
    if chat_open(room) && !over || (!live && asks.is_empty()) {
        hush(room, cx);
        crate::notch::ask(room, vec![], window, cx);
        return crate::notch::elsewhere(room, float::staged(room, cx), cx);
    }
    crate::notch::elsewhere(room, float::staged(room, cx), cx);
    // Not on the desktop, or hidden in the notch: a card alone in the middle of the screen would come out of nobody.
    if !live && from_notch(float::head(room, cx).is_some(), float::hidden(room, cx), float::in_notch(room)) { hush(room, cx); return crate::notch::ask(room, asks, window, cx); }
    crate::notch::ask(room, vec![], window, cx);
    // First the trip, or the window he has in his mouth, and then the words.
    if (float::flying(room, cx) || float::gulp_ready(room, cx)) && room.parts.call.view.is_none() && asks.is_empty() {
        room.parts.call.retry = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(AFTER_TRIP).await;
            let _ = this.back_in(cx, |room, window, cx| arrange(room, window, cx));
        }));
        return;
    }
    float::hush(room, cx);
    let scene = scene(room, asks, cx);
    match &room.parts.call.view {
        Some(view) => view.update(cx, |card, cx| card.set(scene, cx)),
        None => open(room, scene, window, cx),
    }
}

fn open(room: &mut Room, scene: Scene, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.call.opening.is_some() { return; }
    let bounds = Bounds::new(point(px(0.0), px(0.0)), size(px(place::WIDTH + place::EDGE + 2.0 * place::AIR), px(60.0 + 2.0 * place::AIR)));
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), titlebar: None, focus: false, show: false, kind: WindowKind::PopUp, is_movable: false, is_resizable: false, is_minimizable: false, inactive_frame_interval: None, window_background: WindowBackgroundAppearance::Transparent, ..WindowOptions::default() };
    let (me, main) = (cx.weak_entity(), window.window_handle());
    let made: Rc<RefCell<Option<Entity<Card>>>> = Rc::default();
    let out = made.clone();
    let opening = cx.open_window(options, move |window, cx| {
        let view = cx.new(|cx| Card::new(me, main, scene, window, cx));
        *out.borrow_mut() = Some(view.clone());
        // Clear all round the card: the ground of the borrowed controls is not wanted.
        cx.new(|cx| Root::new(view, window, cx).bg(transparent_black()))
    });
    let shown = room.parts.call.window.clone();
    room.parts.call.opening = Some(cx.spawn_in(window, async move |room, cx| {
        let Ok(handle) = opening.await else { return };
        let _ = room.back_in(cx, |room, window, cx| {
            *shown.borrow_mut() = Some(handle);
            room.parts.call.opening = None;
            room.parts.call.view = made.borrow_mut().take();
            // What changed while it opened.
            arrange(room, window, cx);
        });
    }));
}

fn hush(room: &mut Room, cx: &mut Context<Room>) {
    let s = &mut room.parts.call;
    (s.view, s.retry, s.opening) = (None, None, None);
    if let Some(card) = s.window.borrow_mut().take() { cx.defer(move |cx| { let _ = card.update(cx, |_, window, _| window.remove_window()); }); }
}

/// What the card says now, and where he is.
fn scene(room: &Room, asks: Vec<bruh_core::model::Approval>, cx: &App) -> Scene {
    let line = &room.line;
    let prefs = &room.body.prefs;
    let talk = line.phase.map(|phase| {
        let call = room.body.call.lock().unwrap();
        let credit = prefs.get::<bruh_voice::Credit>("call.credit").map(|c| tf!(", quedan {}", c.summary())).unwrap_or_default();
        let ends = match line.provider.as_str() { "Phonic" => tf!("Terminar la charla · Phonic{credit}", credit = credit), "Gemini" => t!("Terminar la charla · Gemini, nivel gratis").into(), "" => t!("Terminar la charla").into(), chat => tf!("Terminar la charla · contesta {chat}", chat = chat) };
        Talk {
            mine: line.mine, text: line.text.clone(), connecting: phase == bruh_voice::Phase::Connecting, speaking: phase == bruh_voice::Phase::Speaking, notice: line.notice.clone(), looking: room.looking.clone(),
            muted: room.parts.call.muted || call.as_ref().is_some_and(|(_, c)| c.muted()), pointing: room.parts.call.pointing || room.pointing(cx), mono: prefs.on("mono", false), palette: float::palette(room, cx),
            chat: call.as_ref().map(|(chat, _)| chat.clone()).or_else(|| room.chat.clone()), ends,
        }
    });
    Scene { talk, asks, staged: float::staged(room, cx), anchor: anchor(room, cx) }
}
/// Where he is, or the middle of the top of the screen while he is not on the desktop.
fn anchor(room: &Room, cx: &App) -> Anchor {
    if let Some(h) = float::head(room, cx) { return Anchor { head: h.at, radius: h.radius, screen: h.screen, unit: h.unit, tab: h.tab }; }
    let screen = float::screens().first().copied().unwrap_or(float::Screen::new(float::Rect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 }, float::Rect { x: 0.0, y: 25.0, w: 1440.0, h: 875.0 }, 1.0));
    Anchor { head: (screen.usable.mid().0, screen.usable.y), radius: 0.0, screen: screen.usable, unit: screen.unit, tab: None }
}

#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool { puppet::order(room, what, rest, window, cx) }

#[cfg(test)]
mod tests {
    use super::from_notch;
    #[test]
    fn a_permission_comes_out_of_where_he_is() {
        assert!(from_notch(false, false, false) && from_notch(false, false, true));
        assert!(from_notch(true, true, true));
        // On the desktop, in the tab or in the menu bar it hangs from there.
        assert!(!from_notch(true, false, true) && !from_notch(true, true, false));
    }
}
