//! What macOS brings: AVFoundation for the call, Speech for dictation and its voices for reading aloud. The same as the Swift app.
pub mod audio;
pub mod devices;
pub mod note;
pub mod speech;

use block2::RcBlock;
use objc2::exception::catch;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{Bool, NSObjectProtocol};
use objc2::{msg_send, sel};
use objc2_avf_audio::AVAudioApplicationRecordPermission as Permission;
use objc2_avf_audio::*;
use objc2_foundation::{NSBundle, NSError, NSString};
use std::panic::AssertUnwindSafe;
use std::ptr::NonNull;
use std::sync::Mutex;

/// AVFoundation throws when a device leaves at the wrong moment. Here that is one more error.
/// These threads live as long as the app, so what the system lends has to be given back each time.
fn guarded<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    autoreleasepool(|_| catch(AssertUnwindSafe(work)))
        .unwrap_or_else(|thrown| Err(thrown.map_or(t!("Micrófono no disponible.").into(), |e| e.to_string())))
}
/// macOS closes an app that asks for something its Info.plist does not explain.
fn explained(key: &str) -> Result<(), String> {
    let told = NSBundle::mainBundle().objectForInfoDictionaryKey(&NSString::from_str(key)).is_some();
    if told { Ok(()) } else { Err(tf!("Falta {key} en el Info.plist de la app.", key = key)) }
}

/// A block may be called many times, and this only once.
fn once<T: 'static>(done: Box<dyn FnOnce(T) + Send>) -> impl Fn(T) + Clone + 'static {
    let done = std::sync::Arc::new(Mutex::new(Some(done)));
    move |value| {
        let done = done.lock().unwrap().take();
        if let Some(done) = done {
            done(value);
        }
    }
}

/// Asks for the microphone the first time. macOS shows its dialog.
fn allow_microphone(done: Box<dyn FnOnce(Result<(), String>) + Send>) {
    let granted = |on: bool| if on { Ok(()) } else { Err(t!("Autoriza el micrófono en Ajustes → Permisos.").to_owned()) };
    let now = unsafe { AVAudioApplication::sharedInstance().recordPermission() };
    if now != Permission::Undetermined {
        return done(granted(now == Permission::Granted));
    }
    if let Err(why) = explained("NSMicrophoneUsageDescription") {
        return done(Err(why));
    }
    let done = once(done);
    let block = block2::RcBlock::new(move |on: objc2::runtime::Bool| done(granted(on.as_bool())));
    unsafe { AVAudioApplication::requestRecordPermissionWithCompletionHandler(&block) };
}

/// Listens to what leaves a node. macOS 27 says what went wrong instead of throwing.
fn tap(node: &AVAudioNode, size: u32, format: &AVAudioFormat, take: impl Fn(&AVAudioPCMBuffer) + 'static) -> Result<(), String> {
    let block = RcBlock::new(move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| take(unsafe { buffer.as_ref() }));
    unsafe {
        if !node.respondsToSelector(sel!(installTapOnBus:bufferSize:format:error:block:)) {
            #[allow(deprecated)]
            node.installTapOnBus_bufferSize_format_block(0, size, Some(format), RcBlock::as_ptr(&block));
            return Ok(());
        }
        let mut error: Option<Retained<NSError>> = None;
        let done: Bool = msg_send![node, installTapOnBus: 0usize, bufferSize: size, format: format, error: &mut error, block: &*block];
        if done.as_bool() { Ok(()) } else { Err(error.map_or(t!("Micrófono no disponible.").into(), |e| e.localizedDescription().to_string())) }
    }
}
