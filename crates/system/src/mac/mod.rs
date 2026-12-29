//! The Mac.
pub mod audio;
pub mod awake;
pub mod daily;
pub mod login;
pub mod notify;
pub mod players;
pub mod secrets;
pub mod senses;

use objc2::{msg_send, rc::Retained, runtime::AnyObject};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleScript, NSDictionary, NSLocale, NSNumber, NSString, ns_string};

pub fn region() -> Option<String> {
    #[allow(deprecated)]
    NSLocale::currentLocale().countryCode().map(|c| c.to_string()).filter(|c| c.len() == 2)
}

/// A choice of the Mac app written in Swift, whose defaults are kept under its own name. Only what JSON can say.
pub fn swift(key: &str) -> Option<serde_json::Value> {
    use objc2::AnyThread as _;
    let theirs = objc2_foundation::NSUserDefaults::initWithSuiteName(objc2_foundation::NSUserDefaults::alloc(), Some(ns_string!("pe.corx.Bruh")))?;
    let value = theirs.objectForKey(&NSString::from_str(key))?;
    let row = objc2_foundation::NSArray::from_retained_slice(&[value]);
    if !unsafe { objc2_foundation::NSJSONSerialization::isValidJSONObject(&row) } { return None }
    let bytes = unsafe { objc2_foundation::NSJSONSerialization::dataWithJSONObject_options_error(&row, objc2_foundation::NSJSONWritingOptions(0)) }.ok()?;
    serde_json::from_slice::<Vec<serde_json::Value>>(&bytes.to_vec()).ok()?.pop()
}

/// Lets go at its end of what the system only lends. A thread that never ends would keep it forever.
pub fn tidy(work: impl FnOnce()) { objc2::rc::autoreleasepool(|_| work()) }

/// Runs a script inside the app, so macOS asks for the permission in its name. The error is the number macOS gives; -1743 is «not allowed».
/// Everybody uses it from one thread at a time.
fn script(source: &str) -> Result<Reply, i64> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let script = NSAppleScript::initWithSource(<NSAppleScript as objc2::AnyThread>::alloc(), &NSString::from_str(source)).ok_or(0)?;
    let mut failure: Option<Retained<NSDictionary<NSString, AnyObject>>> = None;
    // Without an answer it gives nothing back, which the typed call does not expect.
    let reply: Option<Retained<NSAppleEventDescriptor>> = unsafe { msg_send![&script, executeAndReturnError: Some(&mut failure)] };
    match (reply, failure) {
        (Some(reply), None) => Ok(Reply(reply)),
        (_, failure) => Err(failure.and_then(|f| f.objectForKey(ns_string!("NSAppleScriptErrorNumber"))).and_then(|n| n.downcast::<NSNumber>().ok()).map_or(0, |n| n.integerValue() as i64)),
    }
}

/// The answer of a script. Its lists count from one.
struct Reply(Retained<NSAppleEventDescriptor>);
impl Reply {
    fn at(&self, i: isize) -> Option<Self> { self.0.descriptorAtIndex(i).map(Self) }
    fn count(&self) -> isize { self.0.numberOfItems() }
    fn string(&self) -> Option<String> { self.0.stringValue().map(|s| s.to_string()) }
    fn text(&self, i: isize) -> String { self.at(i).and_then(|r| r.string()).unwrap_or_default() }
    fn number(&self, i: isize) -> f64 { self.at(i).map_or(0.0, |r| r.0.doubleValue()) }
    fn on(&self, i: isize) -> bool { self.at(i).is_some_and(|r| r.0.booleanValue() != 0) }
    fn data(&self) -> Vec<u8> { self.0.data().to_vec() }
}

/// Words travel as arguments, so nothing in them can become part of the script.
fn told(script: &str, words: &[&str], seconds: f64) -> (bool, String) { crate::process::run("/usr/bin/osascript", &[&["-e", script], words].concat(), seconds) }
