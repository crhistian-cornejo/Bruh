//! Every file on one page (`DiffTable.swift`), the old text at the left and the new one at the right, or one over the other in a
//! narrow panel. Only the rows in view
//! are made, so a change of any size moves the same. The pointer selects lines as in a text: press, drag and let go.
use crate::speech::tip::Named as _;
use super::*;
use crate::{cards::code::colour, feel::tap, look::*, speech::brand, typing::menu::Entry};
use bruh_core::review::Line;
use gpui::prelude::*;
use gpui_component::input::Textarea;

/// How tall a line is, with the size the user reads code at.
pub fn line_tall() -> f32 { crate::coding::sized(16.0) }
const PAD: f32 = 1.5;
const GUTTER: f32 = 48.0;
pub const START: f32 = 60.0;
const TAIL: f32 = 10.0;
pub const HEADING: f32 = 28.0;

/// The colours and the letter of one frame.
#[derive(Clone)]
pub struct Ink { pub l: Look, pub dark: bool, pub ground: Hsla, pub accent: Hsla, pub mono: Font, pub advance: f32, /** What was added and what was taken out. */ pub more: Hsla, pub less: Hsla }
impl Ink {
    pub fn of(window: &Window, cx: &App) -> Ink {
        let l = Look::of(cx);
        let dark = l.paper.l < 0.5;
        let mut mono = font(if cfg!(target_os = "macos") { ".AppleSystemUIFontMonospaced" } else { "Consolas" });
        mono.features = FontFeatures::disable_ligatures();
        let run = TextRun { len: 1, font: mono.clone(), color: black(), background_color: None, underline: None, strikethrough: None };
        let advance = f32::from(window.text_system().shape_line("0".into(), px(crate::coding::points() as f32), &[run], None).width).max(1.0);
        // The colour of the system and not of the theme: a green one is lost among the lines that were added.
        let (more, less) = crate::coding::inks(&l);
        Ink { l, more, less, dark, ground: l.sheet, accent: crate::terminal::accents(dark).0, mono, advance }
    }
}

/// How the lines are laid out: as the width allows, or as the user chose.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Columns { #[default] Auto, One, Two }
impl Columns {
    pub fn named(name: &str) -> Columns { match name { "one" => Columns::One, "two" => Columns::Two, _ => Columns::Auto } }
    pub fn key(self) -> &'static str { match self { Columns::Auto => "auto", Columns::One => "one", Columns::Two => "two" } }
    pub fn single(self, width: f32) -> bool { match self { Columns::Auto => width < TWO, Columns::One => true, Columns::Two => false } }
}
/// Under this width half a panel cuts almost every line of code.
const TWO: f32 = 620.0;
/// The rows of a file in one column: in each group of changes, what went and then what came.
fn single(f: usize, pairs: &[bruh_core::review::Pair]) -> Vec<Row> {
    let mut all = Vec::new();
    let same = |p: &bruh_core::review::Pair| p.gap() || p.right.as_ref().is_some_and(|l| l.kind == Kind::Same);
    let mut at = 0;
    while at < pairs.len() {
        if same(&pairs[at]) { all.push(if pairs[at].gap() { Row::Gap(f, at) } else { Row::One(f, at, false) }); at += 1; continue; }
        let end = (at..pairs.len()).find(|i| same(&pairs[*i])).unwrap_or(pairs.len());
        all.extend((at..end).filter(|i| pairs[*i].left.is_some()).map(|i| Row::One(f, i, true)));
        all.extend((at..end).filter(|i| pairs[*i].right.is_some()).map(|i| Row::One(f, i, false)));
        at = end;
    }
    all
}
/// Whether a row is the line `n` of the side `old`. One that did not change is on both.
fn is_line(row: &Row, pairs: &[bruh_core::review::Pair], n: usize, old: bool) -> bool {
    match row { Row::Code(_, i) => *i == n, Row::One(_, i, side) => *i == n && (*side == old || pairs[n].right.as_ref().is_some_and(|l| l.kind == Kind::Same)), _ => false }
}
/// Bruh keeps none of these copies any more: said once, and not under every file.
fn all_lost(s: &State) -> bool {
    let gone = |pairs: &Vec<bruh_core::review::Pair>| pairs.len() == 1 && pairs[0].left.as_ref().is_some_and(|l| l.text == t!("Ya no guardo esta copia."));
    s.files.len() > 1 && !s.patches.is_empty() && s.patches.values().all(|p| gone(p))
}
/// What there is to show, one after another.
fn build(s: &State) -> Vec<Row> {
    let mut all = Vec::new();
    let lost = all_lost(s);
    if lost { all.push(Row::Lost); }
    for (f, file) in s.files.iter().enumerate() {
        all.push(Row::File(f));
        if lost || s.folded.contains(&file.path) { continue; }
        // A picture or a document has no lines, but for one that is written: its lines go under it.
        if let Some(sort) = compare::sort(&file.path) {
            all.push(Row::Picture(f));
            if sort != compare::Sort::Vector { continue; }
        }
        let Some(pairs) = s.patches.get(&file.path) else { all.push(Row::Wait(f)); continue };
        let mut under: HashMap<(usize, bool), Vec<u64>> = HashMap::new();
        for note in s.notes.iter().filter(|n| n.path == file.path) {
            let last = note.last.unwrap_or(note.line);
            let at = pairs.iter().rposition(|p| !p.gap() && if note.gone { p.left.as_ref().and_then(|l| l.old) } else { p.right.as_ref().and_then(|l| l.new) } == Some(last));
            if let Some(at) = at { under.entry((at, note.gone)).or_default().push(note.id); }
        }
        let writing = s.pick.as_ref().filter(|p| s.writing.is_some() && p.path == file.path).map(|p| (*p.rows().end(), p.old));
        // The answer stays by its lines, or under the name of the file when they are gone.
        let answer = s.quick.as_ref().filter(|q| q.path() == file.path).map(|q| pairs.iter().rposition(|p| !p.gap() && if q.gone { p.left.as_ref().and_then(|l| l.old) } else { p.right.as_ref().and_then(|l| l.new) } == Some(q.line)).map(|at| (at, q.gone)));
        if answer == Some(None) { all.push(Row::Quick(f)); }
        let answer = answer.flatten();
        let lines = if s.one { single(f, pairs) } else { pairs.iter().enumerate().map(|(i, pair)| if pair.gap() { Row::Gap(f, i) } else { Row::Code(f, i) }).collect() };
        for row in lines {
            all.push(row);
            let (Row::Code(_, i) | Row::One(_, i, _)) = row else { continue };
            for old in [true, false] { if is_line(&row, pairs, i, old) { all.extend(under.get(&(i, old)).into_iter().flatten().map(|id| Row::Note(f, *id))); } }
            if writing.is_some_and(|w| is_line(&row, pairs, w.0, w.1)) { all.push(Row::Write(f)); }
            if answer.is_some_and(|a| is_line(&row, pairs, a.0, a.1)) { all.push(Row::Quick(f)); }
        }
    }
    all
}
/// Brings the list up to date with what there is, keeping the line that was being read where it was.
pub fn settle(room: &mut Room, width: f32) {
    let s = &mut room.parts.review;
    if s.one != s.columns.single(width) { s.one = !s.one; s.stale = true; }
    if s.stale {
        s.stale = false;
        if crate::cards::code::wraps() { s.across = 0.0; }
        let fresh = build(s);
        let top = s.list.logical_scroll_top();
        let number = |row: &Row| match row { Row::Code(f, i) | Row::One(f, i, _) => s.patches.get(&s.files.get(*f)?.path)?.get(*i).and_then(|p| Some((*f, p.right.as_ref().and_then(|l| l.new), p.left.as_ref().and_then(|l| l.old)))), _ => None };
        let anchor = s.rows.iter().skip(top.item_ix).take(40).enumerate().find_map(|(n, row)| Some((n, *row, number(row)?)));
        let (old, new) = (s.rows.len(), fresh.len());
        let head = s.rows.iter().zip(&fresh).take_while(|(a, b)| a == b).count();
        let tail = s.rows.iter().rev().zip(fresh.iter().rev()).take_while(|(a, b)| a == b).count().min(old.min(new) - head);
        if old != new || head < old { s.list.splice(head..old - tail, new - tail - head); }
        s.list.remeasure();
        if let Some((n, _, at)) = anchor.filter(|_| top.item_ix >= head && old != new) {
            if let Some(found) = fresh.iter().position(|row| number(row) == Some(at)) { s.list.scroll_to(ListOffset { item_ix: found.saturating_sub(n), offset_in_item: top.offset_in_item }); }
        }
        s.rows = Rc::new(fresh);
    }
    // Whether the bar of the selection goes under its last line. Where the rows are is asked here: the list cannot
    // be asked while it makes them.
    let view = s.list.viewport_bounds();
    s.fits = s.pick.as_ref().and_then(|p| row_of(s, &p.path, *p.rows().end(), p.old)).and_then(|r| s.list.bounds_for_item(r)).is_none_or(|b| b.bottom() + px(46.0) < view.bottom() - px(84.0));
    if let Some(at) = s.target {
        if let Some(row) = s.rows.iter().position(|r| *r == Row::File(at)) { s.target = None; s.list.scroll_to(ListOffset { item_ix: row, offset_in_item: px(0.0) }); }
    }
}
/// Where a line of a file is in the list.
fn row_of(s: &State, path: &str, n: usize, old: bool) -> Option<usize> {
    let pairs = s.patches.get(path)?;
    s.rows.iter().position(|r| matches!(r, Row::Code(f, i) | Row::One(f, i, _) if *i == n && s.files.get(*f).is_some_and(|f| f.path == path)) && is_line(r, pairs, n, old))
}
/// The name of the file whose lines are at the top, pushed up by the next one.
pub fn sticky(room: &mut Room, ink: &Ink, cx: &mut Context<Room>) -> Option<AnyElement> {
    let s = &room.parts.review;
    let top = s.list.logical_scroll_top();
    let at = (0..=top.item_ix.min(s.rows.len().checked_sub(1)?)).rev().find_map(|i| match s.rows[i] { Row::File(f) => Some((i, f)), _ => None })?;
    if at.0 == top.item_ix && top.offset_in_item <= px(0.5) { return None; }
    let view = s.list.viewport_bounds();
    let next = s.rows.iter().enumerate().skip(at.0 + 1).take(400).find(|(_, r)| matches!(r, Row::File(_))).and_then(|(i, _)| s.list.bounds_for_item(i)).map(|b| f32::from(b.top() - view.top()));
    let y = next.map_or(0.0, |n| (n - HEADING).min(0.0));
    Some(div().absolute().left_0().right_0().top(px(y)).occlude().child(heading(room, at.1, "stuck", ink, cx)).into_any_element())
}

pub fn row(room: &mut Room, at: usize, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let ink = Ink::of(window, cx);
    let width = room.side_width(Side::Changes, window);
    let s = &room.parts.review;
    let path = |f: usize| s.files.get(f).map(|f| f.path.clone()).unwrap_or_default();
    match s.rows.get(at).copied() {
        Some(Row::File(f)) => heading(room, f, "row", &ink, cx),
        Some(Row::Lost) => div().w_full().px(px(14.0)).py(px(12.0)).text_size(text::NOTE).line_height(px(17.0)).text_color(ink.l.soft).child(t!("Ya no guardo estas copias, solo cuánto cambió.")).into_any_element(),
        Some(Row::Wait(_)) => div().w_full().h(px(44.0)).flex().items_center().justify_center().child(gpui_component::spinner::Spinner::new()).into_any_element(),
        Some(Row::Picture(f)) => { let path = path(f); picture_row(room, at, path, width, &ink, cx) }
        Some(Row::Gap(f, i)) => { let path = path(f); gap(room, at, &path, i, &ink, cx) }
        Some(Row::Code(f, i)) => { let path = path(f); code(room, at, &path, i, None, width, &ink, cx) }
        Some(Row::One(f, i, old)) => { let path = path(f); code(room, at, &path, i, Some(old), width, &ink, cx) }
        Some(Row::Note(_, id)) => note_row(room, id, &ink, cx),
        Some(Row::Write(_)) => write_row(room, &ink, cx),
        Some(Row::Quick(_)) => super::quick::row(room, &ink, window, cx),
        None => div().into_any_element(),
    }
}
/// A picture as it was and as it is. Pressed, they are seen large.
fn picture_row(room: &mut Room, at: usize, path: String, width: f32, ink: &Ink, cx: &mut Context<Room>) -> AnyElement {
    let found = super::picture(room, &path, cx);
    let base = div().w_full().h(px(compare::ROW)).flex().items_center().justify_center().text_size(text::NOTE).text_color(ink.l.soft);
    match found.as_deref() {
        None => base.child(gpui_component::spinner::Spinner::new()).into_any_element(),
        Some(Err(why)) => base.h(px(44.0)).child(why.clone()).into_any_element(),
        Some(Ok(small)) => {
            let hover = ink.l.ink.opacity(0.035);
            base.id(("picture", at)).cursor_pointer().hover(move |s| s.bg(hover)).child(compare::tiles(small, width, cx))
                .says(t!("Comparar en grande"), "").on_click(cx.listener(move |room, _, window, cx| super::look_at(room, &path, window, cx))).into_any_element()
        }
    }
}
fn gap(room: &Room, at: usize, path: &str, i: usize, ink: &Ink, cx: &mut Context<Room>) -> AnyElement {
    let s = &room.parts.review;
    let Some(pairs) = s.patches.get(path) else { return div().into_any_element() };
    let name = pairs.get(i).and_then(|p| p.left.as_ref()).map(|l| l.shown.trim().to_owned()).unwrap_or_default();
    let hidden = review::hidden(pairs, i);
    let words = match hidden {
        0 if name.is_empty() => "···".to_owned(),
        0 => name,
        n => format!("{}{}", if n == 1 { t!("1 línea sin cambios").into() } else { tf!("{n} líneas sin cambios", n = n) }, if name.is_empty() { String::new() } else { format!("  ·  {name}") }),
    };
    let path = path.to_owned();
    let row = div().id(("gap", at)).w_full().h(px(26.0)).relative().flex().items_center().pl(px(START)).pr(px(12.0)).bg(ink.l.ink.opacity(0.04)).text_size(px(11.0)).text_color(ink.l.soft)
        .child(div().min_w_0().truncate().child(words));
    if hidden == 0 { return row.into_any_element(); }
    row.child(div().absolute().left_0().w(px(GUTTER)).top_0().bottom_0().flex().items_center().justify_end().child(glyph("arrow.up.and.line.horizontal.and.arrow.down", 12.0, ink.l.soft)))
        .cursor_pointer().says(t!("Archivo completo"), "")
        .on_click(cx.listener(move |room, _, _, cx| expand(room, &path, cx))).into_any_element()
}
/// The colours of the code and the piece that changed, over one of the pieces its line is cut in.
pub(crate) fn paint(cut: (usize, usize), spans: &[(Range<usize>, Tone)], mark: Option<(usize, usize)>, tint: Option<Hsla>, ink: &Ink) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut edges = vec![cut.0, cut.1];
    edges.extend(spans.iter().flat_map(|s| [s.0.start, s.0.end]).chain(mark.into_iter().flat_map(|m| [m.0, m.1])).filter(|e| *e > cut.0 && *e < cut.1));
    edges.sort_unstable();
    edges.dedup();
    edges.windows(2).filter_map(|e| {
        let color = spans.iter().find(|s| s.0.start <= e[0] && e[1] <= s.0.end).map(|s| crate::scenery::legible(colour(s.1, ink.dark, ink.l), ink.ground, ink.dark));
        let background = mark.filter(|m| m.0 <= e[0] && e[1] <= m.1).and(tint).map(|t| t.opacity(0.34));
        (color.is_some() || background.is_some()).then(|| (e[0] - cut.0..e[1] - cut.0, HighlightStyle { color, background_color: background, ..Default::default() }))
    }).collect()
}
/// `only` is the side to show, when it goes alone.
#[allow(clippy::too_many_arguments)]
fn code(room: &mut Room, at: usize, path: &str, i: usize, only: Option<bool>, width: f32, ink: &Ink, cx: &mut Context<Room>) -> AnyElement {
    let s = &mut room.parts.review;
    let Some(patch) = s.patches.get(path).cloned() else { return div().into_any_element() };
    let Some(pair) = patch.get(i).cloned() else { return div().into_any_element() };
    let extension = Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let language = crate::cards::code::language(Path::new(path)).map_or(extension.clone(), str::to_owned);
    // Text to read is cut between words. Code is cut anywhere.
    let prose = ["md", "markdown", "mdx", "txt"].contains(&extension.as_str());
    let columns = ((((if only.is_some() { width } else { (width - 1.0) / 2.0 } - START - TAIL).max(40.0) + 0.01) / ink.advance).floor() as usize).max(1);
    // Without wrapping, a line is one piece that slides under its number.
    let (columns, across) = if crate::cards::code::wraps() { (columns, 0.0) } else { (usize::MAX, s.across) };
    if s.spans.len() > 400 { s.spans.clear(); }
    let colours = [true, false].map(|old| {
        let kept = s.spans.entry((path.to_owned(), old)).or_insert_with(|| (patch.clone(), Rc::new(crate::cards::code::column(&patch, old, &language))));
        if !Rc::ptr_eq(&kept.0, &patch) { *kept = (patch.clone(), Rc::new(crate::cards::code::column(&patch, old, &language))); }
        kept.1.clone()
    });
    let picked = s.pick.as_ref().filter(|p| p.path == path && p.rows().contains(&i)).map(|p| p.old);
    let half = |line: &Option<Line>, old: bool, cx: &mut Context<Room>| {
        let other = line.is_none();
        let target = path.to_owned();
        // Nothing on that side: the line there is on the other one.
        let side = old ^ other;
        let base = div().id((if old { "was" } else { "is" }, at)).flex_1().min_w_0().relative().overflow_hidden().pl(px(START)).py(px(PAD)).flex().flex_col()
            .font(ink.mono.clone()).text_size(px(crate::coding::points() as f32)).line_height(px(line_tall())).whitespace_nowrap().min_h(px(line_tall() + PAD * 2.0))
            .on_mouse_down(MouseButton::Left, { let target = target.clone(); cx.listener(move |room, e: &MouseDownEvent, window, cx| press(room, &target, i, side, false, e.modifiers.shift, window, cx)) })
            .on_mouse_down(MouseButton::Right, { let target = target.clone(); cx.listener(move |room, e: &MouseDownEvent, window, cx| menu(room, &target, i, side, e.position, window, cx)) })
            .on_mouse_move({ let target = target.clone(); cx.listener(move |room, e: &MouseMoveEvent, _, cx| if e.pressed_button == Some(MouseButton::Left) { drag(room, &target, i, cx) }) });
        let Some(line) = line else { return base.bg(ink.l.ink.opacity(0.035)) };
        let tint = match line.kind { Kind::Added => Some(ink.more), Kind::Removed => Some(ink.less), _ => None };
        // A line that did not change belongs to the selection of either side.
        let chosen = picked.is_some_and(|p| p == old || only.is_some() && tint.is_none());
        let spans = &colours[usize::from(!old)][i];
        let number = if old { line.old } else { line.new };
        let group = SharedString::from(format!("{old} {at}"));
        base.when_some(tint, |d, t| d.bg(t.opacity(0.11)))
            .when(chosen, |d| d.child(div().absolute().inset_0().bg(ink.accent.opacity(0.24))))
            .children(tint.filter(|_| !chosen).map(|t| t.opacity(0.8)).or(chosen.then_some(ink.accent)).map(|c| div().absolute().left_0().top_0().bottom_0().w(px(3.0)).bg(c)))
            .child(div().w_full().overflow_hidden().child(div().ml(px(-across)).flex().flex_col().children(review::wrap(&line.shown, columns, prose).into_iter().map(|cut| div().h(px(line_tall())).flex_none()
                .child(StyledText::new(line.shown[cut.0..cut.1].to_owned()).with_highlights(paint(cut, spans, line.mark, tint, ink)))))))
            // The number, which turns into the button that comments the line under the pointer.
            .child(crate::feel::stir((if old { "gutter-was" } else { "gutter-is" }, at), div().id((if old { "gutter-was" } else { "gutter-is" }, at)).group(group.clone()).absolute().left_0().top_0().bottom_0().w(px(GUTTER + 4.0)).cursor_pointer()
                .child(div().absolute().top(px(PAD)).left_0().w(px(GUTTER)).h(px(line_tall())).flex().items_center().justify_end().text_size(px(10.5))
                    .text_color(tint.unwrap_or(if chosen { ink.l.ink } else { ink.l.faint })).group_hover(group.clone(), |s| s.invisible()).children(number.map(|n| n.to_string())))
                .child(div().absolute().top(px(PAD)).right(px(5.0)).h(px(line_tall())).flex().items_center().invisible().group_hover(group, |s| s.visible()).child(glyph("plus.bubble.fill", 14.0, ink.l.ink)))
                .on_mouse_down(MouseButton::Left, cx.listener(move |room, e: &MouseDownEvent, window, cx| { cx.stop_propagation(); press(room, &target, i, side, true, e.modifiers.shift, window, cx) }))))
    };
    let mut all = div().w_full().flex().relative();
    all = match only {
        Some(old) => all.child(half(if old { &pair.left } else { &pair.right }, old, cx)),
        None => { let (left, right) = (half(&pair.left, true, cx), half(&pair.right, false, cx)); all.child(left).child(div().w(px(1.0)).flex_none().bg(ink.l.ink.opacity(0.1))).child(right) }
    };
    let mine = |old: bool| only.is_none_or(|o| o == old || pair.right.as_ref().is_some_and(|l| l.kind == Kind::Same));
    // The small bar beside the selection, once the pointer is let go.
    let s = &room.parts.review;
    if let Some(pick) = s.pick.as_ref().filter(|p| p.path == path && s.writing.is_none() && s.drag.is_none()) {
        let (first, last) = (*pick.rows().start(), *pick.rows().end());
        let fits = s.fits;
        if mine(pick.old) && i == if fits { last } else { first } {
            let x = ((if pick.old || only.is_some() { 0.0 } else { (width - 1.0) / 2.0 + 1.0 }) + START - 8.0).min(width - 372.0).max(2.0);
            let bar = pick_bar(room, ink, cx);
            all = all.child(deferred(div().absolute().left(px(x - 10.0)).map(|d| if fits { d.top(relative(1.0)) } else { d.bottom(relative(1.0)) }).child(bar)));
        }
    }
    all.into_any_element()
}
fn press(room: &mut Room, path: &str, i: usize, old: bool, gutter: bool, shift: bool, window: &mut Window, cx: &mut Context<Room>) {
    let before = room.parts.review.pick.clone();
    let pick = match before.clone().filter(|p| shift && p.path == path) { Some(mut p) => { p.to = i; p } None => Pick { path: path.to_owned(), old, from: i, to: i } };
    if let Some(focus) = &room.parts.review.focus { window.focus(focus, cx); }
    select(room, Some(pick), cx);
    room.parts.review.drag = Some((before, gutter));
    cx.notify();
}
fn drag(room: &mut Room, path: &str, i: usize, cx: &mut Context<Room>) {
    let s = &room.parts.review;
    if s.drag.is_none() { return; }
    if let Some(mut pick) = s.pick.clone().filter(|p| p.path == path && p.to != i) { pick.to = i; select(room, Some(pick), cx); }
}
/// The pointer is let go.
pub fn release(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some((before, gutter)) = room.parts.review.drag.take() else { return };
    let one = room.parts.review.pick.as_ref().is_some_and(|p| p.from == p.to);
    // On the number it goes straight to writing. A second click on the same line lets it go.
    if gutter { write(room, Some(Writing::Note), window, cx) } else if one && before == room.parts.review.pick { select(room, None, cx) }
    cx.notify();
}
fn menu(room: &mut Room, path: &str, i: usize, old: bool, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    if !room.parts.review.pick.as_ref().is_some_and(|p| p.path == path && p.old == old && p.rows().contains(&i)) { select(room, Some(Pick { path: path.to_owned(), old, from: i, to: i }), cx); }
    let me = cx.weak_entity();
    let does = |run: fn(&mut Room, &mut Window, &mut Context<Room>)| { let me = me.clone(); move |window: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| run(room, window, cx)); } };
    let entries = vec![
        Entry::row(t!("Comentar"), does(|room, window, cx| write(room, Some(Writing::Note), window, cx))).icon("message-square"),
        Entry::row(t!("Preguntar"), does(|room, window, cx| write(room, Some(Writing::Question), window, cx))).icon("message-circle-question-mark"),
        Entry::row(t!("Llevar al chat"), does(carry)).icon("quote"),
        Entry::row(t!("Copiar"), does(|room, _, cx| copy(room, cx))).icon("copy"),
    ];
    crate::typing::menu::open(entries, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx);
}
/// The keys of the list, once a line has been pressed.
pub fn key(room: &mut Room, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Room>) {
    let k = &e.keystroke;
    if k.modifiers.alt && (k.key == "up" || k.key == "down") { cx.stop_propagation(); return step(room, if k.key == "up" { -1 } else { 1 }, cx); }
    if room.parts.review.writing.is_some() { return; }
    let Some(mut pick) = room.parts.review.pick.clone() else { return };
    match k.key.as_str() {
        "escape" => select(room, None, cx),
        "enter" => write(room, Some(Writing::Note), window, cx),
        "c" if k.modifiers.secondary(cx) => copy(room, cx),
        "up" | "down" => {
            let s = &room.parts.review;
            let Some(pairs) = s.patches.get(&pick.path) else { return };
            let by: isize = if k.key == "down" { 1 } else { -1 };
            let mut next = pick.to as isize + by;
            let there = |n: isize| pairs.get(n as usize).filter(|_| n >= 0);
            while there(next).is_some_and(|p| p.gap() || if pick.old { p.left.is_none() } else { p.right.is_none() }) { next += by; }
            if there(next).is_none() { return cx.stop_propagation(); }
            pick.to = next as usize;
            if !k.modifiers.shift { pick.from = pick.to; }
            if let Some(row) = row_of(s, &pick.path, pick.to, pick.old) { s.list.scroll_to_reveal_item(row); }
            select(room, Some(pick), cx);
        }
        _ => return,
    }
    cx.stop_propagation();
}

/// What can be done with the selected lines.
fn pick_bar(room: &Room, ink: &Ink, cx: &mut Context<Room>) -> AnyElement {
    let l = ink.l;
    let count = picked(&room.parts.review).map_or(1, |p| p.to - p.from + 1);
    let button = |id: &'static str, title: &'static str, symbol: &'static str, help: &'static str, words: bool| {
        let face = tap(id, move |p, _, _| div().h(px(26.0 * p.scale)).px(px(9.0)).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(if p.held { 0.16 } else { 0.09 * p.light }))
            .child(glyph(symbol, 14.0 * p.scale, l.ink)).when(words, |d| d.child(div().text_size(px(12.0 * p.scale)).font_weight(FontWeight::MEDIUM).child(title)))).h(px(26.0)).aria_label(title);
        (face, help)
    };
    let tipped = |(face, help): (crate::feel::Tap, &'static str)| div().id(help).flex().flex_none().says(help, "").child(face);
    // A step over the sheet, whatever its colour.
    let ground = if ink.dark { crate::feel::tint(ink.ground, white(), 0.09) } else { crate::feel::tint(ink.ground, black(), 0.075) };
    let (note, ask, to, copied) = (button("pick-note", t!("Comentar"), "text.bubble", t!("Deja una nota para enviarla con las demás (Intro)"), true),
        button("pick-ask", t!("Preguntar"), "questionmark.bubble", t!("Pregunta y responde aquí mismo"), true),
        button("pick-chat", t!("Al chat"), "text.quote", t!("Lleva estas líneas al chat para seguir escribiendo allí"), true),
        button("pick-copy", t!("Copiar"), "doc.on.doc", t!("Copiar (⌘C)"), false));
    div().p(px(10.0)).child(div().flex().flex_none().items_center().gap(px(1.0)).p(px(3.0)).rounded(crate::look::corner::TILE).bg(ground).border_1().border_color(l.ink.opacity(0.14)).occlude()
        .shadow(vec![shadow(0.2, 8.0, 3.0)])
        .whitespace_nowrap().text_color(l.ink)
        .child(div().pl(px(10.0)).pr(px(5.0)).text_size(px(11.0)).text_color(l.soft).child(if count == 1 { t!("1 línea").to_owned() } else { tf!("{n} líneas", n = count) }))
        .child(tipped((note.0.on_click(cx.listener(|room, _, window, cx| write(room, Some(Writing::Note), window, cx))), note.1)))
        .child(tipped((ask.0.on_click(cx.listener(|room, _, window, cx| write(room, Some(Writing::Question), window, cx))), ask.1)))
        .child(tipped((to.0.on_click(cx.listener(|room, _, window, cx| carry(room, window, cx))), to.1)))
        .child(tipped((copied.0.on_click(cx.listener(|room, _, _, cx| { copy(room, cx); select(room, None, cx); })), copied.1))))
        .into_any_element()
}
/// A card under the lines it talks about.
pub(super) fn under(ink: &Ink, card: impl IntoElement) -> AnyElement {
    div().w_full().pl(px(START - 8.0)).pr(px(14.0)).py(px(6.0)).child(div().w_full().max_w(px(640.0)).px(px(12.0)).py(px(9.0)).rounded(px(12.0))
        .bg(ink.l.ink.opacity(0.05)).border_1().border_color(ink.l.ink.opacity(0.10)).text_size(px(12.5)).child(card)).into_any_element()
}
fn note_row(room: &Room, id: u64, ink: &Ink, cx: &mut Context<Room>) -> AnyElement {
    let Some(note) = room.parts.review.notes.iter().find(|n| n.id == id) else { return div().into_any_element() };
    let l = ink.l;
    let place = note.last.map(|_| { let place = note.place(); let mut all = place.chars(); all.next().map(|c| c.to_uppercase().chain(all).collect::<String>()).unwrap_or_default() });
    under(ink, div().flex().items_start().gap(px(8.0)).line_height(px(17.0))
        .child(div().h(px(17.0)).flex().items_center().child(glyph("text.bubble.fill", 16.0, l.ink)))
        .child(div().flex_1().min_w_0().child(note.text.clone()))
        .children(place.map(|p| div().flex_none().text_size(px(11.0)).text_color(l.soft).child(p)))
        .child(crate::feel::stir(("drop-note", id as usize), div().id(("drop-note", id as usize)).h(px(17.0)).flex().items_center().cursor_pointer().child(glyph("xmark", 14.0, l.soft))
            .says(t!("Quitar el comentario"), "")
            .on_click(cx.listener(move |room, _, _, cx| { let s = &mut room.parts.review; s.notes.retain(|n| n.id != id); s.stale = true; cx.notify(); })))))
}
/// Where a comment or a question about the selected lines is written.
fn write_row(room: &Room, ink: &Ink, cx: &mut Context<Room>) -> AnyElement {
    let s = &room.parts.review;
    let (l, asks, empty) = (ink.l, s.writing == Some(Writing::Question), drafted(room, cx).is_empty());
    let Some(draft) = s.draft.clone() else { return div().into_any_element() };
    let word = |id: &'static str, text: &'static str, color: Hsla, off: bool| div().id(id).flex().items_center().gap(px(4.0)).text_color(color).when(off, |d| d.opacity(0.4)).when(!off, |d| d.cursor_pointer()).child(text);
    let carry = crate::feel::stir("write-carry", div().id("write-carry").flex().flex_none().items_center().gap(px(4.0)).cursor_pointer().text_color(l.soft).child(glyph("text.quote", 14.0, l.soft)).child(if asks { t!("Enviar al chat") } else { t!("Llevar al chat") })
        .says(if asks { t!("Que responda en la conversación") } else { t!("Citar en el chat") }, crate::speech::tip::hot("⌘↩")).on_click(cx.listener(|room, _, window, cx| forward(room, window, cx))));
    // The three fit in the narrowest panel: what closes it is in its corner.
    under(ink, div().relative().flex().flex_col().gap(px(5.0))
        .child(field(&draft).mr(px(18.0)).capture_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" { cx.stop_propagation(); write(room, None, window, cx) })))
        .child(div().flex().flex_wrap().items_center().gap_x(px(14.0)).gap_y(px(6.0)).text_size(px(12.0))
            .child(carry)
            .child(word("write-other", if asks { t!("Como nota") } else { t!("Preguntar") }, l.soft, empty).flex_none().on_click(cx.listener(move |room, _, window, cx| if !empty { if asks { add_note(room, cx) } else { question(room, window, cx) } })))
            .child(word("write-main", if asks { t!("Preguntar") } else { t!("Añadir nota") }, if empty { l.faint } else { ink.accent }, empty).flex_none().ml_auto().font_weight(FontWeight::SEMIBOLD)
                .on_click(cx.listener(move |room, _, window, cx| if !empty { if asks { question(room, window, cx) } else { add_note(room, cx) } }))))
        .child(crate::feel::stir("write-cancel", shut("write-cancel", t!("Cancelar"), &l).on_click(cx.listener(|room, _, window, cx| write(room, None, window, cx))))))
}
/// Where it is written, its words in line with those of the card: the field has a margin of its own.
pub(super) fn field(draft: &Entity<gpui_component::input::TextareaState>) -> Div { div().mx(px(-10.0)).my(px(-3.0)).text_size(px(13.0)).child(Textarea::new(draft).appearance(false)) }
/// What closes a card, in its corner.
pub(super) fn shut(id: &'static str, name: &'static str, l: &Look) -> Stateful<Div> {
    div().id(id).absolute().top(px(-2.0)).right(px(-4.0)).size(px(20.0)).flex().items_center().justify_center().rounded(crate::look::corner::SMALL).cursor_pointer().hover({ let fill = l.ink.opacity(0.08); move |s| s.bg(fill) }).child(glyph("xmark", 12.0, l.soft)).aria_label(name)
}

/// The name of a file over its lines. A click hides them.
pub fn heading(room: &Room, f: usize, place: &'static str, ink: &Ink, cx: &mut Context<Room>) -> AnyElement {
    let s = &room.parts.review;
    let Some(file) = s.files.get(f).cloned() else { return div().into_any_element() };
    let l = ink.l;
    let (closed, back, count) = (s.folded.contains(&file.path) || all_lost(s), back(s, &file.path), s.notes.iter().filter(|n| n.path == file.path).count());
    let (folder, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
    let path = file.path.clone();
    let main = crate::feel::stir((place, f), div().id((place, f)).flex_1().min_w_0().h_full().flex().items_center().gap(px(8.0)).cursor_pointer()
        .child(div().w(px(12.0)).flex_none().flex().justify_center().child(glyph(if closed { "chevron.right" } else { "chevron.down" }, 12.0, l.soft)))
        .child(div().min_w_0().flex().items_center().gap(px(6.0)).when(back, |d| d.opacity(0.6))
            .child(match compare::sort(&file.path) { Some(compare::Sort::Page) => glyph("file-text", 14.0, l.soft).into_any_element(), Some(_) => glyph("image", 14.0, l.soft).into_any_element(), None => brand::badge(&file.path, 15.0, cx) })
            // The folder gives way first: the name is what is looked for.
            .child(div().min_w_0().max_w(px(220.0)).map(|mut d| { d.style().flex_shrink = Some(0.05); d }).truncate().font_weight(FontWeight::MEDIUM).when(back, |d| d.line_through()).when_some(match file.kind.as_str() { "A" => Some(l.good), "D" => Some(l.bad), _ => None }.filter(|_| !back), |d, ink| d.text_color(ink)).child(name.to_owned()))
            .when(!folder.is_empty(), |d| d.child(div().min_w_0().truncate().text_color(l.soft).child(folder.to_owned())))
            .when(back, |d| d.child(div().flex_none().text_color(l.soft).child(t!("Deshecho")))))
        .child(div().flex_1().min_w(px(6.0)))
        .when(count > 0, |d| d.child(div().flex().flex_none().items_center().gap(px(3.0)).child(glyph("text.bubble.fill", 14.0, l.ink)).child(count.to_string())))
        // What is seen as a picture has no lines to count: a letter says whether it came or went.
        .map(|d| match file.kind.as_str() {
            "A" if !back => d.child(div().flex_none().font_weight(FontWeight::MEDIUM).text_color(l.good).child("A")),
            "D" if !back => d.child(div().flex_none().font_weight(FontWeight::MEDIUM).text_color(l.bad).child("D")),
            _ => d,
        })
        .when(!matches!(compare::sort(&file.path), Some(compare::Sort::Raster | compare::Sort::Page)), |d| d.child(super::page::counts(file.added, file.removed, ink)))
        .says(if closed { tf!("Mostrar {path}", path = file.path) } else { tf!("Ocultar {path}", path = file.path) }, "")
        .on_click(cx.listener(move |room, _, _, cx| fold(room, &path, cx))));
    let (dots, menu_of, large) = (file.path.clone(), file.path.clone(), file.path.clone());
    let small = |id: &'static str, icon: &'static str, tip: &'static str, on: bool| div().id((id, f)).w(px(20.0)).h(px(20.0)).flex_none().flex().items_center().justify_center().child(glyph(icon, 14.0, if on { l.soft } else { l.ink.opacity(0.2) }).bold(false)).when(on, |d| d.cursor_pointer().says(tip, ""));
    let here = file.kind != "D";
    let whole = s.source.as_ref().map(|s| Path::new(&s.folder).join(&file.path));
    let compared = compare::sort(&file.path).map(|_| crate::feel::stir((if place == "row" { "large" } else { "large-stuck" }, f), small("large", "image", t!("Comparar en grande"), true).on_click(cx.listener(move |room, _, window, cx| super::look_at(room, &large, window, cx)))));
    let open = small("open-file", "arrow-up-right", t!("Abrir archivo"), here).when_some(whole.filter(|_| here), |d, at| d.on_click(move |_, _, cx| cx.open_with_system(&at)));
    let line = l.ink.opacity(0.06);
    div().relative().w_full().h(px(HEADING)).bg(ink.ground).text_size(px(11.5))
        .child(div().absolute().inset_0().bg(l.ink.opacity(0.05)))
        .child(div().absolute().left_0().right_0().top_0().h(px(1.0)).bg(line)).child(div().absolute().left_0().right_0().bottom_0().h(px(1.0)).bg(line))
        .child(div().relative().size_full().flex().items_center().gap(px(4.0)).pl(px(12.0)).pr(px(10.0)).child(main).child(div().w(px(2.0)).flex_none()).children(compared).child(crate::feel::stir((if place == "row" { "open" } else { "open-stuck" }, f), open))
            .child(crate::feel::stir(("options", f), div().id(("options", f)).w(px(22.0)).h(px(20.0)).flex_none().flex().items_center().justify_center().cursor_pointer().child(glyph("ellipsis", 14.0, l.soft))
                .says(t!("Opciones del archivo"), "")
                .on_click(cx.listener(move |room, e: &ClickEvent, window, cx| file_menu(room, &dots, e.position(), window, cx))))))
        .on_mouse_down(MouseButton::Right, cx.listener(move |room, e: &MouseDownEvent, window, cx| file_menu(room, &menu_of, e.position, window, cx)))
        .into_any_element()
}
fn file_menu(room: &mut Room, path: &str, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    let s = &room.parts.review;
    let (Some(source), Some(file)) = (s.source.as_ref(), s.files.iter().find(|f| f.path == path)) else { return };
    let url = Path::new(&source.folder).join(path);
    let (answer, whole, gone, busy) = (source.answer.is_some(), s.full.contains(path) || s.whole, back(s, path), working(room, &source.folder));
    let me = cx.weak_entity();
    let (open, reveal, copy) = (url.clone(), url.clone(), url.to_string_lossy().into_owned());
    let mut entries = vec![
        Entry::row(t!("Abrir archivo"), move |_, cx| cx.open_with_system(&open)).icon("external-link").enabled(file.kind != "D"),
        Entry::row(if cfg!(windows) { t!("Mostrar en el Explorador") } else { t!("Mostrar en Finder") }, move |_, cx| cx.reveal_path(&reveal)).icon("folder-open"),
        Entry::row(t!("Copiar ruta"), move |_, cx| crate::shortcuts::copy(copy.clone(), cx)).icon("copy"),
    ];
    if !whole {
        let (me, path) = (me.clone(), path.to_owned());
        entries.push(Entry::row(t!("Archivo completo"), move |_, cx| { let _ = me.update(cx, |room, cx| expand(room, &path, cx)); }).icon("unfold-vertical"));
    }
    if answer {
        let path = path.to_owned();
        entries.push(Entry::line());
        entries.push(Entry::row(t!("Deshacer solo este archivo"), move |_, cx| { let _ = me.update(cx, |room, cx| undo(room, Some(path.clone()), cx)); }).icon("undo").enabled(!busy && !gone));
    }
    crate::typing::menu::open(entries, Bounds::new(point(at.x - px(11.0), at.y - px(10.0)), size(px(22.0), px(20.0))), true, window, cx);
}

#[cfg(test)]
mod tests {
    // Not all of `super`: gpui has a `test` of its own.
    use super::{Columns, Kind, Line, Row, is_line, single};
    #[test]
    fn the_columns_are_the_ones_chosen() {
        assert!(Columns::Auto.single(400.0) && !Columns::Auto.single(700.0) && Columns::One.single(700.0) && !Columns::Two.single(400.0));
        for c in [Columns::Auto, Columns::One, Columns::Two] { assert_eq!(Columns::named(c.key()), c); }
    }
    use bruh_core::review::Pair;
    #[test]
    fn a_narrow_panel_puts_what_went_over_what_came() {
        let line = |kind, old, new| Some(Line { kind, old, new, text: String::new(), shown: String::new(), mark: None });
        let same = |n| Pair { left: line(Kind::Same, Some(n), Some(n)), right: line(Kind::Same, Some(n), Some(n)) };
        let pairs = [same(1),
            Pair { left: line(Kind::Removed, Some(2), None), right: line(Kind::Added, None, Some(2)) },
            Pair { left: None, right: line(Kind::Added, None, Some(3)) },
            same(4)];
        let rows = single(0, &pairs);
        assert!(rows == [Row::One(0, 0, false), Row::One(0, 1, true), Row::One(0, 1, false), Row::One(0, 2, false), Row::One(0, 3, false)]);
        // A line that did not change answers for both sides; one that did, only for its own.
        assert!(is_line(&rows[0], &pairs, 0, true) && is_line(&rows[0], &pairs, 0, false));
        assert!(is_line(&rows[1], &pairs, 1, true) && !is_line(&rows[1], &pairs, 1, false) && !is_line(&rows[2], &pairs, 1, true));
    }
}
