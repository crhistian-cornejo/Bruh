//! The documents of a folder, already read: what each one says is kept on the disk, so looking for something in all of them does
//! not open any. Only what is new or has changed is read again, away from the window and a few at a time.
//!
//! `walk` finds the documents, `read` takes out what they say, `store` keeps it, `work` does it all in the background and `search`
//! looks in it. A `Library` is what the rest of Bruh sees.
mod read;
mod search;
mod store;
#[cfg(test)]
mod tests;
mod walk;
mod work;
pub use read::Eye;
pub use search::{Ask, Found, Group, How, Place, Spot};
pub use walk::Reach;

use crate::{Kind, kind};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::{Arc, Condvar, Mutex, MutexGuard, Weak, atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use store::{Head, Row, Stamp, Store, Text};

/// The most text that stays in memory for searching: some 4,000 documents of ten pages. The rest is read from the disk each time.
const HELD: usize = 128_000_000;

/// How a document is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    /// Not read yet.
    #[default] Waiting,
    /// How many of its pages or tabs are read.
    Reading { done: usize, total: usize },
    /// `parts` are its pages, tabs, slides or parts. `blank` are the pages with nothing written that no eye has looked at.
    /// `cut` is when it was too long to be kept whole.
    Ready { #[serde(default)] parts: usize, #[serde(default)] blank: usize, #[serde(default)] cut: bool },
    /// The same, when what some of its pages say was read from their picture.
    Seen { #[serde(default)] parts: usize, #[serde(default)] blank: usize, #[serde(default)] cut: bool },
    /// Only pictures, and no eye has looked at them.
    Scanned { #[serde(default)] pages: usize },
    /// It has a password.
    Locked,
    /// It says nothing.
    Empty,
    /// It cannot be read, and why.
    Broken(String),
    /// It is bigger than what is opened here.
    Big,
    /// Its content is in the cloud. Bringing it is for the user to decide: it may be gigabytes.
    Away,
}
impl State {
    /// Whether there is something in it to look for.
    pub fn is_read(&self) -> bool { matches!(self, State::Ready { .. } | State::Seen { .. }) }
    fn waits(&self) -> bool { matches!(self, State::Waiting | State::Reading { .. }) }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Doc { pub path: PathBuf, pub name: String, pub kind: Kind, pub size: u64, pub modified: SystemTime, pub state: State }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress { pub done: usize, pub total: usize, /** Those being read or about to be, with an eye or without. */ pub left: usize, /** Whether it is at it now. */ pub working: bool }

#[derive(Default)]
struct Entry { stamp: Stamp, code: bool, state: State, /** Pages an eye has still to look at. */ todo: usize, /** About to be looked at with an eye. */ queued: bool,
    /// What was kept of it is there and whole.
    checked: bool, /** Another try may go better. */ later: bool, text: Option<Arc<Text>> }
#[derive(Default)]
struct Inner {
    docs: BTreeMap<PathBuf, Entry>, reach: Reach,
    /// The size of the texts in memory.
    held: usize,
    running: bool,
    /// How many times it was asked to look again, and up to which of them it is up to date.
    asked: u64, covered: u64,
    stop: Arc<AtomicBool>,
    eye: Option<Arc<dyn Eye>>, change: Option<Arc<dyn Fn() + Send + Sync>>,
}
pub struct Library { root: PathBuf, store: Store, inner: Mutex<Inner>, turn: Condvar, /** Something changed that has not been told. */ news: AtomicBool, /** When it was last told. */ rung: Mutex<Option<Instant>>, /** How long a page may take. */ patience: Mutex<Duration>, /** How many documents were opened, for the tests. */ opened: AtomicUsize }

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> { what.lock().unwrap_or_else(|e| e.into_inner()) }

impl Library {
    /// The library of a folder, the same one for everybody who asks for it. What it knew is there at once; `refresh` looks at what
    /// has changed since. What it reads is kept in `home`.
    pub fn open(home: &Path, folder: &Path) -> Arc<Library> { Library::shared(Some(home), folder) }
    /// Without `home` nothing is written on the disk.
    pub(crate) fn shared(home: Option<&Path>, folder: &Path) -> Arc<Library> {
        type Open = Vec<(Option<PathBuf>, Weak<Library>)>;
        static OPEN: Mutex<Open> = Mutex::new(vec![]);
        // As the user names it, since it goes in the links, but always the same way.
        let root: PathBuf = std::path::absolute(folder).unwrap_or_else(|_| folder.into()).components().collect();
        let mut open = lock(&OPEN);
        open.retain(|(_, l)| l.strong_count() > 0);
        if let Some(found) = open.iter().filter(|(h, _)| h.as_deref() == home).find_map(|(_, l)| l.upgrade().filter(|l| l.root == root)) { return found; }
        let made = Arc::new(Library::new(home, root));
        open.push((home.map(Path::to_owned), Arc::downgrade(&made)));
        made
    }
    fn new(home: Option<&Path>, root: PathBuf) -> Library {
        let store = Store::new(home);
        let docs = store.rows(&root).into_iter().map(|r| (PathBuf::from(r.path), Entry { stamp: r.stamp, code: r.code, state: r.state, todo: r.todo, ..Entry::default() })).collect();
        Library { root, store, inner: Mutex::new(Inner { docs, ..Inner::default() }), turn: Condvar::new(), news: AtomicBool::new(false), rung: Mutex::new(None), patience: Mutex::new(work::HUNG), opened: AtomicUsize::new(0) }
    }
    pub fn folder(&self) -> &Path { &self.root }
    /// Its documents, by their path. The texts of a program (its pages, its licences) are searched by a model, but are not here.
    pub fn documents(&self) -> Vec<Doc> { self.listed(false) }
    pub(crate) fn listed(&self, code: bool) -> Vec<Doc> {
        lock(&self.inner).docs.iter().filter(|(_, e)| e.code == code).filter_map(|(path, e)| Some(Doc { path: path.clone(), name: path.file_name()?.to_string_lossy().into_owned(), kind: kind(path)?, size: e.stamp.size, modified: UNIX_EPOCH + Duration::from_nanos(e.stamp.when), state: e.state.clone() })).collect()
    }
    pub fn progress(&self) -> Progress {
        let inner = lock(&self.inner);
        let (mut total, mut left) = (0, 0);
        for e in inner.docs.values().filter(|e| !e.code) { total += 1; if e.queued || e.state.waits() { left += 1; } }
        Progress { done: total - left, total, left, working: inner.running }
    }
    /// What it could not get to.
    pub fn reach(&self) -> Reach { lock(&self.inner).reach }

    /// Looks at what has changed and reads it, in the background. If it was already at it, it looks again when it can: there are
    /// never two at once. `on_change` is called from another thread, five times a second at most and once at the end.
    /// `eye` reads what is only pictures; without one, that stays as it is.
    pub fn refresh(self: &Arc<Library>, eye: Option<Arc<dyn Eye>>, on_change: impl Fn() + Send + Sync + 'static) {
        let change: Arc<dyn Fn() + Send + Sync> = Arc::new(on_change);
        { let mut inner = lock(&self.inner); (inner.eye, inner.change) = (eye, Some(change)); }
        self.renew();
    }
    /// The same, for who has neither an eye nor a window: those of the last one stay. It gives what to `wait` for.
    pub(crate) fn renew(self: &Arc<Library>) -> u64 {
        let mut inner = lock(&self.inner);
        inner.asked += 1;
        let ticket = inner.asked;
        // The one that was stopped keeps its own sign: it ends, and then goes on with this one.
        if inner.stop.load(Relaxed) { inner.stop = Arc::default(); }
        if !std::mem::replace(&mut inner.running, true) { drop(inner); work::start(self); }
        ticket
    }
    /// Until every text is read, or for so long. Pictures are not waited for.
    pub(crate) fn wait(&self, ticket: u64, most: Duration) -> bool {
        let end = Instant::now() + most;
        let mut inner = lock(&self.inner);
        while inner.covered < ticket && inner.running {
            let Some(left) = end.checked_duration_since(Instant::now()) else { return false };
            inner = self.turn.wait_timeout(inner, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        inner.covered >= ticket
    }
    /// Leaves it for another time, at the end of the page it is reading. What was read is kept.
    pub fn stop(&self) { lock(&self.inner).stop.store(true, Relaxed); self.turn.notify_all(); }

    /// Puts a text in memory if it fits, instead of the one there was.
    fn hold(inner: &mut Inner, path: &Path, text: Option<Arc<Text>>) {
        let Some(entry) = inner.docs.get_mut(path) else { return };
        inner.held -= entry.text.take().map_or(0, |t| t.fold.len());
        if let Some(text) = text && inner.held + text.fold.len() <= HELD { inner.held += text.fold.len(); entry.text = Some(text); }
    }
    /// What is known of a document takes the place of what there was, unless it has changed in the meantime.
    fn settle(&self, path: &Path, head: &Head, text: Text) {
        let mut inner = lock(&self.inner);
        let Some(entry) = inner.docs.get_mut(path).filter(|e| e.stamp == head.stamp) else { return };
        (entry.state, entry.todo, entry.checked, entry.later) = (head.state.clone(), head.todo, true, false);
        Library::hold(&mut inner, path, Some(Arc::new(text)));
        self.tell();
    }
    fn tell(&self) { self.news.store(true, Relaxed); }
    fn keep(&self) {
        let rows = lock(&self.inner).docs.iter().map(|(p, e)| Row { path: p.to_string_lossy().into(), stamp: e.stamp, state: if e.later || matches!(e.state, State::Reading { .. }) { State::Waiting } else { e.state.clone() }, code: e.code, todo: e.todo }).collect();
        self.store.keep_rows(&self.root, rows);
    }
}
