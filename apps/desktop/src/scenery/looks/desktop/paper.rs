//! Render the chosen artwork without the foreground of the chat or its contrast veil.
use super::super::{Choice, Backdrop, Engraved, engraving, place, press};
use crate::scenery::grain;
use bruh_core::store;
use image::{RgbaImage, ImageFormat};
use std::{collections::{BTreeMap, HashMap}, hash::{DefaultHasher, Hash, Hasher}, path::{Path, PathBuf}};

pub(super) type Size = (u32, u32);
/// By day and by night.
pub(super) type Pair = [PathBuf; 2];
pub(super) type Files = HashMap<Size, Pair>;

#[derive(Clone, Copy)]
pub(super) struct Paper {
    pub choice: Choice,
    pub print: Engraved,
    /// The ink of an engraving by day and by night.
    pub inks: [[u8; 3]; 2],
}

fn folder() -> PathBuf { store::home().join("wallpapers") }
/// Which two each picture put on the Mac belongs to. It is kept, so that they still change after Bruh starts again.
const BOOK: &str = "pairs.json";
fn pairs(folder: &Path) -> BTreeMap<String, [String; 2]> { std::fs::read(folder.join(BOOK)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn named(file: &Path) -> Option<String> { Some(file.file_name()?.to_str()?.to_owned()) }
/// Writes down the two, and that `also`, an older picture of the same, goes with them.
pub(super) fn note(pair: &Pair, also: Option<&Path>) -> Result<(), String> { note_in(&folder(), pair, also) }
fn note_in(folder: &Path, pair: &Pair, also: Option<&Path>) -> Result<(), String> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap();
    let mut all = pairs(folder);
    let Some(names) = named(&pair[0]).zip(named(&pair[1])) else { return Ok(()) };
    for name in pair.iter().map(PathBuf::as_path).chain(also).filter_map(named) { all.insert(name, [names.0.clone(), names.1.clone()]); }
    store::write(&folder.join(BOOK), &serde_json::to_vec_pretty(&all).map_err(|e| e.to_string())?)
}
/// The same picture made again: whoever still shows the old two, or one that led to them, goes to the new.
pub(super) fn replace(old: &Pair, new: &Pair) -> Result<(), String> { replace_in(&folder(), old, new) }
fn replace_in(folder: &Path, old: &Pair, new: &Pair) -> Result<(), String> {
    let was = old.each_ref().map(|f| named(f).unwrap_or_default());
    for name in pairs(folder).into_iter().filter(|(_, two)| *two == was).map(|(name, _)| name).chain(was.clone()) { note_in(folder, new, Some(Path::new(&name)))?; }
    Ok(())
}
/// Of which background a picture is.
pub(super) fn key(file: &Path) -> Option<&str> { Some(file.file_stem()?.to_str()?.rsplit_once('-')?.0) }
/// What goes with the picture there is on a screen. One that Bruh did not put is nobody's business.
#[derive(Debug, PartialEq)]
pub(super) enum Mate { Known(Pair), Unknown, Foreign }
pub(super) fn mate(shown: &Path) -> Mate { mate_in(&folder(), shown) }
fn mate_in(folder: &Path, shown: &Path) -> Mate {
    let ours = shown.parent().is_some_and(|p| p == folder || p.canonicalize().ok().zip(folder.canonicalize().ok()).is_some_and(|(a, b)| a == b));
    let Some(name) = named(shown).filter(|_| ours) else { return Mate::Foreign };
    match pairs(folder).remove(&name).map(|two| two.map(|n| folder.join(n))) {
        Some(two) if two.iter().all(|f| f.is_file()) => Mate::Known(two),
        _ => Mate::Unknown,
    }
}

impl Paper {
    /// What a picture from before they went by pairs is of. Its name tells a place whole; an engraving had more to it than its name.
    pub fn of(shown: &Path) -> Option<Paper> {
        let backdrop = Backdrop::from_key(key(shown)?);
        backdrop.place()?;
        Some(Paper { choice: Choice { backdrop, ..Choice::default() }, print: Engraved::default(), inks: [[0x1B; 3], [0xEC; 3]] })
    }
    pub fn name(self) -> &'static str {
        match self.choice.backdrop {
            b @ (Backdrop::Place(_) | Backdrop::Picture(_)) => b.title(),
            _ => self.print.title(),
        }
    }

    /// For each size, how many pixels a point has there.
    pub fn prepare(self, screens: Vec<(Size, u32)>) -> Result<Files, String> {
        let mut files = Files::new();
        let mut printer = self.choice.backdrop.place().map(|_| press::Press::new()).transpose()?;
        if let Some(press) = &mut printer { press.bare = true; }
        let strength = grain::strength(self.choice.backdrop, self.choice.grain);
        // A custom photo is shared by both appearances. Decode each built-in exposure once across all displays.
        let mut photos = [None, None];
        for (size, side) in screens {
            if files.contains_key(&size) { continue; }
            let mut two = Vec::with_capacity(2);
            for dark in [false, true] {
                let (w, h) = size;
                let mut image = if let (Some(place), Some(press)) = (self.choice.backdrop.place(), printer.as_mut()) {
                    let sight = press::Sight { kind: place.kind(), dark: dark };
                    let aspect = w as f32 / h as f32;
                    let crop = ((aspect / press::RATIO).min(1.0), (press::RATIO / aspect).min(1.0));
                    let time = (!place.gradient()).then_some(press::START);
                    let (mut pixels, w, h) = press.whole_scene(sight, false, time, size, crop)?;
                    // GPUI's Metal textures use BGRA. PNG stores red first.
                    for pixel in pixels.chunks_exact_mut(4) { pixel.swap(0, 2); }
                    RgbaImage::from_raw(w, h, pixels).ok_or_else(|| t!("No se pudo preparar el fondo.").to_owned())?
                } else if let Backdrop::Picture(source) = self.choice.backdrop {
                    let slot = &mut photos[usize::from(dark && self.choice.backdrop != Backdrop::OWN)];
                    if slot.is_none() { *slot = Some(source.read(dark).map_err(|e| e.to_string())?); }
                    let photo = slot.as_ref().unwrap();
                    let mut sheet = photo.resize_to_fill(w, h, image::imageops::FilterType::Lanczos3).to_rgba8();
                    let ground = place::plain(dark) as u8;
                    for p in sheet.pixels_mut().filter(|p| p[3] < 255) {
                        let a = u32::from(p[3]);
                        for c in &mut p.0[..3] { *c = ((u32::from(*c) * a + u32::from(ground) * (255 - a)) / 255) as u8; }
                        p[3] = 255;
                    }
                    sheet
                } else {
                    let paper = self.choice.backdrop.wash(dark).unwrap_or([place::plain(dark); 2]);
                    engraving::wallpaper::render(self.print, self.inks[dark as usize], dark, paper, size)
                };
                if let Some(strength) = strength { grain::stamp(&mut image, strength, dark, side); }
                // macOS keeps a reference to this file. Never replace a picture another Space still uses.
                let mut png = std::io::Cursor::new(Vec::new());
                image.write_to(&mut png, ImageFormat::Png).map_err(|e| e.to_string())?;
                let bytes = png.into_inner();
                let mut hash = DefaultHasher::new();
                bytes.hash(&mut hash);
                let file = store::home().join("wallpapers").join(format!("{}-{:016x}.png", self.choice.backdrop.key(), hash.finish()));
                if !file.exists() { store::write(&file, &bytes)?; }
                two.push(file);
            }
            let pair: Pair = two.try_into().expect("one by day and one by night");
            note(&pair, None)?;
            files.insert(size, pair);
        }
        Ok(files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_picture_knows_the_one_of_the_other_look() {
        let folder = std::env::temp_dir().join(format!("bruh-parejas-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mate = |f: &Path| mate_in(&folder, f);
        let [day, night, old] = ["estuary-1.png", "estuary-2.png", "estuary-0.png"].map(|n| { let f = folder.join(n); std::fs::write(&f, b"x").unwrap(); f });
        assert_eq!(mate(&day), Mate::Unknown);
        note_in(&folder, &[day.clone(), night.clone()], Some(&old)).unwrap();
        for one in [&day, &night, &old] { assert_eq!(mate(one), Mate::Known([day.clone(), night.clone()])); }
        assert_eq!(mate(Path::new("/System/Library/Desktop Pictures/Mac.heic")), Mate::Foreign);
        std::fs::remove_file(&night).unwrap();
        assert_eq!(mate(&day), Mate::Unknown);
        let _ = std::fs::remove_dir_all(&folder);
    }
    #[test]
    fn a_picture_made_again_takes_the_place_of_every_one_before() {
        let folder = std::env::temp_dir().join(format!("bruh-otra-vez-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let two = |n: &str| ["1", "2"].map(|m| { let f = folder.join(format!("nacre-{n}{m}.png")); std::fs::write(&f, b"x").unwrap(); f });
        let (a, b, c) = (two("a"), two("b"), two("c"));
        note_in(&folder, &a, None).unwrap();
        replace_in(&folder, &a, &b).unwrap();
        replace_in(&folder, &b, &c).unwrap();
        // A desktop out of sight may still have the first.
        for one in a.iter().chain(&b).chain(&c) { assert_eq!(mate_in(&folder, one), Mate::Known(c.clone())); }
        let _ = std::fs::remove_dir_all(&folder);
    }
    #[test]
    fn an_older_picture_of_a_place_tells_which() {
        let of = |n: &str| Paper::of(Path::new(n)).map(|p| p.choice.backdrop.key());
        assert_eq!(of("/x/christmas-eve-6612ba576e4185d5.png"), Some("christmas-eve"));
        assert_eq!(of("/x/mercury-4c67b12736ecf417.png"), Some("mercury"));
        assert_eq!(of("/x/natural-4c67b12736ecf417.png"), None);
    }
}
