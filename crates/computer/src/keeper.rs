//! The computers there are, who has each one, and when they sleep. One for the conversations of Bruh and another for each agent, so what
//! one of them has open is not of the others.
use crate::{Done, machine::{self, Machine}};
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::{Arc, Mutex, MutexGuard}, time::{Duration, Instant}};

/// The one of the conversations.
pub const SHARED: &str = "bruh";
/// Each takes two gigabytes of memory.
const MOST: usize = 3;
/// With nobody using it. It starts again in a few seconds, with all it had.
const REST: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase { #[default] Off, Starting, On, Stopping }
/// What the window draws of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen { pub phase: Phase, /** The user has the mouse. */ pub held: bool, /** Whose agent uses it. */ pub chat: Option<String>, /** The agent waits for the user. */ pub needed: Option<String>, pub wrong: Option<String> }
struct State { seen: Seen, used: Instant }
pub struct One { pub machine: Machine, state: Mutex<State>, /** One order at a time. */ acting: Mutex<()>, /** Turning on and off never cross. */ power: Mutex<()> }
impl One {
    fn state(&self) -> MutexGuard<'_, State> { self.state.lock().unwrap() }
    pub fn seen(&self) -> Seen { self.state().seen.clone() }
    pub fn held(&self) -> bool { self.state().seen.held }
    pub fn acting(&self) -> MutexGuard<'_, ()> { self.acting.lock().unwrap() }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Making { #[default] No, /** The last thing it said. */ Now(String), Bad(String) }

pub struct Keeper { home: PathBuf, all: Mutex<BTreeMap<String, Arc<One>>>, making: Mutex<Making>, ring: Box<dyn Fn() + Send + Sync> }
impl Keeper {
    /// `ring` is called when there is something new to draw.
    pub fn new(home: &Path, ring: impl Fn() + Send + Sync + 'static) -> Keeper { Keeper { home: home.join("computadoras"), all: Mutex::default(), making: Mutex::default(), ring: Box::new(ring) } }
    pub fn one(&self, name: &str) -> Arc<One> {
        self.all.lock().unwrap().entry(name.into()).or_insert_with(|| Arc::new(One { machine: Machine::new(&self.home, name), state: Mutex::new(State { seen: Seen::default(), used: Instant::now() }), acting: Mutex::default(), power: Mutex::default() })).clone()
    }
    pub fn all(&self) -> Vec<(String, Arc<One>)> { self.all.lock().unwrap().iter().map(|(n, o)| (n.clone(), o.clone())).collect() }
    pub fn any(&self) -> bool { self.all().iter().any(|(_, o)| o.seen().phase != Phase::Off) }
    fn change(&self, one: &One, work: impl FnOnce(&mut Seen)) { { let mut s = one.state(); s.used = Instant::now(); work(&mut s.seen); } (self.ring)(); }
    /// Somebody is using it.
    pub fn touch(&self, name: &str) { self.one(name).state().used = Instant::now(); }

    pub fn prepared(&self) -> bool { machine::prepared(&self.home) }
    pub fn making(&self) -> Making { self.making.lock().unwrap().clone() }
    /// Makes the image, once. It takes minutes.
    pub fn prepare(&self) {
        { let mut now = self.making.lock().unwrap(); if matches!(*now, Making::Now(_)) { return; } *now = Making::Now(String::new()); }
        (self.ring)();
        let done = std::fs::create_dir_all(&self.home).map_err(|e| e.to_string()).and_then(|()| machine::prepare(&self.home, |line| { *self.making.lock().unwrap() = Making::Now(line.into()); }));
        *self.making.lock().unwrap() = match done { Ok(()) => Making::No, Err(why) => Making::Bad(why) };
        (self.ring)();
    }

    /// On, waiting for it. Those that nobody uses make room.
    pub fn wake(&self, name: &str) -> Done<()> {
        let one = self.one(name);
        let _power = one.power.lock().unwrap();
        if one.seen().phase == Phase::On { return Ok(()); }
        let on: Vec<(String, Arc<One>)> = self.all().into_iter().filter(|(n, o)| n != name && o.seen().phase != Phase::Off).collect();
        if on.len() >= MOST {
            let idle = on.iter().filter(|(_, o)| { let s = o.seen(); s.phase == Phase::On && !s.held && s.chat.is_none() }).min_by_key(|(_, o)| o.state().used);
            match idle { Some((name, _)) => self.sleep(name), None => return Err(t!("Ya hay tres computadoras en uso. Espera a que termine una.").into()) }
        }
        self.change(&one, |s| { s.phase = Phase::Starting; s.wrong = None; });
        let done = one.machine.up();
        self.change(&one, |s| { s.phase = if done.is_ok() { Phase::On } else { Phase::Off }; s.wrong = done.as_ref().err().cloned(); });
        done
    }
    pub fn sleep(&self, name: &str) {
        let one = self.one(name);
        let _power = one.power.lock().unwrap();
        if one.seen().phase == Phase::Off { return; }
        self.change(&one, |s| s.phase = Phase::Stopping);
        let _ = one.machine.down();
        self.change(&one, |s| *s = Seen::default());
    }
    /// Its sessions and its files are gone for good.
    pub fn erase(&self, name: &str) -> Done<()> { self.sleep(name); let one = self.one(name); let _power = one.power.lock().unwrap(); one.machine.erase() }
    /// Its screen was cut: it may have been turned off from elsewhere.
    pub fn check(&self, name: &str) {
        let one = self.one(name);
        let _power = one.power.lock().unwrap();
        if one.seen().phase == Phase::On && !one.machine.running() { self.change(&one, |s| *s = Seen::default()); }
    }

    /// The mouse for the user, or back to the agent.
    pub fn hold(&self, name: &str, user: bool) { self.change(&self.one(name), |s| { s.held = user; if !user { s.needed = None; } }); }
    pub fn need(&self, name: &str, why: Option<&str>) { self.change(&self.one(name), |s| s.needed = why.map(str::to_owned)); }
    /// For the agent of that conversation, while nobody else at work has it.
    pub fn lend(&self, name: &str, chat: &str, lives: impl Fn(&str) -> bool) -> Done<Arc<One>> {
        let one = self.one(name);
        let new = {
            let mut s = one.state();
            if s.seen.chat.as_deref().is_some_and(|c| c != chat && lives(c)) { return Err("Otra conversación está usando la computadora. Espera a que termine o sigue sin ella.".into()); }
            s.used = Instant::now();
            s.seen.chat.replace(chat.into()).as_deref() != Some(chat)
        };
        if new { (self.ring)(); }
        Ok(one)
    }
    /// From time to time: the ones whose task ended are free, and those that nobody uses sleep. `watched` is the one in sight.
    pub fn tidy(&self, watched: Option<&str>, lives: impl Fn(&str) -> bool) { for name in self.idle(Instant::now(), watched, lives) { self.sleep(&name); } }
    fn idle(&self, now: Instant, watched: Option<&str>, lives: impl Fn(&str) -> bool) -> Vec<String> {
        let mut freed = false;
        let idle = self.all().into_iter().filter(|(name, one)| {
            let mut s = one.state();
            if s.seen.chat.as_deref().is_some_and(|c| !lives(c)) { (s.seen.chat, s.seen.needed) = (None, None); s.used = now; freed = true; }
            s.seen.phase == Phase::On && s.seen.chat.is_none() && watched != Some(name) && now.saturating_duration_since(s.used) >= REST
        }).map(|(name, _)| name).collect();
        if freed { (self.ring)(); }
        idle
    }
    /// Bruh closes.
    pub fn leave(&self) { machine::leave(&self.home); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn keeper() -> Keeper { Keeper::new(Path::new("/no/hay"), || ()) }
    #[test]
    fn one_at_a_time() {
        let k = keeper();
        assert!(k.lend("bruh", "a", |_| true).is_ok() && k.lend("bruh", "a", |_| true).is_ok());
        assert!(k.lend("bruh", "b", |_| true).is_err());
        // The task of the other one ended.
        assert!(k.lend("bruh", "b", |c| c != "a").is_ok());
        // Each agent has its own.
        assert!(k.lend("ana", "a", |_| true).is_ok());
    }
    #[test]
    fn it_sleeps_when_nobody_uses_it() {
        let k = keeper();
        let one = k.lend("bruh", "a", |_| true).unwrap();
        one.state().seen.phase = Phase::On;
        let later = |n: u64| Instant::now() + REST * n as u32 + Duration::from_secs(1);
        assert!(k.idle(later(1), None, |_| true).is_empty());
        // The rest begins when the task ends.
        assert!(k.idle(later(1), None, |_| false).is_empty());
        assert!(k.idle(later(2), Some("bruh"), |_| false).is_empty());
        assert_eq!(k.idle(later(2), None, |_| false), ["bruh"]);
    }
    #[test]
    fn giving_it_back_ends_the_wait() {
        let k = keeper();
        k.need("bruh", Some("Inicia sesión"));
        k.hold("bruh", true);
        assert!(k.one("bruh").held());
        k.hold("bruh", false);
        assert_eq!(k.one("bruh").seen(), Seen::default());
    }
}
