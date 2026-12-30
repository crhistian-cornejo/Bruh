//! What a document says, taken out of it once: its pages, its tabs or its parts. What cannot be read says why.
use super::{State, store::{CELL, Draft, Head, PLAIN, ROW, Stamp}};
use crate::{Kind, fold::Folded, pdf::{Paper, Picture}, sheet::Book, tools};
use std::{fs::File, io::{Read as _, Seek as _, SeekFrom}, path::Path, time::{Duration, Instant}};

/// Reads what is written in a picture. The engine has none of its own: the app lends it the one of the system.
pub trait Eye: Send + Sync {
    /// The lines written in it, one under another; empty if there is nothing to read. `None` if it could not look now: the
    /// document stays scanned and is tried again another time.
    fn read(&self, picture: &Picture) -> Option<String>;
}

/// The most of a file that is opened, by what it is. They are the ceilings of who reads it, known before opening it.
const PDF: u64 = 300_000_000;
const SHEET: u64 = 80_000_000;
const PLAIN_TEXT: u64 = 20_000_000;
/// A PDF keeps every page it has read, with the place of each letter. It is opened again after these, so that a long book does not
/// fill the memory.
const AGAIN: usize = 200;
/// How wide a page is drawn for the eye: about 200 dots an inch, where Vision reads the small print of an invoice.
const WIDE: f32 = 1_700.0;
/// A page with fewer letters than these may be a picture with a number under it: the eye looks at it too.
const FAINT: usize = 20;
/// How often what an eye has read is kept, to go on from there another time.
const KEEP: Duration = Duration::from_secs(5);

pub(super) enum Outcome { Done(Head, Draft), /** Another try may go better: it is not kept. */ Later(String), Stopped }

/// Says how far it is, and answers whether to go on.
pub(super) type Beat<'a> = &'a dyn Fn(usize, usize) -> bool;

fn only(state: State, stamp: Stamp) -> Outcome { Outcome::Done(Head { stamp, state, ..Head::default() }, Draft::default()) }
/// Those who read say it with words. These are theirs.
fn why(said: String) -> State {
    if [t!("El PDF tiene contraseña. Ábrelo en su app."), t!("La hoja tiene contraseña. Ábrela en su app.")].contains(&said.as_str()) { return State::Locked; }
    if [t!("Es demasiado grande para leerlo aquí. Ábrelo en su app."), t!("Es demasiado grande para leerlo aquí."), t!("El libro es demasiado grande para leerlo aquí."), t!("La presentación es demasiado grande para leerla aquí.")].contains(&said.as_str()) { return State::Big; }
    State::Broken(said)
}
/// A document of Office with a password is another kind of file, which says so inside; one of OpenDocument says it in its list.
fn locked(path: &Path, end: &str) -> bool {
    if matches!(end, "odt" | "ods") { return crate::office::open(path).ok().and_then(|mut z| crate::office::piece(&mut z, "META-INF/manifest.xml")).is_some_and(|m| m.contains("encryption-data")); }
    if !matches!(end, "docx" | "docm" | "pptx" | "pptm" | "xlsx" | "xlsm" | "xlsb") { return false; }
    let Ok(mut file) = File::open(path) else { return false };
    let mut first = [0; 8];
    if file.read_exact(&mut first).is_err() || first != [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1] { return false; }
    let name: Vec<u8> = "EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let says = |part: Vec<u8>| part.windows(name.len()).any(|w| w == name);
    let (mut head, mut tail) = (vec![], vec![]);
    // The list of what it has is near the start or at the end.
    let _ = file.by_ref().take(1 << 20).read_to_end(&mut head);
    let long = file.metadata().map_or(0, |m| m.len());
    let _ = file.seek(SeekFrom::Start(long.saturating_sub(1 << 20))).and_then(|_| file.take(1 << 20).read_to_end(&mut tail));
    says(head) || says(tail)
}

/// Never fails for the rest: whatever happens inside, it is this document that cannot be read.
pub(super) fn read(path: &Path, kind: Kind, stamp: Stamp, beat: Beat) -> Outcome {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| open(path, kind, stamp, beat))).unwrap_or_else(|_| only(State::Broken(t!("Está dañado y no se puede leer.").into()), stamp))
}
fn open(path: &Path, kind: Kind, stamp: Stamp, beat: Beat) -> Outcome {
    let end = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // Whether it can be opened now says nothing of the document.
    if !path.is_dir() && let Err(e) = File::open(path) { return Outcome::Later(if e.kind() == std::io::ErrorKind::PermissionDenied { t!("No tengo permiso para abrirlo.").into() } else { e.to_string() }); }
    let most = match (kind, end.as_str()) { (Kind::Pdf, "pdf") => PDF, (Kind::Sheet, _) => SHEET, (Kind::Text, _) | (_, "rtf") => PLAIN_TEXT, _ => u64::MAX };
    if stamp.size > most { return only(State::Big, stamp); }
    if stamp.size == 0 && !path.is_dir() { return only(State::Empty, stamp); }
    if locked(path, &end) { return only(State::Locked, stamp); }
    match kind {
        Kind::Pdf => paper(path, stamp, beat),
        Kind::Sheet => book(path, stamp, beat),
        _ => parts(path, kind, &end, stamp, beat),
    }
}

fn letters(text: &str) -> usize { text.chars().filter(|c| c.is_alphanumeric()).take(FAINT).count() }
/// The pages of a PDF: what each says, and whether an eye read it.
type Pages = Vec<(String, bool)>;
/// What it is once `looked` pages have been looked at.
fn settle(pages: Pages, looked: usize, stamp: Stamp) -> (Head, Draft) {
    let blank = |p: &(String, bool)| p.0.trim().is_empty();
    let (total, seen) = (pages.len(), pages.iter().any(|p| p.1));
    let (left, todo) = (pages.iter().skip(looked).filter(|p| blank(p)).count(), pages.iter().skip(looked).filter(|p| letters(&p.0) < FAINT).count());
    let mut draft = Draft::default();
    for (text, seen) in &pages { draft.page("", text, *seen); }
    let state = if pages.iter().all(blank) { if left > 0 { State::Scanned { pages: total } } else { State::Empty } }
        else if seen { State::Seen { parts: total, blank: left, cut: draft.cut } } else { State::Ready { parts: total, blank: left, cut: draft.cut } };
    (Head { stamp, state, looked, todo, ..Head::default() }, draft)
}
fn paper(path: &Path, stamp: Stamp, beat: Beat) -> Outcome {
    let mut paper = match Paper::open(path) { Ok(p) => p, Err(e) => return only(why(e), stamp) };
    let total = paper.len();
    let mut pages: Pages = Vec::with_capacity(total);
    for page in 0..total {
        if page > 0 && page % AGAIN == 0 { paper = match Paper::open(path) { Ok(p) => p, Err(e) => return Outcome::Later(e) }; }
        if !beat(page, total) { return Outcome::Stopped; }
        pages.push((paper.words(page).text.clone(), false));
    }
    let (head, draft) = settle(pages, 0, stamp);
    Outcome::Done(head, draft)
}
/// Goes on looking at the pages that say little or nothing. `keep` takes what there is every so often, at the end and when it is stopped.
pub(super) fn look(path: &Path, head: &Head, mut pages: Pages, eye: &dyn Eye, beat: Beat, keep: &mut dyn FnMut(Head, Draft)) {
    let Ok(paper) = std::panic::catch_unwind(|| Paper::open(path)).unwrap_or_else(|_| Err(String::new())) else { return };
    let (total, mut kept) = (pages.len().min(paper.len()), Instant::now());
    let (mut looked, mut read_one) = (head.looked, false);
    while looked < total {
        if letters(&pages[looked].0) < FAINT {
            // Never without having read at least one: whoever is asked again and again would never get to the end.
            if !beat(looked, total) && read_one { break; }
            read_one = true;
            let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match paper.draw(looked, WIDE) { Some(picture) => eye.read(&picture), None => Some(String::new()) }));
            // It cannot look now. A page that makes it fail, on the other hand, would make it fail again.
            let Some(text) = read.unwrap_or_else(|_| Some(String::new())) else { break };
            if letters(&text) > letters(&pages[looked].0) || text.trim().len() > pages[looked].0.trim().len() { pages[looked] = (text, true); }
        }
        looked += 1;
        if looked < total && kept.elapsed() > KEEP { let (h, d) = settle(pages.clone(), looked, head.stamp); keep(h, d); kept = Instant::now(); }
    }
    // The pages that are no longer there cannot be looked at.
    if looked == total { looked = pages.len(); }
    let (head, draft) = settle(pages, looked, head.stamp);
    keep(head, draft);
}

fn book(path: &Path, stamp: Stamp, beat: Beat) -> Outcome {
    let mut book = match Book::open(path) { Ok(b) => b, Err(e) => return only(why(e), stamp) };
    let total = book.names.len();
    let (mut draft, mut failed, mut cut) = (Draft::default(), None, false);
    for at in 0..total {
        if !beat(at, total) { return Outcome::Stopped; }
        let name = book.names[at].clone();
        let tab = match book.tab(at) { Ok(t) => t, Err(e) => { failed = Some(e); draft.tab(&name, std::iter::empty()); continue; } };
        cut |= tab.cut;
        let clean = |t: &str| t.replace([ROW, CELL, PLAIN, '\u{1c}'], " ").trim().to_owned();
        draft.tab(&name, tab.rows.iter().enumerate().map(|(r, row)| {
            let wide = row.iter().rposition(|c| !c.is_empty()).map_or(0, |n| n + 1);
            row[..wide].iter().enumerate().map(|(c, value)| {
                let shown = clean(value);
                // A price is shown as «1.350,50 €» and is 1350.5: it is found by both.
                match tab.plain.get(&(r, c)).map(|n| clean(n)).filter(|n| !Folded::new(&shown).joined().text.contains(&Folded::new(n).joined().text)) { Some(n) => format!("{shown}{PLAIN}{n}"), None => shown }
            }).collect::<Vec<_>>().join("\u{1f}")
        }));
    }
    let empty = draft.is_empty();
    let state = match failed { Some(e) if empty => why(e), _ if empty => State::Empty, _ => State::Ready { parts: total, blank: 0, cut: cut || draft.cut } };
    Outcome::Done(Head { stamp, state, ..Head::default() }, draft)
}

fn parts(path: &Path, kind: Kind, end: &str, stamp: Stamp, beat: Beat) -> Outcome {
    if !beat(0, 1) { return Outcome::Stopped; }
    let parts = match tools::parts(path, kind) { Ok(p) => p, Err(e) => return only(why(e), stamp) };
    let marked = matches!(kind, Kind::Words | Kind::Slides) || matches!(end, "md" | "markdown");
    let (mut draft, mut under) = (Draft::default(), String::new());
    for part in &parts {
        // The asterisks of a bold word are not of what it says, and whoever looks for the phrase does not write them.
        draft.page(&under, &if marked { part.replace("**", "") } else { part.clone() }, false);
        if let Some(s) = tools::section(part) { under = s; }
    }
    let state = if draft.is_empty() { State::Empty } else { State::Ready { parts: parts.len(), blank: 0, cut: draft.cut } };
    Outcome::Done(Head { stamp, state, ..Head::default() }, draft)
}
