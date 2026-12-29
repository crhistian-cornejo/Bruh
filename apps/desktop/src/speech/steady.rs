//! While something works, what is over it only goes up. A list that folds or a picture that shrinks would pull the conversation down,
//! so the room they leave stays under it and what comes next takes it. Once it is over, that room is given back slowly.
//! What comes next begins as they fold: the two at once would be taller than either, and that much would stay empty until the end.
use super::State;
use crate::{feel::{curve, mix}, room::Room};
use gpui::{prelude::*, *};
use std::{cell::Cell, collections::HashMap, rc::Rc, time::{Duration, Instant}};

/// What waits before giving the room back, and what it takes.
const WAIT: f32 = 0.42;
const BACK: f32 = 0.9;
/// What is opened or folded by hand pushes what comes after for this long: it is what was asked for.
pub(crate) const HAND: Duration = Duration::from_millis(640);

#[derive(Default)]
pub struct Steady { turn: String, /** The most it has been tall. */ peak: f32, tall: Rc<Cell<f32>>, /** What was still to fold when it was measured. */ folds: f32, hand: Option<(Instant, f32)>, over: Option<(Instant, f32)> }
impl Steady {
    /// The least it is to be tall now, and whether it is just that tall: while something folds, what comes under it goes up with it.
    fn least(&mut self, now: Instant, folds: f32) -> (f32, bool) {
        // Its height is the one of the frame before, and so is what was left to fold in it.
        let (tall, left) = (self.tall.get(), std::mem::replace(&mut self.folds, folds));
        if self.hand.is_some_and(|(until, _)| now >= until) { self.hand = None; }
        self.peak = match self.hand { Some((_, free)) => tall + free, None => self.peak.max(tall - left) };
        (self.peak, self.hand.is_none() && left.max(folds) > 0.5)
    }
    /// How much of what was free is still to be given back.
    fn left(&mut self, now: Instant) -> f32 {
        let (peak, tall) = (self.peak, self.tall.get());
        let (since, free) = *self.over.get_or_insert((now, (peak - tall).max(0.0)));
        mix(free, 0.0, curve(0.4, 0.0, 0.2, 1.0)(((now - since).as_secs_f32() - WAIT) / BACK))
    }
}
/// Something of a conversation was opened or folded by hand.
fn by_hand(all: &mut HashMap<String, Steady>) { for s in all.values_mut() { s.hand = Some((Instant::now() + HAND, (s.peak - s.tall.get()).max(0.0))); } }
impl State { pub(crate) fn by_hand(&mut self) { by_hand(&mut self.steady) } }

impl Room {
    /// What a turn at work shows. `place` is its conversation, and after its name `turn` can have what makes it another one.
    pub(crate) fn steady(&mut self, place: &str, turn: &str, what: AnyElement, cx: &App) -> Div {
        if cx.reduce_motion() { return div().w_full().child(what); }
        let owner = turn.split(' ').next();
        let folds = self.parts.speech.belts.values().filter(|b| Some(b.by.as_str()) == owner).map(|b| b.folds()).sum();
        let kept = self.parts.speech.steady.entry(place.to_owned()).or_default();
        // Another turn, or the same one after part of it became a message.
        if kept.turn != turn { *kept = Steady { turn: turn.to_owned(), ..Steady::default() }; }
        let ((least, just), tall) = (kept.least(Instant::now(), folds), kept.tall.clone());
        div().w_full().map(|d| if just { d.h(px(least)) } else { d.min_h(px(least)) }).flex().flex_col().child(measured(what, tall))
    }
    /// What it became once it was over: `None` when there was nothing to give back.
    pub(crate) fn given_back(&mut self, place: &str, what: AnyElement, window: &mut Window, cx: &App) -> AnyElement {
        let Some(kept) = self.parts.speech.steady.get_mut(place) else { return what };
        let left = kept.left(Instant::now());
        if left <= 0.1 || cx.reduce_motion() { self.parts.speech.steady.remove(place); return what; }
        window.request_animation_frame();
        div().w_full().flex().flex_col().child(what).child(div().flex_none().h(px(left))).into_any_element()
    }
}
fn measured(what: AnyElement, tall: Rc<Cell<f32>>) -> Div { div().w_full().flex_none().on_children_prepainted(move |all, _, _| if let Some(b) = all.first() { tall.set(f32::from(b.size.height)) }).child(what) }

#[cfg(test)]
mod tests {
    use super::{BACK, HAND, Steady, WAIT, by_hand};
    use std::{collections::HashMap, time::{Duration, Instant}};
    #[test]
    fn what_folds_leaves_its_room_and_what_comes_takes_it() {
        let (mut s, now) = (Steady::default(), Instant::now());
        let mut at = |tall: f32| { s.tall.set(tall); s.least(now, 0.0).0 };
        assert_eq!([at(100.0), at(360.0), at(120.0), at(200.0), at(400.0)], [100.0, 360.0, 360.0, 360.0, 400.0]);
    }
    /// A list of 96 folds as a sentence of 62 comes: it takes the room of the list, and none is added for both.
    #[test]
    fn what_comes_as_something_folds_adds_nothing() {
        let (mut s, now) = (Steady::default(), Instant::now());
        let mut at = |tall: f32, folds: f32| { s.tall.set(tall); s.least(now, folds) };
        assert_eq!(at(400.0, 0.0), (400.0, false));
        assert_eq!([at(400.0, 96.0), at(462.0, 50.0), at(416.0, 8.0), at(374.0, 0.0), at(366.0, 0.0)], [(400.0, true), (400.0, true), (400.0, true), (400.0, true), (400.0, false)]);
        // What does not fit in it does make it taller.
        assert_eq!([at(366.0, 40.0), at(466.0, 0.0), at(426.0, 0.0)], [(400.0, true), (426.0, true), (426.0, false)]);
    }
    #[test]
    fn what_is_folded_by_hand_goes() {
        let now = Instant::now();
        let mut all = HashMap::from([("a".to_owned(), Steady::default())]);
        for tall in [300.0, 250.0] { let s = all.get_mut("a").unwrap(); s.tall.set(tall); s.least(now, 0.0); }
        by_hand(&mut all);
        let s = all.get_mut("a").unwrap();
        // It keeps the 50 that were free, whatever is opened or folded.
        s.tall.set(900.0); assert_eq!(s.least(now, 0.0), (950.0, false));
        s.tall.set(250.0); assert_eq!(s.least(now, 0.0).0, 300.0);
        assert_eq!(s.least(now + HAND * 2, 0.0).0, 300.0);
    }
    #[test]
    fn the_room_is_given_back_once_it_is_over() {
        let (mut s, now) = (Steady { peak: 500.0, ..Steady::default() }, Instant::now());
        s.tall.set(300.0);
        assert_eq!((s.left(now), s.left(now + Duration::from_secs_f32(WAIT))), (200.0, 200.0));
        let half = s.left(now + Duration::from_secs_f32(WAIT + BACK / 2.0));
        assert!(half > 0.0 && half < 200.0 && s.left(now + Duration::from_secs_f32(WAIT + BACK)) == 0.0);
    }
}
