//! Academic papers: who says there is one, whether there is a free legal copy, and how it is cited. Only sources that answer
//! without a key and without asking who we are: nothing of the user ever leaves but the words searched.
mod cite;
mod fetch;
mod like;
pub(crate) mod sources;
#[cfg(test)]
mod tests;

pub use cite::{Style, in_text, in_text_at, reference};
pub use fetch::{download, download_telling, file_name};
pub use like::{Seed, academic, read, similar};

use crate::{Done, fold::Folded};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, time::Instant};

/// An organisation is a `family` without `given`: it is never turned around nor reduced to initials.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Author { pub family: String, pub given: String }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkKind { Article, Preprint, Book, Chapter, Thesis, Conference, Report, #[default] #[serde(other)] Other }

/// A copy anyone may legally read. `version` is publishedVersion, acceptedVersion or submittedVersion, or empty if not said.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FreeCopy { pub url: String, pub version: String, pub licence: String }

/// One work, however many sources know it. What is not known is empty, never made up.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Work {
    pub title: String,
    pub authors: Vec<Author>,
    /// Of the book a chapter is in.
    pub editors: Vec<Author>,
    pub year: Option<i32>,
    pub month: Option<u8>,
    pub day: Option<u8>,
    /// The journal, the book or the proceedings.
    pub venue: String,
    pub volume: String,
    pub issue: String,
    /// «45-67».
    pub pages: String,
    /// The number of the article, in journals without pages.
    pub article: String,
    pub publisher: String,
    pub kind: WorkKind,
    pub doi: String,
    pub arxiv: String,
    pub url: String,
    pub summary: String,
    pub cited: Option<u64>,
    pub free: Option<FreeCopy>,
    /// Other free copies, for when the first one does not hand over its PDF.
    pub others: Vec<FreeCopy>,
    pub retracted: bool,
    pub sources: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer { pub source: String, pub count: usize, pub ms: u64 }
/// What a search gave: the works, who answered, and who did not and why.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Found { pub works: Vec<Work>, pub answered: Vec<Answer>, pub failed: Vec<(String, String)> }

/// What every source is asked.
pub(crate) struct Ask<'a> { pub query: &'a str, pub rows: usize, pub only_free: bool, pub years: Option<(i32, i32)>, pub key: Option<&'a str> }

/// It takes some seconds: never on the thread that draws.
pub fn search(query: &str, limit: usize, only_free: bool, years: Option<(i32, i32)>) -> Done<Found> { search_keyed(query, limit, only_free, years, None) }

/// The same with a key of OpenAlex, which raises its daily allowance. Without it, all of a network shares a small one.
pub fn search_keyed(query: &str, limit: usize, only_free: bool, years: Option<(i32, i32)>, openalex_key: Option<&str>) -> Done<Found> {
    let query: String = query.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
    if query.is_empty() { return Err(t!("Escribe qué quieres buscar.").into()); }
    let limit = limit.clamp(1, 50);
    let years = years.map(|(a, b)| (a.min(b), a.max(b)));
    // More than asked for: repeated, unwanted and not free ones are dropped afterwards.
    let ask = Ask { query: &query, rows: (limit * if only_free { 4 } else { 2 }).clamp(10, 40), only_free, years, key: openalex_key };
    let got: Vec<_> = std::thread::scope(|s| {
        let running: Vec<_> = sources::ALL.iter().map(|source| { let ask = &ask; (source.name, s.spawn(move || { let start = Instant::now(); (sources::ask(source, ask), start.elapsed().as_millis() as u64) })) }).collect();
        running.into_iter().map(|(name, one)| (name, one.join().ok())).collect()
    });
    let (mut found, mut lists) = (Found::default(), vec![]);
    for (name, one) in got {
        match one {
            Some((Ok(works), ms)) => { found.answered.push(Answer { source: name.into(), count: works.len(), ms }); lists.push(works); }
            // Its free pool is often full: that is not news.
            Some((Err(sources::Fail::Busy), _)) if name == sources::SEMANTIC => {}
            Some((Err(why), _)) => found.failed.push((name.into(), why.said())),
            None => found.failed.push((name.into(), sources::Fail::Strange.said())),
        }
    }
    if found.answered.is_empty() { return Err(t!("Ninguna fuente respondió. Revisa la conexión.").into()); }
    found.works = gather(&query, lists, limit, only_free, years);
    Ok(found)
}

/// Words that say nothing of what is searched.
const EMPTY: &[&str] = &["a", "an", "and", "are", "as", "at", "by", "for", "from", "in", "is", "of", "on", "or", "the", "to", "with", "al", "como", "con", "de", "del", "el", "en", "es", "la", "las", "los", "para", "por", "que", "se", "su", "sus", "un", "una", "y", "o"];
pub(crate) fn keywords(query: &str) -> Vec<String> {
    let folded = Folded::new(query).text;
    let all: Vec<&str> = folded.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let kept: Vec<String> = all.iter().filter(|w| !EMPTY.contains(w)).map(|w| w.to_string()).collect();
    if kept.is_empty() { all.into_iter().map(str::to_string).collect() } else { kept }
}

/// Only letters and numbers: how two sources write the same title.
fn bare(text: &str) -> String { Folded::new(text).text.chars().filter(|c| c.is_alphanumeric()).collect() }

/// The same work by DOI, else by arXiv id, else by title and year when nothing says they differ.
fn same(a: &Work, b: &Work) -> bool {
    if !a.doi.is_empty() && a.doi.eq_ignore_ascii_case(&b.doi) { return true; }
    if !a.arxiv.is_empty() && a.arxiv.eq_ignore_ascii_case(&b.arxiv) { return true; }
    let title = bare(&a.title);
    // A short title like «Introducción» names a thousand things.
    if title.chars().count() < 16 || title != bare(&b.title) || a.year != b.year { return false; }
    let own = |doi: &str| !doi.is_empty() && !doi.to_ascii_lowercase().starts_with("10.48550/");
    if own(&a.doi) && own(&b.doi) { return false; }
    match (a.authors.first(), b.authors.first()) {
        // Sources do not agree on where a family name starts, so any word in common will do.
        (Some(x), Some(y)) => { let y = Folded::new(&format!("{} {}", y.given, y.family)).text; Folded::new(&x.family).text.split(' ').any(|w| y.contains(w)) }
        _ => true,
    }
}

/// How much is trusted of what each one says of a published record.
fn trust(work: &Work) -> usize { sources::ALL.iter().position(|s| work.sources.first().is_some_and(|n| n == s.name)).unwrap_or(sources::ALL.len()) }

fn copy_rank(c: &FreeCopy) -> (u8, u8) {
    let url = c.url.to_ascii_lowercase();
    // What looks like a PDF goes first: it is what can be kept. Then the closest to what was published.
    let pdf = url.ends_with(".pdf") || url.contains("/pdf") || url.contains("pdf=render") || url.contains("/article/download/");
    (!pdf as u8, match c.version.as_str() { "publishedVersion" => 0, "acceptedVersion" => 1, "submittedVersion" => 2, _ => 3 })
}

/// Adds to `into` what `from` knows and it did not.
fn fill(into: &mut Work, from: Work) {
    macro_rules! text { ($($f:ident),*) => { $(if into.$f.is_empty() { into.$f = from.$f; })* }; }
    // What was published says more than the draft before it.
    let better = matches!(into.kind, WorkKind::Other | WorkKind::Preprint) && !matches!(from.kind, WorkKind::Other | WorkKind::Preprint);
    if better { into.kind = from.kind; for (a, b) in [(&mut into.venue, &from.venue), (&mut into.publisher, &from.publisher)] { if !b.is_empty() { a.clone_from(b); } } if from.year.is_some() { (into.year, into.month, into.day) = (from.year, from.month, from.day); } }
    text!(title, venue, volume, issue, pages, article, publisher, doi, arxiv, url, summary);
    // A date is taken whole: the month of one and the year of another would be nobody's.
    if into.year.is_none() { (into.year, into.month, into.day) = (from.year, from.month, from.day); } else if into.year == from.year && into.month.is_none() { (into.month, into.day) = (from.month, from.day); }
    if from.authors.len() > into.authors.len() { into.authors = from.authors; }
    if from.editors.len() > into.editors.len() { into.editors = from.editors; }
    into.cited = into.cited.max(from.cited);
    into.retracted |= from.retracted;
    let mut copies: Vec<FreeCopy> = into.free.take().into_iter().chain(std::mem::take(&mut into.others)).chain(from.free).chain(from.others).collect();
    copies.sort_by_key(copy_rank);
    let mut seen = HashSet::new();
    copies.retain(|c| seen.insert(c.url.clone()));
    let mut copies = copies.into_iter();
    into.free = copies.next();
    into.others = copies.take(4).collect();
    for s in from.sources { if !into.sources.contains(&s) { into.sources.push(s); } }
}

/// How well it answers: the words of the query it has in its title (in the summary, a third), how high its sources put it,
/// how much it is cited and how many sources know it. A retracted one goes down.
fn score(work: &Work, words: &[String], place: usize) -> f64 {
    let (title, summary) = (Folded::new(&work.title).text, Folded::new(&work.summary).text);
    let has = |text: &str, w: &str| { let stem = if w.len() > 4 { w.strip_suffix('s').unwrap_or(w) } else { w }; text.split(|c: char| !c.is_alphanumeric()).any(|t| t == w || (stem.len() > 3 && t.starts_with(stem))) };
    let answers = words.iter().map(|w| if has(&title, w) { 1.0 } else if has(&summary, w) { 0.35 } else { 0.0 }).sum::<f64>() / words.len().max(1) as f64;
    let cited = ((work.cited.unwrap_or(0) as f64).ln_1p() / 10_000f64.ln()).min(1.0);
    3.0 * answers + 1.0 / (1.0 + place as f64 / 5.0) + cited + 0.15 * work.sources.len().saturating_sub(1) as f64 - if work.retracted { 2.0 } else { 0.0 }
}

/// Puts together what each source said, in the order of `lists`, and keeps the best.
fn gather(query: &str, lists: Vec<Vec<Work>>, limit: usize, only_free: bool, years: Option<(i32, i32)>) -> Vec<Work> {
    // Each with its best place in any list.
    let mut all: Vec<(usize, Work)> = lists.into_iter().flat_map(|l| l.into_iter().enumerate()).collect();
    all.sort_by_key(|(place, w)| (trust(w), *place));
    let mut merged: Vec<(usize, Work)> = vec![];
    for (place, work) in all {
        match merged.iter_mut().find(|(_, m)| same(m, &work)) {
            Some((best, into)) => { *best = (*best).min(place); fill(into, work); }
            None => { let mut fresh = Work { kind: work.kind, sources: vec![], ..Work::default() }; fill(&mut fresh, work); merged.push((place, fresh)); }
        }
    }
    let words = keywords(query);
    let mut ranked: Vec<(f64, Work)> = merged.into_iter()
        .filter(|(_, w)| !only_free || w.free.is_some())
        .filter(|(_, w)| years.is_none_or(|(a, b)| w.year.is_some_and(|y| (a..=b).contains(&y))))
        .map(|(place, w)| (score(&w, &words, place), w)).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    ranked.into_iter().take(limit).map(|r| r.1).collect()
}
