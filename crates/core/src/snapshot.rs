//! Pictures of a folder before and after each turn, to show what changed and to go back. They live in a git of Bruh's own,
//! outside the project: the user's repository gets no branches, commits or marks from here, and it also works without one.
//!
//! Each folder has its album, which is only what it takes to make the next picture quickly. What the pictures are made of
//! is in one store for all of them: a project and its copies share almost every file, and each album used to keep them
//! whole. A picture lasts while a conversation or an agent names it (`tidy`).
use crate::{Done, cloud, model::{Changed, Changes}, process::{self, Ran}, worktree};
use std::{collections::{BTreeMap, BTreeSet, HashMap, HashSet}, fs, io::Read, path::{Path, PathBuf}, sync::{Arc, Mutex, OnceLock, RwLock, RwLockReadGuard, TryLockError}, time::{Duration, Instant, SystemTime}};

const NOTHING: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// How long a turn waits for its picture. The first of a folder reads it whole; the rest only read what changed.
const WAIT: u64 = 45;
const MOST: u64 = 300;

/// The store, beside the albums. No album is called so: their names are six figures of a number.
const STORE: &str = "almacen";
/// What nothing names any more is kept this long before it is cleaned. A picture is new each time it is taken, so the one
/// a turn began with never goes from under it, nor one that is only remembered while the app is open.
const GRACE: &str = "3.days.ago";
/// The album of a folder that is not there is kept this long, in case it was only a disk that was not plugged in.
const GONE: u64 = 30 * 86_400;
/// The file whose date says when it was last cleaned.
const STAMP: &str = "limpieza";

pub struct Album {
    folder: PathBuf, git: PathBuf,
    /// The objects of the store: every album writes there, and what two of them have alike is kept once.
    store: PathBuf,
    /// Its own objects, while it has some: those the app of before left inside it, read from there until `tidy` gathers them.
    own: Option<String>,
    /// New files that were only in the cloud in an earlier picture of this turn. They stay out of the next one too: if they
    /// came down meanwhile they would pass for something the turn made, and undoing it would delete them.
    unseen: Mutex<BTreeSet<String>>,
    /// The new files that are too large to keep: the ones of the first picture and of the last.
    large: Mutex<(Option<BTreeSet<String>>, BTreeSet<String>)>,
    /// The files that were kept once and have grown too large since.
    outgrown: Mutex<Outgrown>,
}
/// What the album has of a file that grew past `HEAVY` is how it was before, and that is not how it is. In a turn that found it so it is
/// in none of its pictures (`lost`): otherwise the old one would pass for what there was, and undoing the turn would put it back over
/// the user's. In the turn that made it grow it stays as it began (`stale`), so nothing of it is undone, and it is told.
#[derive(Default)]
struct Outgrown { begun: bool, lost: BTreeSet<String>, stale: BTreeSet<String> }
impl Outgrown {
    fn note(&mut self, found: BTreeSet<String>) {
        if self.begun { self.stale = found.difference(&self.lost).cloned().collect(); } else { self.lost = found; }
    }
}
/// The last picture of each folder. Two conversations that begin or end together would trip over the same index, so they
/// take turns, and the one that was waiting keeps the picture taken meanwhile: it already shows all there was when it asked.
struct Last { began: Instant, tree: String, away: BTreeSet<String>, lost: BTreeSet<String>, stale: bool }
type Turns = Mutex<HashMap<PathBuf, Arc<Mutex<Option<Last>>>>>;
fn turns(git: &Path) -> Arc<Mutex<Option<Last>>> {
    static ALL: OnceLock<Turns> = OnceLock::new();
    ALL.get_or_init(Turns::default).lock().unwrap_or_else(|e| e.into_inner()).entry(git.to_owned()).or_default().clone()
}
/// Pictures are taken many at a time, and never while what is old is being taken away. Git gives a new date to a file it
/// already had instead of writing it again, and one that was being erased at that moment would be missing from the picture.
static CLEANING: RwLock<()> = RwLock::new(());
/// Waits for a cleaning to end, as long as a picture may wait.
fn still(asked: Instant, limit: u64, stop: &dyn Fn() -> bool) -> Done<RwLockReadGuard<'static, ()>> {
    loop {
        match CLEANING.try_read() {
            Ok(held) => return Ok(held),
            Err(TryLockError::Poisoned(e)) => return Ok(e.into_inner()),
            Err(TryLockError::WouldBlock) if stop() => return Err(t!("Detenido.").into()),
            Err(TryLockError::WouldBlock) if asked.elapsed() > Duration::from_secs(limit) => return Err(tf!("{} tardó más de {limit} s y lo detuve.", "git", limit = limit)),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}
/// Past this many new or changed files it costs less to let git go over the whole folder.
const FEW: usize = 1_000;
/// A file larger than this is not in the pictures: they are of what is written, and a video of each turn filled the disk. It is told
/// as those of the cloud: with nothing kept of it, nothing of it is undone either.
const HEAVY: u64 = 24 << 20;
/// What is not as the album has it, by its name: git does not read it to know.
const CHANGED: [&str; 4] = ["diff-files", "--name-only", "--ignore-submodules=dirty", "-z"];
fn heavy(path: &Path) -> bool { fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && m.len() > HEAVY) }
impl Album {
    /// Not for the home folder or a whole disk: it would copy everything the user has.
    pub fn suits(folder: &Path) -> bool { folder.is_dir() && folder.parent().is_some() && folder.components().count() > 3 && folder != process::home() }
    pub fn open(home: &Path, folder: &Path) -> Done<Album> {
        let folder = folder.canonicalize().map(|f| crate::process::plain(&f)).map_err(|_| t!("No encuentro la carpeta."))?;
        if !Self::suits(&folder) { return Err(t!("Esa carpeta es demasiado grande para guardar sus cambios.").into()); }
        let shelf = shelf(home);
        let git = shelf.join(worktree::mark(&folder));
        fs::create_dir_all(&git).map_err(|e| e.to_string())?;
        let mut album = Album { folder, store: store(&shelf)?, own: None, git, unseen: Mutex::default(), large: Mutex::default(), outgrown: Mutex::default() };
        if !album.git.join("HEAD").exists() {
            album.say(&["init", "-q"])?;
            for (key, value) in [("gc.auto", "0"), ("core.autocrlf", "false"), ("core.safecrlf", "false"), ("core.quotepath", "false"), ("core.fsmonitor", "false"), ("core.excludesFile", "")] { album.say(&["config", key, value])?; }
            // What was made by a build and is not the user's work, for folders that do not say it themselves.
            let _ = fs::create_dir_all(album.git.join("info"));
            let _ = fs::write(album.git.join("info/exclude"), "node_modules/\n.DS_Store\ntarget/\n.next/\nDerivedData/\n.venv/\n__pycache__/\n");
        }
        let objects = album.git.join("objects");
        point(&objects);
        album.own = holds(&objects).then(|| listed(&objects));
        Ok(album)
    }
    fn run(&self, args: &[&str], input: Option<&[u8]>, index: Option<&Path>) -> Done<Ran> { self.watched(args, input, index, MOST, &|| false) }
    fn watched(&self, args: &[&str], input: Option<&[u8]>, index: Option<&Path>, limit: u64, stop: &dyn Fn() -> bool) -> Done<Ran> {
        let (git, tree) = (self.git.to_string_lossy().into_owned(), self.folder.to_string_lossy().into_owned());
        let index = index.map(|i| i.to_string_lossy().into_owned());
        let store = self.store.to_string_lossy().into_owned();
        let mut env = vec![("GIT_DIR", git.as_str()), ("GIT_WORK_TREE", tree.as_str()), ("GIT_OBJECT_DIRECTORY", store.as_str())];
        if let Some(own) = &self.own { env.push(("GIT_ALTERNATE_OBJECT_DIRECTORIES", own)); }
        if let Some(index) = &index { env.push(("GIT_INDEX_FILE", index)); }
        process::watched("git", args, &self.folder, limit, input, &env, stop)
    }
    fn say(&self, args: &[&str]) -> Done<String> { let ran = self.run(args, None, None)?; if ran.ok { Ok(ran.text()) } else { Err(ran.why()) } }

    /// All there is now.
    pub fn take(&self) -> Done<String> { self.photo(MOST, &|| false) }
    /// The one before a turn. The model waits for it, so it gives up soon, and at once when the user stops the turn.
    pub fn before(&self, stop: &(dyn Fn() -> bool + Sync)) -> Done<String> {
        self.photo(if self.git.join("index").exists() { WAIT } else { MOST }, stop)
    }
    /// What is only in the cloud, as the pathspecs that leave it out. One that git already has keeps the content it had.
    fn left_out(&self, limit: u64, stop: &dyn Fn() -> bool) -> Done<Vec<u8>> {
        let ran = self.watched(&cloud::LIST, None, None, limit, stop)?;
        if !ran.ok { return Err(ran.why()); }
        let mut unseen = self.unseen.lock().unwrap();
        let mut out = BTreeSet::new();
        for (new, path) in cloud::those(&self.folder, &ran.out, |at| cloud::away(at) || heavy(at)) { if new { unseen.insert(path); } else { out.insert(path); } }
        self.weigh(&unseen);
        let kept: BTreeSet<String> = out.iter().filter(|p| { let at = self.folder.join(p); !cloud::away(&at) && heavy(&at) }).cloned().collect();
        let changed = if kept.is_empty() { vec![] } else {
            let ran = self.watched(&CHANGED, None, None, limit, stop)?;
            if !ran.ok { return Err(ran.why()); }
            ran.out
        };
        self.outgrown.lock().unwrap().note(changed.split(|b| *b == 0).filter_map(|p| std::str::from_utf8(p).ok()).filter(|p| kept.contains(*p)).map(str::to_owned).collect());
        out.extend(unseen.iter().cloned());
        Ok(if out.is_empty() { vec![] } else { cloud::but(&out) })
    }
    fn weigh(&self, unseen: &BTreeSet<String>) {
        let now: BTreeSet<String> = unseen.iter().filter(|p| heavy(&self.folder.join(p))).cloned().collect();
        let mut large = self.large.lock().unwrap();
        large.0.get_or_insert_with(|| now.clone());
        large.1 = now;
    }
    /// The large files that were not there in the first picture of this turn, or were not large: they are told as made or as changed,
    /// though nothing is kept to undo them.
    pub fn grown(&self) -> Vec<Changed> {
        let (outgrown, large) = (self.outgrown.lock().unwrap(), self.large.lock().unwrap());
        let made = large.1.iter().filter(|p| large.0.as_ref().is_some_and(|first| !first.contains(*p))).map(|p| (p, "A"));
        made.chain(outgrown.stale.iter().map(|p| (p, "M"))).map(|(p, kind)| Changed { path: p.clone(), added: 0, removed: 0, kind: kind.into() }).collect()
    }
    /// Puts in the index only what is not as it was, asking git for the names and never for the content. In a project of
    /// iCloud with thousands of files away, leaving them out one by one took longer than everything else. `false` when it
    /// has to be done the long way.
    fn quick(&self, limit: u64, stop: &(dyn Fn() -> bool + Sync)) -> Done<bool> {
        if !self.git.join("index").exists() { return Ok(false); }
        let ask = |args: &[&str]| self.watched(args, None, None, limit, stop).and_then(|r| if r.ok { Ok(r.out) } else { Err(r.why()) });
        let (new, old) = std::thread::scope(|s| {
            let new = s.spawn(|| ask(&["ls-files", "-o", "--exclude-standard", "-z"]));
            let old = ask(&CHANGED);
            (new.join().unwrap_or_else(|_| Err(String::new())), old)
        });
        let (new, old) = (new?, old?);
        let paths = |list: &[u8]| list.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8(p.to_vec()).ok()).collect::<Option<Vec<_>>>();
        let (Some(new), Some(old)) = (paths(&new), paths(&old)) else { return Ok(false) };
        if new.len() + old.len() > FEW { return Ok(false); }
        let mut unseen = self.unseen.lock().unwrap();
        for path in &new { let at = self.folder.join(path); if cloud::away(&at) || heavy(&at) { unseen.insert(path.clone()); } }
        self.weigh(&unseen);
        self.outgrown.lock().unwrap().note(old.iter().filter(|p| { let at = self.folder.join(p); !cloud::away(&at) && heavy(&at) }).cloned().collect());
        let list: String = new.iter().filter(|p| !unseen.contains(*p)).chain(old.iter().filter(|p| { let at = self.folder.join(p); !cloud::away(&at) && !heavy(&at) })).map(|p| format!(":(literal){p}\0")).collect();
        drop(unseen);
        // One that is gone since it was listed makes git refuse them all: the long way does not name them.
        Ok(list.is_empty() || self.watched(&cloud::BUT, Some(list.as_bytes()), None, limit, stop)?.ok)
    }
    fn photo(&self, limit: u64, stop: &(dyn Fn() -> bool + Sync)) -> Done<String> {
        let (asked, turn) = (Instant::now(), turns(&self.git));
        let mut last = loop {
            match turn.try_lock() {
                Ok(last) => break last,
                Err(TryLockError::Poisoned(e)) => break e.into_inner(),
                Err(TryLockError::WouldBlock) if stop() => return Err(t!("Detenido.").into()),
                Err(TryLockError::WouldBlock) if asked.elapsed() > Duration::from_secs(limit) => return Err(tf!("{} tardó más de {limit} s y lo detuve.", "git", limit = limit)),
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
            }
        };
        if let Some(l) = last.as_ref().filter(|l| l.began >= asked) {
            let (mut unseen, mut outgrown) = (self.unseen.lock().unwrap(), self.outgrown.lock().unwrap());
            // It may hold what this one left out before, if it came down since, or lack what this one began with.
            let alike = !l.stale && (!outgrown.begun || outgrown.lost == l.lost);
            if alike && unseen.is_subset(&l.away) {
                unseen.extend(l.away.iter().cloned());
                self.weigh(&unseen);
                *outgrown = Outgrown { begun: true, lost: l.lost.clone(), stale: BTreeSet::new() };
                return Ok(l.tree.clone());
            }
        }
        let _still = still(asked, limit, stop)?;
        let began = Instant::now();
        let tree = self.shoot(limit, stop)?;
        let away = self.unseen.lock().unwrap().clone();
        let mut outgrown = self.outgrown.lock().unwrap();
        outgrown.begun = true;
        *last = Some(Last { began, tree: tree.clone(), away, lost: outgrown.lost.clone(), stale: !outgrown.stale.is_empty() });
        Ok(tree)
    }
    fn shoot(&self, limit: u64, stop: &(dyn Fn() -> bool + Sync)) -> Done<String> {
        // One that was killed leaves its lock, and with it there would never be another picture. None lives this long.
        let lock = self.git.join("index.lock");
        if lock.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e > Duration::from_secs(MOST * 2))) { let _ = fs::remove_file(&lock); }
        if self.quick(limit, stop)? { return self.keep(); }
        let out = self.left_out(limit, stop)?;
        // A folder that is a repository inside this one is a link for git, not files: it is left out without a complaint.
        let ran = if out.is_empty() { self.watched(&["add", "-A", "--ignore-errors", "."], None, None, limit, stop)? }
            else { self.watched(&cloud::BUT, Some(&out), None, limit, stop)? };
        if !ran.ok && ran.code != 1 { return Err(ran.why()); }
        self.keep()
    }
    fn keep(&self) -> Done<String> {
        let lost: String = self.outgrown.lock().unwrap().lost.iter().map(|p| format!("{p}\0")).collect();
        let tree = if lost.is_empty() { self.say(&["write-tree"])? } else { self.without(&lost)? };
        // A picture is new each time it is taken. When it is equal to one of long ago git writes nothing, and it would
        // pass for old: what is cleaned is what nothing names and is old, and all a new picture holds is kept with it.
        if let Some((fan, rest)) = tree.split_at_checked(2) {
            let _ = [&self.store, &self.git.join("objects")].into_iter().any(|objects| dated(&objects.join(fan).join(rest), SystemTime::now()));
        }
        Ok(tree)
    }
    /// The picture without those files. They are taken from a copy: another turn of the same folder may have begun when they were small.
    fn without(&self, lost: &str) -> Done<String> {
        let index = std::env::temp_dir().join(format!("bruh-crecidos-{}", crate::model::id()));
        let work = || -> Done<String> {
            fs::copy(self.git.join("index"), &index).map_err(|e| e.to_string())?;
            let ran = self.run(&["update-index", "--force-remove", "-z", "--stdin"], Some(lost.as_bytes()), Some(&index))?;
            if !ran.ok { return Err(ran.why()); }
            let ran = self.run(&["write-tree"], None, Some(&index))?;
            if ran.ok { Ok(ran.text()) } else { Err(ran.why()) }
        };
        let tree = work();
        let _ = fs::remove_file(&index);
        tree
    }
    pub fn between(&self, before: &str, after: &str) -> Done<Vec<Changed>> { self.among(before, after, &[]) }
    /// The same for those files, or for all with none named.
    fn among(&self, before: &str, after: &str, only: &[String]) -> Done<Vec<Changed>> {
        if before == after { return Ok(vec![]); }
        let mut args = vec!["diff", "--raw", "--numstat", "-z", "--no-renames", before, after];
        if !only.is_empty() { args.push("--"); args.extend(only.iter().map(String::as_str)); }
        let ran = self.run(&args, None, None)?;
        if !ran.ok { return Err(ran.why()); }
        // The raw rows go first, each with its path after it, and then the counts: «:… … … … A», «path», «3\t0\tpath».
        let mut fields = ran.out.split(|b| *b == 0).filter(|f| !f.is_empty()).peekable();
        let mut status = Vec::new();
        while let Some(head) = fields.next_if(|f| f.starts_with(b":")) {
            let Some(path) = fields.next() else { break };
            status.extend([&head[head.len() - 1..], b"\0", path, b"\0"].concat());
        }
        Ok(crate::review::files(&fields.collect::<Vec<_>>().join(&0), &status))
    }
    /// The patches of several files at once, with `context` lines around each change (`Snapshots.texts`).
    pub fn texts(&self, before: &str, after: &str, paths: &[&str], context: u32) -> HashMap<String, String> {
        let context = format!("-U{context}");
        let mut args = vec!["diff", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", "--src-prefix=a/", "--dst-prefix=b/", &context, before, after, "--"];
        args.extend(paths);
        let data = self.run(&args, None, None).map(|r| r.out).unwrap_or_default();
        if data.len() > 24_000_000 { return HashMap::new(); }
        crate::review::split(&String::from_utf8_lossy(&data)).into_iter().filter(|p| p.1.len() <= crate::review::LARGE).collect()
    }
    /// The lines of one file, or why there are none.
    pub fn text(&self, before: &str, after: &str, path: &str, context: u32, most: usize) -> String {
        let context = format!("-U{context}");
        let data = self.run(&["diff", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", &context, before, after, "--", path], None, None).map(|r| r.out).unwrap_or_default();
        crate::review::body(&data, most).unwrap_or_else(|| if data.is_empty() { t!("Ya no guardo esta copia.") } else { t!("Este archivo no es de texto.") }.into())
    }
    /// A file whole in both pictures.
    pub fn sides(&self, before: &str, after: &str, path: &str, kind: &str) -> Done<crate::review::Sides> {
        let ask = |args: &[&str]| self.run(args, None, None).ok().filter(|r| r.ok).map(|r| r.out);
        crate::review::sides(kind, || crate::review::kept(&format!("{before}:{path}"), ask), || crate::review::kept(&format!("{after}:{path}"), ask))
    }
    /// The difference as text, for the page of changes.
    pub fn patch(&self, before: &str, after: &str, path: Option<&str>) -> Done<String> {
        let mut args = vec!["diff", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", "-U3", before, after];
        if let Some(path) = path { args.extend(["--", path]); }
        let ran = self.run(&args, None, None)?;
        if ran.ok { Ok(String::from_utf8_lossy(&ran.out).into_owned()) } else { Err(ran.why()) }
    }
    fn binary(&self, a: &str, b: &str, only: &[&str]) -> Done<Vec<u8>> {
        let mut args = vec!["diff", "--binary", "--full-index", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", a, b];
        if !only.is_empty() { args.push("--"); args.extend(only); }
        let ran = self.run(&args, None, None)?;
        if ran.ok { Ok(ran.out) } else { Err(ran.why()) }
    }
    /// Takes back what those turns did, the last one first, and leaves whatever else changed since. It is worked out apart
    /// before touching anything: if one of them does not fit, the folder stays as it is.
    pub fn undo(&self, turns: &[&Changes]) -> Done<usize> { self.undo_only(turns, &[]) }
    /// The same for some of their files, or for all with none named.
    pub fn undo_only(&self, turns: &[&Changes], only: &[&str]) -> Done<usize> {
        let now = self.take()?;
        // What is worked out here nothing names yet.
        let _still = still(Instant::now(), MOST, &|| false)?;
        let index = std::env::temp_dir().join(format!("bruh-vuelta-{}", crate::model::id()));
        let work = || -> Done<String> {
            let ran = self.run(&["read-tree", &now], None, Some(&index))?;
            if !ran.ok { return Err(ran.why()); }
            for turn in turns {
                // What was put back file by file does not go back twice.
                let only: Vec<&str> = if !only.is_empty() { only.to_vec() } else if turn.back.is_empty() { vec![] }
                    else { turn.files.iter().map(|f| f.path.as_str()).filter(|p| !turn.back.iter().any(|b| b == p)).collect() };
                if only.is_empty() && !turn.back.is_empty() { continue; }
                let back = self.binary(&turn.after, &turn.before, &only)?;
                if back.is_empty() { continue; }
                let ran = self.run(&["apply", "--cached", "--whitespace=nowarn", "-"], Some(&back), Some(&index))?;
                if !ran.ok {
                    let mut names: Vec<&str> = ran.err.lines().filter_map(|l| l.strip_prefix("error: ")).filter_map(|l| l.strip_prefix("patch failed: ").and_then(|l| l.rsplit_once(':')).map(|p| p.0).or_else(|| l.rsplit_once(": ").map(|p| p.0))).collect();
                    names.dedup();
                    names.truncate(3);
                    return Err(match names.len() {
                        0 => t!("Un archivo cambió después en las mismas líneas. No toqué nada, para no perder lo nuevo.").into(),
                        1 => tf!("{} cambió después en las mismas líneas. No toqué nada, para no perder lo nuevo.", names[0]),
                        _ => tf!("{} cambiaron después en las mismas líneas. No toqué nada, para no perder lo nuevo.", names.join(", ")),
                    });
                }
            }
            let ran = self.run(&["write-tree"], None, Some(&index))?;
            if ran.ok { Ok(ran.text()) } else { Err(ran.why()) }
        };
        let then = work();
        let _ = fs::remove_file(&index);
        let then = then?;
        let files = self.between(&now, &then)?.len();
        let patch = self.binary(&now, &then, &[])?;
        if patch.is_empty() { return Ok(0); }
        let ran = self.run(&["apply", "--whitespace=nowarn", "-"], Some(&patch), None)?;
        if ran.ok { Ok(files) } else { Err(ran.why()) }
    }
    pub fn empty() -> &'static str { NOTHING }
}

/// What several turns of a folder did to each file as one change: from how it was before the first that changed it to how
/// the last one left it. What was put back is no longer theirs, and what nobody but the user touched never was.
pub struct Net<'a> { home: &'a Path, folder: &'a Path, ends: BTreeMap<&'a str, End<'a>> }
struct End<'a> { before: &'a str, after: &'a str, last: &'a Changed }
/// More names than this do not go in a command: Windows takes few letters. The whole pictures are compared instead.
const NAMES: usize = 200;
impl<'a> Net<'a> {
    /// The turns, the first one first, all of that folder.
    pub fn of(home: &'a Path, folder: &'a Path, turns: &'a [Changes]) -> Net<'a> {
        let mut ends = BTreeMap::<&str, End>::new();
        for turn in turns.iter().filter(|t| !t.undone) {
            for file in turn.files.iter().filter(|f| !turn.back.contains(&f.path)) {
                ends.entry(&file.path).and_modify(|e| (e.after, e.last) = (&turn.after, file)).or_insert(End { before: &turn.before, after: &turn.after, last: file });
            }
        }
        Net { home, folder, ends }
    }
    /// The files that go from one picture to another, together: git is asked once for each pair.
    fn pairs(&self, only: impl Fn(&str) -> bool) -> BTreeMap<(&'a str, &'a str), Vec<&'a str>> {
        let mut all = BTreeMap::<_, Vec<_>>::new();
        for (path, end) in self.ends.iter().filter(|e| only(e.0)) { all.entry((end.before, end.after)).or_default().push(*path); }
        all
    }
    /// The files that did not end as they began.
    pub fn files(&self) -> Vec<Changed> {
        let album = Album::open(self.home, self.folder).ok();
        let mut all = vec![];
        for ((before, after), paths) in self.pairs(|_| true) {
            let names: Vec<String> = if paths.len() > NAMES { vec![] } else { paths.iter().map(|p| format!(":(literal){p}")).collect() };
            match album.as_ref().and_then(|a| a.among(before, after, &names).ok()) {
                Some(found) => { let ours: HashSet<&str> = paths.into_iter().collect(); all.extend(found.into_iter().filter(|f| ours.contains(f.path.as_str()))); }
                // Without its pictures all that is known is that it changed: it is listed, and its lines say why there are none.
                None => all.extend(paths.into_iter().map(|p| self.ends[p].last.clone())),
            }
        }
        all.sort_by(|a, b| crate::review::natural(&a.path, &b.path));
        all
    }
    /// The patches of several files. One that is not in the answer has to be asked for on its own.
    pub fn texts(&self, files: &[Changed], context: u32) -> HashMap<String, String> {
        let Ok(album) = Album::open(self.home, self.folder) else { return HashMap::new() };
        let asked: HashSet<&str> = files.iter().map(|f| f.path.as_str()).collect();
        let mut all = HashMap::new();
        for ((before, after), paths) in self.pairs(|p| asked.contains(p)) {
            // A name with brackets may bring another file, which has its own pair.
            all.extend(album.texts(before, after, &paths, context).into_iter().filter(|t| paths.contains(&t.0.as_str())));
        }
        all
    }
    pub fn text(&self, path: &str, context: u32, most: usize) -> String {
        match (Album::open(self.home, self.folder), self.ends.get(path)) {
            (Ok(album), Some(end)) => album.text(end.before, end.after, path, context, most),
            _ => t!("Ya no guardo esta copia.").into(),
        }
    }
}

impl Net<'_> {
    pub fn sides(&self, file: &Changed) -> Done<crate::review::Sides> {
        let end = self.ends.get(file.path.as_str()).ok_or(t!("Ya no guardo esta copia."))?;
        Album::open(self.home, self.folder)?.sides(end.before, end.after, &file.path, &file.kind)
    }
}

/// The folder of all the pictures: the albums and the store.
fn shelf(home: &Path) -> PathBuf { home.join("instantaneas") }
/// The objects of the store, which is made the first time. It is made apart and put in its place whole, so that an album
/// that opens meanwhile finds all of it or none.
fn store(shelf: &Path) -> Done<PathBuf> {
    let at = shelf.join(STORE);
    if !at.join("HEAD").exists() {
        let making = shelf.join(format!("{STORE}-{}", crate::model::id()));
        fs::create_dir_all(&making).map_err(|e| e.to_string())?;
        let made = [&["init", "-q", "--bare"][..], &["config", "gc.auto", "0"]].into_iter().try_for_each(|args| git(&making, shelf, args, None).map(|_| ()));
        // Another one made it first: this one is of no use.
        if made.is_err() || fs::rename(&making, &at).is_err() { let _ = fs::remove_dir_all(&making); }
        made?;
    }
    Ok(at.join("objects"))
}
/// Git on a store or an album by itself, with no folder of the user: what it says, or why it could not.
fn git(dir: &Path, at: &Path, args: &[&str], input: Option<&[u8]>) -> Done<String> {
    let dir = dir.to_string_lossy();
    let ran = process::feed("git", args, at, MOST, input, &[("GIT_DIR", &dir)])?;
    if ran.ok { Ok(ran.text()) } else { Err(ran.why()) }
}
/// The app of before looks for the pictures inside the album. This tells it where they are now, and it goes on being
/// true if the home of Bruh is moved whole, as a backup is. `false` when it could not be written.
fn point(objects: &Path) -> bool {
    let elsewhere = objects.join("info/alternates");
    elsewhere.exists() || (fs::create_dir_all(objects.join("info")).is_ok() && fs::write(&elsewhere, format!("../../{STORE}/objects\n")).is_ok())
}
/// Whether an album still has objects inside.
fn holds(objects: &Path) -> bool {
    fs::read_dir(objects).into_iter().flatten().flatten().any(|e| if e.file_name() == "pack" { some(&e.path()) } else { fan(&e.file_name().to_string_lossy()) })
}
fn fan(name: &str) -> bool { name.len() == 2 && name.bytes().all(|b| b.is_ascii_hexdigit()) }
fn some(folder: &Path) -> bool { fs::read_dir(folder).is_ok_and(|mut all| all.next().is_some()) }
/// A folder as git reads it in a list of them: in quotes when it has the sign that parts the list.
fn listed(path: &Path) -> String {
    let text = path.to_string_lossy();
    if !text.contains(if cfg!(windows) { ';' } else { ':' }) && !text.starts_with('"') { return text.into_owned(); }
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}
/// Gives a file a date. The objects of git may not be written, and their date still may.
fn dated(path: &Path, when: SystemTime) -> bool {
    let mut how = fs::OpenOptions::new();
    #[cfg(windows)]
    { use std::os::windows::fs::OpenOptionsExt; how.access_mode(0x0100); } // FILE_WRITE_ATTRIBUTES
    #[cfg(not(windows))]
    how.read(true);
    how.open(path).and_then(|file| file.set_modified(when)).is_ok()
}
fn aged(path: &Path, seconds: u64) -> bool { path.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > seconds)) }
/// Erases a file, also one that Windows will not erase because it may not be written.
fn gone(path: &Path) -> bool {
    if fs::remove_file(path).is_ok() { return true; }
    #[cfg(windows)]
    if let Ok(data) = path.metadata() { let mut may = data.permissions(); may.set_readonly(false); let _ = fs::set_permissions(path, may); }
    fs::remove_file(path).is_ok() || !path.exists()
}
/// Moves into the store what an album kept inside. What is already there was the same file, kept twice. Each object is
/// in one of the two places at every moment, so a git that reads meanwhile always finds it. `false` when some stayed.
fn gather(objects: &Path, store: &Path) -> bool {
    let mut all = true;
    for folder in fs::read_dir(objects).into_iter().flatten().flatten() {
        let name = folder.file_name().to_string_lossy().into_owned();
        if name == "pack" && some(&folder.path()) { all = false; }
        if !fan(&name) { continue; }
        let to = store.join(&name);
        for one in fs::read_dir(folder.path()).into_iter().flatten().flatten() {
            let (from, there) = (one.path(), to.join(one.file_name()));
            // What git was writing when it was stopped: nothing names it.
            if one.file_name().to_string_lossy().starts_with("tmp_obj_") { if aged(&from, 86_400) { gone(&from); } continue; }
            let kept = there.exists() || { let _ = fs::create_dir_all(&to); fs::hard_link(&from, &there).is_ok() || there.exists() || copied(&from, &there) };
            if !(kept && gone(&from)) { all = false; }
        }
        let _ = fs::remove_dir(folder.path());
    }
    all
}
/// Where a file cannot have two names it is copied, under a name git cleans by itself if it is left half done.
fn copied(from: &Path, to: &Path) -> bool {
    let near = to.with_file_name(format!("tmp_obj_{}", crate::model::id()));
    let done = fs::copy(from, &near).is_ok() && fs::rename(&near, to).is_ok();
    if !done { let _ = fs::remove_file(&near); }
    done
}
/// What all the pictures take on the disk.
pub fn size(home: &Path) -> u64 {
    let (mut sum, mut folders) = (0, vec![shelf(home)]);
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(data) = entry.metadata() else { continue };
            if data.is_dir() { folders.push(entry.path()); } else { sum += taken(&data); }
        }
    }
    sum
}
/// What a file takes, which for many small ones is more than what they hold.
#[cfg(unix)]
fn taken(data: &fs::Metadata) -> u64 { std::os::unix::fs::MetadataExt::blocks(data) * 512 }
#[cfg(not(unix))]
fn taken(data: &fs::Metadata) -> u64 { data.len() }

/// Every picture that something of the user names: the changes of each answer in the conversations and in the agents, and
/// whatever comes to keep one later. They are looked for as what they are, forty figures of a number, in all that Bruh
/// saves, so that no way of saving them is left out. What is not a picture is told apart afterwards.
pub(crate) fn named(home: &Path) -> Done<BTreeSet<String>> {
    let (mut all, mut folders) = (BTreeSet::new(), vec![home.to_path_buf()]);
    // The folders the models work in are not Bruh's notes, and may hold anything.
    let apart = [shelf(home), home.join("trabajo")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).map_err(|e| format!("{}: {e}", folder.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let (path, kind) = (entry.path(), entry.file_type().map_err(|e| e.to_string())?);
            if kind.is_dir() { if !apart.contains(&path) { folders.push(path); } continue; }
            // Also what is being saved right now, and what could not be read and was set aside.
            let saved = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e == "json" || e == "nuevo" || e.starts_with("ilegible-"));
            if !kind.is_file() || !saved { continue; }
            match fs::File::open(&path) {
                Ok(file) => scan(file, &mut all).map_err(|e| format!("{}: {e}", path.display()))?,
                // Saved again or erased meanwhile. What it names now is new, and what is new is not cleaned.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {e}", path.display())),
            }
        }
    }
    all.extend(crate::archive::snapshot_ids(home)?);
    Ok(all)
}
/// The runs of exactly forty figures in what is read.
fn scan(mut from: impl Read, all: &mut BTreeSet<String>) -> std::io::Result<()> {
    let (mut piece, mut run) = (vec![0u8; 1 << 16], Vec::with_capacity(41));
    let mut end = |run: &mut Vec<u8>| { if run.len() == 40 { all.insert(String::from_utf8_lossy(run).into_owned()); } run.clear(); };
    loop {
        let read = from.read(&mut piece)?;
        if read == 0 { break; }
        for byte in &piece[..read] {
            if !byte.is_ascii_digit() && !(b'a'..=b'f').contains(byte) { end(&mut run); } else if run.len() <= 40 { run.push(*byte); }
        }
    }
    end(&mut run);
    Ok(())
}

/// The homes that are being cleaned right now: one cleaning at a time in each.
struct Busy(PathBuf);
impl Busy {
    fn all() -> &'static Mutex<BTreeSet<PathBuf>> { static ALL: OnceLock<Mutex<BTreeSet<PathBuf>>> = OnceLock::new(); ALL.get_or_init(Mutex::default) }
    fn take(shelf: &Path) -> Option<Busy> { Self::all().lock().unwrap_or_else(|e| e.into_inner()).insert(shelf.to_owned()).then(|| Busy(shelf.to_owned())) }
}
impl Drop for Busy {
    fn drop(&mut self) { Self::all().lock().unwrap_or_else(|e| e.into_inner()).remove(&self.0); }
}
/// What a cleaning found and left, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tidied { pub before: u64, pub after: u64 }
impl Tidied {
    pub fn freed(&self) -> u64 { self.before.saturating_sub(self.after) }
}
/// Whether a day has gone by since the last cleaning.
pub fn due(home: &Path) -> bool { shelf(home).is_dir() && !shelf(home).join(STAMP).metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 86_400)) }
/// Gathers in the store what each album kept inside, where what is alike is kept once, and takes away the pictures that
/// are old and that nothing names: no conversation, no agent, and no folder as the last one taken of it. `held` are the
/// ones that whoever asks still remembers, in case one could not be saved. The files of the user are never touched: only
/// what Bruh kept to show a change or to undo it.
pub fn tidy(home: &Path, held: &[String]) -> Done<Tidied> {
    let shelf = shelf(home);
    if !shelf.is_dir() { return Ok(Tidied::default()); }
    let Some(_one) = Busy::take(&shelf) else { return Err(t!("Ya se está limpiando.").into()) };
    let before = size(home);
    let store = store(&shelf)?;
    let (mut whole, mut albums) = (true, vec![]);
    for entry in fs::read_dir(&shelf).map_err(|e| e.to_string())?.flatten() {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        // A store that was being made when the app was closed.
        if name.starts_with(&format!("{STORE}-")) && aged(&path, 86_400) { let _ = fs::remove_dir_all(&path); }
        if name.starts_with(STORE) || !path.join("HEAD").exists() { continue; }
        // Nothing leaves an album that cannot say where it went: the app of before would no longer find it.
        whole &= point(&path.join("objects")) && gather(&path.join("objects"), &store);
        albums.push(path);
    }
    // With something left behind, or without knowing all that is named, nothing is cleaned: it costs room and no picture.
    if let Err(why) = if whole { clean(home, &shelf, &store, &albums, held) } else { Err("objects left in an album".into()) } { eprintln!("instantáneas sin limpiar: {why}"); }
    let _ = fs::write(shelf.join(STAMP), "");
    Ok(Tidied { before, after: size(home) })
}
fn clean(home: &Path, shelf: &Path, store: &Path, albums: &[PathBuf], held: &[String]) -> Done<()> {
    let mut kept = named(home)?;
    kept.extend(held.iter().cloned());
    for album in albums {
        // One at a time with the pictures of that folder: they write the same index.
        let turn = turns(album);
        let asked = Instant::now();
        let _alone = loop {
            match turn.try_lock() {
                Ok(alone) => break alone,
                Err(TryLockError::Poisoned(e)) => break e.into_inner(),
                Err(TryLockError::WouldBlock) if asked.elapsed() > Duration::from_secs(WAIT) => return Err("a picture is being taken".into()),
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        let (dir, objects) = (album.to_string_lossy(), store.to_string_lossy());
        // Its folder may be gone, and git stops at that: here it is told that it works in the album itself.
        let ask = |args: &[&str]| process::feed("git", args, album, MOST, None, &[("GIT_DIR", &dir), ("GIT_WORK_TREE", &dir), ("GIT_OBJECT_DIRECTORY", &objects)]);
        // The album of a folder that has not been there for long, as a copy that was taken away. Its pictures are in
        // the store for whoever names them; what it kept to take the next one has no use.
        let folder = ask(&["config", "--get", "core.worktree"]).ok().filter(|r| r.ok).map(|r| r.text()).unwrap_or_default();
        let index = album.join("index");
        // Only a whole path says that a folder is not there: one that hangs from wherever the app was opened says nothing.
        let away = Path::new(&folder).is_absolute() && !Path::new(&folder).exists();
        if away && aged(if index.exists() { &index } else { album }, GONE) { let _ = fs::remove_dir_all(album); continue; }
        if !index.exists() { continue; }
        // The last picture of the folder, named or not: with it the next one only reads what changed.
        let lock = album.join("index.lock");
        if aged(&lock, MOST * 2) { let _ = fs::remove_file(&lock); }
        let ran = ask(&["write-tree"])?;
        if !ran.ok { return Err(ran.why()); }
        kept.insert(ran.text());
    }
    let keeper = shelf.join(STORE);
    // Of all that looks like one, the pictures the store has. They hang from one tree, which is what the cleaning respects.
    let asked: String = kept.iter().map(|id| format!("{id}\n")).collect();
    let found = git(&keeper, shelf, &["cat-file", "--batch-check"], Some(asked.as_bytes()))?;
    let rows: String = found.lines().filter_map(|line| {
        let mut parts = line.split(' ');
        match (parts.next()?, parts.next()?) { (id, "tree") => Some(format!("040000 tree {id}\t{id}\n")), (id, "blob") => Some(format!("100644 blob {id}\t{id}\n")), _ => None }
    }).collect();
    let root = git(&keeper, shelf, &["mktree"], Some(rows.as_bytes()))?;
    git(&keeper, shelf, &["update-ref", "refs/vivas", &root], None)?;
    let asked = Instant::now();
    let _alone = loop {
        match CLEANING.try_write() {
            Ok(alone) => break alone,
            Err(TryLockError::Poisoned(e)) => break e.into_inner(),
            Err(TryLockError::WouldBlock) if asked.elapsed() > Duration::from_secs(WAIT) => return Err("a picture is being taken".into()),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    git(&keeper, shelf, &["prune", &format!("--expire={GRACE}")], None).map(|_| ())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    /// Git as the app of before used an album: with its pictures inside.
    fn old(album: &Path, folder: &Path, args: &[&str]) -> String {
        let ran = process::feed("git", args, folder, MOST, None, &[("GIT_DIR", &album.to_string_lossy()), ("GIT_WORK_TREE", &folder.to_string_lossy())]).unwrap();
        assert!(ran.ok, "{args:?}: {}", ran.why());
        ran.text()
    }
    fn objects(at: &Path) -> Vec<PathBuf> {
        fs::read_dir(at).into_iter().flatten().flatten().filter(|e| fan(&e.file_name().to_string_lossy())).flat_map(|e| fs::read_dir(e.path()).into_iter().flatten().flatten().map(|o| o.path()).collect::<Vec<_>>()).collect()
    }
    fn ago(days: u64) -> SystemTime { SystemTime::now() - Duration::from_secs(days * 86_400) }
    fn age(at: &Path, days: u64) { for one in objects(at) { assert!(dated(&one, ago(days)), "{}", one.display()); } }
    /// All the store of a home has, as old as that: for whoever tests a cleaning from outside.
    pub(crate) fn stale(home: &Path, days: u64) { age(&shelf(home).join(STORE).join("objects"), days); }
    /// A home, a folder with a file in it, and what tells whether the store has a picture or a file of one.
    fn place(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("bruh-{name}-{}", crate::model::id()));
        let folder = base.join("a/b/proyecto");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("uno.txt"), "1\n").unwrap();
        (base.clone(), base.join("casa"), folder)
    }
    fn has(home: &Path, id: &str) -> bool { git(&shelf(home).join(STORE), &shelf(home), &["cat-file", "-e", id], None).is_ok() }
    fn inside(home: &Path, tree: &str, name: &str) -> String { git(&shelf(home).join(STORE), &shelf(home), &["rev-parse", &format!("{tree}:{name}")], None).unwrap() }

    #[test]
    fn a_folder_and_its_copy_keep_once_what_they_have_alike() {
        let (base, home, one) = place("almacen");
        let two = base.join("a/b/copia");
        fs::create_dir_all(&two).unwrap();
        let large: Vec<u8> = (0..200_000u32).map(|n| (n * 31 % 251) as u8).collect();
        for folder in [&one, &two] { fs::write(folder.join("grande.bin"), &large).unwrap(); fs::write(folder.join("uno.txt"), "1\n").unwrap(); }
        fs::write(two.join("suyo.txt"), "solo de la copia\n").unwrap();
        let (a, b) = (Album::open(&home, &one).unwrap(), Album::open(&home, &two).unwrap());
        let (first, second) = (a.take().unwrap(), b.take().unwrap());
        // Three files and two pictures, and nothing inside the albums.
        assert_eq!(objects(&shelf(&home).join(STORE).join("objects")).len(), 5);
        assert!(!holds(&a.git.join("objects")) && !holds(&b.git.join("objects")));
        assert_eq!(a.between(&first, &second).unwrap().into_iter().map(|f| f.path).collect::<Vec<_>>(), ["suyo.txt"]);
        // The store is made once, whoever comes first.
        assert_eq!(fs::read_dir(shelf(&home)).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(STORE)).count(), 1);
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn what_the_app_of_before_kept_is_read_and_then_gathered() {
        let (base, home, folder) = place("antes");
        let large: Vec<u8> = (0..120_000u32).map(|n| (n * 17 % 241) as u8).collect();
        fs::write(folder.join("grande.bin"), &large).unwrap();
        let dir = shelf(&home).join(worktree::mark(&process::plain(&folder.canonicalize().unwrap())));
        fs::create_dir_all(&dir).unwrap();
        for args in [&["init", "-q"][..], &["config", "gc.auto", "0"], &["config", "core.autocrlf", "false"], &["add", "-A", "."]] { old(&dir, &folder, args); }
        let before = old(&dir, &folder, &["write-tree"]);
        old(&dir, &folder, &["update-ref", &format!("refs/fotos/{before}"), &before]);
        assert_eq!(objects(&dir.join("objects")).len(), 3);

        // Before anything is moved it reads what is there, and writes only what is new.
        let album = Album::open(&home, &folder).unwrap();
        assert!(album.own.is_some());
        fs::write(folder.join("uno.txt"), "2\n").unwrap();
        let after = album.take().unwrap();
        let store = shelf(&home).join(STORE).join("objects");
        assert_eq!(album.between(&before, &after).unwrap().into_iter().map(|f| f.path).collect::<Vec<_>>(), ["uno.txt"]);
        assert_eq!((objects(&store).len(), objects(&dir.join("objects")).len()), (2, 3));

        tidy(&home, &[]).unwrap();
        assert!(!holds(&dir.join("objects")) && has(&home, &before) && has(&home, &after));
        let album = Album::open(&home, &folder).unwrap();
        assert!(album.own.is_none());
        // An album that was never opened by this app is gathered too, and the one of before still reads it.
        let other = shelf(&home).join("abcdef");
        fs::create_dir_all(&other).unwrap();
        for args in [&["init", "-q"][..], &["add", "-A", "."]] { old(&other, &folder, args); }
        let theirs = old(&other, &folder, &["write-tree"]);
        tidy(&home, &[]).unwrap();
        assert!(!holds(&other.join("objects")) && has(&home, &theirs));
        assert_eq!(old(&other, &folder, &["cat-file", "-t", &theirs]), "tree");
        // What that turn did can still be undone.
        let turn = Changes { files: album.between(&before, &after).unwrap(), before: before.clone(), after: after.clone(), ..Changes::default() };
        assert_eq!(album.undo(&[&turn]).unwrap(), 1);
        assert_eq!(fs::read_to_string(folder.join("uno.txt")).unwrap(), "1\n");
        // And the app of before finds in the store what this one took, if the user goes back to it.
        assert_eq!(old(&dir, &folder, &["cat-file", "-t", &after]), "tree");
        assert_eq!(old(&dir, &folder, &["diff", "--name-only", &before, &after]), "uno.txt");
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn cleaning_takes_only_what_is_old_and_nothing_names() {
        let (base, home, folder) = place("limpia");
        let album = Album::open(&home, &folder).unwrap();
        let shot = |name: &str, text: &str| { fs::write(folder.join(name), text).unwrap(); album.take().unwrap() };
        let (one, two) = (album.take().unwrap(), shot("uno.txt", "2\n"));
        let three = shot("suelto.txt", "de nadie\n");
        fs::remove_file(folder.join("suelto.txt")).unwrap();
        let held = shot("recordado.txt", "sin guardar\n");
        fs::remove_file(folder.join("recordado.txt")).unwrap();
        let (four, five) = (shot("agente.txt", "de un agente\n"), shot("ultimo.txt", "como está la carpeta\n"));
        // A conversation names two of them and an agent another. The last one nobody names, and it is how the folder is.
        fs::create_dir_all(home.join("chats")).unwrap();
        fs::write(home.join("chats/uno.json"), format!(r#"{{"items":[{{"changes":{{"folder":"x","before":"{one}","after":"{two}"}}}}]}}"#)).unwrap();
        fs::write(home.join("agentes.json"), format!(r#"[{{"items":[{{"changes":{{"after":"{four}"}}}}]}}]"#)).unwrap();
        let loose = inside(&home, &three, "suelto.txt");
        let store = shelf(&home).join(STORE).join("objects");

        // While it is new nothing goes: a turn may be holding it.
        tidy(&home, &[]).unwrap();
        assert!(has(&home, &three) && has(&home, &loose));
        age(&store, 10);
        // Without knowing all that is named, nothing goes either.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let shut = |mode| fs::set_permissions(home.join("chats"), fs::Permissions::from_mode(mode)).unwrap();
            shut(0o000);
            if fs::read_dir(home.join("chats")).is_err() { tidy(&home, &[]).unwrap(); assert!(has(&home, &three) && has(&home, &loose)); }
            shut(0o755);
            age(&store, 10);
        }
        // Taken again, a picture is new: git writes nothing for one it already has.
        let again = shelf(&home).join(STORE).join("objects").join(&five[..2]).join(&five[2..]);
        assert!(aged(&again, 86_400) && album.take().unwrap() == five && !aged(&again, 3_600));
        age(&store, 10);

        // One that a conversation still remembers and could not save is told by whoever asks.
        let tidied = tidy(&home, &[held.clone()]).unwrap();
        assert!(tidied.before > 0 && !due(&home));
        for kept in [&one, &two, &four, &five, &held] { assert!(has(&home, kept), "{kept}"); }
        assert!(has(&home, &inside(&home, &held, "recordado.txt")));
        assert!(!has(&home, &three) && !has(&home, &loose));
        // The folder goes on as it was: its next picture reads only what changed, and the turn that is named can be undone.
        assert!(album.quick(MOST, &|| false).unwrap() && album.take().unwrap() == five);
        let six = shot("uno.txt", "3\n");
        assert_eq!(album.between(&five, &six).unwrap().len(), 1);
        let turn = Changes { files: album.between(&one, &two).unwrap(), before: one, after: two, ..Changes::default() };
        assert!(album.undo(&[&turn]).unwrap_err().contains("uno.txt"));
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn the_album_of_a_folder_that_is_gone_leaves_after_a_month() {
        let (base, home, folder) = place("ida");
        let album = Album::open(&home, &folder).unwrap();
        let one = album.take().unwrap();
        fs::write(folder.join("uno.txt"), "2\n").unwrap();
        let two = album.take().unwrap();
        fs::create_dir_all(home.join("chats")).unwrap();
        fs::write(home.join("chats/uno.json"), format!(r#"{{"before":"{one}","after":"{two}"}}"#)).unwrap();
        let dir = album.git.clone();
        // With all that was over it, as a disk that is not plugged in.
        fs::remove_dir_all(base.join("a")).unwrap();
        tidy(&home, &[]).unwrap();
        assert!(dir.join("index").exists(), "it may be back");
        assert!(dated(&dir.join("index"), ago(40)));
        age(&shelf(&home).join(STORE).join("objects"), 40);
        tidy(&home, &[]).unwrap();
        // What the conversation names is still in the store.
        assert!(!dir.exists() && has(&home, &one) && has(&home, &two));
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn only_runs_of_forty_figures_are_pictures() {
        let id = "0123456789abcdef0123456789abcdef01234567";
        let find = |text: String| { let mut all = BTreeSet::new(); scan(text.as_bytes(), &mut all).unwrap(); all.into_iter().collect::<Vec<_>>() };
        assert_eq!(find(format!(r#"{{"before":"{id}","after":"{}","id":"{id}0","sha256":"{id}{id}","upper":"{}"}}"#, id.replace('0', "f"), id.to_uppercase())), [id.to_owned(), id.replace('0', "f")]);
        // One that falls between two readings, and one at the very end.
        assert_eq!(find(format!("{}{id}", " ".repeat((1 << 16) - 7))), [id]);
        assert!(find(String::new()).is_empty() && find(id[1..].into()).is_empty());
    }
    #[test]
    fn what_is_only_in_the_cloud_is_never_taken_for_new() {
        let base = std::env::temp_dir().join(format!("bruh-nube-{}", crate::model::id()));
        let folder = base.join("a/b/proyecto");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("uno.txt"), "1\n").unwrap();
        let album = Album::open(&base.join("casa"), &folder).unwrap();
        // A name with the signs of a pattern is still that one file.
        album.unseen.lock().unwrap().insert("foto [1] 2.webp".into());
        let before = album.before(&|| false).unwrap();
        fs::write(folder.join("foto [1] 2.webp"), "bajó").unwrap();
        fs::write(folder.join("foto 1 2.webp"), "nueva").unwrap();
        fs::write(folder.join("uno.txt"), "2\n").unwrap();
        let after = album.take().unwrap();
        let mut names: Vec<_> = album.between(&before, &after).unwrap().into_iter().map(|f| f.path).collect();
        names.sort();
        assert_eq!(names, ["foto 1 2.webp", "uno.txt"]);
        // Another turn already finds it here, and stopping does not wait.
        let next = Album::open(&base.join("casa"), &folder).unwrap();
        assert!(next.before(&|| true).is_err());
        let _ = fs::remove_file(next.git.join("index.lock"));
        assert_ne!(next.before(&|| false).unwrap(), after);
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn a_large_file_is_told_and_not_kept() {
        let (base, home, folder) = place("pesado");
        let big = |name: &str| fs::File::create(folder.join(name)).unwrap().set_len(HEAVY + 1).unwrap();
        big("viejo.mov");
        let album = Album::open(&home, &folder).unwrap();
        let before = album.before(&|| false).unwrap();
        for quick in [false, true] {
            let name = if quick { "otro.mov" } else { "nuevo.mov" };
            big(name);
            fs::write(folder.join("nota.txt"), name).unwrap();
            let after = album.take().unwrap();
            let files = album.between(&before, &after).unwrap();
            assert_eq!(files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["nota.txt"]);
            assert!(album.grown().iter().any(|f| f.path == name && f.kind == "A") && !album.grown().iter().any(|f| f.path == "viejo.mov"));
            // Undone, what is not kept stays where it is.
            let turn = Changes { before: before.clone(), after, files: files.into_iter().chain(album.grown()).collect(), ..Changes::default() };
            album.undo(&[&turn]).unwrap();
            assert!(folder.join(name).exists() && !folder.join("nota.txt").exists());
        }
        let kept: u64 = objects(&shelf(&home).join(STORE).join("objects")).iter().map(|p| p.metadata().unwrap().len()).sum();
        assert!(kept < 10_000, "{kept}");
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn a_file_that_grew_too_large_never_goes_back_to_how_it_was_long_ago() {
        for long in [false, true] {
            let (base, home, folder) = place("crecido");
            let file = folder.join("datos.csv");
            let turn = |write: &dyn Fn()| {
                let album = Album::open(&home, &folder).unwrap();
                let before = album.before(&|| false).unwrap();
                write();
                // With this many the picture is taken the long way, which has to leave out the same.
                if long { for n in 0..=FEW { fs::write(folder.join(format!("r{n}.txt")), crate::model::id()).unwrap(); } }
                let after = album.take().unwrap();
                let files = album.between(&before, &after).unwrap().into_iter().chain(album.grown()).filter(|f| !f.path.starts_with('r')).collect();
                Changes { before, after, files, ..Changes::default() }
            };
            let undo = |turn: &Changes| Album::open(&home, &folder).unwrap().undo_only(&[turn], &["datos.csv"]);
            turn(&|| fs::write(&file, "uno\n").unwrap());
            let grew = turn(&|| fs::File::create(&file).unwrap().set_len(HEAVY + 1).unwrap());
            assert_eq!(grew.files.iter().map(|f| (f.path.as_str(), f.kind.as_str())).collect::<Vec<_>>(), [("datos.csv", "M")]);
            assert_eq!(undo(&grew), Ok(0));
            assert!(heavy(&file), "nothing of it is kept, so nothing of it is undone");
            let small = turn(&|| fs::write(&file, "tres\n").unwrap());
            let _ = undo(&small);
            assert_eq!(fs::read_to_string(&file).unwrap(), "tres\n", "and not «uno», of two turns before");
            // From here on it is kept again.
            let last = turn(&|| fs::write(&file, "cuatro\n").unwrap());
            assert_eq!(undo(&last), Ok(1));
            assert_eq!(fs::read_to_string(&file).unwrap(), "tres\n");
            let _ = fs::remove_dir_all(base);
        }
    }
    #[test]
    fn a_turn_that_finds_a_file_grown_does_not_take_it_from_the_one_that_was_there_before() {
        let (base, home, folder) = place("crecido-dos");
        let file = folder.join("datos.csv");
        fs::write(&file, "uno\n").unwrap();
        let (first, second) = (Album::open(&home, &folder).unwrap(), Album::open(&home, &folder).unwrap());
        let before = first.before(&|| false).unwrap();
        fs::File::create(&file).unwrap().set_len(HEAVY + 1).unwrap();
        let found = second.before(&|| false).unwrap();
        fs::write(folder.join("nota.txt"), "x").unwrap();
        for (album, before) in [(&first, &before), (&second, &found)] {
            let after = album.take().unwrap();
            assert_eq!(album.between(before, &after).unwrap().iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["nota.txt"]);
        }
        assert_eq!((first.grown().len(), second.grown().len()), (1, 0));
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn asking_only_for_what_changed_gives_the_same_picture() {
        let base = std::env::temp_dir().join(format!("bruh-rapida-{}", crate::model::id()));
        let folder = base.join("a/b/proyecto");
        fs::create_dir_all(folder.join("sub")).unwrap();
        for name in ["uno.txt", "sub/dos.txt", "adiós [1].txt", "carpeta"] { fs::write(folder.join(name), "1\n").unwrap(); }
        fs::write(folder.join(".gitignore"), "*.log\n").unwrap();
        let album = Album::open(&base.join("casa"), &folder).unwrap();
        assert!(!album.quick(MOST, &|| false).unwrap(), "the first one reads it all");
        let before = album.take().unwrap();
        assert_eq!(album.take().unwrap(), before);
        fs::write(folder.join("sub/dos.txt"), "2\n2\n").unwrap();
        // Windows takes no colon in a name.
        let new = if cfg!(windows) { "nueva ñ.png" } else { ":nueva ñ.png" };
        fs::write(folder.join(new), [0u8, 1, 2]).unwrap();
        fs::write(folder.join("nada.log"), "x").unwrap();
        fs::remove_file(folder.join("adiós [1].txt")).unwrap();
        // A file whose name is now a folder.
        fs::remove_file(folder.join("carpeta")).unwrap();
        fs::create_dir_all(folder.join("carpeta")).unwrap();
        fs::write(folder.join("carpeta/tres.txt"), "3\n").unwrap();
        assert!(album.quick(MOST, &|| false).unwrap());
        let quick = album.keep().unwrap();
        let whole = Album::open(&base.join("otra"), &folder).unwrap().take().unwrap();
        assert_eq!(quick, whole);
        let mut all: Vec<_> = album.between(&before, &quick).unwrap().into_iter().map(|f| (f.path, f.kind, f.added, f.removed)).collect();
        all.sort();
        let row = |path: &str, kind: &str, added, removed| (path.to_owned(), kind.to_owned(), added, removed);
        let mut wanted = [row(new, "A", 0, 0), row("adiós [1].txt", "D", 0, 1), row("carpeta", "D", 0, 1), row("carpeta/tres.txt", "A", 1, 0), row("sub/dos.txt", "M", 2, 1)];
        wanted.sort();
        assert_eq!(all, wanted);
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn many_at_once_all_get_their_picture() {
        let base = std::env::temp_dir().join(format!("bruh-juntas-{}", crate::model::id()));
        let folder = base.join("a/b/proyecto");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("uno.txt"), "1\n").unwrap();
        Album::open(&base.join("casa"), &folder).unwrap().take().unwrap();
        std::thread::scope(|s| {
            let all: Vec<_> = (0..6).map(|n| { let (base, folder) = (&base, &folder); s.spawn(move || {
                let album = Album::open(&base.join("casa"), folder).unwrap();
                let before = album.take().unwrap();
                fs::write(folder.join(format!("{n}.png")), [n as u8, 0]).unwrap();
                let after = album.take().unwrap();
                album.between(&before, &after).unwrap().iter().any(|f| f.path == format!("{n}.png"))
            }) }).collect();
            for one in all { assert!(one.join().unwrap(), "each sees at least its own"); }
        });
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn goes_back_and_respects_what_came_after() {
        let base = std::env::temp_dir().join(format!("bruh-fotos-{}", crate::model::id()));
        let folder = base.join("a/b/proyecto");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("uno.txt"), "1\n2\n3\n4\n5\n6\n7\n8\n9\n").unwrap();
        let album = Album::open(&base.join("casa"), &folder).unwrap();
        let turn = |make: &dyn Fn()| { let before = album.take().unwrap(); make(); let after = album.take().unwrap(); Changes { files: album.between(&before, &after).unwrap(), before, after, ..Changes::default() } };
        let one = turn(&|| fs::write(folder.join("uno.txt"), "UNO\n2\n3\n4\n5\n6\n7\n8\n9\n").unwrap());
        let two = turn(&|| { fs::write(folder.join("dos.txt"), "nuevo\n").unwrap(); });
        assert_eq!((one.files.len(), one.added(), one.removed()), (1, 1, 1));
        // The user writes at the end of the same file, and in another.
        fs::write(folder.join("uno.txt"), "UNO\n2\n3\n4\n5\n6\n7\n8\n9\nmío\n").unwrap();
        fs::write(folder.join("mio.txt"), "mío\n").unwrap();
        assert_eq!(album.undo(&[&two, &one]).unwrap(), 2);
        assert_eq!(fs::read_to_string(folder.join("uno.txt")).unwrap(), "1\n2\n3\n4\n5\n6\n7\n8\n9\nmío\n");
        assert!(!folder.join("dos.txt").exists() && folder.join("mio.txt").exists() && !folder.join(".git").exists());
        // On the same line it refuses, whole.
        let three = turn(&|| { fs::write(folder.join("mio.txt"), "suyo\n").unwrap(); fs::write(folder.join("tres.txt"), "3\n").unwrap(); });
        fs::write(folder.join("mio.txt"), "otra vez mío\n").unwrap();
        assert!(album.undo(&[&three]).unwrap_err().contains("mio.txt"));
        assert!(folder.join("tres.txt").exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn cleaning_protects_snapshots_referenced_by_archived_conversations() {
        let (base, home, folder) = place("limpia-archivadas");
        let album = Album::open(&home, &folder).unwrap();
        let shot = |name: &str, text: &str| { fs::write(folder.join(name), text).unwrap(); album.take().unwrap() };
        let before = album.take().unwrap();
        let after = shot("uno.txt", "archivado\n");
        let loose = shot("suelto.txt", "sin dueño\n");
        fs::remove_file(folder.join("suelto.txt")).unwrap();
        let current = shot("actual.txt", "actual\n");
        let loose_blob = inside(&home, &loose, "suelto.txt");
        let after_blob = inside(&home, &after, "uno.txt");

        // Archive a chat referencing `(before, after)` — no `chats/<id>.json` remains on disk.
        let mut chat = crate::model::Chat { id: crate::model::id(), title: "Archivada".into(), ..Default::default() };
        chat.items.push(crate::model::Item::mine("edita uno.txt"));
        let mut reply = crate::model::Item::note("listo", false);
        reply.changes = Some(Changes { folder: folder.to_string_lossy().into(), before: before.clone(), after: after.clone(), files: album.between(&before, &after).unwrap(), ..Changes::default() });
        chat.items.push(reply);
        let archived = crate::archive::pack(&home, chat, vec![]).unwrap();
        crate::archive::save_index(&home, &[archived]).unwrap();

        let store = shelf(&home).join(STORE).join("objects");
        age(&store, 10);

        tidy(&home, &[]).unwrap();
        assert!(has(&home, &before) && has(&home, &after) && has(&home, &after_blob), "archived snapshots must survive git prune");
        assert!(has(&home, &current));
        assert!(!has(&home, &loose) && !has(&home, &loose_blob), "unreferenced snapshots should still be pruned");

        // Even if `indice.json` was written by an older version without `snapshots`, `tidy` still protects `.json.gz` snapshots.
        let mut legacy = serde_json::from_slice::<serde_json::Value>(&fs::read(crate::archive::index_path(&home)).unwrap()).unwrap();
        legacy[0].as_object_mut().unwrap().remove("snapshots");
        crate::store::write(&crate::archive::index_path(&home), &serde_json::to_vec(&legacy).unwrap()).unwrap();
        age(&store, 10);
        tidy(&home, &[]).unwrap();
        assert!(has(&home, &before) && has(&home, &after) && has(&home, &after_blob));

        let _ = fs::remove_dir_all(base);
    }
}
