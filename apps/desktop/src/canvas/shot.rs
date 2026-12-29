//! The designs are web pages and everything else on the canvas is drawn here, so each design is looked at once in a page out
//! of sight: its picture, its height and where its elements are. The same page runs the functions of `CanvasPage.swift` that
//! change the source. The page is there only while there is something to do.
use super::{studio::Pick, *};
use crate::room::Room;
use bruh_core::board::{Kind, design, store as boards};
use futures::{StreamExt, channel::{mpsc, oneshot}};
use serde_json::{Value, json};
use std::{collections::{HashMap, VecDeque}, hash::{DefaultHasher, Hash, Hasher}, path::{Path, PathBuf}, time::{Duration, Instant}};
use wry::{Rect, WebView, WebViewBuilder, dpi::{LogicalPosition, LogicalSize}};

/// Said by the page that does the work: it loads a design in a sandboxed frame, as tall as it turns out to be.
const GLUE: &str = r#"
const say=m=>window.ipc.postMessage(JSON.stringify(m));
const probe=`(()=>{const brief=t=>{t=t.trim().replace(/\\s+/g,' ');return t.length>34?t.slice(0,34).replace(/\\s+\\S*$/,'')+'…':t};
const all=()=>[...document.body.querySelectorAll('[data-b]')].slice(0,900).map(e=>{const r=e.getBoundingClientRect(),h=e.matches('section,article,header,footer,main,nav,aside,form,div')&&e.querySelector('h1,h2,h3,h4');return{n:+e.dataset.b,tag:e.tagName.toLowerCase(),name:brief(e.getAttribute('aria-label')||(h?h.innerText:'')||e.innerText||e.getAttribute('alt')||''),x:r.x,y:r.y,w:r.width,h:r.height}}).filter(e=>e.w>1&&e.h>1);
addEventListener('message',m=>{if(m.data&&m.data.bruh&&m.data.all)setTimeout(()=>parent.postMessage({bruh:1,found:all()},'*'),30)})})()`;
let frame=null,job=0;
function load(id,text,w,tall){job=id;if(frame)frame.remove();const f=frame=document.createElement('iframe');f.setAttribute('sandbox','allow-scripts');
 f.style.cssText='position:absolute;left:0;top:0;border:0;background:#fff;width:'+w+'px;height:'+tall+'px';
 const s=dress(text,tall,false);const at=s.lastIndexOf('</body>');f.srcdoc=s.slice(0,at)+'<script>'+probe+'<\/script>'+s.slice(at);
 let height=tall,done=false;const finish=()=>{if(done||frame!==f)return;done=true;f.contentWindow.postMessage({bruh:1,all:1},'*')};
 addEventListener('message',function hear(m){if(frame!==f)return removeEventListener('message',hear);const d=m.data;if(!d||d.bruh!==1||m.source!==f.contentWindow)return;
  if(d.size>0){height=d.size}else if(d.found){removeEventListener('message',hear);say({k:'measured',job:id,h:height,found:d.found})}});
 f.onload=()=>setTimeout(finish,520);setTimeout(finish,2500);document.body.append(f)}
function fit(h){if(frame){frame.style.height=h+'px';setTimeout(()=>say({k:'fitted',job}),260)}}
"#;

fn page() -> String {
    let head = "<!doctype html><html><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval'; style-src 'unsafe-inline'; img-src bruh-canvas: http://bruh-canvas.localhost data: blob:; media-src data: blob:; font-src data:; frame-src about: data:\"><style>html,body{margin:0;overflow:hidden}</style></head><body><script>";
    [head, include_str!("../../assets/canvas/frame.js"), include_str!("../../assets/canvas/tools.js"), GLUE, "say({k:'ready'})</script></body></html>"].concat()
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, PartialEq)]
pub struct Element { pub n: usize, pub tag: String, pub name: String, pub x: f64, pub y: f64, pub w: f64, pub h: f64 }
impl Element { pub fn label(&self) -> String { if self.name.is_empty() { format!("<{}>", self.tag) } else { self.name.clone() } } }

struct Thumb { key: u64, path: Option<PathBuf>, elements: Vec<Element> }
#[derive(serde::Deserialize, serde::Serialize)]
struct Kept { h: f64, elements: Vec<Element> }
struct Job { number: u64, piece: String, key: u64, html: String, width: f64, low: f64, height: f64, elements: Vec<Element>, started: Instant, /// A look asked by a model: the picture goes there and nothing is kept.
    tell: Option<Seen> }
type Seen = oneshot::Sender<Option<Vec<u8>>>;
enum Msg { Said(Value), Picture(u64, Option<Vec<u8>>), Answer(u64, String) }
type Then = Box<dyn FnOnce(&mut Room, String, &mut Context<Room>)>;
struct Bench { view: WebView, tell: mpsc::UnboundedSender<Msg>, _reader: Task<()>, ready: bool }

pub struct Shots {
    bench: Option<Bench>,
    thumbs: HashMap<String, Thumb>,
    job: Option<Job>,
    looking: bool,
    /// The design being written, seen before it is finished.
    pub drafts: HashMap<String, String>,
    looks: VecDeque<(String, f64, Seen)>,
    calls: VecDeque<(String, Then)>,
    waiting: HashMap<u64, Then>,
    next: u64,
    /// Why there are no pictures, once.
    broken: bool,
}
impl Default for Shots { fn default() -> Shots { Shots { bench: None, thumbs: HashMap::new(), job: None, looking: false, drafts: HashMap::new(), looks: VecDeque::new(), calls: VecDeque::new(), waiting: HashMap::new(), next: 0, broken: false } } }
impl Shots {
    pub fn picture(&self, piece: &str) -> Option<&Path> { self.thumbs.get(piece).and_then(|t| t.path.as_deref()) }
    pub fn element(&self, piece: &str, n: usize) -> Option<&Element> { self.thumbs.get(piece)?.elements.iter().find(|e| e.n == n) }
    /// The smallest element that covers the point, which is the one on top of it.
    pub fn at(&self, piece: &str, x: f64, y: f64) -> Option<usize> { smallest(&self.thumbs.get(piece)?.elements, x, y) }
    #[cfg(feature = "puppet")]
    pub fn busy(&self) -> bool { self.job.is_some() || self.looking }
}
pub fn smallest(all: &[Element], x: f64, y: f64) -> Option<usize> {
    all.iter().filter(|e| x >= e.x && y >= e.y && x <= e.x + e.w && y <= e.y + e.h).min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)).then(b.n.cmp(&a.n))).map(|e| e.n)
}
fn sized(s: Option<&super::Studio>, piece: &str) -> bool { s.and_then(|s| s.board.piece(piece)).is_some_and(|p| p.sized) }
fn key(html: &str, width: f64, set: Option<f64>) -> u64 {
    let mut h = DefaultHasher::new();
    html.hash(&mut h);
    (width as u64).hash(&mut h);
    // Without a height of its own the key is the one it always had: the pictures kept from before still serve.
    if let Some(set) = set { (set as u64).hash(&mut h); }
    h.finish()
}
/// The height a design starts with, for what it asks of its window (`tallOf`).
fn tall(width: f64) -> f64 { if width < 600.0 { 844.0 } else { 800.0 } }
/// The pictures of the canvas, in the address each system gives its own schemes.
fn local(html: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(windows) { html.replace("bruh-canvas://", "http://bruh-canvas.localhost/").into() } else { html.into() }
}

/// What the design needs, if anything, and what is waiting to be done in the page.
pub fn work(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let state = &mut room.parts.canvas;
    let Some(s) = &state.studio else { return };
    if !s.ready { return; }
    let shots = &mut state.ui.shots;
    if shots.broken { return; }
    if shots.job.as_ref().is_some_and(|j| j.started.elapsed() > Duration::from_secs(12)) { shots.job = None; shots.bench = None; }
    // A look goes before the pictures of the canvas: someone is waiting for it.
    if shots.job.is_none() && !shots.looking && let Some((html, width, tell)) = shots.looks.pop_front() {
        let format = design::Format::of(width);
        let low = if format == design::Format::Component { 40.0 } else { format.size().1 };
        shots.next += 1;
        shots.job = Some(Job { number: shots.next, piece: String::new(), key: 0, html, width, low, height: low, elements: vec![], started: Instant::now(), tell: Some(tell) });
    }
    if shots.job.is_none() && !shots.looking {
        let next = s.board.pieces.iter().filter(|p| p.kind == Kind::Page).find_map(|p| {
            let html = shots.drafts.get(&p.id).unwrap_or(&p.html);
            if html.is_empty() { return None; }
            let set = p.sized.then_some(p.h);
            let k = key(html, p.w, set);
            (shots.thumbs.get(&p.id).is_none_or(|t| t.key != k)).then(|| (p.id.clone(), k, html.clone(), p.w, design::Format::of(p.w), set))
        });
        if let Some((piece, k, html, width, format, set)) = next {
            // A height set by hand is the height it is looked at with.
            let low = set.unwrap_or(if format == design::Format::Component { 40.0 } else { format.size().1 });
            let folder = boards::folder(&s.home, &s.board.id);
            shots.next += 1;
            let number = shots.next;
            shots.looking = true;
            cx.spawn(async move |this, cx| {
                // Looked at before: its picture and what was in it are kept with the canvas.
                let (image, note) = (folder.join(".vistas").join(format!("{piece}-{k:016x}.png")), folder.join(".vistas").join(format!("{piece}-{k:016x}.json")));
                let kept = cx.background_executor().spawn({ let image = image.clone(); async move { image.exists().then(|| std::fs::read(note).ok().and_then(|b| serde_json::from_slice::<Kept>(&b).ok())).flatten() } }).await;
                let _ = this.update(cx, |room, cx| {
                    let shots = &mut room.parts.canvas.ui.shots;
                    shots.looking = false;
                    match kept {
                        Some(kept) => {
                            shots.thumbs.insert(piece.clone(), Thumb { key: k, path: Some(image), elements: kept.elements });
                            if let Some(s) = &mut room.parts.canvas.studio { let h = kept.h; s.adjust(|b| if let Some(p) = b.piece_mut(&piece).filter(|p| !p.sized) { p.h = h }); }
                        }
                        None => shots.job = Some(Job { number, piece, key: k, html, width, low, height: low, elements: vec![], started: Instant::now(), tell: None }),
                    }
                    cx.notify();
                });
            }).detach();
        }
    }
    let wanted = shots.job.is_some() || !shots.calls.is_empty();
    if wanted && shots.bench.is_none() { open(room, window, cx); }
    let shots = &mut room.parts.canvas.ui.shots;
    // Nothing left to do: the page goes away.
    if !wanted && shots.waiting.is_empty() && !shots.looking { shots.bench = None; return; }
    pump(room);
}

/// A picture of a design laid out at that width, as PNG. It never comes when this computer cannot take them.
pub fn look(room: &mut Room, html: String, width: f64) -> oneshot::Receiver<Option<Vec<u8>>> {
    let (tell, told) = oneshot::channel();
    let shots = &mut room.parts.canvas.ui.shots;
    if !shots.broken { shots.looks.push_back((html, width, tell)); }
    told
}
/// Lets the page go when nothing else wants it: the canvas may not be on screen to do it.
pub fn rest(room: &mut Room) {
    let shots = &mut room.parts.canvas.ui.shots;
    if shots.job.is_none() && !shots.looking && shots.looks.is_empty() && shots.calls.is_empty() && shots.waiting.is_empty() { shots.bench = None; }
}

/// Sends the page what it is waiting for, once it is there.
fn pump(room: &mut Room) {
    let state = &mut room.parts.canvas;
    let shots = &mut state.ui.shots;
    let Some(bench) = &shots.bench else { return };
    if !bench.ready { return; }
    while let Some((script, then)) = shots.calls.pop_front() {
        shots.next += 1;
        let (id, tell) = (shots.next, bench.tell.clone());
        shots.waiting.insert(id, then);
        let _ = bench.view.evaluate_script_with_callback(&script, move |raw| { let _ = tell.unbounded_send(Msg::Answer(id, raw)); });
    }
    if let Some(job) = &mut shots.job {
        if !job.html.is_empty() {
            let html = std::mem::take(&mut job.html);
            let high = if sized(state.studio.as_deref(), &job.piece) { job.low } else { tall(job.width) };
            let _ = bench.view.set_bounds(bounds(job.width, high));
            let _ = bench.view.evaluate_script(&format!("load({},{},{},{})", job.number, json!(local(&html)), job.width, high));
        }
    }
}
/// Far off the window, where it cannot be seen or touched.
fn bounds(width: f64, height: f64) -> Rect { Rect { position: LogicalPosition::new(-30000.0, 0.0).into(), size: LogicalSize::new(width, height).into() } }

fn open(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let (tell, mut told) = mpsc::unbounded::<Msg>();
    let said = tell.clone();
    let home = room.desk.home.clone();
    let view = WebViewBuilder::new().with_html(page()).with_incognito(true).with_focused(false).with_bounds(bounds(1280.0, 800.0))
        .with_custom_protocol(boards::SCHEME.into(), move |_, request| serve(&home, request.uri().to_string()))
        .with_navigation_handler(|url| url.starts_with("about:") || url.starts_with("data:") || url.starts_with("http://wry.localhost") || url.starts_with("wry:"))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny).with_download_started_handler(|_, _| false)
        // Only what the page of this file says: the designs are in frames of their own and cannot reach it.
        .with_ipc_handler(move |m| if let Ok(v) = serde_json::from_str::<Value>(m.body()) { let _ = said.unbounded_send(Msg::Said(v)); })
        .build_as_child(window);
    let view = match view {
        Ok(view) => view,
        Err(why) => { let shots = &mut room.parts.canvas.ui.shots; (shots.broken, shots.job) = (true, None); shots.looks.clear(); if let Some(s) = &mut room.parts.canvas.studio { s.notice = tf!("No pude ver los diseños: {why}", why = why); } return; }
    };
    let reader = cx.spawn(async move |this, cx| while let Some(msg) = told.next().await {
        if this.update(cx, |room, cx| hear(room, msg, cx)).is_err() { return; }
    });
    room.parts.canvas.ui.shots.bench = Some(Bench { view, tell, _reader: reader, ready: false });
}
/// A picture of the canvas, asked by a design.
pub fn serve(home: &Path, url: String) -> wry::http::Response<std::borrow::Cow<'static, [u8]>> {
    let url = url.replace("http://bruh-canvas.localhost/", "bruh-canvas://");
    let file = boards::find(home, &url);
    let kind = match file.as_ref().and_then(|f| f.extension()).and_then(|e| e.to_str()) { Some("png") => "image/png", Some("jpg" | "jpeg") => "image/jpeg", Some("gif") => "image/gif", Some("webp") => "image/webp", Some("svg") => "image/svg+xml", Some("mp4") => "video/mp4", Some("mov") => "video/quicktime", _ => "application/octet-stream" };
    let bytes = file.and_then(|f| std::fs::read(f).ok());
    let status = if bytes.is_some() { 200 } else { 404 };
    wry::http::Response::builder().status(status).header("Content-Type", kind).header("Access-Control-Allow-Origin", "*").body(bytes.unwrap_or_default().into()).unwrap_or_default()
}

fn hear(room: &mut Room, msg: Msg, cx: &mut Context<Room>) {
    match msg {
        Msg::Answer(id, raw) => {
            let Some(then) = room.parts.canvas.ui.shots.waiting.remove(&id) else { return };
            let said = serde_json::from_str::<Value>(&raw).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
            then(room, said, cx);
        }
        Msg::Said(v) if v["k"] == "ready" => { if let Some(b) = &mut room.parts.canvas.ui.shots.bench { b.ready = true; } pump(room); }
        Msg::Said(v) if v["k"] == "measured" => {
            let shots = &mut room.parts.canvas.ui.shots;
            let Some(job) = shots.job.as_mut().filter(|j| v["job"] == j.number) else { return };
            // What a design says is taken with care: numbers in range and short words.
            job.height = if sized(room.parts.canvas.studio.as_deref(), &job.piece) { job.low.max(40.0) } else { v["h"].as_f64().unwrap_or(job.low).clamp(job.low.max(40.0), 6400.0).ceil() };
            job.elements = serde_json::from_value::<Vec<Element>>(v["found"].clone()).unwrap_or_default();
            for e in &mut job.elements { e.name = e.name.chars().take(60).collect(); e.tag = e.tag.chars().filter(char::is_ascii_alphanumeric).take(20).collect(); }
            let (piece, height, width) = (job.piece.clone(), job.height, job.width);
            if let Some(bench) = &shots.bench {
                let _ = bench.view.set_bounds(bounds(width, height));
                let _ = bench.view.evaluate_script(&format!("fit({height})"));
            }
            if let Some(s) = &mut room.parts.canvas.studio { s.adjust(|b| if let Some(p) = b.piece_mut(&piece).filter(|p| !p.sized) { if (p.h - height).abs() > 1.0 { p.h = height } }); }
        }
        Msg::Said(v) if v["k"] == "fitted" => {
            let shots = &room.parts.canvas.ui.shots;
            let Some((job, bench)) = shots.job.as_ref().filter(|j| v["job"] == j.number).zip(shots.bench.as_ref()) else { return };
            // No bigger than it is ever seen.
            let most = if job.tell.is_some() { 1280.0 } else { 720.0 };
            let (number, tell) = (job.number, bench.tell.clone());
            picture(&bench.view, job.width.min(most), move |png| { let _ = tell.unbounded_send(Msg::Picture(number, png)); });
        }
        Msg::Said(_) => {}
        Msg::Picture(number, bytes) => {
            let shots = &mut room.parts.canvas.ui.shots;
            let Some(job) = shots.job.take_if(|j| j.number == number) else { return };
            if let Some(tell) = job.tell { let _ = tell.send(bytes); return cx.notify(); }
            let Some(bytes) = bytes else {
                shots.thumbs.insert(job.piece, Thumb { key: job.key, path: None, elements: job.elements });
                return cx.notify();
            };
            let Some(s) = &room.parts.canvas.studio else { return };
            let folder = boards::folder(&s.home, &s.board.id).join(".vistas");
            let (piece, k, elements, height) = (job.piece, job.key, job.elements, job.height);
            cx.spawn(async move |this, cx| {
                let done = cx.background_executor().spawn({ let (piece, elements) = (piece.clone(), elements.clone()); async move {
                    std::fs::create_dir_all(&folder).ok()?;
                    // The ones of before go.
                    for old in std::fs::read_dir(&folder).ok()?.flatten() { if old.file_name().to_string_lossy().starts_with(&piece) { let _ = std::fs::remove_file(old.path()); } }
                    let image = folder.join(format!("{piece}-{k:016x}.png"));
                    std::fs::write(&image, bytes).ok()?;
                    std::fs::write(folder.join(format!("{piece}-{k:016x}.json")), serde_json::to_vec(&Kept { h: height, elements }).ok()?).ok()?;
                    Some(image)
                } }).await;
                let _ = this.update(cx, |room, cx| {
                    room.parts.canvas.ui.shots.thumbs.insert(piece, Thumb { key: k, path: done, elements });
                    cx.notify();
                });
            }).detach();
            return;
        }
    }
    cx.notify();
}

/// The picture of what the page shows, as PNG.
#[cfg(target_os = "macos")]
pub fn picture(view: &WebView, width: f64, done: impl Fn(Option<Vec<u8>>) + 'static) {
    use block2::RcBlock;
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
    use objc2_foundation::{NSDictionary, NSNumber};
    use wry::WebViewExtMacOS;
    let web = view.webview();
    let block = RcBlock::new(move |image: *mut NSImage, _: *mut AnyObject| {
        let png = (|| {
            // SAFETY: WebKit hands over an image that lives while this runs, or nothing.
            let image = unsafe { image.as_ref() }?;
            let tiff = image.TIFFRepresentation()?;
            let bitmap = NSBitmapImageRep::imageRepWithData(&tiff)?;
            // SAFETY: PNG takes no properties.
            let data = unsafe { bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
            Some(data.to_vec())
        })();
        done(png);
    });
    // SAFETY: a configuration made here, and the selectors of WKSnapshotConfiguration and WKWebView with their own types.
    unsafe {
        let config: Retained<AnyObject> = msg_send![class!(WKSnapshotConfiguration), new];
        let wide = NSNumber::new_f64(width);
        let _: () = msg_send![&*config, setSnapshotWidth: &*wide];
        let _: () = msg_send![&*web, takeSnapshotWithConfiguration: &*config, completionHandler: &*block];
    }
}
#[cfg(windows)]
pub fn picture(view: &WebView, _: f64, done: impl Fn(Option<Vec<u8>>) + 'static) {
    use webview2_com::{CapturePreviewCompletedHandler, Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG};
    use windows::Win32::{System::Com::{IStream, STGM_CREATE, STGM_READWRITE, STGM_SHARE_DENY_WRITE}, UI::Shell::SHCreateStreamOnFileEx};
    use wry::WebViewExtWindows;
    // WebView2 writes the picture to a stream: a file of its own that is read back.
    let file = std::env::temp_dir().join(format!("bruh-lienzo-{}.png", bruh_core::model::id()));
    let wide: Vec<u16> = file.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
    let done = std::rc::Rc::new(done);
    // SAFETY: a null terminated name, and a stream that is only used here and by the capture.
    let asked = unsafe {
        SHCreateStreamOnFileEx(windows::core::PCWSTR(wide.as_ptr()), (STGM_CREATE | STGM_READWRITE | STGM_SHARE_DENY_WRITE).0, 0x80, true, None::<&IStream>).and_then(|stream| {
            let (held, done, file) = (stream.clone(), done.clone(), file.clone());
            let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
                drop(held);
                done(result.ok().and_then(|_| std::fs::read(&file).ok()));
                let _ = std::fs::remove_file(&file);
                Ok(())
            }));
            view.webview().CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &stream, &handler)
        })
    };
    if asked.is_err() { done(None); }
}
#[cfg(not(any(target_os = "macos", windows)))]
pub fn picture(_: &WebView, _: f64, done: impl Fn(Option<Vec<u8>>) + 'static) { done(None); }

/// Runs one of the functions of the page and gives back its words.
pub fn call(room: &mut Room, script: String, cx: &mut Context<Room>, then: impl FnOnce(&mut Room, String, &mut Context<Room>) + 'static) {
    room.parts.canvas.ui.shots.calls.push_back((script, Box::new(then)));
    cx.notify();
}
/// A function of the source, with the source itself put in first.
fn of_source(source: &str, what: String) -> String { format!("(()=>{{source.x={};return {what}}})()", json!(source)) }

/// Takes an element out as a design of its own, with the styles that reach it.
pub fn component(room: &mut Room, cx: &mut Context<Room>) {
    let Some(s) = &room.parts.canvas.studio else { return };
    let Some(pick) = s.pick.clone() else { return };
    let (Some(n), Some(piece)) = (pick.n, s.board.piece(&pick.piece).cloned()) else { return };
    let wide = room.parts.canvas.ui.shots.element(&piece.id, n).map_or(480.0, |e| e.w);
    call(room, of_source(&piece.html, format!("component('x',{n})")), cx, move |room, html, cx| {
        let Some(s) = &mut room.parts.canvas.studio else { return };
        if html.is_empty() { s.notice = t!("No se pudo separar ese elemento").into(); return cx.notify(); }
        let name = design::title(&html).map(|t| { let mut c = t.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }).unwrap_or_else(|| t!("Componente").into());
        let mut part = bruh_core::board::Piece::new(Kind::Page, &name, 0.0, 0.0, piece.w.min((wide + 64.0).max(320.0)).round(), 200.0);
        part.html = html; part.client = piece.client; part.model = piece.model.clone();
        (part.x, part.y) = s.board.place(part.w, part.h, Some(&piece.id), false);
        let new = part.id.clone();
        s.edit(t!("Crear componente"), |b| b.pieces.push(part));
        s.select(Some(Pick::of(&new)));
        s.aim = Some(super::studio::Aim::Piece(new));
        cx.notify();
    });
}
/// Links a screen, or the element picked in it, to another one.
pub fn lead(room: &mut Room, pick: &Pick, to: &str, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let Some(n) = pick.n else { s.lead(pick, to, None); return cx.notify() };
    let Some(html) = s.board.piece(&pick.piece).map(|p| p.html.clone()) else { return };
    let (pick, to) = (pick.clone(), to.to_owned());
    call(room, of_source(&html, format!("pathOf('x',{n})")), cx, move |room, path, cx| {
        let Some(s) = &mut room.parts.canvas.studio else { return };
        if path.is_empty() { s.notice = t!("Ese elemento ya no está en el diseño").into(); } else { s.lead(&pick, &to, Some(path)); }
        cx.notify();
    });
}

#[cfg(test)]
mod tests {
    use super::{Element, smallest};
    #[test]
    fn the_point_picks_what_is_on_top() {
        let e = |n, x, w: f64| Element { n, tag: "div".into(), name: String::new(), x, y: 0.0, w, h: 100.0 };
        let all = [e(0, 0.0, 500.0), e(1, 10.0, 100.0), e(2, 10.0, 100.0)];
        assert_eq!((smallest(&all, 20.0, 5.0), smallest(&all, 300.0, 5.0), smallest(&all, 900.0, 5.0)), (Some(2), Some(0), None));
    }
}
