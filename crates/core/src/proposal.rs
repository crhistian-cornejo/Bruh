//! The plan a model hands in when it may only plan. Claude and Grok have a tool for it, and whoever has none writes it between
//! two marks. An answer that only says what it is about to do is not a plan, and nothing is offered to be applied.

const OPEN: &str = "<plan>";
const CLOSE: &str = "</plan>";

/// What the models are told while the user is in «Plan».
pub const HINT: &str = "Solo planifica: lee lo necesario y no cambies nada.
1. Si hay decisiones que son del usuario (alcance, comportamiento, diseño, entre dos caminos con consecuencias distintas), pregúntaselas antes de escribir el plan, con opciones concretas y la que recomiendas primero. Usa tu herramienta de preguntas; si no tienes, termina el turno con un bloque ask y sin plan. No preguntes lo que puedas averiguar leyendo, ni si el plan le parece bien: eso se lo pregunta Bruh.
2. Con todo claro, entrega el plan completo en este mismo turno con tu herramienta de salir del modo plan (ExitPlanMode o exit_plan_mode). Si no la tienes, escríbelo en tu respuesta entre una línea <plan> y otra </plan>. No termines diciendo que vas a hacerlo.
El plan va en Markdown y en el idioma del usuario: un título, qué va a cambiar para él en una o dos frases, los pasos numerados con sus archivos, cómo lo comprobarás y los riesgos si los hay. No apliques nada hasta que lo acepte.";

/// The marks count only at the start of a line: in the middle of a sentence they are being talked about.
fn mark(text: &str, mark: &str, from: usize) -> Option<usize> {
    text[from..].match_indices(mark).map(|(i, _)| from + i).find(|i| text[..*i].rsplit('\n').next().is_none_or(|l| l.trim().is_empty()))
}
/// What it said and the plan it wrote between the marks. One that was not closed goes to the end.
pub fn cut(text: &str) -> (String, String) {
    let Some(start) = mark(text, OPEN, 0) else { return (text.to_owned(), String::new()) };
    let inside = start + OPEN.len();
    let (end, after) = match text[inside..].rfind(CLOSE) { Some(i) => (inside + i, inside + i + CLOSE.len()), None => (text.len(), text.len()) };
    (joined(text[..start].trim(), text[after..].trim()), text[inside..end].trim().to_owned())
}
/// The same while it is being written: its words, without the marks or the piece of one that is coming.
pub fn open(text: &str) -> String {
    let mut all = text.to_owned();
    for one in [CLOSE, OPEN] { while let Some(i) = mark(&all, one, 0) { all.replace_range(i..i + one.len(), ""); } }
    if let Some(i) = all.rfind('<') && (all.len() - i > 1) && (OPEN.starts_with(&all[i..]) || CLOSE.starts_with(&all[i..])) { all.truncate(i); }
    all
}
pub fn joined(one: &str, other: &str) -> String { match (one.is_empty(), other.is_empty()) { (true, _) => other.into(), (_, true) => one.into(), _ => format!("{one}\n\n{other}") } }
/// Whether words with no marks are a plan all the same: a small model writes its steps and forgets the rest.
pub fn looks(text: &str) -> bool {
    let steps = text.lines().filter(|l| {
        let l = l.trim_start().trim_start_matches(['#', '*', ' ']);
        let digits = l.bytes().take_while(u8::is_ascii_digit).count();
        (1..=2).contains(&digits) && l[digits..].starts_with(['.', ')'])
    }).count();
    steps >= 2 && !text.contains("```ask")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_plan_is_told_from_what_is_said() {
        assert_eq!(cut("Miré el menú.\n\n<plan>\n# Menú\n1. a\n```rust\nx\n```\n</plan>\nListo."), ("Miré el menú.\n\nListo.".into(), "# Menú\n1. a\n```rust\nx\n```".into()));
        assert_eq!(cut("<plan>\n1. a"), (String::new(), "1. a".into()));
        assert_eq!(cut("Pon <plan> en medio").1, "");
        assert_eq!(cut("Voy a leer el código y con eso dejar un plan."), ("Voy a leer el código y con eso dejar un plan.".into(), String::new()));
    }
    #[test]
    fn the_marks_are_not_seen_while_it_writes() {
        assert_eq!(open("Hola\n<pla"), "Hola\n");
        assert_eq!(open("Hola\n<plan>\n1. a\n</plan>"), "Hola\n\n1. a\n");
        assert_eq!(open("si a < b"), "si a < b");
    }
    #[test]
    fn steps_without_marks_are_a_plan_and_an_announcement_is_not() {
        assert!(looks("Haría esto:\n1. Uno\n2) Dos") && looks("## 1. Uno\n\n**2. Dos**"));
        assert!(!looks("Voy a leer cómo Bruh crea chats, y con eso dejar un plan concreto, sin tocar código.") && !looks("1. Una\n2. Dos\n```ask\n{}\n```"));
    }
}
