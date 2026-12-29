//! The movements of the page, by a clock a script can hold to photograph them half way. All of them end: at rest nothing asks
//! for frames.
use crate::feel::{self, ease_in, ease_in_out, mix};
use bruh_core::inbox::Tab;
use gpui::SpringState;
use std::time::Instant;

/// The time of the page: the real one, or the one a script holds still.
#[derive(Clone, Copy, Default)]
pub struct Clock(Option<Instant>);
impl Clock {
    pub fn now(&self) -> Instant { self.0.unwrap_or_else(Instant::now) }
    pub fn held(&self) -> bool { self.0.is_some() }
    #[cfg(feature = "puppet")]
    pub fn hold(&mut self, at: Option<Instant>) { self.0 = at; }
}
/// Fast to leave and gentle to land: the curve of what comes in.
fn land(t: f32) -> f32 { feel::curve(0.2, 0.0, 0.0, 1.0)(t) }

#[derive(Clone, Copy)]
enum How { Land, Both, Spring(f32) }
/// A number on its way from one value to another.
#[derive(Clone, Copy)]
pub struct Motion { from: f32, to: f32, start: Instant, long: f32, how: How }
impl Motion {
    pub fn new(now: Instant, from: f32, to: f32, ms: f32) -> Motion { Motion { from, to, start: now, long: ms, how: How::Land } }
    /// With a little life at the end; `ms` is what the spring says of itself.
    pub fn spring(now: Instant, from: f32, to: f32, ms: f32) -> Motion { Motion { how: How::Spring(0.12), ..Motion::new(now, from, to, ms) } }
    /// Soft at both ends, for what is already on the screen.
    pub fn smooth(self) -> Motion { Motion { how: How::Both, ..self } }
    /// At rest where it says, for a photo that must not catch it moving.
    #[cfg(feature = "puppet")]
    pub fn still(value: f32) -> Motion { Motion::new(Instant::now(), value, value, 0.0) }
    pub fn goal(&self) -> f32 { self.to }
    /// Milliseconds since it began.
    pub fn elapsed(&self, clock: &Clock) -> f32 { clock.now().saturating_duration_since(self.start).as_secs_f32() * 1000.0 }
    pub fn value(&self, clock: &Clock) -> f32 {
        if self.long <= 0.0 { return self.to; }
        let ms = self.elapsed(clock);
        match self.how {
            How::Land => mix(self.from, self.to, land((ms / self.long).min(1.0))),
            How::Both => mix(self.from, self.to, ease_in_out((ms / self.long).min(1.0))),
            How::Spring(bounce) => {
                if ms >= self.long * 1.6 { return self.to; }
                feel::spring(self.long / 1000.0, bounce).step(SpringState { position: self.from, velocity: 0.0 }, self.to, ms / 1000.0).position
            }
        }
    }
    pub fn moving(&self, clock: &Clock) -> bool {
        if self.long <= 0.0 { return false; }
        let ends = if matches!(self.how, How::Spring(_)) { self.long * 1.6 } else { self.long };
        self.elapsed(clock) < ends
    }
}

/// How far a row drifts towards what is closed as it goes, how long it takes to fade, when its gap starts to close and how long
/// that takes.
const DRIFT: f32 = -8.0;
const FADE: f32 = 180.0;
const WAIT: f32 = 90.0;
const CLOSE: f32 = 250.0;
const BACK: f32 = 260.0;
/// One after another, close behind: the whole line of them never takes long.
fn stagger(n: usize, count: usize) -> f32 { n as f32 * (260.0 / count.max(1) as f32).min(45.0) }

/// A row on its way out of the tab it was in, or back into it.
#[derive(Clone, Copy)]
pub struct Move { pub from: Tab, start: Instant, delay: f32, back: bool, at: (f32, f32, f32) }
impl Move {
    /// The nth of `count` leaves: it fades as it drifts and its gap closes behind it.
    pub fn leave(now: Instant, n: usize, count: usize, from: Tab) -> Move { Move { from, start: now, delay: stagger(n, count), back: false, at: (0.0, 1.0, 1.0) } }
    /// Back from wherever it was, even half way out: what is undone does not jump.
    pub fn back(old: Option<&Move>, clock: &Clock, n: usize, count: usize) -> Move {
        let at = old.map_or((DRIFT, 0.0, 0.0), |m| m.frame(clock));
        Move { from: old.map_or(Tab::Needs, |m| m.from), start: clock.now(), delay: stagger(n, count), back: true, at }
    }
    fn elapsed(&self, clock: &Clock) -> f32 { clock.now().saturating_duration_since(self.start).as_secs_f32() * 1000.0 }
    /// How far to the side, how much is seen and how much of its height it keeps.
    pub fn frame(&self, clock: &Clock) -> (f32, f32, f32) {
        let ms = self.elapsed(clock);
        if self.back {
            let (x, alpha, height) = self.at;
            let grow = land((ms / BACK).min(1.0));
            let come = land(((ms - self.delay - 60.0) / BACK).clamp(0.0, 1.0));
            return (mix(x, 0.0, come), mix(alpha, 1.0, come), mix(height, 1.0, grow));
        }
        let gone = ease_in(((ms - self.delay) / FADE).clamp(0.0, 1.0));
        (DRIFT * gone, 1.0 - gone, 1.0 - ease_in_out(((ms - self.delay - WAIT) / CLOSE).clamp(0.0, 1.0)))
    }
    /// Still counted: the counts go down as each one goes.
    pub fn still_there(&self, clock: &Clock) -> bool { self.back || self.elapsed(clock) < self.delay + FADE * 0.6 }
    pub fn leaving(&self) -> bool { !self.back }
    pub fn done(&self, clock: &Clock) -> bool { self.elapsed(clock) >= self.delay + if self.back { 60.0 + BACK } else { WAIT + CLOSE } }
}

#[cfg(test)]
mod tests {
    use super::{Clock, Motion, Move};
    use bruh_core::inbox::Tab;
    use std::time::{Duration, Instant};

    #[test]
    fn what_leaves_goes_one_after_another_and_comes_back_from_where_it_was() {
        let now = Instant::now();
        let at = |ms: u64| { let mut c = Clock::default(); c.0 = Some(now + Duration::from_millis(ms)); c };
        let (first, last) = (Move::leave(now, 0, 8, Tab::Needs), Move::leave(now, 7, 8, Tab::Needs));
        assert!(first.frame(&at(120)).0 < 0.0 && last.frame(&at(120)).0 == 0.0);
        // Each one has faded before its gap has closed.
        assert!(first.frame(&at(180)).1 == 0.0 && first.frame(&at(180)).2 > 0.3);
        assert!(first.done(&at(340)) && !last.done(&at(340)) && last.done(&at(700)));
        let half = first.frame(&at(100));
        let back = Move::back(Some(&first), &at(100), 0, 8);
        assert_eq!(back.frame(&at(100)), half);
        assert_eq!(back.frame(&at(600)), (0.0, 1.0, 1.0));
        let spring = Motion::spring(now, 0.0, 1.0, 320.0);
        assert!(spring.moving(&at(200)) && !spring.moving(&at(600)) && spring.value(&at(600)) == 1.0 && spring.value(&at(0)) == 0.0);
    }
}
