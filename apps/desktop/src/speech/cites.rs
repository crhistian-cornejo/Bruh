//! The citations of an answer: the links to pages the model looked at become chips with the icon of the site, and each knows the
//! sentence it holds up. A link to anywhere else stays a link. Plain logic, without a window.
use super::blocks::{self, CHIP, Line};
use bruh_core::webs::{Web, host, key};
use std::ops::Range;

/// A chip: where it is in the line, the pages behind it and the words they support.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cite { pub range: Range<usize>, pub webs: Vec<Web>, pub claim: Range<usize> }

/// The longest name a chip carries.
const NAME: usize = 24;
const ENDS: [char; 9] = ['.', '!', '?', ':', ';', '…', '。', '！', '？'];

/// The page of an address among the ones looked at.
pub fn known(webs: &[Web], url: &str) -> Option<Web> { let k = key(url); webs.iter().find(|w| key(&w.url) == k || !w.link.is_empty() && key(&w.link) == k).cloned() }

fn bare(text: &str) -> String { text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }
/// Whether the words of a link only say the site: its name, its address or a number.
fn names_site(label: &str, web: &Web) -> bool {
    let url = web.url.as_str();
    // Many pages end their title with the name of the site: «Ownership | MDN».
    if web.title.rsplit(['|', '—', '–', '·', '-']).next().is_some_and(|end| end.len() < web.title.len() && bare(end) == bare(label)) && !bare(label).is_empty() { return true; }
    let (said, site) = (bare(label), bare(host(url)));
    !said.is_empty() && (said.chars().all(|c| c.is_ascii_digit()) || said.len() > 2 && site.contains(&said) || said.contains(&site) || said.len() > 2 && site.starts_with(&said))
}
/// What the chip says: the name the model gave the site when it is one, or the site.
fn name(label: &str, url: &str) -> String {
    let label = label.trim();
    let short = label.chars().count() <= NAME && label.split_whitespace().count() <= 4 && label.starts_with(|c: char| c.is_alphabetic()) && !label.contains("://");
    if short { return label.to_owned(); }
    let site = host(url);
    if site.chars().count() <= NAME { site.to_owned() } else { format!("{}…", site.chars().take(NAME - 1).collect::<String>()) }
}

/// The line with its citations as chips. `webs` are the pages looked at for this answer.
pub fn cite(line: Line, webs: &[Web]) -> Line {
    if webs.is_empty() || line.links.is_empty() { return line; }
    let text = line.text.as_str();
    struct Found { range: Range<usize>, name: String, webs: Vec<Web>, plain: bool }
    let mut all: Vec<Found> = vec![];
    for (range, url) in &line.links {
        // A pull request has a pill of its own.
        if bruh_core::pulls::refs::of_url(url).is_some() { continue; }
        let Some(mut web) = known(webs, url) else { continue };
        let label = &text[range.clone()];
        let before = text[..range.start].trim_end();
        if web.title.is_empty() && (web.named || !names_site(label, &web)) && !web_like(label) { web.title = label.to_owned(); }
        // After the end of a sentence, or alone between brackets, it says where what was read comes from. Among the words it is
        // part of the sentence, unless its own words are only the name of the site.
        let after = before.ends_with(ENDS) && !before.is_empty();
        let shut = before.ends_with(['(', '[']) && text[range.end..].trim_start().starts_with([')', ']', ',', ';']);
        let follows = all.last().is_some_and(|p| between(&text[p.range.end..range.start]));
        if !(after || shut || follows || !before.is_empty() && names_site(label, &web)) { continue; }
        let named = name(label, &web.url);
        if follows {
            let last = all.last_mut().expect("one before");
            last.range.end = range.end;
            if !last.webs.iter().any(|w| key(&w.url) == key(&web.url)) { last.webs.push(web); }
        } else { all.push(Found { range: range.clone(), name: named, webs: vec![web], plain: false }); }
    }
    if all.is_empty() { return line; }
    for f in &mut all {
        // The brackets around it have nothing left to hold.
        let (before, after) = (text[..f.range.start].trim_end(), text[f.range.end..].trim_start());
        if let Some(open) = before.chars().next_back().filter(|c| matches!(c, '(' | '[')) {
            if after.starts_with(if open == '(' { ')' } else { ']' }) { f.range = before.len() - 1..text.len() - after.len() + 1; f.plain = true; }
        }
    }
    let mut out = Line { ..Line::default() };
    // Where each thing of the line goes: what was inside a chip is gone with its words.
    let (mut from, mut moved): (usize, Vec<(Range<usize>, Range<usize>)>) = (0, vec![]);
    for f in &all {
        out.text.push_str(&text[from..f.range.start]);
        // It never stands against the word before it.
        if out.text.chars().next_back().is_some_and(|c| !c.is_whitespace()) { out.text.push(' '); }
        let start = out.text.len();
        out.text.push_str(CHIP);
        // The room of the second icon, that shows from under the first.
        if f.webs.len() > 1 { out.text.push_str("\u{00A0}\u{00A0}"); }
        out.text.push_str(&f.name.replace(' ', "\u{00A0}"));
        if f.webs.len() > 1 { out.text.push_str(&format!("\u{00A0}+{}", f.webs.len() - 1)); }
        out.text.push('\u{202F}');
        moved.push((f.range.clone(), start..out.text.len()));
        out.cites.push(Cite { range: start..out.text.len(), webs: f.webs.clone(), claim: 0..0 });
        from = f.range.end;
    }
    out.text.push_str(&text[from..]);
    let to = |at: usize| { let Some((old, new)) = moved.iter().rev().find(|(old, _)| old.end <= at) else { return at }; new.end + at - old.end };
    let kept = |r: &Range<usize>| {
        if moved.iter().any(|(old, _)| old.start <= r.start && r.end <= old.end) { return None; }
        Some(to(r.start)..to(r.end).max(to(r.start)))
    };
    out.marks = line.marks.iter().filter_map(|(r, m)| Some((kept(r)?, *m))).collect();
    out.links = line.links.iter().filter_map(|(r, u)| Some((kept(r)?, u.clone()))).collect();
    out.maths = line.maths.iter().filter_map(|(r, m)| Some((kept(r)?, m.clone()))).collect();
    out.names = line.names.iter().filter_map(kept).collect();
    let mut floor = 0;
    for i in 0..out.cites.len() {
        let chip = out.cites[i].range.clone();
        out.cites[i].claim = claim(&out.text, floor, chip.clone());
        floor = chip.end;
    }
    out
}
fn web_like(label: &str) -> bool { blocks::web(label) }
fn between(text: &str) -> bool { text.chars().all(|c| c.is_whitespace() || matches!(c, ',' | ';' | '·' | '|')) }

/// The sentence a chip stands after, or the one it stands in. What another chip already holds up is not of this one.
pub(super) fn claim(text: &str, floor: usize, chip: Range<usize>) -> Range<usize> {
    let end = text[..chip.start].trim_end().len();
    if end <= floor { return floor..floor; }
    let inside = text[floor..end].trim_end_matches(ENDS);
    let mut from = floor;
    for (i, c) in inside.char_indices() {
        let next = &inside[i + c.len_utf8()..];
        if matches!(c, '。' | '！' | '？') || matches!(c, '.' | '!' | '?' | '…') && next.starts_with(' ') && next.trim_start().starts_with(|n: char| !n.is_lowercase()) { from = floor + i + c.len_utf8(); }
    }
    from += text[from..end].len() - text[from..end].trim_start().len();
    // In the middle of its sentence, that sentence goes on after it.
    let done = text[..end].ends_with(ENDS);
    let to = if done { end } else {
        let rest = &text[chip.end..];
        let stop = rest.char_indices().find(|(i, c)| matches!(c, '.' | '!' | '?' | '。' | '！' | '？') && rest[i + c.len_utf8()..].chars().next().is_none_or(char::is_whitespace)).map(|(i, c)| i + c.len_utf8());
        match stop { Some(1) | None if rest.trim().trim_matches(ENDS).is_empty() => end, Some(n) => chip.end + n, None => text.len() }
    };
    from..to
}

/// How many times an answer cites each of the pages looked at, in the order it does.
pub fn counted(text: &str, webs: &[Web]) -> Vec<(Web, usize)> {
    let mut all: Vec<(Web, usize)> = vec![];
    for (at, _) in text.match_indices("http") {
        let rest = &text[at..];
        if !blocks::web(rest) { continue; }
        // Its own brackets are part of it; the one of the link is not.
        let mut deep = 0i32;
        let end = rest.char_indices().find(|(_, c)| match c { '(' => { deep += 1; false } ')' if deep == 0 => true, ')' => { deep -= 1; false } c => c.is_whitespace() || "<>\"`|]".contains(*c) }).map_or(rest.len(), |f| f.0);
        let url = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', '*', '_']);
        let Some(web) = known(webs, url) else { continue };
        match all.iter_mut().find(|(w, _)| w.url == web.url) { Some(found) => found.1 += 1, None => all.push((web, 1)) }
    }
    all
}

/// The answer without the list of sources a model puts at its end: Bruh has one of its own under it. Only when all it holds are
/// pages it looked at, or are still being written.
pub fn unlisted<'a>(text: &'a str, webs: &[Web]) -> &'a str {
    if webs.is_empty() { return text; }
    let mut at = text.len();
    for line in text.lines().rev() {
        at = line.as_ptr() as usize - text.as_ptr() as usize;
        let said = line.trim().trim_matches(['#', '*', '_', ':', ' ']);
        if said.is_empty() || line.trim() == "---" { continue; }
        if ["sources", "fuentes", "references", "referencias", "来源", "参考来源", "资料来源"].contains(&said.trim_end_matches('：').to_lowercase().as_str()) {
            return text[..at].trim_end().trim_end_matches("---").trim_end();
        }
        let item = line.trim().trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(['-', '*', '•', '.', ')', ' ']);
        if !(item.starts_with('[') || item.starts_with("http") || item.is_empty()) { return text; }
        // Its last link may be only half written.
        if line.as_ptr() as usize + line.len() == text.as_ptr() as usize + text.len() && item.starts_with('[') && !item.contains(')') { continue; }
        let read = blocks::line(item);
        if read.links.iter().any(|(_, u)| known(webs, u).is_none()) { return text; }
    }
    let _ = at;
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    fn webs() -> Vec<Web> { [("Goals", "https://blog.rust-lang.org/goals/"), ("LWN", "https://lwn.net/Articles/1/"), ("", "https://es.wikipedia.org/wiki/Rust_(lenguaje)"), ("Ars", "https://arstechnica.com/x")].map(|(t, u)| Web::new(t, u)).into() }
    fn read(text: &str) -> Line { cite(blocks::line(text), &webs()) }
    fn shown(line: &Line) -> Vec<(String, usize, &str)> { line.cites.iter().map(|c| (line.text[c.range.clone()].trim_matches(['\u{202F}', '\u{00A0}']).replace('\u{00A0}', " "), c.webs.len(), &line.text[c.claim.clone()])).collect() }

    #[test]
    fn a_link_after_its_sentence_is_a_chip() {
        let line = read("Rust va por la 1.95. Sale **en marzo** de 2026. [Rust Blog](https://blog.rust-lang.org/goals) [LWN](https://lwn.net/Articles/1/) Lo demás sigue igual. [Ars Technica](https://arstechnica.com/x)");
        assert_eq!(shown(&line), [("Rust Blog +1".into(), 2, "Sale en marzo de 2026."), ("Ars Technica".into(), 1, "Lo demás sigue igual.")]);
        assert!(line.links.is_empty() && line.marks.len() == 1 && &line.text[line.marks[0].0.clone()] == "en marzo");
    }
    /// The address of Google gives way to the one it leads to.
    #[test]
    fn a_link_that_leads_to_the_page_is_the_page() {
        let link = "https://vertexaisearch.cloud.google.com/grounding-api-redirect/AUZ_x==";
        let line = cite(blocks::line(&format!("Sale en marzo. [Rust Blog]({link})")), &[Web { link: link.into(), ..Web::new("", "https://blog.rust-lang.org/goals") }]);
        assert_eq!((line.cites[0].webs[0].url.as_str(), shown(&line)[0].0.as_str()), ("https://blog.rust-lang.org/goals", "Rust Blog"));
    }
    #[test]
    fn between_brackets_and_by_its_name() {
        assert_eq!(shown(&read("Usa menos memoria ([LWN](https://lwn.net/Articles/1), [Wikipedia](https://es.wikipedia.org/wiki/Rust_(lenguaje))).")), [("LWN +1".into(), 2, "Usa menos memoria")]);
        let line = read("Es rápido (LWN). Según [Ars Technica](https://arstechnica.com/x), tarda 3.5 s. Y ya.");
        assert_eq!(shown(&line).len(), 1);
        assert!(names_site("MDN", &Web::new("Rust | MDN", "https://developer.mozilla.org/x")) && !names_site("", &Web::default()));
        assert!(line.text[line.cites[0].claim.clone()].starts_with("Según ") && line.text[line.cites[0].claim.clone()].ends_with("tarda 3.5 s."));
        // A long title gives way to the site.
        assert_eq!(shown(&read("Ya salió. [Un título larguísimo sobre los planes de Rust](https://blog.rust-lang.org/goals)"))[0].0, "blog.rust-lang.org");
    }
    #[test]
    fn what_is_part_of_the_sentence_or_was_not_looked_at_stays_a_link() {
        for text in ["Lee [la guía completa](https://lwn.net/Articles/1/) antes.", "Sale en marzo. [Otra](https://evil.example/?q=secreto)", "[LWN](https://lwn.net/Articles/1/)", "Sin nada."] {
            let line = read(text);
            assert!(line.cites.is_empty() && line == blocks::line(text), "{text}");
        }
        assert_eq!(cite(blocks::line("A. [LWN](https://lwn.net/Articles/1/)"), &[]), blocks::line("A. [LWN](https://lwn.net/Articles/1/)"));
        let mixed = read("Mira `a.rs` y [esto](https://otro.com/a). Es así. [LWN](https://lwn.net/Articles/1/) Y [aquello](https://otro.com/b) **fin**");
        assert_eq!(mixed.links.iter().map(|(r, _)| &mixed.text[r.clone()]).collect::<Vec<_>>(), ["esto", "aquello"]);
        assert_eq!(&mixed.text[mixed.marks.last().unwrap().0.clone()], "fin");
    }
    #[test]
    fn counts_and_takes_the_list_away() {
        let body = "Uno. [LWN](https://lwn.net/Articles/1/) Dos. [W](https://es.wikipedia.org/wiki/Rust_(lenguaje)). Tres [L](http://lwn.net/Articles/1).";
        assert_eq!(counted(body, &webs()).iter().map(|(w, n)| (host(&w.url), *n)).collect::<Vec<_>>(), [("lwn.net", 2), ("es.wikipedia.org", 1)]);
        for list in ["\n\nSources:\n- [Goals](https://blog.rust-lang.org/goals/)\n- [LWN](https://lwn.net/Articles/1/)\n", "\n\n---\n\n**Fuentes:**\n1. https://lwn.net/Articles/1/", "\n\n## Fuentes", "\n\nSources:\n- [Goals](https://blog.ru"] {
            assert_eq!(unlisted(&format!("{body}{list}"), &webs()), body, "{list}");
        }
        for text in ["Hola.\n\nFuentes:\n- [X](https://otro.com)", "Fuentes de agua:\n- una", body, ""] { assert_eq!(unlisted(text, &webs()), text); }
    }
}
