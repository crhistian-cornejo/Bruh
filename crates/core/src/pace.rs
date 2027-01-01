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
const OPEN: usize = 40;
const OVER: usize = 20;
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
pub enum Stage { Waiting, Done, Dropped, #[default] #[serde(other)] Open }
impl Stage { pub fn over(self) -> bool { matches!(self, Stage::Done | Stage::Dropped) } }
/// Whom something pending waits for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum On { User, /** By its id. */ Agent(String), /** Something outside of Bruh. */ #[default] Outside }

/// Something that is pending beyond the turn it came from.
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
}
impl Duty {
    /// It is a commission that comes back, and its time came.
    pub fn due(&self, time: f64) -> bool { self.every > 0 && self.state == Stage::Open && time - self.last >= f64::from(self.every) * 60.0 }
    pub fn needs_user(&self) -> bool { self.state == Stage::Waiting && self.on == On::User }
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
    /// What is left to do there: first what needs the user, then what matters most and then the newest.
    pub fn left(&self, list: &str) -> Vec<&Duty> {
        let mut all: Vec<&Duty> = self.of(list).filter(|d| !d.state.over()).collect();
        all.sort_by(|a, b| (!a.needs_user(), !a.high).cmp(&(!b.needs_user(), !b.high)).then(b.updated.total_cmp(&a.updated)));
        all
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
        (one.id, one.created, one.updated, one.last) = (id(), time, time, time);
        self.duties.push(one.clone());
        self.dirty = true;
        Ok(one)
    }
    /// Changes one of that list. What is over and old is let go.
    pub(crate) fn touch(&mut self, list: &str, key: &str, time: f64, make: impl FnOnce(&mut Duty)) -> Option<Duty> {
        let one = self.duties.iter_mut().find(|d| d.list == list && d.id == key)?;
        make(one);
        if one.every > 0 { one.every = one.every.max(OFTEN); }
        if one.state != Stage::Waiting { one.on = On::default(); }
        (one.title, one.updated) = (line(&one.title, 160), time);
        let now = one.clone();
        let mut over: Vec<(f64, String)> = self.of(list).filter(|d| d.state.over()).map(|d| (d.updated, d.id.clone())).collect();
        over.sort_by(|a, b| b.0.total_cmp(&a.0));
        let old: Vec<String> = over.into_iter().skip(OVER).map(|o| o.1).collect();
        self.duties.retain(|d| !old.contains(&d.id));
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
        for n in 0..30 { let d = p.add(duty("g", &format!("t{n}")), T + f64::from(n)).unwrap(); p.touch("g", &d.id, T + f64::from(n), |d| d.state = Stage::Done); }
        assert_eq!(p.of("g").count(), OVER);
        let a = p.add(duty("g", "normal"), T).unwrap();
        p.add(Duty { high: true, ..duty("g", "urgente") }, T).unwrap();
        let c = p.add(duty("g", "pregunta"), T).unwrap();
        p.touch("g", &c.id, T, |d| { d.state = Stage::Waiting; d.on = On::User; });
        assert_eq!(p.left("g").iter().map(|d| d.title.as_str()).collect::<Vec<_>>(), ["pregunta", "urgente", "normal"]);
        assert!(p.add(duty("g", " NORMAL "), T).is_err() && p.add(duty("otra", "normal"), T).is_ok() && p.touch("otra", &a.id, T, |_| ()).is_none());
        let told = p.told("g", T, |a| a.into());
        assert!(told.contains("pregunta") && told.contains("espera al usuario") && told.contains("urgente") && !told.contains("t29"), "{told}");
        p.forget(|l| l == "g");
        assert!(p.of("otra").next().is_none() && p.left("g").len() == 3);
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
