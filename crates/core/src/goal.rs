//! A goal: something the model keeps working on, turn after turn, until it is true. The idea and the closing line come from
//! monoBOT (`monocode-core/src/goal.rs`, MIT). What is added here is the check: when the user gives a command, the model
//! saying that it is done is not enough, the command has to pass.
use crate::{Done, process, text};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

const MARK: &str = "OBJETIVO:";
pub const LIMIT: u32 = 12;
/// How many answers in a row may end asking before the goal waits for the user.
const ASKED: u32 = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State { #[default] Active, Paused, Waiting, Blocked, Done }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Goal {
    pub aim: String,
    /// A command that has to end well for the goal to be met. Empty takes the model's word.
    pub check: String,
    pub state: State,
    /// Turns Bruh sent by himself, and the most he may send.
    pub rounds: u32,
    pub limit: u32,
    /// Answers in a row that ended asking the user something nobody answered.
    pub asked: u32,
    /// Why it stopped, for the user.
    pub note: String,
    /// When its quota comes back, in seconds since 1970.
    pub until: Option<f64>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Said { Going, Done, Blocked(String) }

/// What the last line of an answer says of the goal.
pub fn said(answer: &str) -> Said {
    let Some(line) = answer.lines().rev().map(|l| l.trim().trim_matches(['`', '*', '_', '#', ' '])).find(|l| !l.is_empty()) else { return Said::Going };
    let Some(rest) = line.get(..MARK.len()).filter(|head| head.eq_ignore_ascii_case(MARK)).map(|_| line[MARK.len()..].trim()) else { return Said::Going };
    let lower = rest.to_lowercase();
    if lower.starts_with("cumplido") { return Said::Done; }
    if !lower.starts_with("bloqueado") { return Said::Going; }
    let why = rest["bloqueado".len()..].trim_start_matches([':', ' ', '-', '—']).trim();
    Said::Blocked(if why.is_empty() { t!("Necesita algo de ti para seguir.").into() } else { why.to_owned() })
}
/// The answer without that line, which is for Bruh.
pub fn clean(answer: &str) -> String {
    let mut rows: Vec<&str> = answer.trim_end().lines().collect();
    if rows.last().is_some_and(|l| l.trim().trim_matches(['`', '*', '_', '#', ' ']).get(..MARK.len()).is_some_and(|h| h.eq_ignore_ascii_case(MARK))) { rows.pop(); }
    rows.join("\n").trim_end().to_owned()
}
/// Whether an answer ends with a question to the user.
fn asks(answer: &str) -> bool { clean(answer).trim_end_matches(['`', '*', '_', ')', '»', '"', ' ', '\n']).ends_with(['?', '？']) }
impl Goal {
    /// The user wrote, or said to go on: it counts from zero again.
    pub fn revive(&mut self) {
        (self.state, self.rounds, self.asked, self.until) = (State::Active, 0, 0, None);
        self.note.clear();
    }
}
/// Told with every message of a conversation with a goal.
pub fn hint(goal: &Goal) -> String {
    let check = if goal.check.is_empty() { String::new() } else { format!(" Bruh lo comprueba con `{}`: solo se cumple si ese comando termina bien.", goal.check) };
    format!("Esta conversación tiene un objetivo: «{}».{check} Trabaja hasta cumplirlo, sin parar a preguntar si sigues. La última línea de cada respuesta, sola, dice cómo va: «{MARK} cumplido», «{MARK} sigue» o «{MARK} bloqueado: qué te falta del usuario». No digas que está cumplido sin haberlo comprobado.", goal.aim)
}

/// What to do when a turn ends: send this, or nothing.
pub fn step(goal: &mut Goal, ask: &Value, stop: &dyn Fn() -> bool) -> Option<String> {
    if goal.state != State::Active { return None; }
    let limit = if goal.limit == 0 { LIMIT } else { goal.limit };
    // Out of quota it is not a failure: it goes on when it comes back.
    if let Some(until) = ask["until"].as_f64() {
        (goal.state, goal.until, goal.note) = (State::Waiting, Some(until), t!("Se acabó la cuota.").into());
        return None;
    }
    if ask["clean"] != true {
        (goal.state, goal.note) = (State::Paused, t!("La última tarea no terminó bien.").into());
        return None;
    }
    let (mut why, told) = (String::new(), said(text(ask, "answer")));
    match told {
        Said::Blocked(need) => { (goal.state, goal.note) = (State::Blocked, need); return None; }
        Said::Done if goal.check.is_empty() => { (goal.state, goal.note) = (State::Done, String::new()); return None; }
        Said::Done => match verify(&goal.check, Path::new(text(ask, "folder")), 900, stop) {
            Ok(None) => { (goal.state, goal.note) = (State::Done, String::new()); return None; }
            Ok(Some(output)) => why = format!("Dijiste que estaba cumplido, pero `{}` falló:\n```\n{output}\n```\n", goal.check),
            Err(problem) => { (goal.state, goal.note) = (State::Paused, problem); return None; }
        },
        Said::Going => {}
    }
    // Sending round after round over a question only piles up guesses.
    goal.asked = if why.is_empty() && asks(text(ask, "answer")) { goal.asked + 1 } else { 0 };
    if goal.asked >= ASKED {
        (goal.state, goal.note) = (State::Paused, tf!("Te pregunté {n} veces y no contestaste. Sigo cuando me digas.", n = ASKED));
        return None;
    }
    if goal.rounds >= limit {
        (goal.state, goal.note) = (State::Paused, tf!("Llevo {limit} vueltas sin cumplirlo. ¿Sigo?", limit = limit));
        return None;
    }
    goal.rounds += 1;
    Some(format!("{why}Sigue con el objetivo: «{}». No repitas lo que ya está hecho.", goal.aim))
}
/// Nil when the command ends well, or the end of what it said.
pub(crate) fn verify(check: &str, folder: &Path, limit: u64, stop: &dyn Fn() -> bool) -> Done<Option<String>> {
    let (shell, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("/bin/zsh", "-lc") };
    let shared = crate::builds::shared(true);
    let env: Vec<(&str, &str)> = shared.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let ran = process::watched(shell, &[flag, check], folder, limit, None, &env, stop)?;
    if ran.ok { return Ok(None); }
    let all = [ran.text(), ran.err.trim().to_owned()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
    Ok(Some(process::tail(&all, 5_000)))
}

pub fn answer(op: &str, ask: &Value) -> Done<Value> {
    let mut goal: Goal = serde_json::from_value(ask["goal"].clone()).map_err(|_| t!("Ese objetivo no se entiende."))?;
    match op {
        "hint" => Ok(json!(hint(&goal))),
        "clean" => Ok(json!(clean(text(ask, "answer")))),
        "step" => { let next = step(&mut goal, ask, &|| false); Ok(json!({"goal": goal, "next": next})) }
        _ => Err(t!("No conozco esa operación de objetivos.").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn end(goal: &mut Goal, answer: &str) -> Option<String> { step(goal, &json!({"clean": true, "answer": answer, "folder": std::env::temp_dir()}), &|| false) }
    #[test]
    fn reads_the_last_line() {
        assert_eq!(said("Hecho.\n\n**OBJETIVO: cumplido**\n"), Said::Done);
        assert_eq!(said("objetivo: bloqueado: la clave de la API"), Said::Blocked("la clave de la API".into()));
        assert_eq!(said("OBJETIVO: cumplido\nPero falta algo"), Said::Going);
        assert_eq!(said("ñandú"), Said::Going);
        assert_eq!(clean("Hecho.\n\nOBJETIVO: sigue\n"), "Hecho.");
        assert_eq!(clean("Nada que quitar"), "Nada que quitar");
    }
    #[test]
    fn goes_on_until_the_check_passes() {
        let mut goal = Goal { aim: "Las pruebas pasan".into(), check: if cfg!(windows) { "echo roto& exit 3" } else { "echo roto; exit 3" }.into(), ..Goal::default() };
        assert!(end(&mut goal, "A medias").unwrap().contains("Las pruebas pasan"));
        let next = end(&mut goal, "Ya\nOBJETIVO: cumplido").unwrap();
        assert!(next.contains("roto") && goal.state == State::Active && goal.rounds == 2);
        goal.check = "exit 0".into();
        assert_eq!(end(&mut goal, "Ya\nOBJETIVO: cumplido"), None);
        assert_eq!(goal.state, State::Done);
    }
    #[test]
    fn waits_for_an_answer() {
        let mut goal = Goal { aim: "x".into(), ..Goal::default() };
        assert!(end(&mut goal, "¿Uso **Postgres**?\nOBJETIVO: sigue").is_some() && end(&mut goal, "¿Cuál uso?").is_some());
        assert!(end(&mut goal, "Avancé con las tablas.").is_some() && goal.asked == 0);
        for left in [true, true, false] { assert_eq!(end(&mut goal, "Hay dos.\n\n¿Cuál uso?\n\nOBJETIVO: sigue").is_some(), left); }
        assert_eq!(goal.state, State::Paused);
        goal.revive();
        assert!(goal.state == State::Active && goal.asked == 0 && goal.note.is_empty());
    }
    #[test]
    fn stops_by_itself() {
        let mut goal = Goal { aim: "x".into(), limit: 1, ..Goal::default() };
        assert!(end(&mut goal, "").is_some() && end(&mut goal, "").is_none());
        assert_eq!(goal.state, State::Paused);
        let mut goal = Goal { aim: "x".into(), ..Goal::default() };
        assert_eq!(step(&mut goal, &json!({"clean": false, "until": 50.0}), &|| false), None);
        assert_eq!((goal.state, goal.until), (State::Waiting, Some(50.0)));
        let mut goal = Goal { aim: "x".into(), ..Goal::default() };
        assert_eq!(step(&mut goal, &json!({"clean": false}), &|| false), None);
        assert_eq!(goal.state, State::Paused);
    }
}
