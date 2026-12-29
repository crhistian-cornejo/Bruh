//! What the welcome asks the computer: whether each client is signed in, the microphone, and the name of the browser.
use bruh_core::{model::Client, process};
use futures::channel::oneshot;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Account { Checking, Ready, SignedOut, Missing }
impl Account {
    pub fn note(self) -> &'static str { match self { Account::Ready => t!("Listo"), Account::Checking => t!("Comprobando…"), Account::SignedOut => t!("Falta iniciar sesión"), Account::Missing => t!("Sin instalar") } }
    /// The ones that are ready go first.
    pub fn rank(self) -> u8 { match self { Account::Ready => 0, Account::Checking => 1, Account::SignedOut => 2, Account::Missing => 3 } }
}

/// Asks each client, away from the thread of the interface.
pub fn check(client: Client) -> oneshot::Receiver<Account> {
    let (tell, told) = oneshot::channel();
    std::thread::spawn(move || {
        let Some(program) = client.find() else { let _ = tell.send(Account::Missing); return };
        let ran = process::run(&program.to_string_lossy(), &client.status(), &process::home(), 12);
        let ready = ran.is_ok_and(|r| crate::clients::signed(r.ok, &format!("{}\n{}", r.text(), r.err)));
        let _ = tell.send(if ready { Account::Ready } else { Account::SignedOut });
    });
    told
}

/// Whether the microphone is already allowed. Looking does not ask.
#[cfg(target_os = "macos")]
pub fn microphone() -> Option<bool> {
    use objc2::{msg_send, runtime::{AnyClass, AnyObject}};
    let class = AnyClass::get(c"AVAudioApplication")?;
    // SAFETY: two plain reads of AVFAudio; the permission is a four letter code, «grnt» once given.
    unsafe {
        let shared: *mut AnyObject = msg_send![class, sharedInstance];
        if shared.is_null() { return None; }
        let now: isize = msg_send![shared, recordPermission];
        Some(now == 0x6772_6e74)
    }
}
/// The dialog of the system, after the user pressed the button for it.
#[cfg(target_os = "macos")]
pub fn ask_microphone() {
    use objc2::{class, msg_send, runtime::{AnyClass, AnyObject, Bool}};
    let Some(recorder) = AnyClass::get(c"AVAudioApplication") else { return };
    // SAFETY: without the sentence in the Info.plist the system ends the app, so it is looked for first.
    unsafe {
        let bundle: *mut AnyObject = msg_send![class!(NSBundle), mainBundle];
        let key: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: c"NSMicrophoneUsageDescription".as_ptr()];
        let told: *mut AnyObject = msg_send![bundle, objectForInfoDictionaryKey: key];
        if told.is_null() { return; }
        let done = block2::RcBlock::new(|_: Bool| {});
        let _: () = msg_send![recorder, requestRecordPermissionWithCompletionHandler: &*done];
    }
}
/// Windows gives it to desktop programs without a question of its own: there is nothing to show.
#[cfg(not(target_os = "macos"))]
pub fn microphone() -> Option<bool> { None }
#[cfg(not(target_os = "macos"))]
pub fn ask_microphone() {}

/// The contacts, to write to whoever is named. Only the Mac has them for an app.
#[cfg(target_os = "macos")]
pub use bruh_system::{ask_contacts, contacts_allowed as contacts};
#[cfg(not(target_os = "macos"))]
pub fn contacts() -> bool { false }
#[cfg(not(target_os = "macos"))]
pub fn ask_contacts() {}

/// The name of the browser that opens the pages, without a final stop.
#[cfg(target_os = "macos")]
pub fn browser() -> String {
    use objc2::{class, msg_send, runtime::AnyObject};
    // SAFETY: AppKit answers with objects it keeps, and each is checked before it is used.
    let name = unsafe {
        let text: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: c"https://example.com".as_ptr()];
        let url: *mut AnyObject = msg_send![class!(NSURL), URLWithString: text];
        let desk: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        let app: *mut AnyObject = msg_send![desk, URLForApplicationToOpenURL: url];
        if app.is_null() { None } else {
            let path: *mut AnyObject = msg_send![app, path];
            let files: *mut AnyObject = msg_send![class!(NSFileManager), defaultManager];
            let shown: *mut AnyObject = msg_send![files, displayNameAtPath: path];
            let letters: *const std::ffi::c_char = msg_send![shown, UTF8String];
            (!letters.is_null()).then(|| std::ffi::CStr::from_ptr(letters).to_string_lossy().into_owned())
        }
    };
    name.map(|n| n.trim_end_matches(".app").trim_matches('.').to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| t!("tu navegador").into())
}
#[cfg(not(target_os = "macos"))]
pub fn browser() -> String { t!("tu navegador").into() }

#[cfg(test)]
mod tests {
    use super::Account;
    #[test]
    fn the_ready_ones_go_first() {
        assert!(Account::Ready.rank() < Account::Checking.rank() && Account::SignedOut.rank() < Account::Missing.rank());
    }
}
