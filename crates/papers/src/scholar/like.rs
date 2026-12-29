//! Works like one the user has. The document never leaves the computer: only its DOI and the topic are asked for, and what comes
//! back is compared with its words here.
use super::{Found, Work, bare, gather, keywords, score, search_keyed, sources::{self, Fail, SEMANTIC}};
use crate::{Done, Kind, fold::Folded, kind, pdf::Paper, text};
use std::{collections::HashMap, path::Path, time::Instant};

/// The pages that say what a document is about, and how many of its words are compared.
const FRONT: usize = 12;
const TERMS: usize = 40;
/// Of what is written before the first page ends: further on, a DOI is of somebody else.
const HEAD: usize = 6_000;

/// What is known of a document without asking anyone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seed { pub doi: String, pub arxiv: String, /** Its first page, only letters. */ front: String, /** Its commonest words and how much each one weighs. */ terms: Vec<(String, f64)> }

/// The words of its first pages. A scanned one has none.
fn front(path: &Path) -> Done<Vec<String>> {
    match kind(path) {
        Some(Kind::Pdf) => { let paper = Paper::open(path)?; Ok((0..paper.len().min(FRONT)).map(|p| paper.words(p).text.clone()).collect()) }
        Some(Kind::Words | Kind::Text) => { let all: Vec<char> = text::words(path)?.chars().take(40_000).collect(); Ok(all.chunks(HEAD).map(|c| c.iter().collect()).collect()) }
        _ => Err("Solo busco parecidos de un PDF, un Word o un texto.".into()),
    }
}
pub fn read(path: &Path) -> Done<Seed> { Ok(seed(&front(path)?)) }

/// Whether it looks like something written to be studied: it has its own number, or a summary at the start.
pub fn academic(path: &Path) -> bool {
    let Ok(pages) = front(path) else { return false };
    let seed = seed(&pages);
    if !seed.doi.is_empty() || !seed.arxiv.is_empty() { return true; }
    let start = Folded::new(&pages.iter().take(4).map(String::as_str).collect::<Vec<_>>().join("\n")).text;
    let words: Vec<&str> = start.split(|c: char| !c.is_alphanumeric()).collect();
    let has = |all: &[&str]| words.iter().any(|w| all.contains(w));
    has(&["abstract", "resumen"]) && has(&["keywords", "introduction", "introduccion", "palabras"])
}

pub(crate) fn seed(pages: &[String]) -> Seed {
    let first: String = pages.first().map(|p| p.chars().take(HEAD).collect()).unwrap_or_default();
    let mut count: HashMap<String, f64> = HashMap::new();
    for word in keywords(&pages.join(" ")) { if word.chars().count() > 3 && !word.chars().any(|c| c.is_ascii_digit()) { *count.entry(word).or_default() += 1.0; } }
    let mut terms: Vec<(String, f64)> = count.into_iter().filter(|(_, n)| *n > 1.0).map(|(w, n)| (w, n.sqrt())).collect();
    terms.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    terms.truncate(TERMS);
    Seed { doi: own_doi(&first), arxiv: own_arxiv(&first), front: bare(&first), terms }
}
/// The first «10.1234/…» of a page, without the signs of the sentence around it.
fn own_doi(page: &str) -> String {
    page.match_indices("10.").find_map(|(at, _)| {
        if page[..at].chars().next_back().is_some_and(|c| c.is_ascii_digit() || c == '.') { return None; }
        let ends = |c: char| c.is_whitespace() || "<>\"“”,;".contains(c);
        let first = page[at..].split(ends).next()?;
        let mut said = first.to_owned();
        // A narrow column breaks it: «10.1371/journal.», and «pone.0185809» on the next line. A whole one has some number after its bar.
        if let (Some((_, rest)), Some(next)) = (first.split_once('/'), page[at + first.len()..].strip_prefix('\n')) && !rest.contains(|c: char| c.is_ascii_digit()) { said += next.split(ends).next().unwrap_or(""); }
        let (house, rest) = said[3..].split_once('/')?;
        if !(4..=9).contains(&house.len()) || !house.chars().all(|c| c.is_ascii_digit()) { return None; }
        let mut rest = rest.trim_end_matches(['.', ':', ']', '}', '\'']);
        // A bracket is of the DOI only when it was opened in it.
        while rest.ends_with(')') && rest.matches(')').count() > rest.matches('(').count() { rest = rest[..rest.len() - 1].trim_end_matches('.'); }
        (!rest.is_empty()).then(|| format!("10.{house}/{rest}"))
    }).unwrap_or_default()
}
fn own_arxiv(page: &str) -> String {
    let Some(at) = page.find("arXiv:") else {
        // arXiv stamps it turned on the margin, and it is read letter by letter: «arX iv :1 7 0 6 .0 3 7 6 2 v 7».
        let tight: String = page.split_whitespace().collect();
        let Some(at) = tight.find("arXiv:") else { return String::new() };
        let id: String = tight[at + 6..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        // The version after it says where the number ends.
        let ends = tight[at + 6 + id.len()..].starts_with('v');
        return if ends && id.split_once('.').is_some_and(|(a, b)| a.len() == 4 && (4..=5).contains(&b.len())) { id } else { String::new() };
    };
    let said = page[at + 6..].trim_start().split(char::is_whitespace).next().unwrap_or("");
    let id = sources::arxiv_id(said.trim_end_matches(['.', ',', ')', ']']));
    if id.contains(|c: char| c.is_ascii_digit()) && id.contains(['.', '/']) { id } else { String::new() }
}

impl Seed {
    /// The same when it is a work that was found before.
    pub fn of(work: &Work) -> Seed { Seed { doi: work.doi.clone(), arxiv: work.arxiv.clone(), ..seed(&[format!("{}\n{}\n{}", work.title, work.title, work.summary)]) } }
    pub fn known(&self) -> bool { !self.doi.is_empty() || !self.arxiv.is_empty() }
    fn is(&self, work: &Work) -> bool {
        let title = bare(&work.title);
        (!self.doi.is_empty() && self.doi.eq_ignore_ascii_case(&work.doi)) || (!self.arxiv.is_empty() && self.arxiv.eq_ignore_ascii_case(&work.arxiv))
            // Long enough not to be a few words of its first paragraph.
            || (title.chars().count() >= 24 && self.front.contains(&title))
    }
    /// From 0 to 1: how much of what it talks about is in the title and the summary of another.
    fn likeness(&self, work: &Work) -> f64 {
        let all: f64 = self.terms.iter().map(|t| t.1).sum();
        if all == 0.0 { return 0.0; }
        let text = Folded::new(&format!("{} {}", work.title, work.summary)).text;
        let words: std::collections::HashSet<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
        self.terms.iter().filter(|t| words.contains(t.0.as_str())).map(|t| t.1).sum::<f64>() / all
    }
}

/// The ones OpenAlex relates to it. A number that turns out to be of another work, which its first page may name, relates nothing.
fn related(seed: &Seed, only_free: bool, years: Option<(i32, i32)>) -> Result<Vec<Work>, Fail> {
    let doi = if seed.doi.is_empty() { format!("10.48550/arxiv.{}", seed.arxiv) } else { seed.doi.clone() };
    let Some(ids) = sources::relations(&doi, &seed.front)? else { return Ok(vec![]) };
    if ids.is_empty() { return Ok(vec![]); }
    sources::by_id(&ids, only_free, years)
}

/// Works like `seed` about `topic`, the most alike first. It takes some seconds: never on the thread that draws.
pub fn similar(seed: &Seed, topic: &str, limit: usize, only_free: bool, years: Option<(i32, i32)>) -> Done<Found> {
    let limit = limit.clamp(1, 20);
    let (found, near) = std::thread::scope(|s| {
        let near = seed.known().then(|| [
            ("OpenAlex", s.spawn(|| { let start = Instant::now(); (related(seed, only_free, years), start.elapsed()) })),
            (SEMANTIC, s.spawn(|| { let start = Instant::now(); (sources::recommended(&seed.doi, &seed.arxiv), start.elapsed()) })),
        ]);
        let found = search_keyed(topic, (limit * 3).min(40), only_free, years, None);
        (found, near.into_iter().flatten().filter_map(|(name, one)| Some((name, one.join().ok()?))).collect::<Vec<_>>())
    });
    let close: Vec<Vec<Work>> = near.into_iter().filter_map(|(_, (works, _))| works.ok()).filter(|w| !w.is_empty()).collect();
    // Without the search, what is related is still an answer; without either, it says why.
    let mut found = match found { Ok(f) => f, Err(_) if !close.is_empty() => Found::default(), Err(why) => return Err(why) };
    let searched = std::mem::take(&mut found.works);
    found.works = rank(seed, topic, close, searched, limit, only_free, years);
    Ok(found)
}
/// What it shares with the document decides, then being related to it. The topic, which a model writes and may be vague, and the
/// fame of a work count half: else a well-known handbook would go before what is really alike.
pub(crate) fn rank(seed: &Seed, topic: &str, close: Vec<Vec<Work>>, searched: Vec<Work>, limit: usize, only_free: bool, years: Option<(i32, i32)>) -> Vec<Work> {
    let kin: Vec<String> = close.iter().flatten().map(|w| bare(&w.title)).collect();
    let many = searched.len() + kin.len();
    let all = gather(topic, close.into_iter().chain([searched]).collect(), many, only_free, years);
    let words = keywords(topic);
    let all: Vec<(f64, usize, Work)> = all.into_iter().filter(|w| !seed.is(w)).enumerate().map(|(place, w)| (seed.likeness(&w), place, w)).collect();
    // Measured against the most alike there is: a summary never has all the words of a document.
    let most = all.iter().map(|a| a.0).fold(0.0, f64::max).max(f64::MIN_POSITIVE);
    let mut all: Vec<(f64, Work)> = all.into_iter().map(|(like, place, w)| (3.0 * like / most + if kin.contains(&bare(&w.title)) { 1.0 } else { 0.0 } + score(&w, &words, place) / 2.0, w)).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.into_iter().take(limit).map(|a| a.1).collect()
}
