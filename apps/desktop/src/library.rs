//! The documents of the project beside the chat: which there are, how much of them is read and a search in all of them that opens
//! each place. Finding them, reading them and looking in them is of `bruh_papers::library`; here it is only shown.
use crate::{look::*, outputs::find, room::{Room, Side}, sides::action};
use bruh_papers::{Kind, library::{Doc, Eye, Found, Library, Place, Progress, Spot, State as How}, pdf};
use futures::StreamExt;
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};
use std::{ops::Range, path::PathBuf, rc::Rc, sync::Arc, time::Duration};

const DOC: f32 = 46.0;
const HIT: f32 = 34.0;
/// The letters that are left before what was looked for: with them it is in sight in the narrowest panel.
const BEFORE: usize = 18;
/// The most places that are shown at once.
const MOST: usize = 400;

#[derive(Default)]
pub struct State {
    /// Its folder is kept apart: it is known before the library is read from the disk.
    folder: Option<PathBuf>, lib: Option<Arc<Library>>,
    docs: Rc<Vec<Doc>>, progress: Progress, cut: bool,
    field: Option<(Entity<InputState>, Subscription)>, said: String, found: Option<Rc<Found>>, turn: u64, list: UniformListScrollHandle,
    /// It was asked to look at what changed, since it was opened.
    fresh: bool,
}
/// A row of what was found: a document, or a place of it.
#[derive(Clone, Copy)]
enum Row { Doc(usize), Place(usize, usize) }

/// The eyes of the system, to read the pages that are only a picture.
struct Sight(Arc<dyn bruh_hands::Platform>);
impl Eye for Sight {
    fn read(&self, p: &pdf::Picture) -> Option<String> {
        // The system wants its colours the other way round.
        let bytes: Vec<u8> = p.rgba.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0], c[3]]).collect();
        let picture = bruh_hands::platform::Picture { width: p.width as usize, height: p.height as usize, bytes };
        // What is said here is kept, and the first time, while the system prepares what it reads with, it may see nothing.
        self.0.lines(&picture).filter(|lines| !lines.is_empty()).or_else(|| self.0.lines(&picture)).map(|lines| lines.join("\n"))
    }
}

/// The folder whose documents are seen: the one of the project in front.
fn folder(room: &Room) -> Option<PathBuf> { room.front().map(|c| c.copy.as_ref().map(|k| k.root.clone()).or_else(|| c.project.clone())).unwrap_or_else(|| room.new.folder()).map(PathBuf::from) }
/// Another conversation comes to the front: the documents are of the project, but what was looked for in them was of the one before.
pub fn turn(room: &mut Room) {
    let s = &mut room.parts.library;
    (s.field, s.said, s.found, s.turn) = (None, String::new(), None, s.turn + 1);
}
/// The library of what is in front, without reading anything of it that was not read: it is taken from the disk once for each folder.
pub fn follow(room: &mut Room, cx: &mut Context<Room>) {
    let folder = folder(room);
    let s = &mut room.parts.library;
    if s.folder == folder { return; }
    if let Some(old) = &s.lib { old.stop(); }
    let (field, list) = (s.field.take(), s.list.clone());
    // What was looked for in the other folder says nothing of this one.
    *s = State { folder: folder.clone(), field, list, turn: s.turn + 1, ..State::default() };
    let Some(folder) = folder else { return };
    let home = PathBuf::from(&room.desk.home);
    cx.spawn(async move |this, cx| {
        let at = folder.clone();
        let lib = cx.background_executor().spawn(async move { Library::open(&home, &at) }).await;
        let _ = this.update(cx, |room, cx| {
            if room.parts.library.folder.as_ref() != Some(&folder) { return; }
            room.parts.library.lib = Some(lib);
            learn(room, cx);
        });
    }).detach();
}
/// How many documents there are, when it is known.
pub fn count(room: &Room) -> usize { room.parts.library.docs.len() }
fn learn(room: &mut Room, cx: &mut Context<Room>) {
    let s = &mut room.parts.library;
    let Some(lib) = &s.lib else { return };
    (s.docs, s.progress, s.cut) = (Rc::new(lib.documents()), lib.progress(), lib.reach().cut);
    // What has just been read may say it too.
    if !s.said.is_empty() { look(room, 0, cx); }
    cx.notify();
}
/// Looks at what is new or has changed. It goes on by itself, and tells as it reads.
fn refresh(room: &mut Room, cx: &mut Context<Room>) {
    let s = &mut room.parts.library;
    let Some(lib) = s.lib.clone() else { return };
    s.fresh = true;
    let (tell, mut news) = futures::channel::mpsc::unbounded::<()>();
    lib.refresh(Some(Arc::new(Sight(bruh_hands::platform()))), move || { let _ = tell.unbounded_send(()); });
    let folder = s.folder.clone();
    // It ends when another one takes its place: the library lets go of who was listening.
    cx.spawn(async move |this, cx| while news.next().await.is_some() {
        if this.update(cx, |room, cx| if room.parts.library.folder == folder { learn(room, cx); }).is_err() { break; }
    }).detach();
    learn(room, cx);
}
pub fn open(room: &mut Room, cx: &mut Context<Room>) {
    room.parts.library.fresh = false;
    room.side = Some(Side::Library);
    cx.notify();
}
fn look(room: &mut Room, wait: u64, cx: &mut Context<Room>) {
    let s = &mut room.parts.library;
    s.turn += 1;
    let (turn, what) = (s.turn, s.said.clone());
    let Some(lib) = s.lib.clone().filter(|_| !what.is_empty()) else { s.found = None; return cx.notify() };
    cx.spawn(async move |this, cx| {
        if wait > 0 { cx.background_executor().timer(Duration::from_millis(wait)).await; }
        if this.update(cx, |room, _| room.parts.library.turn != turn).unwrap_or(true) { return; }
        let found = cx.background_executor().spawn(async move { lib.search(&what, MOST) }).await;
        let _ = this.update(cx, |room, cx| { let s = &mut room.parts.library; if s.turn == turn { s.found = Some(Rc::new(found)); cx.notify(); } });
    }).detach();
}

/// What a document has, or why it cannot be looked in.
fn state(doc: &Doc) -> String {
    let many = |n: usize| match (doc.kind, n) {
        (Kind::Pdf, 1) => t!("1 página").to_owned(), (Kind::Pdf, n) => tf!("{} páginas", n),
        (Kind::Sheet, 1) => t!("1 hoja").to_owned(), (Kind::Sheet, n) => tf!("{} hojas", n),
        (Kind::Slides, 1) => t!("1 diapositiva").to_owned(), (Kind::Slides, n) => tf!("{} diapositivas", n),
        _ => String::new(),
    };
    match &doc.state {
        How::Waiting => t!("En espera").into(),
        How::Reading { total: 0, .. } => t!("Leyendo").into(),
        How::Reading { done, total } => tf!("Leyendo, {done} de {total}", done = done, total = total),
        How::Ready { parts, blank: 0, .. } => many(*parts),
        How::Ready { parts, blank, .. } => tf!("{pages}, {blank} sin texto", pages = many(*parts), blank = blank),
        How::Seen { parts, .. } => tf!("{pages}, leídas de su imagen", pages = many(*parts)),
        How::Scanned { .. } => t!("Escaneado, sin texto").into(),
        How::Locked => t!("Tiene contraseña").into(),
        How::Empty => t!("Sin texto").into(),
        How::Broken(why) => why.clone(),
        How::Big => t!("Demasiado grande para leerlo aquí").into(),
        How::Away => t!("En la nube, sin descargar").into(),
    }
}
fn place(p: &Place) -> String {
    match &p.spot {
        Spot::Page(n) => tf!("p. {p}", p = n), Spot::Cell { tab, cell, .. } => format!("{tab}!{cell}"), Spot::Slide(n) => tf!("diap. {}", n),
        Spot::Part { section: Some(s), .. } => s.clone(), Spot::Part { part, .. } => tf!("parte {}", part),
    }
}
fn show(room: &mut Room, url: &str, cx: &mut Context<Room>) { if let Some((path, target)) = find::place(url) { crate::outputs::open_at(room, path, target, cx); } }

pub fn page(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    follow(room, cx);
    if room.parts.library.lib.is_some() && !room.parts.library.fresh { refresh(room, cx); }
    let l = Look::of(cx);
    if room.parts.library.folder.is_none() { return EmptyState::new("files", t!("Sin proyecto")).note(t!("Elige una carpeta para la conversación y aquí verás sus documentos.")).art(crate::scenery::cloth::Sign::page("files")).page().into_any_element(); }
    if room.parts.library.field.is_none() {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar en los documentos")));
        let sub = cx.subscribe_in(&field, window, |room: &mut Room, field, e: &InputEvent, _, cx| if let InputEvent::Change = e {
            let said = field.read(cx).value().trim().to_owned();
            if room.parts.library.said == said { return; }
            room.parts.library.said = said;
            look(room, 120, cx);
        });
        room.parts.library.field = Some((field, sub));
    }
    let s = &room.parts.library;
    let field = s.field.as_ref().expect("made above").0.clone();
    let (docs, found, p, asked) = (s.docs.clone(), s.found.clone(), s.progress, !s.said.is_empty());
    let search = div().flex_none().px(px(12.0)).pt(px(2.0)).child(SearchField::new(&field, cx).h(px(34.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.055)).clearable("library-unsearch").escapes());
    let words = match &found {
        Some(f) if asked => {
            let mut words = if f.total == 0 { String::new() } else { format!("{} · {}", if f.total == 1 { t!("1 resultado").to_owned() } else { tf!("{} resultados", f.total) }, if f.docs == 1 { t!("1 documento").to_owned() } else { tf!("{} documentos", f.docs) }) };
            if f.unread > 0 { words += &format!("{}{}", if words.is_empty() { "" } else { " · " }, tf!("faltan {} por leer", f.unread)); }
            words
        }
        _ if p.working && p.total > 0 && p.left > 0 => tf!("Leyendo, {done} de {total} documentos", done = p.done, total = p.total),
        _ if p.working && docs.is_empty() => t!("Buscando documentos").into(),
        _ if docs.is_empty() => String::new(),
        _ if docs.len() == 1 => t!("1 documento").into(),
        _ => format!("{}{}", tf!("{} documentos", docs.len()), if s.cut { format!(" · {}", t!("hay más de los que se leen")) } else { String::new() }),
    };
    let head = div().flex_none().h(px(30.0)).pl(px(16.0)).pr(px(12.0)).flex().items_center().gap(px(7.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft)
        .when(p.working && p.left > 0, |d| d.child(Spinner::new(l.soft))).child(div().flex_1().min_w_0().truncate().child(words))
        .child(action("library-again", "refresh-cw", t!("Volver a mirar la carpeta"), false, cx).size(px(26.0)).on_click(cx.listener(|room, _, _, cx| refresh(room, cx))));
    let body = if let Some(found) = found.filter(|_| asked) {
        if found.groups.is_empty() { EmptyState::new("search", t!("Sin resultados")).note(t!("Prueba con menos palabras o con otra forma de decirlo.")).art(crate::scenery::cloth::Sign::small("search")).into_any_element() } else { hits(room, found, cx) }
    } else if docs.is_empty() {
        if p.working || room.parts.library.lib.is_none() { div().into_any_element() } else { EmptyState::new("files", t!("No hay documentos en esta carpeta")).note(t!("Aquí salen los PDF, hojas de cálculo, Word, presentaciones, libros y textos.")).art(crate::scenery::cloth::Sign::small("files")).into_any_element() }
    } else { list(room, docs, cx) };
    div().size_full().flex().flex_col().text_color(l.ink).child(search).child(head).child(div().flex_1().min_h_0().flex().flex_col().child(body)).into_any_element()
}
fn list(room: &Room, docs: Rc<Vec<Doc>>, cx: &mut Context<Room>) -> AnyElement {
    let root = room.parts.library.folder.clone().unwrap_or_default();
    uniform_list("library-docs", docs.len(), cx.processor(move |_, range: Range<usize>, _, cx| {
        let l = Look::of(cx);
        range.map(|n| {
            let (doc, path) = (&docs[n], docs[n].path.clone());
            let inside = doc.path.parent().and_then(|p| p.strip_prefix(&root).ok()).map(|p| p.display().to_string()).unwrap_or_default();
            let under = [state(doc), inside].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" · ");
            let lost = !matches!(doc.state, How::Ready { .. } | How::Seen { .. } | How::Reading { .. } | How::Waiting);
            div().w_full().h(px(DOC)).px(px(8.0)).child(crate::feel::stir(SharedString::from(format!("doc {n}")), div().id(("doc", n)).size_full().px(px(8.0)).flex().items_center().gap(px(10.0)).rounded(crate::look::corner::ROW).cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.06)))
                .child(crate::cards::files::mark(&doc.path, 22.0, cx))
                .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
                    .child(div().truncate().text_size(px(13.0)).line_height(px(17.0)).when(lost, |d| d.text_color(l.ink.opacity(0.7))).child(doc.name.clone()))
                    .when(!under.is_empty(), |d| d.child(div().truncate().text_size(px(11.0)).line_height(px(14.0)).text_color(l.soft).child(under))))
                .on_click(cx.listener(move |room, _, _, cx| crate::outputs::open_at(room, path.clone(), Default::default(), cx))))).into_any_element()
        }).collect::<Vec<_>>()
    })).track_scroll(&room.parts.library.list).flex_1().into_any_element()
}
/// What is around a place, begun later when what was looked for would be out of sight at the end of the line.
fn near(around: &str, marks: &[Range<usize>]) -> (String, Vec<Range<usize>>) {
    let marks = marks.iter().filter(|r| r.end <= around.len() && around.is_char_boundary(r.start) && around.is_char_boundary(r.end));
    let first = marks.clone().map(|r| r.start).min().unwrap_or(0);
    if around[..first].chars().count() <= BEFORE { return (around.to_owned(), marks.cloned().collect()); }
    let from = around[..first].char_indices().rev().nth(BEFORE - 1).map_or(0, |c| c.0);
    // Never from the middle of a word.
    let from = around[from..first].find(' ').map_or(first, |n| from + n + 1);
    let shift = |n: usize| n - from + "…".len();
    (format!("…{}", &around[from..]), marks.map(|r| shift(r.start)..shift(r.end)).collect())
}
fn hits(room: &Room, found: Rc<Found>, cx: &mut Context<Room>) -> AnyElement {
    let rows: Rc<Vec<Row>> = Rc::new(found.groups.iter().enumerate().flat_map(|(g, group)| std::iter::once(Row::Doc(g)).chain((0..group.places.len()).map(move |n| Row::Place(g, n)))).collect());
    uniform_list("library-hits", rows.len(), cx.processor(move |_, range: Range<usize>, _, cx| {
        let l = Look::of(cx);
        range.map(|n| {
            let line = || div().id(("found", n)).size_full().px(px(8.0)).flex().items_center().gap(px(9.0)).rounded(crate::look::corner::ROW).cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.07)));
            let what = match rows[n] {
                Row::Doc(g) => {
                    let (group, path) = (&found.groups[g], found.groups[g].path.clone());
                    line().child(crate::cards::files::mark(&group.path, 18.0, cx)).child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(group.name.clone()))
                        .when(group.total > 0, |d| d.child(div().flex_none().text_size(px(11.0)).text_color(l.soft).child(group.total.to_string())))
                        .on_click(cx.listener(move |room, _, _, cx| crate::outputs::open_at(room, path.clone(), Default::default(), cx)))
                }
                Row::Place(g, n) => {
                    let p = &found.groups[g].places[n];
                    let url = p.url.clone();
                    let (said, marks) = near(&p.around, &p.marks);
                    let marks: Vec<(Range<usize>, HighlightStyle)> = marks.into_iter().map(|r| (r, HighlightStyle { font_weight: Some(FontWeight::BOLD), background_color: Some(find::marker(false)), ..Default::default() })).collect();
                    line().pl(px(35.0)).child(div().flex_none().max_w(px(110.0)).truncate().text_size(px(11.0)).line_height(px(15.0)).text_color(l.soft).child(place(p)))
                        .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).line_height(px(16.0)).child(StyledText::new(said).with_highlights(marks)))
                        .on_click(cx.listener(move |room, _, _, cx| show(room, &url, cx)))
                }
            };
            div().w_full().h(px(HIT)).px(px(8.0)).child(what).into_any_element()
        }).collect::<Vec<_>>()
    })).track_scroll(&room.parts.library.list).flex_1().into_any_element()
}

/// `library open`, `library find palabras`.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "library" { return false; }
    match rest.split_once(' ') { Some(("find", words)) => if let Some((field, _)) = &room.parts.library.field { field.clone().update(cx, |f, cx| f.set_value(words.to_owned(), window, cx)); room.parts.library.said = words.into(); look(room, 0, cx); }, _ => open(room, cx) }
    true
}

#[cfg(test)]
mod tests {
    use super::near;
    #[test]
    fn what_was_looked_for_is_near_the_start() {
        let long = "El total ingresado en diciembre fue de 37.840 euros";
        let at = long.find("37.840").unwrap();
        let (said, marks) = near(long, &[at..at + 6]);
        assert_eq!((said.as_str(), &said[marks[0].clone()]), ("…diciembre fue de 37.840 euros", "37.840"));
        // One long word before it, and one that is already in sight.
        let (said, marks) = near("aaaaaaaaaaaaaaaaaaaaaaaaaaañ37", &[29..31]);
        assert_eq!((said.as_str(), &said[marks[0].clone()]), ("…37", "37"));
        assert_eq!(near("renta: 3 %", &[0..5]), ("renta: 3 %".into(), vec![0..5]));
        assert_eq!(near("año", &[2..9]), ("año".into(), vec![]));
    }
}
