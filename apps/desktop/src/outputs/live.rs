//! A page that was made here, going beside the chat, with its code. It is a view of the system on its own: it reads nothing but itself
//! and what a page uses from its folder, it calls nobody until the user lets it, and it starts again when its file changes.
use super::*;
use crate::{cards, sides::action};
use bruh_core::model::id;
use futures::{StreamExt, channel::mpsc};
use std::{borrow::Cow, io::{Read, Seek, SeekFrom}, time::{Duration, SystemTime}};
use wry::{PageLoadEvent, Rect, WebView, WebViewBuilder, dpi::{LogicalPosition, LogicalSize}, http::{Request, Response}};

const SCHEME: &str = "artifact";
const PLACE: &str = if cfg!(windows) { "http://artifact.localhost/" } else { "artifact://localhost/" };
/// Without the net: only itself, what is in its folder and what it carries inside.
const ALONE: &str = "default-src 'self' artifact: data: blob: 'unsafe-inline' 'unsafe-eval'; object-src 'none'; form-action 'none'";
/// It tells when it is there, when it asks for something of the net and the link the user presses. What the page itself runs comes later
/// and never sees the word that each message begins with, so it cannot open anything in the name of the user.
const EARS: &str = r#"(() => {
  const h = window.webkit?.messageHandlers?.ipc || window.chrome?.webview; if (!h) return;
  const post = h.postMessage.bind(h), text = JSON.stringify.bind(JSON), on = window.addEventListener.bind(window), A = HTMLAnchorElement, own = '%own%';
  // Only the bare text goes through JSON: an object would call a toJSON the page may have put on every object.
  const say = (k, v) => post('%word%{"k":"' + k + '","v":' + (v ? text('' + v) : 'null') + '}');
  on('DOMContentLoaded', e => { if (e.isTrusted) say('ready') });
  on('securitypolicyviolation', e => { if (e.isTrusted && /^(https?|wss?):/.test(e.blockedURI)) say('net') }, true);
  on('click', e => {
    if (!e.isTrusted) return;
    const a = e.composedPath().find(n => n instanceof A && n.href); if (!a) return;
    const to = String(a.href); if (/^(https?|mailto):/.test(to) && !to.startsWith(own)) { e.preventDefault(); say('link', to) }
  }, true);
})();"#;
/// Wide enough for the page and its code side by side; narrower, one is over the other.
const ABREAST: f32 = 720.0;

/// What is seen of it.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Way { #[default] Page, Both, Code }

pub(super) fn is(path: &Path) -> bool { path.extension().is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm")) }

enum Told { Ready, Net, Link(String) }
pub(super) struct Live {
    path: PathBuf, view: Option<WebView>, _said: Option<Task<()>>, _watch: Task<()>,
    at: Option<(Bounds<Pixels>, f32)>, seen: bool, ready: bool,
    /// Where the view could not be made only its code is left.
    broken: bool,
    /// It asked for something of the net, and whether the user lets it.
    asks: bool, online: bool,
    /// Its code is read the first time it is wanted.
    code: Option<Entity<Reader>>,
}
impl Drop for Live { fn drop(&mut self) { self.rest(); } }
impl Live {
    pub(super) fn new(path: PathBuf, cx: &mut Context<Room>) -> Live {
        let at = path.clone();
        // A model corrects the same file: what is seen follows it.
        let watch = cx.spawn(async move |this, cx| {
            let mut seen: Option<SystemTime> = None;
            loop {
                let file = at.clone();
                let stamp = cx.background_executor().spawn(async move { std::fs::metadata(file).and_then(|m| m.modified()).ok() }).await;
                let new = stamp.is_some() && seen.is_some() && stamp != seen;
                if stamp.is_some() { seen = stamp; }
                if this.update(cx, |room, cx| if new && let Viewer::Live(page) = &mut room.parts.outputs.viewer && page.path == at { page.again(); cx.notify(); }).is_err() { return; }
                cx.background_executor().timer(Duration::from_millis(900)).await;
            }
        });
        Live { path, view: None, _said: None, _watch: watch, at: None, seen: false, ready: false, broken: false, asks: false, online: false, code: None }
    }
    /// A place of its code that somebody names. `false`: none was.
    pub(super) fn aim(&mut self, target: &find::Target, cx: &mut Context<Room>) -> bool {
        if target.find.is_empty() && target.line.is_none() { return false; }
        self.code(cx).update(cx, |r, cx| { r.aim(&target.find, cx); r.line(target.line, cx) });
        true
    }
    fn code(&mut self, cx: &mut Context<Room>) -> Entity<Reader> { let path = self.path.clone(); self.code.get_or_insert_with(|| cx.new(|cx| Reader::bare(path, cx))).clone() }
    fn again(&mut self) { self.asks = false; if let Some(v) = &self.view { let _ = v.reload(); } }
    /// It stops: out of sight it would go on sounding and working.
    fn rest(&mut self) { if let Some(v) = self.view.take() { crate::web::let_go(&v); } (self._said, self.at, self.seen, self.ready) = (None, None, false, false); }
    fn show(&mut self, yes: bool) {
        if self.seen == yes { return; }
        if let Some(v) = &self.view { if !yes { crate::web::let_go(v); } let _ = v.set_visible(yes); self.seen = yes; }
    }
    fn place(&mut self, at: Bounds<Pixels>) {
        let here = Some((at, crate::zoom::now()));
        if self.at == here { return; }
        if let Some(v) = &self.view { crate::zoom::seat(v, at); self.at = here; }
    }
    fn make(&mut self, window: &mut Window, cx: &mut Context<Room>) {
        if self.view.is_some() || self.broken { return; }
        let (tell, mut told) = mpsc::unbounded::<Told>();
        let ready = tell.clone();
        let word = id();
        let (root, file, online) = (self.path.parent().map(Path::to_path_buf).unwrap_or_default(), self.path.clone(), self.online);
        let name = self.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let view = WebViewBuilder::new()
            // Off the thread that draws: a page may weigh what a film does, or still be in the cloud.
            .with_asynchronous_custom_protocol(SCHEME.into(), move |_, request, answer| { let (root, file) = (root.clone(), file.clone()); std::thread::spawn(move || answer.respond(serve(&root, &file, online, &request))); })
            .with_url(format!("{PLACE}{}", encoded(&name)))
            .with_initialization_script(EARS.replace("%word%", &word).replace("%own%", PLACE))
            .with_incognito(true).with_visible(false).with_focused(false).with_accept_first_mouse(true)
            .with_bounds(Rect { position: LogicalPosition::new(-30000.0, 0.0).into(), size: LogicalSize::new(640.0, 480.0).into() })
            // It never goes anywhere by itself.
            .with_navigation_handler(|url| url.starts_with(PLACE) || url.starts_with("about:") || url.starts_with("blob:"))
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny).with_download_started_handler(|_, _| false)
            .with_on_page_load_handler(move |event, _| if matches!(event, PageLoadEvent::Finished) { let _ = ready.unbounded_send(Told::Ready); })
            .with_ipc_handler(move |m| {
                let Some(said) = m.body().strip_prefix(word.as_str()).and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok()) else { return };
                let _ = match said["k"].as_str() { Some("ready") => tell.unbounded_send(Told::Ready), Some("net") => tell.unbounded_send(Told::Net), Some("link") => tell.unbounded_send(Told::Link(said["v"].as_str().unwrap_or("").to_owned())), _ => Ok(()) };
            })
            .build_as_child(window);
        let Ok(view) = view else { self.broken = true; return };
        let path = self.path.clone();
        self._said = Some(cx.spawn(async move |this, cx| while let Some(said) = told.next().await {
            let done = this.update(cx, |room, cx| {
                let Viewer::Live(page) = &mut room.parts.outputs.viewer else { return };
                if page.path != path { return; }
                match said {
                    Told::Ready => { if page.ready { return; } page.ready = true }
                    Told::Net => { if page.asks || page.online { return; } page.asks = true }
                    Told::Link(url) => { if ["https://", "http://", "mailto:"].iter().any(|s| url.starts_with(s)) { cx.open_url(&url); } return }
                }
                cx.notify();
            });
            if done.is_err() { return; }
        }));
        self.view = Some(view);
    }
}

/// Before anything is drawn: out of sight when something of the window goes over it, and stopped when its panel is not there.
pub(super) fn sync(room: &mut Room, cx: &mut Context<Room>) {
    if !matches!(room.parts.outputs.viewer, Viewer::Live(_)) { return; }
    let there = room.side == Some(Side::File) && room.parts.stage.roomy();
    let clear = room.parts.sides.shows(Side::File) && room.parts.stage.lay.is_none() && !crate::parts::covered(room, cx) && !cards::over_page(cx);
    let way = room.parts.outputs.way;
    let Viewer::Live(page) = &mut room.parts.outputs.viewer else { return };
    if !there { page.rest(); } else { page.show(clear && way != Way::Code && page.ready && page.at.is_some()); }
}

/// Over the page: how it is seen, and to start it again. In a row of its own, since the header is full in a narrow panel.
fn bar(way: Way, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let me = cx.entity().downgrade();
    let ways = [Way::Page, Way::Both, Way::Code];
    div().flex_none().w_full().flex().items_center().justify_between().gap(px(8.0)).px(px(12.0)).pb(px(8.0))
        .child(div().w(px(258.0)).min_w_0().child(crate::tunes::tabs("live-way", &[t!("Vista previa"), t!("Ambos"), t!("Código")], ways.iter().position(|w| *w == way).unwrap_or(0), window, cx, move |i, _, cx| {
            let _ = me.update(cx, |room, cx| { room.parts.outputs.way = ways[i]; cx.notify(); });
        })))
        .when(way != Way::Code, |d| d.child(action("live-again", "rotate-cw", t!("Desde el principio"), false, cx).on_click(cx.listener(|room, _, _, cx| { if let Viewer::Live(page) = &mut room.parts.outputs.viewer { page.again(); } cx.notify(); }))))
}

pub(super) fn page(room: &mut Room, width: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let me = cx.entity().downgrade();
    let way = room.parts.outputs.way;
    let Viewer::Live(page) = &mut room.parts.outputs.viewer else { return div().into_any_element() };
    if way != Way::Code { page.make(window, cx); }
    let way = if page.broken { Way::Code } else { way };
    let code = (way != Way::Page).then(|| page.code(cx));
    let broken = page.broken;
    let (ready, asks) = (page.ready, page.asks && !page.online);
    let line = l.ink.opacity(0.08);
    let shown = (way != Way::Code).then(|| div().size_full().flex().flex_col()
        .when(asks, |d| d.child(div().flex_none().flex().items_center().gap(px(8.0)).px(px(12.0)).py(px(6.0)).border_b_1().border_color(line).text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft)
            .child(glyph("globe", 14.0, l.soft)).child(div().flex_1().min_w_0().child(t!("Esta página pide cosas de internet")))
            .child(div().id("live-net").flex_none().px(px(9.0)).py(px(3.0)).rounded(px(7.0)).bg(l.ink.opacity(0.08)).hover(move |s| s.bg(l.ink.opacity(0.13))).cursor_pointer().text_color(l.ink).font_weight(FontWeight::MEDIUM).child(t!("Permitir"))
                .on_click(cx.listener(|room, _, _, cx| { if let Viewer::Live(page) = &mut room.parts.outputs.viewer { page.online = true; page.rest(); } cx.notify(); })))))
        .child(div().relative().flex_1().min_h_0().w_full()
            .when(!ready, |d| d.child(div().absolute().inset_0().flex().items_center().justify_center().text_size(px(13.0)).text_color(l.soft).child(crate::speech::shimmer(t!("Abriendo…")))))
            .child(crate::web::hole(move |b, cx| { let _ = me.update(cx, |room, cx| if let Viewer::Live(page) = &mut room.parts.outputs.viewer { let new = page.at.is_none(); page.place(b); if new && page.at.is_some() { cx.notify(); } }); }))));
    let code = code.map(|reader| div().size_full().px(px(8.0)).child(reader));
    let bar = (!broken).then(|| bar(way, window, cx));
    let whole = div().w_full().flex_1().min_h_0().flex().border_t_1().border_color(line);
    let abreast = width >= ABREAST;
    let whole = match (shown, code) {
        (Some(shown), Some(code)) if abreast => whole.child(div().w(relative(0.56)).h_full().flex_none().child(shown)).child(div().flex_1().min_w_0().h_full().border_l_1().border_color(line).child(code)),
        (Some(shown), Some(code)) => whole.flex_col().child(div().h(relative(0.56)).w_full().flex_none().child(shown)).child(div().flex_1().min_h_0().w_full().border_t_1().border_color(line).child(code)),
        (shown, code) => whole.children(shown).children(code),
    };
    div().size_full().flex().flex_col().children(bar).child(whole).into_any_element()
}

pub(super) fn in_browser(path: &Path, cx: &mut App) {
    let mut url = String::from(if cfg!(windows) { "file:///" } else { "file://" });
    url.push_str(&path.to_string_lossy().replace('\\', "/").split('/').enumerate().map(|(n, p)| if cfg!(windows) && n == 0 { p.to_owned() } else { encoded(p) }).collect::<Vec<_>>().join("/"));
    cx.open_url(&url);
}
/// The file as it is, not as it is read here, where what it carries inside is folded.
pub(super) fn copy(path: &Path, cx: &mut App) {
    let path = path.to_path_buf();
    cx.spawn(async move |cx| { if let Ok(text) = cx.background_executor().spawn(async move { std::fs::read_to_string(path) }).await { let _ = cx.update(|cx| crate::shortcuts::copy(text, cx)); } }).detach();
}
/// Sets going a page that came written in an answer, from a file of its own. In the small chat there is no beside: it grows first.
pub(crate) fn play(text: &str, window: &mut Window, cx: &mut App) {
    let Some(room) = cx.try_global::<Beside>().map(|b| b.room.clone()) else { return };
    let text = text.to_owned();
    window.defer(cx, move |window, cx| { let _ = room.update(cx, |room, cx| {
        let file = room.desk.home.join("artifacts").join(format!("{:016x}", { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); text.hash(&mut h); h.finish() })).join(format!("{}.html", titled(&text)));
        let kept = file.is_file() || file.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok()) && std::fs::write(&file, &text).is_ok();
        if !kept { room.notice = Some(t!("No pude guardar la página.").into()); return cx.notify(); }
        if !room.parts.stage.roomy() { crate::stage::open(room, crate::stage::Page::Chat, window, cx); }
        if room.parts.outputs.way == Way::Code { room.parts.outputs.way = Way::Page; }
        open_at(room, file, Default::default(), cx);
    }); });
}
/// The name of a page, by its title.
fn titled(text: &str) -> String {
    let low = text.to_ascii_lowercase();
    let said = low.find("<title>").and_then(|a| { let a = a + 7; Some(&text[a..a + low[a..].find("</title>")?]) }).unwrap_or("");
    let clean: String = said.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { ' ' }).collect();
    let short: String = clean.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(48).collect();
    if short.trim().is_empty() { t!("Página").into() } else { short.trim().into() }
}

fn encoded(name: &str) -> String { name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn mime(path: &Path) -> Option<&'static str> {
    Some(match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8", "css" => "text/css; charset=utf-8", "js" | "mjs" => "text/javascript; charset=utf-8", "json" | "map" => "application/json", "wasm" => "application/wasm",
        "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", "webp" => "image/webp", "avif" => "image/avif", "svg" => "image/svg+xml", "ico" => "image/x-icon",
        "woff" => "font/woff", "woff2" => "font/woff2", "ttf" => "font/ttf", "otf" => "font/otf",
        "mp4" | "m4v" => "video/mp4", "webm" => "video/webm", "mov" => "video/quicktime", "mp3" => "audio/mpeg", "wav" => "audio/wav", "m4a" => "audio/mp4", "ogg" => "audio/ogg", "glb" => "model/gltf-binary", "gltf" => "model/gltf+json",
        _ => return None,
    })
}
/// What the page may read: itself and what pages are made of, inside its folder. Nothing hidden, and no link leads out of it.
fn allowed(root: &Path, file: &Path, asked: &str) -> Option<PathBuf> {
    let asked = document::unescape(asked.trim_start_matches('/'));
    let want = Path::new(&asked);
    if want.components().any(|c| !matches!(c, std::path::Component::Normal(n) if !n.to_string_lossy().starts_with('.'))) && root.join(want) != file { return None; }
    let at = root.join(want).canonicalize().ok()?;
    if at == file.canonicalize().ok()? { return Some(at); }
    (at.starts_with(root.canonicalize().ok()?) && at.is_file() && mime(&at).is_some()).then_some(at)
}
/// «bytes=5-», «bytes=0-99», «bytes=-20»: films are asked for by pieces.
fn piece(said: &str, size: u64) -> Option<(u64, u64)> {
    let (a, b) = said.strip_prefix("bytes=")?.split(',').next()?.split_once('-')?;
    let last = size.checked_sub(1)?;
    let (from, to) = match (a.trim().parse::<u64>().ok(), b.trim().parse::<u64>().ok()) { (Some(a), Some(b)) => (a, b.min(last)), (Some(a), None) => (a, last), (None, Some(n)) => (size.saturating_sub(n), last), _ => return None };
    (from <= to).then_some((from, to))
}
fn serve(root: &Path, file: &Path, online: bool, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let mut out = Response::builder().header("Cache-Control", "no-store").header("X-Content-Type-Options", "nosniff");
    if !online { out = out.header("Content-Security-Policy", ALONE); }
    let found = allowed(root, file, request.uri().path()).and_then(|at| { let mut f = std::fs::File::open(&at).ok()?; let size = f.metadata().ok()?.len();
        let part = request.headers().get("range").and_then(|r| piece(r.to_str().ok()?, size));
        let (from, long) = part.map_or((0, size), |(a, b)| (a, b - a + 1));
        f.seek(SeekFrom::Start(from)).ok()?;
        let mut bytes = vec![];
        f.take(long).read_to_end(&mut bytes).ok()?;
        Some((bytes, mime(&at).unwrap_or("text/html; charset=utf-8"), part, size)) });
    match found {
        Some((bytes, kind, part, size)) => {
            out = out.header("Content-Type", kind).header("Accept-Ranges", "bytes");
            if let Some((a, b)) = part { out = out.status(206).header("Content-Range", format!("bytes {a}-{b}/{size}")); }
            out.body(bytes.into())
        }
        None => out.status(404).body(vec![].into()),
    }.unwrap_or_default()
}

/// The page as the system draws it, for the photos of a script: the window cannot take what is over it.
#[cfg(feature = "puppet")]
pub(super) fn photo(room: &Room, to: String) {
    let Viewer::Live(page) = &room.parts.outputs.viewer else { return eprintln!("sin página") };
    let (at, zoom) = page.at.unwrap_or_default();
    eprintln!("página {} {} {} {} · lista {} · a la vista {} · pide red {}", f32::from(at.origin.x), f32::from(at.origin.y), f32::from(at.size.width), f32::from(at.size.height), page.ready, page.seen, page.asks);
    if let Some(view) = &page.view { crate::canvas::picture(view, (f32::from(at.size.width) * zoom) as f64, move |png| { if let Some(png) = png { let _ = std::fs::write(&to, png); eprintln!("foto {to}"); } }); }
}

#[cfg(test)]
mod tests {
    // Not all of it: GPUI has a `test` of its own.
    use super::{allowed, encoded, id, piece, titled};
    #[test]
    fn a_page_reads_only_itself_and_what_pages_are_made_of() {
        let base = std::env::temp_dir().join(format!("bruh-live-{}", id()));
        let root = base.join("mi página");
        std::fs::create_dir_all(root.join("img")).unwrap();
        for f in ["mi página/Un índice.html", "mi página/img/a.png", "mi página/estilo.css", "mi página/.env.json", "mi página/cuentas.xlsx", "fuera.png"] { std::fs::write(base.join(f), "x").unwrap(); }
        let file = root.join("Un índice.html");
        let sees = |asked: &str| allowed(&root, &file, asked).is_some();
        assert!(sees(&format!("/{}", encoded("Un índice.html"))) && sees("/img/a.png") && sees("/estilo.css"));
        for no in ["/../fuera.png", "/%2e%2e/fuera.png", "/.env.json", "/cuentas.xlsx", "//etc/hosts", "/no.png", "/"] { assert!(!sees(no), "{no}"); }
        #[cfg(unix)]
        { std::os::unix::fs::symlink(base.join("fuera.png"), root.join("dentro.png")).unwrap(); assert!(!sees("/dentro.png"), "a link leads out"); }
        std::fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn a_film_is_given_by_pieces() {
        assert_eq!((piece("bytes=0-99", 1000), piece("bytes=900-", 1000), piece("bytes=-20", 1000), piece("bytes=0-5000", 1000)), (Some((0, 99)), Some((900, 999)), Some((980, 999)), Some((0, 999))));
        assert_eq!((piece("bytes=1000-", 1000), piece("bytes=x", 1000), piece("bytes=0-", 0)), (None, None, None));
    }
    #[test]
    fn a_page_is_called_by_its_title() {
        assert_eq!(titled("<html><TITLE>Olas / mareas: 2026</TITLE>"), "Olas mareas 2026");
        assert!(!titled("<title></title><p>").is_empty() && !titled("<p>").contains('/'));
    }
}
