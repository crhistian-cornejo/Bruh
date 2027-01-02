//! A spreadsheet beside the chat: its tabs, its letters and numbers, only the cells that are seen, what is looked for in it and what
//! is about to change (`edit`), with its bars (`bars`).
mod bars;
mod edit;

use super::find::{self, Find, Finder, Target, marker};
use crate::{look::*, sides::action};
use bruh_core::outputs::{number, widths};
use bruh_papers::sheet::{Book, Found, Tab, cell, column, place, span};
use gpui::{prelude::*, *};
use std::{borrow::Cow, collections::HashMap, ops::Range, path::PathBuf, rc::Rc, sync::{Arc, Mutex}};

const ROW: f32 = 28.0;
const HEAD: f32 = 24.0;
const MOST: usize = 500;
/// The width of a column with nothing in it.
const FREE: f32 = 88.0;

/// A tab ready to draw: where each column begins, and the end of the last.
struct Drawn { tab: Tab, lefts: Vec<f32> }
impl Drawn {
    fn new(tab: Tab) -> Drawn {
        let mut at = 0.0;
        let mut lefts = vec![0.0];
        for w in widths(&tab.rows) { at += w.max(64.0); lefts.push(at); }
        Drawn { tab, lefts }
    }
    fn columns(&self) -> usize { self.lefts.len() - 1 }
    /// Where each column begins, with the free ones that go after.
    fn reach(&self, wide: usize) -> Cow<'_, [f32]> {
        if wide <= self.columns() { return Cow::Borrowed(&self.lefts); }
        let mut all = self.lefts.clone();
        while all.len() <= wide { all.push(all[all.len() - 1] + FREE); }
        Cow::Owned(all)
    }
}
pub struct BookView {
    book: Arc<Mutex<Book>>, names: Vec<String>, tabs: HashMap<usize, Result<Rc<Drawn>, String>>, at: usize,
    scroll: ScrollHandle, strip: ScrollHandle,
    /// What a citation points at, or the cell that was pressed.
    picked: Option<(Range<usize>, Range<usize>)>, goal: bool,
    /// Whether the two strips under the cells are there: they take room from them when they come.
    feet: (bool, bool),
    find: Option<Find>, hits: Rc<Vec<(usize, usize, usize, Found)>>, list: UniformListScrollHandle, wants: Option<Target>,
    copied: bool, edits: edit::Edits,
}
impl BookView {
    pub fn new(book: Book, home: PathBuf, path: PathBuf, target: Target, cx: &mut Context<Self>) -> BookView {
        let edits = edit::Edits::new(home, path, book.writable(), cx);
        let names = book.names.clone();
        let mut v = BookView { book: Arc::new(Mutex::new(book)), names, tabs: HashMap::new(), at: 0, scroll: ScrollHandle::new(), strip: ScrollHandle::new(), picked: None, goal: false, feet: (false, false), find: None, hits: Rc::default(), list: Default::default(), wants: Some(target), copied: false, edits };
        v.turn_to(0, cx);
        if v.edits.writable { v.reload(false, cx); }
        v
    }
    pub fn aim(&mut self, target: Target, cx: &mut Context<Self>) { if !target.is_empty() { self.wants = Some(target); cx.notify(); } }
    fn turn_to(&mut self, at: usize, cx: &mut Context<Self>) {
        if self.at != at { self.commit(cx); }
        if self.at != at { self.at = at; self.scroll.set_offset(point(px(0.0), px(0.0))); self.picked = None; }
        cx.notify();
        if self.tabs.contains_key(&at) { return; }
        let book = self.book.clone();
        cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { book.lock().unwrap_or_else(|e| e.into_inner()).tab(at).map(Drawn::new) }).await;
            let _ = this.update(cx, |v, cx| { v.tabs.insert(at, read.map(Rc::new)); cx.notify(); });
        }).detach();
    }
    fn pick(&mut self, rows: Range<usize>, columns: Range<usize>, go: bool, cx: &mut Context<Self>) { self.commit(cx); (self.picked, self.goal, self.copied) = (Some((rows, columns)), go, false); cx.notify(); }
}
impl Finder for BookView {
    fn find(&mut self) -> &mut Find { self.find.as_mut().expect("made when it is first drawn") }
    fn look(&mut self, what: String, turn: u64, cx: &mut Context<Self>) {
        let (book, names) = (self.book.clone(), self.names.clone());
        cx.spawn(async move |this, cx| {
            let hits = cx.background_executor().spawn(async move {
                let found = book.lock().unwrap_or_else(|e| e.into_inner()).find(&what, MOST).unwrap_or_default();
                found.into_iter().filter_map(|f| { let (row, col) = place(&f.cell)?; Some((names.iter().position(|n| *n == f.tab)?, row?, col?, f)) }).collect::<Vec<_>>()
            }).await;
            let _ = this.update(cx, |v, cx| {
                if !v.find().done(turn, hits.len()) { return; }
                let at = hits.iter().position(|h| h.0 >= v.at).unwrap_or(0);
                v.hits = Rc::new(hits);
                v.find().at = at;
                v.go(at, cx);
                cx.notify();
            });
        }).detach();
    }
    fn go(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some((tab, row, col)) = self.hits.get(at).map(|h| (h.0, h.1, h.2)) else { return };
        self.turn_to(tab, cx);
        self.pick(row..row + 1, col..col + 1, true, cx);
        self.list.scroll_to_item(at, ScrollStrategy::Center);
    }
}
impl Render for BookView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = Look::of(cx);
        if self.find.is_none() { self.find = Some(Find::new(mark!("Buscar en la hoja"), window, cx)); }
        if let Some(f) = &mut self.find { f.follow(window, cx); }
        if let Some(t) = self.wants.take() {
            if !t.sheet.is_empty() && let Some(at) = self.names.iter().position(|n| *n == t.sheet).or_else(|| self.names.iter().position(|n| n.to_lowercase() == t.sheet.to_lowercase())) { self.turn_to(at, cx); }
            if let Some((rows, columns)) = span(&t.cell, usize::MAX, usize::MAX) { self.pick(rows, columns, true, cx); } else if !t.find.is_empty() { find::seek(self, &t.find, window, cx); }
        }
        let f = self.find.as_ref().expect("made above");
        let (now, count, open) = (f.at, f.count, f.open && f.count > 0);
        let head = div().flex_none().px(px(10.0)).pt(px(2.0)).pb(px(8.0)).flex().flex_col().gap(px(6.0)).child(find::bar(f, MOST, cx)).when(open, |d| {
            let (hits, many) = (self.hits.clone(), self.names.len() > 1);
            d.child(uniform_list("cells-found", count, cx.processor(move |_, range: Range<usize>, _, cx| range.map(|n| {
                let f = &hits[n].3;
                let said = f.value.replace('\n', " ");
                // The rest of its row says what the value is of.
                let rest: Vec<&str> = f.row.iter().map(|c| c.trim()).filter(|c| !c.is_empty() && *c != f.value).take(4).collect();
                let long = said.len();
                find::result(n, if many { format!("{}!{}", f.tab, f.cell) } else { f.cell.clone() }, if rest.is_empty() { said } else { format!("{said}  ·  {}", rest.join("  ·  ").replace('\n', " ")) }, 0..long, n == now, if many { 92.0 } else { 44.0 }, cx)
            }).collect::<Vec<_>>())).track_scroll(&self.list).h(px((count as f32 * 30.0).min(180.0))))
        });
        let room = self.scroll.bounds().size;
        let (rw, rh) = (f32::from(room.width), f32::from(room.height));
        if rw < 1.0 { cx.on_next_frame(window, |_, _, cx| cx.notify()); }
        // Before it is known how much is seen, more than that: the first frame is not blank.
        let (sw, sh) = if rw < 1.0 { (1200.0, 900.0) } else { (rw, rh) };
        let mut value = None;
        let grid = match self.tabs.get(&self.at).cloned() {
            None => div().flex_1().into_any_element(),
            Some(Err(why)) => super::view::missing("tablecells", t!("No se puede leer esta hoja"), why, l),
            Some(Ok(d)) if d.tab.rows.is_empty() && !self.edits.writable => super::view::missing("tablecells", t!("La hoja está vacía"), String::new(), l),
            Some(Ok(d)) => {
                let (tall, wide) = self.edits.reach(self.at, &d);
                let lefts = d.reach(wide);
                if let Some((rows, columns)) = &mut self.picked { *rows = rows.start.min(tall - 1)..rows.end.min(tall).max(rows.start.min(tall - 1) + 1); *columns = columns.start.min(wide - 1)..columns.end.min(wide).max(columns.start.min(wide - 1) + 1); }
                let (total_w, total_h) = (lefts[wide], tall as f32 * ROW + if d.tab.cut { ROW } else { 0.0 });
                if rw >= 1.0 && std::mem::take(&mut self.goal) && let Some((rows, columns)) = &self.picked {
                    let (x, y) = (-f32::from(self.scroll.offset().x), -f32::from(self.scroll.offset().y));
                    let (left, up) = (lefts[columns.start], rows.start as f32 * ROW);
                    // A wide range only needs to show where it begins.
                    let right = lefts[columns.end].min(left + rw * 0.5);
                    // It moves only as much as it must sideways, and leaves the row where it is read well.
                    let x = if left < x || right > x + rw { (left - 40.0).clamp(0.0, (total_w - rw).max(0.0)) } else { x };
                    let y = if up < y || up + ROW > y + rh { (up - rh * 0.35).clamp(0.0, (total_h - rh).max(0.0)) } else { y };
                    self.scroll.set_offset(point(px(-x), px(-y)));
                }
                let (x, y) = (-f32::from(self.scroll.offset().x), -f32::from(self.scroll.offset().y));
                let rows = ((y / ROW).floor().max(0.0) as usize).min(tall)..(((y + sh) / ROW).ceil().max(0.0) as usize).min(tall);
                let from = lefts.partition_point(|a| *a <= x).saturating_sub(1).min(wide);
                let columns = from..lefts.partition_point(|a| *a < x + sw).min(wide).max(from);
                let picked = self.picked.clone();
                let holds = |r: usize, c: usize| picked.as_ref().is_some_and(|(a, b)| a.contains(&r) && b.contains(&c));
                let marks: Vec<(usize, usize)> = self.hits.iter().filter(|h| h.0 == self.at && rows.contains(&h.1)).map(|h| (h.1, h.2)).collect();
                let line = l.ink.opacity(0.06);
                // Its own colours are of a white sheet: on this one they are only a tint.
                let tint = |c: u32| Hsla::from(rgb(c)).opacity(if l.paper.l < 0.5 { 0.2 } else { 0.42 });
                let digits = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
                let mut cells = vec![];
                for r in rows.clone() {
                    cells.push(div().absolute().left_0().top(px(r as f32 * ROW + ROW - 1.0)).w(px(total_w)).h(px(1.0)).bg(line).into_any_element());
                    for c in columns.clone() {
                        let spot = (self.at, r, c);
                        let (after, look) = (self.edits.seen.get(&spot), d.tab.looks.get(&(r, c)).copied().unwrap_or_default());
                        let text = after.or_else(|| d.tab.rows.get(r)?.get(c)).map(|t| t.replace('\n', " ")).unwrap_or_default();
                        let (on, marked, put, lost) = (holds(r, c), marks.contains(&(r, c)), self.proposed(spot).is_some(), self.missing(spot).is_some());
                        let ground = if marked { Some(marker(on)) } else if put { Some(l.good.opacity(if on { 0.24 } else { 0.15 })) } else if lost { Some(l.wait.opacity(if on { 0.3 } else { 0.2 })) } else if on { Some(l.ink.opacity(0.09)) } else { look.fill.map(tint) };
                        cells.push(div().id(("cell", r * 1000 + c)).absolute().left(px(lefts[c])).top(px(r as f32 * ROW)).w(px(lefts[c + 1] - lefts[c])).h(px(ROW - 1.0)).px(px(9.0)).flex().items_center().border_r_1().border_color(line)
                            .when(look.right || number(&text), |d| d.justify_end()).when_some(ground, |d, g| d.bg(g)).when(look.bold, |d| d.font_weight(FontWeight::SEMIBOLD))
                            .when(after.is_some(), |d| d.text_color(l.good)).when(put, |d| d.font_weight(FontWeight::MEDIUM))
                            .child(div().min_w_0().truncate().child(text)).on_click(cx.listener(move |v, e: &ClickEvent, window, cx| { v.pick(r..r + 1, c..c + 1, false, cx); v.edits.focus.focus(window, cx); if e.click_count() == 2 { v.write_here(None, window, cx); } })).into_any_element());
                    }
                }
                if let Some((a, b)) = &picked {
                    cells.push(div().absolute().left(px(lefts[b.start])).top(px(a.start as f32 * ROW - 1.0)).w(px(lefts[b.end] - lefts[b.start])).h(px((a.end - a.start) as f32 * ROW + 1.0)).border(px(1.5)).border_color(l.ink.opacity(0.75)).rounded(px(3.0)).into_any_element());
                    let shown = |r: usize, c: usize| self.edits.seen.get(&(self.at, r, c)).or_else(|| d.tab.rows.get(r)?.get(c)).cloned().unwrap_or_default();
                    let said = shown(a.start, b.start);
                    let one = a.len() == 1 && b.len() == 1;
                    let copy = if one { said.clone() } else { a.clone().map(|r| b.clone().map(|c| shown(r, c)).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n") };
                    value = Some((if one { cell(a.start, b.start) } else { format!("{}:{}", cell(a.start, b.start), cell(a.end - 1, b.end - 1)) }, if one { said } else { tf!("{rows} filas, {columns} columnas", rows = a.len(), columns = b.len()) }, copy));
                }
                if d.tab.cut { cells.push(div().absolute().left(px(x + 10.0)).top(px(tall as f32 * ROW)).h(px(ROW)).flex().items_center().text_size(px(11.0)).text_color(l.soft).child(tf!("Se muestran {shown} de {total} filas", shown = d.tab.rows.len(), total = d.tab.total.max(tall))).into_any_element()); }
                let gutter = 18.0 + 7.5 * tall.to_string().len() as f32;
                let on_row = |r: usize| picked.as_ref().is_some_and(|p| p.0.contains(&r));
                let on_column = |c: usize| picked.as_ref().is_some_and(|p| p.1.contains(&c));
                let small = |on: bool| div().absolute().flex().items_center().justify_center().text_size(px(10.5)).text_color(if on { l.ink } else { l.soft }).when(on, |d| d.bg(l.ink.opacity(0.08)).font_weight(FontWeight::SEMIBOLD));
                div().key_context("Cells").track_focus(&self.edits.focus).on_key_down(cx.listener(|v, e: &KeyDownEvent, window, cx| v.key(e, window, cx))).flex_1().min_h_0().flex().flex_col().border_t_1().border_color(line).text_size(px(12.0)).font_features(digits)
                    .child(div().h(px(HEAD)).flex_none().flex().bg(l.ink.opacity(0.035)).border_b_1().border_color(l.ink.opacity(0.1)).child(div().w(px(gutter)).flex_none())
                        .child(div().relative().flex_1().min_w_0().h_full().overflow_hidden().children(columns.clone().map(|c| small(on_column(c)).left(px(lefts[c] - x)).top_0().w(px(lefts[c + 1] - lefts[c])).h(px(HEAD)).child(column(c))))))
                    .child(div().flex_1().min_h_0().flex()
                        .child(div().relative().w(px(gutter)).flex_none().h_full().overflow_hidden().bg(l.ink.opacity(0.035)).border_r_1().border_color(l.ink.opacity(0.1)).children(rows.map(|r| small(on_row(r)).left_0().right_0().top(px(r as f32 * ROW - y)).h(px(ROW)).child((r + 1).to_string()))))
                        .child(div().id("cells").flex_1().min_w_0().h_full().overflow_scroll().track_scroll(&self.scroll).on_scroll(cx.listener(|_, _, _, cx| cx.notify()))
                            .child(div().relative().w(px(total_w.max(rw))).h(px(total_h.max(rh))).children(cells))))
                    .into_any_element()
            }
        };
        let line = if matches!(self.tabs.get(&self.at), Some(Ok(d)) if self.edits.writable || !d.tab.rows.is_empty()) {
            let field = self.field(window, cx);
            let (name, said, copy) = value.unwrap_or_default();
            Some(self.line(name, said, copy, &field, cx))
        } else { None };
        let (note, verdict) = (self.note(cx), self.verdict(cx));
        let feet = (note.is_some(), verdict.is_some());
        if std::mem::replace(&mut self.feet, feet) != feet && let Some((rows, _)) = &self.picked {
            // The chosen cell stays in sight when they cover it. If it was already out, whoever scrolled is let be.
            let up = rows.start as f32 * ROW + f32::from(self.scroll.offset().y);
            if up >= 0.0 && up + ROW <= rh { self.goal = true; cx.on_next_frame(window, |_, _, cx| cx.notify()); }
        }
        // A tab with something about to change says it with a dot.
        let moved: Vec<bool> = self.names.iter().map(|n| self.edits.plan.cells.iter().any(|c| c.fill.tab == *n)).collect();
        let tabs = (self.names.len() > 1).then(|| div().id("tabs").flex_none().h(px(38.0)).px(px(8.0)).flex().items_center().gap(px(3.0)).border_t_1().border_color(l.ink.opacity(0.08)).overflow_x_scroll().track_scroll(&self.strip)
            .children(self.names.iter().enumerate().map(|(n, name)| {
                let on = n == self.at;
                div().id(("tab", n)).flex_none().max_w(px(180.0)).h(px(26.0)).px(px(10.0)).flex().items_center().rounded(crate::look::corner::ROW).cursor_pointer().text_size(px(12.0)).text_color(if on { l.ink } else { l.soft }).when(on, |d| d.bg(l.ink.opacity(0.09)).font_weight(FontWeight::MEDIUM)).hover(|s| s.bg(l.ink.opacity(0.12)))
                    .child(div().min_w_0().truncate().child(name.clone())).when(moved[n], |d| d.gap(px(6.0)).child(div().flex_none().size(px(5.0)).rounded_full().bg(l.good)))
                    .on_click(cx.listener(move |v, _, _, cx| v.turn_to(n, cx)))
            })));
        div().size_full().flex().flex_col().text_color(l.ink).child(head).children(line).children(note).child(grid).children(tabs).children(verdict)
    }
}
