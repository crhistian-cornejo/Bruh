use std::{collections::BTreeSet, mem::ManuallyDrop, sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc}, thread::JoinHandle, time::Duration};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
        Media::Audio::*,
        System::{
            Com::{BLOB, CLSCTX_ALL, CoCreateInstance, StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0}},
            Threading::{CreateEventW, WaitForSingleObject},
            Variant::VT_BLOB,
        },
    },
    core::{HRESULT, IUnknown, Interface, Ref, Result, implement},
};

use super::{Process, enter, processes};
use crate::{Done, capture::{Capture, Ear}, music::WebPlayer, rhythm::{Bands, Studio}};

const RATE: u32 = 48_000;

/// The sessions of sound of the device that plays, with the process of each one.
pub fn sessions() -> Vec<(u32, bool, IAudioSessionControl2)> {
    enter();
    let read = || -> Result<Vec<_>> {
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let manager: IAudioSessionManager2 = devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let list = manager.GetSessionEnumerator()?;
            Ok((0..list.GetCount()?).filter_map(|i| {
                let session = list.GetSession(i).ok()?;
                let control: IAudioSessionControl2 = session.cast().ok()?;
                Some((control.GetProcessId().ok()?, session.GetState().ok()? == AudioSessionStateActive, control))
            }).collect())
        }
    };
    read().unwrap_or_default()
}
/// The programs that send sound now, by name.
pub fn sounding() -> Vec<String> {
    let active: BTreeSet<u32> = sessions().into_iter().filter(|s| s.1).map(|s| s.0).collect();
    if active.is_empty() { return vec![] }
    processes().into_iter().filter(|p| active.contains(&p.id)).map(|p| p.name).collect()
}

/// Whether the name of a program is the one of an app. Ableton carries its edition: «Ableton Live 12 Suite.exe».
fn is(name: &str, app: &str, browser: &str) -> bool {
    match app {
        Studio::NAME => name.starts_with("ableton live"),
        "Spotify" => name == "spotify.exe",
        WebPlayer::NAME => !browser.is_empty() && name.eq_ignore_ascii_case(browser),
        _ => name == "applemusic.exe",
    }
}
/// The first process of each app: the ones it opens are its children, and the capture takes them along.
fn roots(list: &[Process], good: impl Fn(&str) -> bool) -> Vec<u32> {
    let mine: BTreeSet<u32> = list.iter().filter(|p| good(&p.name)).map(|p| p.id).collect();
    list.iter().filter(|p| mine.contains(&p.id) && (p.parent == p.id || !mine.contains(&p.parent))).map(|p| p.id).collect()
}
/// Whether a process is another one or comes from it.
fn within(list: &[Process], mut id: u32, root: u32) -> bool {
    for _ in 0..32 {
        if id == root { return true }
        let Some(row) = list.iter().find(|p| p.id == id && p.parent != id) else { return false };
        id = row.parent;
    }
    false
}

#[derive(Default)]
pub struct Tap;
impl Ear for Tap {
    fn sources(&self, app: &str, browser: &str) -> Vec<u32> { roots(&processes(), |name| is(name, app, browser)) }
    /// Windows listens to one program with its children at a time: the one that sounds, when there are several.
    fn listen(&self, sources: &[u32]) -> Done<Capture> {
        let one = match sources {
            [] => None,
            [one] => Some(*one),
            many => {
                let (list, active) = (processes(), sessions());
                many.iter().find(|root| active.iter().any(|(id, on, _)| *on && within(&list, *id, **root))).or(many.first()).copied()
            }
        };
        let bands = Arc::new(Bands::new(RATE as f64));
        let line = Line::open(one, bands.clone()).map_err(|e| format!("error {:#X}", e.code().0))?;
        Ok(Capture::new(bands, line))
    }
}

/// The thread that listens, until it is dropped.
struct Line { stop: Arc<AtomicBool>, thread: Option<JoinHandle<()>> }
impl Line {
    fn open(source: Option<u32>, bands: Arc<Bands>) -> Result<Self> {
        let (line, answer) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let end = stop.clone();
        let thread = std::thread::Builder::new().name("bruh-ritmo".into()).spawn(move || {
            enter();
            match Pipe::open(source) {
                Ok(pipe) => { let _ = line.send(Ok(())); pipe.run(&bands, &end) }
                Err(e) => { let _ = line.send(Err(e)); }
            }
        }).map_err(|_| windows::core::Error::from(HRESULT(-1)))?;
        let me = Self { stop, thread: Some(thread) };
        answer.recv_timeout(Duration::from_secs(10)).unwrap_or_else(|_| Err(HRESULT(-1).into()))?;
        Ok(me)
    }
}
impl Drop for Line {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() { let _ = thread.join(); }
    }
}

/// What the system plays, on its way to the measure. It lives in its thread.
struct Pipe { client: IAudioClient, capture: IAudioCaptureClient, ready: HANDLE, channels: usize }
impl Pipe {
    /// One program, or everything but Bruh: his own sounds and his voice are not music to dance to. Before Windows 10 2004 there is
    /// no way to choose, so the whole computer is heard, and only when nobody asked for one program.
    fn open(source: Option<u32>) -> Result<Self> {
        let chosen = chosen(source).and_then(Self::start);
        if source.is_some() { chosen } else { chosen.or_else(|_| Self::start(everything()?)) }
    }
    fn start(client: IAudioClient) -> Result<Self> {
        unsafe {
            let format = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
            let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 200_000, 0, &format, None)?;
            let ready = CreateEventW(None, false, false, None)?;
            // From here on it is closed by its own drop.
            let capture = client.SetEventHandle(ready).and_then(|()| client.GetService()).inspect_err(|_| { let _ = CloseHandle(ready); })?;
            let me = Self { client, capture, ready, channels: 2 };
            me.client.Start()?;
            Ok(me)
        }
    }
    fn run(&self, bands: &Bands, stop: &AtomicBool) {
        // A tenth of a second of silence, for when nobody plays and Windows says nothing.
        let nothing = vec![0f32; RATE as usize / 10 * self.channels];
        while !stop.load(Ordering::Relaxed) {
            if unsafe { WaitForSingleObject(self.ready, 100) } != WAIT_OBJECT_0 { bands.process(&nothing, self.channels, None); continue }
            // The device went away: silence until whoever asked opens another.
            if self.drain(bands).is_err() { std::thread::sleep(Duration::from_millis(100)) }
        }
    }
    fn drain(&self, bands: &Bands) -> Result<()> {
        unsafe {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let size = frames as usize * self.channels;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() { bands.process(&vec![0.0; size], self.channels, None) }
                else { bands.process(std::slice::from_raw_parts(data.cast::<f32>(), size), self.channels, None) }
                self.capture.ReleaseBuffer(frames)?;
            }
        }
        Ok(())
    }
}
impl Drop for Pipe { fn drop(&mut self) { unsafe { let _ = self.client.Stop(); let _ = CloseHandle(self.ready); } } }

/// The whole computer, by the device that plays.
fn everything() -> Result<IAudioClient> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(mpsc::Sender<()>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> { let _ = self.0.send(()); Ok(()) }
}

/// The sound of one program and its children, or of everybody else but this one.
fn chosen(source: Option<u32>) -> Result<IAudioClient> {
    let mode = if source.is_some() { PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE } else { PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE };
    let mut asked = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: source.unwrap_or_else(std::process::id), ProcessLoopbackMode: mode },
        },
    };
    let blob = BLOB { cbSize: size_of_val(&asked) as u32, pBlobData: (&raw mut asked).cast() };
    // It points to something of this function, so the system must not free it.
    let words = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 { Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 { vt: VT_BLOB, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: PROPVARIANT_0_0_0 { blob } }) },
    });
    let (line, answer) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Ready(line).into();
    unsafe {
        let work = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*words), &handler)?;
        // Only its own answer ends the wait: the words above must live until then.
        let _ = answer.recv();
        let (mut code, mut client) = (HRESULT(0), None::<IUnknown>);
        work.GetActivateResult(&mut code, &mut client)?;
        code.ok()?;
        client.ok_or_else(|| windows::core::Error::from(HRESULT(-1)))?.cast()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: u32, parent: u32, name: &str) -> Process { Process { id, parent, name: name.into() } }
    #[test]
    fn who_is_who() {
        let list = [row(1, 0, "explorer.exe"), row(10, 1, "spotify.exe"), row(11, 10, "spotify.exe"), row(12, 11, "spotify.exe"), row(20, 1, "msedge.exe"), row(30, 1, "ableton live 12 suite.exe")];
        let of = |app, browser| roots(&list, |name| is(name, app, browser));
        assert_eq!((of("Spotify", ""), of(WebPlayer::NAME, "msedge.exe"), of(Studio::NAME, "")), (vec![10], vec![20], vec![30]));
        assert!(of(WebPlayer::NAME, "").is_empty() && of("Music", "").is_empty());
        assert!(within(&list, 12, 10) && !within(&list, 20, 10));
    }
}
