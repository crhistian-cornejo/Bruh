//! Under an answer that proposed cells for a book, how many there are and the way to look at them. The sheet never opens by itself.
use super::find::Target;
use crate::{look::*, room::Room};
use bruh_core::model::{Item, Step};
use bruh_ui::components::Tone;
use bruh_papers::propose::{self, Proposal};
use gpui::{prelude::*, *};
use std::{collections::HashMap, path::{Path, PathBuf}, rc::Rc};

/// What is proposed for each book that has a card, as it was last read: a frame never goes to the disk.
#[derive(Default)]
struct Known { home: PathBuf, all: HashMap<PathBuf, Option<Rc<Proposal>>> }
impl Global for Known {}

/// It was proposed, written or thrown away: the cards say it again.
pub fn changed(home: &Path, cx: &mut App) {
    let known = cx.default_global::<Known>();
    known.home = home.into();
    let paths: Vec<PathBuf> = known.all.keys().cloned().collect();
    read(paths, cx);
}
fn read(paths: Vec<PathBuf>, cx: &mut App) {
    if paths.is_empty() { return; }
    let home = cx.default_global::<Known>().home.clone();
    cx.spawn(async move |cx| {
        let found: Vec<_> = cx.background_executor().spawn(async move { paths.into_iter().map(|p| { let of = propose::of(&home, &p); (p, of) }).collect() }).await;
        cx.update(|cx| { cx.default_global::<Known>().all.extend(found.into_iter().map(|(p, of)| (p, of.map(Rc::new)))); cx.refresh_windows(); });
    }).detach();
}
/// The book a step proposed cells for. Some clients tell all that was asked, and others only the path.
fn book(step: &Step) -> Option<PathBuf> {
    if step.tool != propose::NAME || step.failed || step.running { return None; }
    let said = match serde_json::from_str::<serde_json::Value>(&step.detail) { Ok(asked) => asked["path"].as_str()?.to_owned(), Err(_) => step.detail.clone() };
    (!said.is_empty()).then(|| said.into())
}
pub fn cards(room: &Room, chat: &str, item: &Item, cx: &mut Context<Room>) -> Option<Div> {
    let mut books: Vec<PathBuf> = vec![];
    for b in item.steps.iter().filter_map(book) { if !books.contains(&b) { books.push(b); } }
    if books.is_empty() { return None; }
    // Only the last answer that spoke of a book has its card: there is one proposal for each.
    room.desk.read(|s| if let Some(c) = s.chat(chat) { for later in c.items.iter().rev().take_while(|i| i.id != item.id) { for b in later.steps.iter().filter_map(book) { books.retain(|o| *o != b); } } });
    let known = cx.default_global::<Known>();
    if known.home.as_os_str().is_empty() { known.home = Path::new(&room.desk.home).into(); }
    let new: Vec<PathBuf> = books.iter().filter(|b| !known.all.contains_key(*b)).cloned().collect();
    // Asked for once: it stands as nothing until it is read.
    for b in &new { known.all.insert(b.clone(), None); }
    let found: Vec<(PathBuf, Option<Rc<Proposal>>)> = books.into_iter().map(|b| { let of = known.all.get(&b).cloned().flatten(); (b, of) }).collect();
    read(new, cx);
    let l = Look::of(cx);
    Some(div().w_full().flex().flex_col().gap(px(8.0)).children(found.into_iter().map(|(path, p)| {
        let (n, lost) = p.as_ref().map_or((0, 0), |p| (p.cells.len(), p.missing.len()));
        let words = match (n, lost) {
            (0, 0) if p.is_some() => t!("Cambios guardados").to_owned(), (0, 0) => t!("Sin cambios pendientes").to_owned(), (0, _) => t!("Faltan datos").to_owned(),
            (1, _) => t!("1 celda propuesta").to_owned(), _ => tf!("{} celdas propuestas", n),
        };
        let words = if n > 0 && lost > 0 { format!("{words} · {}", if lost == 1 { t!("1 sin dato").to_owned() } else { tf!("{} sin dato", lost) }) } else { words };
        let target = p.as_ref().and_then(|p| p.cells.first().map(|c| (&c.fill.tab, &c.fill.cell)).or(p.missing.first().map(|m| (&m.tab, &m.cell)))).map(|(tab, cell)| Target { sheet: tab.clone(), cell: cell.clone(), ..Target::default() }).unwrap_or_default();
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        div().w_full().px(px(12.0)).py(px(10.0)).flex().items_center().gap(px(11.0)).rounded(px(12.0)).bg(l.ink.opacity(0.03)).border_1().border_color(l.ink.opacity(0.11))
            .child(crate::cards::files::mark(&path, 28.0, cx))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
                .child(div().truncate().text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(name))
                .child(div().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(words)))
            .child(Button::new(SharedString::from(format!("review {} {}", item.id, path.display())), if n + lost > 0 { t!("Revisar") } else { t!("Abrir") }).frame(Frame { tall: 28.0, pad: 13.0, words: 12.5, ..Frame::REGULAR }).tone(if n > 0 { Tone::Main } else { Tone::Soft })
                .on_click(cx.listener(move |room, _, _, cx| super::open_at(room, path.clone(), target.clone(), cx))))
    })))
}
#[cfg(test)]
mod tests {
    use super::{Step, book};
    #[test]
    fn the_book_is_read_from_what_each_client_tells() {
        let of = |detail: &str| book(&Step { tool: "sheet_fill".into(), detail: detail.into(), ..Step::default() }).map(|p| p.display().to_string());
        assert_eq!((of("/x/Ventas.xlsx"), of(r#"{"path":"/x/Ventas.xlsx","cells":[]}"#), of("{}"), of("")), (Some("/x/Ventas.xlsx".into()), Some("/x/Ventas.xlsx".into()), None, None));
        assert!(book(&Step { tool: "sheet_fill".into(), detail: "/x".into(), failed: true, ..Step::default() }).is_none());
    }
}
