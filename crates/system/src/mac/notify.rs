use std::sync::{Arc, Mutex};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, define_class, msg_send, rc::Retained, runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject}};
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSBundle, NSDictionary, NSError, NSString, ns_string};
use objc2_user_notifications::*;

use crate::notify::{Board, Open, Otherwise};

define_class!(
    // SAFETY: NSObject has no rules for its children, and this one has nothing to undo.
    #[unsafe(super(NSObject))]
    #[ivars = Open]
    struct Guest;
    unsafe impl NSObjectProtocol for Guest {}
    unsafe impl UNUserNotificationCenterDelegate for Guest {
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn pressed(&self, _: &UNUserNotificationCenter, response: &UNNotificationResponse, done: &block2::DynBlock<dyn Fn()>) {
            let info = response.notification().request().content().userInfo();
            let talk = info.objectForKey(ns_string!("talk") as &AnyObject).and_then(|t| t.downcast::<NSString>().ok()).map(|t| t.to_string());
            let open = self.ivars().clone();
            DispatchQueue::main().exec_async(move || {
                if let Some(main) = MainThreadMarker::new() { NSApplication::sharedApplication(main).activate() }
                open(talk);
            });
            done.call(());
        }
        /// With Bruh in front it shows too, for a conversation that is not on screen.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn shown(&self, _: &UNUserNotificationCenter, _: &UNNotification, done: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>) {
            done.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::List,));
        }
    }
);

/// A notice with the sound the user has for them, which macOS keeps quiet when they ask not to be disturbed. Who hears the click is
/// whoever is the delegate already: `tag` is its name, and a newer one with the same takes its place.
pub fn ring(tag: &str, title: &str, text: &str) {
    if NSBundle::mainBundle().bundleIdentifier().is_none() { return }
    let (tag, title, text) = (tag.to_string(), title.to_string(), text.to_string());
    let answered = RcBlock::new(move |granted: Bool, _: *mut NSError| {
        if !granted.as_bool() { return }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&title));
        content.setBody(&NSString::from_str(&text));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(&tag), &content, None);
        UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&request, None);
    });
    UNUserNotificationCenter::currentNotificationCenter().requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &answered);
}

struct Center(Retained<Guest>);
// SAFETY: it only keeps the callback, which can go anywhere, and never changes.
unsafe impl Send for Center {}
unsafe impl Sync for Center {}

/// Without a bundle there is no app to notify for, and asking the system for its center would end the program.
struct Nobody;
impl Board for Nobody { fn post(&self, _: &str, _: &str, _: Option<&str>, otherwise: Otherwise) { otherwise() } }

pub fn board(open: Open) -> Arc<dyn Board> {
    if NSBundle::mainBundle().bundleIdentifier().is_none() { return Arc::new(Nobody) }
    let guest = Guest::alloc().set_ivars(open);
    let guest: Retained<Guest> = unsafe { msg_send![super(guest), init] };
    // From the start: a click on a notice may be what opened the app.
    UNUserNotificationCenter::currentNotificationCenter().setDelegate(Some(ProtocolObject::from_ref(&*guest)));
    Arc::new(Center(guest))
}

impl Board for Center {
    fn post(&self, title: &str, text: &str, talk: Option<&str>, otherwise: Otherwise) {
        let _keep = &self.0;
        let (title, text, talk) = (title.to_string(), text.to_string(), talk.map(String::from));
        // Whoever fails first takes it, and only once.
        let otherwise = Arc::new(Mutex::new(Some(otherwise)));
        let give_up = move || if let Some(run) = otherwise.lock().unwrap().take() { run() };
        // Asked every time: macOS shows its question only once, and the answer may change in its settings.
        let answered = RcBlock::new(move |granted: Bool, _: *mut NSError| {
            if !granted.as_bool() { return give_up() }
            let content = UNMutableNotificationContent::new();
            content.setTitle(&NSString::from_str(&title));
            content.setBody(&NSString::from_str(&text));
            if let Some(talk) = &talk {
                let info = NSDictionary::<NSString, NSString>::from_slices(&[ns_string!("talk")], &[&*NSString::from_str(talk)]);
                unsafe { content.setUserInfo(Retained::cast_unchecked::<NSDictionary>(info).as_ref()) }
            }
            let id = NSString::from_str(&talk.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string()));
            let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);
            let give_up = give_up.clone();
            let added = RcBlock::new(move |error: *mut NSError| if !error.is_null() { give_up() });
            UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&request, Some(&added));
        });
        let options = UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound | UNAuthorizationOptions::Badge;
        UNUserNotificationCenter::currentNotificationCenter().requestAuthorizationWithOptions_completionHandler(options, &answered);
    }
}
