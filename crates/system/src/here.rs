//! Where this Mac is, as macOS knows it. It is only asked when a task needs it, macOS asks the user the first time, and nothing of
//! it is kept: what is known is given to who asked and forgotten.
// The newer ones of the maps are not in every macOS Bruh runs on.
#![allow(deprecated)]
use std::{cell::RefCell, sync::mpsc, time::Duration};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, define_class, msg_send, rc::Retained, runtime::ProtocolObject};
use objc2_core_location::{CLAuthorizationStatus as Status, CLGeocoder, CLLocation, CLLocationManager, CLLocationManagerDelegate, CLPlacemark, kCLLocationAccuracyHundredMeters};
use objc2_foundation::{NSArray, NSBundle, NSError, NSObject, NSObjectProtocol, ns_string};

use crate::Done;

/// A point, how far from it the truth may be in meters, and when it is known, its address.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Here { pub lat: f64, pub lon: f64, pub accuracy: f64, pub address: Option<String> }
/// What the user told macOS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave { Unasked, Given, Refused }

type Tell = mpsc::Sender<Result<(f64, f64, f64), String>>;
struct Waiting { tell: Tell, asked: bool }
define_class!(
    // SAFETY: NSObject has no rules for its children, and this one has nothing to undo.
    #[unsafe(super(NSObject))]
    #[ivars = RefCell<Option<Waiting>>]
    struct Watcher;
    unsafe impl NSObjectProtocol for Watcher {}
    unsafe impl CLLocationManagerDelegate for Watcher {
        /// It is told once when the manager is made, and again when the user answers.
        #[unsafe(method(locationManagerDidChangeAuthorization:))]
        fn answered(&self, manager: &CLLocationManager) { self.go(manager); }
        #[unsafe(method(locationManager:didUpdateLocations:))]
        fn found(&self, _: &CLLocationManager, all: &NSArray<CLLocation>) {
            let Some(at) = all.lastObject() else { return };
            let (point, accuracy) = unsafe { (at.coordinate(), at.horizontalAccuracy()) };
            // Below zero there is no point at all.
            if accuracy >= 0.0 { self.say(Ok((point.latitude, point.longitude, accuracy))); }
        }
        #[unsafe(method(locationManager:didFailWithError:))]
        fn failed(&self, manager: &CLLocationManager, _: &NSError) {
            let refused = leave_of(unsafe { manager.authorizationStatus() }) == Leave::Refused;
            self.say(Err(if refused { refusal() } else { t!("El Mac no pudo saber dónde está. Comprueba que el Wi-Fi está encendido.").into() }));
        }
    }
);
impl Watcher {
    fn new() -> Retained<Watcher> {
        let this = Self::alloc().set_ivars(RefCell::default());
        unsafe { msg_send![super(this), init] }
    }
    fn say(&self, what: Result<(f64, f64, f64), String>) { if let Some(w) = self.ivars().borrow_mut().take() { let _ = w.tell.send(what); } }
    fn go(&self, manager: &CLLocationManager) {
        match leave_of(unsafe { manager.authorizationStatus() }) {
            Leave::Given => {
                let first = self.ivars().borrow_mut().as_mut().is_some_and(|w| !std::mem::replace(&mut w.asked, true));
                if first { unsafe { manager.requestLocation() } }
            }
            Leave::Refused => self.say(Err(refusal())),
            Leave::Unasked => {}
        }
    }
}
thread_local! {
    /// On the main thread, where the manager has to be made and heard.
    static KEPT: RefCell<Option<(Retained<CLLocationManager>, Retained<Watcher>)>> = const { RefCell::new(None) };
}
fn refusal() -> String { t!("El usuario no deja que Bruh sepa dónde está el Mac. Se cambia en Ajustes del Sistema, Privacidad y seguridad, Localización.").into() }
fn leave_of(status: Status) -> Leave {
    match status { Status::NotDetermined => Leave::Unasked, Status::Denied | Status::Restricted => Leave::Refused, _ => Leave::Given }
}
fn with<T>(what: impl FnOnce(&CLLocationManager, &Watcher) -> T) -> T {
    KEPT.with(|kept| {
        let (manager, watcher) = kept.borrow_mut().get_or_insert_with(|| unsafe {
            let (manager, watcher) = (CLLocationManager::new(), Watcher::new());
            // A street is enough, and it comes much sooner than the best.
            manager.setDesiredAccuracy(kCLLocationAccuracyHundredMeters);
            manager.setDelegate(Some(ProtocolObject::from_ref(&*watcher)));
            (manager, watcher)
        }).clone();
        what(&manager, &watcher)
    })
}
/// An app that does not explain what for is never asked about, and would wait for nothing.
fn explained() -> bool { NSBundle::mainBundle().objectForInfoDictionaryKey(ns_string!("NSLocationUsageDescription")).is_some() }

/// What the user has said until now. From the main thread; from any other, that it has not been asked.
pub fn leave() -> Leave { if MainThreadMarker::new().is_none() || !explained() { return Leave::Unasked } with(|m, _| leave_of(unsafe { m.authorizationStatus() })) }
/// Shows the question of macOS, from the settings.
pub fn request() { if MainThreadMarker::new().is_some() && explained() { with(|m, _| unsafe { m.requestWhenInUseAuthorization() }) } }

/// Where the Mac is now. It waits for the user the first time, so it is called away from the window.
pub fn now() -> Done<Here> {
    if MainThreadMarker::new().is_some() { return Err(t!("La ubicación no puede pedirse en el hilo de la ventana.").into()); }
    if !explained() { return Err(t!("Esta copia de Bruh no puede pedir la ubicación.").into()); }
    let (tell, told) = mpsc::channel();
    DispatchQueue::main().exec_async(move || with(|manager, watcher| {
        *watcher.ivars().borrow_mut() = Some(Waiting { tell, asked: false });
        match leave_of(unsafe { manager.authorizationStatus() }) {
            Leave::Unasked => unsafe { manager.requestWhenInUseAuthorization() },
            _ => watcher.go(manager),
        }
    }));
    let (lat, lon, accuracy) = told.recv_timeout(Duration::from_secs(45)).map_err(|_| t!("El Mac tardó demasiado en saber dónde está, o el permiso sigue sin respuesta.").to_owned())??;
    Ok(Here { lat, lon, accuracy, address: address(lat, lon) })
}

/// The street and the district of a point, in the words of the maps.
pub fn address(lat: f64, lon: f64) -> Option<String> {
    if MainThreadMarker::new().is_some() { return None; }
    let (tell, told) = mpsc::channel::<Option<String>>();
    DispatchQueue::main().exec_async(move || unsafe {
        #[allow(deprecated)]
        let coder = CLGeocoder::new();
        let held = coder.clone();
        let done = RcBlock::new(move |all: *mut NSArray<CLPlacemark>, _: *mut NSError| {
            let _ = &held;
            let _ = tell.send(all.as_ref().and_then(|a| a.firstObject()).and_then(|p| worded(&p)));
        });
        #[allow(deprecated)]
        coder.reverseGeocodeLocation_completionHandler(&CLLocation::initWithLatitude_longitude(CLLocation::alloc(), lat, lon), RcBlock::as_ptr(&done));
    });
    told.recv_timeout(Duration::from_secs(8)).ok().flatten()
}
fn worded(p: &CLPlacemark) -> Option<String> {
    let all = unsafe { [p.name(), p.subLocality(), p.locality(), p.administrativeArea(), p.country()] };
    let mut said: Vec<String> = vec![];
    for part in all.into_iter().flatten().map(|t| t.to_string()) { if !part.is_empty() && !said.contains(&part) { said.push(part); } }
    (!said.is_empty()).then(|| said.join(", "))
}
