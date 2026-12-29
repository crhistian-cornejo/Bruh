//! The two versions of a picture without a window: read, brought down for the list and compared point by point.
use gpui::{RenderImage, SvgRenderer};
use image::{Rgba, RgbaImage, imageops};
use std::{io::Cursor, sync::Arc};

/// No side of what is drawn is longer than this: the graphics card takes no more.
const LONGEST: u32 = 8_192;
/// More points than these are compared brought down: the share is the same and it takes a moment instead of seconds.
const MOST: f64 = 24_000_000.0;
/// A point that moves less than this in every colour looks the same: saving a JPEG again moves almost all of them a little.
const ALIKE: u8 = 12;

/// One version, open.
pub struct Open {
    /// Its real size, although what is kept is smaller.
    pub size: (u32, u32),
    pub weight: u64,
    pub pixels: RgbaImage,
}
/// Told by what is in it, never by its name. Nothing when it is of a kind the window does not know.
pub fn open(bytes: &[u8], vector: bool, svg: &SvgRenderer) -> Option<Open> {
    let weight = bytes.len() as u64;
    if vector {
        let drawn = svg.render_single_frame(bytes, 1.0).ok()?;
        let size = drawn.size(0);
        let (w, h) = (u32::try_from(size.width.0).ok()?, u32::try_from(size.height.0).ok()?);
        // It is drawn at twice its size, with the colours as the window wants them.
        let pixels = swapped(RgbaImage::from_raw(w, h, drawn.as_bytes(0)?.to_vec())?);
        return Some(Open { size: ((w / 2).max(1), (h / 2).max(1)), weight, pixels });
    }
    use image::ImageDecoder;
    let mut read = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?.into_decoder().ok()?;
    // Upright, as the camera says it was held.
    let held = read.orientation().ok()?;
    let mut all = image::DynamicImage::from_decoder(read).ok()?;
    all.apply_orientation(held);
    let size = (all.width(), all.height());
    if size.0 == 0 || size.1 == 0 { return None; }
    let pixels = if size.0.max(size.1) > LONGEST { all.thumbnail(LONGEST, LONGEST) } else { all }.into_rgba8();
    Some(Open { size, weight, pixels })
}
fn swapped(mut all: RgbaImage) -> RgbaImage {
    for p in all.chunks_exact_mut(4) { p.swap(0, 2); }
    all
}
/// As the window draws it.
pub fn drawn(all: RgbaImage) -> Arc<RenderImage> { Arc::new(RenderImage::new(vec![image::Frame::new(swapped(all))])) }
/// Small enough for the list, with its shape.
pub fn small(all: &RgbaImage, wide: f32, high: f32) -> RgbaImage {
    let (w, h) = all.dimensions();
    let k = (wide / w as f32).min(high / h as f32);
    if k >= 0.8 { return all.clone(); }
    crate::shown::smaller(all, ((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1))
}

/// Whether something of it lets what is behind through, and then whether what is seen is dark: the ground it goes on is the
/// other one, so that a white logo is not lost on white.
pub fn clear(all: &[&RgbaImage]) -> Option<bool> {
    let (mut seen, mut light, mut through) = (0u64, 0u64, false);
    for p in all.iter().flat_map(|i| i.pixels()) {
        let a = p[3] as u64;
        through |= p[3] < 250;
        seen += a;
        light += (p[0] as u64 * 3 + p[1] as u64 * 6 + p[2] as u64) / 10 * a;
    }
    through.then(|| seen == 0 || light / seen < 128)
}

/// The box both are seen in, in points of the picture, and how large each one is in it. Two of the same shape fill it whatever
/// their sizes, as the same picture exported larger; with other shapes each goes at its size from the same corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame { pub size: (f32, f32), pub before: (f32, f32), pub after: (f32, f32) }
impl Frame {
    pub fn of(before: Option<(u32, u32)>, after: Option<(u32, u32)>) -> Frame {
        let real = |s: (u32, u32)| (s.0.max(1) as f32, s.1.max(1) as f32);
        match (before.map(real), after.map(real)) {
            (Some(a), Some(b)) => {
                let size = (a.0.max(b.0), a.1.max(b.1));
                if alike(a, b) { Frame { size, before: size, after: size } } else { Frame { size, before: a, after: b } }
            }
            (one, other) => { let size = one.or(other).unwrap_or((1.0, 1.0)); Frame { size, before: size, after: size } }
        }
    }
}
/// The same shape, but for the rounding of a point.
fn alike(a: (f32, f32), b: (f32, f32)) -> bool {
    let k = b.0 / a.0;
    (a.1 * k - b.1).abs() <= k.max(1.0)
}

/// What share of the points changed, and the picture that shows which: the new version in greys, and in `ink` what is not as it
/// was. `ground` is what shows through it.
pub fn changed(before: &Open, after: &Open, ink: [u8; 3], ground: [u8; 3]) -> (f32, RgbaImage) {
    let frame = Frame::of(Some(before.size), Some(after.size));
    // Two of the same shape are compared at the smaller size: enlarging one would invent changes at every edge.
    let same = frame.before == frame.after;
    let mut size = if same && after.size.0 > before.size.0 { real(before.size) } else if same { real(after.size) } else { frame.size };
    let k = (MOST / (size.0 as f64 * size.1 as f64)).sqrt().min(LONGEST as f64 / size.0.max(size.1) as f64).min(1.0) as f32;
    size = (size.0 * k, size.1 * k);
    let whole = |v: f32| (v.round() as u32).max(1);
    let (wide, high) = (whole(size.0), whole(size.1));
    let fitted = |one: &Open, part: (f32, f32)| {
        let (w, h) = if same { (wide, high) } else { (whole(part.0 * k), whole(part.1 * k)) };
        if one.pixels.dimensions() == (w, h) { one.pixels.clone() }
        else if w <= one.pixels.width() && h <= one.pixels.height() { crate::shown::smaller(&one.pixels, w, h) }
        else { imageops::resize(&one.pixels, w, h, imageops::FilterType::Triangle) }
    };
    let (old, new) = (fitted(before, frame.before), fitted(after, frame.after));
    let (mut all, mut moved) = (0u64, 0u64);
    let made = RgbaImage::from_fn(wide, high, |x, y| {
        let (a, b) = (old.get_pixel_checked(x, y), new.get_pixel_checked(x, y));
        // A corner neither of them reaches is of no picture.
        let Some(seen) = b.or(a) else { return Rgba([ground[0], ground[1], ground[2], 255]) };
        all += 1;
        let far = match (a, b) { (Some(a), Some(b)) => apart(a, b), _ => 255 };
        let grey = (seen[0] as u32 * 3 + seen[1] as u32 * 6 + seen[2] as u32) / 10;
        // The greys stay back, close to the ground, so that the changes are what is seen first.
        let over = |c: usize| { let g = ground[c] as u32; (g * (255 - seen[3] as u32 * 2 / 5) + grey * (seen[3] as u32 * 2 / 5)) / 255 };
        let back = [over(0), over(1), over(2)];
        if far <= ALIKE { return Rgba([back[0] as u8, back[1] as u8, back[2] as u8, 255]); }
        moved += 1;
        let strong = 140 + far as u32 * 115 / 255;
        let mix = |c: usize| ((back[c] * (255 - strong) + ink[c] as u32 * strong) / 255) as u8;
        Rgba([mix(0), mix(1), mix(2), 255])
    });
    (moved as f32 / all.max(1) as f32, made)
}
fn real(s: (u32, u32)) -> (f32, f32) { (s.0 as f32, s.1 as f32) }
/// How far apart two points look. Each colour counts by how much of it is seen: what is wholly clear has none.
fn apart(a: &Rgba<u8>, b: &Rgba<u8>) -> u8 {
    let seen = |p: &Rgba<u8>, c: usize| (p[c] as u32 * p[3] as u32 / 255) as u8;
    (0..3).map(|c| seen(a, c).abs_diff(seen(b, c))).max().unwrap_or(0).max(a[3].abs_diff(b[3]))
}

/// «22 % de los píxeles cambió». Nothing is called equal when something changed, nor whole when something stayed.
pub fn told(share: f32) -> String {
    let part = share * 100.0;
    if share <= 0.0 { t!("No se ve ningún cambio").into() }
    else if part < 1.0 { t!("Cambió menos del 1 % de los píxeles").into() }
    else { tf!("Cambió el {part} % de los píxeles", part = if share < 1.0 { part.round().min(99.0) } else { 100.0 }) }
}
/// «+2 %»: how much more or less it weighs, when it is seen in a whole number.
pub fn heavier(before: u64, after: u64) -> Option<String> {
    let by = ((after as f64 / before.max(1) as f64 - 1.0) * 100.0).round();
    (by != 0.0).then(|| if by > 0.0 { format!("+{by} %") } else { format!("−{} %", -by) })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn one(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Open { Open { size: (w, h), weight: 1, pixels: RgbaImage::from_fn(w, h, |x, y| Rgba(f(x, y))) } }
    const INK: [u8; 3] = [255, 0, 0];
    const PAPER: [u8; 3] = [255; 3];
    #[test]
    fn it_counts_what_changed_and_marks_it() {
        let plain = one(10, 10, |_, _| [100, 100, 100, 255]);
        let (share, made) = changed(&plain, &one(10, 10, |x, _| if x < 2 { [250, 100, 100, 255] } else { [103, 98, 100, 255] }), INK, PAPER);
        assert_eq!(share, 0.2);
        let (marked, still) = (made.get_pixel(0, 0), made.get_pixel(5, 5));
        assert!(marked[0] > marked[1] + 80 && still[0] == still[1]);
        assert_eq!(changed(&plain, &plain, INK, PAPER).0, 0.0);
        // The colour of what is not seen says nothing.
        assert_eq!(changed(&one(4, 4, |_, _| [255, 0, 0, 0]), &one(4, 4, |_, _| [0, 0, 255, 0]), INK, PAPER).0, 0.0);
    }
    #[test]
    fn the_same_picture_larger_did_not_change_and_one_of_another_shape_did() {
        let grey = |w, h| one(w, h, |_, _| [90, 90, 90, 255]);
        assert_eq!(changed(&grey(10, 6), &grey(20, 12), INK, PAPER).0, 0.0);
        assert_eq!(Frame::of(Some((1260, 684)), Some((2520, 1368))), Frame { size: (2520.0, 1368.0), before: (2520.0, 1368.0), after: (2520.0, 1368.0) });
        // Half as high again: a third of what there is now is new.
        assert!((changed(&grey(10, 10), &grey(10, 15), INK, PAPER).0 - 1.0 / 3.0).abs() < 1e-4);
        // The corner that neither reaches does not count.
        assert!((changed(&grey(10, 20), &grey(20, 10), INK, PAPER).0 - 2.0 / 3.0).abs() < 1e-4);
        assert_eq!(Frame::of(None, Some((8, 4))).size, (8.0, 4.0));
    }
    #[test]
    fn a_white_logo_goes_on_dark() {
        let logo = |c: u8| one(4, 4, move |x, _| [c, c, c, if x < 2 { 255 } else { 0 }]);
        assert_eq!(clear(&[&logo(255).pixels]), Some(false));
        assert_eq!(clear(&[&logo(0).pixels]), Some(true));
        assert_eq!(clear(&[&one(4, 4, |_, _| [0, 0, 0, 255]).pixels]), None);
    }
    #[test]
    fn the_words_do_not_round_a_change_away() {
        assert!(told(0.001).contains("menos del 1"));
        assert_eq!((told(0.224), told(0.999)), ("Cambió el 22 % de los píxeles".into(), "Cambió el 99 % de los píxeles".into()));
        assert_eq!((heavier(948_400, 962_900), heavier(100, 50), heavier(1000, 1001)), (Some("+2 %".into()), Some("−50 %".into()), None));
    }
}
