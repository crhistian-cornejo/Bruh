//! What the conversation produced, beside it (`Outputs.swift`): what opens by itself, the tabs of the files that are open, with
//! the changes apart, and the file itself. Pictures, sound and video stay in the conversation.
mod book;
pub(crate) mod find;
mod live;
mod paper;
pub(crate) mod proposed;
pub(crate) mod reading;
mod view;
pub use view::{header, page};
pub(crate) use live::play;
pub(crate) use view::{maybe_prune_cache, thumbnail};

use crate::{cards::{document, files, reader::Reader}, look::*, room::{Room, Side}, speech::tip::Named as _, typing::menu::{self, Entry}};
use bruh_core::{outputs::{self, Output}};
use gpui::{prelude::*, *};
use std::{collections::HashMap, path::{Path, PathBuf}, rc::Rc, sync::atomic::{AtomicBool, Ordering}};

// Shuts the Quick Look panel, the Mac's own.
actions!(outputs, [CloseLook]);

/// How the file that is open is seen.
#[derive(Default)]
enum Viewer { #[default] Loading, Missing, Document(Entity<Reader>), Sheet(Rc<Sheet>), Paper(Entity<paper::PaperView>), Book(Entity<book::BookView>), Live(Box<live::Live>), Broken(String), Other { thumb: Option<PathBuf>, runs: bool } }
struct Sheet { rows: Vec<Vec<String>>, widths: Vec<f32>, more: bool }

#[derive(Default)]
pub struct State {
    /// The newest first.
    pub all: Rc<Vec<Output>>,
    chat: Option<String>,
    /// What `all` was made from. The window changes with every word that is written, and this seldom does.
    mark: (usize, usize, String),
    pub(crate) file: Option<PathBuf>,
    viewer: Viewer,
    token: u64,
    /// Whether a page is seen going, by its code or both ways: as it was left for the last one.
    way: live::Way,
    scroll: UniformListScrollHandle,
    strip: ScrollHandle,
    /// The files that are open, as they were opened; the one that came by itself, which gives its place to the next; and the ones
    /// of the other conversations (tabs, loose tab, and active file).
    tabs: Vec<PathBuf>, loose: Option<PathBuf>, kept: HashMap<String, (Vec<PathBuf>, Option<PathBuf>, Option<PathBuf>)>,
    /// File remembered for the active conversation, waiting to be loaded if its `Side::File` panel is restored.
    pending_file: Option<PathBuf>,
    at: Option<usize>,
    /// The tab to bring out from under the faded sides of the row.
    wants: std::rc::Rc<std::cell::Cell<Option<usize>>>,
    /// The file was opened by the user: what comes after waits in the list instead of taking its place.
    held: bool,
    /// The turn that is followed on the open document, its last step seen, how much was written when it last read and how many places it cites.
    turn: String, step: String, written: usize, cites: usize,
}

/// For the cards of the conversation, which know nothing of the window: whether there is room beside the chat.
struct Beside { room: WeakEntity<Room>, roomy: AtomicBool }
impl Global for Beside {}
/// Whether a file opens beside the chat.
pub fn sees(cx: &App) -> bool { cx.try_global::<Beside>().is_some_and(|b| b.roomy.load(Ordering::Relaxed)) }
/// Opens a file beside the big chat. `false`: it has to open some other way.
pub fn beside(path: &Path, window: &mut Window, cx: &mut App) -> bool { beside_at(path, find::Target::default(), window, cx) }
/// The same, on the page or the cell that a citation names.
pub fn beside_at(path: &Path, target: find::Target, window: &mut Window, cx: &mut App) -> bool {
    if !sees(cx) || files::runs(path) || path.is_dir() { return false; }
    let Some(here) = cx.try_global::<Beside>() else { return false };
    let (room, path) = (here.room.clone(), path.to_path_buf());
    window.defer(cx, move |_, cx| { let _ = room.update(cx, |room, cx| open_at(room, path, target, cx)); });
    true
}

/// The right button on a link of an answer (`LinkMenu`): a file is opened, shown or copied, an address only copied.
pub fn link_menu(link: String, file: Option<PathBuf>, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let Some(here) = cx.try_global::<Beside>() else { return };
    let room = here.room.clone();
    window.defer(cx, move |_, cx| { let _ = room.update(cx, |room, cx| room.menu(at, link_entries(link, file), cx)); });
}
/// Several files of one name: which one, with where each is.
pub fn choose_file(all: Vec<(String, PathBuf)>, line: Option<usize>, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let entries = all.into_iter().map(|(name, path)| Entry::row(name, move |window, cx| crate::names::open(&path, line, window, cx)).icon("file-text")).collect();
    menu::open(entries, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx);
}
fn link_entries(link: String, file: Option<PathBuf>) -> Vec<crate::speech::Entry> {
    use crate::speech::Entry;
    let Some(path) = file else { return vec![Entry::row("link", t!("Copiar enlace"), move |_, _, cx| crate::shortcuts::copy(link.clone(), cx))] };
    let (open, show, copy) = (path.clone(), path.clone(), path);
    let mut entries = vec![Entry::row("arrow-up-right", t!("Abrir"), move |_, _, cx| files::open(&open, cx))];
    entries.push(Entry::row("folder-open", if cfg!(windows) { t!("Mostrar en el Explorador") } else { t!("Mostrar en Finder") }, move |_, _, cx| cx.reveal_path(&show)));
    entries.push(Entry::row("copy", t!("Copiar la ruta"), move |_, _, cx| crate::shortcuts::copy(copy.to_string_lossy().into_owned(), cx)));
    entries
}

/// «Preguntar sobre este documento»: it goes with the next message and the field is ready to write.
pub fn ask_about(path: &Path, window: &mut Window, cx: &mut App) {
    let Some(here) = cx.try_global::<Beside>() else { return };
    let (room, path) = (here.room.clone(), path.to_path_buf());
    window.defer(cx, move |window, cx| { let _ = room.update(cx, |room, cx| view::ask(room, &path, window, cx)); });
}

pub fn start(_: &mut Room, _: &mut Window, cx: &mut Context<Room>) {
    let room = cx.entity().downgrade();
    cx.set_global(Beside { room, roomy: AtomicBool::new(false) });
}
pub fn changed(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) {
    let chat = room.chat.clone();
    let old = (&room.parts.outputs.chat == &chat).then(|| room.parts.outputs.mark.clone());
    let found = room.desk.read(|s| {
        let items = chat.as_ref().and_then(|id| s.chat(id)).map_or(&[][..], |c| &c.items);
        let put_back = items.iter().filter_map(|i| i.changes.as_ref()).map(|c| c.back.len() * 2 + usize::from(c.undone)).sum();
        let mark = (items.len(), put_back, items.last().map(|i| i.id.clone()).unwrap_or_default());
        (old.as_ref() != Some(&mark)).then(|| {
            let mut all = outputs::all(items);
            // Only surface turn changes when that turn actually modified code files, not PDFs/media/docs.
            all.retain(|o| match o {
                Output::File(_) => true,
                Output::Changes(id) => items.iter().any(|i| {
                    i.id == *id && i.changes.as_ref().is_some_and(|c| c.files.iter().any(|f| crate::room::is_code_path(Path::new(&f.path))))
                }),
            });
            (all, mark)
        })
    });
    let s = &mut room.parts.outputs;
    let all = match found { Some((all, mark)) => { s.mark = mark; all } None => s.all.to_vec() };
    if s.chat != chat {
        // Save the outgoing conversation's open file tabs and active file, and restore the incoming conversation's tabs.
        let open = (std::mem::take(&mut s.tabs), s.loose.take(), s.file.take().or_else(|| s.pending_file.take()));
        if let Some(old) = s.chat.clone().filter(|_| !open.0.is_empty() || open.2.is_some()) { s.kept.insert(old, open); }
        if let Some((tabs, loose, active)) = chat.as_ref().and_then(|c| s.kept.remove(c)) {
            (s.tabs, s.loose, s.pending_file) = (tabs, loose, active);
        } else {
            s.pending_file = None;
        }
        s.viewer = Viewer::Loading;
        (s.chat, s.all) = (chat, Rc::new(all));
        return;
    }
    // A new result is only listed: nothing opens by itself, and what the user is looking at stays.
    if *s.all != all { s.all = Rc::new(all); }
    // What the user attached or a citation opened is no result of the conversation: it does not leave because there is none.
    if s.all.is_empty() && !s.held && room.side == Some(Side::File) { room.side = None; }
    follow(room, cx);
}
/// The document that is open follows the turn: the light rests when it writes, and what it cites is marked as it writes it.
fn follow(room: &mut Room, cx: &mut Context<Room>) {
    let Some(chat) = room.chat.clone() else { return };
    let (Viewer::Paper(view), Some(file)) = (&room.parts.outputs.viewer, room.parts.outputs.file.clone()) else { return };
    let view = view.clone();
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let (turn, seen, count) = { let s = &room.parts.outputs; (s.turn.clone(), s.step.clone(), s.cites) };
    let found = room.desk.read(|s| s.live.get(&chat).map(|live| {
        // The tools of Bruh say what they read by themselves; the ones of the client only name the file.
        let step = live.steps.last().filter(|p| p.running && !p.tool.starts_with("doc_") && !name.is_empty() && p.detail.contains(&name)).map(|p| p.id.clone());
        let n = live.draft.matches("](file://").count();
        (live.turn.clone(), step, live.draft.len(), n, (live.turn != turn || n != count).then(|| live.draft.clone()))
    }));
    let s = &mut room.parts.outputs;
    let Some((turn, step, written, n, draft)) = found else { if !s.turn.is_empty() { s.turn.clear(); view.update(cx, |v, cx| v.rest(cx)); } return };
    if s.turn != turn { (s.turn, s.step, s.cites, s.written) = (turn, String::new(), 0, written); view.update(cx, |v, cx| v.turn(cx)); }
    if let Some(step) = step.filter(|p| *p != seen) { (s.step, s.written) = (step, written); view.update(cx, |v, cx| v.read(reading::Asked::Somewhere, cx)); }
    else if written != s.written { s.written = written; if view.read(cx).live.on() { view.update(cx, |v, cx| v.rest(cx)); } }
    let Some(draft) = draft.filter(|_| n > s.cites) else { return };
    let new: Vec<find::Target> = draft.split("](").skip(1).filter(|p| p.starts_with("file://")).skip(s.cites).filter_map(|p| find::place(p.split_once(')')?.0)).filter(|(at, _)| same(at, &file)).map(|(_, t)| t).collect();
    // A link half written is read again when it closes.
    if draft.rfind("](file://").is_some_and(|at| draft[at..].contains(')')) { s.cites = n; for target in new { view.update(cx, |v, cx| v.cite(target, cx)); } }
}
fn same(a: &Path, b: &Path) -> bool { a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b) }
/// A tool is reading a document for that conversation: if it is the one in front, it is seen there.
pub fn read(room: &mut Room, chat: &str, path: &Path, asked: reading::Asked, cx: &mut Context<Room>) {
    if room.chat.as_deref() != Some(chat) { return; }
    follow(room, cx);
    let s = &room.parts.outputs;
    if !s.file.as_ref().is_some_and(|f| same(f, path)) { return; }
    if let Viewer::Paper(view) = &s.viewer { view.update(cx, |v, cx| v.read(asked, cx)); }
}
/// A tool proposed cells for that book: if it is open, they are seen in it, and its card says so. It does not open by itself.
pub fn filled(room: &mut Room, path: &Path, cx: &mut Context<Room>) {
    proposed::changed(Path::new(&room.desk.home), cx);
    if let (Some(file), Viewer::Book(view)) = (&room.parts.outputs.file, &room.parts.outputs.viewer) && same(file, path) { view.update(cx, |v, cx| v.reload(false, cx)); }
}
/// Nothing over the window: it only keeps the live page and the links in step with it.
pub fn over(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    live::sync(room, cx);
    let roomy = room.parts.stage.roomy();
    if let Some(here) = cx.try_global::<Beside>() { here.roomy.store(roomy, Ordering::Relaxed); }
    None
}
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "outputs" { return false; }
    let (verb, more) = rest.split_once(' ').unwrap_or((rest, ""));
    match verb {
        "show" => if let Some(o) = room.parts.outputs.all.get(more.parse().unwrap_or(0)).cloned() { show(room, o, cx) },
        // The page that is going, as the system draws it: `outputs photo /x.png`; and how it is seen: `outputs way both`.
        "photo" => live::photo(room, more.to_owned()),
        "way" => { room.parts.outputs.way = match more { "code" => live::Way::Code, "both" => live::Way::Both, _ => live::Way::Page }; cx.notify() }
        "file" => { let (path, target) = find::place(more).unwrap_or((more.into(), Default::default())); open_at(room, path, target, cx) }
        // Cells for a book, as a model proposes them: `outputs fill /x.xlsx|{"cells":[…]}`; then `outputs apply`, `outputs undo` or `outputs drop`.
        "fill" => if let Some((path, asked)) = more.split_once('|') {
            let home = PathBuf::from(&room.desk.home);
            match serde_json::from_str(asked).map_err(|e| e.to_string()).and_then(|asked| bruh_papers::propose::offer(&home, Path::new(path), &asked)) { Ok(said) => eprintln!("{said}"), Err(why) => eprintln!("no: {why}") }
            if let Some(chat) = room.chat.clone() { room.desk.edit(&chat, |c| if let Some(i) = c.items.iter_mut().rev().find(|i| !i.mine) { i.steps.push(bruh_core::model::Step { id: bruh_core::model::id(), tool: bruh_papers::propose::NAME.into(), title: "Propuso cambios en una hoja".into(), detail: path.into(), ..Default::default() }); }); }
            filled(room, Path::new(path), cx);
            room.remeasure();
        },
        "apply" | "undo" | "drop" => if let Viewer::Book(view) = &room.parts.outputs.viewer { view.update(cx, |v, cx| v.order(verb, cx)) },
        // The menu of a link of an answer: `outputs enlace /ruta` or an address.
        "enlace" => { let file = Path::new(more).is_absolute().then(|| PathBuf::from(more)); link_menu(more.to_owned(), file, point(px(520.0), px(360.0)), window, cx) }
        _ => eprintln!("salidas: {:?}, lado {:?}", room.parts.outputs.all, room.side.map(crate::sides::kind)),
    }
    true
}

/// Whether what is open is a page that runs.
pub fn going(room: &Room) -> bool { matches!(room.parts.outputs.viewer, Viewer::Live(_)) }
/// The conversation changed because of what is beside it: the panel stays.
pub fn stay(room: &mut Room) { room.parts.outputs.chat = room.chat.clone(); }

pub fn show(room: &mut Room, output: Output, cx: &mut Context<Room>) {
    room.parts.outputs.held = false;
    match output {
        Output::File(path) => bring(room, path, Default::default(), cx),
        Output::Changes(item) => crate::review::open(room, Some(item), None, cx),
    }
}
/// Whether the active conversation has a remembered file tab ready to restore in `Side::File`.
pub fn has_file(room: &Room) -> bool {
    let s = &room.parts.outputs;
    s.file.is_some() || s.pending_file.is_some() || !s.tabs.is_empty()
}
/// Restores the remembered file for the active conversation into `Side::File`.
pub fn restore_file(room: &mut Room, cx: &mut Context<Room>) -> bool {
    let path = {
        let s = &mut room.parts.outputs;
        s.pending_file.take().or_else(|| s.file.clone()).or_else(|| s.tabs.first().cloned())
    };
    let Some(path) = path else { return false };
    bring(room, path, Default::default(), cx);
    true
}
/// The newest result, if the conversation has any.
pub fn first(room: &mut Room, cx: &mut Context<Room>) -> bool {
    let Some(first) = room.parts.outputs.all.first().cloned() else { return false };
    show(room, first, cx);
    true
}
/// The button of the panel: it shuts it, or opens it on the newest result.
pub fn toggle(room: &mut Room, cx: &mut Context<Room>) {
    use bruh_system::chime::Chime;
    // With no folder there are no tools to show, only results.
    if room.side.is_none() && room.parts.outputs.all.is_empty() && crate::sides::loose(room) { return; }
    room.body.chimes.play(if room.side.is_some() { Chime::Fold } else { Chime::Unfold });
    if room.side.is_some() { room.side = None; return cx.notify(); }
    // What was made is of the conversation behind: of an agent, what it has under way.
    if room.parts.sides.agent.is_some() { let side = room.panel_of_agent(Some(Side::Home)); room.side = side; return cx.notify(); }
    if !first(room, cx) { room.turn_to(Side::Home, cx) }
}
/// Puts a file beside the chat and reads it away from the window.
#[cfg(feature = "puppet")]
pub fn open(room: &mut Room, path: PathBuf, cx: &mut Context<Room>) { open_at(room, path, Default::default(), cx) }
/// The user asked for it: it stays until they put it away.
pub fn open_at(room: &mut Room, path: PathBuf, target: find::Target, cx: &mut Context<Room>) { room.parts.outputs.held = true; bring(room, path, target, cx) }
fn bring(room: &mut Room, path: PathBuf, target: find::Target, cx: &mut Context<Room>) {
    room.side = Some(Side::File);
    cx.notify();
    let s = &mut room.parts.outputs;
    let held = s.held;
    seat(&mut s.tabs, &mut s.loose, &path, held);
    if s.file.as_ref() == Some(&path) && !matches!(s.viewer, Viewer::Missing | Viewer::Broken(_)) {
        if let Viewer::Live(page) = &mut s.viewer { if page.aim(&target, cx) { s.way = live::Way::Both; } return; }
        return match &s.viewer { Viewer::Paper(v) => v.update(cx, |v, cx| v.aim(target, cx)), Viewer::Book(v) => v.update(cx, |v, cx| v.aim(target, cx)), Viewer::Document(r) => r.update(cx, |r, cx| { r.aim(&target.find, cx); r.line(target.line, cx) }), _ => {} };
    }
    (s.file, s.viewer) = (Some(path.clone()), Viewer::Loading);
    s.scroll = Default::default();
    s.token += 1;
    let token = s.token;
    let cache = room.desk.home.join("vistas");
    cx.spawn(async move |this, cx| {
        enum Found { Missing, Broken(String), Paper(std::sync::Arc<bruh_papers::pdf::Paper>), Book(Box<bruh_papers::sheet::Book>), Live, Document, Sheet(Sheet), Other(Option<PathBuf>, bool) }
        let at = path.clone();
        let found = cx.background_executor().spawn(async move {
            if !at.exists() { Found::Missing }
            else if let Some(kind) = bruh_papers::kind(&at).filter(|_| find::paged(&at)) {
                match kind {
                    bruh_papers::Kind::Pdf => bruh_papers::pdf::Paper::open(&at).map(|p| Found::Paper(p.into())),
                    _ => bruh_papers::sheet::Book::open(&at).map(|b| Found::Book(b.into())),
                }.unwrap_or_else(Found::Broken)
            }
            else if live::is(&at) { Found::Live }
            else if document::readable(&at) { Found::Document }
            else if outputs::is_sheet(&at) {
                let (rows, more) = outputs::read_sheet(&at);
                let widths = outputs::widths(&rows);
                Found::Sheet(Sheet { rows, widths, more })
            } else {
                let runs = files::runs(&at);
                // A GIF is shown as it is: its thumbnail would not move.
                Found::Other((!runs).then(|| if at.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif")) { Some(at.clone()) } else { view::thumbnail(&at, &cache) }).flatten(), runs)
            }
        }).await;
        let _ = this.update(cx, |room, cx| {
            if room.parts.outputs.token != token { return; }
            room.parts.outputs.viewer = match found {
                Found::Missing => Viewer::Missing,
                Found::Broken(why) => Viewer::Broken(why),
                Found::Paper(paper) => Viewer::Paper(cx.new(|cx| paper::PaperView::new(paper, path, target, cx))),
                Found::Book(book) => Viewer::Book(cx.new(|cx| book::BookView::new(*book, Path::new(&room.desk.home).into(), path, target, cx))),
                Found::Live => { let mut page = live::Live::new(path, cx); if page.aim(&target, cx) { room.parts.outputs.way = live::Way::Both; } Viewer::Live(Box::new(page)) }
                Found::Document => Viewer::Document(cx.new(|cx| { let mut r = Reader::bare(path, cx); r.aim(&target.find, cx); r.line(target.line, cx); r })),
                Found::Sheet(sheet) => Viewer::Sheet(Rc::new(sheet)),
                Found::Other(thumb, runs) => Viewer::Other { thumb, runs },
            };
            cx.notify();
        });
    }).detach();
}

/// The files that are open, each one a tab as in an editor, and the changes apart from them, at the left of all. What else the
/// conversation made waits in the list at the end: it does not fill the row.
pub fn strip(room: &mut Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let side = room.side.filter(|s| matches!(s, Side::File | Side::Changes))?;
    let s = &room.parts.outputs;
    let tabs = s.tabs.clone();
    let more: Vec<PathBuf> = s.all.iter().filter_map(|o| match o { Output::File(p) if !tabs.contains(p) => Some(p.clone()), _ => None }).collect();
    if tabs.is_empty() && more.is_empty() { return None; }
    let l = Look::of(cx);
    let changed = side == Side::Changes || s.all.iter().any(|o| matches!(o, Output::Changes(_)));
    let now = (side == Side::File).then(|| s.file.clone()).flatten();
    let at = now.as_ref().and_then(|p| tabs.iter().position(|t| t == p));
    if room.parts.outputs.at != at { room.parts.outputs.at = at; if at.is_some() { room.parts.outputs.wants.set(at); } }
    let ground = move |d: Stateful<Div>, on: bool| d.h(px(28.0)).flex_none().flex().items_center().gap(px(6.0)).rounded(px(8.0)).cursor_pointer().text_size(px(12.0)).whitespace_nowrap()
        .map(|d| if on { d.bg(l.ink.opacity(0.09)).font_weight(FontWeight::MEDIUM) } else { d.text_color(l.soft).hover(move |s| s.bg(l.ink.opacity(0.05))) });
    let changes = changed.then(|| {
        let on = side == Side::Changes;
        crate::feel::stir("changes-tab", ground(div().id("changes-tab"), on).px(px(9.0)).child(glyph("diff", 14.0, if on { l.ink } else { l.soft })).child(t!("Cambios"))
            .on_click(cx.listener(|room, _, _, cx| back_to_changes(room, cx))))
    });
    let gap = (changed && !tabs.is_empty()).then(|| div().w(px(1.0)).h(px(16.0)).flex_none().bg(l.ink.opacity(0.1)));
    let files = tabs.into_iter().enumerate().map(|(n, path)| {
        let on = Some(n) == at;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let group = SharedString::from(format!("tab {n}"));
        let (go, shut, middle, asked) = (path.clone(), path.clone(), path.clone(), path.clone());
        let cross = crate::feel::stir(("tab-x", n), div().id(("tab-x", n)).size(px(16.0)).flex_none().flex().items_center().justify_center().rounded(px(5.0)).hover(move |s| s.bg(l.ink.opacity(0.12)))
            .when(!on, |d| d.opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0))).child(glyph("x", 12.0, l.soft))
            .on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); shut_tab(room, &shut, cx) })));
        crate::feel::stir(("tab", n), ground(div().id(("tab", n)), on).group(group).max_w(px(190.0)).pl(px(8.0)).pr(px(5.0))
            .child(files::mark(&path, 16.0, cx)).child(div().min_w_0().truncate().child(name)).child(cross)
            .says(path.to_string_lossy().into_owned(), "")
            .on_click(cx.listener(move |room, _, _, cx| open_at(room, go.clone(), Default::default(), cx)))
            .on_mouse_down(MouseButton::Middle, cx.listener(move |room, _, _, cx| shut_tab(room, &middle, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |_, e: &MouseDownEvent, window, cx| {
                let (a, b, keep, me, all) = (asked.clone(), asked.clone(), asked.clone(), cx.weak_entity(), cx.weak_entity());
                let entries = vec![Entry::row(t!("Abrir en su app"), move |_, cx| files::open(&a, cx)).icon("external-link"), Entry::row(files::folder_tip(), move |_, cx| cx.reveal_path(&b)).icon("folder-open"), Entry::line(),
                    Entry::row(t!("Cerrar las demás"), move |_, cx| { let _ = me.update(cx, |room, cx| { room.parts.outputs.tabs.retain(|t| *t == keep); open_at(room, keep.clone(), Default::default(), cx) }); }).icon("x"),
                    Entry::row(t!("Cerrar todas"), move |_, cx| { let _ = all.update(cx, |room, cx| { room.parts.outputs.tabs.clear(); leave(room, cx) }); }).icon("x")];
                menu::open(entries, Bounds::new(e.position, size(px(1.0), px(1.0))), true, window, cx);
            }))).into_any_element()
    }).collect::<Vec<_>>();
    let rest = (!more.is_empty()).then(|| {
        let count = more.len();
        ground(div().id("more-results"), false).px(px(8.0)).child(glyph("doc.richtext", 14.0, l.soft)).child(count.to_string()).child(glyph("chevron-down", 10.0, l.soft))
            .says(t!("Más resultados"), "")
            .on_click(cx.listener(move |_, e: &ClickEvent, window, cx| {
                let entries = more.iter().map(|path| {
                    let (me, path) = (cx.weak_entity(), path.clone());
                    Entry::row(path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), move |_, cx| { let _ = me.update(cx, |room, cx| open_at(room, path.clone(), Default::default(), cx)); }).icon("file-text")
                }).collect();
                menu::open(entries, Bounds::new(e.position(), size(px(1.0), px(1.0))), true, window, cx);
            }))
    });
    Some(div().h(px(32.0)).flex_none().flex().items_center().gap(px(5.0)).px(px(12.0)).children(changes).children(gap)
        .child(crate::frost::fade_sides(div().id("strip").size_full().flex().items_center().gap(px(3.0)).overflow_x_scroll().track_scroll(&room.parts.outputs.strip).children(files), room.parts.outputs.strip.clone()).flex_1().min_w_0().h_full().child(crate::frost::reveal(room.parts.outputs.strip.clone(), room.parts.outputs.wants.clone())))
        .children(rest).into_any_element())
}
/// The changes that were being looked at, or the newest ones, or the project as it is.
fn back_to_changes(room: &mut Room, cx: &mut Context<Room>) {
    if room.side == Some(Side::Changes) { return; }
    let all = room.parts.outputs.all.clone();
    let seen = crate::review::answer(room).filter(|id| all.contains(&Output::Changes(id.clone())));
    match seen.or_else(|| all.iter().find_map(|o| match o { Output::Changes(id) => Some(id.clone()), _ => None })) {
        Some(id) => crate::review::open(room, Some(id), None, cx),
        None => crate::review::open_project(room, cx),
    }
}
fn shut_tab(room: &mut Room, path: &Path, cx: &mut Context<Room>) {
    let s = &mut room.parts.outputs;
    let Some(at) = s.tabs.iter().position(|t| t == path) else { return };
    s.tabs.remove(at);
    if room.side == Some(Side::File) && s.file.as_deref() == Some(path) { return leave_to(room, at, cx); }
    cx.notify();
}
/// The one that was in front is gone: its neighbour comes, or what is left beside the chat.
fn leave_to(room: &mut Room, at: usize, cx: &mut Context<Room>) {
    let s = &room.parts.outputs;
    match s.tabs.get(at).or(s.tabs.last()).cloned() { Some(next) => open_at(room, next, Default::default(), cx), None => leave(room, cx) }
}
fn leave(room: &mut Room, cx: &mut Context<Room>) {
    let s = &mut room.parts.outputs;
    (s.file, s.viewer, s.held, s.loose) = (None, Viewer::Loading, false, None);
    if s.all.iter().any(|o| matches!(o, Output::Changes(_))) { back_to_changes(room, cx) } else { room.side = None; }
    cx.notify();
}
impl State {
    /// The files at hand in the open conversation: the tabs and what it made.
    pub fn files(&self) -> Vec<PathBuf> {
        let mut all = self.tabs.clone();
        for o in self.all.iter() { if let Output::File(p) = o { if !all.contains(p) { all.push(p.clone()); } } }
        all
    }
}
/// A file that opens takes a tab. What came by itself gives its place to the next that does: only what the user asked for stays.
fn seat(tabs: &mut Vec<PathBuf>, loose: &mut Option<PathBuf>, path: &Path, held: bool) {
    if tabs.iter().any(|t| t == path) { if held && loose.as_deref() == Some(path) { *loose = None; } return; }
    let old = loose.take().and_then(|p| tabs.iter().position(|t| *t == p));
    match old.filter(|_| !held) { Some(at) => tabs[at] = path.to_owned(), None => tabs.push(path.to_owned()) }
    if !held { *loose = Some(path.to_owned()); }
}

#[cfg(test)]
mod tests {
    use super::seat;
    use std::path::{Path, PathBuf};
    #[test]
    fn what_the_user_opens_stays_and_what_comes_alone_is_replaced() {
        let (mut tabs, mut loose) = (vec![], None);
        let names = |t: &Vec<PathBuf>| t.iter().map(|p| p.to_string_lossy().into_owned()).collect::<String>();
        for (path, held) in [("a", false), ("b", false), ("c", true), ("d", false)] { seat(&mut tabs, &mut loose, Path::new(path), held); }
        // «b» took the place of «a»; opening «c» by hand let «b» stay where it was.
        assert_eq!((names(&tabs), loose.clone()), ("bcd".into(), Some("d".into())));
        // Touching one that came alone keeps it.
        seat(&mut tabs, &mut loose, Path::new("d"), true);
        seat(&mut tabs, &mut loose, Path::new("e"), false);
        assert_eq!(names(&tabs), "bcde");
    }
}
