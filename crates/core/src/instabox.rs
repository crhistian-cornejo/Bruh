//! The computer in the cloud of InstaBox, and how its free plan is shared. That plan has one machine and no more, so it is only for the
//! groups: one has it at a time, for a while, and the others wait in order. Who leads a group may ask for it first for one thing, and
//! everybody else stands still until it ends. With a paid plan there is a machine for each one and none of this is needed: which of
//! the two it is, is asked of the account of each user (`Plan::shares`) and never set by hand.
//!
//! Here are only the rules. Who asks and waits is `desk/instabox.rs`, and who talks to the service is the app.
use crate::Done;
use std::sync::Arc;

/// Seconds a group has it while another one waits. Nobody waiting, it keeps it.
pub const TURN: f64 = 600.0;
/// A group that has done nothing with it for so long gives it to who waits.
const IDLE: f64 = 90.0;
/// Who waits and has not asked again for so long is no longer waiting. More than the longest command of a turn.
const GONE: f64 = 240.0;
/// Minutes a leader may ask for, and those it gets when it does not say.
pub const MOST: u32 = 30;
pub const USUAL: u32 = 10;

/// What the account says of itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan { pub tier: String, pub machines: u64 }
impl Plan {
    /// One machine for everybody. What is not known is taken for the plan that has less.
    pub fn shares(&self) -> bool { self.tier.is_empty() || self.tier == "free" }
}
/// How a command ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ran { pub out: String, pub err: String, pub code: i64, pub late: bool, pub cut: bool }
/// Who talks to InstaBox. All of it waits for the net, except `known`.
pub trait Service: Send + Sync {
    /// Whether there is a key here, without showing any dialog.
    fn known(&self) -> bool;
    /// Tries the key and keeps it only if it is good.
    fn connect(&self, key: &str) -> Done<Plan>;
    fn plan(&self) -> Done<Plan>;
    /// The machine with that name, awake. It is made if it is not there.
    fn ready(&self, name: &str) -> Done<String>;
    fn run(&self, machine: &str, command: &str, input: Option<&str>, seconds: u64) -> Done<Ran>;
}
pub type Line = Arc<dyn Service>;

/// Who has it: a group, since when, and when it last did something.
#[derive(Clone, Debug, PartialEq)]
pub struct Holder { pub band: String, pub since: f64, used: f64 }
#[derive(Clone, Debug, PartialEq)]
pub struct Waiting { pub band: String, pub who: String, pub since: f64, seen: f64 }
/// A leader that goes before everybody.
#[derive(Clone, Debug, PartialEq)]
pub struct First { pub band: String, pub who: String, pub name: String, pub why: String, pub since: f64, pub until: f64 }
/// Why it is not its turn.
#[derive(Clone, Debug, PartialEq)]
pub enum Wait { /** Another group has it, and this many go before. */ Turn(usize), /** A leader asked to go first. */ Paused(First) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turns {
    /// There is a key, and its plan is the one that is shared.
    pub on: bool,
    pub holder: Option<Holder>, pub waiting: Vec<Waiting>, pub first: Option<First>,
    /// The commands that are running, by group.
    running: Vec<String>,
    /// The groups that stood still for the last leader that went first: it does not ask again before they have had their turn.
    owed: Option<(String, Vec<String>)>,
}
impl Turns {
    /// Nobody in yet. With `on` false there are no turns to take.
    pub fn new(on: bool) -> Turns { Turns { on, ..Turns::default() } }
    fn tidy(&mut self, now: f64) {
        self.waiting.retain(|w| now - w.seen < GONE);
        if self.first.as_ref().is_some_and(|f| now >= f.until) { self.close(now); }
        if let Some((_, owed)) = &mut self.owed { owed.retain(|b| self.waiting.iter().any(|w| w.band == *b)); if owed.is_empty() { self.owed = None; } }
        if self.first.is_some() { return; }
        let Some(h) = &self.holder else { return };
        let others = self.waiting.iter().any(|w| w.band != h.band);
        if others && !self.running.contains(&h.band) && (now - h.used >= IDLE || now - h.since >= TURN) { self.holder = None; }
    }
    /// It stops going first. The time the others stood still is not taken from the turn they had.
    fn close(&mut self, now: f64) {
        let Some(f) = self.first.take() else { return };
        let stood = (now.min(f.until) - f.since).max(0.0);
        if let Some(h) = &mut self.holder { h.since += stood; h.used += stood; }
        let owed: Vec<String> = self.waiting.iter().filter(|w| w.band != f.band).map(|w| w.band.clone()).collect();
        self.owed = (!owed.is_empty()).then_some((f.band, owed));
    }
    /// Asks for it to run one thing. Who cannot yet is in the line, and keeps its place while it goes on asking.
    pub fn enter(&mut self, band: &str, who: &str, now: f64) -> Result<(), Wait> {
        self.tidy(now);
        if let Some(f) = &self.first {
            if f.who == who { self.running.push(band.into()); return Ok(()); }
            let f = f.clone();
            self.queue(band, who, now);
            return Err(Wait::Paused(f));
        }
        let mine = self.holder.as_ref().is_some_and(|h| h.band == band);
        let others = self.waiting.iter().any(|w| w.band != band);
        // Its time is over and another waits: it finishes what it runs, and begins nothing else.
        let over = mine && others && self.holder.as_ref().is_some_and(|h| now - h.since >= TURN);
        let next = self.holder.is_none() && self.waiting.first().is_none_or(|w| w.band == band);
        if mine && !over || next {
            if !mine { self.holder = Some(Holder { band: band.into(), since: now, used: now }); }
            if let Some(h) = &mut self.holder { h.used = now; }
            self.waiting.retain(|w| w.who != who);
            self.running.push(band.into());
            if let Some((_, owed)) = &mut self.owed { owed.retain(|b| b != band); }
            return Ok(());
        }
        self.queue(band, who, now);
        let mut before: Vec<&str> = self.holder.iter().map(|h| h.band.as_str()).collect();
        for w in self.waiting.iter().take_while(|w| w.band != band) { if !before.contains(&w.band.as_str()) { before.push(&w.band); } }
        Err(Wait::Turn(before.iter().filter(|b| **b != band).count().max(1)))
    }
    fn queue(&mut self, band: &str, who: &str, now: f64) {
        match self.waiting.iter_mut().find(|w| w.who == who) { Some(w) => w.seen = now, None => self.waiting.push(Waiting { band: band.into(), who: who.into(), since: now, seen: now }) }
    }
    /// What it was running ended.
    pub fn leave(&mut self, band: &str, now: f64) {
        if let Some(at) = self.running.iter().position(|b| b == band) { self.running.remove(at); }
        if let Some(h) = self.holder.as_mut().filter(|h| h.band == band) { h.used = now; }
    }
    /// It no longer wants it: its turn was stopped.
    pub fn forget(&mut self, who: &str) { self.waiting.retain(|w| w.who != who); }
    /// A leader goes before everybody, in its group and out of it.
    pub fn lead(&mut self, first: First) -> Done<()> {
        self.tidy(first.since);
        if let Some(f) = &self.first {
            let left = ((f.until - first.since) / 60.0).ceil() as u64;
            return Err(if f.who == first.who { format!("Ya tienes la prioridad, y te quedan {left} min.") } else { format!("@{} ya la tiene en prioridad («{}») y le quedan {left} min. Espera a que acabe.", f.name, f.why) });
        }
        if self.owed.as_ref().is_some_and(|(band, _)| *band == first.band) { return Err("Tu grupo acaba de tener la prioridad y hay otros que esperaron por ella. Podrás pedirla otra vez cuando hayan tenido su turno.".into()); }
        self.first = Some(first);
        Ok(())
    }
    /// The others go on. Only who asked for it says so, or the user, who is nobody here.
    pub fn resume(&mut self, who: Option<&str>, now: f64) -> bool {
        if !self.first.as_ref().is_some_and(|f| who.is_none_or(|w| w == f.who)) { return false; }
        self.close(now);
        true
    }
    /// The group lets go of it before its time.
    pub fn release(&mut self, band: &str) { if self.holder.as_ref().is_some_and(|h| h.band == band) { self.holder = None; } }
    /// How many others wait for it, by group.
    pub fn line(&self) -> usize { let mut all: Vec<&str> = self.waiting.iter().map(|w| w.band.as_str()).filter(|b| self.holder.as_ref().is_none_or(|h| h.band != *b)).collect(); all.sort_unstable(); all.dedup(); all.len() }
    /// What is told to those of a group, when there is something to share.
    pub(crate) fn told(&self, leads: bool) -> String {
        if !self.on { return String::new(); }
        let first = if leads { " Como llevas el grupo, para un análisis que no puede esperar usa action «priority»: todos los demás agentes, también los de otros grupos, se quedan en pausa hasta que llames a «resume» o se acabe el tiempo. Pídela solo si hace falta y suéltala en cuanto acabes." } else { "" };
        format!("Tenéis una computadora Linux en la nube con la herramienta instabox. Hay una sola para todos los grupos y va por turnos: úsala para lo que no convenga hacer en el equipo del usuario, con comandos cortos, y suéltala con «release» al acabar.{first}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn first(band: &str, who: &str, since: f64, minutes: f64) -> First { First { band: band.into(), who: who.into(), name: who.into(), why: "x".into(), since, until: since + minutes * 60.0 } }
    #[test]
    fn only_the_free_plan_is_shared() {
        let of = |tier: &str| Plan { tier: tier.into(), machines: 1 }.shares();
        assert!(of("free") && of("") && !of("pro") && !of("team"));
    }
    #[test]
    fn one_group_at_a_time_and_in_order() {
        let mut t = Turns::default();
        assert!(t.enter("web", "ana", 0.0).is_ok() && t.enter("web", "leo", 1.0).is_ok(), "los de un grupo la usan a la vez");
        assert_eq!(t.enter("datos", "mia", 2.0), Err(Wait::Turn(1)));
        assert_eq!(t.enter("notas", "eva", 3.0), Err(Wait::Turn(2)));
        t.leave("web", 5.0); t.leave("web", 5.0);
        // It may go on within its time, and who waits keeps its place.
        assert!(t.enter("web", "ana", 30.0).is_ok());
        t.leave("web", 31.0);
        assert!(t.enter("datos", "mia", 100.0).is_err());
        // Not used for a while, it goes to the first in the line and not to who asks first.
        assert_eq!(t.enter("notas", "eva", 130.0), Err(Wait::Turn(1)));
        assert!(t.enter("datos", "mia", 131.0).is_ok());
        assert_eq!(t.line(), 1);
    }
    #[test]
    fn a_turn_ends_only_if_another_waits() {
        let mut t = Turns::default();
        t.enter("web", "ana", 0.0).unwrap();
        t.leave("web", 1.0);
        assert!(t.enter("web", "ana", TURN * 3.0).is_ok(), "nadie espera");
        assert!(t.enter("datos", "mia", TURN * 3.0 + 1.0).is_err());
        // What it was running is not cut, but nothing else begins.
        assert!(t.enter("web", "leo", TURN * 3.0 + 2.0).is_err());
        assert!(t.enter("datos", "mia", TURN * 3.0 + 3.0).is_err());
        t.leave("web", TURN * 3.0 + 4.0);
        assert!(t.enter("datos", "mia", TURN * 3.0 + 5.0).is_ok());
        assert!(t.enter("web", "leo", TURN * 3.0 + 6.0).is_err());
    }
    #[test]
    fn who_stopped_asking_does_not_hold_the_line() {
        let mut t = Turns::default();
        t.enter("web", "ana", 0.0).unwrap();
        t.leave("web", 1.0);
        assert!(t.enter("datos", "mia", 2.0).is_err() && t.enter("notas", "eva", 3.0).is_err());
        t.forget("mia");
        assert!(t.enter("notas", "eva", 95.0).is_ok());
        assert!(t.enter("datos", "mia", 96.0).is_err());
        t.release("notas");
        t.leave("notas", 97.0);
        assert!(t.enter("web", "ana", 96.0 + GONE + 1.0).is_ok(), "mia ya no estaba");
    }
    #[test]
    fn a_leader_stops_everybody_and_gives_it_back() {
        let mut t = Turns::default();
        t.enter("web", "ana", 0.0).unwrap();
        t.leave("web", 10.0);
        t.lead(first("datos", "jefa", 20.0, 10.0)).unwrap();
        assert!(t.enter("datos", "jefa", 21.0).is_ok());
        t.leave("datos", 22.0);
        assert!(matches!(t.enter("web", "ana", 23.0), Err(Wait::Paused(f)) if f.name == "jefa"));
        assert!(matches!(t.enter("datos", "mia", 24.0), Err(Wait::Paused(_))), "también los de su grupo");
        assert!(t.lead(first("web", "otro", 25.0, 5.0)).is_err() && !t.resume(Some("otro"), 26.0));
        assert!(t.resume(Some("jefa"), 140.0) && t.first.is_none());
        // Who had it goes on with the time it had left.
        assert_eq!(t.holder.as_ref().map(|h| (h.band.as_str(), h.since)), Some(("web", 120.0)));
        // Again only after who waited has had it.
        assert!(t.lead(first("datos", "jefa", 141.0, 5.0)).is_err());
        assert!(t.enter("web", "ana", 142.0).is_ok());
        t.leave("web", 143.0);
        assert!(t.lead(first("datos", "jefa", 144.0, 5.0)).is_ok());
        // It ends by itself, and the user may end it too.
        assert!(t.enter("web", "ana", 144.0 + 301.0).is_ok() && t.first.is_none());
        t.leave("web", 446.0);
        t.lead(first("web", "ana", 447.0, 5.0)).unwrap();
        assert!(t.resume(None, 448.0));
    }
    #[test]
    fn nothing_is_told_without_it() { let mut t = Turns::default(); assert!(t.told(true).is_empty()); t.on = true; assert!(t.told(true).contains("priority") && !t.told(false).contains("priority")); }
}
