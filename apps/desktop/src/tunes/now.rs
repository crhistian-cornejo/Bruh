//! What one drawing of the music needs, taken once, so any window can draw it: the panel, the widgets of the desktop and the notch.
use super::art::{self, Art};
use bruh_system::{music::{Choices, Cue, Lyrics, Music, Pair, Song}, rhythm::Rhythm};
use gpui::App;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone)]
pub struct Now {
    /// What is written with: white over the light of a cover, and the ink of the page over its colour.
    pub ink: gpui::Hsla,
    pub song: Option<Song>,
    pub lyrics: Arc<Lyrics>,
    pub translation: Arc<BTreeMap<String, String>>,
    pub translation_status: String,
    pub offset: f64,
    cover: Option<Arc<Vec<u8>>>,
    pub tones: Pair,
    pub cover_link: Option<String>,
    pub sound: Rhythm,
    pub active: bool,
    /// False where the picture stands still: the widgets of the shelf.
    pub seen: bool,
    pub previewing: bool,
    pub heading: (String, String),
    pub track: String,
    pub source: Option<String>,
    pub problem: String,
    pub permission: String,
    pub choices: Choices,
    pub offers: bool,
    pub suggestion: Option<String>,
}

impl Now {
    pub fn of(m: &mut Music, previewing: bool) -> Now {
        let sound = if m.view.active || previewing { m.signal() } else { Rhythm::default() };
        let v = &m.view;
        Now {
            ink: gpui::white(), sound, previewing, seen: true, active: v.active, heading: v.heading(), track: v.track(), source: v.source().map(str::to_owned),
            song: v.song.clone(), lyrics: Arc::clone(&v.lyrics), translation: Arc::clone(&v.translation), translation_status: v.translation_status.clone(), offset: v.lyric_offset,
            cover: v.cover.clone(), tones: v.tones.unwrap_or(Pair::PLAIN), cover_link: v.cover_link.clone(), problem: v.problem.clone(), permission: v.permission.clone(),
            suggestion: v.suggestion.clone(), offers: m.offer.wanted(), choices: m.choices().clone(),
        }
    }
    pub fn playing(&self) -> bool { self.song.as_ref().is_some_and(|s| s.playing) }
    /// Whether what is drawn of the music may move now.
    pub fn moves(&self, cx: &App) -> bool { self.seen && self.playing() && !cx.reduce_motion() }
    pub fn time(&self) -> f64 { self.song.as_ref().map_or(0.0, Song::time) }
    pub fn lyric_time(&self) -> Option<f64> { self.song.as_ref().filter(|s| s.is_music_track()).map(|s| s.time() + self.offset) }
    /// Whole lines when the lyrics have them; else the short ones of his chest.
    pub fn verses(&self) -> &[Cue] { if self.lyrics.verses.is_empty() { &self.lyrics.cues } else { &self.lyrics.verses } }
    pub fn translated(&self, position: f64) -> Option<&str> {
        let line = self.lyrics.lines.iter().rev().find(|l| l.0 <= position)?;
        self.translation.get(&line.1).map(String::as_str)
    }
    /// Its cover, or one made from its name; `mark` is the size of the note over the side. The key says when it changes.
    pub fn art(&self, mark: f32, cx: &mut App) -> (String, Art) {
        self.cover.as_ref().and_then(|c| art::cover(c, cx)).unwrap_or_else(|| art::blank(&self.track, mark, cx))
    }
    pub fn has_cover(&self) -> bool { self.cover.is_some() }
}
