//! Bruh's calls and voice, without a window: what the Swift app does in `Sources/Live` and `Sources/Voice`, for the Mac
//! and Windows. The app gives the keys, runs the tools and draws; everything else happens here, each thing on its own thread.
//!
//! - [`Call`]: a spoken conversation in real time with Phonic or Gemini.
//! - [`Voice`]: dictation, «Hey Bro» and reading aloud.
//! - [`microphones`]: what there is to listen with.

#[macro_use]
extern crate bruh_lang;
mod call;
mod caption;
mod clock;
mod credit;
mod detector;
mod dictation;
mod ear;
mod line;
#[cfg(target_os = "macos")]
mod mac;
mod meter;
mod microphone;
#[cfg(not(target_os = "macos"))]
mod other;
mod relay;
mod resample;
mod room;
mod talk;
pub mod technical;
mod tools;
mod vocabulary;
mod voice;
#[cfg(windows)]
mod win;
mod wire;

/// The words of a recording, said by this computer without sending it anywhere. It takes a while, so it is asked away from the
/// window, and each one is worked out once.
pub fn transcribe(path: &std::path::Path) -> Result<String, String> {
    static KNOWN: std::sync::Mutex<Option<std::collections::HashMap<std::path::PathBuf, String>>> = std::sync::Mutex::new(None);
    if let Some(text) = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|k| k.get(path)) { return Ok(text.clone()); }
    #[cfg(target_os = "macos")]
    let said = mac::speech::transcribe(path)?;
    #[cfg(not(target_os = "macos"))]
    let said: String = Err(t!("Este equipo no sabe pasar un audio a texto."))?;
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(path.into(), said.clone());
    Ok(said)
}

#[cfg(target_os = "macos")]
pub use mac::note;
pub use call::{Call, Senses};
pub use caption::{Reveal, page, pages};
pub use clock::now;
pub use credit::Credit;
pub use detector::{Detector, FRAME};
pub use dictation::{Dictation, wake_phrase};
pub use ear::{Ear, Hear, Mouth, Sense, Want, What};
pub use line::Line;
pub use meter::{Bar, Meter};
pub use microphone::{Choice, Microphone, headphones, microphones};
pub use room::{Changed, Device};
pub use talk::{Answers, Event, Keys, Phase, Setup, Sound, choose, silence, trouble};
pub use tools::{DELEGATE, LONG, PERSONAL, Reach, access, offered};
pub use vocabulary::{HINT, NAMES, boosted, fix};
pub use voice::{Heard, Voice};
pub use wire::{Gemini, Greeting, News, Phonic, Places, Provider, Request, VOICES, Wire, strict};
