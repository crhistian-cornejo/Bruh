use crate::microphone::{Choice, Microphone, better};
use objc2_audio_toolbox::{AudioUnitSetProperty, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global};
use objc2_avf_audio::AVAudioEngine;
use objc2_core_audio::*;
use objc2_core_foundation::{CFRetained, CFString};
use std::ffi::c_void;
use std::ptr::{NonNull, null};

const SYSTEM: AudioObjectID = kAudioObjectSystemObject as AudioObjectID;
/// The jack of the built-in output, when something is plugged into it: «hdpn».
const JACK: u32 = 0x6864_706E;

fn address(selector: AudioObjectPropertySelector, scope: AudioObjectPropertyScope) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress { mSelector: selector, mScope: scope, mElement: kAudioObjectPropertyElementMain }
}
fn size(id: AudioObjectID, selector: AudioObjectPropertySelector, scope: AudioObjectPropertyScope) -> usize {
    let (mut address, mut size) = (address(selector, scope), 0u32);
    let how = unsafe { AudioObjectGetPropertyDataSize(id, NonNull::from(&mut address), 0, null(), NonNull::from(&mut size)) };
    if how == 0 { size as usize } else { 0 }
}
/// A row of plain values. `T` must be what Core Audio writes for that property.
unsafe fn list<T: Copy + Default>(id: AudioObjectID, selector: AudioObjectPropertySelector, scope: AudioObjectPropertyScope) -> Vec<T> {
    let mut row = vec![T::default(); size(id, selector, scope) / size_of::<T>()];
    if row.is_empty() {
        return row;
    }
    let (mut address, mut bytes) = (address(selector, scope), (row.len() * size_of::<T>()) as u32);
    let how = unsafe {
        AudioObjectGetPropertyData(
            id,
            NonNull::from(&mut address),
            0,
            null(),
            NonNull::from(&mut bytes),
            NonNull::new_unchecked(row.as_mut_ptr().cast::<c_void>()),
        )
    };
    row.truncate(if how == 0 { bytes as usize / size_of::<T>() } else { 0 });
    row
}
fn number(id: AudioObjectID, selector: AudioObjectPropertySelector, scope: AudioObjectPropertyScope) -> u32 {
    unsafe { list::<u32>(id, selector, scope) }.first().copied().unwrap_or(0)
}
fn words(id: AudioObjectID, selector: AudioObjectPropertySelector) -> String {
    let text = unsafe { list::<usize>(id, selector, kAudioObjectPropertyScopeGlobal) }.first().copied().unwrap_or(0);
    // Core Audio hands over the string, so it is ours to release.
    NonNull::new(text as *mut CFString).map(|text| unsafe { CFRetained::from_raw(text) }.to_string()).unwrap_or_default()
}
fn wireless(id: AudioDeviceID) -> bool {
    [kAudioDeviceTransportTypeBluetooth, kAudioDeviceTransportTypeBluetoothLE].contains(&transport(id))
}
fn transport(id: AudioDeviceID) -> u32 {
    number(id, kAudioDevicePropertyTransportType, kAudioObjectPropertyScopeGlobal)
}

/// The microphones that there are.
pub fn microphones() -> Vec<Microphone> {
    all().into_iter().map(|one| one.1).collect()
}
fn all() -> Vec<(AudioDeviceID, Microphone)> {
    let chosen = number(SYSTEM, kAudioHardwarePropertyDefaultInputDevice, kAudioObjectPropertyScopeGlobal);
    let ids = unsafe { list::<AudioDeviceID>(SYSTEM, kAudioHardwarePropertyDevices, kAudioObjectPropertyScopeGlobal) };
    let ears = ids.into_iter().filter(|id| size(*id, kAudioDevicePropertyStreams, kAudioDevicePropertyScopeInput) > 0);
    ears.map(|id| {
        let one = Microphone {
            id: words(id, kAudioDevicePropertyDeviceUID),
            name: words(id, kAudioObjectPropertyName),
            chosen: id == chosen,
            wireless: wireless(id),
            built_in: transport(id) == kAudioDeviceTransportTypeBuiltIn,
        };
        (id, one)
    })
    .collect()
}
/// The sound goes to headphones, so Bruh's voice cannot come back through the microphone.
pub fn headphones() -> bool {
    let out = number(SYSTEM, kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal);
    wireless(out)
        || transport(out) == kAudioDeviceTransportTypeBuiltIn && number(out, kAudioDevicePropertyDataSource, kAudioDevicePropertyScopeOutput) == JACK
}
/// Puts the computer's own microphone when the one chosen would spoil the headphones. Before the engine starts.
pub(super) fn choose(engine: &AVAudioEngine, choice: Choice) {
    let all = all();
    let rows: Vec<Microphone> = all.iter().map(|one| one.1.clone()).collect();
    let Some(own) = better(choice, &rows) else { return };
    let Some(id) = all.iter().find(|one| one.1 == *own).map(|one| one.0) else { return };
    unsafe {
        let unit = engine.inputNode().audioUnit();
        AudioUnitSetProperty(
            unit,
            kAudioOutputUnitProperty_CurrentDevice,
            kAudioUnitScope_Global,
            0,
            (&raw const id).cast(),
            size_of::<AudioDeviceID>() as u32,
        );
    }
}
