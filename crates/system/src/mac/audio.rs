use std::{collections::BTreeMap, ffi::{CStr, c_void}, ptr::{NonNull, null}, sync::{Arc, Mutex}};

use block2::RcBlock;
use dispatch2::{DispatchQoS, DispatchQueue, DispatchQueueAttr, DispatchRetained};
use objc2::{AnyThread, Message, rc::Retained, runtime::AnyObject};
use objc2_core_audio::*;
use objc2_core_audio_types::{AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp, kAudioFormatFlagIsFloat};
use objc2_core_foundation::CFDictionary;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSUUID, ns_string};

use crate::{Done, capture::{Capture, Ear}, rhythm::{Bands, Studio}};

const SYSTEM: AudioObjectID = kAudioObjectSystemObject as AudioObjectID;
fn address(selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress { mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain }
}
/// A property of a fixed size.
fn get<T: Copy>(id: AudioObjectID, selector: AudioObjectPropertySelector, mut value: T) -> Option<T> {
    let (mut key, mut size) = (address(selector), size_of::<T>() as u32);
    let code = unsafe { AudioObjectGetPropertyData(id, NonNull::from(&mut key), 0, null(), NonNull::from(&mut size), NonNull::from(&mut value).cast()) };
    (code == 0).then_some(value)
}
/// The programs that use the sound.
fn processes() -> Vec<AudioObjectID> {
    let (mut key, mut size) = (address(kAudioHardwarePropertyProcessObjectList), 0u32);
    unsafe {
        if AudioObjectGetPropertyDataSize(SYSTEM, NonNull::from(&mut key), 0, null(), NonNull::from(&mut size)) != 0 || size == 0 { return vec![] }
        let mut ids = vec![0 as AudioObjectID; size as usize / size_of::<AudioObjectID>()];
        let Some(first) = NonNull::new(ids.as_mut_ptr()) else { return vec![] };
        if AudioObjectGetPropertyData(SYSTEM, NonNull::from(&mut key), 0, null(), NonNull::from(&mut size), first.cast()) != 0 { return vec![] }
        ids.truncate(size as usize / size_of::<AudioObjectID>());
        ids
    }
}
fn bundle(id: AudioObjectID) -> Option<String> {
    // The name comes with its own count, so it is let go here.
    let raw = get::<*mut NSString>(id, kAudioProcessPropertyBundleID, std::ptr::null_mut())?;
    unsafe { Retained::from_raw(raw) }.map(|s| s.to_string())
}
/// The identifiers of the programs that send sound now. Slow enough to keep off the main thread.
pub fn sounding() -> Vec<String> { processes().into_iter().filter(|id| get(*id, kAudioProcessPropertyIsRunningOutput, 0u32).is_some_and(|on| on != 0)).filter_map(bundle).collect() }

type Directory = Arc<Mutex<BTreeMap<AudioObjectID, String>>>;
/// The names already known are not asked again.
fn survey(known: &BTreeMap<AudioObjectID, String>) -> BTreeMap<AudioObjectID, String> {
    processes().into_iter().map(|id| (id, known.get(&id).filter(|n| !n.is_empty()).cloned().or_else(|| bundle(id)).unwrap_or_default())).collect()
}

pub struct Tap { queue: DispatchRetained<DispatchQueue>, directory: std::sync::OnceLock<Directory> }
impl Default for Tap {
    fn default() -> Self {
        let class = DispatchQueueAttr::with_qos_class(None, DispatchQoS::UserInteractive, 0);
        Self { queue: DispatchQueue::new("pe.corx.bruhnative.audio", Some(&class)), directory: Default::default() }
    }
}
impl Ear for Tap {
    fn sources(&self, app: &str, browser: &str) -> Vec<u32> {
        // The list is read once and again only when the system says it changed.
        let directory = self.directory.get_or_init(|| {
            let directory: Directory = Arc::new(Mutex::new(survey(&BTreeMap::new())));
            let kept = directory.clone();
            let changed = RcBlock::new(move |_: u32, _: NonNull<AudioObjectPropertyAddress>| {
                let known = kept.lock().unwrap().clone();
                let found = survey(&known);
                *kept.lock().unwrap() = found;
            });
            let mut key = address(kAudioHardwarePropertyProcessObjectList);
            unsafe { AudioObjectAddPropertyListenerBlock(SYSTEM, NonNull::from(&mut key), Some(&DispatchQueue::new("pe.corx.bruhnative.sources", None)), RcBlock::as_ptr(&changed)) };
            directory
        });
        let target = match app { Studio::NAME => "com.ableton.live", "Spotify" => "com.spotify.client", crate::music::WebPlayer::NAME => browser, _ => "com.apple.Music" };
        if target.is_empty() { return vec![] }
        directory.lock().unwrap().iter().filter(|(_, name)| *name == target || name.strip_prefix(target).is_some_and(|rest| rest.starts_with('.'))).map(|(id, _)| *id).collect()
    }
    fn listen(&self, sources: &[u32]) -> Done<Capture> {
        let mut line = Line::default();
        let bands = line.open(sources, &self.queue).map_err(|code| if code == NOT_FLOAT { "formato desconocido".into() } else { format!("error {code}") })?;
        Ok(Capture::new(bands, line))
    }
}

const NOT_FLOAT: i32 = i32::MIN;
fn check(code: i32) -> Result<(), i32> { if code == 0 { Ok(()) } else { Err(code) } }

/// What to hear: some programs, or everybody but Bruh, whose own sounds and voice are not music to dance to.
unsafe fn spec(sources: &[u32]) -> Retained<CATapDescription> {
    let list = |ids: &[u32]| NSArray::from_retained_slice(&ids.iter().map(|id| NSNumber::new_u32(*id)).collect::<Vec<_>>());
    unsafe {
        let spec = if sources.is_empty() {
            let mut own = std::process::id() as i32;
            let (mut key, mut id, mut size) = (address(kAudioHardwarePropertyTranslatePIDToProcessObject), 0 as AudioObjectID, size_of::<AudioObjectID>() as u32);
            let code = AudioObjectGetPropertyData(SYSTEM, NonNull::from(&mut key), size_of::<i32>() as u32, (&raw mut own).cast::<c_void>(), NonNull::from(&mut size), NonNull::from(&mut id).cast());
            CATapDescription::initStereoGlobalTapButExcludeProcesses(CATapDescription::alloc(), &list(if code == 0 && id != 0 { std::slice::from_ref(&id) } else { &[] }))
        } else { CATapDescription::initStereoMixdownOfProcesses(CATapDescription::alloc(), &list(sources)) };
        spec.setName(ns_string!("Bruh · Ritmo"));
        spec.setPrivate(true);
        spec.setMuteBehavior(CATapMuteBehavior::Unmuted);
        spec
    }
}
/// The device that only exists to read that tap, and that nobody else sees.
fn config(tap: &NSString) -> Retained<NSDictionary<NSString, AnyObject>> {
    let key = |name: &CStr| NSString::from_str(name.to_str().unwrap_or(""));
    let object = |x: &AnyObject| x.retain();
    let yes = NSNumber::new_bool(true);
    let tap = NSDictionary::<NSString, AnyObject>::from_retained_objects(&[&*key(kAudioSubTapUIDKey), &*key(kAudioSubTapDriftCompensationKey)], &[object(tap), object(&yes)]);
    NSDictionary::from_retained_objects(
        &[&*key(kAudioAggregateDeviceNameKey), &*key(kAudioAggregateDeviceUIDKey), &*key(kAudioAggregateDeviceIsPrivateKey), &*key(kAudioAggregateDeviceTapAutoStartKey), &*key(kAudioAggregateDeviceTapListKey)],
        &[object(ns_string!("Bruh · Nivel de salida")), object(&NSUUID::new().UUIDString()), object(&yes), object(&yes), object(&NSArray::from_retained_slice(&[tap]))],
    )
}

/// What was opened to listen. It is closed in the opposite order.
#[derive(Default)]
struct Line { tap: AudioObjectID, device: AudioObjectID, io: AudioDeviceIOProcID }
impl Line {
    fn open(&mut self, sources: &[u32], queue: &DispatchQueue) -> Result<Arc<Bands>, i32> {
        unsafe {
            let spec = spec(sources);
            check(AudioHardwareCreateProcessTap(Some(&spec), &mut self.tap))?;

            let config = config(&spec.UUID().UUIDString());
            // Both are the same object for the system.
            let config = &*Retained::as_ptr(&config).cast::<CFDictionary>();
            check(AudioHardwareCreateAggregateDevice(config, NonNull::from(&mut self.device)))?;

            let format: AudioStreamBasicDescription = get(self.tap, kAudioTapPropertyFormat, std::mem::zeroed()).ok_or(NOT_FLOAT)?;
            if format.mSampleRate <= 0.0 || format.mBitsPerChannel != 32 || format.mFormatFlags & kAudioFormatFlagIsFloat == 0 { return Err(NOT_FLOAT) }
            let bands = Arc::new(Bands::new(format.mSampleRate));
            // Twice the usual buffer halves how often the Mac has to wake up for this.
            let (mut frames, mut key) = (1024u32, address(kAudioDevicePropertyBufferFrameSize));
            AudioObjectSetPropertyData(self.device, NonNull::from(&mut key), 0, null(), size_of::<u32>() as u32, NonNull::from(&mut frames).cast());
            let meter = bands.clone();
            let block = RcBlock::new(move |_: NonNull<AudioTimeStamp>, input: NonNull<AudioBufferList>, _: NonNull<AudioTimeStamp>, _: NonNull<AudioBufferList>, _: NonNull<AudioTimeStamp>| hear(&meter, input.as_ref()));
            check(AudioDeviceCreateIOProcIDWithBlock(NonNull::from(&mut self.io), self.device, Some(queue), RcBlock::as_ptr(&block)))?;
            check(AudioDeviceStart(self.device, self.io))?;
            Ok(bands)
        }
    }
}
// SAFETY: they are numbers of the system, and only the one that keeps it lets them go.
unsafe impl Send for Line {}
impl Drop for Line {
    fn drop(&mut self) {
        unsafe {
            if self.io.is_some() { AudioDeviceStop(self.device, self.io); AudioDeviceDestroyIOProcID(self.device, self.io); }
            if self.device != 0 { AudioHardwareDestroyAggregateDevice(self.device); }
            if self.tap != 0 { AudioHardwareDestroyProcessTap(self.tap); }
        }
    }
}
/// The two channels together, or each one in its own buffer.
unsafe fn hear(meter: &Bands, input: &AudioBufferList) {
    let buffers = unsafe { std::slice::from_raw_parts(input.mBuffers.as_ptr(), input.mNumberBuffers as usize) };
    let samples = |i: usize| buffers.get(i).filter(|b| !b.mData.is_null()).map(|b| unsafe { std::slice::from_raw_parts(b.mData.cast::<f32>(), b.mDataByteSize as usize / 4) });
    let Some(first) = samples(0) else { return };
    meter.process(first, buffers[0].mNumberChannels.max(1) as usize, samples(1).filter(|s| s.len() >= first.len()));
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Only what would be asked: nothing is opened, so nobody's sound is heard.
    #[test]
    fn what_would_be_asked() {
        unsafe {
            let (all, one) = (spec(&[]), spec(&[7]));
            assert!(all.isPrivate() && all.isExclusive() && !one.isExclusive() && one.processes().count() == 1);
            let config = config(&one.UUID().UUIDString());
            assert_eq!((config.count(), config.objectForKey(ns_string!("private")).is_some(), config.objectForKey(ns_string!("taps")).is_some()), (5, true, true));
        }
        // Who uses the sound can be asked without hearing it.
        let tap = Tap::default();
        tap.sources("Spotify", "");
        sounding();
        assert!(tap.sources(crate::music::WebPlayer::NAME, "").is_empty());
    }
    #[test]
    fn two_shapes_of_the_same_sound() {
        use objc2_core_audio_types::AudioBuffer;
        let bands = Bands::new(48_000.0);
        let mut sound: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.02).sin() * 0.5).collect();
        let list = AudioBufferList { mNumberBuffers: 1, mBuffers: [AudioBuffer { mNumberChannels: 2, mDataByteSize: 8192, mData: sound.as_mut_ptr().cast() }] };
        for _ in 0..4 { unsafe { hear(&bands, &list) } }
        assert!(bands.snapshot().level > 0.1);
        unsafe { hear(&bands, &AudioBufferList { mNumberBuffers: 0, mBuffers: list.mBuffers }) }
    }
}
