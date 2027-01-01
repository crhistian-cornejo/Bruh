//! What a copy of a project weighs, and how little of it has to. On a Mac what is the same in the project and in its copies is
//! on the disk once: the files come as clones, and so do the packages and what was already compiled, so a copy begins with no
//! need to build it all again. What it compiles by itself is the heavy part, and goes when it rests (`desk::light`).
use crate::{Done, git::{self, raw}, process};
use std::{collections::HashSet, fs, io, path::{Path, PathBuf}, sync::{Condvar, Mutex}, time::Duration};

/// A clone of a file, or of a whole folder in one go: it takes no room until one of the two changes. It keeps the dates, which
/// is what tells a compiler that nothing is newer than what it made. An error is the answer of a disk that cannot.
#[cfg(target_os = "macos")]
fn clone(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let name = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(io::Error::other);
    // Neither through a link, nor with the owner of the other. The names are of `sys/clonefile.h`.
    const NO_FOLLOW: u32 = 1;
    const NO_OWNER: u32 = 2;
    let (from, to) = (name(from)?, name(to)?);
    // SAFETY: both are texts that end in zero and live until it comes back.
    if unsafe { libc::clonefile(from.as_ptr(), to.as_ptr(), NO_FOLLOW | NO_OWNER) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}
#[cfg(not(target_os = "macos"))]
fn clone(_: &Path, _: &Path) -> io::Result<()> { Err(io::ErrorKind::Unsupported.into()) }

/// Whether a file can be cloned as it is: one that is only in the cloud would be waited for, and a locked one could not be
/// taken away later.
fn whole(file: &Path) -> bool {
    let Ok(meta) = file.symlink_metadata() else { return false };
    #[cfg(target_os = "macos")]
    { use std::os::macos::fs::MetadataExt; const LOCKED: u32 = 0x2 | 0x2_0000; if meta.st_flags() & LOCKED != 0 { return false; } }
    meta.is_file() && !crate::cloud::away(file)
}
fn names(out: &[u8]) -> Vec<String> { out.split(|b| *b == 0).filter(|n| !n.is_empty()).filter_map(|n| String::from_utf8(n.to_vec()).ok()).collect() }

/// Whether the files of a copy can come as clones. A project that only brings down a part of itself is left to git.
pub(crate) fn clones(root: &Path) -> bool { cfg!(target_os = "macos") && git::say(root, &["config", "--type=bool", "core.sparseCheckout"]).ok().as_deref() != Some("true") }
/// The files of a copy that was made with none. Those the project has just as they were committed are cloned, and git, which
/// looks at every one of them, writes the rest and any that is not what it should be.
pub(crate) fn check_out(root: &Path, copy: &Path) -> Done<()> {
    git::say(copy, &["read-tree", "HEAD"])?;
    // Without them it is only slower.
    let _ = same(root, copy);
    let _ = raw(copy, &["update-index", "-q", "--refresh"]);
    let ran = raw(copy, &["checkout-index", "-a", "-f", "-u", "-q"])?;
    if ran.ok { Ok(()) } else { Err(ran.why()) }
}
fn same(root: &Path, copy: &Path) -> Done<()> {
    let commit = git::say(copy, &["rev-parse", "HEAD"])?;
    let index = crate::cloud::Index::of(root);
    let env: Vec<(&str, &str)> = index.env().into_iter().chain([("GIT_OPTIONAL_LOCKS", "0")]).collect();
    let other = process::feed("git", &["-c", "core.fsmonitor=false", "diff", "--name-only", "-z", "--no-renames", "--no-ext-diff", &commit], root, 120, None, &env)?;
    if !other.ok { return Err(other.why()); }
    let other: HashSet<String> = names(&other.out).into_iter().collect();
    let all = raw(copy, &["ls-files", "-s", "-z"])?;
    // `mode hash stage<tab>path`: neither links nor other repositories.
    let files = names(&all.out).into_iter().filter(|l| l.starts_with("100")).filter_map(|l| l.split_once('\t').map(|p| p.1.to_owned())).filter(|f| !other.contains(f));
    let mut made = HashSet::new();
    for file in files {
        let (from, to) = (root.join(&file), copy.join(&file));
        if !whole(&from) { continue; }
        if let Some(folder) = to.parent() { if made.insert(folder.to_owned()) { fs::create_dir_all(folder).map_err(|e| e.to_string())?; } }
        // Another disk, or one that does not know how: the first one says it for all.
        if let Err(why) = clone(&from, &to) { if why.kind() != io::ErrorKind::NotFound { return Err(why.to_string()); } }
    }
    Ok(())
}
/// What was carried from the project without being committed is the same file too, and with its own date nothing is compiled
/// again because of it.
pub(crate) fn again(root: &Path, copy: &Path, files: &[String]) {
    if !cfg!(target_os = "macos") { return; }
    for file in files {
        let (from, to) = (root.join(file), copy.join(file));
        if !whole(&from) || !whole(&to) || !matches!((fs::read(&from), fs::read(&to)), (Ok(a), Ok(b)) if a == b) { continue; }
        // Beside it and then in its place, so that it is never missing.
        let beside = to.with_file_name(format!(".bruh-{}", crate::model::id()));
        if clone(&from, &beside).is_err() || fs::rename(&beside, &to).is_err() { let _ = fs::remove_file(&beside); }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { /** What was downloaded. */ Packages, /** What Cargo made, which serves in any folder. */ Cargo, /** What another compiler made, tied to the folder it was made in. */ Built }
/// What a folder that git ignores is. Only what its own tool makes again by itself: anything else with the same name is left.
fn kind(path: &Path) -> Option<Kind> {
    let beside = |names: &[&str]| path.parent().is_some_and(|p| names.iter().any(|n| p.join(n).is_file()));
    if path.join("CACHEDIR.TAG").is_file() && path.join(".rustc_info.json").is_file() { return Some(Kind::Cargo); }
    match path.file_name()?.to_str()? {
        "node_modules" => Some(Kind::Packages),
        ".build" if beside(&["Package.swift"]) => Some(Kind::Built),
        "build" | ".gradle" | ".cxx" if beside(&["build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts"]) => Some(Kind::Built),
        ".next" if beside(&["package.json"]) => Some(Kind::Built),
        _ => None,
    }
}
/// The ones of a folder. One with something of git inside is not among them: git does not say it is ignored whole.
fn found(root: &Path) -> Vec<(PathBuf, Kind)> {
    let Ok(ran) = raw(root, &["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory"]) else { return vec![] };
    names(&ran.out).iter().filter_map(|n| n.strip_suffix('/')).filter_map(|n| { let path = root.join(n); let real = path.symlink_metadata().is_ok_and(|m| m.is_dir()); kind(&path).filter(|_| real).map(|k| (n.into(), k)) }).collect()
}
/// Whether all that git ignores in a folder is made again by its own tools, so nothing is lost with it: no keys, notes nor results.
pub(crate) fn remade(root: &Path) -> bool {
    const MADE: [&str; 5] = [".DS_Store", ".astro", "__pycache__", "dist", "node_modules"];
    let Ok(ran) = raw(root, &["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory"]) else { return false };
    ran.ok && names(&ran.out).iter().filter(|n| !n.is_empty()).all(|n| { let path = root.join(n.trim_end_matches('/')); path.file_name().is_some_and(|f| MADE.iter().any(|m| f == *m)) || kind(&path).is_some() })
}
/// Whether Cargo is at work in a folder now.
pub(crate) fn compiling(root: &Path) -> bool { found(root).iter().filter(|f| f.1 == Kind::Cargo).any(|f| locks(&root.join(&f.0), fs::File::try_lock_shared).is_none()) }
/// Gives a copy the packages of the project and what Cargo has compiled there: on a Mac that takes no room and hardly any time.
/// What is not cloned is not copied either, since a true copy would take longer than making it.
pub(crate) fn stock(project: &Path, copy: &Path) {
    if !cfg!(target_os = "macos") { return; }
    let mut all = found(project);
    // Also where git was never told to ignore them.
    if project.join("node_modules").is_dir() && !all.iter().any(|(p, _)| p == Path::new("node_modules")) { all.push(("node_modules".into(), Kind::Packages)); }
    for (name, what) in all {
        if what == Kind::Built { continue; }
        let to = copy.join(&name);
        if to.symlink_metadata().is_ok() || !to.parent().is_some_and(Path::is_dir) { continue; }
        let from = project.join(&name);
        // A compiler may be replacing an artifact while its old fingerprint is still there.
        // Keep the shared locks through the clone. Never wait for a busy agent.
        let _locks;
        if what == Kind::Cargo {
            let Some(held) = locks(&from, fs::File::try_lock_shared) else { continue };
            _locks = held;
        }
        // clonefile requires a new destination. A competing creator owns it if we lose.
        let _ = clone(&from, &to);
    }
}

/// Cargo locks the profile, or the profile under a target triple for cross builds.
fn locks(target: &Path, take: fn(&fs::File) -> Result<(), fs::TryLockError>) -> Option<Vec<fs::File>> {
    let inside: Vec<PathBuf> = fs::read_dir(target).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    let deeper = inside.iter().flat_map(|p| fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir())).collect::<Vec<_>>();
    let mut held = vec![];
    for path in inside.iter().chain(&deeper).flat_map(|p| [".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"].map(|n| p.join(n))) {
        match fs::File::open(path) {
            Ok(file) => { take(&file).ok()?; held.push(file); }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return None,
        }
    }
    Some(held)
}
/// The note that a copy was left without what it compiled. It is kept with what git knows of the copy, so it goes with it and
/// everybody who works there reads the same one.
fn mark(copy: &Path) -> Option<PathBuf> {
    let said = fs::read_to_string(copy.join(".git")).ok()?;
    Some(copy.join(said.strip_prefix("gitdir:")?.trim()).join("bruh-ligera"))
}
pub(crate) fn light(copy: &Path) -> bool { mark(copy).is_some_and(|m| m.is_file()) }
/// Out of the way of the copies, on the same disk: taking a folder there is done at once, and erasing it takes as long as it takes.
fn out(copy: &Path) -> Option<PathBuf> { Some(copy.parent()?.join(".fuera")) }
/// Takes from a copy what it compiled, which is made again when it is needed. Its code, its branch and its packages stay.
/// `handed` are files the user was given: the folder that has one stays. False when a compiler is at work in it.
/// Nothing is erased here: `sweep` does, without anybody waiting.
pub(crate) fn lighten(copy: &Path, handed: &[String]) -> bool {
    let (Some(mark), Some(out)) = (mark(copy), out(copy)) else { return true };
    let mut built: Vec<PathBuf> = found(copy).into_iter().filter(|f| f.1 != Kind::Packages).map(|f| copy.join(f.0)).collect();
    // Moving a cache must also wait for agents still taking their snapshots.
    let Some(held) = built.iter().map(|b| locks(b, fs::File::try_lock)).collect::<Option<Vec<_>>>() else { return false };
    built.retain(|b| !handed.iter().any(|h| Path::new(h).starts_with(b)));
    if !built.is_empty() && fs::create_dir_all(&out).is_err() { return true; }
    // On Windows, open file handles inside a folder prevent renaming it, so release them once verified idle.
    #[cfg(windows)]
    for file in held.into_iter().flatten() { let _ = file.unlock(); }
    for one in built { let _ = fs::rename(&one, out.join(crate::model::id())); }
    #[cfg(not(windows))]
    drop(held);
    let _ = fs::write(mark, "");
    true
}
/// Erases what was put aside there, also what an earlier Bruh had no time for.
pub(crate) fn sweep(copy: &Path) {
    let Some(out) = out(copy) else { return };
    for one in fs::read_dir(&out).into_iter().flatten().flatten() { let _ = fs::remove_dir_all(one.path()); }
    let _ = fs::remove_dir(&out);
}
/// Work goes on in a copy: if it was left light, it gets again what the project has compiled.
pub(crate) fn wake(project: &Path, copy: &Path) {
    let Some(mark) = mark(copy).filter(|m| m.is_file()) else { return };
    let _ = fs::remove_file(mark);
    stock(project, copy);
}

/// How many copies are prepared at once. Each one may install all the packages of its project and compile it whole.
const MOST: usize = 2;
static PREPARING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());
pub(crate) struct Turn;
impl Drop for Turn {
    fn drop(&mut self) { *PREPARING.0.lock().unwrap_or_else(|e| e.into_inner()) -= 1; PREPARING.1.notify_one(); }
}
/// Waits for its turn to prepare a copy. None when it was stopped before.
pub(crate) fn turn(stopped: &dyn Fn() -> bool) -> Option<Turn> {
    let mut busy = PREPARING.0.lock().unwrap_or_else(|e| e.into_inner());
    while *busy >= MOST {
        if stopped() { return None; }
        busy = PREPARING.1.wait_timeout(busy, Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner()).0;
    }
    *busy += 1;
    Some(Turn)
}

/// The compilers that all the conversations share. Each `cargo` takes the whole computer for itself, and ten of them at once
/// leave it with nothing. It knows how to share, though: every compiler but its first asks for a token before it starts and gives
/// it back when it ends, and here all of them ask in the same place. So none waits stopped, which would look like a command that
/// hangs and be ended by its model.
#[cfg(unix)]
mod quota {
    use std::{ffi::CString, fs::{File, OpenOptions}, io::{Read, Write}, os::{fd::AsRawFd, unix::fs::OpenOptionsExt}, sync::{Mutex, OnceLock}};

    /// A compiler may have a token for a while and not show it, so a few looks would say that many are lost when none is.
    pub const LOOKS: u8 = 20;
    pub struct Quota { path: String, taken: File, given: File, size: usize, /** The fewest that nobody seemed to have, and in how many looks. */ missing: Mutex<(usize, u8)> }
    impl Quota {
        /// `path` cannot have spaces: it goes in a line that is split by them.
        pub fn at(path: String, size: usize) -> Option<Quota> {
            if path.contains(char::is_whitespace) { return None; }
            let _ = std::fs::remove_file(&path);
            let name = CString::new(path.as_str()).ok()?;
            // SAFETY: the name ends in zero and lives until it comes back.
            if unsafe { libc::mkfifo(name.as_ptr(), 0o600) } != 0 { return None; }
            // Open on both sides for as long as Bruh lives, so that the tokens are never lost for lack of a reader. Each side by
            // itself: a Mac says that one open for both is always empty.
            let taken = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&path).ok()?;
            let given = OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(&path).ok()?;
            let quota = Quota { path, taken, given, size, missing: Mutex::new((usize::MAX, 0)) };
            quota.give(size);
            Some(quota)
        }
        fn give(&self, count: usize) { let _ = (&self.given).write_all(&vec![b'+'; count]); }
        pub fn free(&self) -> usize {
            let mut count: libc::c_int = 0;
            // SAFETY: it writes an integer in the one it is given.
            if unsafe { libc::ioctl(self.taken.as_raw_fd(), libc::FIONREAD, &raw mut count) } == 0 { count.max(0) as usize } else { self.size }
        }
        /// One that was ended by force did not give its tokens back, and with several conversations at work there is always somebody
        /// compiling: what nobody has in any of many looks is lost, and comes back. `used` is how many are at
        /// work, None within when nobody compiles: then all are lost, and at once.
        pub fn mend(&self, used: impl FnOnce() -> Option<Option<usize>>) {
            let free = self.free();
            // A mistake of before does not stay.
            if free > self.size { let _ = (&self.taken).read(&mut vec![0; free - self.size]); }
            let lost = if free >= self.size { 0 } else {
                let Some(used) = used() else { return };
                let Some(used) = used else {
                    *self.missing.lock().unwrap_or_else(|e| e.into_inner()) = (usize::MAX, 0);
                    return self.give(self.size - free);
                };
                self.size.saturating_sub(free.max(self.free()) + used)
            };
            let mut missing = self.missing.lock().unwrap_or_else(|e| e.into_inner());
            *missing = (missing.0.min(lost), missing.1 + 1);
            if missing.0 > 0 && missing.1 < LOOKS { return; }
            self.give(missing.0);
            *missing = (usize::MAX, 0);
        }
        pub fn line(&self) -> String { format!("--jobserver-auth=fifo:{}", self.path) }
    }
    static ONE: OnceLock<Option<Quota>> = OnceLock::new();
    pub fn one() -> Option<&'static Quota> {
        ONE.get_or_init(|| {
            // One core stays for the user, and each `cargo` has one compiler of its own that asks for nothing.
            let size = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(2).clamp(1, 64);
            Quota::at(std::env::temp_dir().join(format!("bruh-turnos-{}", std::process::id())).to_str()?.to_owned(), size)
        }).as_ref()
    }
    /// How many tokens are at work: each `cargo` has one for each program it started but the first, and a compiler one more for each
    /// other thread that works.
    pub fn used() -> Option<Option<usize>> {
        let ask = |args: &[&str]| crate::process::order("/bin/ps").args(args).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
        Some(held(&ask(&["-axo", "pid=,ppid=,comm="])?, &ask(&["-axM"])?))
    }
    pub fn held(programs: &str, threads: &str) -> Option<usize> {
        let all: Vec<(&str, &str, &str)> = programs.lines().filter_map(|l| {
            let mut part = l.split_whitespace();
            Some((part.next()?, part.next()?, l.rsplit('/').next()?.split_whitespace().last()?))
        }).collect();
        let compiler = |name: &str| matches!(name, "rustc" | "clippy-driver");
        if !all.iter().any(|p| p.2.starts_with("cargo") || compiler(p.2)) { return None; }
        let started = |id: &str| all.iter().filter(|p| p.1 == id).count();
        let more: usize = all.iter().filter(|p| p.2 == "cargo").map(|p| started(p.0).saturating_sub(1)).sum();
        // The first line of each program has the user before its number; those of its other threads begin with the number.
        let mut busy = std::collections::HashMap::<&str, usize>::new();
        for line in threads.lines() {
            let part: Vec<&str> = line.split_whitespace().collect();
            let (id, state) = if line.starts_with(' ') { (0, 2) } else { (1, 4) };
            if let (Some(id), Some(state)) = (part.get(id), part.get(state)) { if state.starts_with(['R', 'U']) { *busy.entry(id).or_default() += 1; } }
        }
        Some(more + all.iter().filter(|p| compiler(p.2)).map(|p| busy.get(p.0).copied().unwrap_or(0).saturating_sub(1)).sum::<usize>())
    }
}
/// What a program is told so that what it compiles shares the computer with the rest, and so that what another folder already
/// compiled is not compiled again. `free` says that nothing shuts it in: the cache is behind a socket, and a `cargo` that cannot
/// reach it does not compile at all.
pub(crate) fn shared(free: bool) -> Vec<(&'static str, String)> {
    let mut all = vec![];
    #[cfg(unix)]
    all.extend(quota::one().map(|q| ("CARGO_MAKEFLAGS", q.line())));
    if free { all.extend(cache()); }
    all
}
/// With `sccache` the packages of a project are compiled once for all the worktrees of the computer, whoever made them. The code of
/// the project itself is not kept there: Cargo already compiles only what changed of it. Its server leaves by itself when it rests.
fn cache() -> Option<(&'static str, String)> {
    // The user has chosen another.
    if ["RUSTC_WRAPPER", "CARGO_BUILD_RUSTC_WRAPPER"].iter().any(|k| std::env::var_os(k).is_some()) { return None; }
    Some(("RUSTC_WRAPPER", process::find("sccache")?.to_string_lossy().into_owned()))
}
/// Looked at now and then.
pub(crate) fn mend() {
    #[cfg(unix)]
    if let Some(quota) = quota::one() { quota.mend(quota::used); }
}
/// Bruh leaves.
pub(crate) fn close() {
    #[cfg(unix)]
    let _ = fs::remove_file(std::env::temp_dir().join(format!("bruh-turnos-{}", std::process::id())));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn place(name: &str) -> PathBuf {
        let at = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-builds-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(&at).unwrap();
        process::plain(&at)
    }
    fn write(at: PathBuf, text: &str) { fs::create_dir_all(at.parent().unwrap()).unwrap(); fs::write(at, text).unwrap(); }
    fn git(at: &Path, args: &[&str]) { let ran = process::run("git", args, at, 30).unwrap(); assert!(ran.ok, "{args:?}: {}", ran.why()); }
    /// A project with a bit of each tool, and a copy of it made as `worktree` does.
    fn project(name: &str) -> (PathBuf, PathBuf) {
        let base = place(name);
        let root = base.join("proyecto");
        write(root.join(".gitignore"), "target/\nnode_modules/\nbuild/\n.build/\n");
        write(root.join("Cargo.toml"), "");
        write(root.join("web/package.json"), "{}");
        write(root.join("android/build.gradle.kts"), "");
        write(root.join("notas/leeme.txt"), "hola\n");
        git(&root, &["init", "-q", "-b", "main"]);
        for (k, v) in [("user.name", "Bruh"), ("user.email", "bruh@example.com"), ("commit.gpgsign", "false"), ("core.autocrlf", "false")] { git(&root, &["config", k, v]); }
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-qm", "inicio"]);
        for file in ["target/CACHEDIR.TAG", "target/.rustc_info.json", "target/debug/app", "web/node_modules/uno/index.js", "android/build/app.apk", "notas/build/mio.txt"] { write(root.join(file), file); }
        let copy = base.join("copias/una");
        git(&root, &["worktree", "add", "-q", "-b", "bruh/una", &copy.to_string_lossy()]);
        (root, copy)
    }
    #[test]
    fn a_copy_rests_light_and_wakes_with_what_is_compiled() {
        let (root, copy) = project("ligera");
        stock(&root, &copy);
        // A clone, or nothing at all.
        assert_eq!(copy.join("target/debug/app").exists(), cfg!(target_os = "macos"));
        assert_eq!(copy.join("web/node_modules/uno/index.js").exists(), cfg!(target_os = "macos"));
        assert!(!copy.join("android/build").exists(), "lo que está atado a su carpeta no se lleva a otra");
        for file in ["target/CACHEDIR.TAG", "target/.rustc_info.json", "target/debug/suyo", "web/node_modules/uno/index.js", "android/build/app.apk", "notas/build/mio.txt"] { write(copy.join(file), file); }
        write(copy.join("notas/leeme.txt"), "cambiado\n");
        assert!(lighten(&copy, &[]) && light(&copy));
        assert!(!copy.join("target").exists() && !copy.join("android/build").exists());
        assert!(copy.join("notas/build/mio.txt").exists(), "una carpeta con ese nombre que no es de ningún compilador es del usuario");
        assert!(copy.join("web/node_modules/uno/index.js").exists());
        assert_eq!(fs::read_to_string(copy.join("notas/leeme.txt")).unwrap(), "cambiado\n");
        assert_eq!(fs::read_dir(copy.parent().unwrap().join(".fuera")).unwrap().count(), 2);
        sweep(&copy);
        assert!(!copy.parent().unwrap().join(".fuera").exists() && root.join("target/debug/app").exists());
        wake(&root, &copy);
        assert_eq!((light(&copy), copy.join("target/debug/app").exists()), (false, cfg!(target_os = "macos")));
        let _ = fs::remove_dir_all(root.parent().unwrap());
    }
    #[test]
    fn snapshots_hold_the_profile_locks_without_blocking_each_other() {
        let target = place("candados");
        let path = target.join("x86_64-pc-windows-msvc/debug/.cargo-build-lock");
        write(path.clone(), "");
        let first = locks(&target, fs::File::try_lock_shared).unwrap();
        let second = locks(&target, fs::File::try_lock_shared).unwrap();
        let writer = fs::File::open(path).unwrap();
        assert!(matches!(writer.try_lock(), Err(fs::TryLockError::WouldBlock)));
        // Let go by name: a process that another test starts right now has these files open too, and closing ours would not be enough.
        for held in first.into_iter().chain(second) { held.unlock().unwrap(); }
        writer.try_lock().unwrap();
        assert!(locks(&target, fs::File::try_lock_shared).is_none());
        drop(writer);
        let _ = fs::remove_dir_all(target);
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn agents_never_share_a_writable_target_or_clone_a_busy_one() {
        let (root, copy) = project("agentes");
        let other = copy.with_file_name("otra");
        git(&root, &["worktree", "add", "-q", "--detach", &other.to_string_lossy()]);
        let lock = root.join("target/debug/.cargo-artifact-lock");
        write(lock.clone(), "");
        let writer = fs::File::open(lock).unwrap();
        writer.lock().unwrap();
        stock(&root, &copy);
        assert!(!copy.join("target").exists());
        assert!(copy.join("web/node_modules/uno/index.js").exists());
        writer.unlock().unwrap();
        stock(&root, &copy);
        stock(&root, &other);
        let app = "target/debug/app";
        assert_eq!(fs::read_to_string(copy.join(app)).unwrap(), app);
        write(copy.join(app), "local");
        stock(&root, &copy);
        assert_eq!(fs::read_to_string(copy.join(app)).unwrap(), "local");
        for at in [&root, &other] { assert_eq!(fs::read_to_string(at.join(app)).unwrap(), app); }
        let _ = fs::remove_dir_all(root.parent().unwrap());
    }
    #[test]
    fn what_was_handed_or_is_in_use_stays() {
        let (root, copy) = project("entregada");
        for file in ["target/CACHEDIR.TAG", "target/.rustc_info.json", "target/debug/.cargo-lock", "android/build/app.apk"] { write(copy.join(file), file); }
        let lock = fs::File::open(copy.join("target/debug/.cargo-lock")).unwrap();
        lock.lock().unwrap();
        assert!(!lighten(&copy, &[]) && !light(&copy) && copy.join("target").exists() && copy.join("android/build/app.apk").exists(), "cargo está trabajando");
        lock.unlock().unwrap();
        lock.lock_shared().unwrap();
        assert!(!lighten(&copy, &[]) && copy.join("target").exists(), "otra copia aún está leyendo esta");
        lock.unlock().unwrap();
        drop(lock);
        assert!(lighten(&copy, &[copy.join("android/build/app.apk").to_string_lossy().into()]));
        assert!(!copy.join("target").exists() && copy.join("android/build/app.apk").exists());
        let _ = fs::remove_dir_all(root.parent().unwrap());
    }
    #[test]
    fn who_is_shut_in_does_not_use_the_cache() { assert!(shared(false).iter().all(|(k, _)| *k != "RUSTC_WRAPPER")); }
    #[test]
    fn two_are_prepared_at_once_and_a_stopped_one_does_not_wait() {
        let (one, two) = (turn(&|| false).unwrap(), turn(&|| false).unwrap());
        assert!(turn(&|| true).is_none());
        drop(one);
        assert!(turn(&|| true).is_some());
        drop(two);
    }
    #[cfg(unix)]
    #[test]
    fn who_has_a_token_is_counted() {
        let programs = "  10     1 /x/bin/cargo\n  11    10 /x/bin/rustc\n  12    10 /x/bin/rustc\n  13    10 /y/build-script-build\n  20     1 cargo\n  21    20 /x/bin/rustc\n  30     1 /Applications/Una App.app/Una App\n";
        let threads = "USER   PID   TT   %CPU STAT PRI     STIME     UTIME COMMAND\nana     11   ??    0.0 S    31T   0:00.02   0:00.05 /x/bin/rustc\n        11         74.5 R    26T   0:00.12   0:05.47\nana     21   ??   60.0 R    31T   0:00.02   0:00.05 /x/bin/rustc\n        21         74.5 R    26T   0:00.12   0:05.47\n        21         70.5 R    26T   0:00.12   0:05.47\nana     30   ??   60.0 R    31T   0:00.02   0:00.05 /Applications/Una\n        30         74.5 R    26T   0:00.12   0:05.47\n";
        // Two of the first, whose own needs none, and two more threads of the one of the second.
        assert_eq!((quota::held(programs, threads), quota::held("  30     1 /x/Finder\n", "")), (Some(4), None));
    }
    #[cfg(unix)]
    #[test]
    fn the_tokens_of_one_that_was_ended_come_back() {
        let base = place("turnos");
        let quota = quota::Quota::at(base.join("fifo").to_string_lossy().into(), 4).unwrap();
        assert_eq!((quota.free(), quota.line()), (4, format!("--jobserver-auth=fifo:{}/fifo", base.display())));
        let mut taken = [0u8; 3];
        io::Read::read_exact(&mut fs::File::open(base.join("fifo")).unwrap(), &mut taken).unwrap();
        let looks = |count: u8, used: usize| for _ in 0..count { quota.mend(|| Some(Some(used))); };
        looks(quota::LOOKS, 3);
        assert_eq!(quota.free(), 1, "todavía los usan");
        // Only one seems to be at work, but the three were in one of the looks.
        looks(quota::LOOKS - 1, 1);
        looks(1, 3);
        assert_eq!(quota.free(), 1);
        // Never more than one: the other two were lost.
        looks(quota::LOOKS - 1, 1);
        assert_eq!(quota.free(), 1);
        looks(1, 1);
        assert_eq!(quota.free(), 3);
        quota.mend(|| Some(None));
        assert_eq!(quota.free(), 4, "nadie compila");
        // It was not lost after all, and comes back late: there are never more than at the start.
        io::Write::write_all(&mut fs::OpenOptions::new().write(true).open(base.join("fifo")).unwrap(), b"++").unwrap();
        assert_eq!(quota.free(), 6);
        quota.mend(|| None);
        assert_eq!(quota.free(), 4);
        assert!(quota::Quota::at("/tmp/con espacio".into(), 4).is_none());
        let _ = fs::remove_dir_all(base);
    }
}
