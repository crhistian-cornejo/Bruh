//! The computer awake for the automations that run on it.
use std::{sync::Mutex, time::{Duration, Instant}};

use crate::{Done, prefs::Prefs};

pub trait Power: Send + Sync {
    /// Whether the cable is connected.
    fn plugged(&self) -> bool;
    /// Holds the computer awake, or lets it sleep. The screen may turn off.
    fn hold(&self, on: bool);
    /// Says when the cable goes in or out, from any thread.
    fn follow(&self, changed: Box<dyn Fn() + Send + Sync>);
}

struct State { wanted: bool, held: bool, following: bool, looked: Option<Instant> }
/// The cable says itself when it goes in or out; it is asked again now and then in case it did not.
const AGAIN: Duration = Duration::from_secs(30);
/// Only with the power connected, so it never empties the battery. It follows the cable in and out.
#[derive(Clone)]
pub struct Awake(std::sync::Arc<(Box<dyn Power>, Mutex<State>, Prefs)>);

impl Awake {
    pub fn new(prefs: Prefs, power: Box<dyn Power>) -> Self { Self(std::sync::Arc::new((power, Mutex::new(State { wanted: false, held: false, following: false, looked: None }), prefs))) }
    pub fn system(prefs: Prefs) -> Self { Self::new(prefs, Box::new(crate::os::awake::Real::default())) }
    /// What the user chose for the automations.
    pub fn on(&self) -> bool { self.0.2.on("automation.awake", false) }
    pub fn turn(&self, on: bool) { self.0.2.set("automation.awake", on) }

    pub fn hold(&self, on: bool) {
        let follow = {
            let mut state = self.0.1.lock().unwrap();
            // Told many times a second while something is at work: asking the system about the cable is not for each of them.
            if state.wanted == on && state.looked.is_some_and(|at| at.elapsed() < AGAIN) { return; }
            state.wanted = on;
            let new = on && !state.following;
            state.following |= on;
            new
        };
        if follow {
            let me = std::sync::Arc::downgrade(&self.0);
            self.0.0.follow(Box::new(move || if let Some(me) = me.upgrade() { Self(me).apply() }));
        }
        self.apply();
    }
    pub fn held(&self) -> bool { self.0.1.lock().unwrap().held }
    fn apply(&self) {
        let mut state = self.0.1.lock().unwrap();
        state.looked = Some(Instant::now());
        let hold = state.wanted && self.0.0.plugged();
        if hold != state.held { self.0.0.hold(hold); state.held = hold }
    }
}

/// Whether the computer goes on with its lid closed. It is a setting of the whole system.
pub fn lid() -> bool { crate::os::awake::lid() }
/// The system asks for its permission in its own window. What counts is what it says afterwards.
pub fn set_lid(on: bool) -> Done<bool> { crate::os::awake::set_lid(on)?; Ok(lid()) }

#[cfg(test)]
mod tests {
    use std::sync::{Arc, atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}};

    use super::*;
    type Told = Mutex<Option<Box<dyn Fn() + Send + Sync>>>;
    #[derive(Default)]
    struct Plug { cable: AtomicBool, holds: AtomicUsize, on: AtomicBool, told: Told }
    impl Power for Arc<Plug> {
        fn plugged(&self) -> bool { self.cable.load(SeqCst) }
        fn hold(&self, on: bool) { self.holds.fetch_add(1, SeqCst); self.on.store(on, SeqCst) }
        fn follow(&self, changed: Box<dyn Fn() + Send + Sync>) { assert!(self.told.lock().unwrap().replace(changed).is_none()) }
    }
    #[test]
    fn only_with_the_cable() {
        let plug = Arc::new(Plug::default());
        let awake = Awake::new(Prefs::memory(), Box::new(plug.clone()));
        awake.hold(true);
        assert!(!awake.held());
        plug.cable.store(true, SeqCst);
        plug.told.lock().unwrap().as_ref().unwrap()();
        awake.hold(true);
        assert!(awake.held() && plug.on.load(SeqCst) && plug.holds.load(SeqCst) == 1);
        plug.cable.store(false, SeqCst);
        plug.told.lock().unwrap().as_ref().unwrap()();
        assert!(!awake.held() && !plug.on.load(SeqCst));
    }
}
