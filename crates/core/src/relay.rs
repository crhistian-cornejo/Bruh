//! What a turn left unanswered when its client could not go on: out of quota, or with no session. A message counts as attended
//! when it gets an answer, not when the client reads it: one that was read a second before the quota ended is still owed. Whoever
//! comes next, of any client, is told all of it, so the user never writes anything twice.
use crate::model::{Item, Kind, Step};

/// The turns that were cut, one after another, until the message that comes now.
pub(crate) struct Left<'a> {
    /// Where they begin: what is before was answered, and is only history.
    pub from: usize,
    items: &'a [Item],
}
/// What the turn that goes on begins with, when the user wrote nothing himself.
pub(crate) const GO: &str = mark!("Sigue donde lo dejaste.");
/// What it is told when it was Bruh that ended half way.
pub(crate) const CUT: &str = "Bruh se cerró o falló a mitad del turno anterior y ahora lo retoma. Tu sesión puede tener ya parte de este trabajo: sigue desde ahí. Los comandos, ayudantes y servidores que estaban en marcha acabaron con él, así que mira cómo quedó todo, conserva lo que ya esté hecho y no repitas lo que tenga efectos fuera (enviar, publicar, pagar, borrar) sin comprobar antes si llegó a hacerse.";
/// Whether these words are the ones that hand the work to another model, and not the ones of a goal.
pub fn handed(text: &str) -> bool { crate::said_as(text, GO) }
/// How much of each thing is told.
const WORDS: usize = 24_000;
const NOTES: usize = 1_500;
const STEPS: usize = 40;

/// What is owed at the end of these items, which do not include the message that comes now.
pub(crate) fn left(items: &[Item]) -> Option<Left<'_>> {
    let mut from = items.len();
    while from > 0 && (items[from - 1].halted || items[from - 1].cut) {
        from = items[..from - 1].iter().rposition(|i| !i.mine && !i.part).map_or(0, |i| i + 1);
    }
    let all = Left { from, items: &items[from..] };
    // What was said with a connector stays with it: that is asked by who called.
    (all.said().next().is_some()).then_some(all)
}
impl<'a> Left<'a> {
    /// The messages of the user, in their order. One he sent again counts once.
    pub fn said(&self) -> impl Iterator<Item = &'a Item> + use<'a> {
        let items = self.items;
        items.iter().enumerate().filter(move |(n, i)| i.mine && !i.auto && !crate::said_as(&i.text, GO) && !items[n + 1..].iter().any(|later| later.mine && later.text == i.text && later.files == i.files && later.posts == i.posts)).map(|(_, i)| i)
    }
    pub fn first(&self) -> Option<&'a Item> { self.said().next() }
    pub fn files(&self) -> impl Iterator<Item = String> + use<'a> { self.said().flat_map(|i| i.files.iter().cloned()) }
    pub fn words(&self) -> String { self.said().map(|i| i.text.as_str()).collect::<Vec<_>>().join("\n\n") }
    /// Told to who goes on: what is owed, and what had been done, which it cannot know in any other way.
    pub fn told(&self) -> String {
        let owed: Vec<String> = self.said().enumerate().map(|(n, i)| {
            let posts = crate::social::prompt_block(&i.posts);
            let combined = match (posts.is_empty(), i.text.trim().is_empty()) {
                (true, _) => i.text.clone(),
                (false, true) => posts,
                (false, false) => format!("{posts}\n\n{}", i.text),
            };
            format!("{}. {}", n + 1, cut(&combined, WORDS))
        }).collect();
        let last = self.items.last();
        let why = if last.is_some_and(|i| i.cut) { CUT } else if last.is_some_and(|i| i.stopped) { "El usuario detuvo el turno anterior a medias y ahora quiere que tú sigas con él." } else { "El turno anterior se cortó a medias porque su modelo se quedó sin cuota o sin sesión, y ahora sigues tú." };
        let all = format!("{why} Estos mensajes del usuario siguen sin respuesta final, en su orden:\n{}\n\nAtiéndelos todos sin pedirle que los repita. El último pudo llegar justo al cortarse, sin que nadie lo empezara.", owed.join("\n\n"));
        let did = self.did();
        if did.is_empty() { all } else { format!("{all}\n\n{did}") }
    }
    /// Only what had been said and done, for who is told the task apart.
    pub fn did(&self) -> String {
        // The line that only says it was stopped is not something it had told.
        let bare = |i: &Item| [mark!("Detenido."), mark!("Tarea cancelada.")].into_iter().any(|line| crate::said_as(&i.text, line));
        did(self.items.iter().filter(|i| i.part || i.stopped && !i.mine && !bare(i)).map(|i| i.text.as_str()), self.items.iter().filter(|i| !i.mine).flat_map(|i| &i.steps))
    }
}
/// The text of a piece, no longer than that.
fn cut(text: &str, most: usize) -> String { let mut all: String = text.chars().take(most).collect(); if text.chars().count() > most { all.push('…'); } all }
/// What one had said and done until it left it, for whoever takes it. Empty when there was nothing yet.
pub(crate) fn did<'a>(said: impl Iterator<Item = &'a str>, done: impl Iterator<Item = &'a Step>) -> String {
    let notes: Vec<String> = said.map(str::trim).filter(|t| !t.is_empty()).map(|t| cut(t, NOTES)).collect();
    let mut steps: Vec<String> = vec![];
    for s in done.filter(|s| !matches!(s.kind, Kind::Note | Kind::Thinking) && !s.title.trim().is_empty()) {
        let line = format!("- {}{}", cut(s.title.trim(), 160), if s.failed { " (falló)" } else { "" });
        if steps.last() != Some(&line) { steps.push(line); }
    }
    let mut all = vec![];
    if !notes.is_empty() { all.push(format!("Lo que se le había contado antes del corte:\n{}", notes.join("\n\n"))); }
    if !steps.is_empty() { all.push(format!("Los últimos pasos que se dieron:\n{}", steps[steps.len().saturating_sub(STEPS)..].join("\n"))); }
    if !all.is_empty() { all.push("Mira cómo quedó el trabajo antes de seguir: conserva lo que ya esté hecho y no lo repitas.".into()); }
    all.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn halted() -> Item { Item { halted: true, ..Item::note("Sin cuota.", true) } }
    fn part(text: &str, step: &str) -> Item { Item { part: true, steps: vec![Step { title: step.into(), kind: Kind::Command, ..Step::default() }], ..Item::note(text, false) } }
    /// The conversation where it was found: read at the last second, and nobody answered.
    #[test]
    fn what_was_read_and_not_answered_is_still_owed() {
        let all = [Item::mine("hola"), Item::note("Hola.", false), Item::mine("mejora el chat"), part("Voy por la mitad.", "cargo test"), Item { steered: true, ..Item::mine("y crea los gif") }, halted()];
        let l = left(&all).unwrap();
        assert_eq!((l.from, l.words()), (2, "mejora el chat\n\ny crea los gif".to_owned()));
        let told = l.told();
        for one in ["1. mejora el chat", "2. y crea los gif", "Voy por la mitad.", "- cargo test"] { assert!(told.contains(one), "{told}"); }
        assert!(!told.contains("hola"));
    }
    /// Stopped is not owed until the user wants it to go on, and then what it had said and done is told.
    #[test]
    fn what_was_stopped_is_told_when_it_goes_on() {
        let mut all = vec![Item::mine("mejora el chat"), Item { stopped: true, steps: vec![Step { title: "Editó chat.rs".into(), kind: Kind::Edit, ..Step::default() }], ..Item::note("Voy por el campo.", true) }];
        assert!(left(&all).is_none());
        all[1].halted = true;
        let told = left(&all).unwrap().told();
        for one in ["El usuario detuvo", "1. mejora el chat", "Voy por el campo.", "- Editó chat.rs"] { assert!(told.contains(one), "{told}"); }
        all[1].text = "Detenido.".into();
        assert!(!left(&all).unwrap().did().contains("Detenido."));
    }
    #[test]
    fn an_answer_settles_it_and_several_cuts_add_up() {
        assert!(left(&[]).is_none() && left(&[Item::mine("a"), Item::note("b", false)]).is_none());
        assert!(left(&[Item::mine("a"), Item::note("falló la red", true)]).is_none(), "otro fallo se cuenta como siempre");
        assert!(left(&[Item::mine("a"), halted(), Item::mine("b"), Item::note("listo", false)]).is_none());
        let again = [Item::mine("a"), halted(), Item::mine("b"), halted(), Item::mine("a"), halted()];
        assert_eq!(left(&again).unwrap().words(), "b\n\na", "lo reenviado cuenta una vez");
    }
}
