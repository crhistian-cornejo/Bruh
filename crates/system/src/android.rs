//! The emulator of Android that the user has installed: where its tools are, how one of its phones is turned on without a window, and
//! its screen, its fingers and its keys. They come through the channel that the emulator opens for Android Studio: HTTP/2 on this same
//! computer, with a key that it writes for its user only. The few messages used are written here by hand; their numbers are the ones of
//! `emulator_controller.proto`, which comes with the emulator. The same for the Mac and Windows.
pub mod hands;
pub mod make;
use bruh_core::{android::Door, process};
use bytes::{Bytes, BytesMut};
use std::{path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{Arc, Mutex, atomic::{AtomicU32, Ordering}}, time::Duration};
use tokio::sync::mpsc;

// MARK: Tools

/// The tools of Android on this computer: where its own variables say, or where each installer leaves them.
#[derive(Clone, Debug, PartialEq)]
pub struct Kit { pub root: PathBuf, pub emulator: PathBuf, pub adb: PathBuf }
pub fn kit() -> Option<Kit> {
    let end = if cfg!(windows) { ".exe" } else { "" };
    let home = process::home();
    let said = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].iter().filter_map(std::env::var_os).map(PathBuf::from);
    let usual = [home.join("Library/Android/sdk"), home.join("AppData/Local/Android/Sdk"), home.join("Android/Sdk"), "/opt/homebrew/share/android-commandlinetools".into(), "/usr/local/share/android-commandlinetools".into()];
    said.chain(usual).map(|root| Kit { emulator: root.join(format!("emulator/emulator{end}")), adb: root.join(format!("platform-tools/adb{end}")), root }).find(|k| k.emulator.is_file() && k.adb.is_file())
}
/// Where the phones are kept.
pub fn phones() -> PathBuf {
    std::env::var_os("ANDROID_AVD_HOME").map(PathBuf::from).or_else(|| std::env::var_os("ANDROID_USER_HOME").map(|h| PathBuf::from(h).join("avd"))).unwrap_or_else(|| process::home().join(".android/avd"))
}
/// Where each emulator says how to reach it.
fn doors() -> PathBuf {
    let home = process::home();
    if cfg!(windows) { home.join("AppData/Local/Temp/avd/running") } else if cfg!(target_os = "macos") { home.join("Library/Caches/TemporaryItems/avd/running") }
    else { std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| home.join(".android")).join("avd/running") }
}
#[cfg(unix)]
fn alive(pid: u32) -> bool { unsafe { libc::kill(pid as i32, 0) == 0 } }
#[cfg(windows)]
fn alive(pid: u32) -> bool {
    use windows::Win32::{Foundation::{CloseHandle, STILL_ACTIVE}, System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION}};
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut code = 0;
        let fine = GetExitCodeProcess(handle, &mut code).is_ok() && code == STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(handle);
        fine
    }
}
pub fn running() -> std::collections::HashMap<String, Door> { bruh_core::android::running(&doors(), alive) }

/// A command that knows where Android is and that opens no window of its own.
fn order(program: &Path, kit: &Kit) -> Command {
    let mut c = process::order(program);
    c.env("ANDROID_HOME", &kit.root).env("ANDROID_SDK_ROOT", &kit.root);
    c
}
/// Turns a phone on, hidden. It has a window neither in the Dock nor on the desktop: Bruh is its window.
pub fn turn_on(kit: &Kit, id: &str) -> std::io::Result<Child> {
    let free = || std::net::TcpListener::bind(("127.0.0.1", 0)).and_then(|l| l.local_addr()).map(|a| a.port());
    let mut c = order(&kit.emulator, kit);
    c.args(["-avd", id, "-no-window", "-no-boot-anim", "-gpu", if cfg!(windows) { "auto" } else { "host" }, "-grpc", &free()?.to_string(), "-grpc-use-token"]);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
}
/// What a tool said and whether it went well. `child` is told its number while it runs, so that it can be stopped.
pub fn run(kit: &Kit, program: &Path, words: &[String], folder: Option<&Path>, serial: Option<&str>, child: Option<Arc<AtomicU32>>) -> (bool, String) {
    let mut c = order(program, kit);
    c.args(words).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(f) = folder { c.current_dir(f); }
    if let Some(s) = serial { c.env("ANDROID_SERIAL", s); }
    if let Some(java) = java() { c.env("JAVA_HOME", java); }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    let run = match c.spawn() { Ok(r) => r, Err(why) => return (false, why.to_string()) };
    if let Some(n) = &child { n.store(run.id(), Ordering::SeqCst); }
    let done = run.wait_with_output();
    if let Some(n) = &child { n.store(0, Ordering::SeqCst); }
    match done { Ok(o) => (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))), Err(why) => (false, why.to_string()) }
}
/// Stops what `run` is doing, with everything it started.
pub fn stop(child: &AtomicU32) {
    let pid = child.swap(0, Ordering::SeqCst);
    if pid == 0 { return; }
    #[cfg(unix)]
    unsafe { libc::killpg(pid as i32, libc::SIGTERM); }
    #[cfg(windows)]
    { let _ = process::order("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).spawn(); }
}
/// The Java for Gradle: the user's, or the one Android Studio brings.
fn java() -> Option<PathBuf> {
    if let Some(set) = std::env::var_os("JAVA_HOME") { return Some(set.into()); }
    let home = process::home();
    let mut all: Vec<PathBuf> = vec!["/Applications/Android Studio.app/Contents/jbr/Contents/Home".into(), home.join("Applications/Android Studio.app/Contents/jbr/Contents/Home"), "C:/Program Files/Android/Android Studio/jbr".into()];
    all.extend(["", "@21", "@17"].iter().map(|v| format!("/opt/homebrew/opt/openjdk{v}/libexec/openjdk.jdk/Contents/Home").into()));
    all.into_iter().find(|p| p.join("bin").is_dir())
}
/// Turns a phone off as its own button does, so that it keeps what it has to keep.
pub fn turn_off(kit: &Kit, serial: &str) { let _ = order(&kit.adb, kit).args(["-s", serial, "emu", "kill"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); }

/// The keys of a phone, through a shell of its own that stays open: starting one for each would take longer than the key. The channel
/// has keys too, but it drops them when the phone was made without a keyboard, which is the usual.
pub struct Hand(Child);
impl Hand {
    pub fn new(kit: &Kit, serial: &str) -> std::io::Result<Hand> { order(&kit.adb, kit).args(["-s", serial, "shell"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(Hand) }
    fn say(&mut self, line: &str) -> bool { use std::io::Write; self.0.stdin.as_mut().is_some_and(|i| writeln!(i, "{line}").and_then(|_| i.flush()).is_ok()) }
    /// A key by its number in Android (`KeyEvent.KEYCODE_…`). False when the phone is no longer there.
    pub fn key(&mut self, code: u32) -> bool { self.say(&format!("cmd input keyevent {code}")) }
    /// What is typed. Android only types the letters of an American keyboard: `live` takes the rest by the clipboard.
    pub fn text(&mut self, words: &str, live: Option<&Live>) -> bool {
        match live { Some(live) if !words.chars().all(|c| (' '..='~').contains(&c)) => { live.clip(words); self.say("sleep 0.15; cmd input keyevent 279") } _ => self.say(&format!("cmd input text {}", typed(words))) }
    }
    /// Light or dark, the other one of now.
    pub fn switch_look(&mut self) -> bool { self.say("case \"$(cmd uimode night)\" in *yes*) cmd uimode night no;; *) cmd uimode night yes;; esac") }
}
impl Drop for Hand { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
/// As `input text` wants it: its spaces are `%s`, and nothing of it is read by the shell.
fn typed(words: &str) -> String { format!("'{}'", words.replace(' ', "%s").replace('\'', "'\\''")) }
/// The screen as it is, in a file.
pub fn capture(kit: &Kit, serial: &str, file: &Path) -> Result<(), String> {
    let out = order(&kit.adb, kit).args(["-s", serial, "exec-out", "screencap", "-p"]).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if !out.stdout.starts_with(b"\x89PNG") { return Err(String::from_utf8_lossy(if out.stderr.is_empty() { &out.stdout } else { &out.stderr }).into_owned()); }
    std::fs::write(file, &out.stdout).map_err(|e| e.to_string())
}

// MARK: Messages

/// The bytes of a message of protobuf: numbers and pieces, each with its place.
#[derive(Default)]
struct Letter(Vec<u8>);
impl Letter {
    fn raw(&mut self, mut n: u64) { while n > 127 { self.0.push(n as u8 | 128); n >>= 7; } self.0.push(n as u8); }
    fn number(mut self, place: u32, n: i64) -> Self { if n != 0 { self.raw((place << 3) as u64); self.raw(n as u64); } self }
    fn piece(mut self, place: u32, bytes: &[u8]) -> Self { self.raw((place << 3 | 2) as u64); self.raw(bytes.len() as u64); self.0.extend_from_slice(bytes); self }
    fn floats(self, place: u32, all: &[f32]) -> Self { let bytes: Vec<u8> = all.iter().flat_map(|f| f.to_le_bytes()).collect(); self.piece(place, &bytes) }
}
enum Part<'a> { Number(u64), Bytes(&'a [u8]) }
/// What a message brings, in order. What is broken ends it.
fn parts(mut from: &[u8]) -> Vec<(u32, Part<'_>)> {
    fn number(from: &mut &[u8]) -> Option<u64> { let mut n = 0; for i in 0..10 { let (b, rest) = from.split_first()?; *from = rest; n |= ((b & 127) as u64) << (7 * i); if b & 128 == 0 { return Some(n); } } None }
    fn take<'a>(from: &mut &'a [u8], n: usize) -> Option<&'a [u8]> { let (a, b) = from.split_at_checked(n)?; *from = b; Some(a) }
    let mut all = vec![];
    while let Some(tag) = number(&mut from) {
        let part = match tag & 7 { 0 => number(&mut from).map(Part::Number), 1 => take(&mut from, 8).map(Part::Bytes), 2 => number(&mut from).and_then(|n| take(&mut from, n as usize)).map(Part::Bytes), 5 => take(&mut from, 4).map(Part::Bytes), _ => None };
        match part { Some(p) => all.push(((tag >> 3) as u32, p)), None => break }
    }
    all
}

/// One picture of the screen, with its colours in the order that the window paints them. Already turned as the phone is held.
pub struct Frame { pub width: u32, pub height: u32, pub pixels: Vec<u8>, /** Quarter turns to the left. */ pub turned: u32 }
fn frame(said: &[u8]) -> Option<Frame> {
    let (mut width, mut height, mut turned, mut pixels) = (0, 0, 0, None);
    for (place, part) in parts(said) {
        match (place, part) {
            (1, Part::Bytes(format)) => for (place, part) in parts(format) {
                match (place, part) { (3, Part::Number(n)) => width = n as u32, (4, Part::Number(n)) => height = n as u32,
                    (2, Part::Bytes(r)) => for (place, part) in parts(r) { if let (1, Part::Number(n)) = (place, part) { turned = n as u32 % 4; } }, _ => {} }
            },
            (4, Part::Bytes(b)) => pixels = Some(b),
            _ => {}
        }
    }
    let mut pixels = pixels.filter(|p| width > 0 && p.len() == width as usize * height as usize * 4)?.to_vec();
    for p in pixels.as_chunks_mut::<4>().0 { p.swap(0, 2); p[3] = 255; }
    Some(Frame { width, height, pixels, turned })
}

// MARK: The channel

/// What is asked of the phone.
enum Ask { Screen(u32, u32), Call(&'static str, Vec<u8>) }
/// What the phone tells. A picture waits in `Live::frame`: only the last one matters.
#[derive(Clone, Debug, PartialEq)]
pub enum News { Frame, Gone(String) }
/// The screen of a phone that is on, for as long as this is kept.
pub struct Live { ask: mpsc::UnboundedSender<Ask>, last: Arc<Mutex<Option<Frame>>> }
impl Live {
    /// `tell` is called from a thread of its own.
    pub fn open(door: &Door, size: (u32, u32), tell: impl Fn(News) + Send + Sync + 'static) -> Live {
        let (ask, heard) = mpsc::unbounded_channel();
        let last = Arc::new(Mutex::new(None));
        let (port, key, kept) = (door.port, door.key.clone(), last.clone());
        let _ = ask.send(Ask::Screen(size.0, size.1));
        std::thread::Builder::new().name("android".into()).spawn(move || {
            let Ok(world) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
            let tell = Arc::new(tell);
            let why = world.block_on(live(port, key, heard, kept, tell.clone()));
            // Without a reason it was left on purpose.
            if let Err(why) = why { tell(News::Gone(why)); }
        }).ok();
        Live { ask, last }
    }
    pub fn frame(&self) -> Option<Frame> { self.last.lock().unwrap_or_else(|e| e.into_inner()).take() }
    /// The pictures come from now on inside this size, which is the one they are seen at.
    pub fn size(&self, width: u32, height: u32) { let _ = self.ask.send(Ask::Screen(width, height)); }
    fn call(&self, name: &'static str, letter: Letter) { let _ = self.ask.send(Ask::Call(name, letter.0)); }
    /// A finger at a pixel of the screen of the phone, held upright. `down` is false when it leaves.
    pub fn touch(&self, x: i32, y: i32, down: bool) {
        let finger = Letter::default().number(1, x as i64).number(2, y as i64).number(4, if down { 1 } else { 0 }).number(7, 1);
        self.call("sendTouch", Letter::default().piece(1, &finger.0));
    }
    /// Leaves words in the clipboard of the phone.
    pub fn clip(&self, words: &str) { self.call("setClipboard", Letter::default().piece(1, words.as_bytes())); }
    /// How the phone is held, in degrees to its left.
    pub fn turn(&self, degrees: i32) {
        let to = ((degrees + 180).rem_euclid(360) - 180) as f32;
        let way = Letter::default().floats(1, &[0.0, 0.0, to]);
        self.call("setPhysicalModel", Letter::default().number(1, 1).piece(3, &way.0));
    }
}
type Sender = h2::client::SendRequest<Bytes>;
fn said(e: impl std::fmt::Display) -> String { e.to_string() }
async fn request(to: &mut Sender, name: &str, key: Option<&str>, letter: &[u8]) -> Result<h2::client::ResponseFuture, String> {
    let mut r = http::Request::post(format!("http://127.0.0.1/android.emulation.control.EmulatorController/{name}")).header("content-type", "application/grpc").header("te", "trailers");
    if let Some(k) = key { r = r.header("authorization", format!("Bearer {k}")); }
    let mut one = to.clone().ready().await.map_err(said)?;
    let (answer, mut body) = one.send_request(r.body(()).map_err(said)?, false).map_err(said)?;
    let mut bytes = BytesMut::with_capacity(letter.len() + 5);
    bytes.extend_from_slice(&[0]);
    bytes.extend_from_slice(&(letter.len() as u32).to_be_bytes());
    bytes.extend_from_slice(letter);
    body.send_data(bytes.freeze(), true).map_err(said)?;
    *to = one;
    Ok(answer)
}
async fn live(port: u16, key: Option<String>, mut heard: mpsc::UnboundedReceiver<Ask>, last: Arc<Mutex<Option<Frame>>>, tell: Arc<impl Fn(News) + Send + Sync + 'static>) -> Result<(), String> {
    let line = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.map_err(said)?;
    let _ = line.set_nodelay(true);
    // A whole picture fits without waiting for the other side to give way.
    let (mut to, line) = h2::client::Builder::new().initial_window_size(32 << 20).initial_connection_window_size(64 << 20).max_frame_size(4 << 20).handshake::<_, Bytes>(line).await.map_err(said)?;
    let mut line = tokio::spawn(line);
    let mut watching: Option<tokio::task::JoinHandle<()>> = None;
    let (fell, mut fallen) = mpsc::unbounded_channel::<String>();
    loop {
        let next = tokio::select! { next = heard.recv() => next, why = fallen.recv() => return Err(why.unwrap_or_default()), _ = &mut line => return Err(String::new()) };
        match next {
            None => return Ok(()),
            Some(Ask::Call(name, letter)) => { let answer = request(&mut to, name, key.as_deref(), &letter).await?; tokio::spawn(async move { let _ = answer.await; }); }
            Some(Ask::Screen(width, height)) => {
                if let Some(w) = watching.take() { w.abort(); }
                let letter = Letter::default().number(1, 1).number(3, width as i64).number(4, height as i64);
                let answer = request(&mut to, "streamScreenshot", key.as_deref(), &letter.0).await?;
                let (last, tell, fell) = (last.clone(), tell.clone(), fell.clone());
                watching = Some(tokio::spawn(async move { if let Err(why) = pictures(answer, last, tell).await { let _ = fell.send(why); } }));
            }
        }
    }
}
async fn pictures(answer: h2::client::ResponseFuture, last: Arc<Mutex<Option<Frame>>>, tell: Arc<impl Fn(News) + Send + Sync + 'static>) -> Result<(), String> {
    let answer = tokio::time::timeout(Duration::from_secs(20), answer).await.map_err(said)?.map_err(said)?;
    // A refusal comes in the head, with no body.
    if let Some(code) = answer.headers().get("grpc-status").filter(|c| *c != "0") { return Err(format!("gRPC {}", code.to_str().unwrap_or("?"))); }
    let mut body = answer.into_body();
    let mut wait = BytesMut::new();
    while let Some(some) = body.data().await {
        let some = some.map_err(said)?;
        let _ = body.flow_control().release_capacity(some.len());
        wait.extend_from_slice(&some);
        while wait.len() >= 5 {
            let long = u32::from_be_bytes([wait[1], wait[2], wait[3], wait[4]]) as usize;
            if wait.len() < long + 5 { wait.reserve(long + 5 - wait.len()); break; }
            let whole = wait.split_to(long + 5);
            // If another has already come, this one would never be seen.
            if wait.len() >= 5 && wait.len() >= u32::from_be_bytes([wait[1], wait[2], wait[3], wait[4]]) as usize + 5 { continue; }
            if let Some(f) = frame(&whole[5..]) { *last.lock().unwrap_or_else(|e| e.into_inner()) = Some(f); tell(News::Frame); }
        }
    }
    Err(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_letter_is_read_as_it_was_written() {
        let inner = Letter::default().number(3, 2).number(4, 1).piece(2, &Letter::default().number(1, 3).0);
        let whole = Letter::default().piece(1, &inner.0).piece(4, &[1, 2, 3, 9, 4, 5, 6, 9]).number(5, 300);
        let f = frame(&whole.0).unwrap();
        assert_eq!((f.width, f.height, f.turned, f.pixels), (2, 1, 3, vec![3, 2, 1, 255, 6, 5, 4, 255]));
        assert!(frame(&whole.0[..whole.0.len() - 8]).is_none() && frame(&[0xff; 12]).is_none(), "what is cut is not painted");
        assert_eq!(Letter::default().number(1, 300).0, [8, 0xac, 2]);
    }
    #[test]
    fn what_is_typed_is_never_an_order() { assert_eq!(typed("it's $(rm) ok"), "'it'\\''s%s$(rm)%sok'"); }
}
