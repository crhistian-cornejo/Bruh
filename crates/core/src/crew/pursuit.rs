//! How a helper keeps at its part until it is done, be it half an hour or five: what to do each time its client ends. It only
//! decides; `helpers` starts, waits and stops. A part ends when it is met, when it needs somebody, when its time is over, or
//! when it goes round without moving. Anything else is another round in the same session.
use crate::{Done, clients::End, model::now};

/// Hours one may keep at its part when nobody says how many, and the most that can be asked.
pub(super) const HOURS: (f64, f64) = (5.0, 12.0);
/// Rounds in a row before it gives up: without doing anything, and working with the same thing still missing. A test can fail in
/// the same way for a while as it is being solved.
const STUCK: (u32, u32) = (3, 6);
/// What is waited after each fall, in seconds: the net may take a moment to come back.
const FALLS: [u64; 3] = [2, 20, 90];
/// More rounds for one that was given no goal: its own word is all there is, and each round spends quota.
const PLAIN: u32 = 4;
/// Some moments more than what the client says its quota takes.
const SLACK: f64 = 20.0;

/// How it says it ended, in its last line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum How { Whole, Short(String), Blocked(String), /** It forgot the line, or wrote something else there. */ Unsaid }

/// The answer without its last line, and what that line said. One with nothing but the line keeps it.
pub(super) fn ending(text: &str) -> (String, How) {
    let text = text.trim_end();
    let (before, last) = text.rsplit_once('\n').unwrap_or(("", text));
    let plain = last.trim().trim_matches(['*', '`', '«', '»', '#', ' ']);
    let Some(said) = plain.strip_prefix("RESULTADO:").map(str::trim) else { return (text.into(), How::Unsaid) };
    let (how, why) = said.split_once(':').map_or((said, ""), |(h, w)| (h.trim(), w.trim()));
    let how = how.trim_end_matches('.').to_lowercase();
    let why: String = if why.is_empty() { how.clone() } else { why.chars().take(240).collect() };
    let how = match how.as_str() { "completo" => How::Whole, "parcial" => How::Short(why), "bloqueado" => How::Blocked(why), _ => return (text.into(), How::Unsaid) };
    (if before.trim().is_empty() { text.into() } else { before.trim_end().into() }, how)
}

#[derive(Debug, PartialEq)]
pub(super) enum Next {
    /// What it said is what there is.
    Over,
    /// It is over with this missing, whatever it said.
    Short(String),
    /// Another round, with these words, after so many seconds. `fresh` when its session is not there to go on with.
    Again { words: String, wait: u64, fresh: bool, why: Pause },
}
/// What the wait before a round is for, which is what the user reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pause { None, Fall, Quota }

#[derive(Clone, Debug, Default)]
pub(super) struct Pursuit { goal: String, check: String, /** When its time is over, in seconds since 1970. */ until: f64, pub rounds: u32, falls: u32, idle: u32, same: u32, last: String }

impl Pursuit {
    pub fn new(goal: &str, check: &str, until: f64) -> Pursuit { Pursuit { goal: goal.into(), check: check.into(), until, ..Pursuit::default() } }
    /// Its client ended. `resumes` when it can go on in the same session, `relief` when another house can take it over, and
    /// `check` runs the command: nothing when it ends well, or the end of what it said.
    pub fn next(&mut self, end: &End, resumes: bool, relief: bool, check: &mut dyn FnMut(&str) -> Done<Option<String>>) -> Next {
        if end.stopped { return Next::Over; }
        let time = now();
        if end.halted() {
            // With another house at hand it goes there, and nobody waits.
            return match end.quota.flatten() {
                Some(back) if !relief && back > time && back + SLACK < self.until => self.again("Volvió la cuota. Mira en qué quedó lo que hacías antes de repetir nada.", (back - time + SLACK) as u64, !resumes || end.session.is_none(), Pause::Quota),
                _ => Next::Over,
            };
        }
        if end.lost { return self.again("La sesión en la que trabajabas se perdió.", 0, true, Pause::None); }
        if !end.ok || end.text.trim().is_empty() {
            // Without its session it would begin again, and could make the same changes twice.
            let Some(wait) = FALLS.get(self.falls as usize).copied().filter(|w| resumes && end.session.is_some() && time + (*w as f64) < self.until) else { return Next::Over };
            self.falls += 1;
            return self.again("Se cortó a mitad de una vuelta. Mira en qué quedó lo que hacías antes de repetir nada.", wait, false, Pause::Fall);
        }
        self.falls = 0;
        let (missing, seen, told) = match ending(&end.text).1 {
            How::Blocked(_) => return Next::Over,
            How::Short(why) => (why.clone(), why.clone(), format!("Dijiste que falta: {why}.")),
            How::Unsaid if self.goal.is_empty() && self.check.is_empty() => return Next::Over,
            How::Unsaid => (t!("no dijo si lo cumplió").to_owned(), end.text.clone(), "No dijiste cómo terminó tu parte.".to_owned()),
            How::Whole if self.check.is_empty() => return Next::Over,
            How::Whole => match check(&self.check) {
                Ok(None) => return Next::Over,
                Ok(Some(said)) => (tf!("`{}` no pasa", self.check), said.clone(), format!("Dijiste que estaba completo, pero `{}` falla:\n```\n{said}\n```", self.check)),
                Err(why) => return Next::Short(why.lines().next().unwrap_or_default().to_owned()),
            },
        };
        self.idle = if end.steps.iter().any(|s| s.makes()) { 0 } else { self.idle + 1 };
        self.same = if seen == self.last { self.same + 1 } else { 1 };
        self.last = seen;
        if self.idle >= STUCK.0 || self.same >= STUCK.1 { return Next::Short(tf!("{missing} (dejó de avanzar)", missing = missing)); }
        if time >= self.until { return Next::Short(tf!("{missing} (se acabó su tiempo)", missing = missing)); }
        if self.goal.is_empty() && self.check.is_empty() && self.rounds >= PLAIN { return Next::Over; }
        self.again(&told, 0, !resumes || end.session.is_none(), Pause::None)
    }
    fn again(&mut self, told: &str, wait: u64, fresh: bool, why: Pause) -> Next {
        self.rounds += 1;
        let aim = if self.goal.is_empty() { "Sigue con tu parte hasta terminarla.".into() } else { format!("Sigue hasta que sea verdad esto: «{}».", self.goal) };
        Next::Again { wait, fresh, why, words: format!("{told}\n\n{aim} No repitas lo que ya está hecho y, si un camino no sale, prueba otro. Al acabar entrega el informe entero de tu parte, también con lo de las vueltas anteriores, y la línea RESULTADO.") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Kind, Step};
    fn at_it(goal: &str, check: &str) -> Pursuit { Pursuit::new(goal, check, now() + 3_600.0) }
    fn end(text: &str) -> End { End { ok: true, text: text.into(), session: Some("s".into()), steps: vec![Step { kind: Kind::Command, tool: "bash".into(), ..Step::default() }], ..End::default() } }
    fn round(p: &mut Pursuit, e: &End) -> Next { p.next(e, true, false, &mut |_| Ok(None)) }
    fn goes_on(next: Next) -> (String, u64, bool) { match next { Next::Again { words, wait, fresh, .. } => (words, wait, fresh), other => panic!("{other:?}") } }

    #[test]
    fn goes_on_until_it_is_whole() {
        let mut p = at_it("las pruebas pasan", "");
        for n in 0..30 { assert!(goes_on(round(&mut p, &end(&format!("Voy\nRESULTADO: parcial: faltan {n}")))).0.contains("las pruebas pasan")); }
        assert_eq!((round(&mut p, &end("Ya\nRESULTADO: completo")), p.rounds), (Next::Over, 30));
        assert_eq!(round(&mut p, &end("No puedo\nRESULTADO: bloqueado: la clave")), Next::Over);
        // With a goal, an answer that does not say how it went is not the end of it. Without one it is, as always.
        assert!(goes_on(round(&mut p, &end("Creo que ya"))).0.contains("No dijiste"));
        assert_eq!(round(&mut at_it("", ""), &end("Creo que ya")), Next::Over);
    }
    #[test]
    fn its_word_is_not_enough_with_a_check() {
        let mut p = at_it("", "cargo test");
        let mut said = vec![Ok(None), Ok(Some("2 failed".to_owned()))];
        let next = p.next(&end("Ya\nRESULTADO: completo"), true, false, &mut |c| { assert_eq!(c, "cargo test"); said.pop().unwrap() });
        assert!(goes_on(next).0.contains("2 failed"));
        assert_eq!(p.next(&end("Ya\nRESULTADO: completo"), true, false, &mut |_| said.pop().unwrap()), Next::Over);
    }
    #[test]
    fn it_does_not_go_round_for_ever() {
        let mut p = at_it("x", "");
        let same = end("Nada\nRESULTADO: parcial: lo mismo");
        for _ in 0..5 { goes_on(round(&mut p, &same)); }
        assert!(matches!(round(&mut p, &same), Next::Short(why) if why.contains("lo mismo")));
        // Other words and nothing done is not moving either.
        let mut p = at_it("x", "");
        let idle = |n: usize| End { steps: vec![], ..end(&format!("Nada\nRESULTADO: parcial: {n}")) };
        for n in 0..2 { goes_on(round(&mut p, &idle(n))); }
        assert!(matches!(round(&mut p, &idle(2)), Next::Short(_)));
        let mut p = Pursuit { until: now() - 1.0, ..at_it("x", "") };
        assert!(matches!(round(&mut p, &end("Voy\nRESULTADO: parcial: algo")), Next::Short(why) if why.contains("algo")));
        let mut p = at_it("", "");
        for n in 0..4 { goes_on(round(&mut p, &end(&format!("Voy\nRESULTADO: parcial: {n}")))); }
        assert_eq!(round(&mut p, &end("Voy\nRESULTADO: parcial: 9")), Next::Over);
    }
    #[test]
    fn a_fall_is_not_the_end_but_many_are() {
        let mut p = at_it("x", "");
        let fell = End { ok: false, text: "se cortó".into(), ..end("") };
        assert_eq!([0; 3].map(|_| goes_on(round(&mut p, &fell)).1), FALLS);
        assert_eq!(round(&mut p, &fell), Next::Over);
        // A round that goes well forgets them, and one without a session is not begun again.
        goes_on(round(&mut p, &end("Voy\nRESULTADO: parcial: a")));
        goes_on(round(&mut p, &fell));
        assert_eq!(round(&mut p, &End { session: None, ..fell.clone() }), Next::Over);
        assert_eq!(p.next(&fell, false, false, &mut |_| Ok(None)), Next::Over);
        assert_eq!(round(&mut p, &End { stopped: true, ..fell }), Next::Over);
    }
    #[test]
    fn waits_for_its_quota_when_nobody_else_can() {
        let out = |back: Option<f64>| End { ok: false, quota: Some(back), ..end("") };
        let mut p = at_it("x", "");
        let (_, wait, fresh) = goes_on(round(&mut p, &out(Some(now() + 600.0))));
        assert!((600..=625).contains(&wait) && !fresh);
        assert_eq!(p.next(&out(Some(now() + 600.0)), true, true, &mut |_| Ok(None)), Next::Over);
        // It comes back after its time, already came back, or nobody knows.
        for back in [Some(now() + 9_000.0), Some(100.0), None] { assert_eq!(round(&mut p, &out(back)), Next::Over); }
        assert!(goes_on(p.next(&end("Voy\nRESULTADO: parcial: b"), false, false, &mut |_| Ok(None))).2);
    }
}
