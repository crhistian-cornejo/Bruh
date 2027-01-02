//! The file that is open beside the chat: what can be done with it, and the file itself (`SheetView`, the
//! viewer of `OutputPanel`). A document is read here, a sheet is a table and the rest shows its first page.
use crate::speech::tip::Named as _;
use super::*;
use std::{sync::{Condvar, Mutex, OnceLock, atomic::{AtomicU64, Ordering as AtomicOrdering}}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

/// Maximum number of concurrent Quick Look / video poster generations allowed at once.
const MAX_CONCURRENT_THUMBS: usize = 2;
/// Maximum age for cached Quick Look thumbnails under `vistas/`.
pub const CACHE_MAX_AGE: Duration = Duration::from_secs(14 * 24 * 3600);
/// Maximum total disk quota for `vistas/` (128 MiB).
pub const CACHE_MAX_BYTES: u64 = 128 * 1024 * 1024;
/// Minimum interval between automatic cache cleanup passes.
const PRUNE_EVERY_SECS: u64 = 600;

struct ThumbGate {
    in_flight: Mutex<usize>,
    ready: Condvar,
}
impl ThumbGate {
    fn acquire(&self, limit: usize) -> ThumbPermit<'_> {
        let mut guard = self.in_flight.lock().unwrap();
        while *guard >= limit {
            guard = self.ready.wait(guard).unwrap();
        }
        *guard += 1;
        ThumbPermit(self)
    }
}
struct ThumbPermit<'a>(&'a ThumbGate);
impl Drop for ThumbPermit<'_> {
    fn drop(&mut self) {
        let mut guard = self.0.in_flight.lock().unwrap();
        *guard = guard.saturating_sub(1);
        self.0.ready.notify_one();
    }
}
fn thumb_gate() -> &'static ThumbGate {
    static GATE: OnceLock<ThumbGate> = OnceLock::new();
    GATE.get_or_init(|| ThumbGate { in_flight: Mutex::new(0), ready: Condvar::new() })
}

fn touch_mtime(path: &Path) {
    let _ = std::fs::File::options().write(true).open(path).and_then(|f| f.set_modified(SystemTime::now()));
}

fn entry_stats(path: &Path) -> (u64, SystemTime) {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return (0, UNIX_EPOCH) };
    let mut newest = meta.modified().unwrap_or(UNIX_EPOCH);
    if !meta.is_dir() {
        return (meta.len(), newest);
    }
    let mut bytes = 0u64;
    let Ok(read) = std::fs::read_dir(path) else { return (0, newest) };
    for child in read.flatten() {
        let (child_bytes, child_time) = entry_stats(&child.path());
        bytes = bytes.saturating_add(child_bytes);
        if child_time > newest { newest = child_time; }
    }
    (bytes, newest)
}

fn remove_entry(path: &Path) {
    if path.is_dir() { let _ = std::fs::remove_dir_all(path); } else { let _ = std::fs::remove_file(path); }
}

/// Evicts cached Quick Look entries older than `max_age`, then evicts oldest remaining entries until total size <= `max_bytes`.
pub fn prune_cache(cache: &Path, max_age: Duration, max_bytes: u64) -> usize {
    let Ok(read) = std::fs::read_dir(cache) else { return 0 };
    let now = SystemTime::now();
    let mut kept: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    let mut removed = 0usize;
    let mut total_bytes = 0u64;
    for entry in read.flatten() {
        let path = entry.path();
        let (bytes, modified) = entry_stats(&path);
        let age = now.duration_since(modified).unwrap_or(Duration::ZERO);
        if age > max_age {
            remove_entry(&path);
            removed += 1;
        } else {
            total_bytes = total_bytes.saturating_add(bytes);
            kept.push((path, bytes, modified));
        }
    }
    if total_bytes > max_bytes {
        kept.sort_by_key(|(_, _, modified)| *modified);
        for (path, bytes, _) in kept {
            if total_bytes <= max_bytes { break; }
            remove_entry(&path);
            total_bytes = total_bytes.saturating_sub(bytes);
            removed += 1;
        }
    }
    removed
}

/// Throttled cleanup pass for `vistas/`: runs at most once every `PRUNE_EVERY_SECS`.
pub fn maybe_prune_cache(cache: &Path) {
    static LAST_PRUNE: AtomicU64 = AtomicU64::new(0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let prev = LAST_PRUNE.load(AtomicOrdering::Relaxed);
    if now.saturating_sub(prev) < PRUNE_EVERY_SECS { return; }
    if LAST_PRUNE.compare_exchange(prev, now, AtomicOrdering::SeqCst, AtomicOrdering::Relaxed).is_ok() {
        let _ = prune_cache(cache, CACHE_MAX_AGE, CACHE_MAX_BYTES);
    }
}

/// Compact inline actions for an open file, hosted directly in `pane_header` (exact 28×28 Capy symmetry, tooltips below).
pub fn header_tools(room: &mut Room, cx: &mut Context<Room>) -> Vec<AnyElement> {
    if room.parts.outputs.open.is_some() { return Vec::new(); }
    let Some(path) = room.parts.outputs.shown() else { return Vec::new() };
    let mut tools: Vec<AnyElement> = Vec::new();
    if !room.parts.outputs.pieces.is_empty() {
        tools.push(
            crate::room::panel::header_icon(
                "file-all-results",
                "layout-grid",
                t!("Todos"),
                false,
                cx.listener(|room, _, _, cx| list(room, cx)),
                cx,
            ),
        );
    }
    let page = matches!(room.parts.outputs.viewer, Viewer::Live(_));
    let lines = crate::cards::code::language(&path).is_some() && !(page && room.parts.outputs.way == live::Way::Page);
    if lines {
        let on = crate::cards::code::wraps();
        tools.push(
            crate::room::panel::header_icon(
                "file-wrap",
                "text-wrap",
                if on { t!("No ajustar las líneas") } else { t!("Ajustar las líneas") },
                on,
                cx.listener(|room, _, _, cx| crate::cards::code::turn_wrap(room, cx)),
                cx,
            ),
        );
    }
    let at = path.clone();
    tools.push(
        crate::room::panel::header_icon(
            "file-more",
            "ellipsis",
            t!("Más opciones"),
            false,
            cx.listener(move |_, e: &ClickEvent, window, cx| {
                let (open, reveal, copy) = (at.clone(), at.clone(), at.clone());
                let mut entries = vec![
                    Entry::row(t!("Abrir en su app"), move |_, cx| files::open(&open, cx)).icon("external-link"),
                    Entry::row(files::folder_tip(), move |_, cx| cx.reveal_path(&reveal)).icon("folder-open"),
                    Entry::row(if cfg!(target_os = "macos") { t!("Copiar") } else { t!("Copiar ruta") }, move |_, cx| copy_file(&copy, cx)).icon("copy"),
                ];
                if live::is(&at) {
                    let (page, code) = (at.clone(), at.clone());
                    entries.push(Entry::row(t!("Abrir en el navegador"), move |_, cx| live::in_browser(&page, cx)).icon("globe"));
                    entries.push(Entry::row(t!("Copiar el código"), move |_, cx| live::copy(&code, cx)).icon("code"));
                }
                if document::readable(&at) || find::paged(&at) {
                    let (me, about) = (cx.weak_entity(), at.clone());
                    entries.push(Entry::line());
                    entries.push(Entry::row(t!("Preguntar sobre este documento"), move |window, cx| { let _ = me.update(cx, |room, cx| ask(room, &about, window, cx)); }).icon("message-circle-question-mark"));
                }
                menu::open(entries, Bounds::new(point(e.position().x - px(14.0), e.position().y - px(14.0)), size(px(28.0), px(28.0))), true, window, cx);
            }),
            cx,
        ),
    );
    tools
}
/// The document goes to the message, to ask about it in the conversation.
pub(super) fn ask(room: &mut Room, path: &Path, window: &mut Window, cx: &mut Context<Room>) {
    if !room.files.iter().any(|f| Path::new(f).file_name() == path.file_name()) { room.attach(&[path.to_path_buf()], cx); }
    room.fields.text.update(cx, |f, cx| f.focus(window, cx));
}
/// The file itself, to paste it in a folder or a message.
#[cfg(target_os = "macos")]
pub(super) fn copy_file(path: &Path, _: &mut App) {
    use objc2::runtime::ProtocolObject;
    use objc2_app_kit::{NSPasteboard, NSPasteboardWriting};
    use objc2_foundation::{NSArray, NSString, NSURL};
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    let item: objc2::rc::Retained<ProtocolObject<dyn NSPasteboardWriting>> = ProtocolObject::from_retained(url);
    board.writeObjects(&NSArray::from_retained_slice(&[item]));
}
#[cfg(not(target_os = "macos"))]
pub(super) fn copy_file(path: &Path, cx: &mut App) { crate::shortcuts::copy(path.to_string_lossy().into_owned(), cx); }

/// The first page, drawn by Quick Look. Elsewhere only films have one.
pub fn thumbnail(path: &Path, cache: &Path) -> Option<PathBuf> {
    let film = crate::cards::film(path);
    if !film && !cfg!(target_os = "macos") { return None; }
    let stamp = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let folder = {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        (path, stamp).hash(&mut h);
        cache.join(format!("{:016x}", h.finish()))
    };
    let name = path.file_name()?.to_string_lossy();
    let poster_out = folder.join(format!("{name}.poster.jpg"));
    if film && poster_out.is_file() {
        touch_mtime(&poster_out);
        return Some(poster_out);
    }
    let ql_out = folder.join(format!("{name}.png"));
    if ql_out.is_file() {
        touch_mtime(&ql_out);
        return Some(ql_out);
    }
    let _permit = thumb_gate().acquire(MAX_CONCURRENT_THUMBS);
    // Re-check after acquiring permit in case another worker generated the same thumbnail.
    if film {
        if poster_out.is_file() { return Some(poster_out); }
        if let Some(f) = bruh_system::film::poster(path, crate::cards::lasts(path)) {
            let rgb: Vec<u8> = f.bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
            std::fs::create_dir_all(&folder).ok()?;
            // Whole or not at all: whoever looks at it half written keeps it as a picture that cannot be read.
            let part = folder.join(format!("{:?}.jpg", std::thread::current().id()));
            if image::RgbImage::from_raw(f.width, f.height, rgb)?.save(&part).is_ok() && std::fs::rename(&part, &poster_out).is_ok() {
                maybe_prune_cache(cache);
                return Some(poster_out);
            }
        }
        if !cfg!(target_os = "macos") { return None; }
    }
    if ql_out.is_file() { return Some(ql_out); }
    std::fs::create_dir_all(&folder).ok()?;
    let mut child = bruh_core::process::order("/usr/bin/qlmanage").args(["-t", "-s", "1400", "-o"]).arg(&folder).arg(path)
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().ok()?;
    let since = Instant::now();
    while child.try_wait().ok()?.is_none() {
        // A file it cannot read may leave it waiting for ever.
        if since.elapsed() > Duration::from_secs(10) { let _ = child.kill(); let _ = child.wait(); break; }
        std::thread::sleep(Duration::from_millis(40));
    }
    if ql_out.is_file() {
        maybe_prune_cache(cache);
        Some(ql_out)
    } else {
        None
    }
}

/// Nothing to show, said as the system says it.
pub(crate) fn missing(icon: &'static str, title: &'static str, detail: String, l: Look) -> AnyElement {
    div().size_full().flex().flex_col().items_center().justify_center().gap(px(8.0)).px(px(24.0)).text_center()
        .child(glyph(icon, 40.0, l.soft)).child(div().text_size(px(17.0)).font_weight(FontWeight::BOLD).child(title))
        .when(!detail.is_empty(), |d| d.child(div().text_size(px(13.0)).text_color(l.soft).child(detail))).into_any_element()
}
pub fn page(room: &mut Room, wide: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let Some((own, tree)) = crate::explorer::column(room, wide, window, cx) else { return alone(room, wide, window, cx) };
    let file = alone(room, wide - own, window, cx);
    div().size_full().flex().child(div().flex_1().min_w_0().h_full().child(file)).child(tree).into_any_element()
}
fn alone(room: &mut Room, width: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    if room.parts.outputs.open.is_some() { return piece::page(room, width, window, cx); }
    if room.parts.outputs.file.is_none() { return shelf::page(room, width, window, cx); }
    let foot = piece::foot(room, width, cx);
    let body = document(room, width, window, cx);
    div().size_full().flex().flex_col().child(div().flex_1().min_h_0().w_full().flex().flex_col().child(body)).children(foot).into_any_element()
}
/// The document itself.
fn document(room: &mut Room, width: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    if matches!(room.parts.outputs.viewer, Viewer::Live(_)) { return live::page(room, width, window, cx); }
    let s = &room.parts.outputs;
    let Some(path) = s.shown() else { return div().into_any_element() };
    let line = || div().flex_1().min_h_0().flex().flex_col();
    match &s.viewer {
        Viewer::Loading | Viewer::Live(_) => div().into_any_element(),
        Viewer::Missing => missing("questionmark.folder", t!("Ya no está donde estaba"), path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), l),
        Viewer::Document(reader) => div().size_full().flex().flex_col().pt(px(8.0)).child(reader.clone()).into_any_element(),
        Viewer::Paper(paper) => paper.clone().into_any_element(),
        Viewer::Book(book) => book.clone().into_any_element(),
        Viewer::Broken(why) => missing("questionmark.folder", t!("No se puede leer aquí"), why.clone(), l),
        Viewer::Sheet(sheet) if sheet.rows.is_empty() => missing("tablecells", t!("No hay filas que mostrar"), String::new(), l),
        Viewer::Sheet(sheet) => line().child(table(sheet.clone(), s.scroll.clone(), width, l, cx)).into_any_element(),
        Viewer::Other { thumb, runs } => {
            let at = path.clone();
            let push = |words: &'static str| div().id("file-push").h(px(24.0)).px(px(12.0)).flex().items_center().rounded(px(6.0)).bg(l.ink.opacity(0.08)).hover(|s| s.bg(l.ink.opacity(0.13))).cursor_pointer().text_size(px(13.0)).child(words);
            match thumb {
                // A click looks at it whole, without opening its app.
                Some(thumb) => line().items_center().justify_center().p(px(14.0)).child(div().id("first-page").max_w_full().max_h_full().flex().justify_center().cursor_pointer()
                    .child(img(crate::shown::at(thumb.clone(), 1024.0, 1024.0)).max_w_full().max_h_full().object_fit(ObjectFit::Contain).rounded(px(12.0)).id("moving"))
                    .says(t!("Vista rápida"), "")
                    .on_click(move |_, window, cx| if window.can_preview_files() { window.preview_file(&at, &CloseLook) } else { files::open(&at, cx) })).into_any_element(),
                None => {
                    let runs = *runs;
                    div().size_full().flex().flex_col().items_center().justify_center().gap(px(12.0))
                        .child(files::mark(&path, 64.0, cx))
                        .child(push(if runs { files::folder_tip() } else { t!("Abrir en su app") }).on_click(move |_, _, cx| files::open(&at, cx)))
                        .into_any_element()
                }
            }
        }
    }
}
/// The first row stays; the rest scroll under it, and all of them sideways together.
fn table(sheet: Rc<Sheet>, scroll: UniformListScrollHandle, width: f32, l: Look, cx: &mut Context<Room>) -> AnyElement {
    let total = sheet.widths.iter().sum::<f32>() + 8.0;
    let line = |sheet: &Sheet, at: usize| {
        let row = &sheet.rows[at];
        div().h(px(28.0)).flex_none().flex().items_center().px(px(4.0)).text_size(px(12.0)).font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
            .children(sheet.widths.iter().enumerate().map(|(i, w)| {
                let text = row.get(i).cloned().unwrap_or_default();
                let right = outputs::number(&text);
                let long = text.chars().count() as f32 * 7.0 + 20.0 > *w;
                div().id(("cell", at * 1000 + i)).w(px(*w)).flex_none().px(px(10.0)).flex().when(right, |d| d.justify_end())
                    .when(long, |d| d.says(text.clone(), ""))
                    .child(div().min_w_0().truncate().child(text))
            }))
    };
    let rows = sheet.rows.len() - 1 + usize::from(sheet.more);
    let drawn = sheet.clone();
    let body = uniform_list("sheet-rows", rows, cx.processor(move |_, range: std::ops::Range<usize>, _, _| {
        range.map(|i| if i + 1 < drawn.rows.len() {
            div().w_full().border_b_1().border_color(l.ink.opacity(0.05)).child(line(&drawn, i + 1)).into_any_element()
        } else {
            div().h(px(28.0)).px(px(14.0)).flex().items_center().text_size(px(11.0)).text_color(l.soft).child(tf!("Se muestran las primeras {n} filas", n = drawn.rows.len() - 1)).into_any_element()
        }).collect::<Vec<_>>()
    })).track_scroll(&scroll).flex_1().min_h_0();
    div().id("sheet").size_full().overflow_x_scroll().child(div().w(px(total.max(width))).h_full().flex().flex_col()
        .child(div().flex_none().border_b_1().border_color(l.ink.opacity(0.1)).font_weight(FontWeight::SEMIBOLD).child(line(&sheet, 0)))
        .child(body)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{ThumbGate, prune_cache};
    use std::{sync::{Arc, atomic::{AtomicUsize, Ordering}}, time::{Duration, SystemTime}};

    #[test]
    fn thumb_gate_enforces_concurrency_limit() {
        let gate = Arc::new(ThumbGate { in_flight: std::sync::Mutex::new(0), ready: std::sync::Condvar::new() });
        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::new();
        for _ in 0..8 {
            let (gate, active, peak) = (gate.clone(), active.clone(), peak.clone());
            handles.push(std::thread::spawn(move || {
                let _permit = gate.acquire(2);
                let cur = active.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(cur, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(15));
                active.fetch_sub(1, Ordering::SeqCst);
            }));
        }
        for h in handles { h.join().unwrap(); }
        assert!(peak.load(Ordering::SeqCst) <= 2, "peak concurrency exceeded limit: {}", peak.load(Ordering::SeqCst));
        assert_eq!(active.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn prune_cache_evicts_expired_and_over_quota_entries() {
        let root = std::env::temp_dir().join(format!("bruh-vistas-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let make = |name: &str, bytes: usize, age_secs: u64| {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            let file = dir.join("thumb.png");
            std::fs::write(&file, vec![0xABu8; bytes]).unwrap();
            let ts = SystemTime::now() - Duration::from_secs(age_secs);
            let f = std::fs::File::options().write(true).open(&file).unwrap();
            f.set_modified(ts).unwrap();
            dir
        };

        let expired = make("expired", 100, 3_600);
        let old_quota = make("old_quota", 600, 300);
        let mid = make("mid", 600, 100);
        let fresh = make("fresh", 600, 10);

        let removed = prune_cache(&root, Duration::from_secs(1_800), 1_300);
        assert_eq!(removed, 2);
        assert!(!expired.exists(), "expired entry should be evicted");
        assert!(!old_quota.exists(), "oldest remaining entry should be evicted for byte quota");
        assert!(mid.exists(), "newer entry within quota should remain");
        assert!(fresh.exists(), "newest entry should remain");

        let _ = std::fs::remove_dir_all(&root);
    }
}
