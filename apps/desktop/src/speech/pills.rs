//! Pull requests and bare addresses inside a text, as pills: «#2» with its state, and the site of a page with its icon instead of
//! a long address. Plain logic, without a window.
use super::{blocks::{self, CHIP, Line}, cites::Cite};
use bruh_core::{pulls::{Glance, Repo, refs}, webs::{Web, host}};
use std::ops::Range;

/// The longest title and the longest path a pill carries.
const TITLE: usize = 38;
const PATH: usize = 26;

fn cut(text: &str, most: usize) -> String { if text.chars().count() <= most { text.to_owned() } else { format!("{}…", text.chars().take(most - 1).collect::<String>().trim_end()) } }
/// In one piece: a pill does not end in the middle of its name.
fn whole(text: &str) -> String { text.replace(' ', "\u{00A0}") }

/// Where the number of a pill is, inside the whole line.
pub fn number(text: &str, range: &Range<usize>) -> Option<Range<usize>> {
    let from = range.start + text[range.clone()].find('#')?;
    let digits = text[from + 1..range.end].bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0).then_some(from..from + 1 + digits)
}

enum New { Link(String), Site(Web) }
/// The line with those pieces said in another way, and everything else of it where it was.
fn splice(line: Line, mut all: Vec<(Range<usize>, String, New)>) -> Line {
    if all.is_empty() { return line; }
    all.sort_by_key(|a| a.0.start);
    all.dedup_by(|b, a| b.0.start < a.0.end);
    let mut out = Line::default();
    let (mut from, mut moved): (usize, Vec<(Range<usize>, Range<usize>)>) = (0, vec![]);
    let (mut links, mut cites) = (vec![], vec![]);
    for (old, label, new) in all {
        out.text.push_str(&line.text[from..old.start]);
        let start = out.text.len();
        out.text.push_str(CHIP);
        out.text.push_str(&label);
        out.text.push('\u{202F}');
        let now = start..out.text.len();
        match new { New::Link(url) => links.push((now.clone(), url)), New::Site(web) => cites.push(Cite { range: now.clone(), webs: vec![web], claim: start..start }) }
        from = old.end;
        moved.push((old, now));
    }
    out.text.push_str(&line.text[from..]);
    let to = |at: usize| match moved.iter().rev().find(|(old, _)| old.end <= at) { Some((old, new)) => new.end + at - old.end, None => at };
    // What was inside of a pill is gone with its words.
    let kept = |r: &Range<usize>| (!moved.iter().any(|(old, _)| old.start <= r.start && r.end <= old.end)).then(|| to(r.start)..to(r.end).max(to(r.start)));
    out.marks = line.marks.iter().filter_map(|(r, m)| Some((kept(r)?, *m))).collect();
    out.links = line.links.iter().filter_map(|(r, u)| Some((kept(r)?, u.clone()))).chain(links).collect();
    out.maths = line.maths.iter().filter_map(|(r, m)| Some((kept(r)?, m.clone()))).collect();
    out.names = line.names.iter().filter_map(kept).collect();
    out.cites = line.cites.iter().filter_map(|c| Some(Cite { range: kept(&c.range)?, webs: c.webs.clone(), claim: to(c.claim.start)..to(c.claim.end).max(to(c.claim.start)) })).chain(cites).collect();
    out.links.sort_by_key(|l| l.0.start);
    out.cites.sort_by_key(|c| c.range.start);
    out
}
fn site(url: &str) -> (String, New) {
    let rest = url.split_once("://").map_or(url, |r| r.1);
    let path = rest.find('/').map_or("", |i| &rest[i..]).split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
    let mut web = Web::new("", url);
    // Only the front of its site is asked for its icon: the address itself is told to nobody.
    web.named = true;
    (whole(&format!("{}{}", host(url), cut(path, PATH))), New::Site(web))
}

/// An answer: the links to pull requests, the ones it only names, if it is known where they are, and the addresses written whole.
pub fn answer(line: Line, home: Option<&Repo>) -> Line {
    if line.links.is_empty() && (home.is_none() || !line.text.contains('#')) { return line; }
    let text = line.text.as_str();
    let mut all: Vec<(Range<usize>, String, New)> = line.links.iter().filter_map(|(range, url)| {
        let label = text.get(range.clone())?.trim();
        let bare = blocks::web(label) || label == url;
        match refs::of_url(url) {
            Some((_, n)) => {
                let said = bare || refs::spoken(label).first().is_some_and(|s| s.range == (0..label.len())) || label == format!("#{n}");
                Some((range.clone(), if said { format!("#{n}") } else if label.chars().count() <= TITLE { whole(label) } else { label.to_owned() }, New::Link(url.clone())))
            }
            None if bare && blocks::web(url) => { let (label, new) = site(url); Some((range.clone(), label, new)) }
            None => None,
        }
    }).collect();
    if let Some(home) = home {
        let over = |r: &Range<usize>| [line.links.iter().map(|l| &l.0).collect::<Vec<_>>(), line.marks.iter().filter(|m| m.1.code).map(|m| &m.0).collect(), line.maths.iter().map(|m| &m.0).collect(), line.names.iter().collect(), line.cites.iter().map(|c| &c.range).collect()].concat().iter().any(|o| o.start < r.end && r.start < o.end);
        all.extend(refs::spoken(text).into_iter().filter(|s| !over(&s.range)).map(|s| (s.mark, format!("#{}", s.number), New::Link(format!("https://github.com/{}/pull/{}", home.slug(), s.number)))));
    }
    splice(line, all)
}
/// What the user wrote, which has no other format: with the title of each pull request, when it is known.
pub fn asked(text: &str, home: Option<&Repo>, mut known: impl FnMut(&(Repo, u64)) -> Option<Glance>) -> Line {
    let mut pill = |at: (Repo, u64), url: String| {
        let title = known(&at).map(|g| g.title).filter(|t| !t.is_empty()).map(|t| format!(" {}", cut(&t, TITLE))).unwrap_or_default();
        (whole(&format!("#{}{title}", at.1)), New::Link(url))
    };
    let mut all = vec![];
    if text.contains("://") { for range in refs::urls(text) {
        let url = &text[range.clone()];
        let (label, new) = match refs::of_url(url) { Some(at) => pill(at, url.to_owned()), None => site(url) };
        all.push((range, label, new));
    } }
    if let Some(home) = home.filter(|_| text.contains('#')) { for s in refs::spoken(text) {
        let (label, new) = pill((home.clone(), s.number), format!("https://github.com/{}/pull/{}", home.slug(), s.number));
        all.push((s.range, label, new));
    } }
    splice(Line { text: text.to_owned(), ..Line::default() }, all)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn home() -> Repo { Repo::from_url("https://github.com/acme/tienda").unwrap() }
    fn plain(line: &Line) -> String { line.text.replace(CHIP, "⟨").replace('\u{202F}', "⟩").replace('\u{00A0}', " ") }
    fn read(text: &str) -> Line { answer(blocks::line(text), Some(&home())) }
    #[test]
    fn an_answer_names_them_with_pills() {
        let l = read("La [PR #2](https://github.com/acme/tienda/pull/2) y **PR #3** van; https://github.com/acme/otra/pull/9/files no.");
        assert_eq!(plain(&l), "La ⟨#2⟩ y PR ⟨#3⟩ van; ⟨#9⟩ no.");
        assert_eq!(l.links.iter().map(|(r, u)| (l.text[number(&l.text, r).unwrap()].to_owned(), u.as_str())).collect::<Vec<_>>(), [("#2".to_owned(), "https://github.com/acme/tienda/pull/2"), ("#3".into(), "https://github.com/acme/tienda/pull/3"), ("#9".into(), "https://github.com/acme/otra/pull/9/files")]);
        // What was bold still is, with the pill inside of it.
        assert!(l.marks.iter().any(|(r, m)| m.bold && l.text[r.clone()].starts_with("PR ") && l.text[r.clone()].contains("#3")));
    }
    #[test]
    fn code_and_what_is_not_one_stay_as_they_were() {
        for text in ["usa `PR #2` aquí", "el paso #2", "[la guía](https://a.com/x)"] { let l = read(text); assert!(!l.text.contains(CHIP) && l.cites.is_empty(), "{text}"); }
        assert!(answer(blocks::line("la PR #2"), None).links.is_empty());
    }
    #[test]
    fn a_bare_address_is_its_site() {
        let l = read("Abre https://www.ejemplo.com/una/ruta/muy/larga/de/verdad?q=1 ya");
        assert_eq!(plain(&l), "Abre ⟨ejemplo.com/una/ruta/muy/larga/de/ve…⟩ ya");
        assert_eq!(l.cites[0].webs[0].url, "https://www.ejemplo.com/una/ruta/muy/larga/de/verdad?q=1");
        assert_eq!(l.cites[0].webs[0].face(), "https://ejemplo.com/");
    }
    #[test]
    fn what_was_asked_says_its_title() {
        let known = |at: &(Repo, u64)| (at.1 == 2).then(|| Glance { title: "Arregla el cobro".into(), ..Glance::default() });
        let l = asked("@ana Revisa https://github.com/acme/tienda/pull/2 y PR #3.", Some(&home()), known);
        assert_eq!(plain(&l), "@ana Revisa ⟨#2 Arregla el cobro⟩ y ⟨#3⟩.");
        assert_eq!(asked("nada", None, |_| None).text, "nada");
    }
}
