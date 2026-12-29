//! Chooses the microphone. A Bluetooth headset that opens its microphone switches to call mode: mono and muffled for
//! everything you listen to. So, by default, the computer's own microphone is used instead.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Choice {
    /// Keeps the headphones in music mode.
    #[default]
    Auto,
    /// Whatever the system has chosen.
    System,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Microphone {
    pub id: String,
    pub name: String,
    /// The one that the system has chosen.
    pub chosen: bool,
    pub wireless: bool,
    /// Part of the computer itself.
    pub built_in: bool,
}

/// What to open instead of the one the system chose, or nothing to leave it.
pub(crate) fn better(choice: Choice, all: &[Microphone]) -> Option<&Microphone> {
    if choice != Choice::Auto || !all.iter().any(|one| one.chosen && one.wireless) {
        return None;
    }
    all.iter().find(|one| one.built_in && !one.wireless && !one.chosen)
}

#[cfg(target_os = "macos")]
pub use crate::mac::devices::{headphones, microphones};
#[cfg(not(target_os = "macos"))]
pub use crate::other::{headphones, microphones};

#[cfg(test)]
mod tests {
    use super::*;
    fn one(id: &str, chosen: bool, wireless: bool, built_in: bool) -> Microphone {
        Microphone { id: id.into(), name: id.into(), chosen, wireless, built_in }
    }
    #[test]
    fn headphones_stay_in_music_mode() {
        let all = [one("auricular", true, true, false), one("usb", false, false, false), one("propio", false, false, true)];
        assert_eq!(better(Choice::Auto, &all).unwrap().id, "propio");
        assert!(better(Choice::System, &all).is_none() && better(Choice::Auto, &all[..2]).is_none());
        assert!(better(Choice::Auto, &[one("usb", true, false, false), one("propio", false, false, true)]).is_none());
    }
}
