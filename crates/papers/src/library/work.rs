//! The work in the background: one thread goes over the folder and tells what is new, and two others read. The texts go first and
//! the pictures after, because those take a second for each page.
use super::{Entry, Eye, Inner, Library, State, lock, read::{self, Outcome}, store::{self, Draft, Head, Stamp}, walk};
use crate::kind;
use std::{collections::VecDeque, path::{Path, PathBuf}, sync::{Arc, Mutex, MutexGuard, atomic::{AtomicBool, Ordering::Relaxed}}, thread, time::{Duration, Instant}};

/// How many documents are open at once.
const HANDS: usize = 2;
/// Between one notice and the next.
const NOTICE: Duration = Duration::from_millis(200);
/// Without getting to another page for so long, a document is left as unreadable. A thread cannot be stopped from outside: it
/// stays there, and another takes its place. If it ends after all, what it read is good.
pub(super) const HUNG: Duration = Duration::from_secs(120);
/// The most threads that are left behind in a turn.
const LOST: usize = 4;
/// A document made of things inside things goes deep.
const STACK: usize = 32 << 20;

pub(super) fn start(library: &Arc<Library>) {
    let me = library.clone();
    let made = thread::Builder::new().name("library".into()).spawn(move || {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| turns(&me))).is_err() { rest(&me, lock(&me.inner)); }
        ring(&me, true);
    });
    if made.is_err() { rest(library, lock(&library.inner)); }
}
/// Nobody is at it any more: what was half done waits for the next time.
fn rest(me: &Library, mut inner: MutexGuard<Inner>) {
    for e in inner.docs.values_mut() { e.queued = false; if e.state.waits() { e.state = State::Waiting; } }
    inner.running = false;
    drop(inner);
    me.tell();
    me.turn.notify_all();
}
/// Tells what is new, if there is something. The last time it waits for its turn instead of leaving it.
fn ring(me: &Library, last: bool) {
    let mut rung = lock(&me.rung);
    if let Some(left) = rung.and_then(|t| NOTICE.checked_sub(t.elapsed())) { if !last { return; } thread::sleep(left); }
    if !me.news.swap(false, Relaxed) { return; }
    let change = lock(&me.inner).change.clone();
    if let Some(change) = change { change(); }
    *rung = Some(Instant::now());
}

fn turns(me: &Arc<Library>) {
    loop {
        let (covers, stop) = { let inner = lock(&me.inner); (inner.asked, inner.stop.clone()) };
        if let Some(found) = walk::walk(&me.root, &|| stop.load(Relaxed)) {
            let jobs = merge(me, found);
            pump(me, jobs, None, &stop, covers);
        }
        let eye = {
            let mut inner = lock(&me.inner);
            if !stop.load(Relaxed) { inner.covered = covers; }
            inner.eye.clone()
        };
        me.turn.notify_all();
        me.keep();
        if !stop.load(Relaxed) {
            let jobs = pictures(me, eye.is_some());
            if !jobs.is_empty() { pump(me, jobs, eye, &stop, covers); me.keep(); }
        }
        if !stop.load(Relaxed) { me.store.sweep(); }
        // Asked and answered under the same lock: nobody is left waiting for a turn that is not going to come.
        let inner = lock(&me.inner);
        if inner.asked > covers && !inner.stop.load(Relaxed) { continue; }
        return rest(me, inner);
    }
}

struct Job { path: PathBuf, stamp: Stamp, /** It is in the cloud: only what was kept of it counts. */ away: bool }
/// Puts what was found on what was known, and says what has to be read.
fn merge(me: &Library, found: walk::Walked) -> VecDeque<Job> {
    let mut jobs = vec![];
    let mut inner = lock(&me.inner);
    let mut before = std::mem::take(&mut inner.docs);
    inner.reach = found.reach;
    for s in found.all {
        let mut entry = match before.remove(&s.path) {
            Some(e) if e.stamp == s.stamp => e,
            old => { inner.held -= old.and_then(|e| e.text).map_or(0, |t| t.fold.len()); Entry { stamp: s.stamp, ..Entry::default() } }
        };
        entry.code = s.code;
        if !s.away && entry.state == State::Away { entry.state = State::Waiting; }
        if !entry.checked || (!s.away && (entry.later || entry.state.waits())) { jobs.push((s.code, s.stamp.size, Job { path: s.path.clone(), stamp: s.stamp, away: s.away })); }
        inner.docs.insert(s.path, entry);
    }
    for e in before.values_mut() { inner.held -= e.text.take().map_or(0, |t| t.fold.len()); }
    drop(inner);
    for path in before.keys() { if store::gone(path) { me.store.forget(path); } }
    me.tell();
    // The short ones first: whoever is waiting has nearly all of them in a moment.
    jobs.sort_by(|a, b| (a.0, a.1, &a.2.path).cmp(&(b.0, b.1, &b.2.path)));
    jobs.into_iter().map(|j| j.2).collect()
}
/// What an eye has to look at, if there is one: the ones with fewer pages first.
fn pictures(me: &Library, eye: bool) -> VecDeque<Job> {
    let mut inner = lock(&me.inner);
    let mut jobs = vec![];
    for (path, e) in &mut inner.docs {
        e.queued = eye && e.todo > 0 && !e.later && !e.state.waits();
        if e.queued { jobs.push((e.todo, Job { path: path.clone(), stamp: e.stamp, away: false })); }
    }
    jobs.sort_by_key(|j| j.0);
    jobs.into_iter().map(|j| j.1).collect()
}

/// One of the threads: what it is at, and since when.
#[derive(Default)]
struct Hand { at: Mutex<Option<(PathBuf, Stamp, Instant)>>, lost: AtomicBool, done: AtomicBool }
struct Crew { me: Arc<Library>, jobs: Mutex<VecDeque<Job>>, eye: Option<Arc<dyn Eye>>, stop: Arc<AtomicBool>, covers: u64 }
/// Gives the jobs to the threads and waits for them, telling how it goes.
fn pump(me: &Arc<Library>, jobs: VecDeque<Job>, eye: Option<Arc<dyn Eye>>, stop: &Arc<AtomicBool>, covers: u64) {
    let many = jobs.len().min(HANDS);
    let crew = Arc::new(Crew { me: me.clone(), jobs: Mutex::new(jobs), eye, stop: stop.clone(), covers });
    let hire = || {
        let hand = Arc::new(Hand::default());
        let (crew, mine) = (crew.clone(), hand.clone());
        thread::Builder::new().name("library-read".into()).stack_size(STACK).spawn(move || {
            crew.work(&mine);
            // Under the lock, so that who waits does not miss it.
            { let _inner = lock(&crew.me.inner); mine.done.store(true, Relaxed); }
            crew.me.turn.notify_all();
        }).ok().map(|_| hand)
    };
    let mut hands: Vec<Arc<Hand>> = (0..many).filter_map(|_| hire()).collect();
    let (mut lost, mut stopped) = (0, None::<Instant>);
    loop {
        ring(me, false);
        let patience = *lock(&me.patience);
        let hung = hands.iter().position(|h| lock(&h.at).as_ref().is_some_and(|a| a.2.elapsed() > patience));
        if let Some(at) = hung {
            let hand = hands.remove(at);
            hand.lost.store(true, Relaxed);
            if let Some((path, stamp, _)) = lock(&hand.at).take() { crew.give_up(&path, stamp); }
            lost += 1;
            if lost <= LOST && !lock(&crew.jobs).is_empty() { hands.extend(hire()); }
            continue;
        }
        // What does not end when it is told to is left to end on its own.
        if stop.load(Relaxed) && stopped.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(3) { for h in &hands { h.lost.store(true, Relaxed); } break; }
        let inner = lock(&me.inner);
        hands.retain(|h| !h.done.load(Relaxed));
        if hands.is_empty() { break; }
        drop(me.turn.wait_timeout(inner, NOTICE / 2));
    }
}
impl Crew {
    /// The pictures are left as soon as somebody asks to look at the folder again, and gone on with after.
    fn on(&self) -> bool { !self.stop.load(Relaxed) && (self.eye.is_none() || lock(&self.me.inner).asked == self.covers) }
    fn work(&self, hand: &Hand) {
        while self.on() && !hand.lost.load(Relaxed) {
            let Some(job) = lock(&self.jobs).pop_front() else { break };
            *lock(&hand.at) = Some((job.path.clone(), job.stamp, Instant::now()));
            let beat = |done: usize, total: usize| {
                if hand.lost.load(Relaxed) { return false; }
                *lock(&hand.at) = Some((job.path.clone(), job.stamp, Instant::now()));
                self.say(&job, State::Reading { done, total }, false);
                self.on()
            };
            match &self.eye { Some(eye) => self.look(&job, eye.as_ref(), &beat), None => self.read(&job, &beat) }
            *lock(&hand.at) = None;
        }
    }
    fn say(&self, job: &Job, state: State, later: bool) {
        if let Some(e) = lock(&self.me.inner).docs.get_mut(&job.path).filter(|e| e.stamp == job.stamp) { (e.state, e.later) = (state, later); }
        self.me.tell();
    }
    fn read(&self, job: &Job, beat: read::Beat) {
        if let Some((head, text)) = self.me.store.load(&job.path, job.stamp) { return self.me.settle(&job.path, &head, text); }
        if job.away {
            self.say(job, State::Away, false);
            if let Some(e) = lock(&self.me.inner).docs.get_mut(&job.path) { e.checked = true; }
            return;
        }
        let Some(kind) = kind(&job.path) else { return };
        self.me.opened.fetch_add(1, Relaxed);
        match read::read(&job.path, kind, job.stamp, beat) {
            Outcome::Done(head, draft) => self.keep(job, head, draft),
            Outcome::Later(why) => self.say(job, State::Broken(why), true),
            Outcome::Stopped => self.say(job, State::Waiting, false),
        }
    }
    fn look(&self, job: &Job, eye: &dyn Eye, beat: read::Beat) {
        // If what was kept is not there any more, the next turn reads it again.
        if let Some((head, text)) = self.me.store.load(&job.path, job.stamp) {
            let pages: Option<Vec<_>> = (0..text.pieces.len()).map(|n| Some((self.me.store.raw(&text, n)?, text.pieces[n].seen))).collect();
            drop(text);
            if let Some(pages) = pages { read::look(&job.path, &head, pages, eye, beat, &mut |head, draft| self.keep(job, head, draft)); }
        }
        if let Some(e) = lock(&self.me.inner).docs.get_mut(&job.path) { e.queued = false; }
        self.me.tell();
    }
    fn keep(&self, job: &Job, head: Head, draft: Draft) {
        match self.me.store.put(&job.path, head.clone(), draft) {
            Some(text) => self.me.settle(&job.path, &head, text),
            None => self.say(job, State::Broken(t!("No queda sitio en el disco para guardar lo que dice.").into()), true),
        }
    }
    /// It took too long. A text is not tried again until it changes; pictures, not until Bruh is opened again.
    fn give_up(&self, path: &Path, stamp: Stamp) {
        if self.eye.is_some() {
            let known = self.me.store.load(path, stamp);
            if let Some(e) = lock(&self.me.inner).docs.get_mut(path).filter(|e| e.stamp == stamp) { (e.state, e.todo, e.queued) = (known.map_or(State::Waiting, |k| k.0.state), 0, false); }
            return self.me.tell();
        }
        let job = Job { path: path.into(), stamp, away: false };
        self.keep(&job, Head { stamp, state: State::Broken(t!("Tarda demasiado en leerse.").into()), ..Head::default() }, Draft::default());
    }
}
