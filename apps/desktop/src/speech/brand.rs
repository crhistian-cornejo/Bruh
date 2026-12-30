//! Who answers and with what: the logo of the model, the badge of a file
//! and the share sheet of the computer. The pictures are the ones of the Swift app.
use crate::{look::{Look, glyph}};
use bruh_core::model::Client;
use gpui::{prelude::*, *};
use std::{collections::HashMap, sync::{Arc, LazyLock, Mutex}};

fn picture(format: ImageFormat, bytes: &[u8]) -> Arc<Image> { Arc::new(Image::from_bytes(format, bytes.to_vec())) }
static EMBLEM: LazyLock<Arc<Image>> = LazyLock::new(|| picture(ImageFormat::Png, include_bytes!("../../assets/Emblem.png")));

macro_rules! provider { ($n:literal) => { include_bytes!(concat!("../../assets/services/", $n, ".svg")) as &[u8] } }
/// The drawing of each client, the ones of the Swift app.
pub fn drawing(client: Client) -> &'static [u8] {
    match client { Client::Claude => provider!("claude"), Client::Codex => provider!("codex"), Client::Devin => provider!("devin"), Client::Cursor => provider!("cursor"), Client::Grok => provider!("grok"), Client::Antigravity => provider!("antigravity"), Client::Opencode => provider!("opencode"), Client::Perplexity => include_bytes!("../../assets/services/Perplexity.png") }
}
/// The ones of a single ink take the ink of the text (`Client.drawnInInk`).
pub fn mono(client: Client) -> bool { matches!(client, Client::Cursor | Client::Devin | Client::Grok | Client::Opencode) }
/// The drawing as a picture, made once.
pub fn image(client: Client) -> Arc<Image> {
    static IMAGES: LazyLock<Mutex<HashMap<Client, Arc<Image>>>> = LazyLock::new(Default::default);
    IMAGES.lock().unwrap().entry(client).or_insert_with(|| picture(if client == Client::Perplexity { ImageFormat::Png } else { ImageFormat::Svg }, drawing(client))).clone()
}
#[derive(IntoElement)]
struct Mark { client: Client, size: f32 }
impl RenderOnce for Mark {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // A bit over or under its box, for the air around each drawing (`Logo`).
        let drawn = self.size * if matches!(self.client, Client::Codex | Client::Cursor | Client::Claude) { 1.22 } else { 0.96 };
        let at = px((self.size - drawn) / 2.0);
        if mono(self.client) { return svg().data(drawing(self.client)).absolute().left(at).top(at).size(px(drawn)).text_color(Look::of(cx).ink).into_any_element(); }
        img(ImageSource::Image(image(self.client))).absolute().left(at).top(at).size(px(drawn))
            // Its picture is a whole square: it keeps the round corners of a tile.
            .when(self.client == Client::Perplexity, |i| i.rounded(px(drawn * 0.24))).into_any_element()
    }
}
/// The logo of the provider in a box of so many points, or the emblem of Bruh when nobody's model spoke.
pub fn logo(client: Option<Client>, size: f32) -> Div {
    let seat = div().flex_none().size(px(size)).relative();
    match client { Some(client) => seat.child(Mark { client, size }), None => seat.child(img(ImageSource::Image(EMBLEM.clone())).size(px(size))) }
}
/// The mark of Anthropic, of a single ink: it takes the one of the text.
#[derive(IntoElement)]
struct Lent { size: f32 }
impl RenderOnce for Lent {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // Its letters reach the sides of their box, so they are drawn a little inside it.
        let drawn = self.size * 0.9;
        let at = px((self.size - drawn) / 2.0);
        svg().data(provider!("Anthropic")).absolute().left(at).top(at).size(px(drawn)).text_color(Look::of(cx).ink)
    }
}
/// The logo beside a model: the one of the house that made it when its client only lends it, as Antigravity does with the
/// models of Anthropic. `model` is its id or its name.
pub fn maker(client: Option<Client>, model: &str, size: f32) -> Div {
    match client { Some(c) if bruh_core::catalog::lent(c, model) => div().flex_none().size(px(size)).relative().child(Lent { size }), other => logo(other, size) }
}

pub fn known(kind: &str) -> bool { language(kind).is_some() }
/// The badge of a file (`FileIcon`): the logo of its language on its colour, two letters when it has no logo.
pub fn badge(path: &str, size: f32, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    let kind = path.rsplit(['.', '/', '\\']).next().unwrap_or("").to_lowercase();
    let Some((logo, mark, tone)) = language(&kind) else { return div().flex_none().size(px(size)).flex().items_center().justify_center().child(glyph("file", size * 0.9, l.soft)).into_any_element() };
    let light = pale(tone);
    let ground = rgb(tone);
    let face = div().flex_none().size(px(size)).flex().items_center().justify_center().rounded(px(size * 0.26)).bg(ground);
    match logo.and_then(|svg| inked(svg, light)) {
        Some(image) => face.child(img(ImageSource::Image(image)).size(px(size * 0.66))).into_any_element(),
        None => face.text_size(px(size * 0.5)).line_height(px(size)).font_weight(FontWeight::EXTRA_BOLD).text_color(if light { black() } else { white() }).child(mark).into_any_element(),
    }
}
/// The same badge painted in the middle of a line of words. `false`: it is of no language.
pub fn stamp(path: &str, at: Point<Pixels>, size: f32, window: &mut Window, cx: &mut App) -> bool {
    let kind = path.rsplit(['.', '/', '\\']).next().unwrap_or("").to_lowercase();
    let Some((logo, mark, tone)) = language(&kind) else { return false };
    let ink = if pale(tone) { black() } else { white() };
    window.paint_quad(fill(Bounds::new(at, gpui::size(px(size), px(size))), rgb(tone)).corner_radii(px(size * 0.26)));
    if logo.is_some() {
        let side = size * 0.68;
        let place = Bounds::new(point(at.x + px((size - side) / 2.0), at.y + px((size - side) / 2.0)), gpui::size(px(side), px(side)));
        if let Some(name) = LOGOS.iter().find(|(_, svg)| Some(*svg) == logo).map(|l| l.0) { let _ = window.paint_svg(place, format!("languages/{name}.svg").into(), None, TransformationMatrix::unit(), ink, cx); }
        return true;
    }
    let run = TextRun { len: mark.len(), font: Font { weight: FontWeight::EXTRA_BOLD, ..window.text_style().font() }, color: ink, background_color: None, underline: None, strikethrough: None };
    let line = window.text_system().shape_line(mark.into(), px(size * 0.5), &[run], None);
    let _ = line.paint(point(at.x + (px(size) - line.width) / 2.0, at.y), px(size), TextAlign::Left, None, window, cx);
    true
}
/// The logo of a language called by its whole name, as over a piece of code. `None`: it has none.
pub fn tongue(name: &str, size: f32, cx: &App) -> Option<AnyElement> {
    let name = name.to_lowercase();
    let kind = match name.as_str() {
        "typescript" => "ts", "javascript" => "js", "python" => "py", "rust" => "rs", "kotlin" => "kt", "shell" | "console" | "terminal" => "sh", "markdown" => "md", "ruby" => "rb",
        "golang" => "go", "c++" => "cpp", "c#" | "csharp" => "cs", other => other,
    };
    language(kind)?;
    Some(badge(&format!("a.{kind}"), size, cx))
}
/// Light colours take a dark mark.
fn pale(tone: u32) -> bool { 0.3 * (tone >> 16 & 255) as f32 + 0.59 * (tone >> 8 & 255) as f32 + 0.11 * (tone & 255) as f32 > 170.0 }
/// A logo of one colour, painted white or black.
fn inked(svg: &'static str, dark: bool) -> Option<Arc<Image>> {
    static MADE: LazyLock<Mutex<HashMap<(usize, bool), Arc<Image>>>> = LazyLock::new(Default::default);
    let tinted = || picture(ImageFormat::Svg, svg.replacen("<svg", if dark { "<svg fill=\"#000\"" } else { "<svg fill=\"#fff\"" }, 1).as_bytes());
    Some(MADE.lock().unwrap().entry((svg.as_ptr() as usize, dark)).or_insert_with(tinted).clone())
}
macro_rules! logos { ($($n:literal),*) => { &[$(($n, include_str!(concat!("../../assets/languages/", $n, ".svg")))),*] } }
const LOGOS: &[(&str, &str)] = logos!("c", "cplusplus", "css", "dotnet", "gnubash", "go", "html5", "javascript", "json", "kotlin", "markdown", "openjdk", "php", "python", "react", "ruby", "rust", "sqlite", "svelte", "swift", "toml", "typescript", "vuedotjs", "yaml");
/// The logo at that place of the assets, for who paints it as an icon.
pub fn asset(path: &str) -> Option<&'static [u8]> { let name = path.strip_prefix("languages/")?.strip_suffix(".svg")?; LOGOS.iter().find(|l| l.0 == name).map(|l| l.1.as_bytes()) }
fn language(kind: &str) -> Option<(Option<&'static str>, &'static str, u32)> {
    macro_rules! logo { ($n:literal) => { LOGOS.iter().find(|l| l.0 == $n).map(|l| l.1) } }
    Some(match kind {
        "ts" => (logo!("typescript"), "TS", 0x3178C6), "tsx" => (logo!("react"), "TS", 0x3178C6), "js" | "mjs" | "cjs" => (logo!("javascript"), "JS", 0xF7DF1E), "jsx" => (logo!("react"), "JS", 0x23272F),
        "swift" => (logo!("swift"), "SW", 0xF05138), "py" => (logo!("python"), "PY", 0x3776AB), "css" => (logo!("css"), "CS", 0x663399), "scss" => (logo!("css"), "CS", 0xC2558B),
        "html" => (logo!("html5"), "<>", 0xE34F26), "vue" => (logo!("vuedotjs"), "VU", 0x35976B), "svelte" => (logo!("svelte"), "SV", 0xFF3E00), "json" => (logo!("json"), "{}", 0x5C6370),
        "yml" | "yaml" => (logo!("yaml"), "YM", 0xCB171E), "toml" => (logo!("toml"), "TM", 0x9C4121), "md" => (logo!("markdown"), "MD", 0x5F7C8A), "sh" | "zsh" | "bash" => (logo!("gnubash"), "$_", 0x4EAA25),
        "rs" => (logo!("rust"), "RS", 0xB0562F), "go" => (logo!("go"), "GO", 0x00ADD8), "java" => (logo!("openjdk"), "JV", 0xC0622B), "kt" | "kts" => (logo!("kotlin"), "KT", 0x7F52FF), "rb" => (logo!("ruby"), "RB", 0xCC342D),
        "php" => (logo!("php"), "PH", 0x777BB4), "c" => (logo!("c"), "C", 0x5470A0), "h" => (logo!("c"), "H", 0x80609C), "cpp" => (logo!("cplusplus"), "C+", 0x00599C), "hpp" => (logo!("cplusplus"), "H+", 0x00599C),
        "cs" => (logo!("dotnet"), "C#", 0x512BD4), "sql" => (logo!("sqlite"), "SQ", 0x003B57), "metal" => (None, "MT", 0x707883), "maxpat" => (None, "MX", 0x707883), "als" => (None, "AL", 0x707883),
        _ => return None,
    })
}

/// The share sheet of the Mac, out of the button that asked. Windows has no equal one here, so it has no button.
#[cfg(target_os = "macos")]
pub fn share(text: &str, at: Point<Pixels>, window: &Window) {
    use objc2::{class, encode::{Encode, Encoding}, msg_send, runtime::{AnyObject, Bool}};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect { x: f64, y: f64, w: f64, h: f64 }
    // SAFETY: the layout of a CGRect, which is two points of two doubles.
    unsafe impl Encode for Rect {
        const ENCODING: Encoding = Encoding::Struct("CGRect", &[Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]), Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING])]);
    }
    let Ok(RawWindowHandle::AppKit(handle)) = HasWindowHandle::window_handle(window).map(|h| h.as_raw()) else { return };
    let Ok(text) = std::ffi::CString::new(text) else { return };
    let view = handle.ns_view.as_ptr() as *mut AnyObject;
    let zoom = f64::from(crate::zoom::now());
    let tall = f64::from(window.viewport_size().height) * zoom;
    // SAFETY: GPUI gives the view of a window that is alive, on the thread of the interface.
    unsafe {
        let string: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()];
        let items: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: string];
        let alloc: *mut AnyObject = msg_send![class!(NSSharingServicePicker), alloc];
        let picker: *mut AnyObject = msg_send![alloc, initWithItems: items];
        let flipped: Bool = msg_send![view, isFlipped];
        let y = f64::from(at.y) * zoom;
        let rect = Rect { x: f64::from(at.x) * zoom - 12.0, y: if flipped.as_bool() { y - 12.0 } else { tall - y - 12.0 }, w: 24.0, h: 24.0 };
        let _: () = msg_send![picker, showRelativeToRect: rect, ofView: view, preferredEdge: 1usize];
        let _: () = msg_send![picker, autorelease];
    }
}
