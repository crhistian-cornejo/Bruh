//! Each automation starts at its hour, and what it found is handed over (`Routines.swift`). The agent only looks and writes; Bruh is
//! the one who sends, and only to the address the user saved.
use super::{Routine, Way, cloud};
use crate::{Done, crew::Task, desk::Desk, model::*, store};
use serde_json::{Value, json};
use std::{collections::{HashMap, HashSet}, sync::{Arc, mpsc}, time::Duration};

/// How a message leaves for the phone. The app gives it.
pub type Deliver = Arc<dyn Fn(&str, Way) -> Done<()> + Send + Sync>;

/// What only lasts while Bruh is open.
#[derive(Default)]
pub struct Autos {
    /// Those the account of Claude is being told about.
    syncing: HashSet<String>,
    /// Those that failed once and are tried again, with their time.
    again: HashMap<String, f64>,
    /// What set off the last run of each one that starts by something that happens: a second try is about the same.
    about: HashMap<String, Value>,
    /// Those on their second try.
    second: HashSet<String>,
    /// Incremented whenever a routine is created, edited, toggled, or deleted so stale async polls never apply or launch.
    revisions: HashMap<String, u64>,
    deliver: Option<Deliver>,
}
impl Autos {
    #[cfg(test)]
    pub(crate) fn reason(&self, key: &str) -> Option<Value> { self.about.get(key).cloned() }
    pub(crate) fn revision(&self, key: &str) -> u64 { self.revisions.get(key).copied().unwrap_or(0) }
    pub(crate) fn bump(&mut self, key: &str) -> u64 {
        let rev = self.revisions.entry(key.to_owned()).or_insert(0);
        *rev += 1;
        *rev
    }
}

impl crate::desk::State {
    /// Routine IDs currently syncing with Claude cloud.
    pub fn syncing_routines(&self) -> &HashSet<String> { &self.autos.syncing }
    /// Routine IDs currently running (in crew live/waiting or active automation chats).
    pub fn running_routines(&self) -> HashSet<String> {
        let mut out: HashSet<String> = self.crew.live.values().filter_map(|r| r.task.routine.clone()).collect();
        out.extend(self.crew.waiting.values().flatten().filter_map(|t| t.routine.clone()));
        for c in &self.chats {
            if let Some(r) = &c.automation && self.live.contains_key(&c.id) { out.insert(r.clone()); }
        }
        out
    }
}

impl Desk {
    pub fn delivers(&self, send: impl Fn(&str, Way) -> Done<()> + Send + Sync + 'static) { let send: Deliver = Arc::new(send); self.change(|s| s.autos.deliver = Some(send)); }
    pub fn found_routine(&self, key: &str) -> Option<Routine> { self.read(|s| s.routines.iter().find(|r| r.id == key).cloned()) }
    pub fn syncing(&self, key: &str) -> bool { self.read(|s| s.autos.syncing.contains(key)) }
    pub fn running(&self, key: &str) -> bool {
        let same = |t: &Task| t.routine.as_deref() == Some(key);
        self.read(|s| s.crew.live.values().any(|r| same(&r.task)) || s.crew.waiting.values().any(|q| q.iter().any(same)) || s.chats.iter().any(|c| c.automation.as_deref() == Some(key) && s.live.contains_key(&c.id)))
    }
    /// An agent is at work on one.
    pub fn at_work(&self) -> bool { self.read(|s| s.crew.live.values().any(|r| r.task.routine.is_some())) }
    /// The computer is kept awake for these: the ones that are on and are its own to start.
    pub fn waits_for_an_hour(&self) -> bool { self.read(|s| s.routines.iter().any(|r| r.on && !r.cloud)) }
    pub fn run_routine(self: &Arc<Self>, key: &str) { if let Some(one) = self.found_routine(key) { self.launch(&one, None, now(), false); } }
    /// Those that failed five minutes ago.
    pub(crate) fn try_again(self: &Arc<Self>, time: f64) {
        if !self.read(|s| s.autos.again.values().any(|at| *at <= time)) { return; }
        let due: Vec<String> = self.change(|s| { let due: Vec<String> = s.autos.again.iter().filter(|a| *a.1 <= time).map(|a| a.0.clone()).collect(); for key in &due { s.autos.again.remove(key); } due });
        for one in due.iter().filter_map(|key| self.found_routine(key)) {
            let about = self.read(|s| s.autos.about.get(&one.id).cloned());
            self.launch(&one, about.as_ref(), time, true);
        }
    }
    pub(crate) fn start_agent(self: &Arc<Self>, one: &Routine, words: String, event: Option<&Value>, time: f64, second: bool) {
        // Written down before it starts: a computer that shuts down in the middle does not run it twice.
        self.note_routine(&one.id, |r| { r.last = time; r.problem.clear(); });
        // Its hour came while it was still at work: that run serves for both.
        if self.running(&one.id) { return; }
        if self.read(|s| s.crew.member(&one.agent).is_none()) { return self.close_routine(&one.id, t!("Su agente ya no existe. Elige otro."), true); }
        self.change(|s| {
            if second { s.autos.second.insert(one.id.clone()); } else { s.autos.second.remove(&one.id); }
            match event { Some(event) => { s.autos.about.insert(one.id.clone(), event.clone()); } None => { s.autos.about.remove(&one.id); } }
        });
        let hint = one.hint();
        self.agent_send(&one.agent, Task { text: words, folder: Some(one.project.clone()).filter(|p| !p.is_empty()), routine: Some(one.id.clone()), title: one.title(), hint, ..Task::default() });
    }
    /// Stops the one at work, and not what its agent does for the user.
    pub fn halt_routine(self: &Arc<Self>, key: &str) { if let Some(one) = self.found_routine(key) { self.cancel_agent(&crate::crew::spot(&one.agent, key)); } }
    pub(crate) fn close_routine(&self, key: &str, words: &str, failed: bool) { self.note_routine(key, |r| { r.outcome = words.into(); r.failed = failed; }); }
    fn alert(&self, line: &str) { self.say(cloud::CARD, line); }

    /// The agent ended.
    pub(crate) fn routine_report(self: &Arc<Self>, key: &str, item: &Item, stopped: bool) {
        let Some(one) = self.found_routine(key) else { return };
        if stopped { return self.close_routine(key, t!("Detenida."), false); }
        if item.failed {
            let why: String = item.text.chars().take(200).collect();
            if one.on && !self.read(|s| s.autos.second.contains(key)) {
                self.change(|s| { s.autos.again.insert(key.into(), now() + 300.0); });
                return self.close_routine(key, &tf!("No terminó, lo intento otra vez en 5 minutos: {why}", why = why), true);
            }
            self.close_routine(key, &tf!("No terminó: {why}", why = why), true);
            return self.alert(&tf!("«{}» no terminó. {why}", one.title(), why = why));
        }
        if one.quiet && item.ran.as_ref().is_some_and(|r| r.quiet > 0) { return self.close_routine(key, t!("Sin novedades."), false); }
        if one.way == Way::Notice {
            self.close_routine(key, t!("Listo, está en el chat del agente."), false);
            let line = first_line(&item.text);
            return self.alert(&format!("«{}»: {}", one.title(), if line.is_empty() { t!("Ya tengo tu respuesta.") } else { &line }));
        }
        let (desk, send, text) = (self.clone(), self.read(|s| s.autos.deliver.clone()), item.text.clone());
        std::thread::spawn(move || match send.map_or_else(|| Err(t!("Bruh no puede enviarlo aquí.").to_owned()), |send| send(&text, one.way)) {
            Ok(()) => desk.close_routine(&one.id, &tf!("Enviado por {}.", one.way.title()), false),
            Err(why) => {
                desk.close_routine(&one.id, &tf!("No se envió: {why}", why = why), true);
                desk.alert(&tf!("«{}» terminó, pero no se envió. {why}", one.title(), why = why));
            }
        });
    }

    // What the user changes.

    /// False while the cloud has not answered to the change before.
    pub fn put_routine(self: &Arc<Self>, mut item: Routine) -> bool {
        if item.id.is_empty() { item.id = id(); }
        if self.syncing(&item.id) { return false; }
        self.change(|s| { s.autos.again.remove(&item.id); });
        item.name = item.name.trim().into();
        item.prompt = item.prompt.trim().into();
        // A new hour starts from now, so it does not run for one that has already passed.
        item.since = now();
        (item.primed, item.looked) = (false, 0.0);
        item.problem.clear();
        item.access = super::ACCESS;
        let old = self.found_routine(&item.id);
        item.cloud_id = old.as_ref().map(|o| o.cloud_id.clone()).unwrap_or_default();
        let (key, cloud) = (item.id.clone(), item.cloud);
        self.routine(item);
        let gone = old.clone().filter(|o| o.cloud && !o.cloud_id.is_empty()).map(|o| o.cloud_id);
        // When the cloud does not change, neither does this: it goes back to how it was, or off when it is new.
        let undo = { let key = key.clone(); move |desk: &Arc<Desk>| {
            let Some(after) = desk.found_routine(&key) else { return };
            let new = old.is_none();
            let mut before = old.unwrap_or_else(|| after.clone());
            if new { before.on = false; }
            (before.outcome, before.failed) = (after.outcome, true);
            desk.routine(before);
        } };
        if cloud { self.send_cloud(&key, undo); } else if let Some(gone) = gone { self.sync(&key, None, move |desk| desk.pause_cloud(&gone, false).map(|_| None), undo, |_| {}); }
        true
    }
    pub fn turn_routine(self: &Arc<Self>, key: &str, on: bool) {
        let Some(one) = self.found_routine(key) else { return };
        if one.on == on || self.syncing(key) { return; }
        self.change(|s| { s.autos.again.remove(key); });
        // In the cloud it is what the cloud says, so it changes when it answers.
        if one.cloud && !one.cloud_id.is_empty() {
            let (remote, same) = (one.cloud_id, key.to_owned());
            return self.sync(key, None, move |desk| desk.pause_cloud(&remote, on).map(|_| None), |_| {}, move |desk| desk.note_routine(&same, |r| r.on = on));
        }
        self.note_routine(key, |r| { r.on = on; r.since = now(); r.primed = false; r.looked = 0.0; r.problem.clear(); });
        if on && one.cloud { let same = key.to_owned(); self.send_cloud(key, move |desk| desk.note_routine(&same, |r| r.on = false)); }
    }
    pub fn drop_routine(self: &Arc<Self>, key: &str) {
        let Some(one) = self.found_routine(key) else { return };
        self.change(|s| { s.autos.again.remove(key); });
        // One that is still alive in the cloud does not leave the list until it stops there.
        if !(one.cloud && one.on && !one.cloud_id.is_empty()) { return self.forget_routine(key); }
        let same = key.to_owned();
        self.sync(key, None, move |desk| desk.pause_cloud(&one.cloud_id, false).map(|_| None), |_| {}, move |desk| desk.forget_routine(&same));
    }
    /// Without their agent they stop, here and in the cloud.
    pub(crate) fn leave_routines(self: &Arc<Self>, agent: &str) {
        for key in self.read(|s| s.routines.iter().filter(|r| r.agent == agent).map(|r| r.id.clone()).collect::<Vec<_>>()) { self.turn_routine(&key, false); }
    }

    // The cloud.

    pub fn spots(&self) -> cloud::Spots { store::load(&self.home.join("nube.json")).unwrap_or_default() }
    fn keep_spots(&self, spots: &cloud::Spots) { let _ = store::keep(&self.home.join("nube.json"), spots); self.change(|_| {}); }
    pub fn choose_spot(&self, id: &str) { let mut spots = self.spots(); spots.chosen = id.into(); self.keep_spots(&spots); }
    fn claude(&self) -> Done<std::path::PathBuf> { self.program(Client::Claude).ok_or_else(|| t!("La nube usa tu cuenta de Claude, y Claude Code no está instalado.").into()) }
    /// Asks Claude Code for the environments of the account. It takes a while.
    pub fn find_spots(&self) -> Done<()> {
        let all = cloud::look(&self.claude()?)?;
        let chosen = self.spots().chosen;
        self.keep_spots(&cloud::Spots { all, chosen });
        Ok(())
    }
    /// The user's yes, with a limit of its own.
    fn ask_cloud(self: &Arc<Self>, item: Approval) -> Answer {
        let (desk, key) = (Arc::downgrade(self), item.id.clone());
        let (over, limit) = mpsc::channel::<()>();
        std::thread::spawn(move || if limit.recv_timeout(Duration::from_secs(600)) == Err(mpsc::RecvTimeoutError::Timeout) { if let Some(desk) = desk.upgrade() { desk.withdraw(&key) } });
        let answer = self.ask(item);
        drop(over);
        answer
    }
    fn cloud_call(self: &Arc<Self>, wanted: serde_json::Value) -> Done<serde_json::Value> { cloud::talk(&self.claude()?, &cloud::CALL, &wanted, &|item| self.ask_cloud(item)) }
    /// Creates the task, or changes the one there is. Gives back its identifier.
    fn publish(self: &Arc<Self>, item: &Routine, who: &cloud::Who) -> Done<String> {
        if self.spots().all.is_empty() { self.find_spots()?; }
        let body = cloud::body(item, who, &self.spots().spot(), &cloud::zone());
        if !item.cloud_id.is_empty() {
            match self.cloud_call(json!({"action": "update", "trigger_id": item.cloud_id, "body": body})) {
                Ok(reply) => return Ok(cloud::identifier(&reply).unwrap_or_else(|| item.cloud_id.clone())),
                Err(why) if why == bruh_lang::tr(cloud::GONE) => {}
                Err(why) => return Err(why),
            }
        }
        let made = self.cloud_call(json!({"action": "create", "body": body}))?;
        cloud::identifier(&made).ok_or_else(|| t!("No dijo qué tarea creó. Míralo en claude.ai/code/routines.").into())
    }
    fn pause_cloud(self: &Arc<Self>, id: &str, on: bool) -> Done<()> {
        match self.cloud_call(json!({"action": "update", "trigger_id": id, "body": {"enabled": on}})) { Err(why) if why == bruh_lang::tr(cloud::GONE) && !on => Ok(()), other => other.map(|_| ()) }
    }
    fn send_cloud(self: &Arc<Self>, key: &str, back: impl FnOnce(&Arc<Desk>) + Send + 'static) {
        let Some(item) = self.found_routine(key) else { return };
        let who = self.read(|s| s.crew.member(&item.agent).map(|m| cloud::Who { name: m.profile.name.clone(), role: m.profile.role.clone(), soul: m.profile.soul.clone(), model: m.profile.model.clone() }));
        let Some(who) = who else { self.close_routine(key, t!("Su agente ya no existe. Elige otro."), true); return back(self) };
        self.sync(key, Some(t!("Programada en la nube.")), move |desk| desk.publish(&item, &who).map(Some), back, |_| {});
    }
    fn sync(self: &Arc<Self>, key: &str, done: Option<&'static str>, work: impl FnOnce(&Arc<Desk>) -> Done<Option<String>> + Send + 'static, back: impl FnOnce(&Arc<Desk>) + Send + 'static, then: impl FnOnce(&Arc<Desk>) + Send + 'static) {
        if !self.change(|s| s.autos.syncing.insert(key.into())) { return; }
        let (desk, key) = (self.clone(), key.to_owned());
        std::thread::spawn(move || {
            let said = work(&desk);
            match said {
                Ok(made) => {
                    desk.note_routine(&key, |r| { if let Some(made) = made { r.cloud_id = made; } if let Some(done) = done { r.outcome = done.into(); } r.failed = false; });
                    then(&desk);
                }
                Err(why) => {
                    desk.close_routine(&key, &tf!("No cambió en la nube: {why}", why = why), true);
                    back(&desk);
                }
            }
            desk.change(|s| s.autos.syncing.remove(&key));
        });
    }
}

/// The first sentence of an answer, without the marks of the text.
fn first_line(text: &str) -> String {
    let plain = text.lines().find(|l| !l.trim().is_empty() && !l.starts_with("```") && !l.starts_with('|')).unwrap_or("");
    let link = regex::Regex::new(r"\[([^\]]*)\]\([^)]*\)").unwrap();
    let clean = link.replace_all(plain, "$1").replace("**", "").replace("__", "").replace('`', "");
    let clean = clean.trim_matches(|c| "#>*-• \t".contains(c));
    if clean.chars().count() <= 110 { return clean.into(); }
    let cut: String = clean.chars().take(110).collect();
    format!("{}…", cut.rsplit_once(' ').map_or(cut.as_str(), |(before, _)| before))
}
