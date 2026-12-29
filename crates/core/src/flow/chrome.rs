//! The Chrome where Flow lives, without a window. The connector would open one in sight; here it is started before it, with the
//! same folder and the same door, so that it finds it there. It only shows itself to sign in, which nobody can do for the user.
use crate::{Done, process};
use std::{io::{Read, Write}, net::{SocketAddr, TcpStream}, path::PathBuf, process::{Child, Command, Stdio}, sync::Mutex, time::{Duration, Instant}};

/// The door the connector knocks at, or the one it was told.
pub fn port() -> u16 { std::env::var("FLOW_MCP_CDP_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(9333) }
/// How long it stays without work before it leaves: it is half a giga of memory.
const IDLE: Duration = Duration::from_secs(300);

/// The one Bruh started, since when nobody uses it and how many are using it. One started by others is never closed.
struct Ours { child: Child, shown: bool }
#[derive(Default)]
struct Keep { ours: Option<Ours>, busy: usize, since: Option<Instant>, watched: bool }
static KEEP: Mutex<Keep> = Mutex::new(Keep { ours: None, busy: 0, since: None, watched: false });
fn keep() -> std::sync::MutexGuard<'static, Keep> { KEEP.lock().unwrap_or_else(|e| e.into_inner()) }

/// While one of these is held, it is not closed for being idle.
pub struct Using;
impl Using { pub fn new() -> Using { keep().busy += 1; Using } }
impl Drop for Using { fn drop(&mut self) { let mut k = keep(); k.busy -= 1; k.since = Some(Instant::now()); } }

fn folder() -> PathBuf { process::home().join(".flow-mcp/chrome-profile") }
fn program() -> Option<PathBuf> {
    let home = process::home();
    let mut all: Vec<PathBuf> = std::env::var_os("FLOW_MCP_CHROME").map(PathBuf::from).into_iter().collect();
    if cfg!(windows) {
        for key in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] { if let Some(base) = std::env::var_os(key) { all.push(PathBuf::from(base).join("Google/Chrome/Application/chrome.exe")); } }
    } else {
        let inside = "Google Chrome.app/Contents/MacOS/Google Chrome";
        all.extend([PathBuf::from("/Applications").join(inside), home.join("Applications").join(inside)]);
    }
    all.into_iter().find(|p| p.is_file())
}

/// What answers at its door, or nothing.
fn version() -> Option<String> {
    let mut line = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port())), Duration::from_millis(400)).ok()?;
    line.set_read_timeout(Some(Duration::from_millis(1500))).ok()?;
    line.write_all(format!("GET /json/version HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", port()).as_bytes()).ok()?;
    let mut said = Vec::new();
    // It may keep the line open after answering: what came is enough.
    let mut part = [0; 2048];
    while let Ok(n) = line.read(&mut part) { if n == 0 { break; } said.extend_from_slice(&part[..n]); if said.contains(&b'}') { break; } }
    let said = String::from_utf8_lossy(&said).into_owned();
    said.contains("webSocketDebuggerUrl").then_some(said)
}

fn start(shown: bool) -> Done<()> {
    let program = program().ok_or(t!("Flow necesita Google Chrome instalado."))?;
    let folder = folder();
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let mut order = Command::new(program);
    order.arg(format!("--user-data-dir={}", folder.display())).arg(format!("--remote-debugging-port={}", port())).args(["--no-first-run", "--no-default-browser-check"]);
    if !shown { order.args(["--headless=new", "--window-size=1440,900", "--mute-audio"]); }
    order.arg("https://flow.google.com/?hl=en").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let child = order.spawn().map_err(|e| e.to_string())?;
    keep().ours = Some(Ours { child, shown });
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end { if version().is_some() { watch(); return Ok(()); } std::thread::sleep(Duration::from_millis(200)); }
    close();
    Err(t!("El navegador de Flow no arrancó.").into())
}

/// There is one, and it is out of sight if it is Bruh's to hide.
pub fn ready() -> Done<()> {
    // The window for signing in did its work once somebody asks for something again.
    if keep().ours.as_ref().is_some_and(|o| o.shown) { close(); }
    if version().is_some() { return Ok(()); }
    start(false)
}
/// Shows its window, only to sign in. True when it is there to be seen.
pub fn show() -> bool {
    close();
    // Somebody else's, which is not Bruh's to close: with a window, that is where to sign in.
    if let Some(said) = version() { return !said.contains("Headless"); }
    start(true).is_ok()
}
/// Leaves, as Chrome likes to be told, so that the session is kept whole.
pub fn close() {
    let Some(mut ours) = keep().ours.take() else { return };
    #[cfg(unix)]
    // SAFETY: a signal to a child that has not been waited for, so its number is still its own.
    unsafe { libc::kill(ours.child.id() as i32, libc::SIGTERM); }
    #[cfg(windows)]
    let _ = process::order("taskkill").args(["/PID", &ours.child.id().to_string(), "/T"]).output();
    let end = Instant::now() + Duration::from_secs(4);
    while Instant::now() < end { if !matches!(ours.child.try_wait(), Ok(None)) { return; } std::thread::sleep(Duration::from_millis(100)); }
    let _ = ours.child.kill();
    let _ = ours.child.wait();
}
/// One thread looks after it while it lives.
fn watch() {
    { let mut k = keep(); if k.watched { return; } k.watched = true; }
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(20));
        let mut k = keep();
        let Some(ours) = &mut k.ours else { k.watched = false; return };
        // Closed by hand.
        if !matches!(ours.child.try_wait(), Ok(None)) { (k.ours, k.watched) = (None, false); return; }
        // Its window is the user's while they sign in.
        if ours.shown || k.busy > 0 || k.since.is_some_and(|t| t.elapsed() < IDLE) { continue; }
        k.watched = false;
        drop(k);
        return close();
    });
}
