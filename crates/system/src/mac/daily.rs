use std::{ptr::NonNull, sync::mpsc, time::Duration};

use block2::RcBlock;
use bruh_core::inbox::{Source, local};
use chrono::{DateTime, Datelike, Local, Timelike};
use objc2::{AnyThread, rc::Retained, runtime::{Bool, ProtocolObject}};
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_contacts::*;
use objc2_event_kit::*;
use objc2_foundation::{NSArray, NSDate, NSDateComponents, NSError, NSString, NSURL};

use super::{players::{Real as Players, bundle}, told};
use crate::{Done, daily::{Desk, Event, Person}, music::Players as _, words::fold};

pub struct Real;

/// The place of the settings of macOS where a permission is given.
fn settings(place: &str) { Players.visit(&format!("x-apple.systempreferences:com.apple.preference.security?Privacy_{place}")); }

/// The calendar, once the user allowed it. macOS asks the first time.
fn enter(events: bool) -> Done<Retained<EKEventStore>> {
    let (line, answer) = mpsc::channel();
    let store = unsafe { EKEventStore::new() };
    let block = RcBlock::new(move |granted: Bool, _: *mut NSError| { let _ = line.send(granted.as_bool()); });
    let done = RcBlock::as_ptr(&block);
    unsafe { if events { store.requestFullAccessToEventsWithCompletion(done) } else { store.requestFullAccessToRemindersWithCompletion(done) } }
    if answer.recv_timeout(Duration::from_secs(120)) == Ok(true) { return Ok(store) }
    settings(if events { "Calendars" } else { "Reminders" });
    Err(tf!("Aún no tengo permiso para {}. Abrí el lugar de Ajustes donde se activa.", if events { t!("Calendario") } else { t!("Recordatorios") }))
}
fn date(when: DateTime<Local>) -> Retained<NSDate> { NSDate::dateWithTimeIntervalSince1970(when.timestamp() as f64) }

impl Desk for Real {
    fn events(&self, from: DateTime<Local>, to: DateTime<Local>) -> Done<Vec<Event>> {
        let store = enter(true)?;
        let found = unsafe { store.eventsMatchingPredicate(&store.predicateForEventsWithStartDate_endDate_calendars(&date(from), &date(to), None)) };
        Ok(found.iter().take(60).map(|event| unsafe {
            Event {
                title: event.title().to_string(), start: DateTime::from_timestamp(event.startDate().timeIntervalSince1970() as i64, 0).unwrap_or_default().with_timezone(&Local),
                whole_day: event.isAllDay(), place: event.location().map(|p| p.to_string()).unwrap_or_default(),
            }
        }).collect())
    }
    fn add_event(&self, title: &str, start: DateTime<Local>, minutes: f64) -> Done<()> {
        let store = enter(true)?;
        unsafe {
            let event = EKEvent::eventWithEventStore(&store);
            event.setTitle(Some(&NSString::from_str(title)));
            event.setStartDate(Some(&date(start)));
            event.setEndDate(Some(&date(start + chrono::Duration::seconds((minutes * 60.0) as i64))));
            let calendar = store.defaultCalendarForNewEvents().ok_or(t!("No hay un calendario donde guardarlo."))?;
            event.setCalendar(Some(&calendar));
            store.saveEvent_span_error(&event, EKSpan::ThisEvent).map_err(|e| e.localizedDescription().to_string())
        }
    }
    fn add_reminder(&self, title: &str, due: Option<DateTime<Local>>) -> Done<()> {
        let store = enter(false)?;
        unsafe {
            let reminder = EKReminder::reminderWithEventStore(&store);
            reminder.setTitle(Some(&NSString::from_str(title)));
            let calendar = store.defaultCalendarForNewReminders().ok_or(t!("No hay una lista de recordatorios donde guardarlo."))?;
            reminder.setCalendar(Some(&calendar));
            if let Some(due) = due {
                let parts = NSDateComponents::new();
                parts.setYear(due.year() as isize);
                parts.setMonth(due.month() as isize);
                parts.setDay(due.day() as isize);
                parts.setHour(due.hour() as isize);
                parts.setMinute(due.minute() as isize);
                reminder.setDueDateComponents(Some(&parts));
                reminder.addAlarm(&EKAlarm::alarmWithAbsoluteDate(&date(due)));
            }
            store.saveReminder_commit_error(&reminder, true).map_err(|e| e.localizedDescription().to_string())
        }
    }
    fn add_note(&self, title: &str, text: &str) -> Done<()> {
        let safe = text.replace('&', "&amp;").replace('<', "&lt;").replace('\n', "<br>");
        let done = told("on run argv\ntell application \"Notes\" to make new note with properties {name:(item 1 of argv), body:(item 2 of argv)}\nend run", &[title, &safe], 60.0);
        if done.0 { Ok(()) } else { Err(t!("Notas no respondió. Puede faltar el permiso en Privacidad → Automatización.").into()) }
    }
    fn shortcuts(&self) -> Vec<String> { crate::process::run("/usr/bin/shortcuts", &["list"], 60.0).1.lines().filter(|l| !l.is_empty()).map(Into::into).collect() }
    fn run_shortcut(&self, name: &str) -> Done<String> {
        let (good, said) = crate::process::run("/usr/bin/shortcuts", &["run", name], 120.0);
        if good { Ok(said) } else { Err(t!("El atajo no terminó bien.").into()) }
    }

    fn people(&self, name: &str) -> Done<Vec<(Person, bool)>> {
        let store = unsafe { CNContactStore::new() };
        let (line, answer) = mpsc::channel();
        let block = RcBlock::new(move |granted: Bool, _: *mut NSError| { let _ = line.send(granted.as_bool()); });
        unsafe { store.requestAccessForEntityType_completionHandler(CNEntityType::Contacts, &block) };
        if answer.recv_timeout(Duration::from_secs(120)) != Ok(true) {
            settings("Contacts");
            return Err(t!("Aún no tengo permiso para Contactos. Abrí el lugar de Ajustes donde se activa.").into());
        }
        let wanted = fold(name);
        Ok(everybody(&store).into_iter().filter_map(|(person, names)| {
            if !names.iter().any(|n| !n.is_empty() && fold(n).contains(&wanted)) { return None }
            let exact = fold(&person.name) == wanted || fold(&names[1]) == wanted;
            Some((person, exact))
        }).collect())
    }
    fn message(&self, words: &str, address: &str) -> Done<bool> {
        let path = local::database(Source::IMessage);
        let mark = path.as_ref().and_then(|p| local::imessage_mark(p).ok());
        let (good, said) = told(MESSAGE, &[words, address], 60.0);
        if !good {
            // -1743: the user has not let Bruh speak to Messages.
            return Err(if said.contains("-1743") { t!("Falta dejar que Bruh use Mensajes: Ajustes del Sistema → Privacidad y seguridad → Automatización.") } else { t!("Mensajes no lo envió. Comprueba que tenga tu sesión iniciada y que esa persona use iMessage.") }.into());
        }
        // Messages takes it and only later says how it went.
        let (Some(path), Some(mark)) = (path, mark) else { return Ok(false) };
        for _ in 0..24 {
            std::thread::sleep(Duration::from_millis(400));
            let mine = local::imessage_sent(&path, mark).unwrap_or_default().into_iter().find(|s| s.words.trim() == words.trim());
            match mine {
                Some(s) if s.failed => return Err(t!("Mensajes no pudo entregarlo: esa persona quizá no usa iMessage.").into()),
                Some(s) if s.gone => return Ok(true),
                _ => {}
            }
        }
        Ok(false)
    }
    fn play_library(&self, words: &str) -> Option<String> {
        let (good, said) = told("on run argv\ntell application \"Music\"\nset found to (every track of library playlist 1 whose name contains (item 1 of argv) or artist contains (item 1 of argv))\nif found is {} then return \"\"\nplay item 1 of found\nreturn name of item 1 of found & \", de \" & artist of item 1 of found\nend tell\nend run", &[words], 60.0);
        (good && !said.is_empty()).then_some(said)
    }
}

/// Everybody in the contacts, already allowed, with the ways each can be called: whole, nickname, firm and first name.
fn everybody(store: &CNContactStore) -> Vec<(Person, [String; 4])> {
    let keys = unsafe { [CNContactGivenNameKey, CNContactFamilyNameKey, CNContactNicknameKey, CNContactOrganizationNameKey, CNContactPhoneNumbersKey, CNContactEmailAddressesKey] };
    let keys: Vec<&ProtocolObject<dyn CNKeyDescriptor>> = keys.iter().map(|k| ProtocolObject::from_ref(*k)).collect();
    let request = unsafe { CNContactFetchRequest::initWithKeysToFetch(CNContactFetchRequest::alloc(), &NSArray::from_slice(&keys)) };
    let found = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
    let kept = found.clone();
    let each = RcBlock::new(move |contact: NonNull<CNContact>, _: NonNull<Bool>| unsafe {
        let contact = contact.as_ref();
        let (given, family, nick, firm) = (contact.givenName().to_string(), contact.familyName().to_string(), contact.nickname().to_string(), contact.organizationName().to_string());
        let whole = [given.trim(), family.trim()].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" ");
        let shown = [&whole, &nick, &firm].into_iter().find(|n| !n.is_empty()).cloned().unwrap_or_default();
        let phones = contact.phoneNumbers().iter().map(|p| p.value().stringValue().to_string()).collect();
        let mails = contact.emailAddresses().iter().map(|m| m.value().to_string()).collect();
        kept.borrow_mut().push((Person { name: shown, phones, mails }, [whole, nick, firm, given]));
    });
    unsafe { let _ = store.enumerateContactsWithFetchRequest_error_usingBlock(&request, None, &each); }
    found.take()
}

/// What the contacts say now. Looking never asks: that is `ask_contacts`.
pub enum Contacts { Denied, /// Nothing changed since the last time.
    Same, /// Each address with the name the user gave it.
    Fresh(Vec<(String, String)>) }
pub fn contacts() -> Contacts {
    /// Where the contacts were the last time they were read whole: reading them all again is only for when they changed.
    static MARK: std::sync::Mutex<Option<Vec<u8>>> = std::sync::Mutex::new(None);
    let mut mark = MARK.lock().unwrap_or_else(|e| e.into_inner());
    if !contacts_allowed() { *mark = None; return Contacts::Denied }
    let mut said = Contacts::Same;
    super::tidy(|| {
        let store = unsafe { CNContactStore::new() };
        let now = unsafe { store.currentHistoryToken() }.map(|t| t.to_vec());
        if now.is_some() && *mark == now { return }
        said = Contacts::Fresh(everybody(&store).into_iter().flat_map(|(p, _)| { let name = p.name; p.phones.into_iter().chain(p.mails).map(move |a| (a, name.clone())) }).collect());
        *mark = now;
    });
    said
}

/// In the conversation there already is, by whatever service it goes; without one, a new one by iMessage. It is sent once: the
/// place is looked for before, and what fails while sending is not tried by another way.
const MESSAGE: &str = r#"on run argv
set who to item 2 of argv
tell application "Messages"
set target to missing value
repeat with kind in {"any;-;", "iMessage;-;", "SMS;-;", "RCS;-;"}
try
if exists chat id (kind & who) then
set target to chat id (kind & who)
exit repeat
end if
end try
end repeat
if target is missing value then set target to participant who of (1st account whose service type = iMessage and enabled = true)
send (item 1 of argv) to target
end tell
end run"#;

fn whatsapp() -> Option<Retained<NSRunningApplication>> { NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(bundle("WhatsApp"))).firstObject() }
/// Opens an address in its app and leaves in front whoever was.
pub fn open_behind(address: &str) -> bool {
    let Some(url) = NSURL::URLWithString(&NSString::from_str(address)) else { return false };
    let how = NSWorkspaceOpenConfiguration::configuration();
    how.setActivates(false);
    how.setAddsToRecentItems(false);
    let (line, answer) = mpsc::channel();
    let done = RcBlock::new(move |app: *mut NSRunningApplication, _: *mut NSError| { let _ = line.send(!app.is_null()); });
    NSWorkspace::sharedWorkspace().openURL_configuration_completionHandler(&url, &how, Some(&done));
    answer.recv_timeout(Duration::from_secs(20)) == Ok(true)
}
/// Whether WhatsApp was already open for the user, with nothing hidden.
pub fn in_sight() -> bool { whatsapp().is_some_and(|a| !a.isHidden()) }
pub fn put_away() { if let Some(app) = whatsapp().filter(|a| !a.isActive()) { app.hide(); } }

/// Whether the contacts are already allowed. Looking does not ask.
pub fn contacts_allowed() -> bool { unsafe { CNContactStore::authorizationStatusForEntityType(CNEntityType::Contacts) == CNAuthorizationStatus::Authorized } }
/// The question of the system, only when somebody presses for it. If it was already answered with a no, the place of Ajustes.
pub fn ask_contacts() { ask_contacts_then(|| {}) }
/// `then` runs in another thread once it is answered with a yes.
pub fn ask_contacts_then(then: impl Fn() + Send + 'static) {
    if unsafe { CNContactStore::authorizationStatusForEntityType(CNEntityType::Contacts) } != CNAuthorizationStatus::NotDetermined { return settings("Contacts"); }
    let done = RcBlock::new(move |granted: Bool, _: *mut NSError| if granted.as_bool() { then() });
    unsafe { CNContactStore::new().requestAccessForEntityType_completionHandler(CNEntityType::Contacts, &done) };
}
