//! What was left half way goes on, and what one had in hand goes to another: a model, or an agent of the user. Whoever takes it is
//! told the task as it was asked and what had been done (`relay`), and begins only when the one before is gone: two of them would
//! change the same files.
use super::*;
use crate::{crew::Task, hand::noticed, relay};
use std::time::Instant;

/// Who takes it.
#[derive(Clone, Debug, PartialEq)]
pub enum To { /** The same conversation or agent, with another model. */ Model(Engine), Agent(String) }
/// Why something is half way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Half { /** Bruh ended with it at work. */ Cut, /** Its client could not go on. */ Halted, /** The user stopped it. */ Stopped }

/// How long a turn that was told to stop may take to be over: its program leaves, and what it changed is looked at.
const LEAVES: Duration = Duration::from_secs(40);

impl State {
    /// Whether that conversation, or agent with `ASKS`, has something half way and nobody at it.
    pub fn half_way(&self, who: &str) -> Option<Half> {
        let agent = who.strip_prefix(ASKS);
        let (busy, last) = match agent {
            Some(a) => (self.crew.live.contains_key(a), self.crew.items(a)?.last()?),
            None => (self.live.contains_key(who), self.chat(who)?.items.last()?),
        };
        if busy { return None; }
        if last.cut { return Some(Half::Cut); }
        if last.halted { return Some(Half::Halted); }
        // Of an agent, its task is known only while Bruh stays open.
        (last.stopped && agent.is_none_or(|a| self.crew.halted.contains_key(a))).then_some(Half::Stopped)
    }
    /// Whether what it has in hand, or left half way, can leave it: for another model, or for an agent.
    pub fn may_give(&self, who: &str, to_agent: bool) -> bool {
        if self.passing.contains_key(who) { return false; }
        let half = self.half_way(who).is_some();
        if let Some(a) = who.strip_prefix(ASKS) {
            let run = self.crew.live.get(a);
            // An automation has its next time, and nobody is there for what another would ask.
            let routine = run.map(|r| &r.task).or_else(|| self.cuts.get(who).and_then(|c| c.task())).is_some_and(|t| t.routine.is_some());
            return !routine && (half || run.is_some());
        }
        // What was asked of a connector stays with it, and an agent may not have it.
        let tied = to_agent && self.chat(who).and_then(|c| c.items.iter().rev().find(|i| i.mine)).is_some_and(|i| i.source.is_some());
        !tied && (half || self.live.get(who).is_some_and(|l| !l.compacting))
    }
    /// Whether it can go to that one, who has to be there and be another.
    pub fn may_pass(&self, who: &str, to: &To) -> bool {
        let agent = who.strip_prefix(ASKS);
        self.may_give(who, matches!(to, To::Agent(_))) && match to {
            To::Agent(b) => agent.map(crate::crew::owner) != Some(b) && self.crew.member(b).is_some(),
            To::Model(engine) => {
                let now = match agent { Some(a) => self.crew.member(a).map(|m| (m.profile.client, &m.profile.model)), None => self.chat(who).map(|c| (c.engine.client, &c.engine.model)) };
                !engine.automatic() && now.is_some_and(|now| now != (engine.client, &engine.model))
            }
        }
    }
    fn items_of(&mut self, who: &str) -> Option<&mut Vec<Item>> {
        match who.strip_prefix(ASKS) { Some(a) => self.crew.member_mut(a).map(|m| m.log_mut(a)), None => self.chat_mut(who).map(|c| &mut c.items) }
    }
    /// What it left half way is owed from now on: whoever comes next is told all of it.
    fn owe(&mut self, who: &str) {
        if let Some(i) = self.items_of(who).and_then(|all| all.last_mut()).filter(|i| i.stopped) { i.halted = true; }
    }
    /// Its goal stopped with it, or waited for a client with no quota: it goes on too.
    fn wake_goal(&mut self, who: &str) {
        if who.starts_with(ASKS) { return; }
        let Some(c) = self.chat_mut(who) else { return };
        c.wake = None;
        if let Some(g) = c.goal.as_mut().filter(|g| g.state == goal::State::Waiting || g.state == goal::State::Paused && crate::said_as(&g.note, mark!("Lo detuviste."))) { (g.state, g.until) = (goal::State::Active, None); g.note.clear(); }
    }
}

impl Desk {
    /// Goes on with what that conversation, or agent with `ASKS`, left half way, whatever the reason. False when there is nothing.
    pub fn keep_on(self: &Arc<Self>, who: &str) -> bool {
        if !self.change(|s| { let there = !s.passing.contains_key(who) && s.half_way(who).is_some(); if there { s.owe(who); s.wake_goal(who); } there }) { return false; }
        self.take_up(who);
        true
    }
    /// Gives what it has in hand, or left half way, to another. The one at it is stopped first. False when it cannot be done, and
    /// then nothing was touched.
    pub fn pass_on(self: &Arc<Self>, who: &str, to: To) -> bool {
        if let To::Model(engine) = &to && self.spent(engine.client) { return false; }
        let ready = self.change(|s| {
            if !s.may_pass(who, &to) { return false; }
            let name = match &to { To::Model(engine) => engine.name(), To::Agent(b) => s.crew.member(b).map(|m| format!("@{}", m.profile.name)).unwrap_or_default() };
            s.passing.insert(who.into(), name);
            true
        });
        if !ready { return false; }
        let (desk, who) = (self.clone(), who.to_owned());
        std::thread::spawn(move || {
            let free = match who.strip_prefix(ASKS) { Some(agent) => desk.leave_agent(agent), None => desk.leave_chat(&who) };
            desk.change(|s| s.passing.remove(&who));
            if !free || desk.leaving() { return; }
            match to { To::Model(engine) => desk.pass_to_model(&who, engine), To::Agent(b) => desk.pass_to_agent(&who, &b) }
        });
        true
    }
    /// Stops the turn of a conversation and waits until it is over, with what waits behind it kept there. False when there is
    /// nothing to give: it answered meanwhile, or it does not leave.
    fn leave_chat(self: &Arc<Self>, chat: &str) -> bool {
        let Some((hand, turn, unread, queue)) = self.change(|s| {
            let l = s.live.get(chat)?;
            let (hand, turn) = (l.hand.clone(), l.turn.clone());
            // What Bruh himself told it is told again if it is still true.
            let unread: Vec<Extra> = s.adding.remove(chat).unwrap_or_default().into_iter().filter(|e| noticed(&e.id).is_none()).collect();
            Some((hand, turn, unread, s.queue.remove(chat).unwrap_or_default()))
        }) else { return self.read(|s| s.half_way(chat).is_some()) };
        self.stop(chat);
        let from = Instant::now();
        while from.elapsed() < LEAVES && self.read(|s| s.live.get(chat).is_some_and(|l| l.turn == turn)) { std::thread::sleep(Duration::from_millis(20)); }
        let left = self.change(|s| {
            if s.half_way(chat) != Some(Half::Stopped) { return Some(unread.into_iter().chain(queue).collect::<Vec<_>>()); }
            // It was for this same task, and nobody read it: it is owed with the rest.
            if let Some(items) = s.items_of(chat) { let at = items.len() - 1; items.splice(at..at, unread.into_iter().map(steered)); }
            if !queue.is_empty() { s.queue.insert(chat.into(), queue); }
            None
        });
        let Some(mut back) = left else { return hand.gone() };
        // It ended by itself: what waited for that goes now, as if nobody had said anything.
        if !back.is_empty() {
            let first = back.remove(0);
            self.change(|s| if !back.is_empty() { s.queue.entry(chat.into()).or_default().splice(0..0, back); });
            self.start_turn(chat, first, false, false);
        }
        false
    }
    /// The same with an agent. What waits behind it is still its own.
    fn leave_agent(self: &Arc<Self>, agent: &str) -> bool {
        let who = format!("{ASKS}{agent}");
        let unread = self.change(|s| s.crew.live.contains_key(agent).then(|| s.adding.remove(&who).unwrap_or_default()));
        let Some(unread) = unread else { return self.read(|s| s.half_way(&who).is_some()) };
        let hand = self.halt_agent(agent, false);
        self.change(|s| if let Some(items) = s.items_of(&who) { let at = items.len().saturating_sub(1); items.splice(at..at, unread.into_iter().map(steered)); });
        hand.is_some_and(|h| h.gone())
    }
    fn pass_to_model(self: &Arc<Self>, who: &str, engine: Engine) {
        self.change(|s| {
            s.owe(who);
            s.wake_goal(who);
            match who.strip_prefix(ASKS) {
                // Not as its card does it, which would begin at once what is about to begin here (`put_agent`).
                Some(a) => if let Some(m) = s.crew.member_mut(a) { (m.profile.client, m.profile.model, m.profile.effort) = (engine.client, engine.model, engine.effort); },
                None => if let Some(c) = s.chat_mut(who) { c.engine = engine; },
            }
        });
        self.take_up(who);
    }
    fn pass_to_agent(self: &Arc<Self>, who: &str, to: &str) {
        let from = who.strip_prefix(ASKS);
        let own = self.home.join("trabajo").join(from.map_or(who, crate::crew::owner));
        let task = self.change(|s| {
            s.owe(who);
            let (had, wrote) = match from { Some(a) => s.crew.halted.remove(a).map_or((None, String::new()), |h| (Some(h.0), h.1)), None => Default::default() };
            let had = s.cuts.remove(who).and_then(|c| c.task().cloned()).or(had);
            let (name, project) = match from {
                Some(a) => { let p = &s.crew.member(a)?.profile; (format!("@{}", p.name), had.as_ref().and_then(|t| t.folder.clone()).or(p.folder.clone())) }
                None => { let c = s.chat(who)?; (c.engine.name(), c.copy.as_ref().map(|k| k.path.clone()).or(c.project.clone())) }
            };
            let items = s.items_of(who)?;
            let left = relay::left(items);
            let text = left.as_ref().map(|l| l.words()).filter(|w| !w.trim().is_empty()).or(had.as_ref().map(|t| t.text.clone())).unwrap_or_else(|| t!("Mira lo que adjunto.").into());
            let files = left.as_ref().map(|l| l.files().collect()).unwrap_or_default();
            let done = left.as_ref().map(|l| l.did()).unwrap_or_default();
            let from_here = left.map_or(items.len(), |l| l.from);
            // It is no longer its own: neither a word to it nor another model bring it back.
            for i in &mut items[from_here..] { (i.halted, i.cut, i.stopped) = (false, false, false); }
            let mut hint = format!("{name} empezó esta tarea y no la terminó: el usuario te la pasa a ti, entera.");
            if !done.is_empty() { hint += &format!("\n\n{done}"); }
            if !wrote.trim().is_empty() { hint += &format!("\n\nLo último que había escrito:\n{}", crate::process::tail(wrote.trim(), 1_500)); }
            // What was made without a project is in a folder of whoever began it, which another would not find.
            let folder = project.or_else(|| std::fs::read_dir(&own).is_ok_and(|mut d| d.next().is_some()).then(|| own.to_string_lossy().into_owned()));
            // The rest of what waited in the conversation is of the user again: nobody goes on there.
            if from.is_none() { let behind = s.queue.remove(who).unwrap_or_default(); s.give_back(who, behind); }
            Some(Task { text, files, folder, hint, talk: match from { Some(_) => had.and_then(|t| t.talk), None => Some(who.into()) }, ..Task::default() })
        });
        if let Some(task) = task { self.agent_send(to, task); }
        if let Some(a) = from { self.next_task(a); }
    }

    /// Takes out one that waits its turn behind a conversation, or an agent with `ASKS`. What the user wrote is his again.
    pub fn drop_waiting(self: &Arc<Self>, who: &str, id: &str) {
        let Some(agent) = who.strip_prefix(ASKS) else {
            if let Some(one) = self.unqueue(who, id) { self.change(|s| s.back.entry(who.into()).or_default().push(one)); }
            return;
        };
        let Some(task) = self.unwait(agent, id) else { return };
        if let Some(routine) = &task.routine { return self.close_routine(routine, "Detenida.", false); }
        if task.talk.is_none() { self.change(|s| s.back.entry(who.into()).or_default().push(Extra::new(&task.text, task.files))); }
    }
    /// One that waits behind an agent goes to another, who may be free. False when it already began.
    pub fn pass_waiting(self: &Arc<Self>, agent: &str, id: &str, to: &str) -> bool {
        if crate::crew::owner(agent) == to || !self.read(|s| s.crew.member(to).is_some() && s.crew.waiting.get(agent).is_some_and(|q| q.iter().any(|t| t.id == id && t.routine.is_none()))) { return false; }
        let Some(task) = self.unwait(agent, id) else { return false };
        self.agent_send(to, task);
        true
    }
    fn unwait(&self, agent: &str, id: &str) -> Option<Task> {
        self.change(|s| {
            let queue = s.crew.waiting.get_mut(agent)?;
            let at = queue.iter().position(|t| t.id == id)?;
            let task = queue.remove(at);
            if queue.is_empty() { s.crew.waiting.remove(agent); }
            task
        })
    }
}
