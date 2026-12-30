//! The designs are web pages and everything else on the canvas is drawn here, so each design is looked at once in a page out
//! of sight: its picture, its height and where its elements are. The same page runs the functions of `CanvasPage.swift` that
//! change the source. The page is there only while there is something to do.
use super::{sharp::{self, Patch}, studio::Pick, *};
use crate::room::Room;
use bruh_core::board::{layers, Kind, design, store as boards};
use futures::{StreamExt, channel::{mpsc, oneshot}};
use serde_json::{Value, json};
use std::{collections::{HashMap, VecDeque}, hash::{DefaultHasher, Hash, Hasher}, path::{Path, PathBuf}, sync::Arc, time::{Duration, Instant}};
use wry::{Rect, WebView, WebViewBuilder, dpi::{LogicalPosition, LogicalSize}};

/// Said by the page that does the work: it loads a design in a sandboxed frame, as tall as it turns out to be, over the ones that
/// are being written (`live`), which stay there and would hide it from the picture. What comes in moving is put where it ends
/// (`rest`): with the window covered by another the system stops every movement, and what had not come in yet would be missing.
const GLUE: &str = r#"
const say=m=>window.ipc.postMessage(JSON.stringify(m));
const rest=`const rest=()=>{for(const a of document.getAnimations())try{a.finish()}catch(x){}};`;
const probe=`(()=>{${rest}const brief=t=>{t=t.trim().replace(/\\s+/g,' ');return t.length>34?t.slice(0,34).replace(/\\s+\\S*$/,'')+'…':t};
const deep=e=>{let c=0;for(let p=e.parentElement;p&&p!==document.body;p=p.parentElement)if(p.dataset.b!==undefined)c++;return c};
const all=()=>[...document.body.querySelectorAll('[data-b]')].slice(0,900).map(e=>{const r=e.getBoundingClientRect(),h=e.matches('section,article,header,footer,main,nav,aside,form,div')&&e.querySelector('h1,h2,h3,h4');return{n:+e.dataset.b,tag:e.tagName.toLowerCase(),name:brief(e.getAttribute('aria-label')||(h?h.innerText:'')||e.innerText||e.getAttribute('alt')||''),x:r.x,y:r.y,w:r.width,h:r.height,d:deep(e),s:bruhLook.style(e)}}).filter(e=>e.w>1&&e.h>1);
addEventListener('message',m=>{if(!m.data||!m.data.bruh||!m.data.all)return;rest();setTimeout(()=>parent.postMessage({bruh:1,found:all(),review:bruhLook.review()},'*'),30)})})()`;
let frame=null,job=0;
function load(id,text,w,tall){job=id;if(frame)frame.remove();const f=frame=document.createElement('iframe');f.setAttribute('sandbox','allow-scripts');
 f.style.cssText='position:absolute;left:0;top:0;border:0;background:#fff;width:'+w+'px;height:'+tall+'px;z-index:'+(++above);
 const s=dress(text,tall,false);const at=s.lastIndexOf('</body>');f.srcdoc=s.slice(0,at)+'<script>'+looks+'<\/script><script>'+probe+'<\/script>'+s.slice(at);
 let height=tall,done=false;const finish=()=>{if(done||frame!==f)return;done=true;f.contentWindow.postMessage({bruh:1,all:1},'*')};
 addEventListener('message',function hear(m){if(frame!==f)return removeEventListener('message',hear);const d=m.data;if(!d||d.bruh!==1||m.source!==f.contentWindow)return;
  if(d.size>0){height=d.size}else if(d.found){removeEventListener('message',hear);say({k:'measured',job:id,h:height,found:d.found,review:d.review})}});
 f.onload=()=>setTimeout(finish,520);setTimeout(finish,2500);document.body.append(f)}
function fit(h){if(frame){frame.style.height=h+'px';setTimeout(()=>say({k:'fitted',job}),260)}}
"#;

fn page() -> String {
    let head = "<!doctype html><html><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval'; style-src 'unsafe-inline'; img-src bruh-canvas: http://bruh-canvas.localhost data: blob:; media-src data: blob:; font-src data:; frame-src about: data:\"><style>html,body{margin:0;overflow:hidden}</style></head><body><script>";
    [head, include_str!("../../assets/canvas/frame.js"), include_str!("../../assets/canvas/tools.js"), include_str!("../../assets/canvas/project.js"), "const looks=", &json!(include_str!("../../assets/canvas/look.js")).to_string(), ";", GLUE, super::live::GLUE, "say({k:'ready'})</script></body></html>"].concat()
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, PartialEq)]
pub struct Element { pub n: usize, pub tag: String, pub name: String, pub x: f64, pub y: f64, pub w: f64, pub h: f64,
    /// How many elements it is inside of.
    #[serde(default)]
    pub d: usize,
    /// How it looks, in the order of `LOOKS`. Empty while it is being drawn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub s: Vec<String> }
/// What is known of the look of an element, in the order `look.js` tells it.
const LOOKS: [&str; 30] = ["color", "background-color", "font-family", "font-size", "font-weight", "line-height", "letter-spacing", "text-align", "padding-top", "padding-right", "padding-bottom", "padding-left", "margin-top", "margin-right", "margin-bottom", "margin-left", "row-gap", "border-top-left-radius", "opacity", "display",
    "border-top-width", "border-top-style", "width", "height", "flex-direction", "justify-content", "align-items", "border-top-color", "background-image", "box-shadow"];
/// Something in a design that would keep somebody from using it (`review` in `look.js`).
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize, PartialEq)]
#[serde(default)]
pub struct Issue { pub n: Option<usize>, pub kind: String, pub is: f64, pub need: f64, /// A colour that would solve it.
    pub fix: String }
impl Element {
    pub fn look(&self, what: &str) -> &str { LOOKS.iter().position(|l| *l == what).and_then(|i| self.s.get(i)).map_or("", String::as_str) }
    pub fn label(&self) -> String { if self.name.is_empty() { format!("<{}>", self.tag) } else { self.name.clone() } }
}

struct Thumb { key: u64, path: Option<PathBuf>, elements: Vec<Element>, review: Vec<Issue>, /// As it was drawn, while the turn goes on and until the careful one is on screen.
    quick: Option<Arc<RenderImage>>, careful: bool, at: Instant }
impl Thumb { fn new(key: u64, path: Option<PathBuf>, (elements, review): (Vec<Element>, Vec<Issue>)) -> Thumb { Thumb { key, path, elements, review, quick: None, careful: true, at: Instant::now() } } }
#[derive(serde::Deserialize, serde::Serialize)]
struct Kept { h: f64, elements: Vec<Element>, #[serde(default)] review: Vec<Issue> }
/// What is wanted of a design laid out apart: a picture for a model, one to keep, or its page as a document.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Take { Look, Png, Pdf }
struct Job { number: u64, piece: String, key: u64, html: String, width: f64, low: f64, height: f64, elements: Vec<Element>, review: Vec<Issue>, started: Instant, /// A look asked by a model: the picture goes there and nothing is kept.
    tell: Option<(Take, Seen)>, /// Drawn as it is written.
    quick: bool, /// Only this part of it, for who sees it from near.
    part: Option<sharp::Part> }
type Seen = oneshot::Sender<Option<Vec<u8>>>;
enum Msg { Said(Value), Quick(u64, Option<Arc<RenderImage>>), Part(u64, Option<Arc<RenderImage>>), Picture(u64, Option<Vec<u8>>), Answer(u64, String) }
type Then = Box<dyn FnOnce(&mut Room, String, &mut Context<Room>)>;
struct Bench { view: WebView, tell: mpsc::UnboundedSender<Msg>, _reader: Task<()>, ready: bool, room: (f64, f64), /// The design that is laid out in it, whole and at its height.
    laid: Option<(String, u64)> }

pub struct Shots {
    bench: Option<Bench>,
    thumbs: HashMap<String, Thumb>,
    job: Option<Job>,
    looking: bool,
    /// The design being written, seen before it is finished.
    pub drafts: HashMap<String, String>,
    /// The ones that came whole and are shown growing.
    pub playing: HashMap<String, Task<()>>,
    looks: VecDeque<(String, f64, Take, Seen)>,
    /// What the review said of the last one that was looked at apart.
    pub reviewed: Option<Vec<Issue>>,
    calls: VecDeque<(String, Then)>,
    waiting: HashMap<u64, Then>,
    next: u64,
    /// The elements of the last one drawn that were not there before.
    fresh: Option<(String, Vec<usize>, Vec<usize>)>,
    /// What is on the screen of each design, taken as near as it is seen; and one that waits for the whole of it.
    patches: HashMap<String, Patch>, held: Option<Patch>,
    pub rest: sharp::Rest,
    /// The dots of the screen for each of its points.
    scale: f32,
    /// Why there are no pictures, once.
    broken: bool,
}
impl Default for Shots { fn default() -> Shots { Shots { bench: None, thumbs: HashMap::new(), job: None, looking: false, reviewed: None, drafts: HashMap::new(), playing: HashMap::new(), looks: VecDeque::new(), calls: VecDeque::new(), waiting: HashMap::new(), next: 0, fresh: None, patches: HashMap::new(), held: None, rest: Default::default(), scale: 2.0, broken: false } } }
impl Shots {
    pub fn picture(&self, piece: &str) -> Option<&Path> { self.thumbs.get(piece).and_then(|t| t.path.as_deref()) }
    /// As it was drawn a moment ago.
    pub fn quick(&self, piece: &str) -> Option<Arc<RenderImage>> { self.thumbs.get(piece)?.quick.clone() }
    /// The part in sight, as near as it is seen.
    pub fn patch(&self, piece: &str) -> Option<(sharp::Part, Arc<RenderImage>)> {
        let p = self.patches.get(piece).filter(|p| self.thumbs.get(piece).is_some_and(|t| t.key == p.key))?;
        Some((p.part, p.image.clone()?))
    }
    fn lay(&mut self, piece: String, patch: Option<Patch>, cx: &mut Context<Room>) {
        let old = match patch { Some(new) => self.patches.insert(piece, new), None => self.patches.remove(&piece) };
        if let Some(old) = old.and_then(|p| p.image) { cx.defer(move |cx| cx.drop_image(old, None)); }
    }
    pub fn elements(&self, piece: &str) -> &[Element] { self.thumbs.get(piece).map_or(&[], |t| t.elements.as_slice()) }
    pub fn element(&self, piece: &str, n: usize) -> Option<&Element> { self.thumbs.get(piece)?.elements.iter().find(|e| e.n == n) }
    /// What would keep somebody from using it. Nothing is known while it is being drawn.
    pub fn review(&self, piece: &str) -> Option<&[Issue]> { self.thumbs.get(piece).filter(|t| t.careful).map(|t| t.review.as_slice()) }
    /// The lowest thing there is in it so far.
    pub fn last(&self, piece: &str) -> Option<&Element> { self.thumbs.get(piece)?.elements.iter().max_by(|a, b| (a.y + a.h).total_cmp(&(b.y + b.h)).then(b.h.total_cmp(&a.h))) }
    /// The smallest element that covers the point, which is the one on top of it.
    pub fn at(&self, piece: &str, x: f64, y: f64) -> Option<usize> { smallest(&self.thumbs.get(piece)?.elements, x, y) }
    /// Puts the last look of a piece. What was drawn stays under the careful one until that is read from the disk.
    fn seen(&mut self, piece: String, mut new: Thumb, cx: &mut Context<Room>) {
        let old = self.thumbs.remove(&piece).and_then(|t| t.quick);
        if new.quick.is_some() { if let Some(old) = old { cx.defer(move |cx| cx.drop_image(old, None)); } }
        else if let Some(old) = old {
            new.quick = Some(old.clone());
            let id = piece.clone();
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(1200)).await;
                let _ = this.update(cx, |room, cx| {
                    let held = &mut room.parts.canvas.ui.shots.thumbs;
                    if let Some(t) = held.get_mut(&id).filter(|t| t.careful && t.quick.as_ref().is_some_and(|q| Arc::ptr_eq(q, &old))) { t.quick = None; cx.drop_image(old, None); cx.notify(); }
                });
            }).detach();
        }
        self.thumbs.insert(piece, new);
    }
    #[cfg(feature = "puppet")]
    pub fn busy(&self) -> bool { self.job.is_some() || self.looking }
}
pub fn smallest(all: &[Element], x: f64, y: f64) -> Option<usize> {
    all.iter().filter(|e| x >= e.x && y >= e.y && x <= e.x + e.w && y <= e.y + e.h).min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)).then(b.n.cmp(&a.n))).map(|e| e.n)
}
fn sized(s: Option<&super::Studio>, piece: &str) -> bool { s.and_then(|s| s.board.piece(piece)).is_some_and(|p| p.sized) }
fn key(html: &str, width: f64, set: Option<f64>) -> u64 {
    let mut h = DefaultHasher::new();
    // The fifth way of taking them: some of the first had a design half written over them, the second did not say how each element looks
    // the third said nothing of its border, its shadow or what it is filled with and the fourth of what is inside of what.
    5u8.hash(&mut h);
    html.hash(&mut h);
    (width as u64).hash(&mut h);
    // Without a height of its own, it does not count.
    if let Some(set) = set { (set as u64).hash(&mut h); }
    h.finish()
}
/// The height a design starts with, for what it asks of its window (`tallOf`).
fn tall(width: f64) -> f64 { if design::Format::of(width) == design::Format::Component { 844.0 } else { design::fold(width) } }
/// The pictures of the canvas, in the address each system gives its own schemes.
fn local(html: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(windows) { html.replace("bruh-canvas://", "http://bruh-canvas.localhost/").into() } else { html.into() }
}

/// What the design needs, if anything, and what is waiting to be done in the page.
pub fn work(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let state = &mut room.parts.canvas;
    let shots = &mut state.ui.shots;
    if shots.broken { return; }
    if shots.job.as_ref().is_some_and(|j| j.started.elapsed() > Duration::from_secs(12)) { shots.job = None; shots.bench = None; }
    // A look goes before the pictures of the canvas: someone is waiting for it.
    if shots.job.is_none() && !shots.looking && let Some((html, width, take, tell)) = shots.looks.pop_front() {
        let low = design::fold(width);
        shots.next += 1;
        shots.job = Some(Job { number: shots.next, piece: String::new(), key: 0, html, width, low, height: low, elements: vec![], review: vec![], started: Instant::now(), tell: Some((take, tell)), quick: false, part: None });
    }
    // The canvas in front, if there is one: a look may be asked of one that waits aside.
    let front = state.studio.as_deref().filter(|s| s.ready);
    // While the turn goes on they are drawn as they are written, the one that has waited longest first.
    if shots.job.is_none() && !shots.looking && let Some(s) = front.filter(|s| s.drawing) {
        let next = s.board.pieces.iter().filter(|p| p.kind == Kind::Page && !p.hidden).filter_map(|p| {
            let html = shots.drafts.get(&p.id).unwrap_or(&p.html);
            let k = key(html, p.w, p.sized.then_some(p.h));
            let was = shots.thumbs.get(&p.id);
            (!html.is_empty() && was.is_none_or(|t| t.key != k)).then(|| (was.map(|t| t.at), p, k, html))
        }).min_by_key(|x| x.0);
        if let Some((_, p, key, html)) = next {
            shots.next += 1;
            let low = if p.sized { p.h } else { design::fold(p.w) };
            shots.job = Some(Job { number: shots.next, piece: p.id.clone(), key, html: html.clone(), width: p.w, low, height: low, elements: vec![], review: vec![], started: Instant::now(), tell: None, quick: true, part: None });
        }
    }
    if shots.job.is_none() && !shots.looking && let Some(s) = front.filter(|s| !s.drawing) {
        let next = s.board.pieces.iter().filter(|p| p.kind == Kind::Page).find_map(|p| {
            let html = shots.drafts.get(&p.id).unwrap_or(&p.html);
            if html.is_empty() { return None; }
            let set = p.sized.then_some(p.h);
            let k = key(html, p.w, set);
            (shots.thumbs.get(&p.id).is_none_or(|t| t.key != k || !t.careful)).then(|| (p.id.clone(), k, html.clone(), p.w, set))
        });
        if let Some((piece, k, html, width, set)) = next {
            // A height set by hand is the height it is looked at with.
            let low = set.unwrap_or_else(|| design::fold(width));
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
                            shots.seen(piece.clone(), Thumb::new(k, Some(image), (kept.elements, kept.review)), cx);
                            if let Some(s) = &mut room.parts.canvas.studio { let h = kept.h; s.adjust(|b| if let Some(p) = b.piece_mut(&piece).filter(|p| !p.sized) { p.h = h }); }
                        }
                        None => shots.job = Some(Job { number, piece, key: k, html, width, low, height: low, elements: vec![], review: vec![], started: Instant::now(), tell: None, quick: false, part: None }),
                    }
                    cx.notify();
                });
            }).detach();
        }
    }
    shots.scale = window.scale_factor();
    near(room, cx);
    let state = &mut room.parts.canvas;
    let (front, shots) = (state.studio.as_deref().filter(|s| s.ready), &mut state.ui.shots);
    let wanted = (front.is_some_and(|s| s.drawing) || shots.rest.stays()) && shots.bench.is_some() || shots.job.is_some() || !shots.calls.is_empty();
    if wanted && shots.bench.is_none() { open(room, window, cx); }
    let shots = &mut room.parts.canvas.ui.shots;
    // Nothing left to do: the page goes away.
    if !wanted && shots.waiting.is_empty() && !shots.looking { shots.bench = None; return; }
    pump(room);
}

/// The dots each point of a design has in its picture.
fn dots(quick: bool, width: f64, height: f64) -> f64 { (if quick { across(width, height) } else { width.min(720.0) }) * 2.0 / width }
/// How wide the picture of one being written is, in points of two dots.
fn across(width: f64, height: f64) -> f64 { width.min(if height > 3000.0 { 480.0 } else { 640.0 }) }
/// Whoever looks at a design from near sees it as sharp as from afar: what is in sight is taken again when the view rests.
fn near(room: &mut Room, cx: &mut Context<Room>) {
    if !cfg!(target_os = "macos") { return; }
    let state = &mut room.parts.canvas;
    let (ui, Some(s)) = (&mut state.ui, state.studio.as_deref().filter(|s| s.ready && s.open.is_none())) else { return };
    let (view, size) = (ui.camera.view(), (f32::from(ui.bounds.size.width), f32::from(ui.bounds.size.height)));
    let (shots, moving) = (&mut ui.shots, ui.camera.moving() || ui.drag.is_some());
    let still = shots.rest.still(view, moving, cx);
    // Seen from afar again, what was taken from near goes.
    let gone: Vec<String> = shots.patches.keys().filter(|id| s.board.piece(id).is_none_or(|p| (view.z * shots.scale) as f64 <= dots(false, p.w, p.h) * 0.8)).cloned().collect();
    if still { for id in gone { shots.lay(id, None, cx); } }
    if !still || shots.job.is_some() || shots.looking || !shots.looks.is_empty() { return; }
    // What is on top is what is looked at.
    let next = s.board.pieces.iter().rev().filter(|p| p.kind == Kind::Page && !p.hidden).find_map(|p| {
        let t = shots.thumbs.get(&p.id)?;
        let html = shots.drafts.get(&p.id).unwrap_or(&p.html);
        // Only of what is already seen as it is now.
        if html.is_empty() || t.key != key(html, p.w, p.sized.then_some(p.h)) || (!t.careful && !s.drawing) { return None; }
        let part = sharp::next(view, size, (p.x, p.y, p.w, p.h), shots.scale, dots(!t.careful, p.w, p.h), t.key, shots.patches.get(&p.id))?;
        Some((p, t.key, html.clone(), !t.careful, part))
    });
    let Some((p, key, html, quick, part)) = next else { return };
    shots.next += 1;
    shots.job = Some(Job { number: shots.next, piece: p.id.clone(), key, html, width: p.w, low: p.h, height: p.h, elements: vec![], review: vec![], started: Instant::now(), tell: None, quick, part: Some(part) });
}

/// A picture of a design laid out at that width, as PNG. It never comes when this computer cannot take them.
pub fn look(room: &mut Room, html: String, width: f64, take: Take) -> oneshot::Receiver<Option<Vec<u8>>> {
    let (tell, told) = oneshot::channel();
    let shots = &mut room.parts.canvas.ui.shots;
    if !shots.broken { shots.looks.push_back((html, width, take, tell)); }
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
    let Some(bench) = &mut shots.bench else { return };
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
            // It is there already, laid out: only the picture is missing.
            if let Some(part) = job.part.filter(|_| job.quick || bench.laid.as_ref() == Some(&(job.piece.clone(), job.key))) {
                if job.quick { let _ = bench.view.evaluate_script(&format!("raise({})", json!(job.piece))); }
                return take(bench, job.number, part);
            }
            bench.laid = None;
            let high = if sized(state.studio.as_deref(), &job.piece) { job.low } else { tall(job.width) };
            if job.quick {
                let _ = bench.view.evaluate_script(&format!("live({},{},{},{},{})", job.number, json!(job.piece), json!(local(&html)), job.width, high));
                return;
            }
            bench.room = (job.width, high);
            let _ = bench.view.set_bounds(bounds(job.width, high));
            let _ = bench.view.evaluate_script(&format!("load({},{},{},{})", job.number, json!(local(&html)), job.width, high));
        }
    }
}
fn take(bench: &Bench, number: u64, part: sharp::Part) {
    let tell = bench.tell.clone();
    super::live::part(&bench.view, part.at, part.at.2 * part.dots, move |image| { let _ = tell.unbounded_send(Msg::Part(number, image)); });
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
    room.parts.canvas.ui.shots.bench = Some(Bench { view, tell, _reader: reader, ready: false, room: (1280.0, 800.0), laid: None });
}
/// A picture of the canvas, asked by a design.
pub fn serve(home: &Path, url: String) -> wry::http::Response<std::borrow::Cow<'static, [u8]>> {
    let url = url.replace("http://bruh-canvas.localhost/", "bruh-canvas://");
    let file = boards::find(home, &url);
    // What is still being made has a quiet ground in its place.
    if boards::awaited(home, &url) {
        const WAIT: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="800" preserveAspectRatio="none"><defs><linearGradient id="a" x2="1" y2="1"><stop stop-color="#d9d6d0"/><stop offset="1" stop-color="#bdb8b0"/></linearGradient></defs><rect width="1200" height="800" fill="url(#a)"/></svg>"##;
        return wry::http::Response::builder().header("Content-Type", "image/svg+xml").header("Cache-Control", "no-store").header("Access-Control-Allow-Origin", "*").body(WAIT.into()).unwrap_or_default();
    }
    let kind = match file.as_ref().and_then(|f| f.extension()).and_then(|e| e.to_str()) { Some("png") => "image/png", Some("jpg" | "jpeg") => "image/jpeg", Some("gif") => "image/gif", Some("webp") => "image/webp", Some("svg") => "image/svg+xml", Some("mp4") => "video/mp4", Some("mov") => "video/quicktime", _ => "application/octet-stream" };
    let bytes = file.and_then(|f| std::fs::read(f).ok());
    let status = if bytes.is_some() { 200 } else { 404 };
    wry::http::Response::builder().status(status).header("Content-Type", kind).header("Access-Control-Allow-Origin", "*").body(bytes.unwrap_or_default().into()).unwrap_or_default()
}

fn elements(found: &Value) -> Vec<Element> {
    let mut all = serde_json::from_value::<Vec<Element>>(found.clone()).unwrap_or_default();
    for e in &mut all { e.name = e.name.chars().take(60).collect(); e.tag = e.tag.chars().filter(char::is_ascii_alphanumeric).take(20).collect(); }
    all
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
            job.elements = elements(&v["found"]);
            job.review = serde_json::from_value(v["review"].clone()).unwrap_or_default();
            let (piece, height, width) = (job.piece.clone(), job.height, job.width);
            if let Some(bench) = &mut shots.bench {
                bench.room = (width, height);
                let _ = bench.view.set_bounds(bounds(width, height));
                let _ = bench.view.evaluate_script(&format!("fit({height})"));
            }
            if let Some(s) = &mut room.parts.canvas.studio { s.adjust(|b| if let Some(p) = b.piece_mut(&piece).filter(|p| !p.sized) { if (p.h - height).abs() > 1.0 { p.h = height } }); }
        }
        Msg::Said(v) if v["k"] == "fitted" => {
            let shots = &mut room.parts.canvas.ui.shots;
            let Some((job, bench)) = shots.job.as_ref().filter(|j| v["job"] == j.number).zip(shots.bench.as_mut()) else { return };
            if !job.piece.is_empty() { bench.laid = Some((job.piece.clone(), job.key)); }
            if let Some(part) = job.part { return take(bench, job.number, part); }
            // No bigger than it is ever seen, unless it is to be kept.
            let take = job.tell.as_ref().map(|t| t.0);
            let most = match take { None => 720.0, Some(Take::Look) => 1280.0, Some(_) => f64::MAX };
            let (number, tell) = (job.number, bench.tell.clone());
            if take == Some(Take::Pdf) { pdf(&bench.view, (job.width, job.height), move |file| { let _ = tell.unbounded_send(Msg::Picture(number, file)); }); return; }
            picture(&bench.view, job.width.min(most), move |png| { let _ = tell.unbounded_send(Msg::Picture(number, png)); });
        }
        Msg::Said(v) if v["k"] == "grown" => {
            let sized = |s: &Option<Box<super::Studio>>, id: &str| sized(s.as_deref(), id);
            let state = &mut room.parts.canvas;
            let shots = &mut state.ui.shots;
            let Some((job, bench)) = shots.job.as_mut().filter(|j| v["job"] == j.number).zip(shots.bench.as_mut()) else { return };
            job.height = if sized(&state.studio, &job.piece) { job.low.max(40.0) } else { v["h"].as_f64().unwrap_or(job.low).clamp(job.low.max(40.0), 6400.0).ceil() };
            job.elements = elements(&v["found"]);
            // Room to spare under it, so that growing does not lay the page out each time.
            if bench.room.0 != job.width || bench.room.1 < job.height {
                bench.room = (job.width, (job.height / 1200.0).ceil() * 1200.0);
                let _ = bench.view.set_bounds(bounds(bench.room.0, bench.room.1));
            }
            let (number, tell) = (job.number, bench.tell.clone());
            // Whoever follows it from near sees that part sharp from the first moment: it goes before, and is shown with the whole.
            let (view, size) = (state.ui.camera.view(), (f32::from(state.ui.bounds.size.width), f32::from(state.ui.bounds.size.height)));
            if let Some(p) = state.studio.as_deref().and_then(|s| s.board.piece(&job.piece)).filter(|_| cfg!(target_os = "macos")) {
                if let Some(part) = sharp::wanted(view, size, (p.x, p.y, job.width, job.height), shots.scale, dots(true, job.width, job.height)) { job.part = Some(part); take(bench, job.number, part); }
            }
            super::live::snap(&bench.view, (job.width, job.height), across(job.width, job.height), move |image| { let _ = tell.unbounded_send(Msg::Quick(number, image)); });
            // A design that was already there is not drawn again from nothing.
            let known = v["born"] == true && shots.thumbs.contains_key(&job.piece);
            let of = |k: &str| if known { vec![] } else { serde_json::from_value::<Vec<usize>>(v[k].clone()).unwrap_or_default() };
            shots.fresh = Some((job.piece.clone(), of("fresh"), of("added")));
        }
        // A picture of the design arrived: it is seen again.
        Msg::Said(v) if v["k"] == "again" => if let Some(t) = v["piece"].as_str().and_then(|id| room.parts.canvas.ui.shots.thumbs.get_mut(id)).filter(|t| !t.careful) { t.key = 0; },
        Msg::Said(_) => {}
        Msg::Part(number, image) => {
            let shots = &mut room.parts.canvas.ui.shots;
            let Some(job) = shots.job.as_ref().filter(|j| j.number == number) else { return };
            let Some(part) = job.part else { return };
            let patch = Patch { key: job.key, part, image };
            // One of a design that has just grown waits for the whole of it, so that both are seen at once.
            if job.quick && shots.thumbs.get(&job.piece).is_none_or(|t| t.key != job.key) { shots.held = Some(patch); return; }
            let piece = job.piece.clone();
            shots.job = None;
            shots.rest.took(cx);
            shots.lay(piece, Some(patch), cx);
        }
        Msg::Quick(number, image) => {
            let state = &mut room.parts.canvas;
            let shots = &mut state.ui.shots;
            let Some(job) = shots.job.take_if(|j| j.number == number) else { return };
            let (piece, height) = (job.piece, job.height);
            let path = shots.thumbs.get(&piece).and_then(|t| t.path.clone()).filter(|_| image.is_none());
            let held = shots.held.take().filter(|p| p.key == job.key);
            shots.lay(piece.clone(), held, cx);
            shots.seen(piece.clone(), Thumb { key: job.key, path, elements: job.elements, review: vec![], quick: image, careful: false, at: Instant::now() }, cx);
            let (fresh, added) = shots.fresh.take().filter(|f| f.0 == piece).map(|f| (f.1, f.2)).unwrap_or_default();
            #[cfg(feature = "puppet")]
            eprintln!("canvas: drawn in {} ms, {} new", job.started.elapsed().as_millis(), added.len());
            let ground = |e: &Element| shots.quick(&piece).and_then(|i| super::glow::ground(&i, e, job.width));
            let births: Vec<_> = added.iter().filter_map(|n| shots.element(&piece, *n)).map(|e| (e.clone(), ground(e))).collect();
            if let Some(s) = &mut state.studio {
                if s.board.piece(&piece).is_some_and(|p| !p.sized && (p.h - height).abs() > 1.0) {
                    s.adjust(|b| if let Some(p) = b.piece_mut(&piece) { p.h = height });
                    // Seen whole, it goes on being seen whole as it grows, unless the user moved the view.
                    if s.aim.is_none() && state.ui.framed.is_some_and(|f| f.0 == state.ui.camera.goal()) { s.aim = Some(super::studio::Aim::Fit(false)); }
                }
                s.drew(&piece, &fresh);
                if s.drawing { s.born(&piece, births); }
            }
        }
        Msg::Picture(number, bytes) => {
            let shots = &mut room.parts.canvas.ui.shots;
            let Some(job) = shots.job.take_if(|j| j.number == number) else { return };
            if let Some((_, tell)) = job.tell { shots.reviewed = Some(job.review); let _ = tell.send(bytes); return cx.notify(); }
            let Some(bytes) = bytes else {
                shots.seen(job.piece, Thumb::new(job.key, None, (job.elements, job.review)), cx);
                return cx.notify();
            };
            let Some(s) = &room.parts.canvas.studio else { return };
            let folder = boards::folder(&s.home, &s.board.id).join(".vistas");
            let (piece, k, elements, review, height) = (job.piece, job.key, job.elements, job.review, job.height);
            cx.spawn(async move |this, cx| {
                let done = cx.background_executor().spawn({ let (piece, elements, review) = (piece.clone(), elements.clone(), review.clone()); async move {
                    std::fs::create_dir_all(&folder).ok()?;
                    // The ones of before go.
                    for old in std::fs::read_dir(&folder).ok()?.flatten() { if old.file_name().to_string_lossy().starts_with(&piece) { let _ = std::fs::remove_file(old.path()); } }
                    let image = folder.join(format!("{piece}-{k:016x}.png"));
                    std::fs::write(&image, bytes).ok()?;
                    std::fs::write(folder.join(format!("{piece}-{k:016x}.json")), serde_json::to_vec(&Kept { h: height, elements, review }).ok()?).ok()?;
                    Some(image)
                } }).await;
                let _ = this.update(cx, |room, cx| {
                    room.parts.canvas.ui.shots.seen(piece, Thumb::new(k, done, (elements, review)), cx);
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

/// The design as a document of one page, with its words still words.
#[cfg(target_os = "macos")]
fn pdf(view: &WebView, (w, h): (f64, f64), done: impl Fn(Option<Vec<u8>>) + 'static) {
    use block2::RcBlock;
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    use objc2_foundation::{NSData, NSPoint, NSRect, NSSize};
    use wry::WebViewExtMacOS;
    let web = view.webview();
    let block = RcBlock::new(move |data: *mut NSData, _: *mut AnyObject| {
        // SAFETY: WebKit hands over the data while this runs, or nothing.
        done(unsafe { data.as_ref() }.map(|d| d.to_vec()));
    });
    // SAFETY: a configuration made here, and the selectors of WKPDFConfiguration and WKWebView with their own types.
    unsafe {
        let config: Retained<AnyObject> = msg_send![class!(WKPDFConfiguration), new];
        let _: () = msg_send![&*config, setRect: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(w, h))];
        let _: () = msg_send![&*web, createPDFWithConfiguration: &*config, completionHandler: &*block];
    }
}
#[cfg(not(target_os = "macos"))]
fn pdf(_: &WebView, _: (f64, f64), done: impl Fn(Option<Vec<u8>>) + 'static) { done(None); }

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
        let name = super::parts::fresh(&s.board, &name);
        part.part = Some(bruh_core::board::Part { name: name.clone(), variant: t!("Base").into() });
        // Where it came from, and what beside it is the same, are its first uses.
        let marks = serde_json::Map::from_iter([(layers::COMPONENT.to_owned(), json!(name)), (layers::VARIANT.to_owned(), json!(t!("Base")))]);
        let ops: Vec<layers::Op> = layers::alike(&piece.html, n).into_iter().map(|layer| layers::Op::SetAttributes { layer, attributes: marks.clone() }).collect();
        let marked = (!piece.locked && !s.busy(&piece.id)).then(|| layers::edit(&piece.html, &ops).ok()).flatten();
        s.edit(t!("Crear componente"), |b| {
            if let (Some(html), Some(p)) = (marked, b.piece_mut(&piece.id).filter(|p| p.html == piece.html)) { p.html = html; }
            b.pieces.push(part)
        });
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
    fn the_page_that_looks_is_one_script() {
        // What closes a script inside a text closes it for real, and nothing after it runs.
        assert_eq!(super::page().matches("</script").count(), 1);
    }
    #[test]
    fn the_point_picks_what_is_on_top() {
        let e = |n, x, w: f64| Element { n, tag: "div".into(), name: String::new(), x, y: 0.0, w, h: 100.0, d: 0, s: vec![] };
        let all = [e(0, 0.0, 500.0), e(1, 10.0, 100.0), e(2, 10.0, 100.0)];
        assert_eq!((smallest(&all, 20.0, 5.0), smallest(&all, 300.0, 5.0), smallest(&all, 900.0, 5.0)), (Some(2), Some(0), None));
    }
}
