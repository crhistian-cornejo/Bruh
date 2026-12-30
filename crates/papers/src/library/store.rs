//! What was read of each document, on the disk: a file for each one, named after its path, so two folders that share a document
//! share its text. It is only a copy of what the documents say: whatever is damaged or of another version is read again.
//!
//! A file is two lines of JSON (whose it is, and what it has) and then the text as it is and the text to search in, one after
//! another: a piece is read without going over the rest.
use super::State;
use crate::fold::Folded;
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, fs, io::{BufRead, Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}}};

/// Goes up when documents are read or folded in another way: what an older one kept is not used.
const VERSION: u32 = 1;
/// Between the rows of a sheet, between its cells, and between what a cell shows and the number it is.
pub(super) const ROW: char = '\u{1d}';
pub(super) const CELL: char = '\u{1f}';
pub(super) const PLAIN: char = '\u{1e}';
/// The most of a document that is kept. A plain text is read up to 20 MB, so no text that can be read is cut.
pub(super) const TEXT: usize = 24_000_000;
/// The most that stays in memory of what the disk would not take.
const LOOSE: usize = 128_000_000;

/// How a file was when it was read: when either changes, it is read again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Stamp { #[serde(default)] pub size: u64, /** In nanoseconds since 1970. */ #[serde(default)] pub when: u64 }
/// A page, a slide, a tab or a part.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Piece {
    /// How long it is, as it is and folded.
    #[serde(default)] pub raw: usize, #[serde(default)] pub fold: usize,
    /// The tab, or the heading a part begins under.
    #[serde(default, skip_serializing_if = "String::is_empty")] pub name: String,
    /// It is a table of contents.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub index: bool,
    /// An eye read it from its picture.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub seen: bool,
    #[serde(skip)] pub raw_at: usize, #[serde(skip)] pub fold_at: usize,
}
#[derive(Serialize, Deserialize)]
struct Tag { #[serde(default)] v: u32, #[serde(default)] path: String }
/// What is known of a document besides its text.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Head {
    #[serde(default)] pub stamp: Stamp,
    #[serde(default)] pub state: State,
    /// The pages before this one have been looked at with an eye, and how many of the rest it has to look at.
    #[serde(default)] pub looked: usize, #[serde(default)] pub todo: usize,
    /// Of its text: they are put when it is kept.
    #[serde(default)] pub pieces: Vec<Piece>, #[serde(default)] pub sum: u64,
}
/// What is searched. The text as it is stays on the disk until a piece of it has to be shown.
#[derive(Debug, Default)]
pub(super) struct Text { pub fold: String, pub pieces: Vec<Piece>, key: u64, at: u64 }
impl Text {
    pub fn piece(&self, at: usize) -> &str { let p = &self.pieces[at]; &self.fold[p.fold_at..p.fold_at + p.fold] }
}

/// A text while it is put together.
#[derive(Default)]
pub(super) struct Draft { raw: String, fold: String, pieces: Vec<Piece>, /** It was longer than what is kept. */ pub cut: bool }
impl Draft {
    /// A page, a slide or a part.
    pub fn page(&mut self, name: &str, raw: &str, seen: bool) {
        let raw = self.room(raw);
        let fold = Folded::new(raw).joined().text;
        self.pieces.push(Piece { raw: raw.len(), fold: fold.len(), name: name.into(), index: crate::tools::contents(raw), seen, ..Piece::default() });
        self.raw.push_str(raw);
        self.fold.push_str(&fold);
    }
    /// A tab. Each row is folded on its own, so that it can be found again on its own.
    pub fn tab(&mut self, name: &str, rows: impl Iterator<Item = String>) {
        let (raw_from, fold_from) = (self.raw.len(), self.fold.len());
        for (n, row) in rows.enumerate() {
            if self.raw.len() + row.len() + 1 > TEXT { self.cut = true; break; }
            if n > 0 { self.raw.push(ROW); self.fold.push(ROW); }
            self.raw.push_str(&row);
            self.fold.push_str(&Folded::new(&row).joined().text);
        }
        self.pieces.push(Piece { raw: self.raw.len() - raw_from, fold: self.fold.len() - fold_from, name: name.into(), ..Piece::default() });
    }
    fn room<'a>(&mut self, raw: &'a str) -> &'a str {
        let left = TEXT.saturating_sub(self.raw.len());
        if raw.len() <= left { return raw; }
        self.cut = true;
        &raw[..(0..=left).rev().find(|n| raw.is_char_boundary(*n)).unwrap_or(0)]
    }
    /// Whether it says nothing at all.
    pub fn is_empty(&self) -> bool { !self.fold.contains(|c: char| !c.is_whitespace() && !matches!(c, ROW | CELL | PLAIN)) }
}

/// The name of a file for a path. It does not have to be a secret nor to stand an attack: whose it is is written inside.
fn key(path: &Path) -> u64 { path.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)) }
/// Tells a damaged text from a whole one.
fn sum(parts: [&[u8]; 2]) -> u64 {
    let mut h = 0x9e37_79b9_7f4a_7c15u64;
    let mut mix = |n: u64| h = (h ^ n).wrapping_mul(0x100_0000_01b3).rotate_left(23);
    for part in parts {
        mix(part.len() as u64);
        let mut words = part.chunks_exact(8);
        for w in &mut words { mix(u64::from_le_bytes([w[0], w[1], w[2], w[3], w[4], w[5], w[6], w[7]])); }
        for b in words.remainder() { mix(u64::from(*b)); }
    }
    h
}
/// Puts each piece where it is. `None` if they do not add up to what there is.
fn placed(pieces: &mut [Piece], raw: usize, fold: usize) -> Option<()> {
    let (mut a, mut b) = (0usize, 0usize);
    for p in pieces { (p.raw_at, p.fold_at) = (a, b); a = a.checked_add(p.raw)?; b = b.checked_add(p.fold)?; }
    (a == raw && b == fold).then_some(())
}

/// The list of a folder, to show it before looking at the disk again.
#[derive(Serialize, Deserialize)]
struct Folder { #[serde(default)] v: u32, #[serde(default)] folder: String, #[serde(default)] documents: Vec<Row> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Row { pub path: String, #[serde(default)] pub stamp: Stamp, #[serde(default)] pub state: State, #[serde(default)] pub code: bool, #[serde(default)] pub todo: usize }

/// It is not in `vistas`, which is emptied by its age and its size: what an eye read took a second for each page. Without a folder of
/// its own, or when the disk is full, it keeps things in memory.
pub(super) struct Store { folder: Option<PathBuf>, loose: Mutex<HashMap<u64, Arc<Vec<u8>>>> }
impl Store {
    pub fn new(home: Option<&Path>) -> Store { Store { folder: home.map(|h| h.join("biblioteca")), loose: Mutex::default() } }
    fn file(&self, key: u64) -> Option<PathBuf> { Some(self.folder.as_ref()?.join(format!("{key:016x}.texto"))) }
    fn list(&self, root: &Path) -> Option<PathBuf> { Some(self.folder.as_ref()?.join(format!("{:016x}.carpeta", key(root)))) }

    /// Keeps what a document says. `None` if there is nowhere to.
    pub fn put(&self, path: &Path, mut head: Head, mut draft: Draft) -> Option<Text> {
        placed(&mut draft.pieces, draft.raw.len(), draft.fold.len())?;
        (head.sum, head.pieces) = (sum([draft.raw.as_bytes(), draft.fold.as_bytes()]), draft.pieces);
        let mut out = serde_json::to_vec(&Tag { v: VERSION, path: path.to_string_lossy().into() }).ok()?;
        out.push(b'\n');
        serde_json::to_writer(&mut out, &head).ok()?;
        out.push(b'\n');
        let (key, at) = (key(path), out.len() as u64);
        out.extend_from_slice(draft.raw.as_bytes());
        drop(draft.raw);
        out.extend_from_slice(draft.fold.as_bytes());
        let mut loose = super::lock(&self.loose);
        loose.remove(&key);
        if !self.file(key).is_some_and(|file| write(&file, &out).is_ok()) {
            // What is on the disk is of an older one.
            if let Some(file) = self.file(key) { let _ = fs::remove_file(file); }
            if loose.values().map(|v| v.len()).sum::<usize>() + out.len() > LOOSE { return None; }
            loose.insert(key, Arc::new(out));
        }
        Some(Text { fold: draft.fold, pieces: head.pieces, key, at })
    }
    /// What was kept of a document, if it is whole and the document has not changed since.
    pub fn load(&self, path: &Path, stamp: Stamp) -> Option<(Head, Text)> {
        let key = key(path);
        let all = self.bytes(key)?;
        let mut lines = all.splitn(3, |b| *b == b'\n');
        let (tag, head, body) = (lines.next()?, lines.next()?, lines.next()?);
        let tag: Tag = serde_json::from_slice(tag).ok()?;
        if tag.v != VERSION || tag.path != path.to_string_lossy() { return None; }
        let mut head: Head = serde_json::from_slice(head).ok()?;
        if head.stamp != stamp { return None; }
        let raw = head.pieces.iter().try_fold(0usize, |n, p| n.checked_add(p.raw)).filter(|n| *n <= body.len())?;
        let (raw, fold) = body.split_at(raw);
        placed(&mut head.pieces, raw.len(), fold.len())?;
        if sum([raw, fold]) != head.sum { return None; }
        let fold = std::str::from_utf8(fold).ok()?;
        if head.pieces.iter().any(|p| !fold.is_char_boundary(p.fold_at)) { return None; }
        let text = Text { fold: fold.to_owned(), pieces: std::mem::take(&mut head.pieces), key, at: (all.len() - body.len()) as u64 };
        Some((head, text))
    }
    fn bytes(&self, key: u64) -> Option<Arc<Vec<u8>>> {
        if let Some(all) = super::lock(&self.loose).get(&key) { return Some(all.clone()); }
        fs::read(self.file(key)?).ok().map(Arc::new)
    }
    /// A piece as it is in the document.
    pub fn raw(&self, text: &Text, piece: usize) -> Option<String> {
        let p = text.pieces.get(piece)?;
        let at = text.at + p.raw_at as u64;
        if let Some(all) = super::lock(&self.loose).get(&text.key) { return all.get(at as usize..at as usize + p.raw).and_then(|b| std::str::from_utf8(b).ok()).map(str::to_owned); }
        let mut file = fs::File::open(self.file(text.key)?).ok()?;
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut out = Vec::with_capacity(p.raw);
        file.take(p.raw as u64).read_to_end(&mut out).ok()?;
        String::from_utf8(out).ok().filter(|t| t.len() == p.raw)
    }
    pub fn forget(&self, path: &Path) {
        let key = key(path);
        super::lock(&self.loose).remove(&key);
        if let Some(file) = self.file(key) { let _ = fs::remove_file(file); }
    }

    pub fn rows(&self, root: &Path) -> Vec<Row> {
        let read = || {
            let all: Folder = serde_json::from_slice(&fs::read(self.list(root)?).ok()?).ok()?;
            (all.v == VERSION && all.folder == root.to_string_lossy()).then_some(all.documents)
        };
        // What is listed is under the folder, whatever the file says.
        read().unwrap_or_default().into_iter().filter(|r| Path::new(&r.path).starts_with(root)).collect()
    }
    pub fn keep_rows(&self, root: &Path, documents: Vec<Row>) {
        let Some(file) = self.list(root) else { return };
        // A folder without documents leaves nothing behind.
        if documents.is_empty() { let _ = fs::remove_file(file); return; }
        if let Ok(all) = serde_json::to_vec(&Folder { v: VERSION, folder: root.to_string_lossy().into(), documents }) { let _ = write(&file, &all); }
    }
    /// Takes away what is of documents and folders that are no longer there, once each time Bruh is opened.
    pub fn sweep(&self) {
        static SWEPT: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);
        let Some(folder) = &self.folder else { return };
        if !super::lock(&SWEPT).get_or_insert_default().insert(folder.clone()) { return; }
        self.clean();
    }
    pub(super) fn clean(&self) {
        let Some(folder) = &self.folder else { return };
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let file = entry.path();
            let old = match file.extension().and_then(|e| e.to_str()) {
                Some("texto") => {
                    let mut line = vec![];
                    let read = fs::File::open(&file).is_ok_and(|f| std::io::BufReader::new(f.take(64_000)).read_until(b'\n', &mut line).is_ok());
                    read && serde_json::from_slice::<Tag>(&line).map_or(true, |t| t.v != VERSION || gone(Path::new(&t.path)))
                }
                Some("carpeta") => fs::read(&file).is_ok_and(|all| serde_json::from_slice::<Folder>(&all).map_or(true, |f| f.v != VERSION || gone(Path::new(&f.folder)))),
                // Of a Bruh that was closed while it wrote.
                Some("nuevo") => entry.metadata().and_then(|m| m.modified()).is_ok_and(|w| w.elapsed().is_ok_and(|e| e.as_secs() > 3_600)),
                _ => false,
            };
            if old { let _ = fs::remove_file(file); }
        }
    }
}
/// Whether a document is no longer there. One on a disk that is not plugged in still is.
pub(super) fn gone(path: &Path) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    if !matches!(fs::symlink_metadata(path), Err(e) if matches!(e.kind(), NotFound | NotADirectory)) { return false; }
    path.ancestors().skip(1).find(|a| a.exists()).is_some_and(|near| near.parent().is_some() && !["/Volumes", "/mnt", "/media", "/run/media"].iter().any(|m| near == Path::new(m) || (m.ends_with("media") && near.parent() == Some(Path::new(m)))))
}
/// Only for this user, whole beside the old one and then in its place. What is lost if the light goes is read again.
fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static TURN: AtomicU64 = AtomicU64::new(0);
    let folder = path.parent().ok_or(std::io::ErrorKind::NotFound)?;
    let mut make = fs::DirBuilder::new();
    make.recursive(true);
    #[cfg(unix)]
    { use std::os::unix::fs::DirBuilderExt; make.mode(0o700); }
    make.create(folder)?;
    let near = folder.join(format!(".{}.{}.nuevo", std::process::id(), TURN.fetch_add(1, Ordering::Relaxed)));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
    let done = options.open(&near).and_then(|mut f| f.write_all(bytes)).and_then(|()| fs::rename(&near, path));
    if done.is_err() { let _ = fs::remove_file(&near); }
    done
}
