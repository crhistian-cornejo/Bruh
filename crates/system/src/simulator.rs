//! The simulator that Xcode brings (`Sources/Simulator/SimulatorLink.swift` and `SimulatorBridge.h`): its service, for the devices,
//! and its view, that shows the screen of one and takes the touches and the keys. Nothing of it comes with Bruh: it is loaded from the
//! user's Xcode the first time the panel opens, and each function is looked for by its name, so an Xcode that changed them is said
//! instead of breaking. Only on a Mac.
use block2::{Block, RcBlock};
use objc2::{Encoding, RefEncode, class, msg_send, rc::Retained, runtime::{AnyClass, AnyObject, Bool, Sel}, sel};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSPoint, NSRect, NSSize, NSString, NSUInteger};
use serde_json::Value;
use std::{ffi::{CStr, c_void}, io::Read, path::{Path, PathBuf}, process::{Command, Stdio}, ptr::NonNull, sync::{Arc, atomic::{AtomicI32, Ordering}}};

mod pilot;
pub use pilot::Pilot;

#[repr(C)]
struct CGColor { _it: [u8; 0] }
// SAFETY: CoreGraphics `CGColorRef` opaque pointer encoding for `objc2` message verification.
unsafe impl RefEncode for CGColor { const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("CGColor", &[])); }

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Trouble { NoXcode, Setup, Changed, Service(String) }

const SERVICE: &str = "/Library/Developer/PrivateFrameworks/CoreSimulator.framework";
/// The service is the same for every Xcode. It is called as it is: through `xcrun`, an Xcode with something left to install would ask
/// for the password of the Mac.
pub const CONTROL: &str = "/Library/Developer/PrivateFrameworks/CoreSimulator.framework/Versions/A/Resources/bin/simctl";

/// The Xcode chosen with `xcode-select`, or the one that is installed when none is.
pub fn developer() -> Option<PathBuf> {
    let picked = std::fs::read_link("/var/db/xcode_select_link").ok();
    // SAFETY: a class of AppKit that answers from any thread.
    let app = unsafe {
        let shared: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
        let url: Option<Retained<AnyObject>> = msg_send![&*shared, URLForApplicationWithBundleIdentifier: &*NSString::from_str("com.apple.dt.Xcode")];
        url.and_then(|u| { let path: Option<Retained<NSString>> = msg_send![&*u, path]; path }).map(|p| PathBuf::from(p.to_string()).join("Contents/Developer"))
    };
    [picked, app].into_iter().flatten().find(|d| kit(d).is_some())
}
fn kit(developer: &Path) -> Option<PathBuf> {
    [developer.parent().map(|p| p.join("SharedFrameworks")), Some(developer.join("Library/PrivateFrameworks"))].into_iter().flatten()
        .map(|p| p.join("SimulatorKit.framework/SimulatorKit")).find(|p| p.exists())
}

/// Puts away the window of a program, which goes on running. What the system answers to it is not to be trusted: it is asked again, and
/// it is true once it is hidden.
pub fn put_away(pid: u32) -> bool {
    let Some(app) = objc2_app_kit::NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32) else { return false };
    away(&app)
}
/// The same with the app of Xcode, when it was opened after `since`: from before, it is the user's.
pub fn put_apple_away(since: f64) -> bool {
    objc2_app_kit::NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str("com.apple.iphonesimulator")).iter()
        .filter(|a| a.launchDate().is_some_and(|d| d.timeIntervalSince1970() > since)).any(|a| away(&a))
}
fn away(app: &objc2_app_kit::NSRunningApplication) -> bool { app.isHidden() || { app.hide(); false } }

/// Where the user keeps tools like node, which the build steps of a project may call. Told once, by whoever knows.
static TOOLS: std::sync::OnceLock<std::ffi::OsString> = std::sync::OnceLock::new();
pub fn tools_path(path: std::ffi::OsString) { let _ = TOOLS.set(path); }
// What a tool of Xcode needs, and nothing of what Bruh was started with.
fn command(tool: &str, words: &[String], developer: Option<&Path>) -> Command {
    let mut c = Command::new(tool);
    c.args(words).env_clear().stdin(Stdio::null());
    for key in ["HOME", "USER", "TMPDIR"] { if let Some(v) = std::env::var_os(key) { c.env(key, v); } }
    c.env("PATH", TOOLS.get().map_or("/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin".as_ref(), |p| p.as_os_str())).env("LANG", "es_ES.UTF-8").env("NSUnbufferedIO", "YES");
    if let Some(d) = developer { c.env("DEVELOPER_DIR", d); }
    c
}
/// Runs a tool and says how it ended and what it wrote. While it lasts, `pid` holds it, to stop it. Never on the main thread.
pub fn run(tool: &str, words: &[String], developer: Option<&Path>, pid: Option<Arc<AtomicI32>>) -> (bool, String) {
    let mut child = match command(tool, words, developer).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() { Ok(c) => c, Err(why) => return (false, why.to_string()) };
    if let Some(pid) = &pid { pid.store(child.id() as i32, Ordering::SeqCst); }
    let wrong = child.stderr.take().map(|mut e| std::thread::spawn(move || { let mut all = Vec::new(); let _ = e.read_to_end(&mut all); all }));
    let mut said = Vec::new();
    if let Some(mut out) = child.stdout.take() { let _ = out.read_to_end(&mut said); }
    said.extend(wrong.and_then(|t| t.join().ok()).unwrap_or_default());
    let fine = child.wait().is_ok_and(|s| s.success());
    if let Some(pid) = &pid { pid.store(0, Ordering::SeqCst); }
    (fine, String::from_utf8_lossy(&said).into_owned())
}
/// Stops what `run` is running.
pub fn stop(pid: &AtomicI32) {
    let one = pid.swap(0, Ordering::SeqCst);
    // SAFETY: a signal to a process that this one started and has not waited for.
    if one > 0 { unsafe { libc::kill(one, libc::SIGTERM) }; }
}
/// Turns a device off without waiting: Bruh is closing.
pub fn shut_down(id: &str, developer: Option<&Path>) { let _ = command(CONTROL, &["shutdown".into(), id.into()], developer).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); }
/// Leaves words in the clipboard of a device.
pub fn clip(id: &str, words: &str, developer: &Path) -> Result<(), String> {
    use std::io::Write;
    let mut child = command(CONTROL, &["pbcopy".into(), id.into()], Some(developer)).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    if let Some(mut i) = child.stdin.take() { i.write_all(words.as_bytes()).map_err(|e| e.to_string())?; }
    if child.wait().is_ok_and(|s| s.success()) { Ok(()) } else { Err("El simulador no aceptó el texto.".into()) }
}
/// Makes a phone when there is none, and gives its number. Never on the main thread.
pub fn make(developer: Option<&Path>, taken: &[String]) -> Result<String, String> {
    let (_, said) = run(CONTROL, &["list".into(), "-j".into()], developer, None);
    let said: Value = said.find('{').and_then(|i| serde_json::Deserializer::from_str(&said[i..]).into_iter().next()).and_then(Result::ok).unwrap_or(Value::Null);
    let (name, kind, system) = bruh_core::simulator::newest(&said).ok_or("Xcode no tiene ningún iOS descargado: en Xcode, abre Ajustes › Componentes.")?;
    let name = (1..).map(|n| if n == 1 { name.clone() } else { format!("{name} ({n})") }).find(|n| !taken.contains(n)).unwrap_or_default();
    match run(CONTROL, &["create".into(), name, kind, system], developer, None) { (true, id) => Ok(id.trim().lines().last().unwrap_or("").trim().to_owned()), (false, why) => Err(why) }
}
/// Eight digits of where a project is, to keep what each one makes apart.
pub fn mark(file: &Path) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(file.as_os_str().as_encoded_bytes())[..4].iter().map(|b| format!("{b:02x}")).collect()
}
/// What the `Info.plist` of an app says.
pub fn info(app: &Path) -> Value {
    let out = Command::new("/usr/bin/plutil").args(["-convert", "json", "-o", "-"]).arg(app.join("Info.plist")).output();
    out.ok().and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or(Value::Null)
}

/// What the service says of a device: its identifier, name, system and the number of its state.
pub struct Found { pub id: String, pub name: String, pub system: String, pub state: i64 }

struct Calls { screen: *const c_void, keys: *const c_void, join: *const c_void, leave: *const c_void, frame: *const c_void, turn: *const c_void, turned: *const c_void, scale: *const c_void, fits: *const c_void, size: *const c_void, button: *const c_void, /** Newer than the rest and not needed to see the phone. */ finger: Option<*const c_void>, key: Option<*const c_void> }
impl Calls {
    fn find(library: *mut c_void) -> Option<Calls> {
        // SAFETY: a library that is open and names that end in zero.
        let one = |name: &CStr| Some(unsafe { libc::dlsym(library, name.as_ptr()) } as *const c_void).filter(|p| !p.is_null());
        Some(Calls {
            screen: one(c"$s12SimulatorKit15SimDeviceScreenC6device8screenIDACSgSo0cD0C_s6UInt32VtcfC")?,
            keys: one(c"$s12SimulatorKit24SimDeviceLegacyHIDClientC6deviceACSo0cD0C_tKcfC")?,
            join: one(c"$s12SimulatorKit14SimDisplayViewC7connect6screen6inputsyAA0C12DeviceScreenC_AC0j5InputI0VtKFTj")?,
            leave: one(c"$s12SimulatorKit14SimDisplayViewC10disconnect10completionyyycSg_tFTj")?,
            frame: one(c"$s12SimulatorKit14SimDisplayViewC16showDeviceChromeSbvsTj")?,
            turn: one(c"$s12SimulatorKit14SimDisplayViewC14deviceRotation10Foundation11MeasurementVySo11NSUnitAngleCGvsTj")?,
            turned: one(c"$s12SimulatorKit14SimDisplayViewC14deviceRotation10Foundation11MeasurementVySo11NSUnitAngleCGvgTj")?,
            scale: one(c"$s12SimulatorKit14SimDisplayViewC11renderScale12CoreGraphics7CGFloatVvsTj")?,
            fits: one(c"$s12SimulatorKit14SimDisplayViewC5scale3for12CoreGraphics7CGFloatVSo6CGSizeV_tFTj")?,
            size: one(c"$s12SimulatorKit14SimDisplayViewC4size3forSo6CGSizeV12CoreGraphics7CGFloatV_tFTj")?,
            button: one(c"IndigoHIDMessageForButton")?,
            finger: one(c"IndigoHIDMessageForMouseNSEvent"),
            key: one(c"IndigoHIDMessageForKeyboardArbitrary"),
        })
    }
}

/// The view of Xcode is a Swift class without a public interface. Its functions are called as Swift does: the object goes in the register
/// of self (x20) and what they throw comes back in the one for errors (x21).
#[cfg(target_arch = "aarch64")]
mod swift {
    use std::{arch::asm, ffi::c_void};
    /// Up to two words in, one out, and whether it threw.
    pub unsafe fn call(f: *const c_void, a: usize, b: usize, me: *const c_void) -> (usize, bool) {
        let (out, error): (usize, usize);
        unsafe { asm!("blr {f}", f = in(reg) f, inlateout("x0") a => out, in("x1") b, inlateout("x20") me => _, inlateout("x21") 0usize => error, clobber_abi("C")) };
        (out, error != 0)
    }
    /// Numbers with decimals in and out: a size is two of them.
    pub unsafe fn numbers(f: *const c_void, a: f64, b: f64, me: *const c_void) -> (f64, f64) {
        let (x, y): (f64, f64);
        unsafe { asm!("blr {f}", f = in(reg) f, inlateout("d0") a => x, inlateout("d1") b => y, inlateout("x20") me => _, inlateout("x21") 0usize => _, clobber_abi("C")) };
        (x, y)
    }
    /// A value too big for registers is written where x8 says.
    pub unsafe fn filled(f: *const c_void, into: *mut c_void, me: *const c_void) {
        unsafe { asm!("blr {f}", f = in(reg) f, in("x8") into, inlateout("x20") me => _, inlateout("x21") 0usize => _, clobber_abi("C")) };
    }
}
#[cfg(not(target_arch = "aarch64"))]
mod swift {
    use std::ffi::c_void;
    pub unsafe fn call(_: *const c_void, _: usize, _: usize, _: *const c_void) -> (usize, bool) { (0, true) }
    pub unsafe fn numbers(_: *const c_void, _: f64, _: f64, _: *const c_void) -> (f64, f64) { (0.0, 0.0) }
    pub unsafe fn filled(_: *const c_void, _: *mut c_void, _: *const c_void) {}
}

pub struct Link { pub developer: PathBuf, calls: Arc<Calls>, set: Retained<AnyObject>, display: &'static AnyClass, screen: &'static AnyClass, keys: &'static AnyClass }
// SAFETY: made on a background thread and then used only on the main one; the service answers from any.
unsafe impl Send for Link {}

fn answers(object: &AnyObject, what: Sel) -> bool {
    // SAFETY: every object of Objective-C answers this.
    let yes: Bool = unsafe { msg_send![object, respondsToSelector: what] };
    yes.as_bool()
}
/// A property by its name, only if it has it.
fn read(object: &AnyObject, key: &str) -> Option<Retained<AnyObject>> {
    let name = std::ffi::CString::new(key).ok()?;
    if !answers(object, Sel::register(&name)) { return None; }
    // SAFETY: it has the property.
    unsafe { msg_send![object, valueForKey: &*NSString::from_str(key)] }
}
fn text(object: Option<Retained<AnyObject>>) -> Option<String> { object?.downcast::<NSString>().ok().map(|s| s.to_string()) }

impl Link {
    /// It may take a few seconds: the service of Xcode starts now. Never on the main thread.
    pub fn new() -> Result<Link, Trouble> {
        let developer = developer().ok_or(Trouble::NoXcode)?;
        let library = kit(&developer).ok_or(Trouble::NoXcode)?;
        if cfg!(not(target_arch = "aarch64")) { return Err(Trouble::Changed); }
        let open = |path: &Path| std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).ok().map(|p| unsafe { libc::dlopen(p.as_ptr(), libc::RTLD_NOW) }).filter(|l| !l.is_null());
        if open(&Path::new(SERVICE).join("CoreSimulator")).is_none() || !Path::new(CONTROL).exists() { return Err(Trouble::Setup); }
        let calls = open(&library).and_then(Calls::find).ok_or(Trouble::Changed)?;
        let (Some(display), Some(screen), Some(keys), Some(context)) = (AnyClass::get(c"SimulatorKit.SimDisplayView"), AnyClass::get(c"SimulatorKit.SimDeviceScreen"), AnyClass::get(c"SimulatorKit.SimDeviceLegacyHIDClient"), AnyClass::get(c"SimServiceContext")) else { return Err(Trouble::Changed) };
        if context.class_method(sel!(sharedServiceContextForDeveloperDir:error:)).is_none() || keys.instance_method(sel!(sendWithMessage:freeWhenDone:completionQueue:completion:)).is_none() { return Err(Trouble::Changed); }
        let mut error: *mut NSError = std::ptr::null_mut();
        let why = |e: *mut NSError| Trouble::Service(unsafe { e.as_ref() }.map(|e| e.localizedDescription().to_string()).unwrap_or_default());
        // SAFETY: both methods were looked for, and the error is left where the pointer says.
        let shared: Option<Retained<AnyObject>> = unsafe { msg_send![context, sharedServiceContextForDeveloperDir: &*NSString::from_str(&developer.to_string_lossy()), error: &mut error] };
        let shared = shared.filter(|s| answers(s, sel!(defaultDeviceSetWithError:))).ok_or_else(|| why(error))?;
        let set: Option<Retained<AnyObject>> = unsafe { msg_send![&*shared, defaultDeviceSetWithError: &mut error] };
        let set = set.ok_or_else(|| why(error))?;
        if !answers(&set, sel!(registerNotificationHandlerOnQueue:handler:)) { return Err(Trouble::Changed); }
        Ok(Link { developer, calls: Arc::new(calls), set, display, screen, keys })
    }

    fn all(&self) -> Vec<Retained<AnyObject>> {
        read(&self.set, "availableDevices").and_then(|a| a.downcast::<NSArray>().ok()).map(|a| a.iter().collect()).unwrap_or_default()
    }
    fn id(device: &AnyObject) -> Option<String> {
        let uuid = read(device, "UDID")?;
        // SAFETY: an `NSUUID`.
        let said: Option<Retained<NSString>> = unsafe { msg_send![&*uuid, UUIDString] };
        said.map(|s| s.to_string())
    }
    /// The devices of iOS that can be used.
    pub fn devices(&self) -> Vec<Found> {
        self.all().iter().filter_map(|d| {
            if !text(read(d, "runtimeIdentifier")).is_some_and(|r| r.contains("SimRuntime.iOS")) { return None; }
            let version = read(d, "runtime").and_then(|r| text(read(&r, "versionString")));
            // SAFETY: the state is a number, and a property by its name gives it wrapped.
            let state = read(d, "state").map(|n| unsafe { let v: NSUInteger = msg_send![&*n, unsignedIntegerValue]; v as i64 }).unwrap_or(1);
            Some(Found { id: Self::id(d)?, name: text(read(d, "name"))?, system: version.map(|v| format!("iOS {v}")).unwrap_or_else(|| "iOS".into()), state })
        }).collect()
    }
    fn device(&self, id: &str) -> Option<Retained<AnyObject>> { self.all().into_iter().find(|d| Self::id(d).as_deref() == Some(id)) }

    /// Says when a device is added, turned on or off, whoever does it. The call comes on the main thread.
    pub fn watch(&self, changed: impl Fn() + 'static) {
        let heard = RcBlock::new(move |_: *mut NSDictionary| changed());
        let main = dispatch2::DispatchQueue::main() as *const dispatch2::DispatchQueue as *const AnyObject;
        // SAFETY: the method was looked for; the block is copied by who keeps it.
        let _: u64 = unsafe { msg_send![&*self.set, registerNotificationHandlerOnQueue: main, handler: &*heard] };
    }

    /// The view with the live screen of a device that is on, inside its frame. Nothing while its screen is not ready. Main thread.
    pub fn screen(&self, id: &str) -> Option<Screen> {
        let device = self.device(id)?;
        // SAFETY: the functions of Xcode with what its Swift passes them; each keeps the device, so it goes with a count of its own.
        let (made, threw) = unsafe { swift::call(self.calls.screen, Retained::into_raw(device) as usize, 1, self.screen as *const AnyClass as *const c_void) };
        let screen = (!threw).then(|| unsafe { Retained::from_raw(made as *mut AnyObject) }).flatten()?;
        let view = self.blank()?;
        let inputs: usize = 1 | 2 | 4;
        // SAFETY: a view and a screen that were just made; the inputs go by their address.
        let (_, threw) = unsafe { swift::call(self.calls.join, Retained::as_ptr(&screen) as usize, &inputs as *const usize as usize, Retained::as_ptr(&view.view) as *const c_void) };
        (!threw).then_some(view)
    }
    /// A view of Xcode with nothing in it, with the frame of the device. Main thread.
    pub fn blank(&self) -> Option<Screen> {
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(320.0, 640.0));
        // SAFETY: `NSView` and its `SimDisplayView` subclass, created on the main thread.
        let (host, view) = unsafe {
            let made_host: objc2::rc::Allocated<AnyObject> = msg_send![class!(NSView), alloc];
            let host: Option<Retained<AnyObject>> = msg_send![made_host, initWithFrame: rect];
            let made: objc2::rc::Allocated<AnyObject> = msg_send![self.display, alloc];
            let view: Option<Retained<AnyObject>> = msg_send![made, initWithFrame: rect];
            (host?, view?)
        };
        // SAFETY: the setter of a yes or no on the view just made, and plain AppKit subview setup.
        unsafe {
            swift::call(self.calls.frame, 1, 0, Retained::as_ptr(&view) as *const c_void);
            let _: () = msg_send![&*host, setWantsLayer: true];
            let _: () = msg_send![&*view, setAutoresizingMask: (2usize | 16usize)];
            let _: () = msg_send![&*view, setHidden: false];
            let _: () = msg_send![&*host, addSubview: &*view];
        }
        Some(Screen {
            host,
            view,
            calls: self.calls.clone(),
            parent: None,
            degrees: 0,
            put: std::cell::Cell::new(None),
            fit_cache: std::cell::Cell::new(None),
            bg: std::cell::Cell::new(None),
        })
    }

    /// The device feels that it is held another way, with the event that its own sensors would send. False while it is starting.
    pub fn hold(&self, id: &str, way: u32) -> bool {
        let Some(device) = self.device(id).filter(|d| answers(d, sel!(lookup:error:))) else { return false };
        // SAFETY: the method was looked for.
        let port: u32 = unsafe { msg_send![&*device, lookup: &*NSString::from_str("PurpleWorkspacePort"), error: std::ptr::null_mut::<*mut NSError>()] };
        port != 0 && turn(port, way)
    }

    /// Something to press its buttons with. Main thread.
    pub fn hand(&self, id: &str) -> Option<Hand> {
        let device = self.device(id)?;
        // SAFETY: the initialiser that throws; it keeps the device.
        let (made, threw) = unsafe { swift::call(self.calls.keys, Retained::into_raw(device) as usize, 0, self.keys as *const AnyClass as *const c_void) };
        let hand = (!threw).then(|| unsafe { Retained::from_raw(made as *mut AnyObject) }).flatten()?;
        Some(Hand { hand, button: self.calls.button })
    }
}

fn turn(port: u32, way: u32) -> bool {
    unsafe extern "C" { fn mach_msg(msg: *mut u8, option: i32, send: u32, receive: u32, name: u32, wait: u32, notify: u32) -> i32; }
    let mut raw = [0u64; 14];
    // SAFETY: the message of 108 bytes is written inside a buffer of 112, and only sent.
    unsafe {
        let head = raw.as_mut_ptr() as *mut u8;
        let put = |at: usize, v: u32| (head.add(at) as *mut u32).write_unaligned(v);
        // To the port, keeping the right to send, with its size and number.
        put(0, 19); put(4, 108); put(8, port); put(20, 0x7B);
        put(0x18, 50 | 0x20000); put(0x48, 4); put(0x4C, way);
        mach_msg(head, 0x1 | 0x10, 108, 0, 0, 500, 0) == 0
    }
}

pub enum Button { Home, Lock }
pub struct Hand { hand: Retained<AnyObject>, button: *const c_void }
impl Hand {
    /// Down or up, as a finger does. The hand is kept until the message arrives. Main thread.
    pub fn send(&self, button: &Button, down: bool) {
        type Make = unsafe extern "C" fn(i32, i32, i32) -> *mut c_void;
        type Send = unsafe extern "C" fn(*const AnyObject, Sel, *mut c_void, Bool, *const AnyObject, *const Block<dyn Fn(*mut NSError)>);
        // SAFETY: the function and the method of Xcode with their types; the message is freed by who sends it.
        unsafe {
            let make: Make = std::mem::transmute(self.button);
            let note = make(match button { Button::Home => 0, Button::Lock => 1 }, if down { 1 } else { 2 }, 0x33);
            if note.is_null() { return; }
            let send: Send = std::mem::transmute(objc2::ffi::objc_msgSend as *const c_void);
            send(Retained::as_ptr(&self.hand), sel!(sendWithMessage:freeWhenDone:completionQueue:completion:), note, Bool::YES, std::ptr::null(), std::ptr::null());
        }
    }
}

/// The view of Xcode inside a window of Bruh. It is only of the main thread, and it leaves the window when it is dropped.
/// Wrapped in a layer-backed host `NSView` so it can be composited beneath GPUI via `gpui::NativeView` while filling the
/// corners around the rounded iPhone chrome with the panel's sheet color.
pub struct Screen {
    host: Retained<AnyObject>,
    view: Retained<AnyObject>,
    calls: Arc<Calls>,
    parent: Option<Retained<AnyObject>>,
    degrees: i32,
    /** Where it was left, and with what (standalone attach path). */
    put: std::cell::Cell<Option<[f64; 8]>>,
    /** Cached `(wide, tall, degrees, whole_w, whole_h) -> (w, h)` for `fit`. */
    fit_cache: std::cell::Cell<Option<([f64; 5], (f64, f64))>>,
    /** Last sRGBA color painted on `host.layer.backgroundColor`. */
    bg: std::cell::Cell<Option<[u8; 4]>>,
}
impl Screen {
    fn me(&self) -> *const c_void { Retained::as_ptr(&self.view) as *const c_void }
    /// The host `NSView` pointer to hand to `gpui::NativeView::new`. GPUI then owns its frame, visibility and stacking order.
    pub fn raw_view(&self) -> NonNull<c_void> {
        NonNull::new(Retained::as_ptr(&self.host) as *mut c_void).expect("retained NSView is non-null")
    }
    /// Sets the host view's backing color behind the rounded device bezel so transparent corners match the panel sheet.
    pub fn set_background(&self, r: f32, g: f32, b: f32, a: f32) {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let key = [q(r), q(g), q(b), q(a)];
        if self.bg.get() == Some(key) { return; }
        self.bg.set(Some(key));
        // SAFETY: `self.host` is a layer-backed `NSView` on the main thread; `NSColor` returns a valid `CGColorRef`.
        unsafe {
            let color = objc2_app_kit::NSColor::colorWithSRGBRed_green_blue_alpha(r as f64, g as f64, b as f64, a as f64);
            let cg: *const CGColor = msg_send![&*color, CGColor];
            let layer: Option<Retained<AnyObject>> = msg_send![&*self.host, layer];
            if let Some(layer) = layer {
                let _: () = msg_send![&*layer, setBackgroundColor: cg];
            }
        }
    }
    /// Updates Xcode's `renderScale` to fit inside `(wide, tall)` points and returns the fitted `(width, height)` in points.
    pub fn fit(&self, wide: f64, tall: f64) -> Option<(f64, f64)> {
        if wide <= 40.0 || tall <= 40.0 { return None; }
        // SAFETY: Swift ABI methods on `SimDisplayView` and `NSView::setFrame:` on the main thread.
        unsafe {
            let whole = swift::numbers(self.calls.size, 1.0, 0.0, self.me());
            let key = [wide, tall, self.degrees as f64, whole.0, whole.1];
            if let Some((prev, out)) = self.fit_cache.get() && prev == key {
                return Some(out);
            }
            let fits = swift::numbers(self.calls.fits, wide, tall, self.me()).0.min(1.0);
            if !(fits.is_finite() && fits > 0.02) { return None; }
            swift::numbers(self.calls.scale, fits, 0.0, self.me());
            let (w, h) = swift::numbers(self.calls.size, fits, 0.0, self.me());
            let out = (w.round(), h.round());
            if out.0 <= 1.0 || out.1 <= 1.0 { return None; }
            let _: () = msg_send![&*self.view, setFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(out.0, out.1))];
            self.fit_cache.set(Some((key, out)));
            Some(out)
        }
    }
    /// Puts it over what the view of a window draws (used by standalone probe). Hidden until it is placed.
    ///
    /// # Safety
    /// `parent` is the `NSView` of a window that is alive.
    pub unsafe fn attach(&mut self, parent: *mut c_void) {
        let Some(parent) = (unsafe { Retained::retain(parent as *mut AnyObject) }) else { return };
        // SAFETY: two views, on the main thread.
        unsafe {
            let _: () = msg_send![&*self.host, setHidden: true];
            let _: () = msg_send![&*parent, addSubview: &*self.host];
        }
        self.parent = Some(parent);
    }
    /// In the middle of the room, as large as it fits and never larger than the device is. The room is told from the top left, in points.
    pub fn place(&self, x: f64, y: f64, wide: f64, tall: f64) {
        let Some(parent) = &self.parent else { return };
        if wide <= 40.0 || tall <= 40.0 { return self.hide(); }
        // SAFETY: the functions of Xcode on its view, and plain methods of `NSView`.
        unsafe {
            // The window draws many times a second and the phone hardly ever moves: put again in its place, Xcode lays it all out again.
            let (whole, bounds): ((f64, f64), NSRect) = (swift::numbers(self.calls.size, 1.0, 0.0, self.me()), msg_send![&**parent, bounds]);
            let now = [x, y, wide, tall, self.degrees as f64, whole.0, whole.1, bounds.size.height];
            let hidden: Bool = msg_send![&*self.host, isHidden];
            if !hidden.as_bool() && self.put.get() == Some(now) { return; }
            self.put.set(Some(now));
            let Some((w, h)) = self.fit(wide, tall) else { return self.hide() };
            let (left, mut top) = ((x + (wide - w) / 2.0).round(), (y + (tall - h) / 2.0).round());
            let flipped: Bool = msg_send![&**parent, isFlipped];
            if !flipped.as_bool() { top = bounds.size.height - top - h; }
            let _: () = msg_send![&*self.host, setFrame: NSRect::new(NSPoint::new(left, top), NSSize::new(w, h))];
            let _: () = msg_send![&*self.host, setHidden: false];
        }
    }
    /// Whether the keyboard is his: he was the last one touched in this window.
    pub fn focused(&self) -> bool {
        // SAFETY: plain methods of `NSView` and `NSWindow`.
        unsafe {
            let window: Option<Retained<AnyObject>> = msg_send![&*self.view, window];
            let Some(window) = window else { return false };
            let first: Option<Retained<AnyObject>> = msg_send![&*window, firstResponder];
            first.is_some_and(|f| { if !answers(&f, sel!(isDescendantOf:)) { return false; } let yes: Bool = msg_send![&*f, isDescendantOf: &*self.view]; yes.as_bool() })
        }
    }
    /// It gives the keyboard back to the window (standalone attach path).
    pub fn hide(&self) {
        // SAFETY: plain methods of `NSView` and `NSWindow`.
        unsafe {
            let hidden: Bool = msg_send![&*self.host, isHidden];
            if hidden.as_bool() { return; }
            let window: Option<Retained<AnyObject>> = msg_send![&*self.host, window];
            if let (Some(window), Some(parent)) = (window, &self.parent) {
                if self.focused() { let _: Bool = msg_send![&*window, makeFirstResponder: &**parent]; }
            }
            let _: () = msg_send![&*self.host, setHidden: true];
        }
    }
    /// The frame turns to its left, in degrees. The device has to be told apart, with `Link::hold`.
    pub fn turn(&mut self, degrees: i32) {
        if self.degrees == degrees { return; }
        self.degrees = degrees;
        self.fit_cache.set(None);
        // SAFETY: a measure of Foundation is its unit and its number; the setter takes the count of the unit with it.
        unsafe {
            let unit: Retained<AnyObject> = msg_send![class!(NSUnitAngle), degrees];
            let value: [usize; 2] = [Retained::into_raw(unit) as usize, (degrees as f64).to_bits() as usize];
            swift::call(self.calls.turn, value.as_ptr() as usize, 0, self.me());
        }
    }
    /// What the view says of how it is turned.
    pub fn turned(&self) -> f64 {
        let mut value = [0usize; 2];
        // SAFETY: the getter writes a measure, whose unit comes with a count that is given back.
        unsafe {
            swift::filled(self.calls.turned, value.as_mut_ptr() as *mut c_void, self.me());
            drop(Retained::from_raw(value[0] as *mut AnyObject));
        }
        f64::from_bits(value[1] as u64)
    }
    /// The size it would take at a scale.
    pub fn size(&self, scale: f64) -> (f64, f64) { unsafe { swift::numbers(self.calls.size, scale, 0.0, self.me()) } }
}
impl Drop for Screen {
    fn drop(&mut self) {
        if self.parent.is_some() { self.hide(); }
        // SAFETY: the view leaves the device and its window.
        unsafe {
            swift::call(self.calls.leave, 0, 0, self.me());
            let _: () = msg_send![&*self.view, removeFromSuperview];
            let _: () = msg_send![&*self.host, removeFromSuperview];
        }
    }
}
