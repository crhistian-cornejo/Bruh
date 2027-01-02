//! What an answer can carry: code, tables, charts, files, pictures, sound and video. An answer is split into blocks once and kept
//! as a view of its own, with what each block remembers (the pointer, what was copied, how far its entrance went).
mod ask;
mod blocks;
mod chart;
mod checked;
pub(crate) mod code;
pub(crate) mod copy;
pub(crate) use code::{Tone, colour, ink, mono};
pub(crate) mod document;
pub(crate) mod files;
mod sources;
mod frame;
mod grain;
mod atlas;
pub(crate) mod compare;
mod diagram;
mod ink;
mod map;
mod media;
mod movie;
mod origin;
#[allow(dead_code)] // Its caller is the menu of models.
mod palette;
mod pareto;
mod pie;
mod places;
mod play;
pub(crate) mod reader;
pub(crate) use reader::grid;
mod results;
mod thumbs;
pub use thumbs::{preview, work};
#[cfg(feature = "puppet")]
mod sample;
mod spec;
mod table;
mod timeline;
mod viewer;
mod weather;

#[allow(unused_imports)]
pub use pareto::{Score, pareto};

use crate::{look::Look, room::Room};
use blocks::Block;
use crate::speech::Prose;
use bruh_core::webs::Web;
use gpui::{prelude::*, *};
use std::{collections::HashMap, hash::{DefaultHasher, Hash, Hasher}, path::PathBuf, time::{Duration, Instant}};

/// The answers already split, by the id of their message, and what lies over the window.
#[derive(Default)]
struct Shelf {
    answers: HashMap<String, Entity<Answer>>,
    over: Option<Over>,
    /// Whether what lies over goes over the small chat.
    card: bool,
    /// For the pictures of a script: the entrance stopped at so many seconds, and the point under an imagined pointer.
    freeze: Option<f32>,
    pick: Option<usize>,
    /// Whose field a question writes into.
    room: Option<WeakEntity<Room>>,
    /// Kept apart from the window, which cannot be read while it draws.
    desk: Option<std::sync::Arc<bruh_core::desk::Desk>>,
}
impl Global for Shelf {}
#[derive(Clone)]
enum Over { Zoom(Entity<viewer::Viewer>), Read(Entity<reader::Reader>), Map(Entity<atlas::Atlas>), Compare(Entity<compare::Compare>), #[allow(dead_code)] Pareto }

pub(crate) use frame::tabular;
fn shelf(cx: &mut App) -> &mut Shelf { cx.default_global::<Shelf>() }
fn frozen(cx: &App) -> Option<f32> { cx.try_global::<Shelf>().and_then(|s| s.freeze) }
fn picked(cx: &App) -> Option<usize> { cx.try_global::<Shelf>().and_then(|s| s.pick) }

/// One finished answer.
pub struct Answer {
    id: String,
    print: u64,
    failed: bool,
    blocks: Vec<Block>,
    /// The words of each block that has them, read once.
    prose: Vec<Option<Prose>>,
    plays: Vec<play::Playable>,
    files: files::Handed,
    sources: Vec<sources::Source>,
    review: checked::State,
    /// The pages looked at to write it, the ones it cites first, and whether their list is open.
    webs: Vec<(Web, usize)>, listed: bool, born: std::time::Instant,
    /// The block that was just copied: its button says so for a moment.
    copied: Option<usize>,
    /// The block whose picture could not be kept, and why.
    trouble: Option<(usize, String)>,
}
impl Answer {
    fn new(id: &str, text: &str, failed: bool, files: &[String], webs: &[Web], foot: bool, cx: &mut Context<Self>) -> Answer {
        let mut answer = Answer { id: id.into(), print: 0, failed, blocks: vec![], prose: vec![], plays: vec![], files: Default::default(), sources: vec![], review: Default::default(), webs: vec![], listed: false, born: std::time::Instant::now(), copied: None, trouble: None };
        answer.fill(text, files, webs, foot, cx);
        answer
    }
    fn fill(&mut self, text: &str, files: &[String], webs: &[Web], foot: bool, cx: &mut Context<Self>) {
        let home = named_in(text, cx);
        self.print = print(text, self.failed, files, webs, &home);
        // A figure whose numbers are still not in the words.
        let filled = shelf(cx).desk.clone().filter(|_| text.contains("\"figure\"")).map(|d| bruh_core::figures::filled(&d.home, text, false));
        let text = filled.as_deref().unwrap_or(text);
        // What came from a database of Bruh Ciencia is a source as any page.
        let own = shelf(cx).desk.as_ref().and_then(|d| crate::bases::behind(&d.home, text, webs));
        let webs = own.as_deref().unwrap_or(webs);
        let text = crate::speech::cites::unlisted(text, webs);
        self.plays = play::found(text, 8);
        self.blocks = blocks::split(&play::tidy(text, &self.plays));
        self.prose = self.blocks.iter().map(|b| if let Block::Text(words) = b { Some(Prose::new(words, webs, home.as_ref())) } else { None }).collect();
        files::load(self, files, cx);
        self.sources = sources::found(text);
        self.review = checked::State::of(text, &self.blocks, &self.review);
        self.webs = if foot { crate::speech::webs::listed(text, webs) } else { vec![] };
    }
    /// The button shows a check for 1,6 s.
    fn flash(&mut self, at: usize, cx: &mut Context<Self>) {
        self.copied = Some(at);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(1600)).await;
            let _ = this.update(cx, |a, cx| if a.copied == Some(at) { a.copied = None; cx.notify(); });
        }).detach();
    }
}
impl Render for Answer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        checked::start(self, cx);
        let l = Look::of(cx);
        let mut column = div().w_full().py(px(2.0)).flex().flex_col().gap(px(6.0)).line_height(px(22.0)).when(self.failed, |d| d.text_color(l.bad));
        for at in 0..self.blocks.len() {
            let copied = self.copied == Some(at);
            let space = if at == 0 { 0.0 } else { self.blocks[at].space() };
            let piece = match &mut self.blocks[at] {
                Block::Text(_) => self.prose[at].as_ref().map(|p| p.draw(&format!("m{}", self.id), at * 10_000, window, cx)).unwrap_or_else(|| div().into_any_element()),
                Block::Code(code) => code::block(at, code, copied, &self.id, cx),
                Block::Math(tex) => crate::math::display(format!("math {} {at}", self.id), tex, 14.0, cx),
                Block::Diagram(d) => diagram::card(at, d, copied, &self.id, cx),
                Block::Drawing => chart::drawing(cx),
                Block::Places(s) => places::card(at, s, window, cx),
                Block::Cards(s) => results::card(at, s, window, cx),
                Block::Timeline(s) => timeline::card(at, s, window, cx),
                Block::Weather(s) => weather::card(s, window, cx),
                Block::Ask(s) => ask::card(at, s, &self.id, window, cx),
                Block::Waiting(language) => frame::waiting(language, cx),
                Block::Broken(what, why, code) => div().flex().flex_col().gap(px(5.0))
                    .child(div().flex().items_center().gap(px(6.0)).text_size(px(11.5)).line_height(px(16.0)).text_color(l.soft).child(crate::look::glyph(if *what == mark!("la gráfica") { "chart-line" } else { "triangle-alert" }, 14.0, l.soft)).child(div().flex_1().min_w_0().child(tf!("No pude dibujar {what}. {why}", what = bruh_lang::tr(what), why = why))))
                    .child(code::block(at, code, copied, &self.id, cx)).into_any_element(),
                Block::Chart(chart) => chart::card(at, chart, copied, window, cx),
                Block::Table(table) => table::block(at, table, copied, window, cx),
            };
            let trouble = self.trouble.as_ref().filter(|t| t.0 == at).map(|t| div().pt(px(4.0)).px(px(4.0)).text_size(px(11.0)).line_height(px(14.0)).text_color(l.bad).child(t.1.clone()));
            column = column.child(div().w_full().mt(px(space)).child(piece).children(trouble));
        }
        let files = files::handed(self, window, cx);
        let sources = sources::row(&self.sources, &self.id, cx);
        let checked = checked::row(self, cx);
        // It comes in under an answer that has just been written.
        let fresh = self.born.elapsed().as_millis() < 600 && !cx.reduce_motion();
        let webs = sources::webs(&self.webs, self.listed, &self.id, cx).map(|w| if fresh { crate::feel::arrive(SharedString::from(format!("foot-{}", self.id)), div().w_full().child(w), 0.3, point(0.0, 8.0), crate::feel::ease_out).into_any_element() } else { w });
        column.children(sources).children(checked).children(webs).children(files).when(!self.plays.is_empty(), |d| d.child(div().mt(px(3.0)).child(play::cards(&self.plays))))
    }
}

/// Only the web opens from here, and a file of the disk is read or shown. Another scheme does nothing.
pub(crate) fn follow(url: &str, click: &ClickEvent, window: &mut Window, cx: &mut App) {
    // The handler also hears the right button, which only asks what can be done with it.
    go(url, match click { ClickEvent::Mouse(c) if c.up.button == MouseButton::Right => Some(c.up.position), _ => None }, window, cx)
}
/// The files to show with an answer: the ones it handed over or made, and the pictures, sounds and videos its own words link to. An
/// answer that links to its film or hands it over shows the film, and not also every picture that went into it.
/// Asked on every frame for each answer in sight, so it is kept for a moment: it goes over all the changes and links.
pub(crate) fn given(item: &bruh_core::model::Item) -> Vec<String> {
    use std::{cell::RefCell, collections::HashMap, time::{Duration, Instant}};
    type Mark = (usize, usize, usize, usize, bool);
    thread_local! { static KEPT: RefCell<HashMap<String, (Mark, Instant, Vec<String>)>> = RefCell::default(); }
    let c = item.changes.as_ref();
    let mark = (item.text.len(), item.files.len(), c.map_or(0, |c| c.files.len()), c.map_or(0, |c| c.back.len()), c.is_some_and(|c| c.undone));
    KEPT.with_borrow_mut(|kept| {
        if let Some((_, _, all)) = kept.get(&item.id).filter(|(m, at, _)| *m == mark && at.elapsed() < Duration::from_secs(2)) { return all.clone(); }
        if kept.len() > 300 { kept.clear(); }
        let all = find(item);
        kept.insert(item.id.clone(), (mark, Instant::now(), all.clone()));
        all
    })
}
/// How many of the pictures, sounds and videos that nobody handed over are shown.
const LEFT: usize = 40;
fn find(item: &bruh_core::model::Item) -> Vec<String> {
    let made = bruh_core::outputs::produced(item);
    let folder = item.changes.as_ref().map(|c| PathBuf::from(&c.folder));
    let linked = linked(&item.text, folder.as_deref());
    let seen = |f: &String| bruh_core::outputs::in_chat(std::path::Path::new(f));
    // Of what it only left in its folder, a few are enough: rendering a film leaves thousands of frames there, and each one
    // shown is a picture in memory.
    let mut room = if linked.is_empty() && !item.files.iter().any(seen) { LEFT } else { 0 };
    let kept = made.into_iter().filter(|f| item.files.contains(f) || !seen(f) || { let fits = room > 0; room -= fits as usize; fits });
    let mut all: Vec<String> = kept.collect();
    for f in linked { if !all.contains(&f) { all.push(f); } }
    all
}
fn linked(text: &str, folder: Option<&std::path::Path>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (at, _) in text.match_indices("](") {
        let rest = &text[at + 2..];
        // A path with spaces comes between angles, and one with parentheses closes its own.
        let end = if rest.starts_with('<') { rest.find('>') } else { let mut deep = 0; rest.char_indices().find(|(_, c)| match c { '(' => { deep += 1; false } ')' if deep == 0 => true, ')' => { deep -= 1; false } '\n' => true, _ => false }).map(|f| f.0) };
        let Some(url) = end.map(|e| rest[..e].trim_start_matches('<')) else { continue };
        let url = url.split(" \"").next().unwrap_or(url).trim();
        let raw = url.strip_prefix("file://").unwrap_or(url);
        if raw.is_empty() || raw.starts_with('#') || raw.starts_with("//") || raw.contains("://") { continue; }
        let raw = if cfg!(windows) { raw.strip_prefix('/').filter(|r| r.as_bytes().get(1) == Some(&b':')).unwrap_or(raw) } else { raw };
        let resolve = |raw: &str| {
            let path = PathBuf::from(document::unescape(raw));
            if path.is_absolute() { Some(path) } else if url.starts_with("file://") { None } else { folder.map(|f| f.join(path)) }
        };
        let media = |p: &PathBuf| bruh_core::outputs::in_chat(p);
        // An explicit local media link reserves its place even if the file has moved. A literal # can be part of the name.
        let path = resolve(raw).filter(media).or_else(|| raw.rsplit_once('#').and_then(|(file, _)| resolve(file)).filter(media));
        if let Some(path) = path { let path = path.to_string_lossy().into_owned(); if !out.contains(&path) { out.push(path); } }
    }
    out
}
/// Opens it, or its menu at `asked`.
pub(crate) fn go(url: &str, asked: Option<Point<Pixels>>, window: &mut Window, cx: &mut App) {
    if url.starts_with("https://") || url.starts_with("http://") {
        return match asked { Some(at) => crate::outputs::link_menu(url.to_owned(), None, at, window, cx), None => crate::pulls::links::follow(url, window, cx) };
    }
    let Some((path, target)) = crate::outputs::find::place(url) else { return };
    if let Some(at) = asked { return crate::outputs::link_menu(url.to_owned(), Some(path), at, window, cx); }
    if crate::outputs::beside_at(&path, target, window, cx) { return; }
    if document::readable(&path) { read(path, window, cx) } else if crate::outputs::find::paged(&path) { files::open(&path, cx) } else { cx.reveal_path(&path) }
}
/// Whether a file is read in Bruh, by its name alone.
pub(crate) fn reads(path: &str) -> bool { let path = std::path::Path::new(path.split('#').next().unwrap_or(path)); document::readable(path) || crate::outputs::find::paged(path) }
pub(crate) fn read(path: PathBuf, window: &mut Window, cx: &mut App) {
    // Beside the big chat it is read there.
    if crate::outputs::beside(&path, window, cx) { return; }
    let reader = cx.new(|cx| reader::Reader::new(path, window, cx));
    shelf(cx).over = Some(Over::Read(reader));
    cx.refresh_windows();
}
/// For the conversations of the inbox: a picture seen large, a paper read over the page and the first look of what the window
/// cannot draw by itself.
pub(crate) fn peruse(path: PathBuf, window: &mut Window, cx: &mut App) {
    if !document::readable(&path) { return files::open(&path, cx); }
    // Over the page, not beside a chat that is not in sight.
    let reader = cx.new(|cx| reader::Reader::new(path, window, cx));
    shelf(cx).over = Some(Over::Read(reader));
    cx.refresh_windows();
}
pub(crate) fn look(path: &std::path::Path, cx: &mut App) -> Option<(PathBuf, f32)> { thumbs::still(path, cx) }
pub(crate) use viewer::{Slide, Slides, out, placed, placed_whole};
/// The pictures and videos of a group, large, starting with the one that was pressed.
pub(crate) fn enlarge(slides: Slides, window: &mut Window, cx: &mut App) {
    let Some(pressed) = slides.all.get(slides.at) else { return };
    // Pressed again while it flies back, the same viewer turns round.
    if let Some(Over::Zoom(viewer)) = &shelf(cx).over {
        let viewer = viewer.clone();
        if viewer.read(cx).leaving_from(&pressed.spot) { viewer.update(cx, |v, cx| v.come_back(window, cx)); return cx.refresh_windows(); }
    }
    let viewer = cx.new(|cx| viewer::Viewer::new(slides, window, cx));
    shelf(cx).over = Some(Over::Zoom(viewer));
    cx.refresh_windows();
}
/// Both versions of a picture that changed, large.
pub(crate) fn weigh(path: String, read: compare::Read, window: &mut Window, cx: &mut App) {
    let both = cx.new(|cx| compare::Compare::new(path, read, window, cx));
    shelf(cx).over = Some(Over::Compare(both));
    cx.refresh_windows();
}
/// Who handed the files of an answer: the model that wrote it.
/// The room the cards are in.
pub(crate) fn home(cx: &mut App) -> Option<WeakEntity<Room>> { shelf(cx).room.clone() }
fn whose(answer: &str, cx: &mut App) -> String {
    let room = shelf(cx).room.as_ref().and_then(WeakEntity::upgrade);
    let said = room.and_then(|room| { let desk = room.read(cx).desk.clone(); desk.read(|s| s.chats.iter().flat_map(|c| &c.items).chain(s.crew.members.iter().flat_map(|m| m.everything())).find(|i| i.id == answer).and_then(|i| i.client.map(|client| crate::crew::model_name(client, &i.model)))) });
    said.unwrap_or_else(|| t!("De la conversación").into())
}
/// The viewer that has flown back takes itself away, unless another has taken its place.
fn close_viewer(id: EntityId, cx: &mut App) {
    if matches!(&shelf(cx).over, Some(Over::Zoom(v)) if v.entity_id() == id) { close(cx); }
}
fn close(cx: &mut App) { shelf(cx).over = None; cx.refresh_windows(); }
/// Before another page takes the window.
pub(crate) fn put_away(cx: &mut App) { if over_page(cx) { close(cx); } }
/// Whether something is being looked at large: the views of the system (a web page, a phone) are drawn over all GPUI
/// paints, so they have to go meanwhile.
/// Anything of these over the page: a picture seen large or a paper being read.
pub(crate) fn over_page(cx: &App) -> bool { cx.try_global::<Shelf>().is_some_and(|s| s.over.is_some()) }
pub(crate) fn zoomed(cx: &App) -> bool { cx.try_global::<Shelf>().is_some_and(|s| matches!(s.over, Some(Over::Zoom(_) | Over::Compare(_)))) }
/// How far inside the window what is drawn over it stays, and how round its corners are: the small chat has air around it that
/// must never be painted.
fn silhouette(cx: &mut App) -> (f32, f32) { if shelf(cx).card { (crate::stage::geometry::rim(), crate::stage::geometry::corner()) } else { (0.0, 0.0) } }

/// Where the pull requests are that an answer only calls by their number. Of one that names none it makes no difference.
fn named_in(text: &str, cx: &App) -> Option<bruh_core::pulls::Repo> { if text.contains('#') { crate::pulls::known::here(cx) } else { None } }
fn print(text: &str, failed: bool, files: &[String], webs: &[Web], home: &Option<bruh_core::pulls::Repo>) -> u64 {
    let mut h = DefaultHasher::new();
    (text, failed, files, webs, home).hash(&mut h);
    h.finish()
}

/// A finished answer with everything it carries. It is split again only when it changes.
pub fn answer(text: &str, id: &str, failed: bool, files: &[String], window: &mut Window, cx: &mut App) -> AnyElement { sourced(text, id, failed, files, (&[], false), window, cx) }
/// The same with the pages its turn looked at, and whether their list goes under it: only under the last words of a turn.
pub fn sourced(text: &str, id: &str, failed: bool, files: &[String], (webs, foot): (&[Web], bool), _: &mut Window, cx: &mut App) -> AnyElement {
    let text = &*bruh_core::ui::mapped(text);
    let kept = shelf(cx).answers.get(id).cloned();
    let view = match kept {
        Some(view) => {
            if view.read(cx).print != print(text, failed, files, webs, &named_in(text, cx)) { view.update(cx, |a, cx| { a.failed = failed; a.fill(text, files, webs, foot, cx); cx.notify(); }); }
            view
        }
        None => {
            let view = cx.new(|cx| Answer::new(id, text, failed, files, webs, foot, cx));
            // A very long session does not keep every answer it ever drew.
            if shelf(cx).answers.len() > 300 { shelf(cx).answers.clear(); }
            shelf(cx).answers.insert(id.to_owned(), view.clone());
            view
        }
    };
    view.into_any_element()
}

pub(crate) use sources::Cited;
/// The documents an answer cites, with what is known of their citations. Before it is drawn for the first time, from its words.
pub(crate) fn cited(item: &bruh_core::model::Item, cx: &App) -> Vec<Cited> {
    if !item.text.contains("](file://") { return vec![]; }
    match cx.try_global::<Shelf>().and_then(|s| s.answers.get(&item.id)) { Some(a) => { let a = a.read(cx); sources::cited(&a.sources, &a.review.failed()) } None => sources::cited(&sources::found(&item.text), &[]) }
}

/// Whether a chart can be drawn, and its numbers as a table.
pub(crate) fn drawable(chart: &serde_json::Value) -> Result<(), String> { spec::ChartSpec::read(&chart.to_string()).map(drop).map_err(|p| p.0) }
pub(crate) fn tabled(chart: &serde_json::Value) -> Vec<Vec<String>> { spec::ChartSpec::read(&chart.to_string()).map(|s| s.rows()).unwrap_or_default() }

pub fn film(path: &std::path::Path) -> bool { files::kind(path) == files::Media::Video }
/// How many seconds a film lasts, 0 if its header does not say.
pub fn lasts(path: &std::path::Path) -> f64 { movie::length(path) }

/// Seconds since something appeared, for its entrance.
fn since(start: &mut Option<Instant>, cx: &App) -> f32 {
    if cx.reduce_motion() { return 60.0; }
    frozen(cx).unwrap_or_else(|| start.get_or_insert_with(Instant::now).elapsed().as_secs_f32())
}

/// The hole for a fence still being written, if Bruh draws that block once it is whole.
pub fn waiting(language: &str, cx: &App) -> Option<AnyElement> {
    (bruh_core::ui::LANGUAGES.contains(&language) || blocks::CHARTS.contains(&language) || matches!(language, "math" | "latex" | "tex" | "katex")).then(|| frame::waiting(language, cx))
}

/// The `places_search` tool, on the thread of the door: it may wait for the answer of the maps.
#[cfg(target_os = "macos")]
pub fn search_places(input: &serde_json::Value) -> Result<Vec<bruh_core::door::Part>, String> {
    let word = |key: &str| input[key].as_str().unwrap_or("").trim().chars().take(200).collect::<String>();
    let (query, near) = (word("query"), word("near"));
    if query.is_empty() { return Err("Falta «query»: qué buscar.".into()); }
    let at = input["lat"].as_f64().zip(input["lon"].as_f64()).filter(|(a, o)| a.abs() <= 90.0 && o.abs() <= 180.0);
    let found: Vec<serde_json::Value> = match at { Some(at) => bruh_system::places::around(&query, at)?, None => bruh_system::places::search(&query, &near)? }.into_iter().map(|f| {
        let mut place = serde_json::json!({"name": f.name, "lat": (f.lat * 1e6).round() / 1e6, "lon": (f.lon * 1e6).round() / 1e6, "category": f.category});
        for (key, value) in [("address", f.address), ("phone", f.phone), ("url", f.url)] { if let Some(v) = value { place[key] = v.into(); } }
        if let Some(h) = f.utc { place["utc"] = h.into(); }
        place
    }).collect();
    Ok(vec![bruh_core::door::Part::Text(serde_json::json!({"places": found, "nota": bruh_core::ui::FOUND_PLACES}).to_string())])
}

/// The `my_location` tool: of the phone when the user wrote from it, and if not, of this computer. If the phone does not say, it is
/// not made up with the place of the computer, which may be in another city.
pub fn my_location(remote: &crate::remote::Remote, chat: &str) -> Result<Vec<bruh_core::door::Part>, String> {
    let (from, lat, lon, accuracy, address) = match remote.whereabouts(chat)? {
        Some(p) => {
            #[cfg(target_os = "macos")]
            let address = bruh_system::here::address(p.0, p.1);
            #[cfg(not(target_os = "macos"))]
            let address: Option<String> = None;
            ("móvil", p.0, p.1, p.2, address)
        }
        #[cfg(target_os = "macos")]
        None => { let h = bruh_system::here::now()?; ("Mac", h.lat, h.lon, h.accuracy, h.address) }
        #[cfg(not(target_os = "macos"))]
        None => return Err(t!("Este equipo no sabe dónde está. Pregúntale al usuario desde dónde sale.").into()),
    };
    let round = |n: f64| (n * 1e6).round() / 1e6;
    let mut all = serde_json::json!({"lat": round(lat), "lon": round(lon), "precision_m": accuracy.round(), "de": from, "nota": "Es donde está el usuario ahora: úsalo como from del bloque places, con el nombre «Tu ubicación», y no se lo preguntes."});
    if let Some(a) = address { all["address"] = a.into(); }
    Ok(vec![bruh_core::door::Part::Text(all.to_string())])
}

/// The `request_phone_link` tool: checks whether a paired phone meets the required access and, if not, shows a one-click card on the computer.
pub fn request_phone_link(remote: &crate::remote::Remote, desk: &bruh_core::desk::Desk, chat: &str, input: &serde_json::Value) -> Result<Vec<bruh_core::door::Part>, String> {
    let want = match input["access"].as_str().unwrap_or("write") {
        "view" => bruh_link::Access::View,
        "all" => bruh_link::Access::All,
        _ => bruh_link::Access::Write,
    };
    let reason = input["reason"].as_str().map(|s| s.chars().filter(|c| !c.is_control()).take(200).collect::<String>()).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    let alone = chat.starts_with(bruh_core::crew::helpers::PASS) || desk.read(|s| match chat.strip_prefix(bruh_core::crew::ASKS) {
        Some(agent) => s.crew.live.get(agent).is_some_and(|r| r.may().1),
        None => s.chat(chat).is_some_and(|c| c.automation.is_some()),
    });
    let reply = remote.check_for_agent(want, reason, !alone);
    Ok(vec![bruh_core::door::Part::Text(reply.to_string())])
}

/// Notifies only the views that display file thumbnails (main room, open lightbox, open notch tray) instead of refreshing every window globally.
pub(super) fn notify_thumbs(cx: &mut App) {
    let Some(s) = cx.try_global::<Shelf>() else { return };
    let room = s.room.clone();
    let zoom = match &s.over { Some(Over::Zoom(v)) => Some(v.clone()), _ => None };
    if let Some(room) = room {
        let _ = room.update(cx, |room, cx| {
            crate::notch::notify_tray(room, cx);
            cx.notify();
        });
    }
    if let Some(viewer) = zoom {
        viewer.update(cx, |_, cx| cx.notify());
    }
}

/// Once, with the window just made.
pub fn start(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) {
    thumbs::keep_in(room.desk.home.join("vistas"), cx);
    map::keep_in(room.desk.home.join("mapas"), cx);
    shelf(cx).room = Some(cx.weak_entity());
    shelf(cx).desk = Some(room.desk.clone());
    code::read_wrap(room);
    // What may be handed over in the chat is what Bruh's tools may open.
    room.desk.shows(|raw| crate::tools::readable(&bruh_core::store::home(), raw));
}
/// Something of the desk changed.
pub fn changed(_: &mut Room, _: &mut Window, _: &mut Context<Room>) {}
/// What goes over the whole window, if anything: a picture seen large or a document being read.
pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    cx.try_global::<Shelf>()?;
    shelf(cx).card = !room.parts.stage.roomy();
    Some(match cx.try_global::<Shelf>()?.over.clone()? {
        // Painted after all the rest, so that no bar, button or floating note of the window shows or is pressed over it.
        // Its place in the layout is the same, and nothing moves as it comes and goes.
        Over::Zoom(viewer) => deferred(viewer).with_priority(2).into_any_element(),
        Over::Compare(both) => deferred(both).with_priority(2).into_any_element(),
        Over::Read(reader) => reader.into_any_element(),
        Over::Map(atlas) => atlas.into_any_element(),
        #[cfg(feature = "puppet")]
        Over::Pareto => div().absolute().top(px(60.0)).left(px(260.0)).child(sample::pareto(window, cx)).into_any_element(),
        #[cfg(not(feature = "puppet"))]
        Over::Pareto => { let _ = window; return None; }
    })
}
/// An order of the script that looks at the window. `true` when it was for this part.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "cards" { return false; }
    if let (Some(rest), Some(Over::Compare(both))) = (rest.strip_prefix("compare "), shelf(cx).over.clone()) { compare::order(&both, rest, cx); return true; }
    sample::order(room, rest, window, cx);
    true
}

#[cfg(test)]
mod given_tests {
    #[test]
    fn an_answer_shows_the_film_it_links_to() {
        let folder = std::env::temp_dir().join(format!("bruh-given-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("out")).unwrap();
        for f in ["out/film (1).mp4", "a b.png", "part.jpg", "notes.md"] { std::fs::write(folder.join(f), b"x").unwrap(); }
        let at = |f: &str| folder.join(f).to_string_lossy().into_owned();
        let text = format!("[Mira]({}) y ![](<{}>) y [web](https://a.b/c.mp4) y [falta](no.mp4) y [guía](notes.md)", "out/film%20(1).mp4", at("a b.png"));
        assert_eq!(super::linked(&text, Some(&folder)), [at("out/film (1).mp4"), at("a b.png"), at("no.mp4")]);
        let changed = |path: &str| bruh_core::model::Changed { path: path.into(), kind: "A".into(), ..Default::default() };
        let mut item = bruh_core::model::Item { changes: Some(bruh_core::model::Changes { folder: folder.to_string_lossy().into(), files: vec![changed("part.jpg"), changed("notes.md")], ..Default::default() }), ..bruh_core::model::Item::note(&text, false) };
        assert_eq!(super::given(&item), [at("notes.md"), at("out/film (1).mp4"), at("a b.png"), at("no.mp4")]);
        item.text = "Hecho.".into();
        assert_eq!(super::given(&item), [at("part.jpg"), at("notes.md")]);
        // What it hands over is what it wanted seen; the rest of its pictures were for making it.
        item.files = vec![at("a b.png")];
        assert_eq!(super::given(&item), [at("a b.png"), at("notes.md")]);
        // With nothing handed over, thousands of frames do not all come to the chat, and no document is lost for them.
        item.files.clear();
        item.id = "frames".into();
        let c = item.changes.as_mut().unwrap();
        c.files = (0..5000).map(|n| changed(&format!("out/{n}.webp"))).chain([changed("notes.md")]).collect();
        let all = super::given(&item);
        assert_eq!((all.len(), all.last()), (super::LEFT + 1, Some(&at("notes.md"))));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
