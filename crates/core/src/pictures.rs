//! What an agent sees with its tools —a capture, a picture it reads— kept as it arrives. The file it came from is often gone
//! within minutes, and its client puts old pictures away: with a copy of its own the conversation goes on showing them.
use crate::{Done, text};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, fs, hash::{DefaultHasher, Hash, Hasher}, io::Read, path::{Path, PathBuf}, time::Duration};

/// One picture, with its size: the chat makes room for it before it is read, so nothing jumps.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture { pub path: String, pub wide: u32, pub high: u32 }
impl Picture {
    /// Width over height. A very long page is seen by a part of it.
    pub fn ratio(&self) -> f32 { if self.high == 0 { 1.0 } else { self.wide as f32 / self.high as f32 } }
    /// One that is already a file of the user, which is not copied.
    pub fn of(path: &Path) -> Option<Picture> {
        let mut head = Vec::new();
        // The size of a JPEG comes after what the camera wrote, that can be long.
        fs::File::open(path).ok()?.take(1 << 20).read_to_end(&mut head).ok()?;
        let (_, wide, high) = size(&head)?;
        Some(Picture { path: path.to_string_lossy().into_owned(), wide, high })
    }
}

/// Where they are kept. Not in `vistas`: that one is what can be drawn again, and is emptied by its age.
pub const FOLDER: &str = "capturas";
/// A bigger one is not a capture.
const MOST: usize = 24 << 20;

/// Keeps the pictures of what a tool gave back, as Claude (`source.data`) and MCP (`data`) carry them.
pub fn keep(home: &Path, gave: &Value) -> Vec<Picture> {
    if home.as_os_str().is_empty() { return vec![]; }
    gave.as_array().into_iter().flatten().filter(|b| b["type"] == "image").filter_map(|b| {
        let data = [text(&b["source"], "data"), text(b, "data")].into_iter().find(|d| !d.is_empty())?;
        if data.len() / 4 * 3 > MOST { return None; }
        let bytes = base64::engine::general_purpose::STANDARD.decode(data).ok()?;
        let (end, wide, high) = size(&bytes)?;
        let at = home.join(FOLDER).join(format!("{}.{end}", name(&bytes)));
        // Seen twice it is the same file.
        if fs::metadata(&at).is_ok_and(|m| m.len() == bytes.len() as u64) || crate::store::write(&at, &bytes).is_ok() {
            Some(Picture { path: at.to_string_lossy().into_owned(), wide, high })
        } else { None }
    }).collect()
}
/// Forty figures out of what it holds: the same mark the pictures of a folder have, so whoever looks for the names that are in use
/// (`snapshot::named`) finds these too, wherever they were saved.
fn name(bytes: &[u8]) -> String {
    let half = |salt: u8| { let mut h = DefaultHasher::new(); (salt, bytes).hash(&mut h); h.finish() };
    format!("{:016x}{:016x}{:08x}", half(1), half(2), bytes.len() as u32)
}
/// The name of one that is ours, to know that it is in use.
pub(crate) fn mark(path: &str) -> Option<String> {
    let at = Path::new(path);
    let name = at.file_stem()?.to_str()?;
    (name.len() == 40 && at.parent()?.file_name()? == FOLDER).then(|| name.to_owned())
}
/// Takes away the ones nothing names any more. A new one is left alone: what names it may not be saved yet.
pub(crate) fn tidy(home: &Path, held: &BTreeSet<String>) -> Done<()> {
    let folder = home.join(FOLDER);
    if !folder.is_dir() { return Ok(()); }
    let old = |p: &PathBuf| fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t > Duration::from_secs(86_400));
    for path in fs::read_dir(&folder).map_err(|e| e.to_string())?.flatten().map(|e| e.path()) {
        if path.file_stem().and_then(|n| n.to_str()).is_some_and(|n| n.len() == 40 && !held.contains(n)) && old(&path) { let _ = fs::remove_file(&path); }
    }
    Ok(())
}

/// What it is and how big, from its first bytes. None for what is not a picture that can be shown.
fn size(b: &[u8]) -> Option<(&'static str, u32, u32)> {
    let big = |at: usize, n: usize| b.get(at..at + n).map(|s| s.iter().fold(0u32, |a, x| a << 8 | *x as u32));
    let little = |at: usize, n: usize| b.get(at..at + n).map(|s| s.iter().rev().fold(0u32, |a, x| a << 8 | *x as u32));
    let (end, wide, high) = if b.starts_with(b"\x89PNG\r\n\x1a\n") { ("png", big(16, 4)?, big(20, 4)?) }
    else if b.starts_with(b"GIF8") { ("gif", little(6, 2)?, little(8, 2)?) }
    else if b.starts_with(b"RIFF") && b.get(8..12)? == b"WEBP" {
        match b.get(12..16)? {
            b"VP8X" => ("webp", little(24, 3)? + 1, little(27, 3)? + 1),
            b"VP8L" => { let bits = little(21, 4)?; ("webp", (bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1) }
            _ => ("webp", little(26, 2)? & 0x3fff, little(28, 2)? & 0x3fff),
        }
    }
    else if b.starts_with(b"\xff\xd8") {
        let mut at = 2;
        loop {
            while *b.get(at)? == 0xff && *b.get(at + 1)? == 0xff { at += 1; }
            if b[at] != 0xff { return None; }
            let kind = b[at + 1];
            // The piece that says how big it is. The other three of its row are tables.
            if matches!(kind, 0xc0..=0xcf) && !matches!(kind, 0xc4 | 0xc8 | 0xcc) { break ("jpg", big(at + 7, 2)?, big(at + 5, 2)?); }
            at += 2 + if matches!(kind, 0x01 | 0xd0..=0xd8) { 0 } else { big(at + 2, 2)? as usize };
        }
    }
    else { return None };
    (wide > 0 && high > 0).then_some((end, wide, high))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn png(wide: u32, high: u32, rest: &[u8]) -> Vec<u8> { [b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".as_slice(), &wide.to_be_bytes(), &high.to_be_bytes(), rest].concat() }
    fn block(bytes: &[u8]) -> Value { json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": base64::engine::general_purpose::STANDARD.encode(bytes)}}) }

    #[test]
    fn reads_the_size_of_each_kind() {
        assert_eq!(size(&png(1200, 800, b"")), Some(("png", 1200, 800)));
        assert_eq!(size(b"GIF89a\x40\x01\xf0\0"), Some(("gif", 320, 240)));
        // With what the camera wrote before it, and a table that looks like a size.
        assert_eq!(size(b"\xff\xd8\xff\xe1\0\x04ab\xff\xc4\0\x03x\xff\xc2\0\x11\x08\x01\xe0\x02\x80"), Some(("jpg", 640, 480)));
        assert_eq!(size(b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0\0\0\0\0\x7f\x02\0\xdf\x01\0"), Some(("webp", 640, 480)));
        for bad in [b"".as_slice(), b"\xff\xd8", b"\xff\xd8\xff\xe1\xff\xff", b"RIFF\0\0\0\0WEBP", b"<svg/>", &png(0, 9, b"")] { assert_eq!(size(bad), None); }
    }
    #[test]
    fn keeps_one_of_each_and_forgets_the_ones_nobody_names() {
        let home = std::env::temp_dir().join(format!("bruh-capturas-{}", crate::model::id()));
        let (a, b) = (png(10, 20, b"a"), png(30, 20, b"b"));
        let all = keep(&home, &json!([{"type": "text", "text": "x"}, block(&a), block(&b), block(&a), {"type": "image", "source": {"data": "%%"}}, {"type": "image", "data": base64::engine::general_purpose::STANDARD.encode(&b), "mimeType": "image/png"}]));
        assert_eq!(all.iter().map(|p| (p.wide, p.high)).collect::<Vec<_>>(), [(10, 20), (30, 20), (10, 20), (30, 20)]);
        assert!(all[0] == all[2] && all[1] == all[3] && fs::read(&all[0].path).unwrap() == a);
        assert_eq!(fs::read_dir(home.join(FOLDER)).unwrap().count(), 2);
        assert_eq!(Picture::of(Path::new(&all[1].path)), Some(all[1].clone()));
        let held = BTreeSet::from([mark(&all[0].path).unwrap()]);
        // Just made, it stays; a day later only the one that is named does.
        tidy(&home, &held).unwrap();
        assert!(Path::new(&all[1].path).exists());
        for p in &all[..2] { fs::File::options().write(true).open(&p.path).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(90_000)).unwrap(); }
        tidy(&home, &held).unwrap();
        assert!(Path::new(&all[0].path).exists() && !Path::new(&all[1].path).exists());
        assert!(keep(Path::new(""), &json!([block(&a)])).is_empty() && mark("/x/fotos/uno.png").is_none());
        let _ = fs::remove_dir_all(home);
    }
}
