//! What the notch reads of the window: what plays. A small copy, taken when something changes, so the notch never holds the
//! window while it draws.
use crate::room::Room;
use bruh_system::music::{Cue, Pair, Song, Tone};
use gpui::*;
use std::sync::Arc;

#[derive(Clone)]
pub struct Tune {
    pub song: Song, pub cover: Option<Arc<Image>>,
    /// The colours of the cover: the wave and what is lit wear them.
    pub tones: Pair,
    /// The timed lines of its lyrics, and how early or late they run.
    pub lines: Arc<[Cue]>, pub offset: f64,
    /// The song that follows in what he chose, and whether he is choosing now.
    pub next: Option<String>, pub thinking: bool,
}
impl Tune {
    pub fn playing(&self) -> bool { self.song.playing }
    /// Whether drawing `other` would be the same, but for the time that passes.
    pub fn like(&self, other: &Tune) -> bool {
        let id = |t: &Tune| t.cover.as_ref().map(|c| c.id());
        self.song == other.song && id(self) == id(other) && self.lines.len() == other.lines.len() && self.offset == other.offset && self.next == other.next && self.thinking == other.thinking
    }
}
/// The picture and the lyrics of the last song, so that a texture and a list are made once.
#[derive(Default)]
pub struct Kept { cover: Option<(Arc<Vec<u8>>, Arc<Image>)>, lines: Option<(String, usize, Arc<[Cue]>)> }
pub fn tune(room: &Room, kept: &mut Kept) -> Option<Tune> {
    let view = &room.music.as_ref()?.view;
    let song = view.song.clone().filter(|s| !s.title.is_empty())?;
    let cover = view.cover.as_ref().and_then(|bytes| {
        if let Some((old, image)) = kept.cover.as_ref() && Arc::ptr_eq(old, bytes) { return Some(image.clone()); }
        let image = picture(bytes)?;
        kept.cover = Some((bytes.clone(), image.clone()));
        Some(image)
    });
    let verses = &view.lyrics.verses;
    let lines = match kept.lines.as_ref() {
        Some((title, count, lines)) if *title == song.title && *count == verses.len() => lines.clone(),
        _ => { let lines: Arc<[Cue]> = verses.clone().into(); kept.lines = Some((song.title.clone(), verses.len(), lines.clone())); lines }
    };
    let tones = view.tones.unwrap_or_else(|| named(&format!("{} {}", song.title, song.artist)));
    Some(Tune { song, cover, tones, lines, offset: view.lyric_offset, next: view.queue.next().map(|p| p.title.clone()), thinking: view.session.thinking })
}
pub fn picture(bytes: &[u8]) -> Option<Arc<Image>> {
    let format = match bytes { [0x89, b'P', ..] => ImageFormat::Png, [0xff, 0xd8, ..] => ImageFormat::Jpeg, [b'R', b'I', b'F', b'F', ..] => ImageFormat::Webp, _ => return None };
    Some(Arc::new(Image::from_bytes(format, bytes.to_vec())))
}
/// The colours of a song without a cover: a hue of its own from its name, always the same.
pub fn named(name: &str) -> Pair {
    let sum = name.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    let tone = |turn: f32, s: f32, l: f32| { let c = Rgba::from(hsla(((sum % 360) as f32 / 360.0 + turn).fract(), s, l, 1.0)); Tone { r: c.r as f64, g: c.g as f64, b: c.b as f64 } };
    Pair { vivid: tone(0.0, 0.8, 0.6), average: tone(0.12, 0.5, 0.5) }
}
