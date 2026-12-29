//! The outline of a recording, drawn as the microphone draws a voice: bars of three points, one every five, as tall as each moment is
//! loud. It is measured from the sound itself, away from the window and once for each file.
use crate::{cards::files, look::glyph};
use gpui::{prelude::*, *};
use std::{collections::HashMap, io::{BufReader, Read, Seek, SeekFrom}, path::Path, sync::{Arc, LazyLock, Mutex}};

/// How long it is, and how loud each stretch of it, from 0 to 1.
#[derive(Debug, Default, PartialEq)]
pub struct Heard { pub length: f64, pub bars: Vec<f32> }
#[derive(Clone)]
enum Known { Asked, Here(Arc<Heard>), Gone }
static KNOWN: LazyLock<Mutex<HashMap<String, Known>>> = LazyLock::new(Default::default);
/// As many as the widest card shows.
const MOST: usize = 200;
/// From the loudest moment down to where it is drawn as silence, in decibels.
const RANGE: f32 = 36.0;

/// What is known of a file; the first time it is asked, it begins to be measured.
pub fn heard(path: &str, cx: &App) -> Option<Arc<Heard>> {
    if path.is_empty() { return None; }
    let mut known = KNOWN.lock().unwrap();
    match known.get(path) { Some(Known::Here(heard)) => return Some(heard.clone()), Some(_) => return None, None => {} }
    known.insert(path.to_owned(), Known::Asked);
    drop(known);
    let own = path.to_owned();
    cx.spawn(async move |cx| {
        let file = own.clone();
        let found = cx.background_executor().spawn(async move { measure(Path::new(&file)) }).await;
        KNOWN.lock().unwrap().insert(own, found.map_or(Known::Gone, |h| Known::Here(Arc::new(h))));
        cx.update(|cx| cx.refresh_windows());
    }).detach();
    None
}
/// Whatever the Mac can open is turned first into plain sound; elsewhere only a WAV can be read.
fn measure(path: &Path) -> Option<Heard> {
    #[cfg(target_os = "macos")]
    if let Ok(plain) = bruh_voice::note::plain(path, 8_000) {
        let heard = read(&plain);
        let _ = std::fs::remove_file(plain);
        return heard;
    }
    read(path)
}
/// A WAV of 16 bits, a piece at a time: a long one is never whole in memory.
fn read(path: &Path) -> Option<Heard> {
    let mut file = BufReader::with_capacity(1 << 16, std::fs::File::open(path).ok()?);
    let mut head = [0u8; 12];
    file.read_exact(&mut head).ok()?;
    if &head[..4] != b"RIFF" || &head[8..] != b"WAVE" { return None; }
    let (mut rate, mut bits) = (0u32, 0u16);
    loop {
        let mut chunk = [0u8; 8];
        file.read_exact(&mut chunk).ok()?;
        let long = u32::from_le_bytes(chunk[4..].try_into().ok()?) as u64;
        if &chunk[..4] == b"fmt " {
            let mut fmt = [0u8; 16];
            file.read_exact(&mut fmt).ok()?;
            (rate, bits) = (u32::from_le_bytes(fmt[8..12].try_into().ok()?), u16::from_le_bytes([fmt[14], fmt[15]]));
            file.seek(SeekFrom::Current(long as i64 - 16 + (long & 1) as i64)).ok()?;
        } else if &chunk[..4] == b"data" {
            if bits != 16 || rate == 0 { return None; }
            let count = long / 2;
            let step = count.div_ceil(MOST as u64).max(1);
            let (mut loud, mut sum, mut held) = (vec![], 0f64, 0u64);
            let mut piece = [0u8; 8192];
            let mut left = long & !1;
            while left > 0 {
                let want = piece.len().min(left as usize);
                // One cut short says what it has.
                if file.read_exact(&mut piece[..want]).is_err() { break; }
                left -= want as u64;
                for s in piece[..want].chunks_exact(2) {
                    let s = i16::from_le_bytes([s[0], s[1]]) as f64 / 32768.0;
                    sum += s * s;
                    held += 1;
                    if held == step { loud.push((sum / held as f64).sqrt() as f32); (sum, held) = (0.0, 0); }
                }
            }
            if held > step / 2 { loud.push((sum / held as f64).sqrt() as f32); }
            return Some(Heard { length: long as f64 / rate as f64, bars: scaled(&loud) });
        } else { file.seek(SeekFrom::Current((long + (long & 1)) as i64)).ok()?; }
    }
}
/// Against its own loudest moment: a song already as loud as it can be would be a wall, and a whisper a row of dots.
fn scaled(loud: &[f32]) -> Vec<f32> {
    let level = |v: f32| 20.0 * v.max(1e-6).log10();
    let top = loud.iter().copied().fold(0.0, f32::max);
    if top < 1e-4 { return vec![0.0; loud.len()]; }
    loud.iter().map(|v| ((level(*v) - level(top) + RANGE) / RANGE).clamp(0.0, 1.0).powf(1.35)).collect()
}
/// So many bars out of the ones there are: each as loud as its stretch, or between two when there are fewer.
fn fitted(bars: &[f32], count: usize) -> Vec<f32> {
    if bars.is_empty() || count == 0 { return vec![0.0; count]; }
    (0..count).map(|i| {
        let (from, to) = (i * bars.len() / count, ((i + 1) * bars.len()).div_ceil(count).min(bars.len()));
        let part = &bars[from.min(bars.len() - 1)..to.max(from + 1).min(bars.len())];
        // Half its peak and half its mean: with the peak alone, few bars for a long voice are all tall and no pause is seen.
        (part.iter().copied().fold(0.0, f32::max) + part.iter().sum::<f32>() / part.len() as f32) / 2.0
    }).collect()
}

/// The bars, all in the ink of the words around them. `played`: how much of it has been heard, and the rest waits dimmer. Not measured yet, it is a row of dots, as silence is.
pub fn wave(heard: Option<Arc<Heard>>, played: Option<f32>, ink: Hsla, high: f32) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        let (left, width, mid) = (f32::from(b.origin.x), f32::from(b.size.width), f32::from(b.center().y));
        let count = ((width + 2.0) / 5.0).max(0.0) as usize;
        let known = heard.is_some();
        for (i, value) in fitted(heard.as_ref().map_or(&[], |h| &h.bars), count).into_iter().enumerate() {
            let along = (i as f32 + 0.5) / count as f32;
            let seen = match played { _ if !known => 0.3, Some(p) if along > p => 0.45, _ => 1.0 };
            let tall = (value * high).max(3.0);
            window.paint_quad(fill(Bounds::new(point(px(left + i as f32 * 5.0), px(mid - tall / 2.0)), size(px(3.0), px(tall))), ink.opacity(seen)).corner_radii(px(1.5)));
        }
    }).flex_1().min_w_0().h(px(high))
}

/// Whether it is a recording, to be shown by its sound.
pub fn is_audio(path: &str) -> bool { files::kind(Path::new(path)) == files::Media::Audio }
/// A recording the user attached: it is heard there, with its outline, its name and how long it is.
pub fn player(id: SharedString, path: &str, ink: Hsla, cx: &App) -> AnyElement {
    let (sound, now) = (heard(path, cx), crate::inbox::note::heard(path, cx));
    let name = Path::new(path).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let length = sound.as_ref().map(|s| files::clock(s.length)).unwrap_or_default();
    let on = now.is_some_and(|n| n.1);
    let own = path.to_owned();
    div().id(id).w(px(252.0)).max_w_full().flex_none().h(px(50.0)).pl(px(8.0)).pr(px(12.0)).flex().items_center().gap(px(10.0)).rounded(px(14.0)).bg(ink.opacity(0.08)).text_color(ink).cursor_pointer()
        .hover(|d| d.bg(ink.opacity(0.11))).aria_label(SharedString::from(if on { tf!("Pausar {name}", name = name) } else { tf!("Escuchar {name}", name = name) }))
        .child(div().flex_none().size(px(32.0)).rounded_full().bg(ink.opacity(0.12)).flex().items_center().justify_center().child(glyph(if on { "pause" } else { "play" }, 14.0, ink)))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
            .child(div().w_full().flex().child(wave(sound, Some(now.map_or(0.0, |n| n.0)), ink, 22.0)))
            .child(div().w_full().flex().gap(px(8.0)).text_size(px(10.5)).line_height(px(13.0)).text_color(ink.opacity(0.62)).child(div().flex_1().min_w_0().truncate().child(name)).child(div().flex_none().child(length))))
        .on_click(move |_, _, cx| { cx.stop_propagation(); toggle(&own, cx) })
        .into_any_element()
}
/// Plays it here, or leaves it waiting.
pub fn toggle(path: &str, cx: &mut App) {
    match crate::cards::home(cx) { Some(room) => crate::inbox::note::toggle(path, room, cx), None => files::open(Path::new(path), cx) }
}

#[cfg(test)]
mod tests {
    use super::{fitted, read};
    fn wav(name: &str, samples: &[i16]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("bruh-onda-{name}-{}.wav", std::process::id()));
        let mut all = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        all.extend(16u32.to_le_bytes()); all.extend(1u16.to_le_bytes()); all.extend(1u16.to_le_bytes()); all.extend(8000u32.to_le_bytes()); all.extend(16000u32.to_le_bytes()); all.extend(2u16.to_le_bytes()); all.extend(16u16.to_le_bytes());
        // What another program leaves before the sound is stepped over.
        all.extend(b"FLLR"); all.extend(3u32.to_le_bytes()); all.extend([0; 4]);
        all.extend(b"data"); all.extend((samples.len() as u32 * 2).to_le_bytes());
        for s in samples { all.extend(s.to_le_bytes()); }
        std::fs::write(&path, all).unwrap();
        path
    }
    #[test]
    fn the_bars_follow_the_sound() {
        // A second of silence, one of voice and one of half as much.
        let tone = |loud: f32| (0..8000).map(move |i| ((i as f32 * 0.7).sin() * loud) as i16);
        let path = wav("voz", &std::iter::repeat_n(0i16, 8000).chain(tone(16000.0)).chain(tone(8000.0)).collect::<Vec<_>>());
        let heard = read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let three = fitted(&heard.bars, 6);
        assert!((heard.length - 3.0).abs() < 0.01 && heard.bars.len() == 200);
        assert!(three[0] == 0.0 && three[2] > 0.95 && three[5] > 0.6 && three[5] < 0.9, "{three:?}");
        // Quiet all along is drawn as silence, not blown up.
        let path = wav("nada", &[1; 4000]);
        assert!(read(&path).unwrap().bars.iter().all(|b| *b == 0.0));
        std::fs::remove_file(&path).unwrap();
    }
    #[test]
    fn as_many_as_fit() {
        assert_eq!(fitted(&[0.0, 1.0, 0.5, 0.5], 2), [0.75, 0.5]);
        assert_eq!(fitted(&[0.5, 1.0], 4), [0.5, 0.5, 1.0, 1.0]);
        assert_eq!((fitted(&[], 3), fitted(&[1.0], 0)), (vec![0.0; 3], vec![]));
    }
}
