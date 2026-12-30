//! Looking for something in what the documents say. It is linear, over texts already folded: nothing to keep up to date, and what is
//! found is what a person would find with their eyes.
//!
//! In each page, row or part, the phrase as it was written goes first; if it is not there, its words close together; and if not,
//! all of them anywhere in it. Pages that are an index go the last of a document: they name everything and say nothing of it.
use super::{Library, State, lock, store::{CELL, PLAIN, ROW, Text}};
use crate::{Kind, fold::{self, Folded}, kind, sheet, tools};
use std::{collections::BTreeMap, ops::Range, path::{Path, PathBuf}, sync::Arc};

/// Words are together if all of them fit in this.
const NEAR: usize = 160;
/// How much is shown to each side of a place, and the most of a row.
const REACH: usize = 90;
const WIDE: usize = 400;
/// What each document shows before any shows more.
const FIRST: usize = 3;
/// From this much text the work is shared.
const SHARE: usize = 2_000_000;
const HANDS: usize = 4;
/// They are in every page: they only count inside a phrase.
const EMPTY: [&str; 34] = ["a", "al", "con", "de", "del", "e", "el", "en", "es", "la", "las", "lo", "los", "o", "para", "por", "que", "se", "su", "un", "una", "y", "an", "and", "for", "in", "is", "it", "of", "on", "or", "the", "to", "with"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum How { /** As it was written. */ Phrase, /** Its words, close together. */ Near, /** Its words, in the same page, row or part. */ Apart }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot { /** From 1, like the rest. */ Page(usize), Cell { tab: String, cell: String, value: String }, Slide(usize), Part { part: usize, section: Option<String> } }
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub spot: Spot, pub how: How,
    /// It is a table of contents.
    pub index: bool,
    /// It was read from a picture: the viewer cannot mark it.
    pub seen: bool,
    /// The words around it, in one line, and what matches in them, in bytes.
    pub around: String, pub marks: Vec<Range<usize>>,
    /// `file://…#page=2&find=…`: opens the document there.
    pub url: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Group { pub path: PathBuf, pub name: String, pub kind: Kind, /** Its name says it. */ pub named: bool, /** How many places it has, shown or not. */ pub total: usize, pub places: Vec<Place> }
/// `total` and `docs` are the places and the documents there are, shown or not. `unread` are those that could not be looked in yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found { pub groups: Vec<Group>, pub total: usize, pub docs: usize, pub unread: usize }
/// How it is looked for.
#[derive(Clone, Copy, Debug)]
pub struct Ask { /** The most places that are shown, among all. */ pub most: usize, /** And of each document. */ pub each: usize, /** Also in the texts of a program. */ pub code: bool }

/// A piece of what is looked for. With `head`, from there to the end of the number there have to be whole thousands: «37.840» is in
/// «37.840.000», and not in «378.401», though without their points one starts like the other.
struct Needle { text: String, head: Option<usize> }
impl Needle {
    fn new(text: String) -> Needle { Needle { text, head: None } }
    fn ends(&self, all: &str, at: usize) -> bool { self.head.is_none_or(|h| all.as_bytes()[at + h..].iter().take_while(|b| b.is_ascii_digit()).count() % 3 == 0) }
    fn all<'a>(&'a self, text: &'a str) -> impl Iterator<Item = Range<usize>> + 'a { text.match_indices(self.text.as_str()).map(|(at, t)| at..at + t.len()).filter(|r| self.ends(text, r.start)) }
}
/// The ways of writing the same: without thousands and as it came, for «3.141» may be the start of «3.14159».
fn ways(text: &str) -> Vec<Needle> {
    let joined = Folded::new(text).joined().text;
    if joined.is_empty() { return vec![]; }
    let mut out = vec![Needle::new(joined)];
    if out[0].text != text {
        let digit = |back: usize| text.len().checked_sub(back).is_some_and(|n| text.as_bytes()[n].is_ascii_digit());
        if (1..=3).all(digit) && !digit(4) && digit(5) { out[0].head = Some(out[0].text.len() - 3); }
        out.push(Needle::new(text.to_owned()));
    }
    out
}
/// «37.8», of who has not finished writing «37.840».
fn unfinished(text: &str) -> Option<Needle> {
    let cut = text.rfind(['.', ',']).filter(|n| *n > 0 && text.as_bytes()[n - 1].is_ascii_digit())?;
    let rest = &text[cut + 1..];
    if rest.is_empty() || rest.len() > 2 || !rest.bytes().all(|b| b.is_ascii_digit()) { return None; }
    // Together with what follows, so that «1.037.8» loses its other point too.
    let whole = Folded::new(&format!("{}{}", &text[..=cut], &format!("{rest}000")[..3])).joined().text;
    let head = whole.len() - 3;
    Some(Needle { text: format!("{}{rest}", &whole[..head]), head: Some(head) })
}
#[derive(Default)]
struct Query { phrase: Vec<Needle>, /** The longest first: it is the one that rules out the most. */ words: Vec<Vec<Needle>> }
impl Query {
    fn new(what: &str) -> Query {
        let plain = Folded::new(what).text;
        let phrase = ways(&plain);
        let mut words: Vec<&str> = plain.split(' ').map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| !w.is_empty()).collect();
        if words.iter().any(|w| !EMPTY.contains(w)) { words.retain(|w| !EMPTY.contains(w)); }
        words.sort_by_key(|w| (std::cmp::Reverse(w.len()), *w));
        words.dedup();
        if words.len() == 1 && words[0] == plain { words.clear(); }
        Query { phrase, words: words.into_iter().map(ways).collect() }
    }
    fn unfinished(what: &str) -> Option<Query> { Some(Query { phrase: vec![unfinished(&Folded::new(what).text)?], words: vec![] }) }
}
/// Every place of any of these, in order. The text is gone over once for each: asking for the next one time after time would go to
/// its end each time for the one that is not there.
fn every(needles: &[Needle], text: &str) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = needles.iter().flat_map(|n| n.all(text)).collect();
    if needles.len() > 1 { out.sort_by_key(|r| (r.start, r.end)); }
    out
}
fn has(needles: &[Needle], text: &str) -> bool { needles.iter().any(|n| n.all(text).next().is_some()) }

/// A place of a text, in the folded one.
#[derive(Clone, Debug)]
struct Hit { piece: usize, at: Range<usize>, how: How, index: bool }
/// A document to look in.
struct Shelf { path: PathBuf, code: bool, text: Option<Arc<Text>>, /** It has a text, here or on the disk. */ read: bool }
struct Match<'a> { path: &'a Path, kind: Kind, text: Arc<Text>, named: bool, total: usize, hits: Vec<Hit> }

/// The shortest stretch that has all the words.
fn together(words: &[Vec<Needle>], text: &str) -> Option<Range<usize>> {
    let mut all: Vec<(Range<usize>, usize)> = vec![];
    for (n, word) in words.iter().enumerate() { let from = all.len(); all.extend(word.iter().flat_map(|w| w.all(text)).take(200).map(|r| (r, n))); if all.len() == from { return None; } }
    all.sort_by_key(|(r, _)| (r.start, r.end));
    let (mut count, mut missing, mut first, mut best) = (vec![0usize; words.len()], words.len(), 0, None::<Range<usize>>);
    for last in 0..all.len() {
        if count[all[last].1] == 0 { missing -= 1; }
        count[all[last].1] += 1;
        while missing == 0 {
            let end = all[first..=last].iter().map(|a| a.0.end).max().unwrap_or(0);
            let stretch = all[first].0.start..end;
            if best.as_ref().is_none_or(|b| stretch.len() < b.len()) { best = Some(stretch); }
            count[all[first].1] -= 1;
            if count[all[first].1] == 0 { missing += 1; }
            first += 1;
        }
    }
    best
}
/// The places of a document, the best first. `said` are the words its name has: with the rest in a page, that page is one.
fn hits(text: &Text, tabs: bool, query: &Query, said: &[bool], most: usize) -> (usize, Vec<Hit>) {
    let some: Vec<&Vec<Needle>> = query.words.iter().zip(said).filter(|(_, s)| !**s).map(|(w, _)| w).collect();
    let whole = has(&query.phrase, &text.fold);
    let words = !some.is_empty() && some.iter().all(|w| has(w, &text.fold));
    if !whole && !words { return (0, vec![]); }
    let mut kept: [Vec<Hit>; 6] = Default::default();
    let mut total = 0;
    for piece in 0..text.pieces.len() {
        let (all, index) = (text.piece(piece), text.pieces[piece].index);
        let mut put = |at: Range<usize>, how: How| { total += 1; let row = &mut kept[how as usize + if index { 3 } else { 0 }]; if row.len() < most { row.push(Hit { piece, at, how, index }); } };
        // Where the phrase is, in order. A cell counts once, though what it shows and the number it is both say it.
        let mut from = 0;
        let mut rows = vec![];
        if whole { for at in every(&query.phrase, all) {
            if at.start < from { continue; }
            from = if tabs { all[at.end..].find([ROW, CELL]).map_or(all.len(), |n| at.end + n) } else { at.end };
            if tabs { let row = all[..at.start].rfind(ROW).map_or(0, |n| n + 1); if rows.last() != Some(&row) { rows.push(row); } }
            put(at, How::Phrase);
        } }
        if !words || (!tabs && from > 0) { continue; }
        let mut from = 0;
        // Of a page, all of it; of a tab, the rows that have the longest word.
        for at in every(some[0], all) {
            if at.start < from { continue; }
            let unit = if tabs { all[..at.start].rfind(ROW).map_or(0, |n| n + 1)..all[at.end..].find(ROW).map_or(all.len(), |n| at.end + n) } else { 0..all.len() };
            from = unit.end;
            if rows.binary_search(&unit.start).is_ok() { continue; }
            let here = &all[unit.clone()];
            if !some.iter().all(|w| has(w, here)) { continue; }
            // With the ones of the name too, if they are also here.
            let full = if some.len() == query.words.len() { together(&query.words, here) } else { None };
            match full.filter(|s| s.len() <= NEAR && !tabs || tabs) {
                Some(s) if !tabs => put(unit.start + s.start..unit.start + s.end, How::Near),
                Some(s) => put(at, if s.len() <= NEAR { How::Near } else { How::Apart }),
                None => put(at, How::Apart),
            }
        }
    }
    let mut out: Vec<Hit> = kept.into_iter().flatten().collect();
    out.truncate(most);
    (total, out)
}
/// The words of a name, however they are joined in it. What it ends in only counts if it was written.
fn title(path: &Path, dotted: bool) -> String {
    let name = if dotted { path.file_name() } else { path.file_stem() }.unwrap_or_default().to_string_lossy().into_owned();
    let bare = Folded::new(&name).joined().text;
    let apart = Folded::new(&bare.replace(['_', '-', '.', '+'], " ")).text;
    format!("{bare}\n{apart}")
}

impl Library {
    /// The text of a document, from memory or from the disk.
    fn text(&self, path: &Path) -> Option<Arc<Text>> {
        let stamp = { let inner = lock(&self.inner); let e = inner.docs.get(path)?; if let Some(t) = &e.text { return Some(t.clone()); } e.stamp };
        if let Some((_, text)) = self.store.load(path, stamp) {
            let text = Arc::new(text);
            let mut inner = lock(&self.inner);
            if inner.docs.get(path).is_some_and(|e| e.stamp == stamp && e.text.is_none()) { Library::hold(&mut inner, path, Some(text.clone())); }
            return Some(text);
        }
        // Somebody emptied the disk: it is read again the next time.
        if let Some(e) = lock(&self.inner).docs.get_mut(path).filter(|e| e.stamp == stamp) { (e.checked, e.state) = (false, State::Waiting); }
        None
    }
    /// Looks for it in every document, without minding capitals, accents nor how the thousands are written. `most` is how many places
    /// are shown among all; the best documents have more of them.
    pub fn search(&self, what: &str, most: usize) -> Found { self.look(what, Ask { most, each: most, code: false }) }
    pub fn look(&self, what: &str, ask: Ask) -> Found {
        let mut found = self.pass(&Query::new(what), what, ask);
        if found.docs == 0 && let Some(query) = Query::unfinished(what) { found = self.pass(&query, what, ask); }
        found
    }
    /// What one document has. `Err` if its text is not there any more.
    fn one<'a>(&self, shelf: &'a Shelf, query: &Query, dotted: bool, ask: Ask) -> Option<Result<(bool, Match<'a>), ()>> {
        let kind = kind(&shelf.path)?;
        let title = title(&shelf.path, dotted);
        let said: Vec<bool> = query.words.iter().map(|w| has(w, &title)).collect();
        let named = has(&query.phrase, &title) || (!said.is_empty() && said.iter().all(|s| *s));
        let text = shelf.text.clone().or_else(|| if shelf.read { self.text(&shelf.path) } else { None });
        if text.is_none() && shelf.read && !named { return Some(Err(())); }
        let text = text.unwrap_or_default();
        let whole = vec![false; said.len()];
        let (total, hits) = hits(&text, matches!(kind, Kind::Sheet), query, if named { &whole } else { &said }, ask.each.min(ask.most));
        (named || total > 0).then_some(Ok((shelf.code, Match { path: &shelf.path, kind, text, named, total, hits })))
    }
    fn pass(&self, query: &Query, what: &str, ask: Ask) -> Found {
        if query.phrase.is_empty() || ask.most == 0 { return Found::default(); }
        let (mut all, mut bytes, mut unread) = (vec![], 0, 0);
        for (path, e) in &lock(&self.inner).docs {
            if e.code && !ask.code { continue; }
            if e.state.waits() && e.text.is_none() { unread += 1; }
            bytes += e.text.as_ref().map_or(e.stamp.size.min(100_000) as usize, |t| t.fold.len());
            all.push(Shelf { path: path.clone(), code: e.code, text: e.text.clone(), read: e.state.is_read() || matches!(e.state, State::Reading { .. }) && e.checked });
        }
        let dotted = what.contains('.');
        let one = |shelf| self.one(shelf, query, dotted, ask);
        let hands = if bytes > SHARE { std::thread::available_parallelism().map_or(1, |n| n.get().min(HANDS)) } else { 1 };
        // Dealt like cards: the long ones, which often are together, do not all fall to the same one.
        let mut matches: Vec<Result<(bool, Match), ()>> = if hands == 1 { all.iter().filter_map(one).collect() } else {
            std::thread::scope(|s| {
                let one = &one;
                let parts: Vec<_> = (0..hands).map(|n| { let all = &all; s.spawn(move || all.iter().skip(n).step_by(hands).filter_map(one).collect::<Vec<_>>()) }).collect();
                parts.into_iter().flat_map(|p| p.join().unwrap_or_default()).collect()
            })
        };
        let before = matches.len();
        matches.retain(Result::is_ok);
        unread += before - matches.len();
        let mut matches: Vec<(bool, Match)> = matches.into_iter().flatten().collect();
        // A name that says it is worth as much as the phrase inside. Those of a program go after those of a person.
        let rank = |m: &Match| if m.named { 0 } else { m.hits.first().map_or(9, |h| h.how as usize + if h.index { 3 } else { 0 }) };
        matches.sort_by(|(ac, a), (bc, b)| (ac, rank(a), !a.named, std::cmp::Reverse(a.total), a.path).cmp(&(bc, rank(b), !b.named, std::cmp::Reverse(b.total), b.path)));
        let mut out = Found { total: matches.iter().map(|m| m.1.total).sum(), docs: matches.len(), unread, groups: vec![] };
        matches.truncate(ask.most);
        let mut left = ask.most;
        let mut share: Vec<usize> = matches.iter().map(|(_, m)| { let n = m.hits.len().min(FIRST).min(left); left -= n; n }).collect();
        for ((_, m), n) in matches.iter().zip(&mut share) { let more = (m.hits.len() - *n).min(left); *n += more; left -= more; }
        for ((_, m), n) in matches.iter().zip(share) {
            out.groups.push(Group { path: m.path.into(), name: m.path.file_name().unwrap_or_default().to_string_lossy().into_owned(), kind: m.kind, named: m.named, total: m.total, places: self.places(m, &m.hits[..n], query) });
        }
        out
    }
    /// Each place as it is in the document. The pieces are read from the disk, each one once.
    fn places(&self, m: &Match, hits: &[Hit], query: &Query) -> Vec<Place> {
        let mut read: BTreeMap<usize, Option<Raw>> = BTreeMap::new();
        hits.iter().filter_map(|hit| {
            let raw = read.entry(hit.piece).or_insert_with(|| Raw::new(self.store.raw(&m.text, hit.piece)?, m.text.piece(hit.piece), m.kind)).as_ref()?;
            if matches!(m.kind, Kind::Sheet) { cell(m, hit, raw, query) } else { page(m, hit, raw, query) }
        }).collect()
    }
}
/// A piece as it is, with what takes a place of the folded one to it. Of a tab, where each of its rows starts in both.
struct Raw { text: String, folded: Option<Folded>, rows: Vec<(usize, usize)> }
impl Raw {
    fn new(text: String, fold: &str, kind: Kind) -> Option<Raw> {
        if matches!(kind, Kind::Sheet) {
            let starts = |t: &str| -> Vec<usize> { std::iter::once(0).chain(t.match_indices(ROW).map(|(n, _)| n + 1)).collect() };
            let (raw, folded) = (starts(&text), starts(fold));
            return (raw.len() == folded.len()).then(|| Raw { rows: folded.into_iter().zip(raw).collect(), text, folded: None });
        }
        // The document was read again in the meantime: these places are of the one before.
        let folded = Folded::new(&text).joined();
        (folded.text == fold).then_some(Raw { text, folded: Some(folded), rows: vec![] })
    }
}
/// What a link looks for in the page: the letters as they are there, in one line. Asterisks and the like are not on the paper.
fn clean(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut all = raw.chars().peekable();
    while let Some(c) = all.next() {
        if matches!(c, '\u{ad}' | '*' | '`') || (c == '-' && all.peek() == Some(&'\n') && out.ends_with(char::is_alphabetic) && { all.next(); true }) { continue; }
        if c.is_whitespace() { if !out.is_empty() && !out.ends_with(' ') { out.push(' '); } } else { out.push(c); }
    }
    out.trim_end().to_owned()
}
/// What matches in a line that is shown.
fn marks(query: &Query, how: How, line: &str) -> Vec<Range<usize>> {
    let folded = Folded::new(line).joined();
    let needles: Vec<&Needle> = if how == How::Phrase { query.phrase.iter().collect() } else { query.words.iter().flatten().collect() };
    let mut out: Vec<Range<usize>> = needles.into_iter().flat_map(|n| n.all(&folded.text)).filter_map(|r| folded.raw(r)).collect();
    out.sort_by_key(|r| (r.start, r.end));
    out.dedup_by(|b, a| if b.start <= a.end { a.end = a.end.max(b.end); true } else { false });
    out
}
fn page(m: &Match, hit: &Hit, raw: &Raw, query: &Query) -> Option<Place> {
    let folded = raw.folded.as_ref()?;
    let at = folded.raw(hit.at.clone())?;
    let piece = &m.text.pieces[hit.piece];
    let (around, whole) = fold::around(&raw.text, at.clone(), REACH);
    let marks = if hit.how == How::Phrase { vec![whole] } else { marks(query, hit.how, &around) };
    // The longest stretch that the viewer has in one piece: a paragraph of a document, or all of a page.
    let said = &raw.text[at.clone()];
    let paged = matches!(m.kind, Kind::Pdf);
    let find = if hit.how == How::Near && (said.contains("\n\n") || (!paged && said.contains(['\n', '|']))) { query.words.iter().find_map(|w| every(w, &folded.text[hit.at.clone()]).into_iter().next()).and_then(|r| folded.raw(hit.at.start + r.start..hit.at.start + r.end)).map_or(String::new(), |r| clean(&raw.text[r])) } else { clean(said) };
    let (spot, url) = match m.kind {
        Kind::Pdf => (Spot::Page(hit.piece + 1), tools::page_url(m.path, hit.piece, if piece.seen { "" } else { &find })),
        Kind::Slides => (Spot::Slide(hit.piece + 1), tools::find_url(m.path, &find)),
        _ => (Spot::Part { part: hit.piece + 1, section: tools::section(&raw.text[..at.start]).or_else(|| Some(piece.name.clone()).filter(|n| !n.is_empty())) }, tools::find_url(m.path, &find)),
    };
    Some(Place { spot, how: hit.how, index: hit.index, seen: piece.seen, around, marks, url })
}
fn cell(m: &Match, hit: &Hit, raw: &Raw, query: &Query) -> Option<Place> {
    let row = raw.rows.partition_point(|r| r.0 <= hit.at.start) - 1;
    let (fold_from, raw_from) = raw.rows[row];
    let line = &raw.text[raw_from..raw.rows.get(row + 1).map_or(raw.text.len(), |r| r.1 - 1)];
    let column = m.text.piece(hit.piece)[fold_from..hit.at.start].matches(CELL).count();
    let cells: Vec<&str> = line.split(CELL).map(|c| c.split(PLAIN).next().unwrap_or("")).collect();
    let value = (*cells.get(column)?).to_owned();
    // The cell, and around it as much of its row as fits.
    let (mut from, mut to, mut long) = (column, column + 1, value.len());
    loop {
        let before = from;
        if from > 0 && long + cells[from - 1].len() <= WIDE { from -= 1; long += cells[from].len() + 3; }
        let grown = to < cells.len() && long + cells[to].len() <= WIDE;
        if grown { long += cells[to].len() + 3; to += 1; }
        if from == before && !grown { break; }
    }
    let (mut around, mut mine) = (String::from(if from > 0 { "… | " } else { "" }), 0..0);
    for (n, text) in cells[from..to].iter().enumerate().filter(|(n, c)| from + n == column || !c.is_empty()) {
        if !around.is_empty() && !around.ends_with("| ") { around.push_str(" | "); }
        let start = around.len();
        around.extend(text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }));
        if from + n == column { mine = start..around.len(); }
    }
    if to < cells.len() { around.push_str(" | …"); }
    let mut marks = marks(query, hit.how, &around);
    if hit.how == How::Phrase { marks.retain(|r| r.start >= mine.start && r.end <= mine.end); }
    // It was found by the number it is, not by how it is shown.
    if marks.is_empty() { marks.push(mine); }
    let (tab, cell) = (m.text.pieces[hit.piece].name.clone(), sheet::cell(row, column));
    let url = tools::cell_url(m.path, &tab, &cell);
    Some(Place { spot: Spot::Cell { tab, cell, value }, how: hit.how, index: false, seen: false, around, marks, url })
}
