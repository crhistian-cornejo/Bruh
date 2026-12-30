//! The Mac.
mod ax;
mod eye;
mod hand;

use crate::keys::Chord;
use crate::platform::{App, Copied, Facts, Found, Grant, Input, Installed, Node, Page, Picture, Place, Platform, Point, Rect, Spot, Stuck, Win};
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSApplicationActivationOptions, NSApplicationActivationPolicy, NSPasteboard, NSPasteboardTypeString, NSRunningApplication, NSScreen, NSWorkspace,
    NSWorkspaceOpenConfiguration,
};
use objc2_core_graphics::{
    CGDisplayBounds, CGDisplayIsBuiltin, CGGetOnlineDisplayList, CGMainDisplayID, CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess,
};
use objc2_foundation::{
    NSArray, NSBundle, NSDictionary, NSError, NSFileManager, NSNumber, NSProcessInfo, NSString, NSURL, NSUserDefaults, ns_string,
};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::ffi::{CString, c_void};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

pub const PANES: [(&str, &str); 22] = [
    ("general", "com.apple.systempreferences.GeneralSettings"),
    ("wifi", "com.apple.wifi-settings-extension"),
    ("bluetooth", "com.apple.BluetoothSettings"),
    ("red", "com.apple.Network-Settings.extension"),
    ("sonido", "com.apple.Sound-Settings.extension"),
    ("pantallas", "com.apple.Displays-Settings.extension"),
    ("bateria", "com.apple.Battery-Settings.extension"),
    ("privacidad", "com.apple.settings.PrivacySecurity.extension"),
    ("notificaciones", "com.apple.Notifications-Settings.extension"),
    ("apariencia", "com.apple.Appearance-Settings.extension"),
    ("teclado", "com.apple.Keyboard-Settings.extension"),
    ("trackpad", "com.apple.Trackpad-Settings.extension"),
    ("raton", "com.apple.Mouse-Settings.extension"),
    ("actualizaciones", "com.apple.Software-Update-Settings.extension"),
    ("escritorio", "com.apple.Desktop-Settings.extension"),
    ("accesibilidad", "com.apple.Accessibility-Settings.extension"),
    ("inicio", "com.apple.LoginItems-Settings.extension"),
    ("concentracion", "com.apple.Focus-Settings.extension"),
    ("almacenamiento", "com.apple.settings.Storage"),
    ("impresoras", "com.apple.Print-Scan-Settings.extension"),
    ("compartir", "com.apple.Sharing-Settings.extension"),
    ("fecha", "com.apple.Date-Time-Settings.extension"),
];
/// Safari and those built on Chromium, which all understand the same words.
const SAFARI: [&str; 2] = ["com.apple.Safari", "com.apple.SafariTechnologyPreview"];
const CHROME: [&str; 11] = [
    "com.google.Chrome",
    "com.google.Chrome.canary",
    "com.brave.Browser",
    "com.microsoft.edgemac",
    "company.thebrowser.Browser",
    "company.thebrowser.dia",
    "com.vivaldi.Vivaldi",
    "com.operasoftware.Opera",
    "ai.perplexity.comet",
    "com.openai.atlas",
    "org.chromium.Chromium",
];

unsafe extern "C" {
    fn setiopolicy_np(kind: i32, scope: i32, policy: i32) -> i32;
}
/// Some answers of the system are only right on the main thread. If it is busy, nobody waits for it.
pub(super) fn on_main<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    if MainThreadMarker::new().is_some() {
        return Some(work());
    }
    let (tell, heard) = mpsc::channel();
    DispatchQueue::main().exec_async(move || _ = tell.send(work()));
    heard.recv_timeout(Duration::from_millis(400)).ok()
}
/// Runs a tool of the system and returns what it said, or nothing when it failed.
fn tool(program: &str, arguments: &[&str], seconds: u64) -> Option<String> {
    let mut child = Command::new(program).args(arguments).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut out = child.stdout.take()?;
    let (tell, heard) = mpsc::channel();
    std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = std::io::Read::read_to_end(&mut out, &mut text);
        let _ = tell.send(text);
    });
    let text = heard.recv_timeout(Duration::from_secs(seconds));
    if text.is_err() {
        let _ = child.kill();
    }
    let done = child.wait().ok()?.success();
    text.ok().filter(|_| done).map(|t| String::from_utf8_lossy(&t).trim().to_owned())
}
fn script(text: &str) -> Option<String> {
    tool("/usr/bin/osascript", &["-e", text], 8)
}
fn link(url: &str) -> Option<Retained<NSURL>> {
    NSURL::URLWithString(&NSString::from_str(url))
}
fn file(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}
fn path(url: &NSURL) -> Option<PathBuf> {
    url.path().map(|p| PathBuf::from(p.to_string()))
}
fn bundle(path: &Path) -> Option<String> {
    NSBundle::bundleWithURL(&file(path))?.bundleIdentifier().map(|i| i.to_string())
}
fn running(pid: u32) -> Option<Retained<NSRunningApplication>> {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32)
}
fn app(from: &NSRunningApplication) -> App {
    let text = |t: Option<Retained<NSString>>| t.map(|t| t.to_string()).unwrap_or_default();
    App {
        pid: from.processIdentifier() as u32,
        id: text(from.bundleIdentifier()),
        name: text(from.localizedName()),
        path: from.bundleURL().and_then(|u| path(&u)),
        handle: 0,
    }
}
fn install(place: PathBuf) -> Option<Installed> {
    let id = bundle(&place)?;
    let stem = place.file_stem()?.to_string_lossy().into_owned();
    let shown = NSFileManager::defaultManager().displayNameAtPath(&NSString::from_str(&place.to_string_lossy())).to_string();
    Some(Installed { id, name: shown.strip_suffix(".app").unwrap_or(&shown).to_owned(), others: vec![stem], path: place })
}

/// `--check-grant` makes the program say which permissions it has now and leave: macOS tells a running one only what it had when it began.
pub const CHECK: &str = "--check-grant";
/// To be called first thing in `main`. True when the program was only asked this, and has to end.
pub fn checked() -> bool {
    let asked = std::env::args().any(|a| a == CHECK);
    if asked {
        println!("{}", Grant::ALL.iter().filter(|g| known(**g)).map(|g| service(*g)).collect::<Vec<_>>().join(" "));
    }
    asked
}
fn service(grant: Grant) -> &'static str {
    if grant == Grant::Accessibility { "Accessibility" } else { "ScreenCapture" }
}
fn known(grant: Grant) -> bool {
    if grant == Grant::Accessibility { unsafe { objc2_application_services::AXIsProcessTrusted() } } else { CGPreflightScreenCaptureAccess() }
}

#[derive(Default)]
pub struct Mac {
    /// Windows of Bruh that let the mouse through: a click there goes to what is under them.
    ghosts: Mutex<Vec<u64>>,
    arrived: AtomicU8,
    /// Whether this program answers to `--check-grant`.
    checks: bool,
    asked: Mutex<Option<Instant>>,
    installed: Mutex<Option<(Instant, Vec<Installed>)>>,
    browsers: Mutex<Option<(Instant, HashSet<String>)>>,
}
impl Mac {
    pub fn new() -> Self {
        Self::default()
    }
    /// For a program whose `main` begins with `checked()`: a permission given while it runs is seen without opening it again.
    pub fn checking() -> Self {
        Self { checks: true, ..Self::default() }
    }
    fn arrived(&self, grant: Grant) -> bool {
        self.arrived.load(SeqCst) & (1 << grant as u8) != 0
    }
    fn look_again(&self) {
        let Ok(program) = std::env::current_exe() else { return };
        let said = tool(&program.to_string_lossy(), &[CHECK], 5).unwrap_or_default();
        for grant in Grant::ALL {
            if said.split_whitespace().any(|s| s == service(grant)) {
                self.arrived.fetch_or(1 << grant as u8, SeqCst);
            }
        }
    }
    /// Any app that opens web pages is a browser too, such as Firefox.
    fn others(&self) -> HashSet<String> {
        let mut kept = self.browsers.lock().unwrap();
        if let Some((when, all)) = &*kept
            && when.elapsed() < Duration::from_secs(300)
        {
            return all.clone();
        }
        let able = |url: &str| -> HashSet<String> {
            let Some(url) = link(url) else { return HashSet::new() };
            NSWorkspace::sharedWorkspace().URLsForApplicationsToOpenURL(&url).iter().filter_map(|u| bundle(&path(&u)?)).collect()
        };
        let all: HashSet<String> = able("https://example.com").intersection(&able("http://example.com")).cloned().collect();
        *kept = Some((Instant::now(), all.clone()));
        all
    }
    fn tell(&self, app: &App, order: &str) -> Option<String> {
        script(&format!("tell application id \"{}\" to {order}", app.id))
    }
}
fn tab(id: &str) -> Option<(&'static str, &'static str)> {
    if SAFARI.contains(&id) {
        Some(("current tab of front window", "name"))
    } else if CHROME.contains(&id) {
        Some(("active tab of front window", "title"))
    } else {
        None
    }
}

impl Platform for Mac {
    fn has(&self, grant: Grant) -> bool {
        if known(grant) || self.arrived(grant) {
            return true;
        }
        // Only while the user is giving it, and not at every look.
        let look = self.asked.lock().unwrap().as_mut().is_some_and(|last| {
            let due = last.elapsed() > Duration::from_millis(1000);
            if due {
                *last = Instant::now();
            }
            due
        });
        if look && self.checks {
            self.look_again();
        }
        self.arrived(grant)
    }
    /// Only after the user pressed a button. An entry of an older version looks on but does not work, so it goes away first.
    fn request(&self, grant: Grant) {
        if self.has(grant) {
            return;
        }
        if let Some(id) = NSBundle::mainBundle().bundleIdentifier() {
            tool("/usr/bin/tccutil", &["reset", service(grant), &id.to_string()], 10);
        }
        if grant == Grant::Accessibility {
            let options = NSDictionary::from_slices(&[ns_string!("AXTrustedCheckOptionPrompt")], &[&*NSNumber::new_bool(true)]);
            // SAFETY: a dictionary is the same thing in both frameworks.
            unsafe { objc2_application_services::AXIsProcessTrustedWithOptions(Some(&*Retained::as_ptr(&options).cast())) };
        } else {
            CGRequestScreenCaptureAccess();
        }
        if let Some(url) = link(&format!("x-apple.systempreferences:com.apple.preference.security?Privacy_{}", service(grant))) {
            NSWorkspace::sharedWorkspace().openURL(&url);
        }
        *self.asked.lock().unwrap() = Some(Instant::now());
    }

    fn front(&self) -> Option<App> {
        NSWorkspace::sharedWorkspace().frontmostApplication().map(|a| app(&a))
    }
    fn apps(&self) -> Vec<App> {
        let mine = std::process::id();
        NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular)
            .map(|a| app(&a))
            .filter(|a| a.pid != mine && !a.name.is_empty())
            .collect()
    }
    fn alive(&self, app: &App) -> bool {
        running(app.pid).is_some_and(|a| !a.isTerminated())
    }
    fn version(&self, app: &App) -> String {
        let facts = app.path.as_deref().and_then(|p| NSBundle::bundleWithURL(&file(p))).and_then(|b| b.infoDictionary());
        facts
            .and_then(|f| f.objectForKey(ns_string!("CFBundleShortVersionString")))
            .and_then(|v| v.downcast::<NSString>().ok())
            .map(|v| v.to_string())
            .unwrap_or_default()
    }
    fn installed(&self) -> Vec<Installed> {
        let mut kept = self.installed.lock().unwrap();
        if let Some((when, all)) = &*kept
            && when.elapsed() < Duration::from_secs(60)
        {
            return all.clone();
        }
        let own = crate::files::home().join("Applications");
        let places = ["/Applications", "/System/Applications", "/System/Applications/Utilities", "/Applications/Utilities"]
            .map(PathBuf::from)
            .into_iter()
            .chain([own]);
        let mut all: Vec<Installed> = places
            .flat_map(|p| std::fs::read_dir(p).into_iter().flatten().flatten())
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| e == "app"))
            .filter_map(install)
            .collect();
        all.extend(install("/System/Library/CoreServices/Finder.app".into()));
        *kept = Some((Instant::now(), all.clone()));
        all
    }
    fn launch(&self, app: &Installed) -> bool {
        NSWorkspace::sharedWorkspace().openURL(&file(&app.path))
    }
    fn raise(&self, app: &App) {
        if self.has(Grant::Accessibility) {
            ax::El::app(app.pid, 0.4).turn("AXFrontmost", true);
        } else if let Some(app) = running(app.pid) {
            app.activateWithOptions(NSApplicationActivationOptions::empty());
        }
    }
    fn quit(&self, app: &App) -> bool {
        running(app.pid).is_some_and(|a| a.terminate())
    }

    fn window(&self, app: &App) -> Option<Win> {
        ax::window(app.pid)
    }
    fn controls(&self, app: &App, unnamed: bool) -> Vec<Spot> {
        ax::controls(app.pid, unnamed)
    }
    fn menus(&self, app: &App) -> Vec<Spot> {
        ax::menus(app.pid)
    }
    fn under(&self, app: &App, at: Point) -> Option<Spot> {
        ax::under(app.pid, at)
    }
    fn facts(&self, node: &Node) -> Option<Facts> {
        ax::facts(node)
    }
    fn fields(&self, app: &App) -> Vec<Node> {
        ax::fields(app.pid)
    }
    fn around(&self, node: &Node) -> Vec<Spot> {
        ax::around(node)
    }
    fn rect(&self, node: &Node) -> Option<Rect> {
        ax::el(node)?.rect()
    }
    fn focused(&self, app: &App) -> Option<Node> {
        ax::focused(app.pid)
    }
    fn focus(&self, node: &Node) {
        if let Some(element) = ax::el(node) {
            element.turn("AXFocused", true);
        }
    }
    fn press(&self, node: &Node) -> bool {
        ax::press(node)
    }
    fn wake(&self, app: &App) {
        if known(Grant::Accessibility) && self.browser(&app.id) && !SAFARI.contains(&app.id.as_str()) {
            ax::wake(app.pid);
        }
    }
    fn rest(&self) {
        ax::rest();
    }

    fn shown(&self, app: &App) -> Option<Win> {
        eye::shown(app.pid)
    }
    fn shoot(&self, window: &Win, limit: usize) -> Option<Picture> {
        eye::shoot(window, limit)
    }
    fn words(&self, picture: &Picture, place: Rect) -> Vec<Spot> {
        objc2::rc::autoreleasepool(|_| eye::words(picture, place).unwrap_or_default())
    }
    fn lines(&self, picture: &Picture) -> Option<Vec<String>> {
        let whole = Rect::new(0.0, 0.0, 1.0, 1.0);
        objc2::rc::autoreleasepool(|_| Some(eye::words(picture, whole)?.into_iter().map(|s| s.label).collect()))
    }

    fn ghosts(&self, windows: &[u64]) {
        *self.ghosts.lock().unwrap() = windows.to_vec();
    }
    fn covers(&self, app: &App, at: Point) -> bool {
        eye::owner(at, &self.ghosts.lock().unwrap()) == Some(app.pid)
    }
    fn click(&self, _app: &App, at: Point, right: bool, twice: bool) -> bool {
        hand::click(at, right, twice)
    }
    fn write(&self, app: &App, text: &str) -> bool {
        hand::write(app.pid, text)
    }
    fn writes(&self, letter: char) -> bool {
        hand::letters().contains_key(&letter)
    }
    fn keys(&self, app: &App, chord: &Chord) -> bool {
        hand::keys(app.pid, chord)
    }
    fn scroll(&self, _app: &App, at: Point, up: bool, distance: f64) -> bool {
        hand::scroll(at, up, distance)
    }
    fn input(&self) -> Input {
        hand::input()
    }
    fn place(&self, app: &App, place: Place) -> Result<(), Stuck> {
        ax::place(app.pid, place, &free)
    }
    fn copied(&self) -> Copied {
        let board = NSPasteboard::generalPasteboard();
        let secret = ["org.nspasteboard.ConcealedType", "com.agilebits.onepassword"].map(NSString::from_str);
        if board.types().is_some_and(|all| all.iter().any(|t| secret.iter().any(|s| t.isEqualToString(s)))) {
            return Copied::Secret;
        }
        board.stringForType(unsafe { NSPasteboardTypeString }).map_or(Copied::Nothing, |t| Copied::Text(t.to_string()))
    }
    fn copy(&self, text: &str) -> bool {
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString })
    }

    fn browser(&self, id: &str) -> bool {
        tab(id).is_some() || (!id.is_empty() && !crate::discretion::own(id) && self.others().contains(id))
    }
    fn standard(&self) -> Option<Installed> {
        NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&*link("https://example.com")?).and_then(|u| install(path(&u)?))
    }
    /// Accessibility knows the address without any other permission, and answers sooner. The browser itself is asked when it does not.
    fn page(&self, app: &App) -> Option<Page> {
        let described = known(Grant::Accessibility).then(|| ax::page(app.pid)).flatten().map(|(url, title)| Page { url, title });
        if described.as_ref().is_some_and(|p| !p.url.is_empty()) {
            return described;
        }
        let Some((tab, name)) = tab(&app.id) else { return described };
        let said = self.tell(app, &format!("return (URL of {tab}) & linefeed & ({name} of {tab})")).unwrap_or_default();
        let (url, title) = said.split_once('\n').unwrap_or((&said, ""));
        if url.is_empty() { described } else { Some(Page { url: url.into(), title: title.replace('\n', " ") }) }
    }
    fn read(&self, app: &App, limit: usize) -> String {
        let order = tab(&app.id).map(|(tab, _)| {
            let words = format!("(document.body ? document.body.innerText : '').slice(0,{limit})");
            if SAFARI.contains(&app.id.as_str()) {
                format!("do JavaScript \"{words}\" in {tab}")
            } else {
                format!("execute {tab} javascript \"{words}\"")
            }
        });
        let said = order.and_then(|o| self.tell(app, &o)).unwrap_or_default();
        if !said.trim().is_empty() || !known(Grant::Accessibility) {
            return said;
        }
        self.wake(app);
        ax::words(app.pid, limit)
    }
    fn visit(&self, url: &str, app: Option<&Installed>) -> bool {
        let Some(url) = link(url) else { return false };
        let space = NSWorkspace::sharedWorkspace();
        let Some(app) = app else { return space.openURL(&url) };
        let (tell, heard) = mpsc::channel();
        let done = RcBlock::new(move |app: *mut NSRunningApplication, _: *mut NSError| _ = tell.send(!app.is_null()));
        space.openURLs_withApplicationAtURL_configuration_completionHandler(
            &NSArray::from_retained_slice(&[url]),
            &file(&app.path),
            &NSWorkspaceOpenConfiguration::configuration(),
            Some(&done),
        );
        heard.recv_timeout(Duration::from_secs(12)).unwrap_or(false)
    }

    fn open(&self, path: &Path) -> bool {
        NSWorkspace::sharedWorkspace().openURL(&file(path))
    }
    fn reveal(&self, path: &Path) -> bool {
        NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[file(path)]));
        true
    }
    fn panes(&self) -> &'static [(&'static str, &'static str)] {
        &PANES
    }
    fn settings(&self, pane: &str) -> bool {
        link(&format!("x-apple.systempreferences:{pane}")).is_some_and(|u| NSWorkspace::sharedWorkspace().openURL(&u))
    }
    fn search(&self, words: &[String], kind: &str, days: Option<u32>) -> Vec<Found> {
        index::search(words, kind, days)
    }
    fn disk(&self) -> Option<(String, u64, u64)> {
        // Looking must never download what only lives in iCloud.
        unsafe { setiopolicy_np(3, 0, 1) };
        let url = file(Path::new("/"));
        let ask = ["NSURLVolumeAvailableCapacityForImportantUsageKey", "NSURLVolumeTotalCapacityKey", "NSURLVolumeLocalizedNameKey"]
            .map(NSString::from_str);
        let facts: Retained<NSDictionary<NSString, AnyObject>> = url.resourceValuesForKeys_error(&NSArray::from_retained_slice(&ask)).ok()?;
        let number = |i: usize| facts.objectForKey(&ask[i]).and_then(|v| v.downcast::<NSNumber>().ok()).map(|n| n.as_u64());
        let name = facts.objectForKey(&ask[2]).and_then(|v| v.downcast::<NSString>().ok()).map(|n| n.to_string()).unwrap_or_default();
        Some((name, number(1)?, number(0)?))
    }
    /// Files of the system are linked several times. Its volumes know what they really take.
    fn taken(&self) -> u64 {
        ["/", "/System/Volumes/Preboot", "/System/Volumes/VM", "/System/Volumes/Update"].iter().map(|p| volume(p)).sum()
    }
    fn status(&self) -> Value {
        let info = NSProcessInfo::processInfo();
        let dark = NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("AppleInterfaceStyle")).is_some_and(|s| s.to_string() == "Dark");
        let names: Vec<String> = self.apps().into_iter().map(|a| a.name).collect();
        let mut facts = json!({"macOS": info.operatingSystemVersionString().to_string(), "apps": names, "dark": dark,
            "battery": tool("/usr/bin/pmset", &["-g", "batt"], 5).unwrap_or_default(), "memoryGB": info.physicalMemory() >> 30});
        let sound =
            script("set s to get volume settings\nreturn (output volume of s as text) & \" \" & (output muted of s as text)").unwrap_or_default();
        if let Some((level, muted)) = sound.split_once(' ') {
            facts["volume"] = json!(level);
            facts["muted"] = json!(muted);
        }
        if let Some(light) = brightness() {
            facts["brightness"] = json!((light * 100.0).round() as i64);
        }
        if let Some(front) = self.front() {
            facts["front"] = json!(front.name);
        }
        facts
    }
    fn volume(&self, level: Option<u8>, change: i32) -> bool {
        let order = match level {
            Some(level) => format!("set volume output volume {level} {} output muted", if level == 0 { "with" } else { "without" }),
            None => format!("set volume output volume ((output volume of (get volume settings)) + ({change})) without output muted"),
        };
        script(&order).is_some()
    }
    fn set_brightness(&self, level: u8) -> bool {
        backlight(f32::from(level) / 100.0)
    }
    fn dark_mode(&self, on: bool) -> bool {
        script(&format!("tell application \"System Events\" to tell appearance preferences to set dark mode to {on}")).is_some()
    }
    fn lock(&self) -> bool {
        hand::lock()
    }
}

/// The part of the screen of that window that is free of the bar and the Dock.
fn free(window: Rect) -> Rect {
    let screens = on_main(|| {
        let mark = MainThreadMarker::new()?;
        let screens = NSScreen::screens(mark);
        let top = screens.firstObject().map(|s| s.frame().size.height)?;
        let turned = |r: objc2_foundation::NSRect| Rect::new(r.origin.x, top - r.origin.y - r.size.height, r.size.width, r.size.height);
        Some(screens.iter().map(|s| (turned(s.frame()), turned(s.visibleFrame()))).collect::<Vec<_>>())
    });
    let whole = CGDisplayBounds(CGMainDisplayID());
    let first = Rect::new(whole.origin.x, whole.origin.y, whole.size.width, whole.size.height);
    let shared = |r: &Rect| r.shared(&window).map_or(0.0, |s| s.area());
    screens.flatten().unwrap_or_default().into_iter().max_by(|a, b| shared(&a.0).total_cmp(&shared(&b.0))).map_or(first, |s| s.1)
}
/// What one volume takes, without the rest of the disk it shares.
fn volume(path: &str) -> u64 {
    let Ok(path) = CString::new(path) else { return 0 };
    let mut reply = [0u8; 64];
    // SAFETY: the list says what is asked, and the answer fits in the room that is given.
    let done = unsafe {
        let mut ask: libc::attrlist = std::mem::zeroed();
        ask.bitmapcount = libc::ATTR_BIT_MAP_COUNT;
        ask.volattr = libc::ATTR_VOL_INFO | 0x0080_0000;
        libc::getattrlist(path.as_ptr(), (&raw mut ask).cast(), reply.as_mut_ptr().cast(), reply.len(), 0)
    };
    // A length of four bytes comes first.
    if done == 0 { i64::from_ne_bytes(reply[4..12].try_into().expect("eight bytes")).max(0) as u64 } else { 0 }
}
/// The brightness of the built-in screen. macOS has no public way, so it is looked up and may be missing.
fn brightness() -> Option<f32> {
    let (mut ids, mut count) = ([0u32; 16], 0u32);
    // SAFETY: the function has had this shape since it exists, and is only called when it is there.
    unsafe {
        CGGetOnlineDisplayList(16, ids.as_mut_ptr(), &mut count);
        let screen = *ids[..count.min(16) as usize].iter().find(|id| CGDisplayIsBuiltin(**id))?;
        let library = libc::dlopen(c"/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices".as_ptr(), libc::RTLD_LAZY);
        let call = if library.is_null() { library } else { libc::dlsym(library, c"DisplayServicesGetBrightness".as_ptr()) };
        if call.is_null() {
            return None;
        }
        let call: extern "C" fn(u32, *mut f32) -> i32 = std::mem::transmute::<*mut c_void, _>(call);
        let mut value = 0f32;
        (call(screen, &mut value) == 0).then_some(value)
    }
}

/// The same private library that reads the brightness changes it, as in the Mac app.
fn backlight(value: f32) -> bool {
    let (mut ids, mut count) = ([0u32; 16], 0u32);
    // SAFETY: the function has had this shape since it exists, and is only called when it is there.
    unsafe {
        CGGetOnlineDisplayList(16, ids.as_mut_ptr(), &mut count);
        let Some(&screen) = ids[..count.min(16) as usize].iter().find(|id| CGDisplayIsBuiltin(**id)) else { return false };
        let library = libc::dlopen(c"/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices".as_ptr(), libc::RTLD_LAZY);
        let call = if library.is_null() { library } else { libc::dlsym(library, c"DisplayServicesSetBrightness".as_ptr()) };
        if call.is_null() {
            return false;
        }
        let call: extern "C" fn(u32, f32) -> i32 = std::mem::transmute::<*mut c_void, _>(call);
        call(screen, value) == 0
    }
}

/// Spotlight.
mod index {
    use super::*;
    use objc2_core_foundation::{CFArray, CFDate, CFNumber, CFRetained, CFString, CFType};
    use std::ptr::{NonNull, null, null_mut};

    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        fn MDQueryCreate(allocator: *const c_void, query: &CFString, lists: *const c_void, sorts: *const c_void) -> *mut c_void;
        fn MDQuerySetMaxCount(query: *mut c_void, size: isize);
        fn MDQueryExecute(query: *mut c_void, options: usize) -> u8;
        fn MDQueryGetResultCount(query: *mut c_void) -> isize;
        fn MDQueryGetResultAtIndex(query: *mut c_void, i: isize) -> *const c_void;
        fn MDItemCopyAttribute(item: *const c_void, name: &CFString) -> *mut CFType;
        fn CFRelease(value: *const c_void);
    }
    const TYPES: [(&str, &str); 9] = [
        ("audio", "public.audio"),
        ("video", "public.movie"),
        ("image", "public.image"),
        ("pdf", "com.adobe.pdf"),
        ("document", "public.composite-content"),
        ("text", "public.text"),
        ("presentation", "public.presentation"),
        ("spreadsheet", "public.spreadsheet"),
        ("folder", "public.folder"),
    ];
    /// The words come without quotes or stars, so they are only ever the inside of a quoted string.
    pub fn query(words: &[String], kind: &str, days: Option<u32>) -> String {
        let mut rules: Vec<String> = words
            .iter()
            .map(|word| {
                let names = ["kMDItemFSName", "kMDItemDisplayName", "kMDItemTitle", "kMDItemAuthors", "kMDItemAlbum"]
                    .map(|name| format!("{name} == \"*{word}*\"cd"));
                format!("({} || kMDItemTextContent == \"{word}*\"cd)", names.join(" || "))
            })
            .collect();
        rules.extend(TYPES.iter().find(|t| t.0 == kind).map(|t| format!("kMDItemContentTypeTree == \"{}\"", t.1)));
        rules.extend(days.map(|days| format!("kMDItemFSContentChangeDate >= $time.today(-{})", days.min(36_500))));
        rules.join(" && ")
    }
    pub fn search(words: &[String], kind: &str, days: Option<u32>) -> Vec<Found> {
        let rule = query(words, kind, days);
        let mut found = Vec::new();
        if rule.is_empty() {
            return found;
        }
        // SAFETY: the question is made and let go here, and what it gives is copied before.
        unsafe {
            let search = MDQueryCreate(null(), &CFString::from_str(&rule), null_mut(), null_mut());
            if search.is_null() {
                return found;
            }
            MDQuerySetMaxCount(search, 20_000);
            if MDQueryExecute(search, 1) != 0 {
                for i in 0..MDQueryGetResultCount(search) {
                    let item = MDQueryGetResultAtIndex(search, i);
                    if item.is_null() {
                        continue;
                    }
                    let fact = |name: &str| NonNull::new(MDItemCopyAttribute(item, &CFString::from_str(name))).map(|p| CFRetained::from_raw(p));
                    let text = |name: &str| fact(name).and_then(|v| v.downcast::<CFString>().ok()).map(|t| t.to_string()).filter(|t| !t.is_empty());
                    let number = |name: &str| fact(name).and_then(|v| v.downcast::<CFNumber>().ok()).and_then(|n| n.as_f64());
                    let Some(path) = text("kMDItemPath") else { continue };
                    let people = fact("kMDItemAuthors").and_then(|v| v.downcast::<CFArray>().ok()).map(|list| {
                        let list: CFRetained<CFArray<CFType>> = CFRetained::cast_unchecked(list);
                        list.iter().filter_map(|p| p.downcast::<CFString>().ok()).map(|p| p.to_string()).collect::<Vec<_>>().join(", ")
                    });
                    found.push(Found {
                        path: path.into(),
                        // The dates of the system count from 2001.
                        changed: fact("kMDItemFSContentChangeDate")
                            .and_then(|v| v.downcast::<CFDate>().ok())
                            .map_or(0, |d| d.absolute_time() as i64 + 978_307_200),
                        bytes: None,
                        title: text("kMDItemTitle"),
                        by: people.filter(|p| !p.is_empty()),
                        album: text("kMDItemAlbum"),
                        seconds: number("kMDItemDurationSeconds"),
                    });
                }
            }
            CFRelease(search);
        }
        found
    }
}
