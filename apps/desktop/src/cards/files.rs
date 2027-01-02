//! What an answer hands over, loose under the message (`FileCard.swift`, `FileMenu.swift`). What is known of each file is
//! read away from the window.
use crate::speech::tip::Named as _;
use super::{Answer, code, document, media};
use crate::{feel::tap, look::*, typing::sheets};
use gpui::{prelude::*, *};
use gpui_component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use std::{collections::{HashMap, VecDeque}, io, ops::Range, path::{Path, PathBuf}, rc::Rc, time::Duration};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Media { Image, Audio, Video, Other }
pub fn kind(path: &Path) -> Media {
    let end = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match end.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "heic" | "heif" | "svg" | "ico" => Media::Image,
        "mp3" | "m4a" | "wav" | "aac" | "flac" | "aif" | "aiff" | "caf" | "ogg" | "opus" | "wma" => Media::Audio,
        "mp4" | "mov" | "m4v" | "avi" | "mkv" | "webm" | "mpg" | "mpeg" | "wmv" => Media::Video,
        _ => Media::Other,
    }
}
/// A file that would run something has no preview.
pub fn runs(path: &Path) -> bool {
    let end = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    ["app", "command", "sh", "zsh", "bash", "scpt", "workflow", "pkg", "dmg", "exe", "msi", "bat", "cmd", "ps1", "vbs", "lnk", "scr", "com", "reg", "jar"].contains(&end.as_str())
}
/// What would run is only shown in its folder. It looks inside the file, so it is asked on a click and never while drawing.
pub fn open(path: &Path, cx: &mut App) { if runs(path) || bruh_hands::files::runs(path) { cx.reveal_path(path) } else { cx.open_with_system(path) } }

/// «0:07», «3:05», «1:02:03».
pub fn clock(seconds: f64) -> String {
    let s = if seconds.is_finite() && seconds > 0.0 { seconds as u64 } else { 0 };
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
/// As Finder writes a size.
pub fn weight(bytes: u64) -> String {
    match bytes {
        0..=999 => tf!("{bytes} bytes", bytes = bytes),
        1_000..=999_999 => format!("{} KB", (bytes as f64 / 1e3).round()),
        1_000_000..=999_999_999 => format!("{} MB", super::spec::number(bytes as f64 / 1e6, 1)),
        _ => format!("{} GB", super::spec::number(bytes as f64 / 1e9, 2)),
    }
}

#[derive(Clone)]
pub struct Fact {
    pub path: PathBuf, pub kind: Media, pub size: u64, pub folder: bool, /** What a folder holds, without what is hidden. */ pub items: usize, /** It stands for several that were handed over, and opens into them. */ pub bundle: bool, pub title: Option<String>,
    /// Width over height, of a picture.
    pub ratio: f32,
    pub length: f64, pub cover: Option<PathBuf>,
}
impl Fact {
    pub fn name(&self) -> String { filename(&self.path) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FileError { Denied, Missing, Other }

impl From<io::Error> for FileError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::PermissionDenied => Self::Denied,
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => Self::Missing,
            _ => Self::Other,
        }
    }
}
impl FileError {
    pub(super) fn message(self, path: &Path) -> String {
        match self {
            Self::Denied => t!("Falta el acceso").into(),
            Self::Missing => t!("El archivo ya no está donde estaba.").into(),
            Self::Other => tf!("No se pudo leer «{}».", filename(path)),
        }
    }
}

fn filename(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

enum State { Loading, Ready(Fact), Failed(FileError) }
struct Slot { id: usize, path: PathBuf, kind: Media, state: State }

/// One position per occurrence, including while the disk is busy or a file is unavailable.
#[derive(Default)]
pub struct Handed {
    slots: Vec<Slot>,
    next_id: usize,
    all: bool,
    pub stack: media::Stack,
}
impl Handed {
    fn arrange(&mut self, files: &[String]) -> Option<Vec<(usize, PathBuf)>> {
        if self.slots.iter().map(|slot| slot.path.as_os_str()).eq(files.iter().map(std::ffi::OsStr::new)) {
            return None;
        }
        let mut previous = HashMap::<PathBuf, VecDeque<Slot>>::new();
        for slot in self.slots.drain(..) { previous.entry(slot.path.clone()).or_default().push_back(slot); }
        let mut needed = Vec::new();
        for file in files {
            let path = Path::new(file);
            let slot = previous.get_mut(path).and_then(VecDeque::pop_front).unwrap_or_else(|| {
                self.next_id += 1;
                needed.push((self.next_id, path.to_owned()));
                Slot { id: self.next_id, path: path.to_owned(), kind: kind(path), state: State::Loading }
            });
            self.slots.push(slot);
        }
        Some(needed)
    }

    fn settle(&mut self, id: usize, result: Result<Fact, FileError>) -> bool {
        let Some(slot) = self.slots.iter_mut().find(|s| s.id == id && matches!(s.state, State::Loading)) else { return false };
        slot.state = match result { Ok(fact) => State::Ready(fact), Err(error) => State::Failed(error) };
        true
    }

    fn retry(&mut self, id: usize) -> Option<PathBuf> {
        let slot = self.slots.iter_mut().find(|s| s.id == id && matches!(s.state, State::Failed(_)))?;
        slot.state = State::Loading;
        Some(slot.path.clone())
    }
}
pub(super) fn load(answer: &mut Answer, files: &[String], cx: &mut Context<Answer>) {
    let Some(needed) = answer.files.arrange(files) else { return };
    media::arrived(answer);
    for (id, path) in needed { inspect(id, path, cx); }
}

fn inspect(id: usize, path: PathBuf, cx: &mut Context<Answer>) {
    super::thumbs::forget(&path, cx);
    let read = cx.background_spawn(async move { look(path) });
    cx.spawn(async move |this, cx| {
        let result = read.await;
        let _ = this.update(cx, |a, cx| if a.files.settle(id, result) { cx.notify(); });
    }).detach();
}
fn retry(id: usize, a: &mut Answer, cx: &mut Context<Answer>) {
    if let Some(path) = a.files.retry(id) { inspect(id, path, cx); cx.notify(); }
}

/// How many things a folder has at first sight, and how much all that is in it weighs. A huge one is not gone through whole.
fn inside(folder: &Path) -> io::Result<(usize, u64)> {
    const MOST: usize = 4_000;
    let hidden = |e: &std::fs::DirEntry| e.file_name().to_string_lossy().starts_with('.');
    let items = std::fs::read_dir(folder)?.flatten().filter(|e| !hidden(e)).count();
    let (mut left, mut size, mut seen) = (vec![folder.to_path_buf()], 0, 0);
    while let Some(one) = left.pop() {
        for e in std::fs::read_dir(one).into_iter().flatten().flatten().filter(|e| !hidden(e)) {
            seen += 1;
            if seen > MOST { return Ok((items, size)); }
            // A link may go back up: it is not followed.
            match e.metadata() { Ok(m) if m.is_dir() => left.push(e.path()), Ok(m) if m.is_file() => size += m.len(), _ => {} }
        }
    }
    Ok((items, size))
}
/// «8 elementos · 11,2 MB».
fn holds(items: usize, size: u64) -> String { format!("{} · {}", if items == 1 { t!("1 elemento").to_owned() } else { tf!("{n} elementos", n = items) }, weight(size)) }
/// A folder with its papers peeking out, in the greys of what is under it.
fn folder_face(size: f32, l: &Look) -> AnyElement {
    let (w, h) = (size, size * 0.8);
    let solid = |part: f32| l.paper.blend(l.ink.opacity(part));
    let (back, front) = if l.paper.l < 0.5 { (solid(0.34), solid(0.46)) } else { (solid(0.42), solid(0.30)) };
    div().flex_none().relative().w(px(w)).h(px(h))
        .child(div().absolute().left_0().top_0().w(px(w * 0.44)).h(px(h * 0.3)).rounded(px(size * 0.08)).bg(back))
        .child(div().absolute().left_0().right_0().top(px(h * 0.12)).bottom(px(h * 0.1)).rounded(px(size * 0.1)).bg(back))
        .child(div().absolute().left(px(w * 0.1)).right(px(w * 0.1)).top(px(h * 0.24)).h(px(h * 0.4)).rounded(px(size * 0.05)).bg(gpui::white().opacity(0.92)))
        .child(div().absolute().left_0().right_0().bottom_0().h(px(h * 0.62)).rounded(px(size * 0.1)).bg(front))
        .into_any_element()
}
/// Several papers of one folder in the small chat: the folder that has them, as one thing, and those that could not be read under it.
fn bundle(slots: &[Slot], cx: &mut Context<Answer>) -> Option<Vec<AnyElement>> {
    if slots.iter().any(|s| matches!(s.state, State::Loading)) { return None; }
    let ready: Vec<&Fact> = slots.iter().filter_map(|s| match &s.state { State::Ready(f) => Some(f), _ => None }).collect();
    let at = ready.first()?.path.parent()?.to_path_buf();
    if ready.len() < 3 || ready.iter().any(|f| f.path.parent() != Some(at.as_path())) { return None; }
    let fact = Fact { size: ready.iter().map(|f| f.size).sum(), items: ready.len(), folder: true, bundle: true, title: None, cover: None, path: at, ..(*ready[0]).clone() };
    let first = slots[0].id;
    Some([card(first, &fact, false, cx)].into_iter().chain(slots.iter().filter_map(|s| match &s.state { State::Failed(e) => Some(status(s, Some(*e), false, cx)), _ => None })).collect())
}

fn look(path: PathBuf) -> Result<Fact, FileError> {
    let facts = std::fs::metadata(&path)?;
    let mut fact = Fact { kind: kind(&path), size: facts.len(), folder: facts.is_dir(), items: 0, bundle: false, title: None, ratio: 1.0, length: 0.0, cover: None, path };
    if fact.folder {
        (fact.items, fact.size) = inside(&fact.path)?;
        fact.kind = Media::Other;
        return Ok(fact);
    }
    // Metadata can be public even when the contents cannot be read. Never open a pipe or a device.
    if !facts.is_file() { return Err(FileError::Other); }
    let file = std::fs::File::open(&fact.path)?;
    match fact.kind {
        Media::Image => {
            if let Ok(format) = image::ImageFormat::from_path(&fact.path) {
                let reader = image::ImageReader::with_format(io::BufReader::new(file), format);
                match reader.into_dimensions() {
                    Ok((w, h)) if h > 0 => fact.ratio = (w as f32 / h as f32).clamp(0.35, 3.0),
                    Err(image::ImageError::IoError(e)) => return Err(e.into()),
                    Err(image::ImageError::Unsupported(_)) => {} // May be drawn by the system.
                    _ => return Err(FileError::Other),
                }
            }
        }
        Media::Audio => fact.cover = media::neighbour(&fact.path),
        Media::Video => { fact.length = super::movie::length(&fact.path); fact.cover = media::neighbour(&fact.path); fact.ratio = 16.0 / 9.0; }
        Media::Other => {
            let stem = fact.path.file_stem().unwrap_or_default().to_string_lossy();
            fact.title = document::title(&fact.path, file)?.filter(|title| *title != stem);
        }
    }
    Ok(fact)
}

/// The colours of each format, light and dark, and its letters; without letters it shows a symbol (`FormatIcon.format`).
fn format(path: &Path) -> Option<(u32, u32, &'static str)> {
    Some(match path.extension()?.to_string_lossy().to_lowercase().as_str() {
        "pdf" => (0xff5a4f, 0xc8140a, "PDF"), "doc" | "docx" | "docm" | "dotx" | "odt" => (0x41a5ee, 0x185abd, "W"), "xls" | "xlsx" | "xlsm" | "ods" => (0x33c481, 0x107c41, "X"),
        "ppt" | "pptx" | "pptm" | "odp" => (0xff8f6b, 0xc43e1c, "P"), "csv" | "tsv" => (0x5bd6a0, 0x178a56, "CSV"), "txt" | "rtf" | "log" => (0x9aa5b5, 0x566173, "TXT"), "md" | "markdown" => (0x8a94f0, 0x4650b8, "MD"),
        "json" | "xml" | "yaml" | "yml" | "html" | "css" | "js" | "ts" | "tsx" | "swift" | "py" | "sh" | "c" | "cpp" | "h" => (0x6c7bff, 0x3a36b8, ""),
        "zip" | "rar" | "7z" | "gz" | "tar" | "tgz" => (0xffc94d, 0xd98a00, "ZIP"), "mid" | "midi" => (0xd58bff, 0x8a2be2, ""),
        // Beyond the ones of Swift, which left them to the icon of their app.
        "pages" => (0xffb340, 0xe07b00, "P"), "numbers" => (0x5fd068, 0x1f8f3a, "N"), "key" => (0x4db5ff, 0x0a6fd6, "K"), "epub" | "mobi" => (0x6fd3c7, 0x1c877c, "LIB"),
        "eml" | "msg" | "ics" | "vcf" => (0x74b9ff, 0x2f6fce, ""), "ttf" | "otf" | "woff" | "woff2" => (0xa3a8b8, 0x4d5366, "Aa"), "psd" | "ai" | "sketch" | "fig" => (0xf28ad0, 0xb0308a, ""),
        _ => match kind(path) {
            Media::Audio => (0xff7aa8, 0xd61f5f, ""), Media::Video => (0xb18cff, 0x6a35d9, ""), Media::Image => (0x5ad1f0, 0x1486b8, ""),
            Media::Other => return None,
        },
    })
}
/// The two colours of its format, light and dark.
pub fn colors(path: &Path) -> Option<(u32, u32)> { format(path).map(|f| (f.0, f.1)) }
/// The letters of its format, for the ones that have them.
pub fn letters(path: &Path) -> Option<&'static str> { format(path).map(|f| f.2).filter(|t| !t.is_empty()) }
/// What stands for a file of a format with no colour: a plain line icon.
fn plain(path: &Path, size: f32, l: &Look) -> AnyElement {
    div().flex_none().size(px(size)).flex().items_center().justify_center().child(glyph(if code::language(path).is_some() { "code" } else { "file" }, size * 0.8, l.soft)).into_any_element()
}
/// Shorter than this, a sheet of paper cannot be read.
const PAPER: f32 = 24.0;
/// The sheet of a document. A picture, a film or a sound has one in the colour of its format, its corner folded and what it is on it (`FormatIcon`).
pub fn sheet(path: &Path, size: f32, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    if letters(path).is_some() { return mark(path, size, cx); }
    let Some((light, dark, _)) = format(path) else { return plain(path, size, &l) };
    let wide = size * 0.8;
    let paper = canvas(|_, _, _| (), move |b: Bounds<Pixels>, _, window, _| {
        let (x, y) = (f32::from(b.origin.x), f32::from(b.origin.y));
        let (fold, c, bend) = (wide * 0.3, wide * 0.13, wide * 0.07);
        let p = |a: f32, b: f32| point(px(x + a), px(y + b));
        let outline = |path: &mut PathBuilder| {
            path.move_to(p(c, 0.0)); path.line_to(p(wide - fold, 0.0)); path.line_to(p(wide, fold));
            path.line_to(p(wide, size - c)); path.curve_to(p(wide - c, size), p(wide, size));
            path.line_to(p(c, size)); path.curve_to(p(0.0, size - c), p(0.0, size));
            path.line_to(p(0.0, c)); path.curve_to(p(c, 0.0), p(0.0, 0.0)); path.close();
        };
        window.paint_drop_shadows(b, Corners::all(px(c)), &[BoxShadow { color: Hsla::from(rgb(dark)).opacity(0.3), offset: point(px(0.0), px(2.0)), blur_radius: px(4.0), spread_radius: px(0.0), inset: false }]);
        let mut body = PathBuilder::fill();
        outline(&mut body);
        if let Ok(path) = body.build() { window.paint_path(path, linear_gradient(135.0, linear_color_stop(rgb(light), 0.0), linear_color_stop(rgb(dark), 1.0))); }
        let mut edge = PathBuilder::stroke(px(0.6));
        outline(&mut edge);
        if let Ok(path) = edge.build() { window.paint_path(path, white().opacity(0.22)); }
        let mut flap = PathBuilder::fill();
        flap.move_to(p(wide - fold, 0.0)); flap.line_to(p(wide - fold, fold - bend)); flap.curve_to(p(wide - fold + bend, fold), p(wide - fold, fold)); flap.line_to(p(wide, fold)); flap.close();
        if let Ok(path) = flap.build() { window.paint_path(path, white().opacity(0.42)); }
    }).absolute().inset_0();
    let end = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mark = glyph(match (end.as_str(), kind(path)) {
        ("mid" | "midi", _) => if cfg!(target_os = "macos") { "pianokeys" } else { "music" },
        ("eml" | "msg", _) => "mail", ("ics", _) => "calendar", ("vcf", _) => "user", ("psd" | "ai" | "sketch" | "fig", _) => "palette",
        (_, Media::Audio) => "music", (_, Media::Video) => "film", (_, Media::Image) => "image", _ => "code",
    }, wide * 0.44, white());
    div().flex_none().size(px(size)).flex().justify_center()
        .child(div().relative().w(px(wide)).h(px(size)).child(paper).child(div().absolute().left_0().w_full().top(px(size * 0.1)).h(px(size)).flex().items_center().justify_center().child(mark)))
        .into_any_element()
}
/// What stands for a file handed over: the badge of its language for code, its sheet for the rest, a blank sheet for what is unknown.
pub fn portrait(path: &Path, size: f32, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    if path.is_dir() { return div().flex_none().size(px(size)).flex().items_center().justify_center().child(crate::symbols::solid("folder", size * 0.9, size * 0.8, l.ink)).into_any_element(); }
    let end = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if end != "md" && crate::speech::brand::known(&end) { return div().flex_none().size(px(size)).flex().items_center().justify_center().child(crate::speech::brand::badge(&path.to_string_lossy(), size * 0.88, cx)).into_any_element(); }
    sheet(path, size, cx)
}
/// «PDF · 2,4 MB»: what it is and how much it weighs, read once.
pub fn facts(path: &Path) -> String {
    static READ: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<PathBuf, String>>> = std::sync::LazyLock::new(Default::default);
    READ.lock().unwrap().entry(path.to_owned()).or_insert_with(|| {
        let end = path.extension().map(|e| e.to_string_lossy().to_uppercase()).filter(|e| e.len() <= 8);
        match std::fs::metadata(path) {
            Ok(m) if m.is_dir() => "Carpeta".into(),
            Ok(m) => format!("{} · {}", end.unwrap_or_else(|| t!("Archivo").into()), weight(m.len())),
            Err(_) => end.unwrap_or_else(|| t!("Archivo").into()),
        }
    }).clone()
}
/// A file handed over, as the tray and the messages show it: its face, its name and what it is, in the ink of what is under it.
pub fn offered(path: &Path, ink: Hsla, cx: &App) -> Div {
    let name = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    div().flex_none().max_w_full().h(px(42.0)).pl(px(7.0)).pr(px(12.0)).flex().items_center().gap(px(8.0)).rounded(px(12.0)).bg(ink.opacity(0.08)).text_color(ink)
        .child(portrait(path, 28.0, cx))
        .child(div().min_w_0().flex().flex_col()
            .child(div().text_size(px(12.5)).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).truncate().child(crate::typing::controls::fit(&name, 30)))
            .child(div().text_size(px(10.5)).line_height(px(13.0)).text_color(ink.opacity(0.62)).truncate().child(facts(path))))
}
/// The letters of a file with no logo of its own: the ones of its format, or the end of its name. Code has the badge of its language.
pub(crate) fn tag(path: &Path) -> Option<String> {
    let end = path.extension()?.to_string_lossy().to_uppercase();
    if end != "MD" && crate::speech::brand::known(&end.to_lowercase()) { return None; }
    letters(path).map(str::to_owned).or_else(|| (format(path).is_some() && end.chars().count() <= 4).then_some(end))
}
/// Its colour on the paper of this look.
fn hue(path: &Path, l: &Look) -> Hsla { colors(path).map_or(l.soft, |(light, deep)| rgb(if l.paper.l < 0.5 { light } else { deep }).into()) }
/// Its mark painted in the middle of a line of words. `false`: the format has none of its own.
pub fn stamp(path: &Path, at: Point<Pixels>, size: f32, window: &mut Window, cx: &mut App) -> bool {
    let l = Look::of(cx);
    let color = hue(path, &l);
    if let Some(logo) = sheets::logo(path) { return window.paint_svg(Bounds::new(at, gpui::size(px(size), px(size))), logo.into(), None, TransformationMatrix::unit(), color, cx).is_ok(); }
    let Some(name) = tag(path).map(|t| t.chars().take(3).collect::<String>()) else { return false };
    let font = Font { weight: FontWeight::EXTRA_BOLD, ..window.text_style().font() };
    let run = TextRun { len: name.len(), font, color: l.paper, background_color: None, underline: None, strikethrough: None };
    let high = px(size * 0.68);
    let line = window.text_system().shape_line(name.into(), px(size * 0.38), &[run], None);
    // No wider than the place the words leave for it.
    let wide = (line.width + px(size * 0.14)).max(high).min(px(size));
    let label = Bounds::new(point(at.x + (px(size) - wide) / 2.0, at.y + (px(size) - high) / 2.0), gpui::size(wide, high));
    window.paint_quad(fill(label, color).corner_radii(px(size * 0.16)));
    let _ = line.paint(point(label.origin.x + (wide - line.width) / 2.0, label.origin.y), high, TextAlign::Left, None, window, cx);
    true
}
/// What stands for a document wherever it is named: its sheet of paper, with the logo of its program, or only the logo where a sheet would be too small to be read.
pub fn mark(path: &Path, size: f32, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    if size >= PAPER && format(path).is_some() { return div().flex_none().size(px(size)).flex().justify_center().child(sheets::still(path, size, cx)).into_any_element(); }
    let end = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let color = hue(path, &l);
    let inside = if end != "md" && crate::speech::brand::known(&end) { crate::speech::brand::badge(&path.to_string_lossy(), size * 0.86, cx).into_any_element() }
        else if let Some(logo) = sheets::logo(path) { svg().path(logo).size(px(size)).flex_none().text_color(color).into_any_element() }
        else if let Some(name) = tag(path) {
            let points = size * if name.chars().count() > 3 { 0.34 } else { 0.42 };
            div().flex_none().h(px(size * 0.68)).min_w(px(size * 0.68)).px(px(size * 0.1)).flex().items_center().justify_center().rounded(px(size * 0.17)).bg(color).text_color(l.paper).text_size(px(points)).line_height(px(size * 0.68)).font_weight(FontWeight::EXTRA_BOLD).child(name).into_any_element()
        } else { return plain(path, size, &l) };
    div().flex_none().size(px(size)).flex().items_center().justify_center().child(inside).into_any_element()
}

/// A round glass button that floats over a picture or a video.
pub fn glass(id: impl Into<ElementId>, icon: &'static str, tip: &'static str, side: f32, act: impl Fn(&mut Window, &mut App) + 'static) -> crate::feel::Tap {
    tap(id, move |p, _, _| glass_face(side * p.scale, 0.25 + 0.1 * p.light).child(glyph(icon, side * 0.42 * p.scale, white())))
        .size(px(side)).says(tip, "").aria_label(tip)
        .on_click(move |_, window, cx| { cx.stop_propagation(); act(window, cx) })
}
/// The face of glass of `GlassButton` and of the play buttons: darkened glass with a thin rim of light.
pub fn glass_face(side: f32, dark: f32) -> Div {
    div().relative().size(px(side)).flex().items_center().justify_center().child(crate::frost::tinted(side / 2.0, black().opacity(dark)))
        .child(div().absolute().inset_0().rounded_full().border(px(0.5)).border_color(white().opacity(0.22)))
}
const ANSWER_FILES: &str = "handed-files";

enum Availability {
    Ready,
    Loading,
    Failed(WeakEntity<Answer>, usize),
}

#[derive(IntoElement)]
struct FileMenu<E: InteractiveElement + ParentElement + Styled + IntoElement + 'static> {
    face: E,
    path: PathBuf,
    availability: Availability,
}

impl<E: InteractiveElement + ParentElement + Styled + IntoElement + 'static> RenderOnce for FileMenu<E> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let path = self.path;
        // The same menus serve the composer and the tray. Only a delivered card opts into a check.
        let key = self.face.interactivity().element_id.clone().unwrap_or_else(|| "file-menu".into());
        let confirmation = window.with_global_id(key, |id, window| id.contains(&ANSWER_FILES.into()).then(|| {
            window.use_keyed_state(SharedString::from(format!("copied {}", path.display())), cx, |_, _| None::<Task<()>>)
        }));
        let copied = confirmation.as_ref().is_some_and(|s| s.read(cx).is_some());
        let face = self.face.when(copied, |face| {
            let l = Look::of(cx);
            face.child(div().absolute().right(px(6.0)).bottom(px(4.0)).rounded(px(7.0)).bg(l.paper)
                .px(px(5.0)).flex().items_center().gap(px(3.0)).text_size(px(10.5)).line_height(px(16.0)).text_color(l.soft)
                .child(glyph("check", 12.0, l.good)).child(t!("Copiado")))
        });
        face.context_menu(move |mut menu: PopupMenu, _, _| {
            match &self.availability {
                Availability::Ready => {
                    let (open_at, reveal) = (path.clone(), path.clone());
                    menu = menu.when(confirmation.is_none() || !runs(&path), |m| m.item(PopupMenuItem::new(t!("Abrir")).on_click(move |_, _, cx| open(&open_at, cx))))
                        .item(PopupMenuItem::new(folder_tip()).on_click(move |_, _, cx| cx.reveal_path(&reveal)));
                }
                Availability::Failed(owner, id) => {
                    let (owner, id) = (owner.clone(), *id);
                    menu = menu.item(PopupMenuItem::new(t!("Reintentar")).on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |a, cx| retry(id, a, cx));
                    }));
                }
                Availability::Loading => {}
            }
            let (path, confirmation) = (path.clone(), confirmation.clone());
            menu.item(PopupMenuItem::new(t!("Copiar la ruta")).on_click(move |_, _, cx| {
                crate::shortcuts::copy(path.to_string_lossy().into_owned(), cx);
                if let Some(mark) = &confirmation {
                    mark.update(cx, |timer, cx| {
                        // A second copy restarts the check for this card.
                        *timer = Some(cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(Duration::from_millis(1200)).await;
                            let _ = this.update(cx, |timer, cx| { *timer = None; cx.notify(); });
                        }));
                        cx.notify();
                    });
                }
            }))
        })
    }
}

pub fn menu<E: InteractiveElement + ParentElement + Styled + IntoElement + 'static>(what: E, path: PathBuf) -> impl IntoElement {
    FileMenu { face: what, path, availability: Availability::Ready }
}
pub fn folder_tip() -> &'static str { if cfg!(windows) { t!("Mostrar en el Explorador") } else { t!("Mostrar en Finder") } }

/// Cuts a long name in the middle, so its end still shows.
pub fn middle(name: &str, most: usize) -> String {
    let all: Vec<char> = name.chars().collect();
    if all.len() <= most { return name.to_owned(); }
    let end = most / 2;
    all[..most - end - 1].iter().chain(['…'].iter()).chain(all[all.len() - end..].iter()).collect()
}

fn card(n: usize, fact: &Fact, small: bool, cx: &mut Context<Answer>) -> AnyElement {
    let path = fact.path.clone();
    let group = SharedString::from(format!("file{n}"));
    let name = middle(&fact.name(), if small { 22 } else { 34 });
    let mut detail = if fact.folder { holds(fact.items, fact.size) } else { weight(fact.size) };
    if let Some(t) = fact.title.as_ref().filter(|_| !small) { detail = format!("{detail} · {t}"); }
    let reads = !fact.folder && document::readable(&fact.path);
    let tip: &'static str = if fact.bundle { t!("Clic para ver los archivos") } else if crate::outputs::sees(cx) && !runs(&fact.path) && !fact.folder { t!("Clic para verlo al lado") } else if reads { t!("Clic para leerlo aquí") } else { t!("Clic para abrir") };
    let drawn = fact.path.clone();
    let (click, whole) = (path.clone(), fact.bundle.then(|| cx.weak_entity()));
    let (group_of, folder_of) = (group.clone(), path.clone());
    let papered = !fact.folder && format(&drawn).is_some();
    let (named, folder_like) = (fact.name(), fact.folder);
    let face = move |front: Option<AnyElement>| tap(("card", n), move |p, _, cx| {
        let l = Look::of(cx);
        div().size_full().flex().items_center().gap(px(if small { 9.0 } else { 12.0 })).px(px(if small { 10.0 } else { 13.0 } * p.scale)).py(px(if small { 9.0 } else { 11.0 } * p.scale))
            .rounded(px(16.0)).bg(l.ink.opacity(0.065 + 0.045 * p.light)).border_1().border_color(l.ink.opacity(0.07 + 0.09 * p.light))
            // Without a mark of its format, its first page.
            .child(if folder_like { folder_face(if small { 34.0 } else { 42.0 } * p.scale, &l) } else { front.unwrap_or_else(|| super::preview(&drawn, if small { 30.0 } else { 38.0 } * p.scale, cx)) })
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
                .child(div().truncate().text_size(px(if small { 12.5 } else { 13.5 } * p.scale)).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(name))
                .child(div().truncate().text_size(px(11.5 * p.scale)).line_height(px(15.0)).text_color(l.soft).child(detail)))
            .when(!small, |d| d.child(div().w(px(26.0)).flex_none()))
    }).w_full().h(px(paper_height(small))).focusable().tab_stop(true).says(tip, "").aria_label(named)
        .on_click(move |_, window, cx| if let Some(answer) = &whole { let _ = answer.update(cx, |a, cx| { a.files.all = true; cx.notify(); }); } else if !crate::outputs::beside(&click, window, cx) { if reads { super::read(click.clone(), window, cx) } else { open(&click, cx) } });
    let folder = (!small).then(|| {
        let at = folder_of;
        div().absolute().right(px(8.0)).top_0().bottom_0().flex().items_center().opacity(0.0).group_hover(group_of, |s| s.opacity(1.0))
            .child(round(("folder", n), "folder-open", folder_tip(), cx).on_click(move |_, _, cx| { cx.stop_propagation(); cx.reveal_path(&at) }))
    });
    // The pointer over the card moves the mark of its sheet, as in the list of results.
    let inside = if papered { sheets::leaf(("leaf", n), &path, if small { 36.0 } else { 40.0 }, move |front| div().id("card-line").w_full().child(face(Some(front)))).into_any_element() } else { face(None).into_any_element() };
    menu(div().id(("file", n)).group(group).relative().when(small, |d| d.w_full()).when(!small, |d| d.w(px(320.0))).max_w_full().child(inside).children(folder), path).into_any_element()
}

fn paper_height(small: bool) -> f32 { if small { 54.0 } else { 62.0 } }

/// Group only neighbours. Visibility is decided from the names, so slow or failed reads never move a row.
fn rows(slots: &[Slot], all: bool) -> (Vec<(Media, Range<usize>)>, usize) {
    let (mut papers, mut songs, mut hidden, mut start) = (0usize, 0usize, 0usize, 0usize);
    let mut rows = Vec::new();
    for group in slots.chunk_by(|a, b| a.kind == b.kind) {
        let kind = group[0].kind;
        let limit = match kind {
            Media::Other => { let left = 6usize.saturating_sub(papers); papers += group.len(); left }
            Media::Audio => { let left = 3usize.saturating_sub(songs); songs += group.len(); left }
            _ => group.len(),
        };
        let count = if all { group.len() } else { group.len().min(limit) };
        if count > 0 { rows.push((kind, start..start + count)); }
        hidden += group.len() - count;
        start += group.len();
    }
    (rows, hidden)
}

/// Where the pictures and videos are among the files, neighbours or not.
fn visuals(slots: &[Slot]) -> Vec<usize> {
    slots.iter().enumerate().filter(|(_, s)| matches!(s.kind, Media::Image | Media::Video)).map(|(i, _)| i).collect()
}

/// A named placeholder becomes the failure card in the same space. Its menu can always copy the path.
fn status(slot: &Slot, error: Option<FileError>, small: bool, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let name = filename(&slot.path);
    let detail = error.map_or_else(|| t!("Leyendo…").to_owned(), |e| e.message(&slot.path));
    let id = slot.id;
    let full = small || slot.kind == Media::Audio;
    let face = div().id(("file", id)).relative().focusable().tab_stop(true)
        .when(full, |d| d.w_full()).when(!full, |d| d.w(px(320.0))).max_w_full()
        .h(px(if slot.kind == Media::Audio { 58.0 } else { paper_height(small) }))
        .px(px(if small { 10.0 } else { 13.0 })).flex().items_center().gap(px(9.0))
        .rounded(px(16.0)).bg(l.ink.opacity(0.055)).border_1().border_color(l.ink.opacity(0.07))
        .says(format!("{name} · {detail}"), "").aria_label(format!("{name} · {detail}"))
        .child(sheet(&slot.path, if small { 36.0 } else { 40.0 }, cx))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
            .child(div().truncate().text_size(px(if small { 12.5 } else { 13.5 })).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(name))
            .child(div().truncate().text_size(px(11.5)).line_height(px(15.0)).text_color(l.soft).child(detail)))
        .when(error.is_some(), |d| d.child(round(("retry-file", id), "rotate-cw", t!("Reintentar"), cx).focusable().tab_stop(true)
            .on_click(cx.listener(move |a, _, _, cx| { cx.stop_propagation(); retry(id, a, cx); }))));
    FileMenu { face, path: slot.path.clone(), availability: if error.is_some() { Availability::Failed(cx.weak_entity(), id) } else { Availability::Loading } }.into_any_element()
}

/// The window of the small chat is never as wide as this.
const NARROW: f32 = 560.0;
const PICTURE_HEIGHT: f32 = 230.0;
const VIDEO_HEIGHT: f32 = 250.0;

fn visual_frame(height: f32) -> Div {
    div().w_full().min_w_0().h(px(height)).flex_none().flex().items_center()
}

fn one(slot: &Slot, small: bool, slides: &Rc<Vec<super::Slide>>, at: &mut usize, cx: &mut Context<Answer>) -> AnyElement {
    let face = match &slot.state {
        State::Loading => status(slot, None, small, cx),
        State::Failed(error) => status(slot, Some(*error), small, cx),
        State::Ready(f) => match f.kind {
            Media::Other => card(slot.id, f, small, cx),
            Media::Audio => media::audio(slot.id, f, cx),
            Media::Image | Media::Video => {
                let index = *at;
                *at += 1;
                if f.kind == Media::Image { media::picture(slot.id, f, slides.clone(), index, cx) }
                else {
                    let ratio = super::thumbs::still(&f.path, cx).map_or(f.ratio, |s| s.1).clamp(0.5, 2.4);
                    div().w_full().max_w(px(VIDEO_HEIGHT * ratio)).child(media::video(slot.id, f, slides.clone(), index, cx)).into_any_element()
                }
            }
        },
    };
    match slot.kind {
        Media::Image => visual_frame(PICTURE_HEIGHT).child(face).into_any_element(),
        Media::Video => visual_frame(VIDEO_HEIGHT).child(face).into_any_element(),
        Media::Audio => visual_frame(58.0).child(face).into_any_element(),
        Media::Other => face,
    }
}

pub fn handed(answer: &mut Answer, window: &mut Window, cx: &mut Context<Answer>) -> Option<AnyElement> {
    if answer.files.slots.is_empty() { return None; }
    let (rows, hidden) = rows(&answer.files.slots, answer.files.all);
    let slides = Rc::new(answer.files.slots.iter().filter_map(|s| match &s.state {
        State::Ready(f) if matches!(f.kind, Media::Image | Media::Video) =>
            Some(super::Slide { path: f.path.clone(), ratio: f.ratio, spot: media::spot(&answer.id, s.id) }),
        _ => None,
    }).collect::<Vec<_>>());
    let mut out = div().id(ANSWER_FILES).w_full().flex().flex_col().gap(px(8.0)).py(px(3.0));
    // Pictures and videos share one pile wherever each was named, in the place of the first: apart they fill the chat.
    let seen: Vec<usize> = visuals(&answer.files.slots);
    let mut piled = false;
    let mut at = 0;
    for (kind, range) in rows {
        let slots = &answer.files.slots[range];
        if seen.len() > 1 && matches!(kind, Media::Image | Media::Video) {
            if std::mem::replace(&mut piled, true) { continue; }
            let all = seen.iter().map(|&i| &answer.files.slots[i]);
            let ready: Vec<Fact> = all.clone().filter_map(|s| match &s.state {
                State::Ready(f) if matches!(f.kind, Media::Image | Media::Video) => Some(f.clone()), _ => None,
            }).collect();
            if ready.len() < 2 || all.clone().any(|s| matches!(s.state, State::Loading)) {
                // Ready ones can already be opened. An unavailable neighbour keeps its own retry.
                let row = div().id("loading-pictures").w_full().min_w_0().flex().items_center().gap(px(8.0)).overflow_x_scroll()
                    .children(all.map(|s| div().w(px(220.0)).max_w_full().flex_none().child(one(s, false, &slides, &mut at, cx))));
                out = out.child(visual_frame(PICTURE_HEIGHT + 8.0).child(row));
                continue;
            }
            // The ones that could not be read stay under the pile, each with its own retry.
            let lost: Vec<AnyElement> = all.filter_map(|s| match &s.state { State::Failed(e) => Some(status(s, Some(*e), false, cx)), _ => None }).collect();
            // The viewer follows the pile by index: both hold the ready ones, in the same order.
            let pile = media::stack(answer, ready, slides.clone(), window, cx);
            out = out.child(visual_frame(PICTURE_HEIGHT + 8.0).child(pile)).children(lost);
        } else if let Some(all) = (kind == Media::Other && !answer.files.all && f32::from(window.viewport_size().width) < NARROW).then(|| bundle(slots, cx)).flatten() {
            out = out.children(all);
        } else if kind == Media::Other && slots.len() > 1 {
            out = out.child(div().w_full().grid().grid_cols(2).gap(px(8.0)).children(slots.iter().map(|s| one(s, true, &slides, &mut at, cx))));
        } else {
            out = out.children(slots.iter().map(|s| one(s, false, &slides, &mut at, cx)));
        }
    }
    if hidden > 0 {
        out = out.child(div().flex().child(chip("more-files", "chevron-down", tf!("Ver {hidden} más", hidden = hidden), false, cx)
            .on_click(cx.listener(|a, _, _, cx| { a.files.all = true; cx.notify(); }))));
    }
    Some(out.into_any_element())
}

#[cfg(test)]
mod tests {
    use super::{Fact, FileError, Handed, Media, State, clock, kind, look, middle, rows, visuals, weight};
    use std::{io, path::{Path, PathBuf}};
    #[test]
    fn kinds_times_and_sizes() {
        assert_eq!((kind(Path::new("a.PNG")), kind(Path::new("a.mid")), kind(Path::new("a.ts")), kind(Path::new("a.mov"))), (Media::Image, Media::Other, Media::Other, Media::Video));
        assert_eq!((clock(7.4), clock(185.0), clock(3723.0), clock(f64::NAN)), ("0:07".into(), "3:05".into(), "1:02:03".into(), "0:00".into()));
        assert_eq!((weight(12_400), weight(1_250_000)), ("12 KB".into(), "1,2 MB".into()));
        assert_eq!(middle("un-nombre-muy-largo.pdf", 12), "un-no…go.pdf");
    }

    #[test]
    fn file_errors_distinguish_access_from_missing() {
        let p = Path::new("/tmp/informe.pdf");
        assert_eq!(FileError::from(io::Error::from(io::ErrorKind::PermissionDenied)), FileError::Denied);
        assert_eq!(FileError::from(io::Error::from(io::ErrorKind::NotFound)), FileError::Missing);
        assert_eq!(FileError::from(io::Error::from(io::ErrorKind::InvalidData)), FileError::Other);
        assert_ne!(FileError::Denied.message(p), FileError::Missing.message(p));
        assert!(FileError::Other.message(p).contains("informe.pdf"));
    }

    #[test]
    fn handed_reuses_ready_slots_and_retries_only_failed_ones() {
        let mut h = Handed::default();
        let first = h.arrange(&["/a.md".into(), "/b.md".into()]).unwrap();
        assert_eq!(first.len(), 2);
        let (id_a, id_b) = (first[0].0, first[1].0);
        assert!(h.arrange(&["/a.md".into(), "/b.md".into()]).is_none());

        let fact_a = Fact { path: PathBuf::from("/a.md"), kind: Media::Other, size: 10, folder: false, items: 0, bundle: false, title: None, ratio: 1.0, length: 0.0, cover: None };
        assert!(h.settle(id_a, Ok(fact_a)));
        assert!(!h.settle(id_a, Err(FileError::Missing)));
        assert!(h.settle(id_b, Err(FileError::Denied)));

        // Reordering and adding a third file keeps existing slots without reloading them.
        let added = h.arrange(&["/b.md".into(), "/c.md".into(), "/a.md".into()]).unwrap();
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].1, PathBuf::from("/c.md"));
        assert!(matches!(h.slots[0].state, State::Failed(FileError::Denied)));
        assert!(matches!(h.slots[1].state, State::Loading));
        assert!(matches!(h.slots[2].state, State::Ready(_)));

        // Retry only transitions failed slots back to loading.
        assert_eq!(h.retry(id_a), None);
        assert_eq!(h.retry(id_b), Some(PathBuf::from("/b.md")));
        assert!(matches!(h.slots[0].state, State::Loading));
    }

    #[test]
    fn rows_cap_papers_and_audio_stably_before_expanding() {
        let mut h = Handed::default();
        let files: Vec<String> = (0..8).map(|i| format!("/doc{i}.pdf")).chain((0..4).map(|i| format!("/song{i}.mp3"))).collect();
        h.arrange(&files);
        let (grouped, hidden) = rows(&h.slots, false);
        assert_eq!(grouped, vec![(Media::Other, 0..6), (Media::Audio, 8..11)]);
        assert_eq!(hidden, 3);
        let (all_grouped, all_hidden) = rows(&h.slots, true);
        assert_eq!(all_grouped, vec![(Media::Other, 0..8), (Media::Audio, 8..12)]);
        assert_eq!(all_hidden, 0);
    }

    #[test]
    fn pictures_and_videos_share_a_pile_wherever_they_were_named() {
        let mut h = Handed::default();
        h.arrange(&["/a.png", "/film.mp4", "/notes.pdf", "/b.jpg", "/song.mp3", "/c.mov"].map(String::from));
        assert_eq!(visuals(&h.slots), [0, 1, 3, 5]);
    }

    #[test]
    fn look_reports_missing_and_permission_errors_accurately() {
        let dir = std::env::temp_dir().join(format!("bruh-files-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let missing = dir.join("missing.md");
        assert_eq!(look(missing).err(), Some(FileError::Missing));

        let readable = dir.join("note.md");
        std::fs::write(&readable, "# Encabezado\ncontenido").unwrap();
        let Ok(fact) = look(readable.clone()) else { panic!("expected readable fact") };
        assert_eq!(fact.title.as_deref(), Some("Encabezado"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let locked = dir.join("locked.md");
            std::fs::write(&locked, "secreto").unwrap();
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
            let err = look(locked.clone());
            // Restore permissions before cleanup even if running as root.
            let _ = std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o600));
            if std::fs::File::open(&locked).is_ok() {
                if let Err(e) = err { assert_eq!(e, FileError::Denied); }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
