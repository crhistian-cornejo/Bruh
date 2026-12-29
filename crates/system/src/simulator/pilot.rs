//! The hands and the eyes of a model on a simulated iPhone, with its panel in sight or not. The finger and the keys go by the same
//! functions of the user's Xcode that its own window uses, and what is on the screen is asked as the readers for blind people ask it.
//! The way was learnt from serve-sim (Apache 2.0) and idb (MIT). Each is looked for by its name: an Xcode that changed them is said.
use super::{Calls, Link, answers, read, swift, text};
use block2::RcBlock;
use bruh_core::phone::{Node, Screen};
use objc2::{AnyThread, define_class, msg_send, rc::{Retained, autoreleasepool}, runtime::{AnyClass, AnyObject, Bool, Sel}, sel};
use objc2_foundation::{NSArray, NSObject, NSPoint, NSRect, NSString};
use std::{collections::HashMap, ffi::c_void, sync::{Arc, LazyLock, Mutex, OnceLock, mpsc}, time::Duration};

type Finger = unsafe extern "C" fn(*const NSPoint, *const NSPoint, u32, i32, f64, f64, u32) -> *mut c_void;
type Key = unsafe extern "C" fn(u32, u32) -> *mut c_void;
/// The glass of the phone, among all that can receive an event.
const GLASS: u32 = 0x32;

/// Used by one thread at a time, and never by the main one: it waits for the phone.
pub struct Pilot { device: Retained<AnyObject>, client: Retained<AnyObject>, finger: Finger, key: Key }
// SAFETY: the service answers from any thread, and whoever has the pilot keeps it behind a lock.
unsafe impl Send for Pilot {}

impl Link {
    /// Nothing when the device is off, or when this Xcode does it in another way.
    pub fn pilot(&self, id: &str) -> Option<Pilot> {
        let device = self.device(id)?;
        let calls: &Arc<Calls> = &self.calls;
        let (finger, key) = (calls.finger?, calls.key?);
        // SAFETY: the initialiser that throws; it keeps the device, so it goes with a count of its own.
        let (made, threw) = unsafe { swift::call(calls.keys, Retained::into_raw(device.clone()) as usize, 0, self.keys as *const AnyClass as *const c_void) };
        let client = (!threw).then(|| unsafe { Retained::from_raw(made as *mut AnyObject) }).flatten()?;
        // SAFETY: the functions of Xcode, with the types it calls them with.
        Some(unsafe { Pilot { device, client, finger: std::mem::transmute::<*const c_void, Finger>(finger), key: std::mem::transmute::<*const c_void, Key>(key) } })
    }
}

impl Pilot {
    fn send(&self, note: *mut c_void) -> Result<(), String> {
        if note.is_null() { return Err("El simulador no aceptó el gesto.".into()); }
        type Send = unsafe extern "C" fn(*const AnyObject, Sel, *mut c_void, Bool, *const AnyObject, *const AnyObject);
        // SAFETY: the method was looked for when the link was made; the message is freed by who sends it.
        unsafe {
            let send: Send = std::mem::transmute(objc2::ffi::objc_msgSend as *const c_void);
            send(Retained::as_ptr(&self.client), sel!(sendWithMessage:freeWhenDone:completionQueue:completion:), note, Bool::YES, std::ptr::null(), std::ptr::null());
        }
        Ok(())
    }
    /// The finger at a part of the glass, held upright: from 0 to 1. A move is another press somewhere else.
    fn touch(&self, x: f64, y: f64, down: bool) -> Result<(), String> {
        let at = NSPoint::new(x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        // SAFETY: the point lives until the message is made.
        self.send(unsafe { (self.finger)(&at, std::ptr::null(), GLASS, if down { 1 } else { 2 }, 1.0, 1.0, 0) })
    }
    pub fn tap(&self, x: f64, y: f64, long: bool) -> Result<(), String> {
        self.touch(x, y, true)?;
        std::thread::sleep(Duration::from_millis(if long { 900 } else { 70 }));
        self.touch(x, y, false)
    }
    pub fn swipe(&self, from: (f64, f64), to: (f64, f64)) -> Result<(), String> {
        const STEPS: i32 = 18;
        self.touch(from.0, from.1, true)?;
        for i in 1..=STEPS {
            std::thread::sleep(Duration::from_millis(16));
            let t = i as f64 / STEPS as f64;
            self.touch(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t, true)?;
        }
        // It rests before leaving, so the page stops where the finger left it and does not fly.
        std::thread::sleep(Duration::from_millis(120));
        self.touch(to.0, to.1, false)
    }
    /// A key by its number in the tables of USB keyboards, with another held.
    pub fn press(&self, key: u32, with: Option<u32>) -> Result<(), String> {
        let one = |code: u32, down: bool| { let sent = self.send(unsafe { (self.key)(code, if down { 1 } else { 2 }) }); std::thread::sleep(Duration::from_millis(25)); sent };
        if let Some(w) = with { one(w, true)?; }
        let pressed = one(key, true).and_then(|_| one(key, false));
        // The one that is held never stays down, whatever happened.
        if let Some(w) = with { one(w, false)?; }
        pressed
    }

    /// What is on the screen now, in points as the app counts them.
    pub fn look(&self) -> Result<Screen, String> {
        let eyes = eyes().ok_or("Este macOS no deja leer la pantalla del simulador.")?;
        if !answers(&self.device, sel!(sendAccessibilityRequestAsync:completionQueue:completionHandler:)) { return Err("Este Xcode no deja leer la pantalla del simulador.".into()); }
        // The translator is one for the whole program: a reading waits for the one before.
        static TURN: Mutex<()> = Mutex::new(());
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let token = bruh_core::model::id();
        DEVICES.lock().unwrap_or_else(|e| e.into_inner()).insert(token.clone(), Kept(self.device.clone()));
        // One that has just been turned on, or an app that is opening, takes a moment to say what it has.
        let mut seen = None;
        for wait in [0, 700, 1_200, 1_500] {
            std::thread::sleep(Duration::from_millis(wait));
            seen = autoreleasepool(|_| walk(&eyes.0, &token)).filter(|s| !s.nodes.is_empty());
            if seen.is_some() { break; }
        }
        DEVICES.lock().unwrap_or_else(|e| e.into_inner()).remove(&token);
        seen.ok_or_else(|| "La app de delante todavía no dice qué hay en su pantalla.".into())
    }
}

// MARK: Eyes

struct Kept(Retained<AnyObject>);
// SAFETY: objects of the service, which answer from any thread.
unsafe impl Send for Kept {}
/// The phone that each reading asks, by the word that goes with it.
static DEVICES: LazyLock<Mutex<HashMap<String, Kept>>> = LazyLock::new(Default::default);

define_class!(
    // SAFETY: NSObject has no rules for its subclasses, and this one keeps nothing.
    #[unsafe(super(NSObject))]
    #[name = "BruhPhoneEyes"]
    struct Messenger;
    impl Messenger {
        /// The translator asks for something to carry its questions to the phone of that word.
        #[unsafe(method_id(accessibilityTranslationDelegateBridgeCallbackWithToken:))]
        fn bridge(&self, token: &NSString) -> Retained<AnyObject> {
            let token = token.to_string();
            let carry = RcBlock::new(move |question: *mut AnyObject| -> *mut AnyObject {
                let answer = unsafe { question.as_ref() }.and_then(|q| ask(&token, q)).or_else(nothing);
                answer.map_or(std::ptr::null_mut(), Retained::autorelease_return)
            });
            // SAFETY: a block is an object, and this one goes with the count it was made with.
            unsafe { Retained::from_raw(RcBlock::into_raw(carry) as *mut AnyObject) }.expect("a block")
        }
        /// It already comes measured from the corner of the phone.
        #[unsafe(method(accessibilityTranslationConvertPlatformFrameToSystem:withToken:))]
        fn frame(&self, rect: NSRect, _: &NSString) -> NSRect { rect }
        #[unsafe(method_id(accessibilityTranslationRootParentWithToken:))]
        fn root(&self, _: &NSString) -> Option<Retained<AnyObject>> { None }
    }
);
fn nothing() -> Option<Retained<AnyObject>> {
    let kind = AnyClass::get(c"AXPTranslatorResponse")?;
    // SAFETY: a constructor without arguments, when the class has it.
    kind.class_method(sel!(emptyResponse)).and_then(|_| unsafe { msg_send![kind, emptyResponse] })
}
/// One question and its answer. The translator waits for it in the middle of reading a property, so it waits here too.
fn ask(token: &str, question: &AnyObject) -> Option<Retained<AnyObject>> {
    let device = DEVICES.lock().unwrap_or_else(|e| e.into_inner()).get(token)?.0.clone();
    let (tell, heard) = mpsc::channel::<Option<Kept>>();
    let done = RcBlock::new(move |answer: *mut AnyObject| { let _ = tell.send(unsafe { Retained::retain(answer) }.map(Kept)); });
    let queue = dispatch2::DispatchQueue::global_queue(dispatch2::GlobalQueueIdentifier::Priority(dispatch2::DispatchQueueGlobalPriority::High));
    let queue: *const dispatch2::DispatchQueue = &*queue;
    // SAFETY: the method was looked for before reading; the block is copied by who keeps it.
    let _: () = unsafe { msg_send![&*device, sendAccessibilityRequestAsync: question, completionQueue: queue as *const AnyObject, completionHandler: &*done] };
    heard.recv_timeout(Duration::from_secs(3)).ok().flatten().map(|k| k.0)
}
struct Eyes(Retained<AnyObject>, #[allow(dead_code)] Retained<Messenger>);
// SAFETY: the translator is used behind a lock, and the messenger keeps nothing.
unsafe impl Send for Eyes {}
unsafe impl Sync for Eyes {}
fn eyes() -> Option<&'static Eyes> {
    static EYES: OnceLock<Option<Eyes>> = OnceLock::new();
    EYES.get_or_init(|| {
        // SAFETY: a framework of the system, the shared object of its class and setters that are looked for before they are called.
        unsafe {
            if libc::dlopen(c"/System/Library/PrivateFrameworks/AccessibilityPlatformTranslation.framework/AccessibilityPlatformTranslation".as_ptr(), libc::RTLD_NOW).is_null() { return None; }
            let kind = AnyClass::get(c"AXPTranslator")?;
            kind.class_method(sel!(sharedInstance))?;
            let one: Option<Retained<AnyObject>> = msg_send![kind, sharedInstance];
            let one = one?;
            let needed = [sel!(setBridgeTokenDelegate:), sel!(setSupportsDelegateTokens:), sel!(setAccessibilityEnabled:), sel!(frontmostApplicationWithDisplayId:bridgeDelegateToken:), sel!(objectAtPoint:displayId:bridgeDelegateToken:), sel!(macPlatformElementFromTranslation:)];
            if needed.into_iter().any(|s| !answers(&one, s)) { return None; }
            let messenger: Retained<Messenger> = msg_send![Messenger::alloc(), init];
            let _: () = msg_send![&*one, setBridgeTokenDelegate: &*messenger];
            let _: () = msg_send![&*one, setSupportsDelegateTokens: true];
            let _: () = msg_send![&*one, setAccessibilityEnabled: true];
            Some(Eyes(one, messenger))
        }
    }).as_ref()
}
/// Every object that is read has to carry the word of its phone: the translator makes them as they are asked for.
fn sign(object: &AnyObject, token: &NSString) {
    if answers(object, sel!(setBridgeDelegateToken:)) { let _: () = unsafe { msg_send![object, setBridgeDelegateToken: token] }; }
}
fn element(eyes: &AnyObject, found: &AnyObject, token: &NSString) -> Option<Retained<AnyObject>> {
    sign(found, token);
    // SAFETY: the method was looked for when the eyes were made.
    let made: Option<Retained<AnyObject>> = unsafe { msg_send![eyes, macPlatformElementFromTranslation: found] };
    if let Some(t) = made.as_ref().and_then(|m| read(m, "translation")) { sign(&t, token); }
    made
}
fn frame(of: &AnyObject) -> [f64; 4] {
    if !answers(of, sel!(accessibilityFrame)) { return [0.0; 4]; }
    let r: NSRect = unsafe { msg_send![of, accessibilityFrame] };
    [r.origin.x, r.origin.y, r.size.width, r.size.height]
}
fn said(of: &AnyObject, key: &str) -> String {
    let Some(value) = read(of, key) else { return String::new() };
    if let Some(t) = text(Some(value.clone())) { return t; }
    // SAFETY: anything of Foundation can say what it is.
    let told: Option<Retained<NSString>> = unsafe { msg_send![&*value, description] };
    told.map(|t| t.to_string()).unwrap_or_default()
}
fn walk(eyes: &AnyObject, word: &str) -> Option<Screen> {
    let token = NSString::from_str(word);
    // SAFETY: the methods were looked for when the eyes were made.
    let front: Option<Retained<AnyObject>> = unsafe { msg_send![eyes, frontmostApplicationWithDisplayId: 0u32, bridgeDelegateToken: &*token] };
    let root = element(eyes, &*front?, &token)?;
    let whole = frame(&root);
    if whole[2] < 2.0 || whole[3] < 2.0 { return None; }
    let (mut nodes, mut leaves) = (vec![], vec![]);
    gather(&root, &token, 0, &mut nodes, &mut leaves);
    // Many lists and bars hide what they hold from the walk: what is under each part of the glass is asked too, where nothing is known yet.
    let (mut left, step) = (260, 32.0);
    let mut y = whole[1] + step / 2.0;
    while y < whole[1] + whole[3] && left > 0 {
        let mut x = whole[0] + step / 2.0;
        while x < whole[0] + whole[2] && left > 0 {
            if !leaves.iter().any(|[a, b, w, h]: &[f64; 4]| x >= *a && x <= a + w && y >= *b && y <= b + h) {
                left -= 1;
                let found: Option<Retained<AnyObject>> = unsafe { msg_send![eyes, objectAtPoint: NSPoint::new(x, y), displayId: 0u32, bridgeDelegateToken: &*token] };
                if let Some(one) = found.and_then(|f| element(eyes, &f, &token)) {
                    let f = frame(&one);
                    if f[2] < whole[2] * 0.98 || f[3] < whole[3] * 0.6 { gather(&one, &token, 0, &mut nodes, &mut leaves); }
                }
            }
            x += step;
        }
        y += step;
    }
    // The hour, the signal and the battery are of the system, and nobody asked for them.
    nodes.retain(|n| n.touch || n.frame[1] + n.frame[3] > 60.0 || whole[2] > whole[3]);
    Some(Screen::new((whole[2], whole[3]), nodes))
}
fn gather(one: &AnyObject, token: &NSString, deep: usize, nodes: &mut Vec<Node>, leaves: &mut Vec<[f64; 4]>) {
    if deep > 60 || nodes.len() > 500 { return; }
    if let Some(t) = read(one, "translation") { sign(&t, token); }
    let role = said(one, "accessibilityRole").trim_start_matches("AX").to_owned();
    let enabled = !answers(one, sel!(isAccessibilityEnabled)) || { let yes: Bool = unsafe { msg_send![one, isAccessibilityEnabled] }; yes.as_bool() };
    let touch = matches!(role.as_str(), "Button" | "TextField" | "TextArea" | "Switch" | "CheckBox" | "Slider" | "Link" | "PopUpButton" | "RadioButton" | "SearchField" | "Tab");
    let secret = said(one, "accessibilitySubrole").contains("Secure");
    let node = Node { label: said(one, "accessibilityLabel"), value: if secret { String::new() } else { said(one, "accessibilityValue") }, id: said(one, "accessibilityIdentifier"), role, enabled, touch, frame: frame(one) };
    let at = node.frame;
    nodes.push(node);
    let inside = read(one, "accessibilityChildren").and_then(|c| c.downcast::<NSArray>().ok());
    let mut any = false;
    for child in inside.iter().flat_map(|c| c.iter()) { any = true; gather(&child, token, deep + 1, nodes, leaves); }
    // A big box with nothing in it is one that does not say what it holds.
    if !any && at[2] * at[3] < 60_000.0 && at[2] > 0.0 { leaves.push(at); }
}
