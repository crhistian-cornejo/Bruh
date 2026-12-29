//! The documents of a conversation, wherever they came from: attached, downloaded, made or cited. They are offered again with «@»,
//! to put one over the field without looking for it, and the ones an answer names stand there without a link.
use crate::{cards::Cited, room::Room};
use bruh_core::outputs;
use bruh_papers::{fold::Folded, scholar::Work};
use gpui::{prelude::*, *};
use std::{path::{Path, PathBuf}, rc::Rc};

#[derive(Clone, Debug, PartialEq)]
pub struct Doc { pub path: PathBuf, pub name: String }
type Mark = (Option<String>, usize, usize, usize);
#[derive(Default)]
pub struct State {
    mark: Option<Mark>, docs: Rc<Vec<Doc>>,
    /// The answer that was looked at with the documents there were, and the ones it names.
    read: Option<(String, usize, usize)>, named: Vec<PathBuf>,
}

/// What is read as a document: neither a picture nor a piece of code.
fn is_document(path: &Path) -> bool { outputs::is_result(path) && !outputs::in_chat(path) && bruh_papers::kind(path).is_some() }

/// The ones of the conversation in sight, the newest first. The disk is only asked when something of it changed.
pub fn documents(room: &mut Room) -> Rc<Vec<Doc>> {
    let beside = room.parts.outputs.files();
    let mark = room.chat.as_ref().map_or((0, 0), |id| room.desk.read(|s| s.chat(id).map_or((0, 0), |c| (c.items.len(), c.items.last().map_or(0, |i| i.text.len() + i.files.len())))));
    let mark = Some((room.chat.clone(), mark.0, mark.1, beside.len()));
    if room.parts.typing.hand.mark == mark { return room.parts.typing.hand.docs.clone(); }
    let mut all: Vec<PathBuf> = room.chat.as_ref().map(|id| room.desk.read(|s| s.chat(id).map(|c| c.items.iter().rev().flat_map(|i| {
        let linked = i.text.split("](file://").skip(1).filter_map(|p| crate::outputs::find::place(p.split_once(')')?.0)).map(|p| p.0);
        i.files.iter().map(PathBuf::from).chain(linked).collect::<Vec<_>>()
    }).collect()).unwrap_or_default())).unwrap_or_default();
    all.extend(beside);
    let docs = Rc::new(gather(all));
    let s = &mut room.parts.typing.hand;
    (s.mark, s.docs) = (mark, docs.clone());
    docs
}
/// Each once. One that was attached again is a copy of the same: it has its name and its weight.
fn gather(all: Vec<PathBuf>) -> Vec<Doc> {
    let mut seen = std::collections::HashSet::new();
    all.into_iter().filter(|p| is_document(p)).filter_map(|path| {
        let name = path.file_name()?.to_string_lossy().into_owned();
        let size = std::fs::metadata(&path).ok().filter(|m| m.is_file())?.len();
        seen.insert((name.clone(), size)).then_some(Doc { path, name })
    }).collect()
}
/// Puts one over the field. It is already of the conversation, so no other copy of it is made.
pub fn put(room: &mut Room, path: &Path, window: &mut Window, cx: &mut Context<Room>) {
    let said = path.to_string_lossy().into_owned();
    if !room.files.contains(&said) {
        if room.files.len() + room.parts.typing.coming.len() >= 10 { room.notice = Some(t!("Puedes adjuntar hasta 10 archivos.").into()); } else { room.files.push(said); }
    }
    room.fields.text.update(cx, |f, cx| f.focus(window, cx));
    cx.notify();
}

/// The documents the answer names without a link to a place of them. `cited` are the ones that have one.
pub fn mentioned(room: &mut Room, answer: &str, cited: &[Cited]) -> Vec<Cited> {
    let docs = documents(room);
    if docs.is_empty() || answer.is_empty() { return vec![]; }
    let Some(chat) = room.chat.clone() else { return vec![] };
    let long = room.desk.read(|s| s.chat(&chat).and_then(|c| c.items.last()).map_or(0, |i| i.text.len()));
    let read = Some((answer.to_owned(), long, docs.len()));
    if room.parts.typing.hand.read != read {
        let text = room.desk.read(|s| s.chat(&chat).and_then(|c| c.items.last()).map(|i| i.text.clone())).unwrap_or_default();
        let works = if docs.iter().any(|d| d.name.ends_with(".pdf")) { crate::scholar::works(&room.desk.home) } else { vec![] };
        let s = &mut room.parts.typing.hand;
        (s.read, s.named) = (read, named(&text, &docs, &works));
    }
    room.parts.typing.hand.named.iter().map(|p| p.to_string_lossy().into_owned()).filter(|p| !cited.iter().any(|c| c.path == *p)).map(|path| Cited { url: address(&path), path, places: 0, wrong: 0 }).collect()
}
/// As a link of an answer would say it.
fn address(path: &str) -> String {
    let path = path.replace('\\', "/").replace('%', "%25").replace(' ', "%20").replace('#', "%23").replace('(', "%28").replace(')', "%29");
    format!("file://{}{path}", if path.starts_with('/') { "" } else { "/" })
}

/// Whether a piece of a text is a word by itself where it is.
fn alone(text: &str, at: usize, len: usize) -> bool { !text[..at].chars().next_back().is_some_and(char::is_alphanumeric) && !text[at + len..].chars().next().is_some_and(char::is_alphanumeric) }
fn says(text: &str, what: &str) -> bool { !what.is_empty() && text.match_indices(what).any(|(at, _)| alone(text, at, what.len())) }
/// A surname with that year close after it: «Dettmers et al. (2023)».
fn dated(text: &str, who: &str, year: &str) -> bool {
    who.chars().count() > 1 && text.match_indices(who).any(|(at, _)| alone(text, at, who.len()) && {
        let after = &text[at + who.len()..];
        let near = after.char_indices().nth(60).map_or(after, |(end, _)| &after[..end]);
        says(near, year)
    })
}
/// Words that only a title would have, as «QLoRA»: capitals and small letters mixed.
fn odd(stem: &str) -> Vec<&str> {
    stem.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 4 && w.chars().filter(|c| c.is_uppercase()).count() >= 2 && w.chars().any(char::is_lowercase)).collect()
}
/// What the name of a downloaded paper says of it: «Dettmers (2023) - QLoRA…» (`scholar::file_name`).
fn parted(stem: &str) -> Option<(&str, &str, &str)> {
    let (who, rest) = stem.split_once(" (")?;
    let (year, title) = rest.split_once(") - ")?;
    (year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit())).then_some((who, year, title))
}
/// The documents a text names, in their order: by the name of the file, and a paper also by its title, its DOI, its number in arXiv, or
/// its author and year. A name that is a common word, as «informe», only counts with its extension.
fn named(text: &str, docs: &[Doc], works: &[Work]) -> Vec<PathBuf> {
    let fold = |t: &str| Folded::new(t).text;
    let low = fold(text);
    // An author and a year are of one another only in the same line.
    let lines: Vec<String> = text.lines().map(fold).collect();
    let stem = |d: &Doc| Path::new(&d.name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    // A word of two of them says nothing of either.
    let words: Vec<String> = docs.iter().map(stem).collect();
    let shared = |w: &str| words.iter().filter(|s| says(s, w)).count() > 1;
    docs.iter().zip(&words).filter(|(d, stem)| {
        if says(&low, &fold(&d.name)) { return true; }
        let own = fold(stem);
        if own.chars().count() >= 5 && own.chars().any(|c| !c.is_alphabetic()) && says(&low, &own) { return true; }
        if odd(stem).iter().any(|w| says(text, w) && !shared(w)) { return true; }
        // The second copy of a paper has a number after its name.
        let bare = stem.rsplit_once(" (").filter(|(_, n)| n.strip_suffix(')').is_some_and(|n| n.len() < 3 && n.bytes().all(|b| b.is_ascii_digit()))).map_or(stem.as_str(), |s| s.0);
        if let Some((who, year, title)) = parted(bare) { let title = fold(title); if lines.iter().any(|l| dated(l, &fold(who), year)) || title.chars().count() > 12 && low.contains(&title) { return true; } }
        works.iter().filter(|w| bruh_papers::scholar::file_name(w).strip_suffix(".pdf") == Some(bare)).any(|w| {
            let title = fold(&w.title);
            title.chars().count() > 12 && low.contains(&title) || !w.doi.is_empty() && low.contains(&w.doi.to_lowercase()) || !w.arxiv.is_empty() && low.contains(&w.arxiv.to_lowercase())
        })
    }).map(|(d, _)| d.path.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::{Doc, address, named, odd};
    use bruh_papers::scholar::{Author, Work, file_name};
    fn doc(name: &str) -> Doc { Doc { path: format!("/d/{name}").into(), name: name.into() } }
    fn found(text: &str, names: &[&str], works: &[Work]) -> Vec<String> { named(text, &names.iter().map(|n| doc(n)).collect::<Vec<_>>(), works).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect() }

    #[test]
    fn a_document_is_known_by_its_name() {
        let all = ["informe.pdf", "Ventas 2026.xlsx", "02 - QLoRA - Artículo.pdf", "01 - LoRA - Artículo.pdf"];
        assert_eq!(found("El informe dice que las ventas suben.", &all, &[]), [""; 0], "common words name nothing");
        assert_eq!(found("Está en `informe.pdf`, y en ventas 2026.", &all, &[]), ["informe.pdf", "Ventas 2026.xlsx"]);
        assert_eq!(found("Después de QLoRA seguiría con otro.", &all, &[]), ["02 - QLoRA - Artículo.pdf"], "and not the one whose name it holds");
        assert_eq!(found("mi-informe.pdfx", &["informe.pdf"], &[]), [""; 0]);
        assert_eq!(found("Los LLMs y QLoRA", &["QLoRA.pdf", "Guía de QLoRA.pdf"], &[]), [""; 0], "what two of them share says neither");
        assert_eq!(odd("Manual de R para MacBook LLMs PDF"), ["MacBook", "LLMs"]);
    }
    #[test]
    fn a_paper_is_known_by_how_it_is_cited() {
        let work = Work { title: "Efficient finetuning of quantized models".into(), authors: vec![Author { family: "Núñez".into(), given: "Ana".into() }], year: Some(2023), doi: "10.48550/ARXIV.2305.14314".into(), ..Work::default() };
        let name = file_name(&work);
        let copy = name.replace(".pdf", " (2).pdf");
        for text in ["Lo muestran Nunez et al. (2023).", "Ver (Núñez, Pérez y Ruiz, 2023, p. 4).", "«Efficient Finetuning of Quantized Models» lo mide.", "https://doi.org/10.48550/arxiv.2305.14314"] {
            assert_eq!(found(text, &[&name], std::slice::from_ref(&work)), [name.clone()], "{text}");
            assert_eq!(found(text, &[&copy], std::slice::from_ref(&work)), [copy.clone()], "{text}");
        }
        for text in ["Núñez lo dijo en 2021.", "Núñez vino.\nEn 2023 no.", "Otros (2023)."] { assert_eq!(found(text, &[&name], std::slice::from_ref(&work)), [""; 0], "{text}"); }
    }
    #[test]
    fn its_link_comes_back_to_it() {
        let file = std::env::temp_dir().join(format!("bruh mano (1) #{} 5%.pdf", std::process::id()));
        std::fs::write(&file, "x").unwrap();
        let back = crate::outputs::find::place(&address(&file.to_string_lossy())).map(|p| p.0);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(back, Some(file));
    }
}
