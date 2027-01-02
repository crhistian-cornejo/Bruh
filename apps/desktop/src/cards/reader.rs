//! A document of the project, read without leaving the chat (`DocumentView`). If somebody edits it meanwhile, it shows here.
use super::{code, copy, document::{self, Kind, Part}, files, table};
use crate::{look::*, math::{self, find}};
use gpui::{prelude::*, *};
use gpui_component::text::TextView;
use std::{path::{Path, PathBuf}, rc::Rc, time::{Duration, SystemTime}};

pub struct Reader { path: PathBuf, parts: Rc<Vec<Part>>, problem: String, loaded: bool, list: ListState, focus: FocusHandle, bare: bool, /* What a citation names: the part that says it is marked. */ aim: String, wanted: Option<usize>, lit: Option<usize>, /* How far the lines went sideways, when they do not wrap, and the longest one. */ across: f32, longest: usize, wrapped: bool, _watch: Task<()> }
impl Reader {
    pub fn new(path: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Reader {
        let reader = Reader::load(path, false, cx);
        reader.focus.focus(window, cx);
        reader
    }
    /// Only the text: what is around it already says which document it is.
    pub fn bare(path: PathBuf, cx: &mut Context<Self>) -> Reader { Reader::load(path, true, cx) }
    /// Goes to the first part that says it, and marks it.
    pub fn aim(&mut self, what: &str, cx: &mut Context<Self>) { if !what.is_empty() { self.aim = what.to_owned(); self.reach(); cx.notify(); } }
    /// Goes to a line of code, and marks it.
    pub fn line(&mut self, line: Option<usize>, cx: &mut Context<Self>) { if line.is_some() { self.wanted = line; self.reach(); cx.notify(); } }
    fn reach(&mut self) {
        if let Some(line) = self.wanted.filter(|_| !self.parts.is_empty()) {
            self.wanted = None;
            self.lit = self.parts.iter().position(|p| matches!(p.kind, Kind::Source) && p.line == line);
            // With some of what comes before it: a line alone at the top says little.
            if let Some(at) = self.lit { self.list.scroll_to(ListOffset { item_ix: at.saturating_sub(6), offset_in_item: px(0.0) }); }
        }
        let what = bruh_papers::fold::Folded::new(&self.aim);
        if what.text.is_empty() || self.parts.is_empty() { return; }
        self.lit = self.parts.iter().position(|p| !bruh_papers::fold::Folded::new(&p.text.replace(['*', '`'], "")).find(&what.text).is_empty() || matches!(&p.kind, Kind::Table(rows) if rows.iter().flatten().any(|c| !bruh_papers::fold::Folded::new(c).find(&what.text).is_empty())));
        if let Some(at) = self.lit { self.list.scroll_to(ListOffset { item_ix: at.saturating_sub(1), offset_in_item: px(0.0) }); }
        self.aim.clear();
    }
    fn load(path: PathBuf, bare: bool, cx: &mut Context<Self>) -> Reader {
        let focus = cx.focus_handle();
        let at = path.clone();
        let watch = cx.spawn(async move |this, cx| {
            let mut seen: Option<SystemTime> = None;
            loop {
                let (place, known) = (at.clone(), seen);
                let (stamp, found) = cx.background_executor().spawn(async move {
                    let stamp = std::fs::metadata(&place).and_then(|m| m.modified()).ok();
                    (stamp, (known.is_none() || stamp != known).then(|| document::load(&place)))
                }).await;
                seen = stamp.or(Some(SystemTime::UNIX_EPOCH));
                if this.update(cx, |r, cx| {
                    let Some(found) = found else { return };
                    match found { Ok(parts) => { r.list.reset(parts.len()); r.longest = parts.iter().filter(|p| matches!(p.kind, Kind::Source)).map(|p| p.text.chars().count()).max().unwrap_or(0); r.parts = Rc::new(parts); r.problem.clear(); } Err(why) => { r.list.reset(0); r.parts = Default::default(); r.problem = why; } }
                    r.loaded = true;
                    r.lit = None;
                    r.reach();
                    cx.notify();
                }).is_err() { return; }
                cx.background_executor().timer(Duration::from_secs(2)).await;
            }
        });
        Reader { path, parts: Default::default(), problem: String::new(), loaded: false, list: ListState::new(0, ListAlignment::Top, px(600.0)), focus, bare, aim: String::new(), wanted: None, lit: None, across: 0.0, longest: 0, wrapped: true, _watch: watch }
    }
}
impl Render for Reader {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = Look::of(cx);
        let name = self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let folder = self.path.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (shown, opened, asked) = (self.path.clone(), self.path.clone(), self.path.clone());
        let head = div().h(px(34.0)).flex_none().flex().items_center().gap(px(8.0))
            .child(round("doc-back", "chevron-left", t!("Volver"), cx).on_click(|_, _, cx| super::close(cx)))
            .child(files::sheet(&self.path, 25.0, cx))
            .child(div().flex_1().min_w_0().flex().flex_col().child(div().truncate().text_size(px(13.5)).line_height(px(17.0)).font_weight(FontWeight::SEMIBOLD).child(name.clone())).child(div().truncate().text_size(px(10.5)).line_height(px(14.0)).text_color(l.soft).child(folder)))
            .child(round("doc-ask", "message-circle-question-mark", t!("Preguntar sobre este documento"), cx).on_click(move |_, window, cx| { super::close(cx); crate::outputs::ask_about(&asked, window, cx) }))
            .child(round("doc-folder", "folder-open", files::folder_tip(), cx).on_click(move |_, _, cx| cx.reveal_path(&shown)))
            .child(round("doc-open", "external-link", t!("Abrir en su app"), cx).on_click(move |_, _, cx| files::open(&opened, cx)));
        let said = if !self.problem.is_empty() { Some(self.problem.clone()) } else if self.loaded && self.parts.is_empty() { Some(t!("Este archivo está vacío").into()) } else { None };
        let (parts, base) = (self.parts.clone(), self.path.parent().map(Path::to_path_buf).unwrap_or_default());
        let (lit, wraps) = (self.lit, code::wraps());
        if self.wrapped != wraps { (self.wrapped, self.across) = (wraps, 0.0); self.list.remeasure(); }
        let across = self.across;
        let is_source = self.parts.first().is_some_and(|p| matches!(p.kind, Kind::Source));
        let bare = self.bare;
        let body = list(self.list.clone(), move |at, _, cx| {
            let inner = div()
                .w_full()
                .when(!is_source, |d| d.max_w(px(760.0)))
                .when(lit == Some(at), |d| {
                    d.px(px(8.0))
                        .mx(px(-8.0))
                        .rounded(px(6.0))
                        .bg(crate::outputs::find::marker(false).opacity(0.22))
                        .border_l_2()
                        .border_color(crate::outputs::find::marker(true).opacity(1.0))
                })
                .child(row(at, &parts[at], &base, across, cx));
            let line = div().w_full().flex().when(!is_source, |d| d.justify_center());
            // Source files without wrap run flush to the right divider (zero wasted margin); wrapped code & prose keep balanced padding.
            let line = if is_source && bare {
                if wraps { line.pl(px(10.0)).pr(px(12.0)) } else { line.pl(px(10.0)).pr_0() }
            } else if bare {
                line.px(px(14.0))
            } else {
                line.px(px(6.0))
            };
            line.child(inner).into_any_element()
        })
        .size_full();
        let fade = self.loaded;
        if self.bare {
            let view_w = f32::from(self.list.viewport_bounds().size.width);
            // Subtle right-edge fade when non-wrapping source code overflows past the pane edge.
            let overflow_right = if is_source && !wraps && view_w > 1.0 {
                (self.longest as f32 * 7.2 + 52.0 - view_w - across).max(0.0)
            } else {
                0.0
            };
            let right_fade = if overflow_right > 2.0 { (overflow_right * 0.9).min(24.0) } else { 0.0 };
            return match said {
                Some(words) => div().size_full().flex().justify_center().pt(px(40.0)).text_size(px(13.0)).text_color(l.soft).child(words).into_any_element(),
                None => {
                    let inner: AnyElement = if right_fade > 0.5 {
                        crate::frost::fade_horizontal(body, 0.0, right_fade).size_full().into_any_element()
                    } else {
                        body.into_any_element()
                    };
                    div()
                        .id("reader-lines")
                        .size_full()
                        .text_color(l.ink)
                        .when(!wraps, |d| d.on_scroll(cx.listener(Reader::slide)))
                        .child(inner)
                        .into_any_element()
                }
            };
        }
        let (rim, corner) = super::silhouette(cx);
        let top = if corner > 0.0 { 14.0 } else { 40.0 };
        let page = div().id("reader").track_focus(&self.focus).absolute().inset(px(rim)).rounded(px(corner)).occlude().bg(l.paper).text_color(l.ink).pt(px(top)).px(px(14.0)).pb(px(14.0)).flex().flex_col().gap(px(8.0))
            // Over the small chat it takes its shape and the line of its edge.
            .when(corner > 0.0, |d| d.border_1().border_color(white().opacity(if l.ink.l > 0.5 { 0.15 } else { 0.6 })))
            .on_key_down(|e, _, cx| if e.keystroke.key == "escape" { super::close(cx) })
            .aria_label(tf!("Documento {name}", name = name))
            .child(head)
            .child(match said {
                Some(words) => div().flex_1().flex().justify_center().pt(px(40.0)).text_size(px(13.0)).text_color(l.soft).child(words).into_any_element(),
                None => div().flex_1().min_h_0().child(body).into_any_element(),
            });
        if !fade || cx.reduce_motion() { return page.into_any_element(); }
        page.with_animation("doc-in", Animation::new(Duration::from_millis(160)).with_easing(crate::feel::ease_out), |e, t| e.opacity(t)).into_any_element()
    }
}

impl Reader {
    /// Sideways, all the lines together, as far as the end of the longest.
    fn slide(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let by = e.delta.pixel_delta(px(16.0));
        if by.x.abs() <= by.y.abs() { return; }
        let most = (self.longest as f32 * 7.2 + 52.0 - f32::from(self.list.viewport_bounds().size.width)).max(0.0);
        let to = (self.across - f32::from(by.x)).clamp(0.0, most);
        if to != self.across { self.across = to; cx.notify(); }
    }
}

fn picture(n: usize, item: &document::Picture, base: &Path) -> AnyElement {
    let source = document::unescape(item.source.split('?').next().unwrap_or(""));
    let path = base.join(source);
    let click = path.clone();
    let name = if item.name.is_empty() { item.source.clone() } else { item.name.clone() };
    // A picture that is not there says its name instead of leaving nothing.
    let gone = move || div().text_size(px(12.0)).opacity(0.6).child(format!("▨ {name}")).into_any_element();
    div().id(("doc-picture", n)).cursor_pointer().child(img(crate::shown::at(path, 1024.0, 340.0)).with_fallback(gone).max_w(relative(1.0)).when_some(item.width, |d, w| d.w(px(w))).max_h(px(340.0)).rounded(px(8.0)).id("moving")).on_click(move |_, _, cx| files::open(&click, cx)).into_any_element()
}
fn words(id: String, at: usize, text: &str, size: f32, weight: FontWeight, cx: &mut App) -> Div {
    let text = &*crate::speech::noted(text);
    let body = div().w_full().min_w_0().text_size(px(size)).line_height(px(size * 1.5)).font_weight(weight);
    // The reader of Markdown does not know formulas: a line with one is laid out here.
    if !find::spans(text).is_empty() { return body.child(crate::speech::formulas(&id, at, text, size, cx)); }
    if !text.contains(['*', '`', '[', '_', '~', '\\']) { return body.child(text.to_owned()); }
    body.child(TextView::markdown(SharedString::from(id), text.to_owned()).selectable(true).on_link_click(|url, c, w, cx| super::follow(url, c, w, cx)))
}

/// A table on its grey ground, with a button that copies it as columns a sheet can take.
pub(crate) fn grid(id: &str, rows: &[Vec<String>], cx: &mut App) -> AnyElement { sheet(id, rows, None, cx) }
fn sheet(id: &str, rows: &[Vec<String>], pictures: Option<(usize, &Path)>, cx: &mut App) -> AnyElement {
    let l = Look::of(cx);
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let total = rows.len();
    let group = SharedString::from(format!("sheet {id}"));
    let right = table::right(rows);
    let mut all: Vec<AnyElement> = vec![];
    for (i, cells) in rows.iter().enumerate() {
        let mut line = div().w_full().grid().grid_cols(columns.max(1) as u16).gap(px(12.0));
        for j in 0..columns {
            let cell = cells.get(j).map_or("", String::as_str);
            let (text, found) = match pictures { Some(_) => document::pictures(cell), None => (cell.to_owned(), vec![]) };
            let shown = found.iter().filter_map(|p| pictures.map(|(at, base)| picture(at * 1000 + i * 40 + j, p, base)));
            line = line.child(div().min_w_0().flex().flex_col().gap(px(4.0)).children(shown).child(words(format!("{id}-{i}-{j}"), i * 40 + j, &text, 12.5, if i == 0 { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }, cx).when(right[j], |d| d.text_right())));
        }
        all.push(line.into_any_element());
        if i + 1 < total { all.push(div().w_full().h(px(1.0)).bg(l.line.opacity(if i == 0 { 1.0 } else { 0.5 })).into_any_element()); }
    }
    div().relative().w_full().group(group.clone())
        .child(div().w_full().p(px(10.0)).rounded(px(10.0)).bg(l.ink.opacity(0.04)).flex().flex_col().gap(px(6.0)).children(all))
        .child(copy::corner(format!("copy {id}"), group, t!("Copiar la tabla"), table::tabbed(rows), cx))
        .into_any_element()
}
fn row(at: usize, part: &Part, base: &Path, across: f32, cx: &mut App) -> Div {
    let l = Look::of(cx);
    let gap = match &part.kind { Kind::Heading(n) => if *n < 3 { 16.0 } else { 11.0 }, Kind::Item(_) => 4.0, Kind::Rule => 12.0, Kind::Source => 0.0, _ => 8.0 };
    let rule = || div().w_full().h(px(1.0)).bg(l.line);
    let content = match &part.kind {
        Kind::Heading(level) => div().flex().flex_col().gap(px(5.0)).child(words(format!("h{at}"), at, &part.text, [21.0, 17.0, 15.0][(*level).clamp(1, 3) - 1], FontWeight::SEMIBOLD, cx)).when(*level < 3, |d| d.child(rule())),
        Kind::Text => words(format!("t{at}"), at, &part.text, 13.5, FontWeight::NORMAL, cx),
        Kind::Item(mark) => div().flex().gap(px(7.0)).child(div().flex_none().min_w(px(12.0)).flex().justify_end().text_size(px(13.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).text_color(l.soft).child(mark.clone())).child(words(format!("i{at}"), at, &part.text, 13.5, FontWeight::NORMAL, cx).flex_1()),
        Kind::Code(language) => {
            let code = code::Code::new(part.text.clone(), language.trim());
            let group = SharedString::from(format!("code {at}"));
            div().relative().w_full().min_w_0().group(group.clone())
                .child(div().w_full().min_w_0().rounded(px(12.0)).bg(l.ink.opacity(code::TINT)).border_1().border_color(l.ink.opacity(0.11)).px(px(9.0)).py(px(7.0)).font_family(code::mono()).text_size(px(crate::coding::sized(12.0))).line_height(px(crate::coding::sized(17.0))).child(code::coloured(code.text.clone(), &code.spans, cx)))
                .child(copy::corner(format!("copy doc {at}"), group, t!("Copiar"), code.text.clone(), cx))
        }
        Kind::Math => div().w_full().child(math::display(format!("doc {at}"), &part.text, 13.5, cx)),
        Kind::Table(rows) => div().w_full().child(sheet(&format!("c{at}"), rows, Some((at, base)), cx)),
        Kind::Pictures(all) => div().w_full().flex().flex_col().items_center().gap(px(8.0)).children(all.iter().enumerate().map(|(i, p)| picture(at * 100 + i, p, base))),
        Kind::Rule => rule(),
        // The number stays beside its line even when a long line wraps.
        Kind::Source => {
            let wraps = code::wraps();
            let text_col = div()
                .flex_1()
                .min_w_0()
                .map(|d| if wraps { d } else { d.overflow_hidden().whitespace_nowrap() })
                .child(div().ml(px(-across)).child(code::coloured(part.text.clone().into(), &part.spans, cx)));
            let text_col: AnyElement = if !wraps && across > 2.0 {
                crate::frost::fade_horizontal(text_col, (across * 0.8).min(14.0), 0.0).flex_1().min_w_0().into_any_element()
            } else {
                text_col.into_any_element()
            };
            div()
                .flex()
                .gap(px(10.0))
                .py(px(0.5))
                .font_family(code::mono())
                .text_size(px(crate::coding::sized(11.5)))
                .line_height(px(crate::coding::sized(16.0)))
                .child(div().flex_none().w(px(crate::coding::sized(30.0))).flex().justify_end().text_color(l.faint).child(part.line.to_string()))
                .child(text_col)
        }
    };
    div().relative().w_full().pt(px(gap)).pl(px(part.indent as f32 * 16.0 + if part.quoted { 12.0 } else { 0.0 }))
        .when(part.quoted, |d| d.text_color(l.soft).child(div().absolute().left_0().top(px(gap)).bottom_0().w(px(3.0)).rounded_full().bg(l.ink.opacity(0.22))))
        .child(content)
}
