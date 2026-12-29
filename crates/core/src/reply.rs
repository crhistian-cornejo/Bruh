//! Answering a certain message and reacting to it, as people do in a chat, for both sides. The user does it by hand; a model, of
//! any client, with two marks at the start of what it says, which are read here and never seen.
use crate::model::Item;
use serde::{Deserialize, Serialize};

/// What a message answers: a piece of another one. `to` is empty when that message is gone.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reply { pub to: String, pub author: String, pub text: String }
/// An emoji on a message. Without a name it is the user's. `told` once the model knows of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reaction { pub by: String, pub emoji: String, pub told: bool }
/// The ones at hand.
pub const EMOJI: [&str; 6] = ["👍", "❤️", "😂", "😮", "🎉", "👀"];

const CITE: (&str, &str) = ("<responde>", "</responde>");
const REACT: (&str, &str) = ("<reacciona>", "</reacciona>");
/// What a model is told of it, once.
pub const HINT: &str = "Este chat funciona como una mensajería: puedes responder a un mensaje concreto y reaccionar. Si contestas a algo puntual que dijo el usuario, empieza la respuesta con <responde>un trozo literal y corto de su mensaje</responde>. Si encaja con el tono, reacciona a su último mensaje con <reacciona>un emoji</reacciona>, también al principio; para un simple gracias puede bastar solo la reacción. Úsalos con naturalidad y solo cuando aporten: casi siempre se contesta sin nada de eso. Son invisibles para el usuario, no los menciones.";

/// What a model put before its words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks { pub cite: String, pub emoji: String }
impl Marks {
    pub fn is_empty(&self) -> bool { self.cite.is_empty() && self.emoji.is_empty() }
    /// What is missing here is taken from the other.
    pub fn or(self, other: Marks) -> Marks { Marks { cite: if self.cite.is_empty() { other.cite } else { self.cite }, emoji: if self.emoji.is_empty() { other.emoji } else { self.emoji } } }
}
/// One emoji, and nothing a sentence could be made of.
pub fn emoji(text: &str) -> Option<String> {
    let t = text.trim();
    let drawn = |c: char| matches!(c as u32, 0x203C..=0x3299 | 0x1F000..=0x1FAFF);
    let keycap = t.contains('\u{20E3}');
    let ok_ascii = |c: char| !(c.is_alphanumeric() && c.is_ascii()) || (keycap && c.is_ascii_digit());
    (t.chars().any(drawn) && t.chars().count() <= 8 && t.chars().all(|c| ok_ascii(c) && !c.is_whitespace())).then(|| t.to_owned())
}
/// The marks at the start and the rest. Only there: further on they may be code or an example. While it is being written, a
/// mark that has not closed is held back, so that it is never seen half done.
pub fn read(text: &str, writing: bool) -> (Marks, &str) {
    let (mut marks, mut rest) = (Marks::default(), text);
    loop {
        let next = rest.trim_start();
        let Some((open, close)) = [CITE, REACT].into_iter().find(|m| next.starts_with(m.0)) else {
            // Only the beginning of a mark has come out.
            if writing && !next.is_empty() && [CITE, REACT].iter().any(|m| m.0.starts_with(next)) { return (marks, ""); }
            return (marks, if rest.len() == text.len() { text } else { next });
        };
        let inside = &next[open.len()..];
        let Some((said, after)) = inside.split_once(close) else { return if writing { (marks, "") } else { (marks, inside) } };
        if open == CITE.0 { marks.cite = said.trim().to_owned(); } else if let Some(e) = emoji(said) { marks.emoji = e; }
        rest = after;
    }
}
/// Strips marks at the start of any paragraph or line outside fenced code blocks, so multi-step answers that add
/// `<reacciona>` or `<responde>` after tool calls or progress updates never leak raw tags.
pub fn strip(text: &str, writing: bool) -> (Marks, String) {
    let (mut marks, mut out) = (Marks::default(), String::with_capacity(text.len()));
    let (mut pos, mut fence) = (0usize, None::<(char, usize)>);
    let mut stripped_trailing = false;
    while pos < text.len() {
        let slice = &text[pos..];
        let line_end = slice.find('\n').map_or(slice.len(), |i| i + 1);
        let line = &slice[..line_end];
        let trimmed = line.trim_start();
        if let Some((ch, len)) = fence {
            out.push_str(line);
            pos += line_end;
            let run = trimmed.chars().take_while(|&c| c == ch).count();
            if run >= len && trimmed[run..].trim().is_empty() { fence = None; }
            stripped_trailing = false;
            continue;
        }
        if let Some(ch) = trimmed.chars().next().filter(|&c| c == '`' || c == '~') {
            let run = trimmed.chars().take_while(|&c| c == ch).count();
            if run >= 3 {
                fence = Some((ch, run));
                out.push_str(line);
                pos += line_end;
                stripped_trailing = false;
                continue;
            }
        }
        let starts_mark = [CITE, REACT].iter().any(|m| trimmed.starts_with(m.0))
            || (writing && !trimmed.is_empty() && line_end == slice.len() && [CITE, REACT].iter().any(|m| m.0.starts_with(trimmed)));
        if starts_mark {
            let (found, rest) = read(slice, writing);
            marks = marks.or(found);
            let consumed = slice.len() - rest.len();
            if consumed > 0 {
                if out.trim().is_empty() { out.clear(); }
                pos += consumed;
                stripped_trailing = true;
                continue;
            }
        }
        out.push_str(line);
        pos += line_end;
        stripped_trailing = false;
    }
    if stripped_trailing {
        let keep = out.trim_end().len();
        out.truncate(keep);
    }
    (marks, out)
}

/// Words alone, to look for a piece in a message whatever its spaces and marks are.
fn bare(text: &str) -> String { text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }
/// Which message a piece is from, the newest first. A piece nobody said is of nobody.
pub fn source<'a>(items: &'a [Item], piece: &str, of: impl Fn(&Item) -> bool) -> Option<(usize, &'a Item)> {
    let piece: String = bare(piece).chars().take(160).collect();
    if piece.is_empty() { return None; }
    items.iter().enumerate().rev().find(|(_, i)| of(i) && bare(&i.text).contains(&piece))
}
/// Puts on the last message of the user the reaction of `by`, and says what its own message answers.
pub fn settle(items: &mut [Item], marks: &Marks, by: &str) -> Option<Reply> {
    if !marks.emoji.is_empty() { if let Some(i) = items.iter_mut().rev().find(|i| i.mine && !i.auto) { react(i, by, &marks.emoji, false); } }
    // Only what was really said is quoted.
    let (_, from) = source(items, &marks.cite, |i| i.mine)?;
    Some(Reply { to: from.id.clone(), author: "Tú".into(), text: marks.cite.chars().take(600).collect() })
}
/// One each: another emoji takes the place of the one before, and the same one again takes it away.
pub fn react(item: &mut Item, by: &str, emoji: &str, toggle: bool) {
    let had = item.reactions.iter().position(|r| r.by == by);
    let same = had.is_some_and(|at| item.reactions[at].emoji == emoji);
    if same && !toggle { return; }
    if let Some(at) = had { item.reactions.remove(at); }
    if !same { item.reactions.push(Reaction { by: by.into(), emoji: emoji.into(), told: false }); }
}
/// What the user reacted with since the last message, told once with the next one.
pub fn news(items: &mut [Item]) -> Option<String> {
    let mut said = Vec::new();
    for i in items.iter_mut().filter(|i| !i.mine) {
        for r in i.reactions.iter_mut().filter(|r| r.by.is_empty() && !r.told) {
            r.told = true;
            let flat = i.text.split_whitespace().collect::<Vec<_>>().join(" ");
            let head: String = flat.chars().take(120).collect();
            said.push(format!("{} a «{head}{}»", r.emoji, if flat.chars().count() > 120 { "…" } else { "" }));
        }
    }
    (!said.is_empty()).then(|| format!("El usuario reaccionó a lo que dijiste: {}.", said.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_marks_come_off_and_the_words_stay() {
        let (m, rest) = read("<responde>el iPhone 17e</responde>\n<reacciona>👍</reacciona>\n\nSigue apagado.", false);
        assert_eq!((m.cite.as_str(), m.emoji.as_str(), rest), ("el iPhone 17e", "👍", "Sigue apagado."));
        assert_eq!(read("  hola <reacciona>👍</reacciona>", false), (Marks::default(), "  hola <reacciona>👍</reacciona>"));
        assert_eq!(read("<reacciona>ok</reacciona>Hola", false), (Marks::default(), "Hola"));
        assert_eq!(read("<responde>sin cerrar", false).1, "sin cerrar");
    }
    #[test]
    fn half_a_mark_is_never_seen() {
        for half in ["<", "<resp", "<responde>el iPh", "<reacciona>👍</reac"] { assert_eq!(read(half, true).1, "", "{half}"); }
        assert_eq!(read("<b>negrita", true).1, "<b>negrita");
        assert_eq!(read("<reacciona>👍</reacciona>\nHe", true).1, "He");
    }
    #[test]
    fn an_emoji_and_nothing_else() {
        for good in ["👍", "❤️", " 🎉 ", "👨‍👩‍👧"] { assert!(emoji(good).is_some(), "{good}"); }
        for bad in ["", "ok", "👍 bien", "1", "👍👍👍👍👍👍👍👍👍"] { assert!(emoji(bad).is_none(), "{bad}"); }
    }
    #[test]
    fn answers_what_was_said_and_reacts_to_the_last() {
        let mut all = vec![Item::mine("¿Está **encendido** el iPhone 17e?"), Item::note("Sí.", false), Item::mine("gracias")];
        let r = settle(&mut all, &Marks { cite: "está encendido el iPhone".into(), emoji: "🎉".into() }, "Grok").unwrap();
        assert_eq!((r.to.as_str(), r.author.as_str()), (all[0].id.as_str(), "Tú"));
        assert_eq!(all[2].reactions, [Reaction { by: "Grok".into(), emoji: "🎉".into(), told: false }]);
        assert!(settle(&mut all, &Marks { cite: "esto no lo dijo nadie".into(), emoji: String::new() }, "Grok").is_none());
    }
    #[test]
    fn marks_after_progress_paragraphs_are_stripped_and_code_blocks_stay() {
        let (m, clean) = strip("Voy a compilar.\n\n<reacciona>🚀</reacciona>Ya quedó lista.", false);
        assert_eq!((m.emoji.as_str(), clean.as_str()), ("🚀", "Voy a compilar.\n\nYa quedó lista."));
        let (m, clean) = strip("Paso 1.\n\n<responde>reinstala</responde>\n<reacciona>🎉</reacciona>\n\nHecho.", false);
        assert_eq!((m.cite.as_str(), m.emoji.as_str(), clean.as_str()), ("reinstala", "🎉", "Paso 1.\n\nHecho."));
        // Half-written mark on a later paragraph stays hidden while streaming.
        assert_eq!(strip("Paso 1.\n\n<reacciona>🚀</reac", true).1, "Paso 1.");
        assert_eq!(strip("Paso 1.\n\n<re", true).1, "Paso 1.");
        // Code examples inside fences are never touched.
        let code = "Ejemplo:\n```\n<reacciona>🚀</reacciona>\n```";
        assert_eq!(strip(code, false), (Marks::default(), code.to_owned()));
        // Multi-codepoint ZWJ emoji with skin tone and keycap emoji.
        for good in ["👩🏽\u{200d}💻", "1️⃣", "🚀"] { assert!(emoji(good).is_some(), "{good}"); }
    }
    #[test]
    fn the_user_reacts_and_it_is_told_once() {
        let mut all = vec![Item::note("Las pruebas pasan.", false)];
        react(&mut all[0], "", "👍", true);
        react(&mut all[0], "", "🎉", true);
        assert_eq!(news(&mut all).unwrap(), "El usuario reaccionó a lo que dijiste: 🎉 a «Las pruebas pasan.».");
        assert!(news(&mut all).is_none());
        react(&mut all[0], "", "🎉", true);
        assert!(all[0].reactions.is_empty());
    }
}
