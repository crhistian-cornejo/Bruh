//! The film of the canvas: its clips one after another, trimmed, with their fades and the music under them. The same cut is what
//! the preview plays and what is exported (`FilmCut` in Swift), so what comes out is what was seen.
//! `Cut::new`, `Cut::export`, `frames` and `length` wait for the disk: never call them from the thread of the window.
pub use bruh_core::board::film::Span;
use std::path::PathBuf;

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
use mac::at;
#[cfg(target_os = "macos")]
pub use mac::{Cut, FADES, Player, frames, length};
#[cfg(windows)]
mod win;
#[cfg(windows)]
use win::at;
#[cfg(windows)]
pub use win::{Cut, FADES, Player, frames, length};

/// A clip ready to be used: its file, what is used of it and how it sounds.
#[derive(Clone, PartialEq, Debug)]
pub struct Take { pub id: String, pub path: PathBuf, pub still: bool, pub from: f64, pub to: Option<f64>, pub fade: f64, pub mute: bool }
/// Everything a film is made of.
#[derive(Clone, PartialEq, Debug)]
pub struct Job { pub takes: Vec<Take>, pub ratio: String, pub music: Option<PathBuf>, pub loud: f64 }
/// A picture, its pixels in the order blue, green, red, alpha.
pub struct Frame { pub width: u32, pub height: u32, pub bgra: Vec<u8> }

/// The longest side of what the canvas shows.
const SHOWN: f64 = 960.0;
const NOTHING: &str = mark!("No hay ningún clip creado que montar.");
fn unread(path: &std::path::Path) -> String { tf!("No se pudo leer «{}».", path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()) }
/// What a film looks like before it plays: its first picture, or the first that shows something when it opens in black.
pub fn poster(path: &std::path::Path, long: f64) -> Option<Frame> {
    let mut best: Option<(f32, Frame)> = None;
    for time in moments(long) {
        let Some(frame) = at(path, &[time], 960.0, 960.0).pop() else { continue };
        let shows = shown(&frame);
        if shows > 0.04 { return Some(frame); }
        if best.as_ref().is_none_or(|b| shows > b.0) { best = Some((shows, frame)); }
    }
    best.map(|b| b.1)
}
/// The picture of a film at one moment, large enough to start another from it.
pub fn still(path: &std::path::Path, time: f64) -> Option<Frame> { at(path, &[time.max(0.0)], 1280.0, 1280.0).pop() }
/// Where to look: the start, and then further in without reaching the end.
fn moments(long: f64) -> Vec<f64> { if long > 0.5 { vec![0.0, long * 0.12, long * 0.3, long * 0.55] } else { vec![0.0] } }
/// How much of a picture is not black, from 0 to 1.
fn shown(frame: &Frame) -> f32 {
    let (mut lit, mut all) = (0u32, 0u32);
    for p in frame.bgra.chunks_exact(4).step_by(7) { all += 1; lit += u32::from(p[..3].iter().any(|v| *v > 40)); }
    lit as f32 / all.max(1) as f32
}
/// A picture of the user's as pixels, no bigger than `most` at its longest side.
fn picture(path: &std::path::Path, most: u32) -> Option<Frame> {
    let mut all = image::open(path).ok()?;
    if all.width().max(all.height()) > most { all = all.thumbnail(most, most); }
    let mut rgba = all.to_rgba8();
    for p in rgba.pixels_mut() { p.0.swap(0, 2); }
    Some(Frame { width: rgba.width(), height: rgba.height(), bgra: rgba.into_raw() })
}
/// The size of the pictures a player gives: the frame of the film, no longer than `most` at its longest side.
fn preview(frame: (f64, f64), most: f64) -> (u32, u32) {
    let k = (most / frame.0.max(frame.1)).min(1.0);
    (((frame.0 * k / 2.0).round() * 2.0) as u32, ((frame.1 * k / 2.0).round() * 2.0) as u32)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn a_film_that_opens_in_black_shows_something_further_in() {
        let flat = |v: u8| super::Frame { width: 8, height: 8, bgra: [v, v, v, 255].repeat(64) };
        assert_eq!((super::shown(&flat(0)), super::shown(&flat(200))), (0.0, 1.0));
        assert_eq!((super::moments(0.2), super::moments(10.0)), (vec![0.0], vec![0.0, 1.2, 3.0, 5.5]));
    }
    use super::*;
    use std::sync::atomic::AtomicBool;
    /// With files made by hand: `BRUH_FILM=a.mp4,b.mp4,pic.png,song.m4a cargo test -p bruh_system film -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn a_film_is_cut_and_exported() {
        let files: Vec<PathBuf> = std::env::var("BRUH_FILM").unwrap().split(',').map(Into::into).collect();
        let take = |i: usize, still: bool, to: Option<f64>, fade: f64, mute: bool| Take { id: i.to_string(), path: files[i].clone(), still, from: 0.5 * f64::from(!still), to, fade, mute };
        let job = Job { takes: vec![take(0, false, Some(3.0), 0.0, false), take(1, false, None, 0.6, true), take(2, true, Some(2.0), 0.5, false)], ratio: "16:9".into(), music: Some(files[3].clone()), loud: 0.6 };
        let cut = Cut::new(&job).unwrap();
        println!("length {} spans {:?}", cut.length, cut.spans);
        let out = std::env::temp_dir().join("bruh-film-test.mp4");
        let mut steps = 0;
        cut.export(&out, &AtomicBool::new(false), &mut |_| steps += 1).unwrap();
        println!("{} ({steps} pasos)", out.display());
        let thumbs = frames(&files[0], false, &[0.5, 2.0]);
        assert_eq!(thumbs.len(), 2);
        assert!(Cut::new(&Job { takes: vec![], ..job.clone() }).is_err());
    }
}
