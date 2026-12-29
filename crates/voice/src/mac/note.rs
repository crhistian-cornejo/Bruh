//! A recording heard from its beginning to its end, which can be paused and goes on from there. The player of macOS leaves the voice
//! notes of WhatsApp (Opus inside Ogg) after two seconds, so each one is turned first into plain sound, which it plays whole.
use super::guarded;
use objc2::{AnyThread, rc::Retained};
use objc2_avf_audio::AVAudioPlayer;
use objc2_foundation::{NSString, NSURL};
use std::{path::{Path, PathBuf}, process::{Command, Stdio}};

/// The recording as plain sound at that rate, in a file of its own that whoever asks takes away.
pub fn plain(path: &Path, rate: u32) -> Result<PathBuf, String> {
    let wave = std::env::temp_dir().join(format!("bruh-{}.wav", uuid::Uuid::new_v4()));
    let made = Command::new("/usr/bin/afconvert").args(["-f", "WAVE", "-d", &format!("LEI16@{rate}"), "-c", "1"]).arg(path).arg(&wave).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if made.is_ok_and(|s| s.success()) { return Ok(wave); }
    let _ = std::fs::remove_file(&wave);
    Err(t!("No pude abrir el audio.").into())
}

pub struct Note { player: Retained<AVAudioPlayer>, file: PathBuf }
impl Note {
    /// From what `plain` left, which goes with it.
    pub fn new(file: PathBuf) -> Result<Note, String> {
        let player = guarded(|| unsafe { AVAudioPlayer::initWithContentsOfURL_error(AVAudioPlayer::alloc(), &NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()))).map_err(|e| e.localizedDescription().to_string()) });
        if player.is_err() { let _ = std::fs::remove_file(&file); }
        Ok(Note { player: player?, file })
    }
    pub fn play(&self) -> bool { unsafe { self.player.play() } }
    pub fn pause(&self) { unsafe { self.player.pause() } }
    pub fn playing(&self) -> bool { unsafe { self.player.isPlaying() } }
    pub fn time(&self) -> f64 { unsafe { self.player.currentTime() } }
    pub fn seek(&self, to: f64) { unsafe { self.player.setCurrentTime(to) } }
    pub fn length(&self) -> f64 { unsafe { self.player.duration() } }
    pub fn volume(&self, loud: f32) { unsafe { self.player.setVolume(loud) } }
}
impl Drop for Note { fn drop(&mut self) { unsafe { self.player.stop() }; let _ = std::fs::remove_file(&self.file); } }

#[cfg(test)]
mod tests {
    use super::*;
    /// The one that was cut: five seconds of a note as WhatsApp makes them are five seconds here, and they are played to the end.
    #[test]
    fn a_voice_note_is_heard_whole() {
        let wave = plain(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/nota.ogg")), 48_000).unwrap();
        let note = Note::new(wave.clone()).unwrap();
        assert!((note.length() - 5.0).abs() < 0.1, "{}", note.length());
        drop(note);
        assert!(!wave.exists());
    }
    /// It needs a way out for the sound: `cargo test -p bruh_voice --lib whole_and_paused -- --ignored`. It is silent.
    #[test]
    #[ignore]
    fn whole_and_paused() {
        use std::{thread::sleep, time::{Duration, Instant}};
        let note = Note::new(plain(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/nota.ogg")), 48_000).unwrap()).unwrap();
        note.volume(0.0);
        assert!(note.play());
        sleep(Duration::from_millis(800));
        note.pause();
        let left = note.time();
        assert!(left > 0.4 && !note.playing(), "{left}");
        sleep(Duration::from_millis(300));
        assert!((note.time() - left).abs() < 0.05);
        let start = Instant::now();
        note.play();
        while note.playing() && start.elapsed().as_secs() < 8 { sleep(Duration::from_millis(20)); }
        assert!((start.elapsed().as_secs_f64() + left - 5.0).abs() < 0.5, "{:?} after {left}", start.elapsed());
        assert_eq!(note.time(), 0.0);
    }
}
