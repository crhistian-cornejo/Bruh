//! The same film with what Windows brings: a `MediaComposition` cuts, mutes, lays the music and writes the MP4, and a
//! `MediaPlayer` plays it. It has no fades between clips, and the interface says so.
use super::*;
use bruh_core::board::film as math;
use std::{path::Path, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}, mpsc}, time::Duration};
use windows_future::{AsyncOperationProgressHandler, AsyncStatus};
use windows::{
    Foundation::TimeSpan,
    Media::{Core::MediaSource, Editing::{BackgroundAudioTrack, MediaClip, MediaComposition, MediaTrimmingPreference, VideoFramePrecision}, MediaProperties::{MediaEncodingProfile, VideoEncodingQuality}, Playback::{MediaPlaybackState, MediaPlayer}, Transcoding::TranscodeFailureReason},
    Storage::{CreationCollisionOption, StorageFile, StorageFolder, Streams::DataReader},
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
    core::HSTRING,
};

pub const FADES: bool = false;

fn ticks(s: f64) -> TimeSpan { TimeSpan { Duration: (s.max(0.0) * 1e7) as i64 } }
fn seconds(t: TimeSpan) -> f64 { t.Duration as f64 / 1e7 }
/// A thread that was not prepared cannot ask for anything. Asked twice, it does nothing.
fn ready() { let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }; }
fn file(path: &Path) -> windows::core::Result<StorageFile> { StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join() }
fn clip(path: &Path, still: Option<f64>) -> windows::core::Result<MediaClip> {
    let file = file(path)?;
    match still { Some(long) => MediaClip::CreateFromImageFileAsync(&file, ticks(long))?.join(), None => MediaClip::CreateFromFileAsync(&file)?.join() }
}
pub fn length(path: &Path) -> Option<f64> { ready(); Some(seconds(clip(path, None).ok()?.OriginalDuration().ok()?)).filter(|s| *s > 0.0) }

pub struct Cut { pub spans: Vec<Span>, pub length: f64, frame: (f64, f64), film: MediaComposition }
// A composition is an agile object: it is only read once built.
unsafe impl Send for Cut {}
unsafe impl Sync for Cut {}

impl Cut {
    pub fn new(job: &Job) -> Result<Cut, String> {
        ready();
        if job.takes.is_empty() { return Err(bruh_lang::tr(NOTHING).into()); }
        let fail = |e: windows::core::Error| tf!("No se pudo preparar el montaje: {}", e.message());
        let film = MediaComposition::new().map_err(fail)?;
        let mut lengths = vec![];
        let mut tallest: f64 = 0.0;
        for take in &job.takes {
            let still = take.still.then(|| take.to.unwrap_or(bruh_core::board::STILL).max(0.4));
            let one = clip(&take.path, still).map_err(|_| unread(&take.path))?;
            let long = match still {
                Some(long) => long,
                None => {
                    let whole = seconds(one.OriginalDuration().map_err(fail)?);
                    let from = take.from.max(0.0).min((whole - 0.2).max(0.0));
                    let to = take.to.unwrap_or(whole).min(whole).max(from + 0.2);
                    one.SetTrimTimeFromStart(ticks(from)).map_err(fail)?;
                    one.SetTrimTimeFromEnd(ticks(whole - to)).map_err(fail)?;
                    if take.mute { one.SetVolume(0.0).map_err(fail)?; }
                    tallest = tallest.max(one.GetVideoEncodingProperties().and_then(|p| p.Height()).map_or(0.0, f64::from));
                    to - from
                }
            };
            film.Clips().and_then(|all| all.Append(&one)).map_err(fail)?;
            lengths.push((take.id.clone(), long, 0.0));
        }
        let spans = math::spans(&lengths);
        let length = math::length(&spans);
        if let Some(music) = &job.music {
            let song = file(music).map_err(|_| unread(music))?;
            let mut at = 0.0;
            while at < length - 0.05 {
                let track = BackgroundAudioTrack::CreateFromFileAsync(&song).and_then(|a| a.join()).map_err(|_| unread(music))?;
                let whole = seconds(track.OriginalDuration().map_err(fail)?);
                if whole <= 0.5 { break; }
                track.SetDelay(ticks(at)).map_err(fail)?;
                track.SetTrimTimeFromEnd(ticks(whole - (length - at))).map_err(fail)?;
                track.SetVolume(job.loud).map_err(fail)?;
                film.BackgroundAudioTracks().and_then(|all| all.Append(&track)).map_err(fail)?;
                at += whole;
            }
        }
        Ok(Cut { spans, length, frame: math::size(&job.ratio, tallest), film })
    }

    pub fn export(&self, to: &Path, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
        ready();
        let fail = |e: windows::core::Error| tf!("No se pudo exportar: {}", e.message());
        // Made beside it and moved at the end: a cancel or a failure leaves what there was.
        let part = to.with_extension("parte.mp4");
        let folder = part.parent().ok_or(t!("No se pudo guardar."))?;
        let folder = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(folder.as_os_str())).and_then(|f| f.join()).map_err(fail)?;
        let target = folder.CreateFileAsync(&HSTRING::from(part.file_name().ok_or(t!("No se pudo guardar."))?), CreationCollisionOption::ReplaceExisting).and_then(|f| f.join()).map_err(fail)?;
        let profile = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD1080p).map_err(fail)?;
        profile.Video().and_then(|v| { v.SetWidth(self.frame.0 as u32)?; v.SetHeight(self.frame.1 as u32) }).map_err(fail)?;
        let work = self.film.RenderToFileWithProfileAsync(&target, MediaTrimmingPreference::Precise, &profile).map_err(fail)?;
        let done = Arc::new(Mutex::new(0.0));
        let told = done.clone();
        work.SetProgress(&AsyncOperationProgressHandler::new(move |_, p: windows::core::Ref<f64>| { *told.lock().unwrap() = *p; Ok(()) })).map_err(fail)?;
        let drop_part = || { let _ = std::fs::remove_file(&part); };
        loop {
            std::thread::sleep(Duration::from_millis(100));
            if cancel.load(Ordering::Relaxed) { let _ = work.Cancel(); }
            match work.Status().map_err(fail)? {
                AsyncStatus::Started => progress(*done.lock().unwrap() / 100.0),
                AsyncStatus::Completed => break,
                _ => { drop_part(); return Err(t!("No se pudo exportar el vídeo.").into()); }
            }
        }
        if work.GetResults().map_err(fail)? != TranscodeFailureReason::None { drop_part(); return Err(t!("Windows no pudo codificar el vídeo.").into()); }
        std::fs::rename(&part, to).map_err(|e| tf!("No se pudo guardar: {e}", e = e))
    }
}

/// A picture of the composition at that moment.
fn shot(film: &MediaComposition, at: f64, w: u32, h: u32) -> Option<Frame> {
    let stream = film.GetThumbnailAsync(ticks(at), w as i32, h as i32, VideoFramePrecision::NearestFrame).ok()?.join().ok()?;
    let size = stream.Size().ok()? as u32;
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(size).ok()?.join().ok()?;
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    let mut rgba = image::load_from_memory(&bytes).ok()?.to_rgba8();
    for p in rgba.pixels_mut() { p.0.swap(0, 2); }
    Some(Frame { width: rgba.width(), height: rgba.height(), bgra: rgba.into_raw() })
}
pub fn frames(path: &Path, still: bool, times: &[f64]) -> Vec<Frame> {
    if still { return picture(path, 320).into_iter().collect(); }
    at(path, times, 220.0, 0.0)
}
/// The pictures of a film at those moments, that wide.
pub(super) fn at(path: &Path, times: &[f64], width: f64, _: f64) -> Vec<Frame> {
    ready();
    let Ok(film) = MediaComposition::new() else { return vec![] };
    if clip(path, None).and_then(|one| film.Clips()?.Append(&one)).is_err() { return vec![]; }
    times.iter().filter_map(|at| shot(&film, *at, width as u32, 0)).collect()
}

/// The sound and the clock come from the player; the pictures, from a thread that asks the composition for the one of now.
pub struct Player { player: MediaPlayer, length: f64, ask: mpsc::Sender<f64>, got: Arc<Mutex<Option<Frame>>>, asked: std::cell::Cell<f64> }

struct Agile(MediaComposition);
unsafe impl Send for Agile {}

impl Player {
    pub fn new(cut: &Cut, at: f64) -> Option<Player> { Player::sized(cut, at, SHOWN) }
    /// With pictures up to `most` at their longest side, for what is seen larger than the canvas.
    pub fn sized(cut: &Cut, at: f64, most: f64) -> Option<Player> {
        ready();
        let player = MediaPlayer::new().ok()?;
        let source = MediaSource::CreateFromMediaStreamSource(&cut.film.GenerateMediaStreamSource().ok()?).ok()?;
        player.SetSource(&source).ok()?;
        let (ask, asked) = mpsc::channel::<f64>();
        let got = Arc::new(Mutex::new(None));
        let (keep, film, (w, h)) = (got.clone(), Agile(cut.film.clone()), preview(cut.frame, most));
        // Ends when the player is dropped and nobody asks any more.
        std::thread::spawn(move || {
            ready();
            let film = film;
            while let Ok(mut at) = asked.recv() {
                while let Ok(later) = asked.try_recv() { at = later; }
                if let Some(frame) = shot(&film.0, at, w, h) { *keep.lock().unwrap() = Some(frame); }
            }
        });
        let player = Player { player, length: cut.length, ask, got, asked: std::cell::Cell::new(-1.0) };
        player.seek(at);
        Some(player)
    }
    pub fn play(&self) { let _ = self.player.Play(); }
    pub fn mute(&self, on: bool) { let _ = self.player.SetIsMuted(on); }
    pub fn pause(&self) { let _ = self.player.Pause(); }
    pub fn playing(&self) -> bool {
        self.player.PlaybackSession().and_then(|s| s.PlaybackState()).is_ok_and(|s| matches!(s, MediaPlaybackState::Playing | MediaPlaybackState::Buffering | MediaPlaybackState::Opening))
    }
    pub fn seek(&self, to: f64) {
        let _ = self.player.PlaybackSession().and_then(|s| s.SetPosition(ticks(to)));
        self.asked.set(to);
        let _ = self.ask.send(to);
    }
    pub fn time(&self) -> f64 { self.player.PlaybackSession().and_then(|s| s.Position()).map_or(0.0, seconds).min(self.length) }
    pub fn frame(&self) -> Option<Frame> {
        let at = self.time();
        if (at - self.asked.get()).abs() > 0.03 { self.asked.set(at); let _ = self.ask.send(at); }
        self.got.lock().unwrap().take()
    }
}
impl Drop for Player { fn drop(&mut self) { self.pause(); let _ = self.player.Close(); } }
