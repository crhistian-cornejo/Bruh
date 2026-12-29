//! The picture a project already has of itself, as `ProjectLogo.swift` looks for it. Never on the thread of the window.
use std::path::{Path, PathBuf};

const SKIPPED: [&str; 17] = ["node_modules", ".git", ".build", "build", "build.noindex", "dist", "out", ".next", "target", "Pods", "DerivedData", ".claude", "vendor", "venv", ".venv", "__pycache__", "coverage"];
const KINDS: [&str; 6] = ["png", "svg", "ico", "jpg", "jpeg", "webp"];

/// How much a file looks like the picture of the project: a logo or an icon, then the website's.
pub fn score(name: &str, depth: i32) -> Option<i32> {
    let lower = name.to_lowercase();
    let (stem, kind) = lower.rsplit_once('.')?;
    if !KINDS.contains(&kind) { return None; }
    let base = if ["logo", "icon", "appicon", "app-icon", "app_icon"].contains(&stem) { 85 }
        else if ["logo", "icon-", "icon_", "icon@"].iter().any(|p| stem.starts_with(p)) { 75 }
        else if stem.starts_with("apple-touch-icon") { 70 }
        else if stem.starts_with("favicon") { if kind == "ico" { 50 } else { 60 } }
        else { return None };
    Some(base - depth * 5)
}
fn size(path: &Path) -> u64 { std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) }
/// The best picture within three folders of the project.
pub fn find(folder: &Path) -> Option<PathBuf> {
    fn look(dir: &Path, depth: i32, best: &mut Option<(PathBuf, i32)>, seen: &mut u32) {
        if depth > 3 || *seen > 20_000 { return; }
        let Ok(all) = std::fs::read_dir(dir) else { return };
        for entry in all.flatten() {
            *seen += 1;
            let (name, path) = (entry.file_name().to_string_lossy().into_owned(), entry.path());
            if name.starts_with('.') && name != ".github" { continue; }
            let mut take = |path: PathBuf, points: i32| if points > best.as_ref().map_or(0, |b| b.1) && size(&path) < 8 << 20 && !bruh_core::cloud::away(&path) { *best = Some((path, points)) };
            if path.is_dir() {
                if name == "AppIcon.appiconset" {
                    let png = std::fs::read_dir(&path).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"))).max_by_key(|p| size(p));
                    if let Some(png) = png { take(png, 95 - depth * 5); }
                } else if !SKIPPED.contains(&name.as_str()) && !name.ends_with(".app") && !name.to_lowercase().contains("demo") && !name.to_lowercase().contains("test") { look(&path, depth + 1, best, seen); }
            } else if let Some(points) = score(&name, depth) { take(path, points); }
        }
    }
    let mut best = None;
    look(folder, 0, &mut best, &mut 0);
    best.map(|b| b.0)
}

/// The side of a finished tile, in pixels: twice what the sharpest of the screens shows.
const SIDE: u32 = 60;
/// How much of the tile the drawing of a logo with no ground of its own takes.
const FILL: f32 = 0.76;
type Raw<'a> = image::ImageBuffer<image::Rgba<u8>, &'a [u8]>;

/// The picture of a project made into a tile: what is empty around it goes, and what is left fills the square. One that brings
/// its ground keeps it to the edges. One drawn on nothing gets a ground of its own colour, never a white plate, and one of a
/// single dark ink is turned to white on it.
pub fn tile(whole: &gpui::RenderImage) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let size = whole.size(0);
    let raw = Raw::from_raw(size.width.0 as u32, size.height.0 as u32, whole.as_bytes(0)?)?;
    Some(std::sync::Arc::new(gpui::RenderImage::new(vec![image::Frame::new(face(&raw)?)])))
}
/// The same over its pixels, whichever the order of the colours: it treats the three alike.
fn face(raw: &Raw) -> Option<image::RgbaImage> {
    let seen = |x: u32, y: u32| raw.get_pixel(x, y)[3] > 24;
    let (wide, high) = raw.dimensions();
    let (mut l, mut t, mut r, mut b) = (wide, high, 0, 0);
    for y in 0..high { for x in 0..wide { if seen(x, y) { l = l.min(x); t = t.min(y); r = r.max(x + 1); b = b.max(y + 1); } } }
    if r <= l || b <= t { return None; }
    let (w, h) = (r - l, b - t);
    let (mut sum, mut square, mut whole) = ([0f64; 3], [0f64; 3], 0f64);
    // The strongest of its colours speaks for it better than the mean of all, which is always a mud.
    let (mut strong, mut weight) = ([0f64; 3], 0f64);
    for y in t..b { for x in l..r {
        let p = raw.get_pixel(x, y);
        let a = p[3] as f64 / 255.0;
        let c = [p[0] as f64, p[1] as f64, p[2] as f64];
        let vivid = (c.iter().cloned().fold(0.0, f64::max) - c.iter().cloned().fold(255.0, f64::min)) / 255.0;
        for n in 0..3 { sum[n] += c[n] * a; square[n] += c[n] * c[n] * a; strong[n] += c[n] * a * vivid * vivid; }
        whole += a; weight += a * vivid * vivid;
    } }
    let mean = sum.map(|s| s / whole);
    let spread = (0..3).map(|n| (square[n] / whole - mean[n] * mean[n]).max(0.0).sqrt()).fold(0.0, f64::max);
    let light = mean.iter().sum::<f64>() / 765.0;
    let grounded = whole / (w as f64 * h as f64) > 0.86 && (w as f32 / h as f32 - 1.0).abs() < 0.25;
    let side = SIDE as f32;
    let mut out = image::RgbaImage::new(SIDE, SIDE);
    if grounded {
        // Its edge goes on under the corners it had cut.
        let edge = { let (mut s, mut n) = ([0u64; 3], 0u64);
            for i in 0..w { for (x, y) in [(l + i, t), (l + i, b - 1)] { let p = raw.get_pixel(x, y); if p[3] > 240 { for k in 0..3 { s[k] += p[k] as u64; } n += 1; } } }
            if n == 0 { mean } else { s.map(|v| v as f64 / n as f64) } };
        let scale = side / w.min(h) as f32;
        lay(&mut out, raw, (l, t, w, h), scale, None, |_| edge);
        return Some(out);
    }
    let one_ink = spread < 26.0;
    let own = if weight / whole > 0.02 { strong.map(|s| s / weight) } else { mean };
    let white = one_ink && light < 0.72;
    // Under white its own colour, deep enough to be read; under a light logo the same hue almost at night; under a dark one of many
    // colours, its hue in a middle tone.
    let top = own.iter().cloned().fold(1.0, f64::max);
    let to = |level: f64| own.map(|c| if top < 40.0 { level } else { (c * 0.8 + top * 0.2) / top * level });
    let ground = if white { if top < 90.0 { to(58.0) } else { to(top.min(196.0)) } } else if light > 0.4 { to(52.0) } else { to(206.0) };
    let scale = side * FILL / w.max(h) as f32;
    lay(&mut out, raw, (l, t, w, h), scale, white.then_some([255.0; 3]), |y| { let k = 1.14 - 0.3 * y as f64; ground.map(|c| (c * k).min(255.0)) });
    Some(out)
}
/// Paints the part of a picture in the middle of the tile, over a ground that may change from top to bottom.
fn lay(out: &mut image::RgbaImage, raw: &Raw, (l, t, w, h): (u32, u32, u32, u32), scale: f32, ink: Option<[f64; 3]>, ground: impl Fn(f32) -> [f64; 3]) {
    let side = SIDE as f32;
    let (left, top) = ((side - w as f32 * scale) / 2.0, (side - h as f32 * scale) / 2.0);
    for (x, y, to) in out.enumerate_pixels_mut() {
        let under = ground(y as f32 / side);
        // The mean of a few points inside of each pixel, more the bigger the picture is.
        let steps = ((1.0 / scale).ceil() as u32).clamp(3, 12);
        let (mut sum, mut seen) = ([0f64; 3], 0f64);
        for j in 0..steps { for i in 0..steps {
            let at = |n: u32, k: u32, from: f32| (n as f32 + (k as f32 + 0.5) / steps as f32 - from) / scale;
            let (sx, sy) = (at(x, i, left), at(y, j, top));
            if sx < 0.0 || sy < 0.0 || sx >= w as f32 || sy >= h as f32 { continue; }
            let p = raw.get_pixel(l + sx as u32, t + sy as u32);
            let a = p[3] as f64 / 255.0;
            for n in 0..3 { sum[n] += ink.map_or(p[n] as f64, |k| k[n]) * a; }
            seen += a;
        } }
        let all = (steps * steps) as f64;
        let c = |n: usize| ((sum[n] + under[n] * (all - seen)) / all).round().clamp(0.0, 255.0) as u8;
        *to = image::Rgba([c(0), c(1), c(2), 255]);
    }
}

#[cfg(test)]
mod tests {
    use super::{Raw, SIDE, face};
    fn drawn(side: u32, of: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> { (0..side * side).flat_map(|n| of(n % side, n / side)).collect() }
    #[test]
    fn a_logo_fills_its_tile_and_never_sits_on_white() {
        // A black drawing on nothing, small in a corner: white, in the middle, on a dark ground.
        let raw = drawn(100, |x, y| if (10..30).contains(&x) && (10..30).contains(&y) && (x + y) % 40 > 9 { [0, 0, 0, 255] } else { [0; 4] });
        let out = face(&Raw::from_raw(100, 100, &raw).unwrap()).unwrap();
        assert!(out.get_pixel(0, 0)[0] < 90 && out.pixels().all(|p| p[3] == 255));
        // One with its ground reaches the four corners with it, also where they were cut.
        let raw = drawn(100, |x, y| if x < 10 || y < 10 || x >= 90 || y >= 90 || (x < 14 && y < 14) { [0; 4] } else if (40..60).contains(&x) { [255; 4] } else { [200, 30, 30, 255] });
        let out = face(&Raw::from_raw(100, 100, &raw).unwrap()).unwrap();
        assert!([(0, 30), (SIDE - 1, SIDE - 1)].iter().all(|&(x, y)| out.get_pixel(x, y)[0] >= 195 && out.get_pixel(x, y)[1] < 120), "{:?}", out.get_pixel(0, 30));
        // Nothing drawn, nothing to show.
        assert!(face(&Raw::from_raw(4, 4, &[0u8; 64][..]).unwrap()).is_none());
    }
}
