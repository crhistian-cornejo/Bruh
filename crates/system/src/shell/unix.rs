//! A pseudo-terminal of the system, with `forkpty` as the Swift app does it.
use super::{Heard, Listener};
use std::{
    ffi::{CStr, CString},
    os::{fd::{AsRawFd, FromRawFd, OwnedFd, RawFd}, unix::{ffi::OsStrExt, fs::PermissionsExt}},
    path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc},
    time::{Duration, Instant},
};

fn executable(path: &Path) -> bool { std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) }
/// Who the user is, as the system has it: the name and the shell.
fn account() -> (String, String) {
    unsafe {
        let entry = libc::getpwuid(libc::getuid());
        if entry.is_null() { return Default::default(); }
        let text = |p: *const libc::c_char| if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() };
        (text((*entry).pw_name), text((*entry).pw_shell))
    }
}
pub fn program() -> PathBuf {
    let own = PathBuf::from(account().1);
    if executable(&own) { own } else { "/bin/zsh".into() }
}

/// One the computer has: with a name it does not know, accents come out as codes. There is no es_PE, for one.
fn language(tongue: &str, region: &str) -> String {
    [format!("{tongue}_{region}"), format!("{tongue}_{}", tongue.to_uppercase()), "en_US".to_owned()].into_iter().map(|w| w + ".UTF-8")
        .find(|w| Path::new("/usr/share/locale").join(w).exists()).unwrap_or_else(|| "en_US.UTF-8".into())
}
#[cfg(target_os = "macos")]
fn tongue() -> (String, String) {
    let locale = objc2_foundation::NSLocale::currentLocale();
    #[allow(deprecated)]
    (locale.languageCode().to_string(), locale.countryCode().map(|c| c.to_string()).unwrap_or_default())
}
#[cfg(not(target_os = "macos"))]
fn tongue() -> (String, String) { ("es".into(), String::new()) }

fn environment(program: &Path) -> Vec<(String, String)> {
    let own = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let user = account().0;
    let lang = own("LANG").unwrap_or_else(|| { let (tongue, region) = tongue(); language(&tongue, &region) });
    let mut env: Vec<(String, String)> = [
        ("HOME", own("HOME").unwrap_or_default()), ("USER", user.clone()), ("LOGNAME", user), ("SHELL", program.to_string_lossy().into_owned()), ("TERM", "xterm-256color".into()),
        ("COLORTERM", "truecolor".into()), ("TERM_PROGRAM", "Bruh".into()), ("PATH", "/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin".into()), ("TMPDIR", std::env::temp_dir().to_string_lossy().into_owned()), ("LANG", lang),
    ].into_iter().map(|(n, v)| (n.to_owned(), v)).collect();
    if let Some(keys) = own("SSH_AUTH_SOCK") { env.push(("SSH_AUTH_SOCK".into(), keys)); }
    env
}

/// The shell also says how each command ended, in words that are not shown. The settings of the user are read as always.
fn telling(program: &Path) -> Vec<(String, String)> {
    match program.file_name().and_then(|n| n.to_str()) {
        Some("zsh") => {
            use std::os::unix::fs::DirBuilderExt;
            let place = std::env::temp_dir().join("bruh-native-terminal");
            let text = "unset ZDOTDIR\n[[ -r \"$HOME/.zshenv\" ]] && source \"$HOME/.zshenv\"\nif [[ -o interactive ]]; then\n  _bruh_told() { local code=$?; builtin print -n \"\\e]133;D;${code}\\a\" >$TTY }\n  typeset -ga precmd_functions\n  precmd_functions+=(_bruh_told)\nfi\n";
            let made = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&place);
            if made.is_err() || std::fs::write(place.join(".zshenv"), text).is_err() { return vec![]; }
            vec![("ZDOTDIR".into(), place.to_string_lossy().into_owned())]
        }
        Some("bash") => vec![("PROMPT_COMMAND".into(), r#"printf '\033]133;D;%s\007' "$?""#.into())],
        _ => vec![],
    }
}

fn pipe() -> Option<(OwnedFd, OwnedFd)> {
    let mut ends = [0; 2];
    unsafe {
        if libc::pipe(ends.as_mut_ptr()) != 0 { return None; }
        for end in ends { libc::fcntl(end, libc::F_SETFD, libc::FD_CLOEXEC); }
        Some((OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])))
    }
}

pub struct Shell {
    pid: libc::pid_t,
    /// The child was waited for: its number may already be of another.
    over: Arc<AtomicBool>,
    live: Option<Live>,
}
struct Live { master: Arc<OwnedFd>, write: mpsc::Sender<Vec<u8>>, wake: Arc<(OwnedFd, OwnedFd)> }

pub fn start(program: &Path, arguments: Option<&[&str]>, folder: &Path, columns: u16, rows: u16, more: &[(&str, &str)], heard: Listener) -> Option<Shell> {
    // A dash before the name makes it a login shell, which reads the user's own settings.
    let login = format!("-{}", program.file_name()?.to_string_lossy());
    let words: Vec<CString> = arguments.map(|a| a.to_vec()).unwrap_or_else(|| vec![login.as_str()]).iter().filter_map(|w| CString::new(*w).ok()).collect();
    let mut env = environment(program);
    if arguments.is_none() { env.extend(telling(program)); }
    for (name, value) in more { env.retain(|(n, _)| n != name); env.push((name.to_string(), value.to_string())); }
    let env: Vec<CString> = env.iter().filter_map(|(n, v)| CString::new(format!("{n}={v}")).ok()).collect();
    let pointers = |all: &[CString]| all.iter().map(|w| w.as_ptr()).chain([std::ptr::null()]).collect::<Vec<_>>();
    let (argv, envp) = (pointers(&words), pointers(&env));
    let program = CString::new(program.as_os_str().as_bytes()).ok()?;
    let folder = CString::new(folder.as_os_str().as_bytes()).ok()?;
    let wake = Arc::new(pipe()?);
    let mut size = libc::winsize { ws_row: rows, ws_col: columns, ws_xpixel: 0, ws_ypixel: 0 };
    let most = unsafe { libc::getdtablesize() }.min(4096);
    let mut hand: RawFd = -1;
    // Between the fork and the program only calls that are safe there are made.
    let pid = unsafe { libc::forkpty(&mut hand, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) };
    if pid == 0 {
        unsafe {
            let mut none: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
            for signal in 1..32 { libc::signal(signal, libc::SIG_DFL); }
            for fd in 3..most { libc::close(fd); }
            if libc::chdir(folder.as_ptr()) != 0 { libc::chdir(c"/".as_ptr()); }
            libc::execve(program.as_ptr(), argv.as_ptr(), envp.as_ptr());
            libc::_exit(127);
        }
    }
    if pid < 0 { return None; }
    unsafe { libc::fcntl(hand, libc::F_SETFD, libc::FD_CLOEXEC) };
    let master = Arc::new(unsafe { OwnedFd::from_raw_fd(hand) });
    let over = Arc::new(AtomicBool::new(false));
    let (write, typed) = mpsc::channel::<Vec<u8>>();
    let (from, keys) = (master.clone(), master.clone());
    let woken = wake.clone();
    std::thread::Builder::new().name("shell-read".into()).spawn(move || listen(&from, &woken, heard)).ok()?;
    std::thread::Builder::new().name("shell-write".into()).spawn(move || for bytes in typed { send_all(keys.as_raw_fd(), &bytes) }).ok()?;
    let (gone, ring) = (over.clone(), wake.clone());
    std::thread::Builder::new().name("shell-wait".into()).spawn(move || {
        let mut status = 0;
        while unsafe { libc::waitpid(pid, &mut status, 0) } < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {}
        gone.store(true, Ordering::SeqCst);
        unsafe { libc::write(ring.1.as_raw_fd(), b"e".as_ptr().cast(), 1) };
    }).ok()?;
    Some(Shell { pid, over, live: Some(Live { master, write, wake }) })
}

/// Passes on what the shell says until it leaves or the terminal is closed.
fn listen(master: &OwnedFd, wake: &(OwnedFd, OwnedFd), mut heard: Listener) {
    let mut room = vec![0u8; 65_536];
    let (mut open, mut left) = (true, None::<Instant>);
    loop {
        let mut ends = [libc::pollfd { fd: if open { master.as_raw_fd() } else { -1 }, events: libc::POLLIN, revents: 0 }, libc::pollfd { fd: wake.0.as_raw_fd(), events: libc::POLLIN, revents: 0 }];
        // What it said last is still on its way for a moment after it leaves.
        let wait = left.map_or(-1, |at: Instant| (at + Duration::from_millis(100)).saturating_duration_since(Instant::now()).as_millis() as i32);
        if unsafe { libc::poll(ends.as_mut_ptr(), 2, wait) } < 0 { continue; }
        if ends[1].revents != 0 {
            let mut word = [0u8; 1];
            if unsafe { libc::read(wake.0.as_raw_fd(), word.as_mut_ptr().cast(), 1) } != 1 || word[0] == b's' { return; }
            left = Some(Instant::now());
        }
        if ends[0].revents != 0 {
            let count = unsafe { libc::read(master.as_raw_fd(), room.as_mut_ptr().cast(), room.len()) };
            if count > 0 { if !heard(Heard::Bytes(room[..count as usize].to_vec())) { return; } }
            else if count == 0 || !matches!(std::io::Error::last_os_error().kind(), std::io::ErrorKind::Interrupted | std::io::ErrorKind::WouldBlock) { open = false; }
        }
        if left.is_some_and(|at| at.elapsed() >= Duration::from_millis(100)) { break; }
    }
    heard(Heard::Ended);
}
fn send_all(master: RawFd, bytes: &[u8]) {
    let mut sent = 0;
    while sent < bytes.len() {
        let count = unsafe { libc::write(master, bytes[sent..].as_ptr().cast(), bytes.len() - sent) };
        if count > 0 { sent += count as usize } else if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted { return; }
    }
}

impl Shell {
    pub fn alive(&self) -> bool { self.live.is_some() && !self.over.load(Ordering::SeqCst) }
    pub fn send(&self, bytes: &[u8]) { if let Some(live) = self.live.as_ref().filter(|_| self.alive()) { let _ = live.write.send(bytes.to_vec()); } }
    pub fn resize(&self, columns: u16, rows: u16) {
        let Some(live) = self.live.as_ref() else { return };
        let size = libc::winsize { ws_row: rows, ws_col: columns, ws_xpixel: 0, ws_ypixel: 0 };
        unsafe { libc::ioctl(live.master.as_raw_fd(), libc::TIOCSWINSZ, &size) };
    }
    pub fn working(&self) -> bool {
        let Some(live) = self.live.as_ref().filter(|_| self.alive()) else { return false };
        let front = unsafe { libc::tcgetpgrp(live.master.as_raw_fd()) };
        front > 0 && front != self.pid
    }
    pub fn stop(&mut self) {
        let Some(live) = self.live.take() else { return };
        if !self.over.load(Ordering::SeqCst) {
            unsafe {
                let front = libc::tcgetpgrp(live.master.as_raw_fd());
                if front > 0 && front != self.pid { libc::kill(-front, libc::SIGHUP); }
                libc::kill(-self.pid, libc::SIGHUP);
            }
        }
        unsafe { libc::write(live.wake.1.as_raw_fd(), b"s".as_ptr().cast(), 1) };
    }
}
