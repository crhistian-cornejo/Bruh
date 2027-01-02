//! What a design looks at to follow its style (`Reference.swift`, `Atelier+References.swift`): a picture, a capture of the
//! screen or a page on the web, and what is brought to the canvas from outside.
use super::{studio::{Aim, Pick, Studio}, view::paint, *};
use crate::{look::{Look, glyph}, room::Room, speech::{Edge, tip, tip::Named as _}, typing::{controls, menu::{self, Entry}}};
use bruh_core::board::{Kind, Piece, design, store as boards};
use gpui_component::{Sizable, spinner::Spinner};
use futures::{StreamExt, channel::mpsc};
use std::{path::{Path, PathBuf}, time::Duration};
use wry::{Rect, WebView, WebViewBuilder, dpi::{LogicalPosition, LogicalSize}};

const PICTURES: [&str; 10] = ["png", "jpg", "jpeg", "gif", "webp", "heic", "heif", "tiff", "tif", "bmp"];
const VIDEOS: [&str; 5] = ["mp4", "mov", "m4v", "webm", "avi"];
fn end(path: &Path) -> String { path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
fn file_name(path: &Path) -> String { path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default() }

#[derive(Clone, Debug, Default)]
pub struct Reference {
    pub id: String,
    /// The picture, in the folder of the canvas. For a page, what it looked like.
    pub file: Option<PathBuf>,
    pub link: Option<String>,
    /// What to call it in the chip, when the stored name is only an id.
    pub label: String,
    /// What was read in the page.
    pub notes: String,
    pub failed: bool,
}
impl Reference {
    /// A page is ready once it has been looked at, or could not be.
    pub fn ready(&self) -> bool { self.link.is_none() || self.file.is_some() || self.failed }
    pub fn name(&self) -> String {
        if !self.label.is_empty() { return self.label.clone(); }
        match &self.link {
            Some(link) => host(link),
            None => self.file.as_ref().and_then(|f| f.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        }
    }
}
fn host(link: &str) -> String { link.split("://").nth(1).unwrap_or(link).split(['/', '?', '#']).next().unwrap_or(link).replacen("www.", "", 1) }

/// Whether the box on screen takes reference pictures.
pub fn accepts(room: &Room) -> bool {
    let Some(s) = &room.parts.canvas.studio else { return false };
    if s.open.is_some() || s.live.is_some() { return false; }
    let Some(piece) = s.pick.as_ref().and_then(|p| s.board.piece(&p.piece)) else { return false };
    s.works.get(&piece.id).is_none_or(|w| w.bad) && matches!(piece.kind, Kind::Image | Kind::Character)
}

/// Pictures to follow, from the disk, a drop or a capture.
pub fn refer(room: &mut Room, paths: Vec<PathBuf>, cx: &mut Context<Room>) { refer_as(room, paths, String::new(), false, cx) }
fn refer_as(room: &mut Room, paths: Vec<PathBuf>, named: String, spent: bool, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let (home, board) = (s.home.clone(), s.board.id.clone());
    cx.spawn(async move |this, cx| {
        let kept = cx.background_executor().spawn({ let (home, board) = (home.clone(), board.clone()); async move {
            paths.into_iter().map(|path| {
                let kept = PICTURES.contains(&end(&path).as_str()).then(|| boards::keep(&home, &board, &path).ok()).flatten();
                let out = (path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), file_name(&path), kept);
                if spent { let _ = std::fs::remove_file(&path); }
                out
            }).collect::<Vec<_>>()
        } }).await;
        super::desks::within(&this, cx, &board, |room, cx| {
            let Some(s) = &mut room.parts.canvas.studio else { return };
            if s.board.id != board { return; }
            for (stem, full, file) in kept {
                let Some(file) = file else { s.notice = tf!("{name} no es una imagen", name = full); continue };
                s.notice.clear();
                s.refs.push(Reference { id: bruh_core::model::id(), file: Some(boards::folder(&s.home, &board).join(file)), label: if named.is_empty() { stem } else { named.clone() }, ..Reference::default() });
            }
            cx.notify();
        });
    }).detach();
}
/// Bytes of an image, from the clipboard.
fn refer_bytes(room: &mut Room, bytes: Vec<u8>, ending: &'static str, cx: &mut Context<Room>) {
    let Some(s) = &room.parts.canvas.studio else { return };
    let board = s.board.id.clone();
    let folder = boards::folder(&s.home, &board);
    cx.spawn(async move |this, cx| {
        let file = folder.join(format!("{}.{ending}", &bruh_core::model::id()[..8]));
        let done = cx.background_executor().spawn({ let file = file.clone(); async move { std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&file, bytes)) } }).await;
        super::desks::within(&this, cx, &board, |room, cx| {
            let Some(s) = &mut room.parts.canvas.studio else { return };
            if done.is_err() { s.notice = t!("No se pudo guardar la imagen pegada").into(); }
            else if s.board.id == board { s.notice.clear(); s.refs.push(Reference { id: bruh_core::model::id(), file: Some(file), label: t!("Imagen pegada").into(), ..Reference::default() }); }
            cx.notify();
        });
    }).detach();
}
fn image_of(item: &ClipboardItem) -> Option<(Vec<u8>, &'static str)> {
    // What is written is left to the field, also when it brings a picture of itself along.
    if item.entries().iter().any(|e| matches!(e, ClipboardEntry::String(_))) { return None; }
    item.entries().iter().find_map(|e| match e {
        ClipboardEntry::Image(i) => Some((i.bytes.clone(), match i.format { ImageFormat::Jpeg => "jpg", ImageFormat::Webp => "webp", ImageFormat::Gif => "gif", ImageFormat::Tiff => "tiff", ImageFormat::Bmp => "bmp", _ => "png" })),
        _ => None,
    })
}
fn files_of(item: &ClipboardItem) -> Vec<PathBuf> { item.entries().iter().filter_map(|e| match e { ClipboardEntry::ExternalPaths(p) => Some(p.paths().to_vec()), _ => None }).flatten().collect() }
/// Takes reference pictures from the clipboard.
pub fn take(room: &mut Room, item: &ClipboardItem, cx: &mut Context<Room>) -> bool {
    if !accepts(room) { return false; }
    let paths = files_of(item);
    if !paths.is_empty() { refer(room, paths, cx); return true; }
    let Some((bytes, ending)) = image_of(item) else { return false };
    refer_bytes(room, bytes, ending, cx);
    true
}
pub fn paste(room: &mut Room, cx: &mut Context<Room>) -> bool { cx.read_from_clipboard().is_some_and(|item| take(room, &item, cx)) }

/// A part of the screen the user picks, with the tool of the Mac. It goes where asked.
#[cfg(target_os = "macos")]
fn capture(room: &mut Room, cx: &mut Context<Room>) {
    let _ = room;
    cx.spawn(async move |this, cx| {
        let shot = cx.background_executor().spawn(async move {
            let out = std::env::temp_dir().join(format!("bruh-captura-{}.png", &bruh_core::model::id()[..6]));
            // Interactive, without the shadow of a window and without sound. Space switches to picking a window.
            let _ = std::process::Command::new("/usr/sbin/screencapture").args(["-i", "-o", "-x"]).arg(&out).status();
            out.exists().then_some(out)
        }).await;
        if let Some(out) = shot { let _ = this.update(cx, |room, cx| refer_as(room, vec![out], t!("Captura").into(), true, cx)); }
    }).detach();
}

pub fn unrefer(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    if let Some(s) = &mut room.parts.canvas.studio { s.refs.retain(|r| r.id != id); }
    room.parts.canvas.ui.pages.retain(|p| p.id != id);
    super::making::resume(room, cx);
    cx.notify();
}

// MARK: A page on the web

/// A page opened where nobody sees it, to take its picture and read its style.
pub struct Looking { pub id: String, view: WebView, _reader: Task<()> }
enum Told { Loaded, Read(String), Picture(Option<Vec<u8>>) }

/// A page on the web to follow.
pub fn refer_link(room: &mut Room, link: String, window: &mut Window, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    if !(link.starts_with("http://") || link.starts_with("https://")) || s.refs.iter().any(|r| r.link.as_ref() == Some(&link)) { return; }
    let id = bruh_core::model::id();
    s.refs.push(Reference { id: id.clone(), link: Some(link.clone()), ..Reference::default() });
    let out = boards::folder(&s.home, &s.board.id).join(format!("web-{}.png", &bruh_core::model::id()[..8]));
    let (tell, mut told) = mpsc::unbounded::<Told>();
    let loaded = tell.clone();
    let view = WebViewBuilder::new().with_url(&link).with_incognito(true).with_focused(false).with_autoplay(false)
        .with_bounds(Rect { position: LogicalPosition::new(-40000.0, 0.0).into(), size: LogicalSize::new(1280.0, 900.0).into() })
        .with_navigation_handler(|url| ["http:", "https:", "about:", "data:", "blob:"].iter().any(|s| url.starts_with(s)))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny).with_download_started_handler(|_, _| false)
        .with_on_page_load_handler(move |event, _| if matches!(event, wry::PageLoadEvent::Finished) { let _ = loaded.unbounded_send(Told::Loaded); })
        .build_as_child(window);
    let Ok(view) = view else { return finish(room, &id, None, String::new(), cx) };
    let mine = id.clone();
    let reader = cx.spawn(async move |this, cx| {
        let script = include_str!("../../assets/canvas/reader.js");
        let mut notes = String::new();
        // It does not wait for ever.
        let limit = tell.clone();
        let clock = cx.background_executor().timer(Duration::from_secs(30));
        cx.background_executor().spawn(async move { clock.await; let _ = limit.unbounded_send(Told::Picture(None)); }).detach();
        let mut read = false;
        while let Some(msg) = told.next().await {
            match msg {
                Told::Loaded if !read => {
                    read = true;
                    // What the page draws after it loads.
                    cx.background_executor().timer(Duration::from_millis(1400)).await;
                    let tell = tell.clone();
                    let _ = this.update(cx, |room, _| if let Some(page) = room.parts.canvas.ui.pages.iter().find(|p| p.id == mine) {
                        let _ = page.view.evaluate_script_with_callback(script, move |raw| { let _ = tell.unbounded_send(Told::Read(raw)); });
                    });
                }
                Told::Loaded => {}
                Told::Read(raw) => {
                    let facts: serde_json::Value = serde_json::from_str::<String>(&raw).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
                    let height = facts["height"].as_f64().unwrap_or(900.0).clamp(900.0, 2600.0);
                    notes = words(&facts, &link);
                    let _ = this.update(cx, |room, _| if let Some(page) = room.parts.canvas.ui.pages.iter().find(|p| p.id == mine) {
                        let _ = page.view.set_bounds(Rect { position: LogicalPosition::new(-40000.0, 0.0).into(), size: LogicalSize::new(1280.0, height).into() });
                    });
                    cx.background_executor().timer(Duration::from_millis(600)).await;
                    let tell = tell.clone();
                    let _ = this.update(cx, |room, _| if let Some(page) = room.parts.canvas.ui.pages.iter().find(|p| p.id == mine) {
                        super::shot::picture(&page.view, 1280.0, move |png| { let _ = tell.unbounded_send(Told::Picture(png)); });
                    });
                }
                Told::Picture(png) => {
                    let kept = match png {
                        Some(png) => { let out = out.clone(); cx.background_executor().spawn(async move { std::fs::create_dir_all(out.parent()?).ok()?; std::fs::write(&out, png).ok()?; Some(out) }).await }
                        None => None,
                    };
                    let (mine, notes) = (mine.clone(), notes.clone());
                    let _ = this.update(cx, |room, cx| finish(room, &mine, kept, notes, cx));
                    return;
                }
            }
        }
    });
    room.parts.canvas.ui.pages.push(Looking { id, view, _reader: reader });
    cx.notify();
}
fn finish(room: &mut Room, id: &str, file: Option<PathBuf>, notes: String, cx: &mut Context<Room>) {
    if let Some(s) = &mut room.parts.canvas.studio {
        let mut lost = None;
        if let Some(r) = s.refs.iter_mut().find(|r| r.id == id) {
            (r.failed, r.file, r.notes) = (file.is_none() && notes.is_empty(), file, notes);
            if r.failed { lost = Some(r.name()); }
        }
        if let Some(name) = lost { s.notice = tf!("No pude abrir {name}", name = name); }
    }
    // The page goes once it is over, not while it is still running this.
    let id = id.to_owned();
    cx.spawn(async move |this, cx| { let _ = this.update(cx, |room, _| room.parts.canvas.ui.pages.retain(|p| p.id != id)); }).detach();
    super::making::resume(room, cx);
    cx.notify();
}
/// The style of a page, in words a model can follow.
fn words(f: &serde_json::Value, url: &str) -> String {
    let s = |key: &str| f[key].as_str().unwrap_or("").trim().chars().take(2400).collect::<String>();
    let list = |key: &str| f[key].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).take(30).map(|v| v.chars().take(120).collect::<String>()).collect::<Vec<_>>()).unwrap_or_default();
    let mut lines = vec![format!("Página: {} ({url})", s("title"))];
    for (key, label) in [("description", "Descripción: "), ("font", "Tipografía del texto: "), ("heading", "Títulos: ")] { if !s(key).is_empty() { lines.push(format!("{label}{}", s(key))); } }
    if !s("background").is_empty() { lines.push(format!("Fondo: {}, texto: {}", s("background"), s("text"))); }
    if !s("button").is_empty() { lines.push(format!("Botones: {}", s("button"))); }
    if !list("colors").is_empty() { lines.push(format!("Colores que más se usan: {}", list("colors").join(", "))); }
    if !list("nav").is_empty() { lines.push(format!("Navegación: {}", list("nav").join(" · "))); }
    if !list("heads").is_empty() { lines.push(format!("Secciones, en orden:\n{}", list("heads").iter().map(|h| format!("  {h}")).collect::<Vec<_>>().join("\n"))); }
    if !s("body").is_empty() { lines.push(format!("Texto, para entender el contenido:\n{}", s("body"))); }
    lines.join("\n")
}

// MARK: What is brought from outside

/// Files dropped on the canvas or chosen for it: each one is a piece of its own.
pub fn bring(room: &mut Room, paths: Vec<PathBuf>, cx: &mut Context<Room>) {
    let Some(s) = &room.parts.canvas.studio else { return };
    let (home, board) = (s.home.clone(), s.board.id.clone());
    cx.spawn(async move |this, cx| {
        let read = cx.background_executor().spawn({ let board = board.clone(); async move {
            paths.into_iter().map(|path| {
                let (kind, name) = (end(&path), file_name(&path));
                let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let got = if kind == "html" || kind == "htm" {
                    match std::fs::metadata(&path).ok().filter(|m| m.len() < 2_000_000).and_then(|_| std::fs::read_to_string(&path).ok()) {
                        Some(html) => Ok(Brought::Page(html)),
                        None => Err(tf!("No se pudo leer {name}", name = name)),
                    }
                } else {
                    let kind = if PICTURES.contains(&kind.as_str()) { Some(Kind::Image) } else if VIDEOS.contains(&kind.as_str()) { Some(Kind::Video) } else { None };
                    kind.and_then(|k| Some(Brought::Media(k, boards::keep(&home, &board, &path).ok()?))).ok_or_else(|| tf!("{name} no es una imagen, un vídeo ni una página", name = name))
                };
                let folder = boards::folder(&home, &board);
                let (poster, size) = match &got {
                    Ok(Brought::Media(Kind::Image, file)) => (None, image::image_dimensions(folder.join(file)).ok()),
                    Ok(Brought::Media(_, file)) => super::making::still_of(&folder, file).map_or((None, None), |(p, s)| (Some(p), Some(s))),
                    _ => (None, None),
                };
                (name, stem, got, poster, size)
            }).collect::<Vec<_>>()
        } }).await;
        super::desks::within(&this, cx, &board, |room, cx| {
            let Some(s) = &mut room.parts.canvas.studio else { return };
            if s.board.id != board { return; }
            for (name, stem, got, poster, size) in read {
                match got {
                    Err(why) => s.notice = why,
                    Ok(Brought::Page(html)) => { let title = design::title(&html).unwrap_or(stem); s.insert(html, &title, design::Format::Page, None, false, None); }
                    Ok(Brought::Media(kind, file)) => {
                        let mut piece = Piece::new(kind, &stem, 0.0, 0.0, 0.0, 0.0);
                        (piece.file, piece.poster) = (Some(file), poster);
                        // The shape of the file. A video that cannot be read comes in wide.
                        let unread = if kind == Kind::Video { (16.0, 9.0) } else { (1.0, 1.0) };
                        let (w, h) = size.map_or(unread, |(w, h)| (w.max(1) as f64, h.max(1) as f64));
                        Studio::sized(&mut piece, w, h);
                        let after = s.pick.as_ref().map(|p| p.piece.clone());
                        (piece.x, piece.y) = s.board.place(piece.w, piece.h, after.as_deref(), false);
                        let id = piece.id.clone();
                        s.edit(&tf!("Traer {name}", name = name), |b| b.pieces.push(piece));
                        s.select(Some(Pick::of(&id)));
                        s.aim = Some(Aim::Piece(id));
                    }
                }
            }
            cx.notify();
        });
    }).detach();
}
enum Brought { Page(String), Media(Kind, String) }

pub fn pick_files(room: &mut Room, cx: &mut Context<Room>) {
    let _ = room;
    let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(t!("Traer").into()) });
    cx.spawn(async move |this, cx| if let Ok(Ok(Some(paths))) = paths.await { let _ = this.update(cx, |room, cx| bring(room, paths, cx)); }).detach();
}
fn pick_pictures(cx: &mut Context<Room>) {
    let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(t!("Usar de referencia").into()) });
    cx.spawn(async move |this, cx| if let Ok(Ok(Some(paths))) = paths.await { let _ = this.update(cx, |room, cx| refer(room, paths, cx)); }).detach();
}

/// The canvas goes to the trash of the system, from where it can be taken back.
pub fn trash(home: &Path, id: &str) {
    if !boards::folder(home, id).exists() { return; }
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSFileManager, NSString, NSURL};
        let url = NSURL::fileURLWithPath(&NSString::from_str(&boards::folder(home, id).to_string_lossy()));
        if NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, None).is_ok() { return; }
    }
    let _ = boards::set_aside(home, id);
}

// MARK: In the box

pub fn menu(room: &mut Room, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    let row = |title: &str, run: fn(&mut Room, &mut Window, &mut Context<Room>)| { let me = me.clone(); Entry::row(title.to_owned(), move |window, cx| { let _ = me.update(cx, |room, cx| { run(room, window, cx); cx.notify(); }); }) };
    let _ = room;
    let mut all = vec![];
    if cx.read_from_clipboard().is_some_and(|i| image_of(&i).is_some() || files_of(&i).iter().any(|p| PICTURES.contains(&end(p).as_str()))) {
        all.push(row(t!("Pegar imagen"), |room, _, cx| { paste(room, cx); }).sf("doc.on.clipboard", "clipboard"));
    }
    #[cfg(target_os = "macos")]
    all.push(row(t!("Captura de pantalla"), |room, _, cx| capture(room, cx)).sf("camera.viewfinder", "camera"));
    all.push(row(t!("Imagen…"), |_, _, cx| pick_pictures(cx)).sf("photo", "image"));
    all.push(row(t!("Enlace a una web"), |room, window, cx| {
        room.parts.canvas.ui.linking = true;
        if let Some(fields) = &room.parts.canvas.ui.fields { let link = fields.link.clone(); link.update(cx, |f, cx| f.focus(window, cx)); }
    }).sf("link", "link"));
    all
}
/// What adds a reference: the button of the chat.
pub fn attach(room: &mut Room, cx: &mut Context<Room>) -> impl IntoElement + use<> {
    let ink = paint(cx).primary;
    let lit = room.parts.canvas.studio.as_ref().is_some_and(|s| !s.refs.is_empty());
    let me = cx.entity().downgrade();
    let face = controls::hover("box-attach-face", 28.0, ink.opacity(if lit { 0.11 } else { 0.0 }), move |p| controls::sym("plus", 18.0 * p.scale, ink), cx);
    let open = menu::is_open(cx);
    menu::trigger("box-attach", false, move |_, cx| me.update(cx, |room, cx| self::menu(room, cx)).unwrap_or_default(), face)
        .when(!open, |d| d.says(t!("Añadir referencia"), "")).aria_label(t!("Añadir referencia"))
}
/// What will be followed, and the field for a link.
pub fn shelf(room: &mut Room, cx: &mut Context<Room>) -> Div {
    let p = paint(cx);
    let l = Look::of(cx);
    let refs = room.parts.canvas.studio.as_ref().map(|s| s.refs.clone()).unwrap_or_default();
    let mut all = div().flex().flex_col().gap(px(6.0));
    if !refs.is_empty() {
        let mut row = div().id("ref-chips").flex().gap(px(6.0)).overflow_x_scroll();
        for (n, r) in refs.iter().enumerate() {
            let looking = !r.ready();
            let thumb = div().size(px(26.0)).flex_none().rounded(px(6.0)).overflow_hidden().flex().items_center().justify_center().bg(p.primary.opacity(0.06));
            let thumb = match &r.file {
                Some(file) => thumb.child(img(crate::shown::at(file.clone(), 26.0, 26.0)).size_full().object_fit(ObjectFit::Cover)),
                None if looking => thumb.child(div().id(("ref-wait", n)).child(Spinner::new().xsmall().color(l.soft))),
                None => thumb.child(glyph(if r.link.is_some() { "globe" } else { "photo" }, 14.0, l.soft)),
            };
            let id = r.id.clone();
            let name = if looking { tf!("Mirando {what}…", what = r.name()) } else { r.name() };
            row = row.child(div().flex_none().h(px(34.0)).pl(px(4.0)).pr(px(5.0)).rounded(crate::look::corner::ROW).bg(p.primary.opacity(0.05)).flex().items_center().gap(px(6.0))
                .child(thumb)
                .child(div().max_w(px(120.0)).truncate().text_size(px(11.5)).font_weight(FontWeight::MEDIUM).when(r.failed, |d| d.text_color(l.wait)).child(name))
                .child(tip(format!("tip ref-off {n}"), t!("Quitar")).edge(Edge::Center).child(crate::feel::stir(("ref-x", n), div().id(("ref-x", n)).size(px(16.0)).flex().items_center().justify_center().cursor_pointer()
                    .child(glyph("xmark", 12.0, l.soft).bold(true)).on_click(cx.listener(move |room, _, _, cx| unrefer(room, &id, cx)))))));
        }
        all = all.child(row);
    }
    if room.parts.canvas.ui.linking {
        if let Some(fields) = &room.parts.canvas.ui.fields {
            all = all.child(div().h(px(30.0)).px(px(9.0)).rounded(crate::look::corner::ROW).bg(p.primary.opacity(0.05)).flex().items_center().gap(px(6.0))
                .child(glyph("link", 14.0, l.soft))
                .child(div().flex_1().min_w_0().child(bruh_ui::components::plain_input(&fields.link).text_size(px(12.5))))
                .child(crate::feel::stir("link-off", div().id("link-off").size(px(18.0)).flex().items_center().justify_center().cursor_pointer().child(glyph("xmark", 12.0, l.soft).bold(true))
                    .on_click(cx.listener(|room, _, _, cx| { room.parts.canvas.ui.linking = false; cx.notify(); })))));
        }
    }
    all
}
/// What was written in the link field.
pub fn add_link(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(link) = room.parts.canvas.ui.fields.as_ref().map(|f| f.link.clone()) else { return };
    let mut text = link.read(cx).value().trim().to_owned();
    if text.is_empty() { room.parts.canvas.ui.linking = false; return cx.notify(); }
    if !text.contains("://") { text = format!("https://{text}"); }
    let good = (text.starts_with("http://") || text.starts_with("https://")) && !text.contains(char::is_whitespace) && host(&text).contains('.');
    if !good {
        if let Some(s) = &mut room.parts.canvas.studio { s.notice = t!("Ese enlace no parece una dirección web").into(); }
        return cx.notify();
    }
    link.update(cx, |f, cx| f.set_value("", window, cx));
    room.parts.canvas.ui.linking = false;
    refer_link(room, text, window, cx);
    cx.notify();
}

#[cfg(test)]
mod tests {
    use super::{Reference, host, words};
    #[test]
    fn a_reference_is_called_by_its_host() {
        assert_eq!(host("https://www.example.com/a?b"), "example.com");
        let page = Reference { link: Some("https://linear.app/x".into()), ..Reference::default() };
        assert!(!page.ready());
        assert_eq!(page.name(), "linear.app");
    }
    #[test]
    fn what_is_read_of_a_page_becomes_words() {
        let said = words(&serde_json::json!({"title": "Hola", "colors": ["rgb(0, 0, 0)"], "heads": ["h1: Uno"]}), "https://a.es");
        assert_eq!(said, "Página: Hola (https://a.es)\nColores que más se usan: rgb(0, 0, 0)\nSecciones, en orden:\n  h1: Uno");
    }
}
