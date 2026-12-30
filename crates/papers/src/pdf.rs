//! A PDF: how it looks, what it says and where on the page each word is. All of it in Rust, so the Mac and Windows show the same.
use crate::{Done, fold::Folded};
use hayro::{PixmapSettings, RenderCache, RenderSettings, hayro_interpret::{BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask, font::{Glyph, GlyphRun}, hayro_cmap::BfString, interpret_page, util::TransformExt},
    hayro_syntax::{LoadPdfError, Pdf}, kurbo::{Affine, BezPath, Point, Rect, Shape}, vello_cpu::color::palette::css::WHITE};
use std::{collections::HashMap, io::Read, path::Path, sync::{Arc, Mutex}};

/// The most that is read into memory.
const HEAVY: u64 = 300_000_000;
/// The longest side of a page that is drawn, in pixels.
const LONGEST: f32 = 4096.0;

/// A piece of the page, in points from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
/// A place where something is said.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// From 0.
    pub page: usize,
    /// One for each line it goes through.
    pub spots: Vec<Spot>,
    /// The words around it, and where it is among them, in bytes.
    pub around: String, pub at: std::ops::Range<usize>,
}
/// What a page says. `spots` has the place of each letter of `text`, by its byte; what was put in between has none.
#[derive(Default)]
pub struct Words { pub text: String, spots: Vec<(usize, Spot)> }
/// A page drawn: RGBA, without transparency.
pub struct Picture { pub width: u32, pub height: u32, pub rgba: Vec<u8> }

pub struct Paper { pdf: Pdf, sizes: Vec<(f32, f32)>, words: Mutex<HashMap<usize, Arc<Words>>> }
impl Paper {
    pub fn open(path: &Path) -> Done<Paper> {
        let size = std::fs::metadata(path).map_err(|_| t!("El archivo ya no está donde estaba."))?.len();
        if let Some(app) = iwork(path) { return Paper::read(preview(path, app)?); }
        if size > HEAVY { return Err(t!("Es demasiado grande para leerlo aquí. Ábrelo en su app.").into()); }
        Paper::read(std::fs::read(path).map_err(|e| e.to_string())?)
    }
    pub fn read(data: Vec<u8>) -> Done<Paper> {
        // A broken document must not take the app with it.
        let pdf = guarded(move || Pdf::new(data)).ok_or(t!("El PDF está dañado."))?.map_err(|e| match e { LoadPdfError::Decryption(_) => t!("El PDF tiene contraseña. Ábrelo en su app."), LoadPdfError::Invalid => t!("El PDF está dañado o no es un PDF.") })?;
        let sizes: Vec<_> = guarded(|| pdf.pages().iter().map(|p| p.render_dimensions()).collect()).ok_or(t!("El PDF está dañado."))?;
        if sizes.is_empty() { return Err(t!("El PDF no tiene páginas.").into()); }
        Ok(Paper { pdf, sizes, words: Mutex::default() })
    }
    /// The size of each page, in points.
    pub fn sizes(&self) -> &[(f32, f32)] { &self.sizes }
    pub fn len(&self) -> usize { self.sizes.len() }
    pub fn is_empty(&self) -> bool { self.sizes.is_empty() }

    /// The page, `width` pixels wide.
    pub fn draw(&self, page: usize, width: f32) -> Option<Picture> {
        let (w, h) = *self.sizes.get(page)?;
        let scale = (width / w.max(1.0)).min(LONGEST / w.max(h).max(1.0)).max(0.01);
        guarded(|| {
            let cache = RenderCache::new();
            let map = hayro::render(&self.pdf.pages()[page], &cache, &InterpreterSettings::default(), &RenderSettings { hinting: false, ..Default::default() }, &PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE });
            // On white nothing is see-through, so what comes multiplied is already the colour.
            Picture { width: map.width().into(), height: map.height().into(), rgba: map.data_as_u8_slice().to_vec() }
        })
    }
    /// What the page says, kept once read.
    pub fn words(&self, page: usize) -> Arc<Words> {
        if let Some(found) = self.words.lock().unwrap().get(&page) { return found.clone(); }
        let found = Arc::new(self.listen(page));
        self.words.lock().unwrap().insert(page, found.clone());
        found
    }
    fn listen(&self, page: usize) -> Words {
        if page >= self.len() { return Words::default(); }
        guarded(|| {
            let page = &self.pdf.pages()[page];
            let (w, h) = page.render_dimensions();
            let mut ear = Ear::default();
            let mut context = Context::new(page.initial_transform(true).to_kurbo(), Rect::new(0.0, 0.0, w.into(), h.into()), &InterpreterCache::new(), page.xref(), InterpreterSettings::default());
            interpret_page(page, &mut context, &mut ear);
            ear.words
        }).unwrap_or_default()
    }
    /// Whether it has letters at all. A scanned one is only pictures.
    pub fn speaks(&self) -> bool { (0..self.len().min(8)).any(|p| !self.words(p).text.trim().is_empty()) }
    /// Every place that says it, without minding capitals, accents nor where a line ends.
    pub fn find(&self, what: &str, most: usize) -> Vec<Hit> {
        let what = Folded::new(what);
        let mut out = vec![];
        if what.text.is_empty() { return out; }
        for page in 0..self.len() {
            let words = self.words(page);
            for range in Folded::new(&words.text).find(&what.text) {
                let (around, at) = crate::fold::around(&words.text, range.clone(), 90);
                out.push(Hit { page, spots: words.spots(range), around, at });
                if out.len() == most { return out; }
            }
        }
        out
    }
}
/// Pages, Numbers and Keynote are read through the PDF they may carry of themselves.
fn iwork(path: &Path) -> Option<&'static str> { match path.extension()?.to_str()?.to_lowercase().as_str() { "pages" => Some("Pages"), "numbers" => Some("Numbers"), "key" => Some("Keynote"), _ => None } }
const PREVIEW: &str = "QuickLook/Preview.pdf";
fn preview(path: &Path, app: &str) -> Done<Vec<u8>> {
    let none = || tf!("Este documento de {app} no trae vista en PDF. Expórtalo a PDF y adjúntalo.", app = app);
    let mut out = vec![];
    if path.is_dir() {
        // The old ones are folders. A link inside must not lead out of the document.
        let (base, at) = (path.canonicalize().map_err(|e| e.to_string())?, path.join(PREVIEW).canonicalize().map_err(|_| none())?);
        if !at.starts_with(&base) { return Err(none()); }
        std::fs::File::open(at).map_err(|_| none())?.take(HEAVY + 1).read_to_end(&mut out).map_err(|e| e.to_string())?;
    } else {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(path).map_err(|_| t!("El archivo ya no está donde estaba."))?).map_err(|_| tf!("No es un documento de {app} que pueda abrir.", app = app))?;
        zip.by_name(PREVIEW).map_err(|_| none())?.take(HEAVY + 1).read_to_end(&mut out).map_err(|e| e.to_string())?;
    }
    if out.len() as u64 > HEAVY { return Err(t!("Es demasiado grande para leerlo aquí. Ábrelo en su app.").into()); }
    Ok(out)
}
/// The reader of others may stop at something it did not expect.
fn guarded<T>(work: impl FnOnce() -> T) -> Option<T> { std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).ok() }

impl Words {
    /// Whether what it ends with leaves a gap before `next` that is not a space.
    fn narrow(&self, next: &str) -> bool {
        let mut back = self.text.bytes().rev();
        match back.next() { Some(b'1') => !next.starts_with(char::is_alphabetic), Some(b'.' | b',') => next.starts_with(|c: char| c.is_ascii_digit()) && back.next().is_some_and(|b| b.is_ascii_digit()), _ => false }
    }
    /// The letter nearest to a point of the page, as a place between letters of `text`, and whether the point is over a word.
    /// The line counts more than the distance along it: past the end of one, it is its end.
    pub fn near(&self, x: f32, y: f32) -> Option<(usize, bool)> {
        let away = |s: &Spot| ((s.y - y).max(y - s.y - s.h).max(0.0), (s.x - x).max(x - s.x - s.w).max(0.0));
        let (at, spot) = self.spots.iter().min_by(|a, b| { let far = |s: &Spot| { let (v, h) = away(s); v * 6.0 + h }; far(&a.1).total_cmp(&far(&b.1)) })?;
        let (v, h) = away(spot);
        // A drawn letter may be written as several, all in one place: past its middle, after the last of them.
        let end = || self.spots.iter().skip_while(|s| s.0 < *at).take_while(|s| s.1 == *spot).last().map_or(*at, |s| s.0 + self.text[s.0..].chars().next().map_or(0, char::len_utf8));
        Some((if x > spot.x + spot.w / 2.0 { end() } else { *at }, v < 2.0 && h < spot.h * 0.6))
    }
    /// The boxes to paint over a part of the text: the letters of a line, in one.
    pub fn spots(&self, range: std::ops::Range<usize>) -> Vec<Spot> {
        let from = self.spots.partition_point(|s| s.0 < range.start);
        let mut out: Vec<Spot> = vec![];
        for (_, s) in self.spots[from..].iter().take_while(|s| s.0 < range.end) {
            match out.last_mut() {
                Some(o) if (o.y + o.h / 2.0 - s.y - s.h / 2.0).abs() < o.h.max(s.h) * 0.5 && s.x >= o.x - 1.0 && s.x - (o.x + o.w) < s.h * 2.0 => {
                    let (right, bottom, top) = ((o.x + o.w).max(s.x + s.w), (o.y + o.h).max(s.y + s.h), o.y.min(s.y));
                    (o.w, o.y, o.h) = (right - o.x, top, bottom - top);
                }
                _ => out.push(*s),
            }
        }
        out
    }
}

/// Hears the page instead of drawing it.
#[derive(Default)]
struct Ear { words: Words, last: Option<Last> }
/// Where the last letter ended, its line and its size.
struct Last { right: f64, y: f64, size: f64 }
impl Ear {
    fn hear(&mut self, glyph: &Glyph<'_>, place: Affine) {
        let Some(said) = glyph.as_unicode() else { return };
        let said = match said { BfString::Char(c) => c.to_string(), BfString::String(s) => s };
        let start = place * Point::ZERO;
        let size = (place * Point::new(0.0, 1000.0) - start).hypot();
        if !size.is_finite() || size < 0.5 { return; }
        let ink = match glyph { Glyph::Outline(g) => g.outline().bounding_box(), Glyph::Type3(_) => Rect::ZERO };
        let right = if ink.width() > 0.0 { (place * Point::new(ink.x1, 0.0)).x } else { start.x + size * 0.45 };
        if said.trim().is_empty() {
            if !self.words.text.ends_with([' ', '\n']) && self.last.is_some() { self.words.text.push(' '); }
            return;
        }
        if let Some(l) = &self.last {
            let (gap, drop) = (start.x - l.right, (start.y - l.y).abs());
            let tall = l.size.max(size);
            if drop > tall * 0.45 || gap < -tall * 1.5 {
                let end = self.words.text.trim_end().len();
                self.words.text.truncate(end);
                // A wide gap is another paragraph.
                self.words.text.push_str(if drop > tall * 1.9 || gap > tall * 6.0 { "\n\n" } else { "\n" });
            }
            // The ink of a «1» ends well before its place does: «120» is not «1 20». A real space after it is wider still. So does the
            // one of the point between two figures: «37.840» is not «37. 840».
            else if gap > tall * if self.words.narrow(&said) { 0.38 } else { 0.17 } && !self.words.text.ends_with(' ') { self.words.text.push(' '); }
        }
        let spot = Spot { x: start.x as f32, y: (start.y - size * 0.78) as f32, w: (right - start.x).max(size * 0.1) as f32, h: size as f32 };
        for c in said.chars() {
            let at = self.words.text.len();
            self.words.text.push_str(plain(c));
            if plain(c).is_empty() { self.words.text.push(c); }
            self.words.spots.push((at, spot));
        }
        self.last = Some(Last { right, y: start.y, size });
    }
}
/// The letters that are drawn joined, apart.
fn plain(c: char) -> &'static str { match c { 'ﬀ' => "ff", 'ﬁ' => "fi", 'ﬂ' => "fl", 'ﬃ' => "ffi", 'ﬄ' => "ffl", _ => "" } }
impl<'a> Device<'a> for Ear {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) { for g in run.glyphs() { self.hear(g, props.transform * g.transform()); } }
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A narrow «1» leaves a gap that is not a space.
    #[test]
    fn a_figure_with_ones_is_one_word() {
        let line = "BT /F1 12 Tf 72 700 Td (Son 120 y 11.18 % de 1 200, no 37.840 ni 12,50. 3 al) Tj ET";
        let parts = ["<</Type/Catalog/Pages 2 0 R>>".to_owned(), "<</Type/Pages/Count 1/Kids[4 0 R]>>".into(), "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".into(), "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Resources<</Font<</F1 3 0 R>>>>/Contents 5 0 R>>".into(), format!("<</Length {}>>stream\n{line}\nendstream", line.len())];
        let (mut out, mut table) = ("%PDF-1.4\n".to_owned(), "xref\n0 6\n0000000000 65535 f \n".to_owned());
        for (n, part) in parts.iter().enumerate() { table += &format!("{:010} 00000 n \n", out.len()); out += &format!("{} 0 obj{part}endobj\n", n + 1); }
        let at = out.len();
        out += &format!("{table}trailer<</Size 6/Root 1 0 R>>\nstartxref\n{at}\n%%EOF");
        let path = std::env::temp_dir().join(format!("bruh-unos-{}.pdf", std::process::id()));
        std::fs::write(&path, out).unwrap();
        let words = Paper::open(&path).unwrap().words(0);
        std::fs::remove_file(path).unwrap();
        assert_eq!(words.text, "Son 120 y 11.18 % de 1 200, no 37.840 ni 12,50. 3 al");
        // Before the line, on it, past its end and far under it.
        let line = words.spots(0..words.text.len())[0];
        let mid = line.y + line.h / 2.0;
        assert_eq!((words.near(0.0, mid), words.near(line.x + 1.0, mid)), (Some((0, false)), Some((0, true))));
        assert_eq!((words.near(600.0, mid), words.near(600.0, 700.0)), (Some((words.text.len(), false)), Some((words.text.len(), false))));
        assert!(Words::default().near(1.0, 1.0).is_none());
    }
}
