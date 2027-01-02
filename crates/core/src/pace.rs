//! The pace of its own that a conversation, an agent or a group has: when it wakes by itself, what it has pending from one turn to
//! the next and when it makes a round of it. Here it is only kept and decided; `desk::pace` starts the turns.
//!
//! Nothing here spends a token by itself: with nothing pending there is no round.
use crate::{Done, crew::{ASKS, owner, talk_of}, model::id, text};
use chrono::{Local, NaiveDateTime, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// An alarm is for later: what can be done now is done now.
const SOONEST: f64 = 5.0 * 60.0;
const LATEST: f64 = 60.0 * 86_400.0;
/// The alarms that wait at once in one place.
const ALARMS: usize = 3;
/// How many times in a row one may start by itself with no word of the user.
pub const ALONE: u32 = 12;
/// What is pending at once in a list, and the finished ones that are remembered.
const OPEN: usize = 100;
const OVER: usize = 40;
/// A commission that comes back does it every half an hour at most.
const OFTEN: u32 = 30;
/// A round for a commission whose hour came does not cut in on a talk.
const PAUSE: f64 = 5.0 * 60.0;
/// What the minutes of a round may be, for who chooses them. 0 is never.
pub const BEATS: [u32; 6] = [0, 30, 60, 120, 360, 1_440];

/// An alarm that one set for itself, with what it told itself. `who` is the conversation, or the place of an agent with `ASKS`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wake { pub id: String, pub who: String, pub at: f64, pub note: String }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage { Claimed, Waiting, Done, Dropped, #[default] #[serde(other)] Open }
impl Stage { pub fn over(self) -> bool { matches!(self, Stage::Done | Stage::Dropped) } }
/// Whom something pending waits for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum On { User, /** By its id. */ Agent(String), /** Something outside of Bruh. */ #[default] Outside }

/// Something that is pending beyond the turn it came from, or an atomic ticket in a swarm queue.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Duty {
    pub id: String,
    /// Whose list it is in (`list_of`): a group has one for all of it.
    pub list: String,
    /// The agent that has it in hand, by its id. Nobody when it is of who answers there.
    pub agent: String,
    pub title: String, pub note: String, pub state: Stage, pub on: On, pub high: bool,
    /// Every how many minutes it is done again, until somebody says otherwise. 0 is once.
    pub every: u32,
    /// When it was last its turn.
    pub last: f64,
    pub created: f64, pub updated: f64,
    /// Who currently holds an atomic claim on this ticket (helper name, agent id, or "captain").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub owner: String,
    /// When the current atomic claim was acquired (seconds since epoch).
    #[serde(skip_serializing_if = "is_zero_f64")]
    pub claimed_at: f64,
    /// Number of times this ticket has been claimed.
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub attempts: u32,
    /// Monotonic version bumped on every atomic mutation (claim, release, complete, update).
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub version: u64,
    /// Compact outcome or artifact path recorded on completion.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub result: String,
    /// Who still has to approve it, by its name. Who had it says it is done, and until then it stays in their name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub review: String,
}
fn is_zero_f64(n: &f64) -> bool { *n == 0.0 }
fn is_zero_u32(n: &u32) -> bool { *n == 0 }
fn is_zero_u64(n: &u64) -> bool { *n == 0 }
impl Duty {
    /// It is a commission that comes back, and its time came.
    pub fn due(&self, time: f64) -> bool { self.every > 0 && self.state == Stage::Open && time - self.last >= f64::from(self.every) * 60.0 }
    pub fn needs_user(&self) -> bool { self.state == Stage::Waiting && self.on == On::User }
    pub fn claimed(&self) -> bool { self.state == Stage::Claimed }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pace {
    pub wakes: Vec<Wake>, pub duties: Vec<Duty>,
    /// When each list had its last round.
    pub rounds: HashMap<String, f64>,
    /// How many times in a row each list started by itself, and when the last one was.
    pub alone: HashMap<String, (u32, f64)>,
    #[serde(skip)]
    pub(crate) dirty: bool,
}

/// Whether a message is one that somebody started with by itself, an alarm or a round, in whatever language it was written.
pub fn by_itself(text: &str) -> bool {
    crate::said_as(text, mark!("Ronda del grupo")) || crate::said_as(text, mark!("Ronda de pendientes"))
        || [bruh_lang::Lang::Es, bruh_lang::Lang::En, bruh_lang::Lang::Zh].into_iter().any(|lang| text.starts_with(bruh_lang::in_lang(lang, mark!("Retomo lo que dejé: {note}")).trim_end_matches("{note}")))
}
/// The list of who is at work: of the conversation it is called from, where a group has one for all, or its own.
pub fn list_of(who: &str) -> String {
    let Some(place) = who.strip_prefix(ASKS) else { return who.to_owned() };
    match talk_of(place) { Some(talk) if !talk.contains(':') => talk.to_owned(), _ => format!("{ASKS}{}", owner(place)) }
}
fn line(raw: &str, most: usize) -> String { raw.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect() }

/// «20m», «2h», «1d», or an hour: «18:30», the next one, or «2027-01-05 09:00».
pub fn moment(input: &Value, time: f64) -> Done<f64> {
    let (within, at) = (text(input, "in").trim(), text(input, "at").trim());
    let when = if !within.is_empty() {
        let split = within.find(|c: char| !c.is_ascii_digit()).unwrap_or(within.len());
        let unit = match within[split..].trim() { "m" | "min" => 60.0, "h" => 3_600.0, "d" => 86_400.0, _ => return Err(format!("No entiendo «{within}». Escribe minutos, horas o días: 20m, 2h, 1d.")) };
        within[..split].parse::<u32>().map(|n| time + f64::from(n) * unit).map_err(|_| format!("No entiendo «{within}». Escribe 20m, 2h o 1d."))?
    } else if !at.is_empty() {
        let now = Local.timestamp_opt(time as i64, 0).single().ok_or("No sé qué hora es.")?;
        let day = ["%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M", "%Y-%m-%dT%H:%M:%S"].iter().find_map(|f| NaiveDateTime::parse_from_str(at, f).ok());
        let wanted = match (day, NaiveTime::parse_from_str(at, "%H:%M")) {
            (Some(day), _) => day,
            (None, Ok(hour)) => { let today = now.date_naive().and_time(hour); if today > now.naive_local() { today } else { today + chrono::Duration::days(1) } }
            _ => return Err(format!("No entiendo la hora «{at}». Escribe 18:30 o 2027-01-05 09:00.")),
        };
        // The hour that a change of the clock skips is taken as the one after it.
        Local.from_local_datetime(&wanted).earliest().or_else(|| Local.from_local_datetime(&(wanted + chrono::Duration::hours(1))).earliest()).ok_or("Esa hora no existe.")?.timestamp() as f64
    } else { return Err("Falta cuándo: in (20m, 2h, 1d) o at (18:30).".into()) };
    if when - time < SOONEST - 1.0 { return Err("Tiene que ser al menos dentro de 5 minutos. Lo que puedas hacer ya, hazlo ahora.".into()); }
    if when - time > LATEST { return Err("Como mucho, dentro de 60 días.".into()); }
    Ok(when)
}

impl Pace {
    pub fn of<'a>(&'a self, list: &str) -> impl Iterator<Item = &'a Duty> { let list = list.to_owned(); self.duties.iter().filter(move |d| d.list == list) }
    /// What is left to do there: first what needs the user, then actively claimed tickets, then urgent, then newest.
    pub fn left(&self, list: &str) -> Vec<&Duty> {
        let mut all: Vec<&Duty> = self.of(list).filter(|d| !d.state.over()).collect();
        all.sort_by(|a, b| (!a.needs_user(), !a.claimed(), !a.high).cmp(&(!b.needs_user(), !b.claimed(), !b.high)).then(b.updated.total_cmp(&a.updated)));
        all
    }
    /// Counts `(open, claimed, done)` tickets in `list`.
    pub fn queue_counts(&self, list: &str) -> (usize, usize, usize) {
        let (mut open, mut claimed, mut done) = (0, 0, 0);
        for d in self.of(list) {
            match d.state {
                Stage::Open => open += 1,
                Stage::Claimed => claimed += 1,
                Stage::Done => done += 1,
                Stage::Waiting | Stage::Dropped => {}
            }
        }
        (open, claimed, done)
    }
    /// The alarms of a list, whoever of it set them, the first one first.
    pub fn alarms(&self, list: &str) -> Vec<&Wake> {
        let mut all: Vec<&Wake> = self.wakes.iter().filter(|w| list_of(&w.who) == list).collect();
        all.sort_by(|a, b| a.at.total_cmp(&b.at));
        all
    }
    /// How many times it started by itself since the user last spoke there.
    pub fn in_a_row(&self, list: &str, spoke: f64) -> u32 { self.alone.get(list).filter(|a| a.1 >= spoke).map_or(0, |a| a.0) }
    /// It starts by itself, once more.
    pub(crate) fn started(&mut self, list: &str, spoke: f64, time: f64) { self.alone.insert(list.into(), (self.in_a_row(list, spoke) + 1, time)); self.dirty = true; }

    pub(crate) fn set_alarm(&mut self, who: &str, at: f64, note: &str, spoke: f64) -> Done<Wake> {
        let note = line(note, 1_000);
        if note.is_empty() { return Err("Falta note: qué tienes que hacer al despertar.".into()); }
        // Called again because its client did not hear the answer, it is not set twice.
        if let Some(same) = self.wakes.iter().find(|w| w.who == who && w.note == note && (w.at - at).abs() < 60.0) { return Ok(same.clone()); }
        let mine = self.wakes.iter().filter(|w| w.who == who).count();
        if mine >= ALARMS { return Err(format!("Ya tienes {ALARMS} alarmas puestas. Quita una con cancel.")); }
        if self.in_a_row(&list_of(who), spoke) + mine as u32 >= ALONE { return Err(format!("Ya te despertaste {ALONE} veces sin que el usuario dijera nada. Cuéntale cómo va y espera a que escriba.")); }
        let one = Wake { id: id(), who: who.into(), at, note };
        self.wakes.push(one.clone());
        self.dirty = true;
        Ok(one)
    }
    pub(crate) fn cancel(&mut self, key: &str) -> bool { let had = self.wakes.len(); self.wakes.retain(|w| w.id != key); self.dirty |= had != self.wakes.len(); had != self.wakes.len() }

    pub(crate) fn add(&mut self, mut one: Duty, time: f64) -> Done<Duty> {
        (one.title, one.note) = (line(&one.title, 160), one.note.trim().chars().take(2_000).collect());
        if one.title.is_empty() { return Err("Falta title: qué queda pendiente, en una línea.".into()); }
        if one.every > 0 { one.every = one.every.max(OFTEN); }
        let key = crate::crew::key(&one.title);
        if let Some(same) = self.of(&one.list).find(|d| !d.state.over() && crate::crew::key(&d.title) == key) { return Err(format!("Eso ya está pendiente (id {}). Cámbialo con update.", same.id)); }
        if self.left(&one.list).len() >= OPEN { return Err(format!("Ya hay {OPEN} pendientes. Cierra los que ya no valgan antes de añadir otro.")); }
        (one.id, one.created, one.updated, one.last, one.version) = (id(), time, time, time, 1);
        self.duties.push(one.clone());
        self.dirty = true;
        Ok(one)
    }
    /// Enqueues a batch of tickets atomically: validates titles and capacity first, skipping existing open duplicates.
    pub(crate) fn add_batch(&mut self, list: &str, items: Vec<(String, String, bool)>, time: f64) -> Done<Vec<Duty>> {
        if items.is_empty() { return Err("Falta items: al menos un pendiente en la cola.".into()); }
        let mut existing: Vec<String> = self.of(list).filter(|d| !d.state.over()).map(|d| crate::crew::key(&d.title)).collect();
        let mut fresh: Vec<Duty> = Vec::new();
        for (raw_title, raw_note, high) in items {
            let title = line(&raw_title, 160);
            if title.is_empty() { continue; }
            let key = crate::crew::key(&title);
            if existing.contains(&key) { continue; }
            existing.push(key);
            fresh.push(Duty {
                id: id(),
                list: list.into(),
                title,
                note: raw_note.trim().chars().take(2_000).collect(),
                high,
                created: time,
                updated: time,
                last: time,
                version: 1,
                ..Duty::default()
            });
        }
        if fresh.is_empty() { return Err("Todos esos pendientes ya existen o están vacíos.".into()); }
        if self.left(list).len() + fresh.len() > OPEN {
            return Err(format!("Esa tanda supera el límite de {OPEN} pendientes abiertos (hay {}).", self.left(list).len()));
        }
        self.duties.extend(fresh.iter().cloned());
        self.dirty = true;
        Ok(fresh)
    }
    /// Atomically claims either a specific ticket (`key = Some(id)`) or the next unclaimed `Open` ticket (`key = None`).
    /// Racing peers receive a deterministic refusal naming the current owner.
    pub(crate) fn claim(&mut self, list: &str, key: Option<&str>, claimant: &str, time: f64) -> Done<Duty> {
        let claimant = line(claimant, 80);
        if claimant.is_empty() { return Err("Falta claimant: quién reclama el pendiente.".into()); }
        let idx = match key.map(str::trim).filter(|k| !k.is_empty()) {
            Some(wanted) => {
                let Some(pos) = self.duties.iter().position(|d| d.list == list && d.id == wanted) else {
                    return Err(format!("No hay ningún pendiente con el id «{wanted}»."));
                };
                let d = &self.duties[pos];
                match d.state {
                    Stage::Claimed if crate::crew::key(&d.owner) == crate::crew::key(&claimant) => return Ok(d.clone()),
                    Stage::Claimed => return Err(format!("Conflicto atómico: «{}» (id {}) ya fue reclamado por «{}». Pide otro libre con claim sin id.", d.title, d.id, d.owner)),
                    Stage::Done => return Err(format!("«{}» (id {}) ya está terminado.", d.title, d.id)),
                    Stage::Dropped => return Err(format!("«{}» (id {}) fue descartado.", d.title, d.id)),
                    Stage::Waiting => return Err(format!("«{}» (id {}) está en espera y no se puede reclamar.", d.title, d.id)),
                    Stage::Open => pos,
                }
            }
            None => {
                // Priority FIFO among unclaimed open tickets: one-off tasks before recurring, urgent before normal, oldest first.
                let Some((pos, _)) = self.duties.iter().enumerate()
                    .filter(|(_, d)| d.list == list && d.state == Stage::Open && d.owner.is_empty())
                    .min_by(|(_, a), (_, b)| (a.every > 0, !a.high).cmp(&(b.every > 0, !b.high)).then(a.created.total_cmp(&b.created)))
                else {
                    return Err("No quedan pendientes libres en la cola.".into());
                };
                pos
            }
        };
        let d = &mut self.duties[idx];
        d.state = Stage::Claimed;
        d.owner = claimant;
        d.claimed_at = time;
        d.attempts += 1;
        d.version += 1;
        d.updated = time;
        self.dirty = true;
        Ok(d.clone())
    }
    /// Atomically releases a claimed ticket back to `Open` so another worker can pick it up.
    pub(crate) fn release(&mut self, list: &str, key: &str, claimant: &str, note: Option<&str>, time: f64, force: bool) -> Done<Duty> {
        let key = key.trim();
        let Some(d) = self.duties.iter_mut().find(|d| d.list == list && d.id == key) else {
            return Err(format!("No hay ningún pendiente con el id «{key}»."));
        };
        if d.state != Stage::Claimed {
            return Err(format!("«{}» (id {}) no está reclamado.", d.title, d.id));
        }
        if !force && crate::crew::key(&d.owner) != crate::crew::key(claimant) {
            return Err(format!("No puedes liberar «{}»: lo tiene «{}».", d.title, d.owner));
        }
        d.state = Stage::Open;
        d.owner.clear();
        d.review.clear();
        d.claimed_at = 0.0;
        d.version += 1;
        d.updated = time;
        if let Some(extra) = note.map(str::trim).filter(|n| !n.is_empty()) {
            let extra: String = extra.chars().take(600).collect();
            d.note = if d.note.is_empty() { extra } else { format!("{}\n{}", d.note, extra).chars().take(2_000).collect() };
        }
        let now = d.clone();
        self.dirty = true;
        Ok(now)
    }
    /// Atomically marks a ticket `Done` with an optional compact result summary / artifact path.
    pub(crate) fn complete(&mut self, list: &str, key: &str, claimant: &str, result: Option<&str>, time: f64, force: bool) -> Done<Duty> {
        let key = key.trim();
        let Some(pos) = self.duties.iter().position(|d| d.list == list && d.id == key) else {
            return Err(format!("No hay ningún pendiente con el id «{key}»."));
        };
        let d = &self.duties[pos];
        if d.state.over() {
            return Ok(d.clone());
        }
        if !force && d.state == Stage::Claimed && crate::crew::key(&d.owner) != crate::crew::key(claimant) {
            return Err(format!("No puedes cerrar «{}»: lo tiene «{}».", d.title, d.owner));
        }
        let d = &mut self.duties[pos];
        d.state = Stage::Done;
        d.owner.clear();
        d.review.clear();
        d.claimed_at = 0.0;
        d.on = On::default();
        d.version += 1;
        d.updated = time;
        if let Some(summary) = result.map(str::trim).filter(|r| !r.is_empty()) {
            d.result = summary.chars().take(2_000).collect();
        }
        let done = d.clone();
        self.prune_over(list);
        self.dirty = true;
        Ok(done)
    }
    /// Who has it says it is done, and `checker` has to approve it before it is closed.
    pub(crate) fn hand_in(&mut self, list: &str, key: &str, claimant: &str, checker: &str, result: Option<&str>, time: f64) -> Done<Duty> {
        let Some(d) = self.duties.iter_mut().find(|d| d.list == list && d.id == key.trim()) else { return Err(format!("No hay ningún pendiente con el id «{}».", key.trim())) };
        if d.state.over() { return Ok(d.clone()); }
        if d.state != Stage::Claimed || crate::crew::key(&d.owner) != crate::crew::key(claimant) { return Err(format!("No puedes cerrar «{}»: no lo tienes tú.", d.title)); }
        (d.review, d.updated, d.version) = (checker.to_owned(), time, d.version + 1);
        if let Some(said) = result.map(str::trim).filter(|r| !r.is_empty()) { d.result = said.chars().take(2_000).collect(); }
        let now = d.clone();
        self.dirty = true;
        Ok(now)
    }
    fn reviewed_by(&self, list: &str, checker: &str) -> Vec<String> {
        let wanted = crate::crew::key(checker);
        self.of(list).filter(|d| d.claimed() && !d.review.is_empty() && crate::crew::key(&d.review) == wanted).map(|d| d.id.clone()).collect()
    }
    /// What `checker` had to approve is approved, and closed with what was said when it was handed in.
    pub(crate) fn approved(&mut self, list: &str, checker: &str, time: f64) { for key in self.reviewed_by(list, checker) { let _ = self.complete(list, &key, checker, None, time, true); } }
    /// Who did it goes back to it: it is not waiting for anybody's word.
    pub(crate) fn sent_back(&mut self, list: &str, checker: &str, time: f64) {
        for key in self.reviewed_by(list, checker) { self.touch(list, &key, time, |d| { d.review.clear(); d.result.clear(); }); }
    }
    /// Releases every ticket currently claimed by `owner`, and those that only waited for its approval (crash/stop recovery so
    /// tickets never orphan).
    pub(crate) fn release_owner(&mut self, list: &str, owner: &str, reason: &str, time: f64) -> usize {
        let wanted = crate::crew::key(owner);
        if wanted.is_empty() { return 0; }
        let mut released = 0;
        for d in self.duties.iter_mut().filter(|d| d.list == list && d.state == Stage::Claimed && (crate::crew::key(&d.owner) == wanted || !d.review.is_empty() && crate::crew::key(&d.review) == wanted)) {
            // Nobody does again what may only lack somebody's word.
            if !d.review.is_empty() { d.note = format!("{}\nLo dio por hecho «{}», sin revisar: compruébalo antes de repetirlo.", d.note, d.owner).trim().chars().take(2_000).collect(); }
            d.state = Stage::Open;
            d.owner.clear();
            d.review.clear();
            d.claimed_at = 0.0;
            d.version += 1;
            d.updated = time;
            let extra = reason.trim();
            if !extra.is_empty() {
                let extra: String = extra.chars().take(400).collect();
                d.note = if d.note.is_empty() { extra } else { format!("{}\n{}", d.note, extra).chars().take(2_000).collect() };
            }
            released += 1;
        }
        if released > 0 { self.dirty = true; }
        released
    }
    fn prune_over(&mut self, list: &str) {
        let mut over: Vec<(f64, String)> = self.of(list).filter(|d| d.state.over()).map(|d| (d.updated, d.id.clone())).collect();
        over.sort_by(|a, b| b.0.total_cmp(&a.0));
        let old: Vec<String> = over.into_iter().skip(OVER).map(|o| o.1).collect();
        if !old.is_empty() { self.duties.retain(|d| !old.contains(&d.id)); }
    }
    /// Changes one of that list. What is over and old is let go.
    pub(crate) fn touch(&mut self, list: &str, key: &str, time: f64, make: impl FnOnce(&mut Duty)) -> Option<Duty> {
        let one = self.duties.iter_mut().find(|d| d.list == list && d.id == key)?;
        make(one);
        if one.every > 0 { one.every = one.every.max(OFTEN); }
        if one.state != Stage::Waiting { one.on = On::default(); }
        if one.state != Stage::Claimed { one.owner.clear(); one.review.clear(); one.claimed_at = 0.0; }
        (one.title, one.updated, one.version) = (line(&one.title, 160), time, one.version + 1);
        let now = one.clone();
        self.prune_over(list);
        self.dirty = true;
        Some(now)
    }

    /// Whether it is time for a round of that list: every `beat` minutes with nobody doing anything there, and only if something
    /// depends on them. `moved` is when the last thing happened there and `spoke` when the user last said something.
    pub fn calls(&self, list: &str, beat: u32, moved: f64, spoke: f64, time: f64) -> bool {
        if beat == 0 { return false; }
        let quiet = time - moved.max(self.rounds.get(list).copied().unwrap_or_default());
        // The user asked for these to be done until he says otherwise: no count stops them.
        if quiet >= PAUSE && self.of(list).any(|d| d.due(time)) { return true; }
        quiet >= f64::from(beat) * 60.0 && self.in_a_row(list, spoke) < ALONE && self.of(list).any(|d| d.state == Stage::Open && d.every == 0)
    }
    /// A round begins: what had its time come is being done now.
    pub(crate) fn round(&mut self, list: &str, spoke: f64, time: f64) {
        let asked = self.of(list).any(|d| d.due(time));
        for d in self.duties.iter_mut().filter(|d| d.list == list) { if d.due(time) { d.last = time; } }
        self.rounds.insert(list.into(), time);
        if !asked { self.started(list, spoke, time); }
        self.dirty = true;
    }
    /// The conversations and agents that are no more take what was theirs.
    pub(crate) fn forget(&mut self, lives: impl Fn(&str) -> bool) {
        let had = (self.wakes.len(), self.duties.len(), self.rounds.len(), self.alone.len());
        self.wakes.retain(|w| lives(&list_of(&w.who)) && w.who.strip_prefix(ASKS).is_none_or(|p| lives(&format!("{ASKS}{}", owner(p)))));
        self.duties.retain(|d| lives(&d.list));
        self.rounds.retain(|l, _| lives(l));
        self.alone.retain(|l, _| lives(l));
        self.dirty |= had != (self.wakes.len(), self.duties.len(), self.rounds.len(), self.alone.len());
    }
    /// What is pending there, as a model reads it. `name` gives the one of an agent.
    pub fn told(&self, list: &str, time: f64, name: impl Fn(&str) -> String) -> String {
        self.left(list).into_iter().map(|d| {
            let state = match (d.state, &d.on) {
                (Stage::Claimed, _) if !d.review.is_empty() => format!("hecho por «{}», falta que lo apruebe «{}»", d.owner, d.review),
                (Stage::Claimed, _) => format!("reclamado por «{}» (intento {}, v{})", d.owner, d.attempts, d.version),
                (Stage::Waiting, On::User) => "espera al usuario".to_owned(), (Stage::Waiting, On::Agent(a)) => format!("espera a @{}", name(a)), (Stage::Waiting, On::Outside) => "espera algo de fuera".into(),
                _ if d.due(time) => "encargo que se repite, toca ahora".into(),
                _ if d.every > 0 => format!("encargo que se repite cada {}", length(d.every)),
                _ => "abierto".into(),
            };
            let who = if d.agent.is_empty() { String::new() } else { format!(", de @{}", name(&d.agent)) };
            let note = if d.note.is_empty() { String::new() } else { format!(". {}", line(&d.note, 400)) };
            format!("- {} (id {}): {state}{who}{}{note}", d.title, d.id, if d.high { ", urgente" } else { "" })
        }).collect::<Vec<_>>().join("\n")
    }
}
/// «30 minutos», «2 horas», «1 día», for who reads Spanish: a model.
pub fn length(minutes: u32) -> String {
    let (n, one, many) = if minutes.is_multiple_of(1_440) { (minutes / 1_440, "día", "días") } else if minutes.is_multiple_of(60) { (minutes / 60, "hora", "horas") } else { (minutes, "minuto", "minutos") };
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const T: f64 = 1_800_000_000.0;
    fn duty(list: &str, title: &str) -> Duty { Duty { list: list.into(), title: title.into(), ..Duty::default() } }
    #[test]
    fn whose_list_it_is() {
        assert_eq!(list_of("c1"), "c1");
        assert_eq!((list_of("agente:ana"), list_of("agente:ana@grupo")), ("agente:ana".into(), "grupo".into()));
        // An automation writes in the list of its agent.
        assert_eq!(list_of("agente:ana@auto:r1"), "agente:ana");
    }
    #[test]
    fn when_it_wakes() {
        let at = |v: Value| moment(&v, T);
        assert_eq!((at(json!({"in": "20m"})).unwrap(), at(json!({"in": "2 h"})).unwrap(), at(json!({"in": "1d"})).unwrap()), (T + 1_200.0, T + 7_200.0, T + 86_400.0));
        // An hour that went by today is the one of tomorrow.
        let now = Local.timestamp_opt(T as i64, 0).unwrap();
        for hours in [1, 23] { let then = now + chrono::Duration::hours(hours); let got = at(json!({"at": then.format("%H:%M").to_string()})).unwrap(); assert!((got - T - hours as f64 * 3_600.0).abs() < 61.0, "{hours}: {got}"); }
        let day = now + chrono::Duration::days(3);
        assert!((at(json!({"at": day.format("%Y-%m-%d %H:%M").to_string()})).unwrap() - T - 3.0 * 86_400.0).abs() < 61.0);
        for wrong in [json!({}), json!({"in": "1m"}), json!({"in": "pronto"}), json!({"in": "90d"}), json!({"in": "99999999999m"}), json!({"at": "25:00"}), json!({"at": "2020-01-01 10:00"})] { assert!(at(wrong.clone()).is_err(), "{wrong}"); }
    }
    #[test]
    fn alarms_do_not_go_on_for_ever() {
        let mut p = Pace::default();
        assert!(p.set_alarm("c", T, " ", 0.0).is_err());
        let first = p.set_alarm("c", T + 600.0, "mira el CI", 0.0).unwrap();
        assert_eq!(p.set_alarm("c", T + 610.0, "mira  el CI", 0.0).unwrap().id, first.id, "la misma no se pone dos veces");
        p.set_alarm("c", T + 700.0, "b", 0.0).unwrap();
        p.set_alarm("c", T + 800.0, "c", 0.0).unwrap();
        assert!(p.set_alarm("c", T + 900.0, "d", 0.0).is_err() && p.set_alarm("otro", T + 900.0, "d", 0.0).is_ok());
        assert!(p.cancel(&first.id) && !p.cancel(&first.id));
        p.wakes.clear();
        for _ in 0..ALONE { p.started("c", 0.0, T); }
        assert!(p.set_alarm("c", T + 900.0, "d", 0.0).is_err());
        // A word of the user begins the count again.
        assert!(p.set_alarm("c", T + 900.0, "d", T + 1.0).is_ok());
    }
    #[test]
    fn with_nothing_to_do_there_is_no_round() {
        let mut p = Pace::default();
        let calls = |p: &Pace, after: f64| p.calls("g", 30, T, T, T + after);
        assert!(!calls(&p, 9_000.0), "sin pendientes no se gasta nada");
        let one = p.add(duty("g", "Revisar la web"), T).unwrap();
        assert!(!calls(&p, 1_799.0) && calls(&p, 1_800.0) && !p.calls("g", 0, T, T, T + 9_000.0));
        // What waits for somebody does not call for a round.
        p.touch("g", &one.id, T, |d| { d.state = Stage::Waiting; d.on = On::User; });
        assert!(!calls(&p, 9_000.0) && p.left("g")[0].needs_user());
        let open = p.touch("g", &one.id, T, |d| d.state = Stage::Open).unwrap();
        assert_eq!(open.on, On::default());
        p.round("g", T, T + 1_800.0);
        assert!(!calls(&p, 3_000.0) && calls(&p, 3_600.0));
        for n in 0..ALONE { p.round("g", T, T + f64::from(n)); }
        assert!(!calls(&p, 90_000.0) && p.calls("g", 30, T, T + 80_000.0, T + 90_000.0), "para hasta que el usuario diga algo");
    }
    #[test]
    fn a_commission_comes_back_until_it_is_told_otherwise() {
        let mut p = Pace::default();
        let one = p.add(Duty { every: 5, ..duty("g", "Mirar el correo") }, T).unwrap();
        assert_eq!(one.every, OFTEN);
        for _ in 0..ALONE { p.started("g", T, T); }
        assert!(!p.calls("g", 1_440, T, T, T + 1_000.0) && p.calls("g", 1_440, T, T, T + 1_800.0), "no espera al ritmo ni la para la cuenta");
        p.round("g", T, T + 1_800.0);
        assert!(!p.calls("g", 1_440, T, T, T + 3_000.0) && p.calls("g", 1_440, T, T, T + 3_600.0));
        // Just after somebody spoke it waits a little.
        assert!(!p.calls("g", 1_440, T + 3_500.0, T, T + 3_600.0));
        p.touch("g", &one.id, T, |d| d.state = Stage::Done);
        assert!(!p.calls("g", 30, T, T, T + 90_000.0));
    }
    #[test]
    fn what_is_over_is_let_go_and_the_rest_is_in_order() {
        let mut p = Pace::default();
        for n in 0..50 { let d = p.add(duty("g", &format!("t{n}")), T + f64::from(n)).unwrap(); p.touch("g", &d.id, T + f64::from(n), |d| d.state = Stage::Done); }
        assert_eq!(p.of("g").count(), OVER);
        let a = p.add(duty("g", "normal"), T).unwrap();
        p.add(Duty { high: true, ..duty("g", "urgente") }, T).unwrap();
        let c = p.add(duty("g", "pregunta"), T).unwrap();
        p.touch("g", &c.id, T, |d| { d.state = Stage::Waiting; d.on = On::User; });
        assert_eq!(p.left("g").iter().map(|d| d.title.as_str()).collect::<Vec<_>>(), ["pregunta", "urgente", "normal"]);
        assert!(p.add(duty("g", " NORMAL "), T).is_err() && p.add(duty("otra", "normal"), T).is_ok() && p.touch("otra", &a.id, T, |_| ()).is_none());
        let told = p.told("g", T, |a| a.into());
        assert!(told.contains("pregunta") && told.contains("espera al usuario") && told.contains("urgente") && !told.contains("t49"), "{told}");
        p.forget(|l| l == "g");
        assert!(p.of("otra").next().is_none() && p.left("g").len() == 3);
    }
    #[test]
    fn atomic_queue_claim_conflict_release_and_complete() {
        let mut p = Pace::default();
        let batch = p.add_batch("c1", vec![
            ("Revisar auth".into(), "src/auth.rs".into(), false),
            ("Arreglar pagos".into(), "src/pay.rs".into(), true),
            ("Revisar auth".into(), "duplicado".into(), false),
        ], T).unwrap();
        assert_eq!(batch.len(), 2);
        assert_eq!(p.queue_counts("c1"), (2, 0, 0));

        // Claim without id takes urgent first.
        let first = p.claim("c1", None, "worker-a", T + 1.0).unwrap();
        assert_eq!((first.title.as_str(), first.state, first.owner.as_str(), first.attempts, first.version), ("Arreglar pagos", Stage::Claimed, "worker-a", 1, 2));
        // Idempotent re-claim by same owner succeeds.
        assert_eq!(p.claim("c1", Some(&first.id), "worker-a", T + 2.0).unwrap().id, first.id);
        // Racing peer receives deterministic conflict naming the owner.
        let err = p.claim("c1", Some(&first.id), "worker-b", T + 2.0).unwrap_err();
        assert!(err.contains("worker-a"), "{err}");
        // Peer cannot release or complete someone else's claim without force.
        assert!(p.release("c1", &first.id, "worker-b", None, T + 3.0, false).is_err());
        assert!(p.complete("c1", &first.id, "worker-b", Some("ok"), T + 3.0, false).is_err());

        // Peer claims next free ticket atomically.
        let second = p.claim("c1", None, "worker-b", T + 3.0).unwrap();
        assert_eq!(second.title, "Revisar auth");
        assert!(p.claim("c1", None, "worker-c", T + 4.0).is_err());
        assert_eq!(p.queue_counts("c1"), (0, 2, 0));

        // Crash recovery releases owner's claims back to Open.
        assert_eq!(p.release_owner("c1", "worker-a", "worker-a falló", T + 5.0), 1);
        assert_eq!(p.queue_counts("c1"), (1, 1, 0));
        let reclaimed = p.claim("c1", Some(&first.id), "worker-c", T + 6.0).unwrap();
        assert_eq!((reclaimed.owner.as_str(), reclaimed.attempts), ("worker-c", 2));

        // Complete records result and updates counts.
        let done = p.complete("c1", &second.id, "worker-b", Some("Sin hallazgos"), T + 7.0, false).unwrap();
        assert_eq!((done.state, done.result.as_str()), (Stage::Done, "Sin hallazgos"));
        assert_eq!(p.queue_counts("c1"), (0, 1, 1));
    }
    #[test]
    fn it_is_kept_and_an_older_file_is_read() {
        let mut p = Pace::default();
        p.add(Duty { on: On::Agent("leo".into()), state: Stage::Waiting, every: 60, ..duty("g", "x") }, T).unwrap();
        p.dirty = false;
        assert_eq!(serde_json::from_value::<Pace>(serde_json::to_value(&p).unwrap()).unwrap(), p);
        assert_eq!(serde_json::from_str::<Pace>("{}").unwrap(), Pace::default());
        assert_eq!(serde_json::from_str::<Duty>(r#"{"title":"x","state":"algo nuevo"}"#).unwrap().state, Stage::Open);
        assert_eq!((length(30), length(60), length(2_880)), ("30 minutos".into(), "1 hora".into(), "2 días".into()));
    }
}
