//! Up to the middle of the top, under the notch, for a live conversation, and back to his place when it ends. `stage(_:)` of
//! AppDelegate+Live.swift, and `jump()`, the trip from the chat into him.
use super::{hub::*, native, place::*};
use gpui::*;

/// The times of the two ways.
const UP: f32 = 0.62;
const DOWN: f32 = 0.55;

impl Hub {
    /// Keeps the place to come back to. `false` while he is put away or already on his way up.
    pub fn ready_up(&mut self) -> bool {
        if !self.c.on || self.c.hidden || self.before.is_some() { return false; }
        self.before = Some(self.c.spot);
        true
    }
    pub fn go_up(&mut self, cx: &mut Context<Self>) {
        if self.before.is_none() || self.c.hidden { return; }
        self.unsit(cx);
        self.screen = native::notched().unwrap_or(self.screen);
        self.c.spot = Placement { perch: Perch::Top, along: 0.5, ..self.c.spot };
        self.staged = true;
        self.glide_over(UP, cx);
    }
    pub fn go_down(&mut self, cx: &mut Context<Self>) {
        self.staged = false;
        let edge = self.held.take();
        if !self.restore() { return; }
        // The big window was opened meanwhile: he goes down to its edge, and sits there when he arrives.
        if let Some(seat) = edge {
            if self.still { return self.sit(Some(seat), cx); }
            (self.glide, self.glide_time) = (Some((self.at, seat.frame, std::time::Instant::now())), DOWN);
            self.errand = Some((seat, true));
            return self.tick_soon(cx);
        }
        self.glide_over(DOWN, cx);
    }
    /// He was holding on to the big window, which he has just swallowed, and does not go up: to his own place.
    pub fn go_home(&mut self, cx: &mut Context<Self>) { self.glide_over(DOWN, cx); }
    /// His place is his again, with no way of its own.
    pub fn restore(&mut self) -> bool {
        let Some(own) = self.before.take() else { return false };
        self.c.spot = Placement { size: self.c.spot.size, ..own };
        true
    }
    fn glide_over(&mut self, seconds: f32, cx: &mut Context<Self>) {
        self.place_person(true);
        if self.glide.is_some() { self.glide_time = seconds * super::slow(); }
        self.tick_soon(cx);
        cx.notify();
    }
    /// The conversation leaves the chat and goes into him, as the characters that take him to his hiding place.
    pub fn jump(&mut self, chat: Rect, cx: &mut Context<Self>) {
        if !self.c.on || self.c.hidden || self.still || self.flight.is_some() || self.person.is_none() { return; }
        let goal = (chat.mid().0, chat.bottom() - (90.0 * self.screen.unit).min(chat.h / 3.0));
        self.run_trip(false, self.at, goal, None, cx);
        self.stand(1.0, cx);
        self.tick_soon(cx);
    }
}
