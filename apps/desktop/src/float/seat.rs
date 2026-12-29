//! Sat on the edge of the big window of the chat: whoever opens it says where and how much of him the edge hides, and he
//! stops placing himself until he is let go. Room.swift `seat` and AppDelegate+Room.swift `hold`, `sit`, `carry`, `letGo`.
use super::{Seat, balloon::Speech, hub::*, native, place::*};
use gpui::*;
use std::time::Instant;

/// How low the edge is in his drawing for his eyes to show. With no room over the chat he ducks and it comes higher.
const EYES: f32 = 8.0;

impl Hub {
    /// Called on every frame of the trip and as the window moves: it opens nothing and keeps nothing new.
    pub fn sit(&mut self, at: Option<Seat>, cx: &mut Context<Self>) {
        // Whoever has the edge says where he goes now: what he was out for is over.
        self.errand = None;
        if !self.c.on { (self.seat, self.held) = (None, None); return; }
        // Put away, the window only says where he is to come back to.
        if self.c.hidden { self.held = at; return; }
        // In a live conversation he stays up, whatever opens under him: the edge waits until it ends.
        if self.staged { self.held = at; return; }
        let Some(seat) = at else { self.unsit(cx); self.place_person(false); return };
        if self.seat.is_none() { self.glide = None; self.hide_mark(cx); }
        (self.seat, self.at) = (Some(seat), seat.frame);
        self.screen = self.screen_of(seat.frame.mid());
        self.put_person();
        if let Some(p) = &self.person {
            p.view.read(cx).face.read(cx).pose(|pose| { pose.hold = Some(seat.hold); pose.perch = Some(Perch::Bottom.figure()); });
        }
    }
    /// Back to floating over everything, wherever he is.
    pub fn unsit(&mut self, cx: &mut Context<Self>) {
        if self.seat.take().is_none() { return; }
        let perch = self.c.spot.perch.figure();
        if let Some(p) = &self.person {
            self.ops.push(Op::Rise(p.native));
            p.view.read(cx).face.read(cx).pose(|pose| { pose.hold = None; pose.perch = Some(perch); });
        }
    }
    /// Nobody would see who speaks: the edge hides his eyes, or another window is over it.
    fn unseen(&self) -> bool {
        let Some(s) = self.seat else { return false };
        if s.hold.edge - s.hold.duck < EYES { return true; }
        if self.forced_sight { return false; }
        // A little under the edge, where the chat is: over it there is always something of others.
        let edge = self.at.y + self.at.h * (84.0 + s.hold.edge) / 168.0;
        !native::on_top(s.over, (self.at.mid().0, edge + 12.0 * self.screen.unit))
    }
    /// Says it where he can be seen: from an edge where he is not seen he goes to his own place, and back when he has said it.
    /// `false` when he has nowhere to say it from, or is in a conversation.
    pub fn say_in_sight(&mut self, speech: Speech, cx: &mut Context<Self>) -> bool {
        if !self.c.on || self.body.calling() { return false; }
        let seat = self.seat.filter(|_| !self.c.hidden && self.drag.is_none() && self.unseen());
        let Some(seat) = seat else { self.speak(speech, cx); return true };
        let from = self.at;
        self.unsit(cx);
        self.screen = self.screen_of(native::pointer());
        // The balloon goes where he is going to be, and he goes there while it opens.
        self.at = self.c.spot.frame(self.screen);
        self.speak(speech, cx);
        self.at = from;
        self.place_person(true);
        self.errand = Some((seat, false));
        self.tick_soon(cx);
        true
    }
    /// Once it is said, back to the edge of the chat.
    pub fn tick_errand(&mut self, cx: &mut Context<Self>) {
        let Some((seat, back)) = self.errand else { return };
        if self.bubble.is_some() || self.glide.is_some() || self.drag.is_some() || self.staged || self.c.hidden { return; }
        if back || self.still { return self.sit(Some(seat), cx); }
        (self.glide, self.glide_time) = (Some((self.at, seat.frame, Instant::now())), LANDING);
        self.errand = Some((seat, true));
    }
    /// His window where `at` says, keeping the order he has.
    pub fn put_person(&mut self) {
        let Some(p) = &self.person else { return };
        self.ops.push(match self.seat { Some(s) if s.inside >= 1.0 => Op::Out(p.native), Some(s) => Op::Sit(p.native, below(self.at, self.screen.usable.y, s.hold.edge, self.screen.unit), s.over), None => Op::Place(p.native, self.at) });
    }
    /// Where the head is in a window of any size on the edge of the chat.
    pub fn seated_head(&self, morph: f32) -> ((f32, f32), f32) {
        let scale = self.at.w / BASE.0;
        ((self.at.x + self.at.w / 2.0, self.at.bottom() - scale * Perch::Bottom.head_height(morph) + self.seat.map_or(0.0, |s| s.hold.duck * self.at.h / 168.0)), 66.0 * scale)
    }
    /// What the edge hides of him takes no hand: it is over the chat.
    pub fn under_edge(&self, p: (f32, f32)) -> bool { self.seat.is_some_and(|s| p.1 > self.at.y + self.at.h * (84.0 + s.hold.edge) / 168.0) }
}

/// The part of his window that is under the bar of the system, off: over the edge of the chat his drawing has air at its top, and a
/// window that touches that bar, even an empty one, makes the Mac draw its edge. What is left is drawn from its foot (`cut`). It goes
/// in steps, for another size is another surface to draw on: with one at every point the hand moved, he went in jerks.
fn below(at: Rect, top: f32, edge: f32, unit: f32) -> Rect {
    let step = crate::stage::geometry::SLACK * unit;
    let over = if cfg!(target_os = "macos") { (((top - at.y) / step).ceil() * step).clamp(0.0, (at.h * (84.0 + edge) / 168.0).floor()) } else { 0.0 };
    Rect { y: at.y + over, h: at.h - over, ..at }
}
/// How much of a drawing `tall` is over the top of a window of this height. Less than two points is only the rounding.
pub fn cut(tall: f32, window: f32) -> f32 { if tall - window > 2.0 { tall.floor() - window } else { 0.0 } }

#[cfg(test)]
mod tests {
    use super::{Rect, below, cut};
    #[test]
    #[cfg(target_os = "macos")]
    fn his_window_never_touches_the_bar_of_the_system() {
        let at = Rect { x: 900.0, y: 22.0, w: 119.0, h: 124.0 };
        let r = below(at, 33.0, 22.0, 1.0);
        assert_eq!((r.y, r.bottom(), r.x, r.w), (34.0, at.bottom(), at.x, at.w));
        assert_eq!(below(Rect { y: 60.0, ..at }, 33.0, 22.0, 1.0).y, 60.0);
        // Going up with the chat, it changes size a few times and never at every point.
        let sizes: std::collections::BTreeSet<i32> = (0..=80).map(|n| below(Rect { y: 33.0 - n as f32, ..at }, 33.0, 22.0, 1.0).h as i32).collect();
        assert!(sizes.len() <= 8, "{sizes:?}");
        // What is cut of the window is not drawn, and the rest stays where it was.
        assert_eq!((cut(124.95, 124.0), cut(124.95, r.h)), (0.0, 12.0));
    }
}
