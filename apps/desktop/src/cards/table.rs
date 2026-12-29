//! A table of an answer (`TableBlock.swift`): a thin frame, a quiet header with a symbol for what each column holds, and lines
//! only between rows.
use crate::speech::tip::Named as _;
use super::Answer;
use crate::math::{self, find};
use crate::{feel::{tap, tint}, look::*};
use gpui::{prelude::*, *};
use gpui_component::{menu::{ContextMenuExt, PopupMenuItem}, text::TextView};
use regex::Regex;
use std::sync::LazyLock;

pub struct Table {
    pub rows: Vec<Vec<String>>,
    /// What each column would take, and the width the table had in the last frame.
    natural: Vec<f32>,
    pub width: f32,
    /// The column it is in order of, and whether from the greatest down. Without one, as it was written.
    pub order: Option<(usize, bool)>,
}
/// From this many rows on there is something to put in order.
const SORTED: usize = 3;
impl Table {
    pub fn new(rows: Vec<Vec<String>>) -> Table { Table { rows, natural: vec![], width: 700.0, order: None } }
    /// First up, then down, then as it was.
    pub fn turn(&mut self, column: usize) { self.order = match self.order { Some((c, false)) if c == column => Some((column, true)), Some((c, true)) if c == column => None, _ => Some((column, false)) }; }
    /// The rows as they are seen, with their head.
    pub fn seen(&self) -> Vec<Vec<String>> {
        let Some((column, down)) = self.order else { return self.rows.clone() };
        let mut rows = self.rows.clone();
        if rows.len() < 2 { return rows; }
        let known = sums(&self.rows, column);
        let key = |r: &Vec<String>| r.get(column).map(|c| plain(c).trim().to_lowercase()).unwrap_or_default();
        rows[1..].sort_by(|a, b| {
            let (a, b) = (key(a), key(b));
            // What is not known stays at the end either way.
            let gone = |t: &str| matches!(t, "" | "-" | "—" | "–" | "n/a");
            match (gone(&a), gone(&b)) { (true, true) => return std::cmp::Ordering::Equal, (true, false) => return std::cmp::Ordering::Greater, (false, true) => return std::cmp::Ordering::Less, _ => {} }
            let by = if known { amount(&a).unwrap_or(0.0).total_cmp(&amount(&b).unwrap_or(0.0)) } else { folded(&a).cmp(&folded(&b)) };
            if down { by.reverse() } else { by }
        });
        rows
    }
}
fn folded(text: &str) -> String { text.chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', c => c }).collect() }
/// Whether every cell of a column is a figure that can be compared.
fn sums(rows: &[Vec<String>], column: usize) -> bool {
    let mut all = rows.iter().skip(1).filter_map(|r| r.get(column)).map(|c| plain(c)).filter(|c| !matches!(c.trim(), "" | "-" | "—" | "–")).peekable();
    // The same unit in all: 2 GB and 900 MB are not put in order by their figures.
    let unit = |c: &str| c.chars().filter(|c| c.is_alphabetic()).collect::<String>();
    let first = all.peek().map(|c| unit(c));
    first.is_some() && all.all(|c| amount(&c).is_some() && Some(unit(&c)) == first)
}
/// The figure of a cell as it is written in the language of the app: «1.234,5 €», «−3 %», «7/10».
fn amount(cell: &str) -> Option<f64> {
    static FIGURE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^\d+−-]{0,4}([+−-]?)[^\d]{0,4}(\d[\d.,\s\u{a0}]*)\s?(?:/\s?\d+|[^\d]{0,8})$").unwrap());
    let m = FIGURE.captures(cell.trim())?;
    let figure: String = m[2].chars().filter(|c| !c.is_whitespace()).collect();
    let figure = figure.trim_end_matches(['.', ',']);
    let last = figure.rfind(['.', ',']);
    // One sign with three figures after it is of thousands; any other, of decimals.
    let both = figure.contains('.') && figure.contains(',');
    let many = figure.matches(['.', ',']).count() > 1 && !both;
    let clean = match last { Some(at) if both || !many && figure.len() - at != 4 || figure.starts_with("0") && !many => format!("{}.{}", figure[..at].replace(['.', ','], ""), &figure[at + 1..]), _ => figure.replace(['.', ','], "") };
    clean.parse::<f64>().ok().map(|n| if matches!(&m[1], "-" | "−") { -n } else { n })
}

/// Without the marks of Markdown. The signs of a formula are not marks: it stays as it was written.
pub fn plain(cell: &str) -> String {
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]*)\]\([^)]*\)").unwrap());
    let bare = |words: &str| LINK.replace_all(words, "$1").replace("**", "").replace("__", "").replace(['*', '`'], "").replace('\t', " ");
    let (mut out, mut from) = (String::new(), 0);
    for (range, _) in find::spans(cell) {
        out.push_str(&bare(&cell[from..range.start]));
        out.push_str(&cell[range.clone()]);
        from = range.end;
    }
    out.push_str(&bare(&cell[from..]));
    out
}
/// The words of a cell without its formulas, and the pixels these take at its size.
fn drawn(cell: &str, size: f32) -> (String, f32) {
    let (mut words, mut wide, mut from) = (String::new(), 0.0, 0);
    for (range, found) in find::spans(cell) {
        let Some(set) = math::set(found.tex, false) else { continue };
        words.push_str(&cell[from..range.start]);
        wide += set.width * size * math::INLINE + 2.0;
        from = range.end;
    }
    words.push_str(&cell[from..]);
    (plain(&words), wide)
}
pub fn tabbed(rows: &[Vec<String>]) -> String { rows.iter().map(|r| r.iter().map(|c| plain(c)).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n") }
pub fn markdown(rows: &[Vec<String>]) -> String {
    let Some(head) = rows.first() else { return String::new() };
    let line = |c: &[String]| format!("| {} |", c.join(" | "));
    let dashes = vec!["---".to_owned(); head.len()];
    [line(head), line(&dashes)].into_iter().chain(rows[1..].iter().map(|r| line(r))).collect::<Vec<_>>().join("\n")
}
/// A value with its maximum: «82 %», «7/10» or «4,5 / 5».
pub fn score(text: &str) -> Option<(f64, f64)> {
    static SCORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{1,3}(?:[.,]\d+)?)\s?(?:%|/\s?(5|10|20|100))$").unwrap());
    let m = SCORE.captures(text.trim())?;
    let value: f64 = m[1].replace(',', ".").parse().ok()?;
    let most = m.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(100.0);
    (value <= most).then_some((value, most))
}
/// The columns whose figures are a mark out of a maximum. «15 %» alone may be a growth or a discount, where more is not better
/// and a row of red steps would say what it is not: a percentage counts only under a title that says it is one.
fn marks(rows: &[Vec<String>]) -> Vec<bool> {
    static TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"avance|progres|complet|puntua|puntaje|\bnotas?\b|score|rating|valoraci|calificaci|cobertura|coverage|acierto|accuracy|calidad|quality|bateria|battery|satisfac|cumplim|进度|完成|评分").unwrap());
    let count = rows.iter().map(Vec::len).max().unwrap_or(0);
    (0..count).map(|j| {
        let title = folded(&rows.first().and_then(|r| r.get(j)).map(|t| plain(t).to_lowercase()).unwrap_or_default());
        let mut cells = rows.iter().skip(1).filter_map(|r| r.get(j)).map(|c| c.trim()).filter(|c| !matches!(*c, "" | "-" | "—" | "–")).peekable();
        cells.peek().is_some() && cells.all(|c| score(c).is_some() && (!c.ends_with('%') || TITLE.is_match(&title)))
    }).collect()
}
const SYMBOLS: [(&str, &str); 19] = [
    ("archivo|documento|fichero|file", "file-text"), ("carpeta|ruta|path", "folder"), ("fecha|cuando|dia|plazo|date", "calendar"), ("hora|tiempo|duracion|time", "clock"),
    ("persona|responsable|autor|cliente|contacto|nombre|name|quien", "user"), ("empresa|compania|marca|company", "building-2"), ("precio|coste|costo|importe|total|gasto|price|cost", "credit-card"),
    ("estado|status|resultado", "circle-dashed"), ("puntuacion|nota|score|avance|progreso", "chart-column"), ("enlace|web|url|link|fuente", "link"), ("correo|email|mail", "mail"), ("lugar|ciudad|pais|ubicacion", "map-pin"),
    ("modelo|model", "cpu"), ("app|aplicacion|herramienta|servicio|conector", "layout-grid"), ("tarea|paso|accion|pendiente", "list-checks"), ("cantidad|numero|#|total|tamano", "hash"), ("tipo|categoria|formato", "tag"), ("descripcion|detalle|motivo|que es|notas?", "text-align-start"), ("$^", ""),
];
pub fn symbol(title: &str) -> Option<&'static str> {
    static ALL: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| SYMBOLS.iter().filter(|s| !s.1.is_empty()).map(|s| (Regex::new(&format!(r"\b(?:{})", s.0)).unwrap(), s.1)).collect());
    let key: String = title.to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', 'ñ' => 'n', c => c }).collect();
    ALL.iter().find(|s| s.0.is_match(&key)).map(|s| s.1)
}
/// Columns as wide as what they hold. When they do not fit, the widest give way first.
pub fn share(natural: &[f32], total: f32) -> Vec<f32> {
    let sum: f32 = natural.iter().sum();
    if sum <= 0.0 { return natural.to_vec(); }
    if sum <= total { return natural.iter().map(|n| n + (total - sum) * n / sum).collect(); }
    let mut widths = natural.to_vec();
    let mut open: Vec<usize> = (0..natural.len()).collect();
    let mut left = total;
    while !open.is_empty() {
        let each = left / open.len() as f32;
        let small: Vec<usize> = open.iter().copied().filter(|&i| natural[i] <= each).collect();
        if small.is_empty() { for &i in &open { widths[i] = each; } break; }
        for i in small { left -= natural[i]; open.retain(|&o| o != i); }
    }
    widths
}

/// The width one line of these words takes.
pub fn measure(text: &str, size: f32, weight: FontWeight, window: &mut Window) -> f32 {
    if text.is_empty() { return 0.0; }
    let mut font = window.text_style().font();
    font.weight = weight;
    let run = TextRun { len: text.len(), font, color: black(), background_color: None, underline: None, strikethrough: None };
    f32::from(window.text_system().shape_line(text.to_owned().into(), px(size), &[run], None).width)
}
/// The width of a file-name chip cell (`badge` + gap + padding + mono label) so narrow tables do not clip it needlessly.
fn measure_chip(name: &str, window: &mut Window) -> f32 {
    let mut font = window.text_style().font();
    font.family = super::mono().into();
    let run = TextRun { len: name.len(), font, color: black(), background_color: None, underline: None, strikethrough: None };
    f32::from(window.text_system().shape_line(name.to_owned().into(), px(12.0), &[run], None).width) + 28.0
}
/// The columns that are only numbers: they read from the right, as in a sheet. Not the ones that are scores, which have a bar.
pub fn right(rows: &[Vec<String>]) -> Vec<bool> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[~≈<>+−-]?\s?(?:US)?[$€£¥]?\s?\d[\d.,\s]*(?:\s?(?:%|[$€£¥]|[\p{L}/]{1,4}))?$").unwrap());
    let marks = marks(rows);
    (0..marks.len()).map(|j| {
        let mut all = rows.iter().skip(1).filter_map(|r| r.get(j)).map(|c| c.replace('*', "")).filter(|c| !matches!(c.trim(), "" | "-" | "—" | "–")).peekable();
        !marks[j] && all.peek().is_some() && all.all(|c| NUMBER.is_match(c.trim()))
    }).collect()
}
fn columns(table: &Table) -> usize { table.rows.iter().map(Vec::len).max().unwrap_or(0) }

pub fn copy_rows(rows: &[Vec<String>], cx: &mut App) { crate::shortcuts::copy(tabbed(rows), cx); }

/// One small button of the corner of a block.
fn face(id: impl Into<ElementId>, icon: &'static str, tip: &'static str, cx: &App) -> crate::feel::Tap {
    let l = Look::of(cx);
    tap(id, move |p, _, _| {
        div().w(px(24.0 * p.scale)).h(px(22.0 * p.scale)).flex().items_center().justify_center().rounded(px(7.0)).relative().child(crate::frost::frosted(7.0, 0.0, l.paper.l < 0.5, Vec::new()))
            .child(glyph(icon, 14.0 * p.scale, tint(l.soft, l.ink, p.light)))
    }).w(px(24.0)).h(px(22.0)).says(tip, "").aria_label(tip)
}
pub fn small(id: impl Into<ElementId>, icon: &'static str, tip: &'static str, cx: &App) -> crate::feel::Tap { face(id, icon, tip, cx) }
/// The one that copies, with its check once it has.
pub fn copier(at: usize, tip: &'static str, copied: bool, copy: impl Fn(&mut App) + 'static, cx: &mut Context<Answer>) -> crate::feel::Tap {
    let entity = cx.entity();
    face(("corner", at), if copied { "check" } else { "copy" }, if copied { t!("Copiado") } else { tip }, cx)
        .on_click(move |_, _, cx| { copy(cx); entity.update(cx, |a, cx| a.flash(at, cx)); })
}
/// The buttons of what stands on its own in the chat, at its top right. They show with the pointer over it.
pub fn corners(group: SharedString, always: bool, all: Vec<AnyElement>) -> AnyElement {
    div().absolute().top(px(4.0)).right(px(4.0)).flex().gap(px(3.0)).when(!always, |d| d.opacity(0.0).group_hover(group, |s| s.opacity(1.0))).children(all).into_any_element()
}
pub fn corner(at: usize, group: SharedString, tip: &'static str, copied: bool, copy: impl Fn(&mut App) + 'static, cx: &mut Context<Answer>) -> AnyElement {
    let button = copier(at, tip, copied, copy, cx);
    corners(group, copied, vec![button.into_any_element()])
}

pub fn block(at: usize, table: &mut Table, copied: bool, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let entity = cx.entity();
    let count = columns(table);
    // What is copied is what is seen, in its order.
    let rows = table.seen();
    let group = SharedString::from(format!("table{at}"));
    let inner = canvas_table(at, table, entity.clone(), cx);
    let (all, md) = (rows.clone(), rows.clone());
    let button = corner(at, group.clone(), t!("Copiar la tabla"), copied, move |cx| copy_rows(&rows, cx), cx);
    let shape = div().id(("table", at)).w_full().rounded(px(12.0)).border_1().border_color(l.ink.opacity(0.12)).overflow_hidden();
    // With many columns the table moves sideways instead of breaking each word.
    let framed = if count > 7 { shape.overflow_x_scroll().restrict_scroll_to_axis().child(div().w(px(count as f32 * 120.0)).flex_none().child(inner)) } else { shape.child(inner) };
    // Its button rides the upper edge: inside, it would cover the name of the last column, which is pressed too.
    let button = div().absolute().top(px(-24.0)).right(px(4.0)).size_0().child(button);
    div().relative().w_full().group(group).child(framed).child(button)
        .context_menu(move |menu, _, _| {
            let (all, md) = (all.clone(), md.clone());
            menu.item(PopupMenuItem::new(t!("Copiar la tabla")).on_click(move |_, _, cx| copy_rows(&all, cx)))
                .item(PopupMenuItem::new(t!("Copiar como Markdown")).on_click(move |_, _, cx| crate::shortcuts::copy(markdown(&md), cx)))
        }).into_any_element()
}

fn canvas_table(at: usize, table: &mut Table, entity: Entity<Answer>, cx: &mut Context<Answer>) -> Div {
    let l = Look::of(cx);
    let count = columns(table);
    let wide = if count > 7 { count as f32 * 120.0 } else { table.width };
    let widths = if table.natural.is_empty() { vec![wide / count.max(1) as f32; count] } else { share(&table.natural, wide) };
    let known = !table.natural.is_empty();
    let total = table.rows.len();
    let mut out = div().relative().w_full().flex().flex_col().child(canvas(move |bounds, window, cx| {
        let width = f32::from(bounds.size.width);
        entity.update(cx, |a, cx| {
            let Some(super::blocks::Block::Table(t)) = a.blocks.get_mut(at) else { return };
            if !known || t.natural.is_empty() {
                let count = columns(t);
                let mut natural = vec![0.0f32; count];
                let marks = self::marks(&t.rows);
                for (i, row) in t.rows.iter().enumerate() {
                    for (j, cell) in row.iter().enumerate() {
                        let (words, formulas) = drawn(cell, if i == 0 { 12.0 } else { 13.0 });
                        let wide = formulas + if i == 0 { measure(&words, 12.0, FontWeight::MEDIUM, window) + if symbol(&words).is_some() { 16.0 } else { 0.0 } + if t.rows.len() > SORTED { 12.0 } else { 0.0 } }
                            else if let Some(name) = cell.trim().strip_prefix('`').and_then(|s| s.strip_suffix('`')).filter(|n| crate::speech::file_name(n)) { measure_chip(name, window) }
                            else { measure(&words, 13.0, FontWeight::NORMAL, window) + if marks[j] && score(cell).is_some() { 56.0 } else { 0.0 } };
                        natural[j] = natural[j].max(wide.ceil() + 23.0);
                    }
                }
                t.natural = natural;
                cx.notify();
            }
            if (t.width - width).abs() > 0.5 && width > 0.0 { t.width = width; cx.notify(); }
        });
    }, |_, _, _, _| {}).absolute().inset_0());
    let (right, marks) = (right(&table.rows), marks(&table.rows));
    let sorts = total > SORTED;
    for (i, row) in table.seen().iter().enumerate() {
        let mut line = div().w_full().flex().when(i == 0, |d| d.bg(l.ink.opacity(0.035))).when(i + 1 < total, |d| d.border_b_1().border_color(l.ink.opacity(0.09)));
        for j in 0..count {
            let text = row.get(j).cloned().unwrap_or_default();
            let inner = cell(at, i, j, text, marks[j], l, cx);
            // The head puts the table in order of its column; the arrow says of which and which way.
            let inner = if i == 0 && sorts {
                let order = table.order.filter(|o| o.0 == j).map(|o| o.1);
                // On the side where the column ends, the name stays over its figures.
                crate::feel::stir(("sort", at * 100 + j), div().id(("sort", at * 100 + j)).group("sort").min_w_0().flex().when(right[j], |d| d.flex_row_reverse()).items_center().gap(px(3.0)).cursor_pointer().child(inner)
                    .child(div().flex_none().when(order.is_none(), |d| d.opacity(0.0).group_hover("sort", |s| s.opacity(0.6))).child(glyph(if order == Some(true) { "arrow-down" } else { "arrow-up" }, 12.0, l.soft)))
                    .on_click(cx.listener(move |a, _, _, cx| if let Some(super::blocks::Block::Table(t)) = a.blocks.get_mut(at) { t.turn(j); cx.notify(); }))).into_any_element()
            } else { inner };
            line = line.child(div().w(px(widths[j])).flex_shrink_1().min_w_0().px(px(11.0)).py(px(if i == 0 { 7.0 } else { 9.0 })).flex().items_center().when(right[j], |d| d.justify_end().text_right()).child(inner));
        }
        out = out.child(line);
    }
    out
}

fn cell(at: usize, i: usize, j: usize, text: String, mark: bool, l: Look, cx: &mut Context<Answer>) -> AnyElement {
    if !find::spans(&text).is_empty() {
        let size = if i == 0 { 12.0 } else { 13.0 };
        let formulas = crate::speech::formulas(&format!("cell {}-{at}", cx.entity_id()), i * 40 + j, &text, size, cx);
        return div().w_full().min_w_0().text_size(px(size)).line_height(px(19.0)).when(i == 0, |d| d.font_weight(FontWeight::MEDIUM).text_color(l.soft)).child(formulas).into_any_element();
    }
    if i == 0 {
        let words = text.replace('*', "");
        return div().min_w_0().flex().items_center().gap(px(5.0)).text_size(px(12.0)).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft)
            .when_some(symbol(&words), |d, s| d.child(glyph(s, 14.0, l.faint))).child(div().min_w_0().child(words)).into_any_element();
    }
    if let Some((value, most)) = score(&text).filter(|_| mark) {
        return div().flex().items_center().gap(px(8.0)).text_size(px(13.0)).line_height(px(18.0)).child(div().flex_none().child(text)).child(bar((value / most) as f32, l)).into_any_element();
    }
    let body = div().w_full().min_w_0().text_size(px(13.0)).line_height(px(19.0));
    // Only the name of a file: with its logo, as in the text.
    if let Some(name) = text.trim().strip_prefix('`').and_then(|t| t.strip_suffix('`')).filter(|n| crate::speech::file_name(n)) {
        let found = crate::names::find(name, cx);
        let code = name.to_owned();
        return body.child(div().flex().max_w_full().child(div().id(SharedString::from(format!("name{at}-{i}-{j}"))).min_w_0().flex()
            .when_some(found, |d, found| d.cursor_pointer().hover(|s| s.bg(l.hue.opacity(0.24))).says(crate::names::says(&found), "").on_click(move |e, window, cx| crate::names::go(&code, &found, e.position(), false, window, cx))).items_center().gap(px(5.0)).px(px(5.0)).py(px(1.0)).rounded(px(5.0)).bg(l.hue.opacity(0.11)).text_color(l.hue)
            .child(crate::speech::brand::badge(name, 13.0, cx)).child(div().min_w_0().truncate().font_family(super::mono()).text_size(px(12.0)).child(name.to_owned())))).into_any_element();
    }
    if !text.contains(['*', '`', '[', '_']) { return body.child(text).into_any_element(); }
    body.child(TextView::markdown(SharedString::from(format!("cell{at}-{i}-{j}")), text).selectable(true).on_link_click(|url, c, w, cx| super::follow(url, c, w, cx))).into_any_element()
}

/// Ten small steps, coloured by how high the value is.
fn bar(part: f32, l: Look) -> Div {
    let dark = l.paper.l < 0.5;
    let lit = (part * 10.0).round() as usize;
    let hex = |n: u32, d: u32| -> Hsla { rgb(if dark { n } else { d }).into() };
    let tint = if part < 0.4 { hex(0xff453a, 0xff3b30) } else if part < 0.7 { hex(0xff9f0a, 0xff9500) } else { hex(0x30d158, 0x28cd41) };
    div().flex().flex_none().gap(px(2.0)).children((0..10).map(|i| div().w(px(3.0)).h(px(11.0)).rounded(px(1.5)).bg(if i < lit { tint } else { l.ink.opacity(0.12) })))
}

#[cfg(test)]
mod tests {
    // The same cases as `Tests/Smoke/Chat.swift`.
    use super::{markdown, score, share, symbol, tabbed};
    #[test]
    fn numbers_go_to_the_right() {
        let rows: Vec<Vec<String>> = [["Plan", "Precio", "Peso", "Avance", "Fecha"], ["Uno", "1.250,00 €", "3 kg", "82 %", "3 de mayo"], ["Dos", "—", "**12** kg", "40 %", "2026-01-02"]].iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect();
        assert_eq!(super::right(&rows), [false, true, true, false, false]);
    }
    #[test]
    fn a_growth_is_not_a_mark() {
        let of = |title: &str, cells: &[&str]| super::marks(&std::iter::once(title).chain(cells.iter().copied()).map(|c| vec![c.to_owned()]).collect::<Vec<_>>())[0];
        assert!(of("Avance", &["82 %", "—", "40 %"]) && of("Lo que sea", &["7/10", "9/10"]));
        assert!(!of("Cambio", &["15 %", "18 %"]) && !of("Progreso", &["15 %", "-3 %"]) && !of("Descuento", &["20 %"]));
    }
    #[test]
    fn a_column_puts_the_table_in_order() {
        let mut t = super::Table::new([["Qué", "Cuánto"], ["b", "1.200 €"], ["Á", "—"], ["c", "90 €"], ["d", "1.050,5 €"]].iter().map(|r| r.map(str::to_owned).to_vec()).collect());
        let names = |t: &super::Table| t.seen()[1..].iter().map(|r| r[0].clone()).collect::<String>();
        t.turn(1);
        assert_eq!(names(&t), "cdbÁ");
        t.turn(1);
        assert_eq!(names(&t), "bdcÁ");
        t.turn(1);
        assert_eq!(names(&t), "bÁcd");
        t.turn(0);
        assert_eq!(names(&t), "Ábcd");
        assert_eq!(["7/10", "−3,5 %", "$1,234.50", "0.125", "3 kg", "ayer"].map(super::amount), [Some(7.0), Some(-3.5), Some(1234.5), Some(0.125), Some(3.0), None]);
    }
    #[test]
    fn scores_and_symbols() {
        assert_eq!((score("82 %"), score("7/10"), score("4,5 / 5")), (Some((82.0, 100.0)), Some((7.0, 10.0)), Some((4.5, 5.0))));
        assert!(["12/10", "120 %", "7", "7/3", "hace 3 %"].iter().all(|t| score(t).is_none()));
        assert_eq!((symbol("Fecha"), symbol("Nombre del archivo"), symbol("Xyz")), (Some("calendar"), Some("file-text"), None));
    }
    #[test]
    fn widths_and_copies() {
        for sizes in [vec![100.0, 100.0], vec![50.0, 400.0, 900.0], vec![10.0, 10.0, 10.0]] {
            let parts = share(&sizes, 400.0);
            assert!(parts.len() == sizes.len() && (parts.iter().sum::<f32>() - 400.0).abs() < 0.5);
        }
        assert_eq!(share(&[50.0, 400.0, 900.0], 400.0)[0], 50.0);
        let rows: Vec<Vec<String>> = [["A", "B"], ["1", "**2**"]].iter().map(|r| r.map(str::to_owned).to_vec()).collect();
        assert_eq!(tabbed(&rows), "A\tB\n1\t2");
        assert!(markdown(&rows).contains("| 1 | **2** |"));
    }
}
