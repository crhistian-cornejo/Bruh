//! The lines of a pull request: each file in its card, with the colours and the letter of the review of changes, and what was
//! said of a line under it.
use super::{*, overview::card};
use crate::{cards::code::{Tone, column, language}, review::{counts, list::{Columns, Ink, START, line_tall, paint}}, speech::brand};
use bruh_core::{pulls::Line, review};
use std::{collections::HashSet, ops::Range};

const EDGE_CARD: Pixels = px(10.0);
/// The page of the lines: which are in sight and what was folded.
#[derive(Default)]
pub struct Diff {
    list: Option<ListState>, rows: Rc<Vec<Line>>, patch: Option<Arc<Patch>>, of: Option<At>, folded: HashSet<String>, one: bool, width: f32, stale: bool,
    colours: HashMap<(usize, bool), Rc<Vec<Vec<(Range<usize>, Tone)>>>>,
}
impl Diff {
    /// Something of other height came among the lines.
    pub fn measure(&self) { if let Some(list) = &self.list { list.remeasure(); } }
}
/// The air at the sides of a card and the hair around it.
const AIR: f32 = 12.0;

/// Brings the list of lines up to date, keeping the place where it was.
fn settle(diff: &mut Diff, at: &At, patch: &Arc<Patch>, width: f32, columns: Columns, folds: &[crate::coding::Sort]) {
    let other = diff.patch.as_ref().is_none_or(|p| !Arc::ptr_eq(p, patch));
    let one = columns.single(width);
    // Another one, and not the same brought again: what was opened of it stays so.
    if diff.of.as_ref() != Some(at) { diff.of = Some(at.clone()); diff.folded.extend(patch.files.iter().filter(|f| crate::coding::folds(folds, &f.file.path)).map(|f| f.file.path.clone())); }
    if other { (diff.patch, diff.list, diff.rows) = (Some(patch.clone()), None, Rc::default()); diff.colours.clear(); }
    let resized = (diff.width - width).abs() > 0.5;
    diff.width = width;
    if other || diff.one != one || diff.stale {
        (diff.one, diff.stale) = (one, false);
        let fresh = core::lines(patch, one, &diff.folded);
        let list = diff.list.get_or_insert_with(|| ListState::new(0, ListAlignment::Top, px(400.0)));
        let (old, new) = (diff.rows.len(), fresh.len());
        let head = diff.rows.iter().zip(&fresh).take_while(|(a, b)| a == b).count();
        let tail = diff.rows.iter().rev().zip(fresh.iter().rev()).take_while(|(a, b)| a == b).count().min(old.min(new) - head);
        list.splice(head..old - tail, new - tail - head);
        diff.rows = Rc::new(fresh);
    }
    if resized { if let Some(list) = &diff.list { list.remeasure(); } }
}
pub(super) fn changes(room: &mut Room, at: &At, width: f32, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let kept = room.parts.pulls.patches.get(at);
    let trouble = kept.and_then(|k| k.trouble.clone());
    let Some(patch) = kept.and_then(|k| k.value.clone()) else {
        return match trouble {
            Some(why) => stuck(&why, None, cx),
            None => div().size_full().flex().items_center().justify_center().child(bruh_ui::components::Spinner::new(l.soft)).into_any_element(),
        };
    };
    if patch.files.is_empty() && !patch.cut { return blank("git-pull-request", t!("No cambia ningún archivo"), "", None, cx); }
    let (columns, folds) = (Columns::named(&room.body.prefs.text("reviewColumns")), crate::coding::folded(room));
    let diff = &mut room.parts.pulls.diff;
    settle(diff, at, &patch, width - 2.0 * AIR - 2.0, columns, &folds);
    let Some(state) = diff.list.clone() else { return div().into_any_element() };
    gpui::list(state, cx.processor(|room, at, window, cx| {
        // Each row draws its piece of the frame of its card: the list only makes the ones in sight.
        let rows = &room.parts.pulls.diff.rows;
        let top = matches!(rows.get(at), Some(Line::File(_)));
        let last = !matches!(rows.get(at + 1), Some(Line::Gap(..) | Line::Both(..) | Line::One(..)));
        let loose = matches!(rows.get(at), Some(Line::Cut));
        let inside = line(room, at, window, cx);
        let l = Look::of(cx);
        if loose { return inside; }
        div().w_full().px(px(AIR)).when(top, |d| d.pt(px(if at == 0 { 2.0 } else { 12.0 }))).when(last, |d| d.pb(px(2.0)))
            .child(div().w_full().bg(l.sheet.opacity(0.92)).border_l_1().border_r_1().border_color(l.ink.opacity(0.12))
                .when(top, |d| d.border_t_1().rounded_t(EDGE_CARD)).when(last, |d| d.border_b_1().rounded_b(EDGE_CARD).when(!top, |d| d.pb(px(5.0)))).child(inside)).into_any_element()
    })).size_full().into_any_element()
}
fn fold(room: &mut Room, path: &str, cx: &mut Context<Room>) {
    let diff = &mut room.parts.pulls.diff;
    if !diff.folded.remove(path) { diff.folded.insert(path.to_owned()); }
    diff.stale = true;
    cx.notify();
}
fn line(room: &mut Room, at: usize, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let ink = Ink::of(window, cx);
    let l = ink.l;
    let diff = &mut room.parts.pulls.diff;
    let (Some(patch), Some(row)) = (diff.patch.clone(), diff.rows.get(at).copied()) else { return div().into_any_element() };
    match row {
        Line::File(f) => {
            let Some(file) = patch.files.get(f).map(|f| f.file.clone()) else { return div().into_any_element() };
            let closed = diff.folded.contains(&file.path);
            let (folder, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
            let path = file.path.clone();
            let ring = l.ink.opacity(0.14);
            div().id(("pull-file", f)).focusable().tab_stop(true).aria_label(if closed { tf!("Mostrar {path}", path = file.path) } else { tf!("Ocultar {path}", path = file.path) })
                .w_full().h(px(36.0)).cursor_pointer().flex().items_center().gap(px(7.0)).px(px(11.0)).text_size(text::NOTE).rounded_t(EDGE_CARD).when(!closed, |d| d.border_b_1().border_color(l.ink.opacity(0.08))).focus_visible(move |s| s.bg(ring))
                .child(glyph(if closed { "chevron.right" } else { "chevron.down" }, 11.0, l.soft))
                .child(brand::badge(&file.path, 15.0, cx))
                .child(div().min_w_0().max_w(px(220.0)).truncate().font_weight(FontWeight::MEDIUM).when_some(match file.kind.as_str() { "A" => Some(l.good), "D" => Some(l.bad), _ => None }, |d, c| d.text_color(c)).child(name.to_owned()))
                .child(div().flex_1().min_w_0().truncate().text_color(l.soft).child(folder.to_owned()))
                .child(counts(file.added, file.removed, &ink))
                .on_click(cx.listener(move |room, _, _, cx| fold(room, &path, cx)))
                .into_any_element()
        }
        Line::Gap(f, i) => {
            let Some(pairs) = patch.files.get(f).map(|f| &f.pairs) else { return div().into_any_element() };
            let name = pairs.get(i).and_then(|p| p.left.as_ref()).map(|x| x.shown.trim().to_owned()).unwrap_or_default();
            let words = match review::hidden(pairs, i) {
                0 if name.is_empty() => "···".to_owned(),
                0 => name,
                n => format!("{}{}", if n == 1 { t!("1 línea sin cambios").into() } else { tf!("{n} líneas sin cambios", n = n) }, if name.is_empty() { String::new() } else { format!("  ·  {name}") }),
            };
            div().w_full().h(px(26.0)).flex().items_center().pl(px(START)).pr(px(12.0)).bg(l.ink.opacity(0.035)).text_size(px(11.0)).text_color(l.soft)
                .child(div().min_w_0().truncate().child(words)).into_any_element()
        }
        Line::Both(f, i) => { let row = code(diff, &patch, f, i, None, &ink); noted(room, &patch, f, i, row, cx) }
        Line::One(f, i, old) => { let row = code(diff, &patch, f, i, Some(old), &ink); if old { row } else { noted(room, &patch, f, i, row, cx) } }
        Line::Cut => div().w_full().px(px(14.0)).py(px(12.0)).text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft).child(t!("El resto de los cambios no cabe aquí. Míralo en GitHub.")).into_any_element(),
    }
}
/// `only` is the side to show, when it goes alone.
fn code(diff: &mut Diff, patch: &Patch, f: usize, i: usize, only: Option<bool>, ink: &Ink) -> AnyElement {
    let Some(file) = patch.files.get(f) else { return div().into_any_element() };
    let Some(pair) = file.pairs.get(i) else { return div().into_any_element() };
    let path = Path::new(&file.file.path);
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let tongue = language(path).map_or(extension.clone(), str::to_owned);
    // Text to read is cut between words. Code is cut anywhere.
    let words = ["md", "markdown", "mdx", "txt"].contains(&extension.as_str());
    let columns = ((((if only.is_some() { diff.width } else { (diff.width - 1.0) / 2.0 } - START - 10.0).max(40.0) + 0.01) / ink.advance).floor() as usize).max(1);
    let half = |diff: &mut Diff, old: bool| {
        let base = div().flex_1().min_w_0().relative().overflow_hidden().pl(px(START)).py(px(1.5)).flex().flex_col()
            .font(ink.mono.clone()).text_size(px(crate::coding::points() as f32)).line_height(px(line_tall())).whitespace_nowrap().min_h(px(line_tall() + 3.0));
        let Some(line) = (if old { &pair.left } else { &pair.right }) else { return base.bg(ink.l.ink.opacity(0.035)) };
        let tint = match line.kind { review::Kind::Added => Some(ink.more), review::Kind::Removed => Some(ink.less), _ => None };
        let spans = diff.colours.entry((f, old)).or_insert_with(|| Rc::new(column(&file.pairs, old, &tongue))).clone();
        let spans = spans.get(i).map(Vec::as_slice).unwrap_or_default();
        base.when_some(tint, |d, t| d.bg(t.opacity(0.11)).child(div().absolute().left_0().top_0().bottom_0().w(px(3.0)).bg(t.opacity(0.8))))
            .children(review::wrap(&line.shown, columns, words).into_iter().map(|cut| div().h(px(line_tall())).flex_none()
                .child(StyledText::new(line.shown[cut.0..cut.1].to_owned()).with_highlights(paint(cut, spans, line.mark, tint, ink)))))
            .child(div().absolute().top(px(1.5)).left_0().w(px(START - 12.0)).h(px(line_tall())).flex().items_center().justify_end().text_size(px(10.5))
                .text_color(tint.unwrap_or(ink.l.faint)).children(if old { line.old } else { line.new }.map(|n| n.to_string())))
    };
    let all = div().w_full().flex();
    match only {
        Some(old) => all.child(half(diff, old)),
        None => { let left = half(diff, true); let right = half(diff, false); all.child(left).child(div().w(px(1.0)).flex_none().bg(ink.l.ink.opacity(0.1))).child(right) }
    }.into_any_element()
}

/// Under the line someone spoke of, what they said.
fn noted(room: &Room, patch: &Patch, f: usize, i: usize, row: AnyElement, cx: &mut Context<Room>) -> AnyElement {
    let Some((file, line)) = patch.files.get(f).and_then(|f| Some((&f.file.path, f.pairs.get(i)?.right.as_ref()?.new? as u64))) else { return row };
    let Some(d) = room.parts.pulls.detail() else { return row };
    let talks: Vec<_> = d.threads.iter().enumerate().filter(|(_, t)| !t.outdated && t.line == Some(line) && t.path == *file).collect();
    if talks.is_empty() { return row; }
    div().w_full().child(row).children(talks.into_iter().map(|(n, t)| div().w_full().px(px(10.0)).py(px(8.0))
        .child(card(cx).children(t.said.iter().enumerate().map(|(j, s)| overview::said(format!("line {n} {j}"), s, cx)))))).into_any_element()
}
