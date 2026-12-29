//! The program that will answer the message being written. Starting Claude costs up to seconds, so it starts while the user
//! writes and the message finds it there. Only one, and for a moment: it holds some two hundred megabytes while it waits. Once
//! it answers it leaves like the rest: at rest no model is running, and each session goes on from the disk.
//!
//! It only serves the same session and with exactly what it was started with: another model, folder or permission starts
//! another. Until the turn begins it has no pass to Bruh's tools.
use super::{Ask, flags};
use crate::model::{Access, Client};
use std::{collections::HashMap, io::BufReader, path::{Path, PathBuf}, process::{Child, ChildStdin, ChildStdout}, sync::{Condvar, LazyLock, Mutex}, time::{Duration, Instant}};

/// How long it waits for the message, from the last time that writing it was heard.
const WAITS: Duration = Duration::from_secs(15);
/// The computer is short of memory: nobody waits then.
fn pressed() -> bool {
    #[cfg(target_os = "macos")]
    {
        let (mut level, mut size) = (0i32, size_of::<i32>());
        // SAFETY: the name ends in zero and the answer is the integer it is given room for. 1 is normal, 2 warns, 4 is critical.
        let done = unsafe { libc::sysctlbyname(c"kern.memorystatus_vm_pressure_level".as_ptr(), (&raw mut level).cast(), &raw mut size, std::ptr::null_mut(), 0) };
        done == 0 && level > 1
    }
    #[cfg(not(target_os = "macos"))]
    { false }
}
/// How long one that leaves may take to save its session.
const LEAVES: Duration = Duration::from_secs(3);

pub(super) struct Engine {
    pub home: PathBuf,
    pub child: Child, pub input: ChildStdin, pub lines: BufReader<ChildStdout>,
    /// How it was asking for permission.
    pub mode: &'static str,
}
struct Kept { engine: Engine, client: Client, at: At, key: String, until: Instant }
/// Whose it is: a session, in the folder it works in.
type At = (PathBuf, String);
#[derive(Default)]
struct Pool { kept: Vec<Kept>, leaving: HashMap<At, u32>, watched: bool }
static POOL: LazyLock<(Mutex<Pool>, Condvar)> = LazyLock::new(Default::default);
fn pool() -> std::sync::MutexGuard<'static, Pool> { POOL.0.lock().unwrap_or_else(|e| e.into_inner()) }

/// Everything it was started with, but the session it goes on with. None when it is not started early: what a connector reads and
/// what is asked once are written by nobody, and the other clients start at once or are another program each time.
pub(super) fn key(ask: &Ask, program: &Path) -> Option<String> {
    if !ask.keep || ask.compact || ask.fast || flags::chosen(ask).is_some() || ask.engine.client != Client::Claude { return None; }
    // Claude changes how it asks without starting again, so a question and then a change find the same one.
    let bends = matches!(ask.access, Access::Auto | Access::Full);
    let plain = Ask { resume: None, fork: false, writable: bends || ask.writable, ..ask.clone() };
    let access = match ask.access { Access::Read => "read", Access::Plan => "plan", Access::Ask => "ask", Access::Auto => "auto", Access::Full => "full" };
    let account = crate::people::folder(ask.engine.client);
    Some(format!("{}\n{}\n{access} {:?} {} {account:?}\n{} {}\n{}", program.display(), ask.folder.display(), ask.sums, plain.writable, ask.engine.model, ask.engine.effort, flags::args(&plain).join("\n")))
}

/// Where the one of a conversation without a session waits. It holds all it was started with, so nobody else ever finds it.
pub(super) fn unborn(key: &str) -> String { format!("nueva\n{key}") }
/// Starts Claude while the user still writes, so that the message finds it ready: starting takes it longer than answering. It is
/// asked nothing and spends nothing. Said again it only waits a little longer. `free` is asked once it is there: when the
/// conversation began meanwhile without it, it leaves. Never from the thread of a window.
pub fn ahead(ask: &Ask, free: &dyn Fn() -> bool) -> bool {
    if ask.engine.client != Client::Claude || ask.fork || pressed() || !ask.folder.is_dir() { return false; }
    let Some(program) = ask.program.clone().or_else(|| ask.engine.client.find()) else { return false };
    let Some(key) = key(ask, &program) else { return false };
    let at = (ask.folder.clone(), ask.resume.clone().unwrap_or_else(|| unborn(&key)));
    {
        let mut pool = pool();
        // Two never write the same session.
        if pool.leaving.contains_key(&at) { return false; }
        if let Some(one) = pool.kept.iter_mut().find(|k| k.at == at) {
            if one.key == key { one.until = Instant::now() + WAITS; return true; }
            // What it says while it is written may change what it needs: the message itself decides, once.
            return false;
        }
    }
    let mut order = crate::process::order(&program);
    order.args(flags::args(ask)).current_dir(&ask.folder);
    flags::env(ask, &mut order);
    order.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; order.process_group(0); }
    let Ok(mut child) = order.spawn() else { return false };
    crate::leash::hold(&ask.home, child.id());
    let (Some(input), Some(lines)) = (child.stdin.take(), child.stdout.take().map(BufReader::new)) else { return false };
    // Already of no use: it does not take the place of another that waits. Asked again below, since it may begin meanwhile.
    if !free() { leave(ask.home.clone(), child, Some(input), Some(lines), Some(at)); return false; }
    keep(Engine { home: ask.home.clone(), child, input, lines, mode: flags::mode(ask) }, ask.engine.client, &ask.folder, &at.1, key);
    if !free() { release(|k| k.at == at); return false; }
    true
}

/// The one that waits for that session, if it is the same in everything. One that is not leaves first, so that two never write
/// the same session; and one that was already leaving is waited for.
pub(super) fn take(folder: &Path, session: &str, key: Option<&str>) -> Option<Engine> {
    let at = (folder.to_owned(), session.to_owned());
    let mut pool = pool();
    if let Some(n) = pool.kept.iter().position(|k| k.at == at) {
        let mut one = pool.kept.swap_remove(n);
        if key == Some(one.key.as_str()) && matches!(one.engine.child.try_wait(), Ok(None)) { return Some(one.engine); }
        drop(pool);
        leave(one.engine.home, one.engine.child, Some(one.engine.input), Some(one.engine.lines), Some(one.at));
        pool = self::pool();
    }
    let limit = Instant::now() + LEAVES + Duration::from_millis(500);
    while pool.leaving.contains_key(&at) {
        let left = limit.saturating_duration_since(Instant::now());
        if left.is_zero() { break; }
        pool = POOL.1.wait_timeout(pool, left).unwrap_or_else(|e| e.into_inner()).0;
    }
    None
}

fn keep(engine: Engine, client: Client, folder: &Path, session: &str, key: String) {
    let at = (folder.to_owned(), session.to_owned());
    if pressed() { return leave(engine.home, engine.child, Some(engine.input), Some(engine.lines), Some(at)); }
    let mut pool = pool();
    // Only the conversation being written has one.
    let out = std::mem::take(&mut pool.kept);
    pool.kept.push(Kept { engine, client, at, key, until: Instant::now() + WAITS });
    // One thread, that sleeps until it has to go and ends with it.
    if !std::mem::replace(&mut pool.watched, true) { std::thread::spawn(watch); }
    drop(pool);
    // This one may have to go before the one it sleeps for.
    POOL.1.notify_all();
    for one in out { dismiss(one); }
}
fn watch() {
    let mut pool = pool();
    loop {
        let Some(next) = pool.kept.iter().map(|k| k.until).min() else { pool.watched = false; return };
        let now = Instant::now();
        if next > now { pool = POOL.1.wait_timeout(pool, next - now).unwrap_or_else(|e| e.into_inner()).0; continue; }
        let (gone, stay): (Vec<Kept>, Vec<Kept>) = std::mem::take(&mut pool.kept).into_iter().partition(|k| k.until <= now);
        pool.kept = stay;
        drop(pool);
        for one in gone { dismiss(one); }
        pool = self::pool();
    }
}
fn dismiss(one: Kept) { leave(one.engine.home, one.engine.child, Some(one.engine.input), Some(one.engine.lines), Some(one.at)); }

/// Nobody waits for it: it saves its session and goes, and the answer is already on the screen. Whoever goes on with that session
/// waits in `take`.
pub(super) fn leave(home: PathBuf, mut child: Child, input: Option<ChildStdin>, lines: Option<BufReader<ChildStdout>>, at: Option<At>) {
    drop(input);
    if let Some(at) = &at { *pool().leaving.entry(at.clone()).or_default() += 1; }
    std::thread::spawn(move || {
        // What it says as it leaves is read by nobody, but it must not find the pipe closed before it has saved.
        let _lines = lines;
        let limit = Instant::now() + LEAVES;
        while matches!(child.try_wait(), Ok(None)) && Instant::now() < limit { std::thread::sleep(Duration::from_millis(15)); }
        if matches!(child.try_wait(), Ok(None)) { crate::hand::end(child.id()); }
        if child.wait().is_ok() { crate::leash::release(&home, child.id()); }
        if let Some(at) = at {
            let mut pool = pool();
            if let Some(n) = pool.leaving.get_mut(&at) { *n -= 1; if *n == 0 { pool.leaving.remove(&at); } }
            drop(pool);
            POOL.1.notify_all();
        }
    });
}

/// The ones that work there leave now: their folder goes away, or Bruh closes.
pub(crate) fn clear(inside: impl Fn(&Path) -> bool) { release(|k| inside(&k.at.0)) }
/// The ones of a conversation that is gone, or that goes back to before what they remember.
pub(crate) fn forget(sessions: &[crate::model::Session]) { release(|k| sessions.iter().any(|s| s.id == k.at.1)) }
/// The ones of a client whose account or program is about to change, until they are gone. Never from the thread of a window.
pub fn retire(client: Client) {
    let mine: Vec<At> = pool().kept.iter().filter(|k| k.client == client).map(|k| k.at.clone()).collect();
    release(|k| k.client == client);
    gone(|at| mine.contains(at));
}
fn release(which: impl Fn(&Kept) -> bool) {
    let mut pool = pool();
    let (gone, stay): (Vec<Kept>, Vec<Kept>) = std::mem::take(&mut pool.kept).into_iter().partition(which);
    pool.kept = stay;
    drop(pool);
    POOL.1.notify_all();
    for one in gone { dismiss(one); }
}
/// The same, until they are gone.
#[cfg(windows)]
pub(crate) fn empty(folder: &Path) {
    clear(|f| f.starts_with(folder));
    gone(|at| at.0.starts_with(folder));
}
/// Waits for the ones that are leaving: a little more than what they are given before they are made to.
fn gone(which: impl Fn(&At) -> bool) {
    let limit = Instant::now() + LEAVES + Duration::from_secs(1);
    let mut pool = pool();
    while pool.leaving.keys().any(&which) {
        let left = limit.saturating_duration_since(Instant::now());
        if left.is_zero() { break; }
        pool = POOL.1.wait_timeout(pool, left).unwrap_or_else(|e| e.into_inner()).0;
    }
}
/// How many wait now.
pub fn waiting() -> usize { pool().kept.len() }
