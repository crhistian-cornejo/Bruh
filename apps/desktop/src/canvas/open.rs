//! A piece at its real size (`CanvasOpen.swift`): a design to use it, read its code and take it away; a picture, a video or a
//! film to see it. The design that is being tried, here or in its place on the canvas, is a real page over the window.
use crate::room::BackIn as _;
use super::{studio::Aim, surface, view::{hover, paint}, *};
use crate::{look::{Look, glyph}, room::{Room, Side}, speech::Edge};
use bruh_core::board::{Kind, Piece, design, store as boards};
use futures::{StreamExt, channel::mpsc};
use serde_json::{Value, json};
use std::{hash::{DefaultHasher, Hash, Hasher}, path::{Path, PathBuf}, time::{Duration, Instant}};
use wry::{Rect, WebView, WebViewBuilder, dpi::{LogicalPosition, LogicalSize}};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Code { #[default] Html, Tsx, Swift }
impl Code {
    const ALL: [Code; 3] = [Code::Html, Code::Tsx, Code::Swift];
    pub fn title(self) -> &'static str { match self { Code::Html => "HTML", Code::Tsx => "TypeScript", Code::Swift => "Swift" } }
    fn ink(self) -> &'static str { match self { Code::Html => "html", Code::Tsx => "tsx", Code::Swift => "swift" } }
}

/// The code on screen, coloured once.
struct Shown { of: (String, Code, u64), text: SharedString,
    /// Made when it is first drawn, and again when the look changes.
    reader: Option<(bool, Entity<gpui_component::input::EditorState>)> }
struct Stage { view: WebView, _reader: Task<()>, ready: bool, sent: u64, placed: Option<((i32, i32, i32, i32), f32)>, shown: bool, inner: Option<[f64; 5]>, mood: String, /// The machines it is being seen in.
    seen: String,
    /// The screen it is showing, which its own buttons change.
    at: String }

/// The web views are not in the pictures of the window: each one gives its own.
#[cfg(feature = "puppet")]
pub fn snap(room: &Room, to: std::path::PathBuf) {
    let ui = &room.parts.canvas.ui.open;
    let view = ui.stage.as_ref().map(|s| &s.view).or(ui.clip.as_ref().map(|c| &c.1));
    let Some(view) = view else { return eprintln!("canvas: nada abierto") };
    let ready = ui.stage.as_ref().map(|s| (s.ready, s.shown, s.placed));
    eprintln!("canvas: stage {ready:?}");
    super::shot::picture(view, 900.0, move |png| { if let Some(png) = png { let _ = std::fs::write(&to, png); eprintln!("foto {}", to.display()); } });
}

/// As a click on the player does: the system gives it the keyboard.
#[cfg(feature = "puppet")]
pub fn touch(room: &Room) {
    let ui = &room.parts.canvas.ui.open;
    if let Some(view) = ui.clip.as_ref().map(|c| &c.1).or(ui.stage.as_ref().map(|s| &s.view)) { let _ = view.focus(); }
}

#[derive(Default)]
pub struct State {
    pub lang: Code,
    shown: Option<Shown>,
    /// Being asked for, so it is asked once.
    asking: Option<(String, Code, u64)>,
    stage: Option<Stage>,
    /// Where the page goes, as the window last drew it.
    content: Bounds<Pixels>,
    deep: bool,
    copied: Option<Instant>,
    /// What plays a video.
    clip: Option<(String, WebView)>,
}
impl State {
    fn stop(&mut self) { if let Some((_, view)) = self.clip.take() { crate::web::let_go(&view); } }
    fn unstage(&mut self) { if let Some(stage) = self.stage.take() { crate::web::let_go(&stage.view); } }
    /// Everything that is a page goes.
    pub fn close(&mut self) { self.stop(); self.unstage(); (self.shown, self.asking, self.deep) = (None, None, false); }
}

fn hashed(value: &impl Hash) -> u64 { let mut h = DefaultHasher::new(); value.hash(&mut h); h.finish() }
/// The pictures of the canvas, in the address each system gives its own schemes.
fn local(text: &str) -> String { if cfg!(windows) { text.replace("bruh-canvas://", "http://bruh-canvas.localhost/") } else { text.into() } }

pub fn try_here(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    if s.board.piece(id).is_none_or(|p| p.kind != Kind::Page || p.html.is_empty()) { return; }
    // Asked again while it is being tried, it starts over.
    if s.live.as_deref() == Some(id) {
        if let Some(stage) = &mut room.parts.canvas.ui.open.stage { let _ = stage.view.evaluate_script("again()"); stage.mood.clear(); }
        s.mood.clear();
    } else {
        s.select(Some(super::studio::Pick::of(id)));
        s.open = None;
        s.set_live(Some(id.into()));
        s.aim = Some(Aim::Piece(id.into()));
    }
    cx.notify();
}
pub fn mood(room: &mut Room, id: &str, key: &str, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    if s.open.is_none() && s.live.as_deref() != Some(id) { try_here(room, id, cx); }
    if let Some(s) = &mut room.parts.canvas.studio { s.mood = key.into(); }
    cx.notify();
}

/// Keeps the pages that are over the window as what is on screen asks: made, placed, hidden or gone.
pub fn sync(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let shown = room.side == Some(Side::Canvas) && room.parts.stage.roomy();
    let covered = crate::parts::covered(room, cx);
    let state = &mut room.parts.canvas;
    let Some(s) = &state.studio else { return state.ui.open.close() };
    let open = s.open.as_ref().and_then(|o| s.board.piece(&o.piece).map(|p| (p.clone(), o.code)));
    let live = s.live.as_ref().and_then(|l| s.board.piece(l)).cloned();
    // A video plays in a page of its own.
    let video = open.as_ref().filter(|(p, _)| p.kind == Kind::Video).and_then(|(p, _)| Some((p.clone(), boards::folder(&s.home, &s.board.id).join(p.file.as_ref()?))));
    match video {
        Some((piece, file)) if shown => play(room, &piece, &file, window),
        _ => room.parts.canvas.ui.open.stop(),
    }
    if let Some((id, view)) = &room.parts.canvas.ui.open.clip { let _ = (id, view.set_visible(!covered)); }

    let in_open = matches!(&open, Some((p, _)) if p.kind == Kind::Page);
    if !shown || !(in_open || (open.is_none() && live.is_some())) {
        let ui = &mut room.parts.canvas.ui.open;
        ui.unstage();
        ui.deep = false;
        return;
    }
    if room.parts.canvas.ui.open.stage.is_none() { make(room, window, cx); }
    let machines = super::machines::now(room);
    let state = &mut room.parts.canvas;
    let Some(s) = &state.studio else { return };
    let view = state.ui.camera.view();
    let (area, content, tall) = (state.ui.bounds, state.ui.open.content, state.ui.box_tall);
    let Some(stage) = &mut state.ui.open.stage else { return };
    let code = matches!(&open, Some((_, true)));
    let (rect, inner) = if in_open {
        (content, None)
    } else {
        let piece = live.as_ref().unwrap();
        // Only what of it is inside the surface, clear of the box under it.
        let (x, y, w, h) = surface::rect(view, piece);
        let (left, top) = (x.max(0.0), y.max(0.0));
        let (right, bottom) = ((x + w).min(f32::from(area.size.width)), (y + h).min(f32::from(area.size.height) - tall.max(44.0) - 24.0));
        let rect = Bounds::new(area.origin + point(px(left), px(top)), size(px((right - left).max(0.0)), px((bottom - top).max(0.0))));
        (rect, Some([(x - left) as f64, (y - top) as f64, piece.w, piece.h, view.z as f64]))
    };
    let at = (f32::from(rect.origin.x) as i32, f32::from(rect.origin.y) as i32, f32::from(rect.size.width) as i32, f32::from(rect.size.height) as i32);
    let visible = !covered && !code && at.2 > 8 && at.3 > 8 && state.ui.drag.is_none();
    let here = Some((at, crate::zoom::now()));
    if visible && stage.placed != here {
        crate::zoom::seat(&stage.view, Bounds::new(point(px(at.0 as f32), px(at.1 as f32)), size(px(at.2 as f32), px(at.3 as f32))));
        stage.placed = here;
    }
    if stage.shown != visible { let _ = stage.view.set_visible(visible); stage.shown = visible; }
    if !stage.ready { return; }
    if stage.inner != inner {
        let _ = stage.view.evaluate_script(&match inner { Some(a) => format!("place({},{},{},{},{})", a[0], a[1], a[2], a[3], a[4]), None => "place()".into() });
        stage.inner = inner;
    }
    let first = open.as_ref().map(|(p, _)| p.id.clone()).or_else(|| live.as_ref().map(|p| p.id.clone())).unwrap_or_default();
    let pages: Vec<&Piece> = s.board.pieces.iter().filter(|p| p.kind == Kind::Page && !p.html.is_empty()).collect();
    let key = hashed(&(pages.iter().map(|p| (&p.id, &p.html, p.w as i64, p.h as i64)).collect::<Vec<_>>(), format!("{:?}", s.board.hops)));
    if stage.sent != key || stage.at != first {
        let all: Vec<Value> = pages.iter().map(|p| json!({"id": p.id, "name": p.name, "w": p.w, "h": p.h, "html": local(&p.html),
            "form": match design::Format::of(p.w) { design::Format::Page => "page", design::Format::Tablet => "tablet", design::Format::Phone => "phone", design::Format::Component => "component" }})).collect();
        let ways: Vec<Value> = s.board.hops.iter().map(|h| serde_json::to_value(h).unwrap_or_default()).collect();
        let _ = stage.view.evaluate_script(&format!("load({},{},{})", json!(all), json!(ways), json!(first)));
        (stage.sent, stage.at) = (key, first);
    }
    let seen = open.as_ref().map_or_else(|| "[]".to_owned(), |(p, _)| machines.told(p).to_string());
    if stage.seen != seen { let _ = stage.view.evaluate_script(&format!("show({seen})")); stage.seen = seen; }
    if stage.mood != s.mood { let _ = stage.view.evaluate_script(&format!("mood({},null)", json!(s.mood))); stage.mood = s.mood.clone(); }
}

/// Lets the page in its place be drawn at the size of the canvas, and clipped by it.
const PLACE: &str = "<script>const own=size;let spot=null;size=function(){if(!spot){deck.style.transform='';return own()}const s=deck.style;deck.classList.remove('loose');s.left=spot[0]+'px';s.top=spot[1]+'px';s.width=spot[2]+'px';s.height=spot[3]+'px';s.transformOrigin='0 0';s.transform='scale('+spot[4]+')';s.borderRadius='0';s.transition='none'};function place(x,y,w,h,k){spot=x===undefined?null:[x,y,w,h,k];if(!spot){deck.style.left=deck.style.top=deck.style.transition=''}else deck.style.transform='';size()}addEventListener('resize',()=>size())</script><style>#deck{translate:none}</style>";

fn make(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let (tell, mut told) = mpsc::unbounded::<Value>();
    let home = room.desk.home.clone();
    let head = include_str!("../../assets/canvas/stage_head.html");
    let tail = include_str!("../../assets/canvas/stage_tail.html").replace("</body></html>", "");
    // In its place the deck goes where it is told, not in the middle.
    let page = local(&[head, include_str!("../../assets/canvas/frame.js"), &tail, PLACE, "</body></html>"].concat());
    let view = WebViewBuilder::new().with_html(page).with_incognito(true).with_transparent(true).with_accept_first_mouse(true).with_visible(false)
        .with_bounds(Rect { position: LogicalPosition::new(-30000.0, 0.0).into(), size: LogicalSize::new(800.0, 600.0).into() })
        .with_custom_protocol(boards::SCHEME.into(), move |_, request| super::shot::serve(&home, request.uri().to_string()))
        .with_navigation_handler(|url| url.starts_with("about:") || url.starts_with("data:") || url.starts_with("http://wry.localhost") || url.starts_with("wry:"))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny).with_download_started_handler(|_, _| false)
        .with_ipc_handler(move |m| if let Ok(v) = serde_json::from_str::<Value>(m.body()) { let _ = tell.unbounded_send(v); })
        .build_as_child(window);
    let Ok(view) = view else {
        if let Some(s) = &mut room.parts.canvas.studio { s.notice = t!("No pude abrir el prototipo").into(); s.set_live(None); }
        return;
    };
    let reader = cx.spawn(async move |this, cx| while let Some(v) = told.next().await {
        if this.update(cx, |room, cx| hear(room, v, cx)).is_err() { return; }
    });
    room.parts.canvas.ui.open.stage = Some(Stage { view, _reader: reader, ready: false, sent: 0, placed: None, shown: false, inner: None, mood: String::new(), seen: "[]".into(), at: String::new() });
}
fn hear(room: &mut Room, v: Value, cx: &mut Context<Room>) {
    match v["k"].as_str() {
        Some("ready") => if let Some(stage) = &mut room.parts.canvas.ui.open.stage { stage.ready = true; },
        // Its buttons lead to other screens: what is named is always the one in sight.
        Some("at") => {
            room.parts.canvas.ui.open.deep = v["deep"].as_bool() == Some(true);
            let id = v["id"].as_str().unwrap_or("").to_owned();
            if let Some(stage) = &mut room.parts.canvas.ui.open.stage { stage.mood.clear(); stage.at = id.clone(); }
            if let Some(s) = &mut room.parts.canvas.studio {
                s.mood.clear();
                if s.board.piece(&id).is_none() { return; }
                if let Some(o) = &mut s.open { o.piece = id; }
                // Tried in its place, the canvas goes after it to the screen it leads to.
                else if s.live.as_deref().is_some_and(|l| l != id) {
                    s.select(Some(super::studio::Pick::of(&id)));
                    s.set_live(Some(id.clone()));
                    s.aim = Some(Aim::Piece(id));
                }
            }
        }
        Some("esc") => if let Some(s) = &mut room.parts.canvas.studio { s.leave(); },
        _ => return,
    }
    cx.notify();
}

fn play(room: &mut Room, piece: &Piece, file: &Path, window: &mut Window) {
    let ui = &mut room.parts.canvas.ui.open;
    let content = ui.content;
    let (w, h) = (f32::from(content.size.width) - 48.0, f32::from(content.size.height) - 48.0);
    if w < 40.0 || h < 40.0 { return; }
    let k = (piece.w / piece.h.max(1.0)) as f32;
    let (vw, vh) = if w / h > k { (h * k, h) } else { (w, w / k) };
    let rect = crate::zoom::rect(Bounds::new(content.origin + point(px(24.0 + (w - vw) / 2.0), px(24.0 + (h - vh) / 2.0)), size(px(vw), px(vh))));
    let id = format!("{}/{}", piece.id, piece.file.as_deref().unwrap_or(""));
    if let Some((had, view)) = &ui.clip { if *had == id { let _ = view.set_bounds(rect); return; } }
    let folder = file.parent().map(Path::to_path_buf).unwrap_or_default();
    let name = file.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let board = folder.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let home = room.desk.home.clone();
    let page = local(&format!("<!doctype html><body style=\"margin:0;background:transparent;overflow:hidden\"><video src=\"{}\" controls autoplay playsinline style=\"width:100%;height:100%;border-radius:12px;background:#000\"></video></body>", boards::address(&name, &board)));
    let view = WebViewBuilder::new().with_html(page).with_incognito(true).with_transparent(true).with_autoplay(true).with_focused(false).with_bounds(rect)
        .with_custom_protocol(boards::SCHEME.into(), move |_, request| super::shot::serve(&home, request.uri().to_string()))
        .build_as_child(window);
    ui.clip = view.ok().map(|v| { let _ = v.zoom(crate::zoom::now() as f64); (id, v) });
}

// MARK: Taking it away

fn loose_name(piece: &Piece) -> String { format!("{}.html", design::identifier(&piece.name)) }
/// A copy on the disk for another app to open, then what is done with it.
fn loose(room: &mut Room, id: &str, cx: &mut Context<Room>, then: impl FnOnce(&mut Room, PathBuf, &mut Window, &mut Context<Room>) + 'static, window: &mut Window) {
    let Some(s) = &room.parts.canvas.studio else { return };
    let Some(piece) = s.board.piece(id).cloned() else { return };
    let home = s.home.clone();
    let stored = piece.file.as_ref().map(|f| boards::folder(&home, &s.board.id).join(f));
    cx.spawn_in(window, async move |this, cx| {
        let made = cx.background_executor().spawn(async move {
            if let Some(file) = stored { return Ok(file); }
            let folder = std::env::temp_dir().join("bruh-lienzo");
            let out = folder.join(loose_name(&piece));
            std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&out, boards::whole(&home, &piece.html))).map(|_| out).map_err(|e| e.to_string())
        }).await;
        let _ = this.back_in(cx, |room, window, cx| match made {
            Ok(path) => then(room, path, window, cx),
            Err(why) => { if let Some(s) = &mut room.parts.canvas.studio { s.notice = tf!("No se pudo preparar el archivo: {why}", why = why); } cx.notify(); }
        });
    }).detach();
}
pub fn in_browser(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) {
    loose(room, id, cx, |_, path, _, cx| {
        let address = path.to_string_lossy().replace('\\', "/").replace('%', "%25").replace(' ', "%20").replace('#', "%23").replace('?', "%3F");
        cx.open_url(&format!("file://{}{address}", if address.starts_with('/') { "" } else { "/" }));
    }, window);
}
/// Beside the next message of the chat.
pub fn to_chat(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) {
    loose(room, id, cx, |room, path, _, cx| {
        room.attach(&[path], cx);
        if let Some(s) = &mut room.parts.canvas.studio { s.open = None; }
        cx.notify();
    }, window);
}
pub fn reveal(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let Some(s) = &room.parts.canvas.studio else { return };
    if let Some(file) = s.board.piece(id).and_then(|p| p.file.as_ref()) { cx.reveal_path(&boards::folder(&s.home, &s.board.id).join(file)); }
}
/// Writes it where the user says and shows it there.
fn save_as(room: &mut Room, name: String, text: String, inline: bool, cx: &mut Context<Room>) {
    let home = room.desk.home.clone();
    let start = bruh_core::process::home().join("Downloads");
    let chosen = cx.prompt_for_new_path(&start, Some(&name));
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(path))) = chosen.await else { return };
        let done = cx.background_executor().spawn({ let path = path.clone(); async move {
            let text = if inline { boards::whole(&home, &text) } else { text };
            std::fs::write(path, text).map_err(|e| e.to_string())
        } }).await;
        let _ = this.update(cx, |room, cx| match done {
            Ok(()) => cx.reveal_path(&path),
            Err(why) => { if let Some(s) = &mut room.parts.canvas.studio { s.notice = tf!("No se pudo guardar: {why}", why = why); } cx.notify(); }
        });
    }).detach();
}
pub fn export_html(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let Some(piece) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(id)).cloned() else { return };
    save_as(room, format!("{}.html", piece.name.replace(['/', '\\', ':'], "-")), piece.html, true, cx);
}
/// The components come out of the source in the page that looks at the designs.
fn typescript(room: &mut Room, piece: &Piece, cx: &mut Context<Room>, then: impl FnOnce(&mut Room, String, &mut Context<Room>) + 'static) {
    super::shot::call(room, format!("tsx({},{})", json!(piece.html), json!(piece.name)), cx, then);
}
pub fn export_typescript(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let Some(piece) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(id)).cloned() else { return };
    let name = format!("{}.tsx", design::identifier(&piece.name));
    typescript(room, &piece, cx, move |room, text, cx| {
        if text.is_empty() { if let Some(s) = &mut room.parts.canvas.studio { s.notice = t!("No se pudo crear el código TypeScript").into(); } return cx.notify(); }
        save_as(room, name, text, false, cx);
    });
}
pub fn show_code(room: &mut Room, id: &str, lang: Code, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    s.enter(id);
    if let Some(o) = &mut s.open { o.code = true; }
    room.parts.canvas.ui.open.lang = lang;
    cx.notify();
}

/// The search of the code, as its shortcut opens it.
#[cfg(feature = "puppet")]
pub fn find(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(state) = room.parts.canvas.ui.open.shown.as_ref().and_then(|s| s.reader.as_ref()).map(|r| r.1.clone()) else { return eprintln!("canvas: sin código a la vista") };
    state.update(cx, |s, cx| s.focus(window, cx));
    window.defer(cx, |window, cx| window.dispatch_action(Box::new(gpui_component::input::Search), cx));
}

/// The text of the code tab, asked for once for each source.
fn code(room: &mut Room, piece: &Piece, cx: &mut Context<Room>) {
    let lang = room.parts.canvas.ui.open.lang;
    let of = (piece.id.clone(), lang, hashed(&(&piece.html, &piece.swift)));
    let ui = &mut room.parts.canvas.ui.open;
    if ui.shown.as_ref().is_some_and(|s| s.of == of) || ui.asking.as_ref() == Some(&of) { return; }
    ui.shown = None;
    let ready = |text: String, of: (String, Code, u64)| Shown { text: text.into(), of, reader: None };
    match lang {
        Code::Html => ui.shown = Some(ready(piece.html.clone(), of)),
        Code::Swift => if let Some(swift) = &piece.swift { ui.shown = Some(ready(swift.clone(), of)) },
        Code::Tsx => {
            ui.asking = Some(of.clone());
            typescript(room, piece, cx, move |room, text, cx| {
                let ui = &mut room.parts.canvas.ui.open;
                if ui.asking.as_ref() == Some(&of) { ui.asking = None; ui.shown = Some(ready(if text.is_empty() { t!("// No se pudo crear este código").into() } else { text }, of)); }
                cx.notify();
            });
        }
    }
}

fn tool(id: &'static str, symbol: &'static str, name: &'static str, cx: &App, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    let ink = Look::of(cx).ink;
    hover(id, name, "", Edge::Trailing, cx, move |s| div().size(px(30.0 * s)).flex().items_center().justify_center().child(glyph(symbol, 18.0 * s, ink.opacity(0.82)))).below().click(run).done()
}

fn bar(room: &mut Room, piece: &Piece, code_tab: bool, cx: &mut Context<Room>) -> Div {
    let p = paint(cx);
    let me = cx.entity().downgrade();
    let lang = room.parts.canvas.ui.open.lang;
    let page = piece.kind == Kind::Page;
    let mut row = div().flex().flex_none().items_center().gap(px(8.0)).px(px(14.0)).py(px(8.0));
    if page {
        let tabs = me.clone();
        row = row.child(div().w(px(210.0)).flex_none().child(bruh_ui::components::Tabs::new("open-what", [t!("Vista previa"), t!("Código")], code_tab as usize).on_change(move |&i, _, cx| {
            let _ = tabs.update(cx, |room, cx| { if let Some(o) = room.parts.canvas.studio.as_mut().and_then(|s| s.open.as_mut()) { o.code = i == 1; } cx.notify(); });
        })));
        if code_tab {
            let tabs = me.clone();
            let chosen = Code::ALL.iter().position(|c| *c == lang).unwrap_or(0);
            row = row.child(div().w(px(250.0)).flex_none().child(bruh_ui::components::Tabs::new("open-lang", ["HTML", "TypeScript", "Swift"], chosen).on_change(move |&i, _, cx| {
                let _ = tabs.update(cx, |room, cx| {
                    room.parts.canvas.ui.open.lang = Code::ALL[i];
                    if Code::ALL[i] == Code::Swift {
                        let open = room.parts.canvas.studio.as_ref().and_then(|s| s.open.as_ref().map(|o| o.piece.clone()));
                        if let Some(id) = open { super::making::turn_swift(room, &id, cx); }
                    }
                    cx.notify();
                });
            })));
        }
    }
    if page && !code_tab { row = row.children(super::machines::buttons(room, piece, cx)); }
    row = row.child(div().flex_1());
    if page && !code_tab {
        if room.parts.canvas.ui.open.deep {
            row = row.child(tool("open-previous", "arrow.uturn.backward", t!("Pantalla anterior"), cx, cx.listener(|room, _, _, _| if let Some(s) = &room.parts.canvas.ui.open.stage { let _ = s.view.evaluate_script("back()"); })));
        }
        row = row.child(tool("open-again", "arrow.counterclockwise", t!("Desde el principio"), cx, cx.listener(|room, _, _, cx| {
            if let Some(s) = &mut room.parts.canvas.ui.open.stage { let _ = s.view.evaluate_script("again()"); }
            if let Some(s) = &mut room.parts.canvas.studio { s.mood.clear(); }
            cx.notify();
        })));
        let now = room.parts.canvas.studio.as_ref().map(|s| s.mood.clone()).unwrap_or_default();
        row = row.child(super::menus::mood_button(&piece.id, &now, cx));
    }
    if page {
        if code_tab {
            let done = room.parts.canvas.ui.open.copied.is_some_and(|t| t.elapsed() < Duration::from_millis(1600));
            row = row.child(tool("open-copy", if done { "checkmark" } else { "doc.on.doc" }, if done { t!("Copiado") } else { t!("Copiar el código") }, cx, cx.listener(|room, _, _, cx| copy(room, cx))));
        }
        let id = piece.id.clone();
        row = row.child(tool("open-browser", "external-link", t!("Abrir en el navegador"), cx, cx.listener(move |room, _, window, cx| in_browser(room, &id, window, cx))));
    } else if piece.file.is_some() {
        let id = piece.id.clone();
        row = row.child(tool("open-reveal", "folder-open", if cfg!(target_os = "macos") { t!("Mostrar en Finder") } else { t!("Mostrar en el Explorador") }, cx, cx.listener(move |room, _, _, cx| reveal(room, &id, cx))));
    }
    if piece.kind != Kind::Film {
        let id = piece.id.clone();
        row = row.child(tool("open-chat", "text.bubble", t!("Usar en el chat"), cx, cx.listener(move |room, _, window, cx| to_chat(room, &id, window, cx))));
    }
    if page && !code_tab {
        // Everything it can be taken away as. In the code, the button is for the code in sight.
        let (id, accent) = (piece.id.clone(), p.accent);
        row = row.child(super::view::menu_button("open-export-menu", t!("Guardar el archivo donde quieras"), Edge::Trailing, true, cx, move |_, _| super::menus::exports(&me, &id),
            div().h(px(28.0)).pl(px(12.0)).pr(px(9.0)).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON).bg(accent).text_color(white()).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap()
                .child(t!("Exportar")).child(glyph("chevron.down", 10.0, white()).bold(true))));
    }
    if page && code_tab {
        let id = piece.id.clone();
        let what = lang;
        let words = tf!("Exportar {what}…", what = what.title());
        let accent = p.accent;
        row = row.child(hover("open-export", t!("Guardar el archivo donde quieras"), "", Edge::Trailing, cx, move |s| {
            div().h(px(28.0 * s)).px(px(12.0 * s)).flex().items_center().rounded(crate::look::corner::BUTTON).bg(accent).text_color(white()).text_size(px(12.0 * s)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(words.clone())
        }).below().click(cx.listener(move |room, _, _, cx| match what {
            Code::Html => export_html(room, &id, cx),
            Code::Tsx => export_typescript(room, &id, cx),
            Code::Swift => {
                let Some(piece) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(&id)).cloned() else { return };
                match piece.swift { Some(text) => save_as(room, format!("{}.swift", design::identifier(&piece.name)), text, false, cx), None => super::making::turn_swift(room, &id, cx) }
            }
        })).done());
    }
    // Where it does not fit beside the chat, it slides: nothing is left out of reach.
    div().flex_none().w_full().min_w_0().child(row.id("open-bar").overflow_x_scroll())
}
fn copy(room: &mut Room, cx: &mut Context<Room>) {
    let Some(shown) = &room.parts.canvas.ui.open.shown else { return };
    let (text, html) = (shown.text.to_string(), shown.of.1 == Code::Html);
    let home = room.desk.home.clone();
    cx.spawn(async move |this, cx| {
        let text = cx.background_executor().spawn(async move { if html { boards::whole(&home, &text) } else { text } }).await;
        let _ = this.update(cx, |room, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            room.parts.canvas.ui.open.copied = Some(Instant::now());
            room.body.chimes.play(bruh_system::chime::Chime::Copy);
            cx.notify();
        });
        cx.background_executor().timer(Duration::from_millis(1650)).await;
        let _ = this.update(cx, |_, cx| cx.notify());
    }).detach();
}

pub fn draw(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let s = room.parts.canvas.studio.as_ref()?;
    let opened = s.open.as_ref()?;
    let code_tab = opened.code;
    let piece = s.board.piece(&opened.piece)?.clone();
    let folder = boards::folder(&s.home, &s.board.id);
    let turning = s.works.get(&piece.id).map(|w| (w.status.clone(), w.bad));
    let p = paint(cx);
    let l = Look::of(cx);
    let top = bar(room, &piece, code_tab && piece.kind == Kind::Page, cx);
    let me = cx.entity().downgrade();
    // The window says where the page goes each time it draws.
    let place = crate::web::hole(move |b, cx| {
        let me = me.clone();
        cx.defer(move |cx| { let _ = me.update(cx, |room, cx| { if room.parts.canvas.ui.open.content != b { room.parts.canvas.ui.open.content = b; cx.notify(); } }); });
    });
    let body: AnyElement = match piece.kind {
        Kind::Page if code_tab => {
            code(room, &piece, cx);
            let lang = room.parts.canvas.ui.open.lang;
            match &mut room.parts.canvas.ui.open.shown {
                Some(shown) => {
                    let dark = l.paper.l < 0.5;
                    if shown.reader.as_ref().is_none_or(|r| r.0 != dark) { shown.reader = Some((dark, super::reader::state(shown.text.clone(), lang.ink(), window, cx))); }
                    div().id("open-code").size_full().text_color(l.ink).children(shown.reader.as_ref().map(|r| super::reader::draw(&r.1))).into_any_element()
                }
                None => {
                    let mut wait = div().size_full().flex().flex_col().items_center().justify_center().gap(px(12.0)).text_size(px(13.0)).text_color(l.soft);
                    match turning {
                        Some((status, false)) if lang == Code::Swift => {
                            let id = piece.id.clone();
                            wait = wait.child(crate::speech::shimmer(status)).child(div().id("swift-stop").px(px(10.0)).py(px(4.0)).rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.08)).text_size(px(11.5)).cursor_pointer().child(t!("Detener"))
                                .on_click(cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.stop(&id); } room.parts.canvas.ui.open.lang = Code::Html; cx.notify(); })));
                        }
                        Some((why, true)) if lang == Code::Swift => wait = wait.child(format!("// {why}")),
                        _ => {}
                    }
                    wait.into_any_element()
                }
            }
        }
        Kind::Page => div().size_full().into_any_element(),
        Kind::Film => super::editor::draw(room, &piece, cx),
        Kind::Video => div().size_full().into_any_element(),
        _ => div().size_full().p(px(24.0)).flex().items_center().justify_center()
            .children(piece.file.as_ref().map(|f| img(crate::shown::at(folder.join(f), 1536.0, 1024.0)).max_w_full().max_h_full().object_fit(ObjectFit::Contain).rounded(px(10.0)))).into_any_element(),
    };
    let view = div().id("canvas-open").absolute().inset_0().occlude().flex().flex_col().bg(p.ground).child(top)
        .child(div().relative().flex_1().min_h_0().child(div().absolute().inset_0().child(place)).child(div().absolute().inset_0().child(body)));
    Some(if cx.reduce_motion() { view.into_any_element() }
    else { view.with_animation(("open-in", hashed(&piece.id) as usize), Animation::new(Duration::from_millis(200)).with_easing(crate::feel::ease_out), |d, t| d.opacity(t)).into_any_element() })
}
