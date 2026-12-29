//! There is only one of him. When the music opens in the big window he lets go of its edge and goes in to his place in the page, and
//! when it is left he comes back out: his window moves over the page and, once there, the page draws him itself.
use super::*;

const SECONDS: f32 = 0.5;
/// How far in he is, from the edge to the page, and whether his window is already away.
#[derive(Default)]
pub struct Dive { into: bool, pub(super) at: f32, landed: bool, round: u64, place: Option<Bounds<Pixels>>, seen: bool }

/// He is on the desktop with a window of his own, so the page is not to have another one.
fn out(room: &Room, cx: &App) -> bool { float::home(room, cx).is_some() && !float::hidden(room, cx) && !float::staged(room, cx) }
/// He stands beside the small chat: its page goes without him.
pub fn beside(room: &Room, cx: &App) -> bool { room.parts.stage.shape == Shape::Card && out(room, cx) }
/// The page draws him: he arrived, or there is no other.
pub fn arrived(room: &Room, cx: &App) -> bool { room.parts.stage.dive.at >= 1.0 || !out(room, cx) }
/// The page has a place for him in this drawing.
pub fn seen(room: &mut Room) { room.parts.stage.dive.seen = true }
/// The page is drawn again: whether it has a place for him is told anew.
pub fn unseen(room: &mut Room) { room.parts.stage.dive.seen = false }
/// Where it is. True when it was not known yet, so that it is looked at again.
pub fn place(room: &mut Room, at: Bounds<Pixels>) -> bool { room.parts.stage.dive.place.replace(at).is_none() }

/// Where he is on the way: he lets go first, then falls a little ahead of going across.
pub(super) fn way(dive: &Dive, window: Rect, unit: f32, seat: Rect, edge: f32) -> (Rect, f32) {
    let (Some(b), t) = (dive.place.filter(|_| dive.at > 0.0), dive.at) else { return (seat, edge) };
    let to = Rect { x: window.x + f32::from(b.origin.x) * unit, y: window.y + f32::from(b.origin.y) * unit, w: f32::from(b.size.width) * unit, h: f32::from(b.size.height) * unit };
    let (across, down) = (t.powf(1.35), 1.0 - (1.0 - t).powf(1.5));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    (Rect { x: mix(seat.x, to.x, across), y: mix(seat.y, to.y, down), w: mix(seat.w, to.w, t), h: mix(seat.h, to.h, t) }, mix(edge, 84.0, (t * 3.0).min(1.0)))
}
/// How the float is told: nothing on the edge, all of it once the page has him.
pub(super) fn depth(dive: &Dive) -> f32 { if dive.landed { 1.0 } else { dive.at * 0.99 } }

/// After each drawing of the window: whether he has to go in or out. `here` is whether the page is on screen, drawn now or given
/// back as it was; what it said of his place holds until it is drawn again.
pub fn settle(room: &mut Room, here: bool, window: &mut Window, cx: &mut Context<Room>) {
    if !here || room.parts.stage.page != Page::Music { room.parts.stage.dive.seen = false; }
    let seen = room.parts.stage.dive.seen;
    let s = &room.parts.stage;
    let ours = s.shape == Shape::Room && !s.moving && out(room, cx);
    let s = &mut room.parts.stage;
    let page = s.page == Page::Music;
    let d = &mut s.dive;
    if !ours { if d.into || d.at > 0.0 { d.round += 1; (d.into, d.at, d.landed) = (false, 0.0, false); } return; }
    let into = page && seen && d.place.is_some();
    if into == d.into { return; }
    (d.into, d.landed) = (into, false);
    d.round += 1;
    // Gone up with the page, there is nothing to come out of.
    let far = !into && d.place.is_none_or(|p| p.bottom() < px(30.0));
    let (round, from, to, still) = (d.round, d.at, if into { 1.0 } else { 0.0 }, cx.reduce_motion() || far);
    cx.spawn_in(window, async move |this, cx| {
        let step = |t: f32, cx: &mut AsyncWindowContext| this.update(cx, |room, cx| {
            if room.parts.stage.dive.round != round { return false; }
            let before = arrived(room, cx);
            room.parts.stage.dive.at = from + (to - from) * t;
            sit(room, cx);
            if before != arrived(room, cx) { cx.notify(); }
            true
        }).unwrap_or(false);
        let done = if still { step(1.0, cx) } else { run(cx, SECONDS * (to - from).abs().max(0.4), step).await };
        if !done || !into { return; }
        // His window goes once the page has drawn him, so he is never missing.
        cx.background_executor().timer(Duration::from_millis(60)).await;
        let _ = this.update(cx, |room, cx| if room.parts.stage.dive.round == round { room.parts.stage.dive.landed = true; sit(room, cx); });
    }).detach();
}

#[cfg(test)]
mod tests {
    use super::{Dive, Rect, depth, way};
    use gpui::{Bounds, point, px, size};
    #[test]
    fn he_lets_go_goes_in_and_ends_in_his_place() {
        let (window, seat) = (Rect { x: 100.0, y: 50.0, w: 1000.0, h: 700.0 }, Rect { x: 900.0, y: 10.0, w: 118.0, h: 124.0 });
        let mut d = Dive { place: Some(Bounds::new(point(px(20.0), px(60.0)), size(px(160.0), px(168.0)))), ..Dive::default() };
        assert_eq!(way(&d, window, 1.0, seat, 22.0), (seat, 22.0));
        d.at = 0.5;
        let (half, edge) = way(&d, window, 1.0, seat, 22.0);
        assert!(edge == 84.0 && half.x > 120.0 && half.x < 900.0 && depth(&d) < 1.0 && depth(&d) > 0.0);
        (d.at, d.landed) = (1.0, true);
        assert_eq!(way(&d, window, 2.0, seat, 22.0).0, Rect { x: 140.0, y: 170.0, w: 320.0, h: 336.0 });
        assert_eq!(depth(&d), 1.0);
    }
}
