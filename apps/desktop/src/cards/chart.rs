//! A chart the model made, loose in the chat (`ChartCard.swift`): lines, areas and bars, painted by hand. Point at it to read each value.
use super::{Answer, grain, ink::{Page, Path, Sheet}, spec::{Axis, ChartSpec, Kind, day}, table};
use crate::{feel::{Moving, curve, smooth}, look::*};
use gpui::{prelude::*, *};
use gpui_component::menu::{ContextMenuExt, PopupMenuItem};
use std::{cell::Cell, rc::Rc, time::{Duration, Instant}};

pub struct Chart {
    pub spec: Rc<ChartSpec>,
    /// When it came on screen: its entrance runs from here, once.
    pub since: Option<Instant>,
    /// Where its plot was drawn, to know what is under the pointer.
    pub place: Rc<Cell<Bounds<Pixels>>>,
    pub hot: Option<usize>,
    /// The row of the legend of a pie under the pointer, and how far each slice stands out.
    pub row: Option<usize>,
    pub swell: Vec<Moving>,
    /// The series put away with a press of their name, and the one whose name is under the pointer.
    pub hidden: Vec<bool>,
    pub over: Option<usize>,
    /// Its figures instead of its drawing.
    pub listed: bool,
    pub(super) columns: table::Columns,
    /// How it was made, when it was worked out here.
    pub trace: super::origin::State,
}
impl Chart {
    pub fn new(spec: ChartSpec) -> Chart {
        let swell = spec.slices.iter().map(|_| Moving::new(0.0)).collect();
        let hidden = vec![false; spec.series.len()];
        Chart { spec: Rc::new(spec), since: None, place: Default::default(), hot: None, row: None, swell, hidden, over: None, listed: false, columns: Default::default(), trace: Default::default() }
    }
    /// What is left with the series put away: their figures go, and with them their room in the axis and among the bars.
    fn seen(&self) -> Rc<ChartSpec> {
        if !self.hidden.contains(&true) { return self.spec.clone(); }
        let mut spec = (*self.spec).clone();
        for (s, _) in spec.series.iter_mut().zip(&self.hidden).filter(|p| *p.1) { s.values.fill(None); s.points.clear(); }
        Rc::new(spec)
    }
    /// Puts a series away or brings it back. The last one stays: an empty chart says nothing.
    pub fn toggle(&mut self, s: usize) {
        let Some(&off) = self.hidden.get(s) else { return };
        if !off && self.hidden.iter().filter(|h| !**h).count() <= 1 { return; }
        self.hidden[s] = !off;
        self.hot = None;
    }
}

/// The colour of a series: the one the model asks for, or the one of its place.
pub fn color(index: usize, hex: Option<&str>, l: Look) -> Hsla {
    let asked = hex.and_then(|h| { let d = h.trim_start_matches('#'); (d.len() == 6).then(|| u32::from_str_radix(d, 16).ok()).flatten() }).map(|v| Hsla::from(rgb(v)));
    // A colour of the model that would be lost on this paper is not used.
    asked.filter(|c| (c.l - l.paper.l).abs() > 0.15).unwrap_or_else(|| super::palette::series(index, l))
}
/// The colour of a slice: the small ones together are grey, not one more.
pub fn slice(spec: &ChartSpec, i: usize, l: Look) -> Hsla { if spec.rest(i) { l.faint } else { color(i, spec.slices[i].color.as_deref(), l) } }
pub fn up() -> Hsla { rgb(0x21ad66).into() }
pub fn down() -> Hsla { rgb(0xeb4a4a).into() }
/// The reveal of bklit: slow at both ends.
pub fn reveal(seconds: f32, long: f32) -> f32 { curve(0.85, 0.0, 0.15, 1.0)(seconds / long) }
/// `.smooth(duration:0.8)` at so many seconds.
pub fn growth(seconds: f32) -> f32 {
    let mut m = Moving::new(0.0);
    let start = Instant::now();
    m.to(1.0, smooth(0.8));
    if seconds >= 2.0 { 1.0 } else { m.value_at(start + Duration::from_secs_f32(seconds.max(0.0))) }
}

/// Round figures for about `count` marks, and the domain they close.
pub fn ticks(low: f64, high: f64, count: usize) -> Vec<f64> {
    let (low, high) = if high > low { (low, high) } else { (low - 1.0, high + 1.0) };
    let rough = (high - low) / (count.max(2) - 1) as f64;
    let power = 10f64.powf(rough.log10().floor());
    let step = power * [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().find(|&m| m * power >= rough).unwrap_or(10.0);
    let (from, to) = ((low / step).floor() as i64, (high / step).ceil() as i64);
    (from..=to).map(|i| i as f64 * step).collect()
}
/// Where each series starts and ends at each point, stacked or not.
pub fn span(spec: &ChartSpec, s: usize, i: usize) -> Option<(f64, f64)> {
    let value = spec.series[s].values[i]?;
    if !(spec.stacked && spec.series.len() > 1) { return Some((0.0, value)); }
    let below: f64 = spec.series[..s].iter().map(|o| o.values[i].unwrap_or(0.0)).sum();
    Some((below, below + value))
}
fn domain(spec: &ChartSpec) -> Vec<f64> {
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for s in 0..spec.series.len() { for i in 0..spec.series[s].values.len() { if let Some((a, b)) = span(spec, s, i) { low = low.min(b); high = high.max(b); if spec.stacked { low = low.min(a); } } } }
    if let Some(t) = &spec.target { low = low.min(t.value); high = high.max(t.value); }
    // A line keeps its detail; areas and bars stand on zero.
    if spec.kind != Kind::Line { low = low.min(0.0); high = high.max(0.0); }
    ticks(low, high, 4)
}
/// Where each point lies across the plot, from 0 to 1.
pub fn places(spec: &ChartSpec, wide: f32) -> Vec<f32> {
    let count = spec.labels.len().max(1);
    match spec.axis() {
        Axis::Dates(v) | Axis::Numbers(v) => {
            let (low, high) = (v.iter().copied().fold(f64::INFINITY, f64::min), v.iter().copied().fold(f64::NEG_INFINITY, f64::max));
            let edge = (6.0 / wide.max(1.0)).min(0.1);
            v.iter().map(|x| if high > low { edge + (1.0 - 2.0 * edge) * ((x - low) / (high - low)) as f32 } else { 0.5 }).collect()
        }
        Axis::Names => (0..count).map(|i| (i as f32 + 0.5) / count as f32).collect(),
    }
}
/// What the card of values calls a point.
fn caption(spec: &ChartSpec, i: usize) -> String {
    match spec.axis() { Axis::Dates(v) => day(v[i], spec.timed(), true), _ => spec.labels.get(i).cloned().unwrap_or_default() }
}
/// The series that still have something to draw.
fn alive(spec: &ChartSpec) -> Vec<usize> { (0..spec.series.len()).filter(|&s| spec.series[s].values.iter().any(Option::is_some)).collect() }
fn sideways(spec: &ChartSpec) -> bool { spec.kind == Kind::Bar && spec.horizontal }
pub fn height(spec: &ChartSpec) -> f32 {
    if spec.kind == Kind::Scatter { return 230.0; }
    if !sideways(spec) { return 210.0; }
    let n = spec.series.len();
    110f32.max(spec.labels.len() as f32 * if spec.stacked && n > 1 || n == 1 { 40.0 } else { 14.0 * n as f32 + 26.0 } + 24.0)
}

/// While the block is still being written.
pub fn drawing(cx: &App) -> AnyElement {
    super::frame::waiting("chart", cx)
}

pub fn card(at: usize, chart: &mut Chart, copied: bool, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let spec = chart.spec.clone();
    let group = SharedString::from(format!("chart{at}"));
    let body = if chart.listed { figures(at, chart, l, cx) } else { match spec.kind {
        Kind::Line | Kind::Area | Kind::Bar | Kind::Scatter => series(at, chart, window, cx),
        Kind::Pie | Kind::Donut => super::pie::pie(at, chart, window, cx),
        Kind::Sparkline => super::pie::spark_rows(chart, window, cx),
        Kind::Stat => super::pie::stat(chart, window, cx),
        Kind::Stats => super::pie::stats(chart, window, cx),
    } };
    let legend = spec.series.len() > 1 && drawn(spec.kind) && !chart.listed;
    let header = (!matches!(spec.kind, Kind::Stat | Kind::Sparkline) && (spec.title.is_some() || spec.subtitle.is_some() || legend)).then(|| {
        div().flex().flex_col().gap(px(5.0))
            .when_some(spec.title.clone(), |d, t| d.child(div().text_size(px(15.0)).line_height(px(19.0)).font_weight(FontWeight::SEMIBOLD).child(t)))
            .when_some(spec.subtitle.clone(), |d, t| d.child(div().mt(px(-3.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(t)))
            .when(legend, |d| d.child(names(at, chart, l, cx)))
    });
    let foot = spec.origin.as_ref().map(|o| super::origin::foot(at, chart, o, cx));
    let (rows, data) = (spec.rows(), spec.rows());
    let pictured = drawn(spec.kind) || matches!(spec.kind, Kind::Pie | Kind::Donut);
    let listable = !matches!(spec.kind, Kind::Stat | Kind::Stats);
    let mut buttons = vec![];
    if listable { buttons.push(table::small(("chart-list", at), if chart.listed { "chart-line" } else { "table" }, if chart.listed { t!("Ver la gráfica") } else { t!("Ver los datos") }, cx).on_click(cx.listener(move |a, _, _, cx| list(a, at, cx))).into_any_element()); }
    if pictured { buttons.push(table::small(("chart-save", at), "save", t!("Guardar como imagen"), cx).on_click(cx.listener(move |a, _, _, cx| keep(a, at, cx))).into_any_element()); }
    buttons.push(table::copier(at, t!("Copiar los datos de la gráfica"), copied, move |cx| table::copy_rows(&rows, cx), cx).into_any_element());
    let button = table::corners(group.clone(), copied || chart.listed, buttons);
    let shape = div().id(("chart", at)).w_full().flex().flex_col().gap(px(10.0)).px(px(16.0)).py(px(14.0)).rounded(px(12.0)).bg(sheet(l)).border_1().border_color(l.ink.opacity(0.11))
        .aria_label(spec.summary()).children(header).child(body).children(foot);
    let (listed, me) = (chart.listed, cx.entity());
    div().relative().w_full().group(group).child(shape).child(button)
        .context_menu(move |menu, _, _| {
            let (data, a, b, c) = (data.clone(), me.clone(), me.clone(), me.clone());
            let menu = menu.when(listable, |m| m.item(PopupMenuItem::new(if listed { t!("Ver la gráfica") } else { t!("Ver los datos") }).on_click(move |_, _, cx| a.update(cx, |a, cx| list(a, at, cx)))))
                .item(PopupMenuItem::new(t!("Copiar los datos")).on_click(move |_, _, cx| table::copy_rows(&data, cx)));
            menu.when(pictured, |m| m.item(PopupMenuItem::new(t!("Copiar como imagen")).on_click(move |_, _, cx| b.update(cx, |a, cx| take(a, at, cx))))
                .item(PopupMenuItem::new(t!("Guardar como imagen…")).on_click(move |_, _, cx| c.update(cx, |a, cx| keep(a, at, cx)))))
        })
        .into_any_element()
}
/// What charts and tables lie on: enough paper for the landscape of the chat not to be read as part of them.
pub(super) fn sheet(l: Look) -> Hsla { l.paper.opacity(0.82).blend(l.ink.opacity(0.03)) }
/// Whether it is drawn on axes.
fn drawn(kind: Kind) -> bool { matches!(kind, Kind::Line | Kind::Area | Kind::Bar | Kind::Scatter) }
fn chart_of(a: &mut Answer, at: usize) -> Option<&mut Chart> {
    match a.blocks.get_mut(at)? {
        super::blocks::Block::Chart(c) => Some(c),
        super::blocks::Block::Table(t) => t.chart.as_deref_mut(),
        _ => None,
    }
}
pub fn list(a: &mut Answer, at: usize, cx: &mut Context<Answer>) { if let Some(c) = chart_of(a, at) { (c.listed, c.hot, c.over) = (!c.listed, None, None); cx.notify(); } }

pub(super) fn comparison(at: usize, chart: &mut Chart, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    div().id(("comparison", at)).w_full().flex().flex_col().p(px(12.0)).gap(px(8.0)).aria_label(chart.spec.summary())
        .when(chart.spec.series.len() > 1, |d| d.child(names(at, chart, l, cx)))
        .child(series(at, chart, window, cx)).into_any_element()
}

fn names(at: usize, chart: &Chart, l: Look, cx: &mut Context<Answer>) -> Div {
    div().flex().flex_wrap().gap_x(px(4.0)).gap_y(px(2.0)).ml(px(-5.0))
        .children((0..chart.spec.series.len()).map(|i| name(at, i, chart, l, cx)))
}

/// The name of a series: over it, the others fade; a press puts it away.
fn name(at: usize, i: usize, chart: &Chart, l: Look, cx: &mut Context<Answer>) -> impl IntoElement + use<> {
    let s = &chart.spec.series[i];
    let (off, ink, kind) = (chart.hidden[i], color(i, s.color.as_deref(), l), chart.spec.kind);
    let mark = canvas(|_, _, _| (), move |b: Bounds<Pixels>, _, window, cx| {
        let c = (f32::from(b.center().x), f32::from(b.center().y));
        let ink = if off { l.faint } else { ink };
        dot_of(&mut Sheet::Window(window, cx), if kind == Kind::Scatter { i } else { 0 }, c, 3.5, ink, None);
    }).size(px(8.0));
    div().id(("series", at * 100 + i)).flex().items_center().gap(px(5.0)).px(px(5.0)).py(px(1.0)).rounded(px(5.0)).cursor_pointer().hover(|d| d.bg(l.ink.opacity(0.06)))
        .aria_label(if off { tf!("Mostrar {}", s.name) } else { tf!("Ocultar {}", s.name) })
        .child(mark).child(div().text_size(px(11.0)).line_height(px(14.0)).text_color(if off { l.faint } else { l.soft }).when(off, |d| d.line_through()).child(s.name.clone()))
        .on_hover(cx.listener(move |a, on: &bool, _, cx| if let Some(c) = chart_of(a, at) { if *on { c.over = Some(i) } else if c.over == Some(i) { c.over = None } cx.notify(); }))
        .on_click(cx.listener(move |a, _, _, cx| if let Some(c) = chart_of(a, at) { c.toggle(i); cx.notify(); }))
}

/// How many rows are drawn: past these the copy has them all.
const ROWS: usize = 200;
/// The figures of the chart, for who wants to read each one.
fn figures(at: usize, chart: &Chart, l: Look, cx: &mut Context<Answer>) -> AnyElement {
    let spec = &chart.spec;
    let rows = spec.rows();
    let wide = rows.first().map_or(0, Vec::len);
    let widths = chart.columns.widths(&vec![120.0; wide]);
    // Only the figures have the unit: the names stay as they are.
    let lead = if spec.kind == Kind::Scatter { 2 } else { 1 };
    let dress = |j: usize, cell: &str| match cell.parse::<f64>() { Ok(n) if j >= lead => super::spec::shown(n, if spec.kind == Kind::Scatter && j == 2 { spec.xunit.as_deref() } else { spec.unit.as_deref() }, false), _ => if cell.is_empty() && j >= lead { "—".into() } else { cell.to_owned() } };
    let line = |i: usize, row: &[String]| div().flex().flex_none().py(px(5.0)).text_size(px(12.0)).line_height(px(16.0)).when(i == 0, |d| d.border_b_1().border_color(l.ink.opacity(0.09)))
        .when(i > 0 && i % 2 == 0, |d| d.bg(l.ink.opacity(0.025)))
        .children(row.iter().enumerate().map(|(j, cell)| div().w(px(widths[j])).flex_none().px(px(9.0)).truncate().font_features(super::frame::tabular()).when(j >= lead, |d| d.text_right()).when(i == 0, |d| d.text_color(l.soft).text_size(px(11.0))).child(if i == 0 { cell.clone() } else { dress(j, cell) })));
    let more = rows.len().saturating_sub(ROWS + 1);
    let grid = div().flex().flex_col().children(rows.iter().take(ROWS + 1).enumerate().map(|(i, r)| line(i, r)));
    div().id(("chart-rows", at)).w_full().max_h(px(280.0)).overflow_y_scroll().flex().flex_col()
        .when(spec.title.is_none() && spec.subtitle.is_none(), |d| d.mt(px(22.0)))
        .child(chart.columns.viewport(at, widths, grid, cx).flex_none())
        .when(more > 0, |d| d.child(div().py(px(4.0)).text_size(px(11.0)).text_color(l.soft).child(tf!("Y {more} filas más: cópialas para verlas todas.", more = more)))).into_any_element()
}

/// How wide the picture of a chart is, in points.
const PAGE: f32 = 720.0;
/// The chart on a page of its own, with its title and its legend.
fn page(chart: &Chart, l: Look) -> (Page, f32) {
    let spec = chart.seen();
    let mut page = Page::default();
    let sheet = &mut Sheet::Page(&mut page);
    let mut top = 20.0;
    if let Some(t) = &spec.title { sheet.write(t, (24.0, top), 0.0, 18.0, FontWeight::SEMIBOLD, l.ink); top += 26.0; }
    if let Some(t) = &spec.subtitle { sheet.write(t, (24.0, top), 0.0, 12.0, FontWeight::NORMAL, l.soft); top += 19.0; }
    if spec.series.len() > 1 && drawn(spec.kind) {
        let mut x = 24.0;
        for (i, s) in spec.series.iter().enumerate().filter(|p| !chart.hidden[p.0]) {
            let long = s.name.chars().count() as f32 * 6.2 + 26.0;
            if x + long > PAGE - 24.0 && x > 24.0 { x = 24.0; top += 17.0; }
            dot_of(sheet, if spec.kind == Kind::Scatter { i } else { 0 }, (x + 4.0, top + 8.0), 3.5, color(i, s.color.as_deref(), l), None);
            sheet.write(&s.name, (x + 13.0, top), 0.0, 11.5, FontWeight::NORMAL, l.soft);
            x += long;
        }
        top += 20.0;
    }
    top += 6.0;
    let tall = if drawn(spec.kind) { height(&spec) * 1.35 } else { super::pie::tall(&spec) };
    let area = Bounds::new(point(px(24.0), px(top)), size(px(PAGE - 48.0), px(tall)));
    if drawn(spec.kind) { plot(sheet, &spec, area, 1.0, None, None, l) } else { super::pie::plate(sheet, &spec, area, l) }
    (page, top + tall + 18.0)
}
/// The picture, made away from the thread that draws.
fn shoot(a: &mut Answer, at: usize, cx: &mut Context<Answer>) -> Option<(Task<Option<Vec<u8>>>, String)> {
    let l = Look::of(cx);
    a.trouble = None;
    let (page, wide, high, name) = match a.blocks.get(at)? {
        super::blocks::Block::Chart(c) => { let (page, high) = page(c, l); (page, PAGE, high, c.spec.title.clone().unwrap_or(t!("Gráfica").into())) }
        super::blocks::Block::Diagram(d) => { let (page, wide, high) = super::diagram::page(&d.made, l); (page, wide, high, d.made.title.clone().unwrap_or(t!("Diagrama").into())) }
        _ => return None,
    };
    let name = name.replace(['/', '\\', ':'], "-");
    Some((cx.background_executor().spawn(async move { super::ink::picture(&page, wide, high, l.paper) }), name))
}
fn sorry(a: &mut Answer, at: usize, why: String, cx: &mut Context<Answer>) { a.trouble = Some((at, why)); cx.notify(); }
pub fn take(a: &mut Answer, at: usize, cx: &mut Context<Answer>) {
    let Some((made, _)) = shoot(a, at, cx) else { return };
    cx.spawn(async move |this, cx| {
        let made = made.await;
        let _ = this.update(cx, |a, cx| match made {
            Some(png) => { cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Png, png))); a.flash(at, cx); }
            None => sorry(a, at, t!("No pude hacer la imagen.").into(), cx),
        });
    }).detach();
}
pub fn keep(a: &mut Answer, at: usize, cx: &mut Context<Answer>) {
    let Some((made, name)) = shoot(a, at, cx) else { return };
    let chosen = cx.prompt_for_new_path(&bruh_core::process::home().join("Downloads"), Some(&format!("{name}.png")));
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(path))) = chosen.await else { return };
        let done = made.await.is_some_and(|png| std::fs::write(&path, png).is_ok());
        let _ = this.update(cx, |a, cx| if done { a.flash(at, cx) } else { sorry(a, at, t!("No pude guardar la imagen.").into(), cx) });
    }).detach();
}
/// For the photographs of a script, which has no panel to choose in.
#[cfg(feature = "puppet")]
pub fn puppet_save(a: &mut Answer, at: usize, path: String, cx: &mut Context<Answer>) { if let Some((made, _)) = shoot(a, at, cx) { cx.spawn(async move |_, _| { if let Some(png) = made.await { let _ = std::fs::write(path, png); } }).detach(); } }

/// Words painted at a point: `side` is 0 for their left there, 0.5 for their middle and 1 for their right.
pub fn write(text: &str, at: Point<Pixels>, side: f32, size: f32, weight: FontWeight, ink: Hsla, window: &mut Window, cx: &mut App) {
    if text.is_empty() { return; }
    let mut font = window.text_style().font();
    font.weight = weight;
    let run = TextRun { len: text.len(), font, color: ink, background_color: None, underline: None, strikethrough: None };
    let line = window.text_system().shape_line(text.to_owned().into(), px(size), &[run], None);
    let origin = at - point(line.width * side, px(0.0));
    let _ = line.paint(origin, px(size + 3.0), TextAlign::Left, None, window, cx);
}

/// The control points of a curve that never overshoots (`.monotone`), or of one through every point (`.catmullRom`).
pub fn bends(points: &[(f32, f32)], natural: bool) -> Vec<((f32, f32), (f32, f32))> {
    let n = points.len();
    if n < 2 { return vec![]; }
    let slope = |i: usize| (points[i + 1].1 - points[i].1) / (points[i + 1].0 - points[i].0).max(0.0001);
    let tangents: Vec<f32> = (0..n).map(|i| {
        if i == 0 { slope(0) } else if i == n - 1 { slope(n - 2) }
        else if natural { (points[i + 1].1 - points[i - 1].1) / (points[i + 1].0 - points[i - 1].0).max(0.0001) }
        else {
            let (a, b) = (slope(i - 1), slope(i));
            if a * b <= 0.0 { 0.0 } else {
                let (ha, hb) = (points[i].0 - points[i - 1].0, points[i + 1].0 - points[i].0);
                let p = (a * hb + b * ha) / (ha + hb);
                (a.signum() + b.signum()) * a.abs().min(b.abs()).min(0.5 * p.abs())
            }
        }
    }).collect();
    (0..n - 1).map(|i| {
        let h = (points[i + 1].0 - points[i].0) / 3.0;
        ((points[i].0 + h, points[i].1 + tangents[i] * h), (points[i + 1].0 - h, points[i + 1].1 - tangents[i + 1] * h))
    }).collect()
}
/// Draws along the points, from where the path is.
pub fn follow(path: &mut PathBuilder, points: &[(f32, f32)], kind: &str) {
    let at = |p: (f32, f32)| point(px(p.0), px(p.1));
    match kind {
        "linear" => for &p in &points[1..] { path.line_to(at(p)); },
        "step" => for w in points.windows(2) { let mid = (w[0].0 + w[1].0) / 2.0; path.line_to(at((mid, w[0].1))); path.line_to(at((mid, w[1].1))); path.line_to(at(w[1])); },
        _ => for (i, (a, b)) in bends(points, kind == "natural").into_iter().enumerate() { path.cubic_bezier_to(at(points[i + 1]), at(a), at(b)); },
    }
}
pub fn stroke(points: &[(f32, f32)], kind: &str, width: f32, ink: Hsla, window: &mut Window) {
    if points.len() < 2 { return; }
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(point(px(points[0].0), px(points[0].1)));
    follow(&mut path, points, kind);
    if let Ok(path) = path.build() { window.paint_path(path, ink); }
}
pub fn disc(center: (f32, f32), radius: f32, ink: Hsla, ring: Option<(f32, Hsla)>, window: &mut Window) {
    let b = Bounds::new(point(px(center.0 - radius), px(center.1 - radius)), size(px(radius * 2.0), px(radius * 2.0)));
    let mut quad = fill(b, ink).corner_radii(px(radius));
    if let Some((w, c)) = ring { quad = quad.border_widths(px(w)).border_color(c); }
    window.paint_quad(quad);
}

fn series(at: usize, chart: &mut Chart, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let spec = chart.seen();
    let over = chart.over.filter(|&s| !chart.hidden[s]);
    let seconds = super::since(&mut chart.since, cx);
    let bar = spec.kind == Kind::Bar;
    let shown = if bar { growth(seconds) } else { reveal(seconds, 1.1) };
    if shown < 0.999 && super::frozen(cx).is_none() { window.request_animation_frame(); }
    let scatter = spec.kind == Kind::Scatter;
    let most = if scatter { spec.series.iter().map(|s| s.points.len()).sum() } else { spec.labels.len() };
    let hot = super::picked(cx).map(|i| i.min(most.saturating_sub(1))).or(chart.hot);
    let tall = height(&spec);
    let place = chart.place.clone();
    let paint = { let spec = spec.clone(); move |b: Bounds<Pixels>, _: (), window: &mut Window, cx: &mut App| {
        place.set(b);
        plot(&mut Sheet::Window(window, cx), &spec, b, shown, hot, over, l)
    } };
    let area = chart.place.clone();
    let wide = { let w = f32::from(chart.place.get().size.width); if w > 0.0 { w } else { 700.0 } };
    // Under the pointer: the nearest point.
    let moved = cx.listener({ let spec = spec.clone(); move |a: &mut Answer, e: &MouseMoveEvent, _, cx| {
        let b = area.get();
        let found = if scatter { nearest(&spec, b, e.position) } else if sideways(&spec) {
            let y = f32::from(e.position.y - b.origin.y) - 4.0;
            let band = (f32::from(b.size.height) - 8.0) / spec.labels.len() as f32;
            (y >= 0.0).then(|| (y / band) as usize).filter(|&i| i < spec.labels.len())
        } else {
            let w = f32::from(b.size.width) - axis_width(&spec);
            let x = f32::from(e.position.x - b.origin.x) / w.max(1.0);
            places(&spec, w).iter().enumerate().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs())).map(|p| p.0)
        };
        if let Some(c) = chart_of(a, at) { if c.hot != found { c.hot = found; cx.notify(); } }
    } });
    let spots = if scatter { Field::new(&spec, Bounds::new(point(px(0.0), px(0.0)), size(px(wide), px(tall)))).spots(&spec) } else { vec![] };
    let tip = hot.filter(|&i| i < most).map(|i| {
        let w = wide - axis_width(&spec);
        let live = alive(&spec);
        let n = live.len() as f32;
        // What it says, each with its mark: the series at that point or, among loose points, the one under the pointer.
        let (head, lines): (String, Vec<(Option<Hsla>, String, String)>) = if scatter {
            let (s, p) = (spots[i].0, &spec.series[spots[i].0].points[spots[i].1]);
            let ink = color(s, spec.series[s].color.as_deref(), l);
            let title = [p.label.as_str(), spec.series[s].name.as_str()].into_iter().find(|t| !t.is_empty()).unwrap_or_default().to_owned();
            (title, vec![(Some(ink), t!("Horizontal").into(), super::spec::shown(p.x, spec.xunit.as_deref(), false)), (None, t!("Vertical").into(), spec.format(p.y, false))])
        } else {
            (caption(&spec, i), live.iter().map(|&s| { let line = &spec.series[s]; (Some(color(s, line.color.as_deref(), l)), if spec.series.len() > 1 { line.name.clone() } else { String::new() }, line.values[i].map_or("—".into(), |v| spec.format(v, false))) }).collect())
        };
        // As wide as what it says, within reason.
        let card = (lines.iter().map(|r| r.1.chars().count() + r.2.chars().count()).max().unwrap_or(0) as f32 * 6.3 + 44.0).max(head.chars().count() as f32 * 6.0 + 22.0).clamp(120.0, 250.0).min(wide * 0.6);
        let (left, top) = if sideways(&spec) {
            let band = (tall - 8.0) / spec.labels.len() as f32;
            (wide - card, (4.0 + (i as f32 + 0.5) * band).clamp(30.0, (tall - 30.0).max(30.0)) - 14.0 - n * 9.0)
        } else {
            let (x, y) = if scatter { (spots[i].2.0, spots[i].2.1 - 26.0) } else { (places(&spec, w)[i] * w, 2.0) };
            (if x + card + 14.0 <= wide { x + 14.0 } else { (x - card - 14.0).max(0.0) }, y.min(tall - 58.0))
        };
        div().absolute().left(px(left)).top(px(top.max(0.0))).w(px(card)).flex().flex_col().gap(px(4.0)).px(px(9.0)).py(px(7.0)).rounded(px(9.0))
            .border_1().border_color(l.ink.opacity(0.1))
            // Swift's `.regularMaterial`, with the shadow outside the box.
            .child(crate::frost::frosted(9.0, 1.0, l.paper.l < 0.5, vec![BoxShadow { color: black().opacity(0.12), offset: point(px(0.0), px(3.0)), blur_radius: px(8.0), spread_radius: px(0.0), inset: false }]))
            .when(!head.is_empty(), |d| d.child(div().truncate().text_size(px(10.5)).line_height(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(l.soft).child(head)))
            .children(lines.into_iter().map(|(ink, name, value)| {
                div().flex().items_center().gap(px(6.0)).line_height(px(14.0)).child(div().flex_none().size(px(6.0)).rounded_full().when_some(ink, |d, ink| d.bg(ink)))
                    .when(!name.is_empty(), |d| d.child(div().min_w_0().truncate().text_size(px(11.0)).text_color(l.soft).child(name)))
                    .child(div().flex_1().min_w(px(8.0))).child(div().flex_none().text_size(px(11.5)).font_weight(FontWeight::SEMIBOLD).font_features(super::frame::tabular()).child(value))
            }))
    });
    div().id(("plot", at)).relative().w_full().h(px(tall)).on_mouse_move(moved)
        .on_hover(cx.listener(move |a, on: &bool, _, cx| if !on { if let Some(c) = chart_of(a, at) { c.hot = None; cx.notify(); } }))
        .child(canvas(|_, _, _| (), paint).size_full()).children(tip).into_any_element()
}

/// The room of the figures at the right, as Swift Charts puts them.
fn axis_width(spec: &ChartSpec) -> f32 { domain(spec).iter().map(|&v| spec.format(v, true).chars().count()).max().unwrap_or(1) as f32 * 5.8 + 8.0 }

fn plot(sheet: &mut Sheet, spec: &ChartSpec, area: Bounds<Pixels>, shown: f32, hot: Option<usize>, over: Option<usize>, l: Look) {
    if spec.kind == Kind::Scatter { paint_dots(sheet, spec, area, shown, hot, over, l) } else if sideways(spec) { paint_sideways(sheet, spec, area, shown, hot, over, l) } else { paint_series(sheet, spec, area, shown, hot, over, l) }
}
/// How the lines of the grid are drawn: thin and whole, behind everything. The one of zero stands out where something rests on it.
const GRID: f32 = 0.09;
const ZERO: f32 = 0.32;
/// How thick a bar gets, and the air between two that touch.
const BAR: f32 = 30.0;
/// The room over the plot, for the figure of what reaches its top.
const HEAD: f32 = 16.0;
const AIR: f32 = 2.0;

/// The mark of a series among loose points: each has its shape too, so that telling them apart does not hang on colour.
fn dot_of(sheet: &mut Sheet, s: usize, c: (f32, f32), r: f32, ink: Hsla, ring: Option<(f32, Hsla)>) {
    let mut shape = Path::default();
    match s % 4 {
        0 => return sheet.disc(c, r, ink, ring),
        1 => { let r = r * 0.9; return sheet.slab(Bounds::new(point(px(c.0 - r), px(c.1 - r)), size(px(r * 2.0), px(r * 2.0))), [1.5; 4], ink, ring) }
        2 => { let r = r * 1.2; shape.go((c.0, c.1 - r)).line((c.0 + r, c.1 + r * 0.8)).line((c.0 - r, c.1 + r * 0.8)).close(); }
        _ => { let r = r * 1.25; shape.go((c.0, c.1 - r)).line((c.0 + r, c.1)).line((c.0, c.1 + r)).line((c.0 - r, c.1)).close(); }
    }
    if let Some((w, ink)) = ring { sheet.stroke(&shape, w * 2.0, ink, None); }
    sheet.fill(&shape, ink, ink);
}
/// The line to reach, with its name over a little of the paper so that nothing runs through it.
fn aim(sheet: &mut Sheet, spec: &ChartSpec, from: (f32, f32), to: (f32, f32), l: Look) {
    let Some(t) = &spec.target else { return };
    sheet.rule(from, to, 1.2, l.ink.opacity(0.62), Some(4.0));
    let words = format!("{} {}", t.label, spec.format(t.value, true));
    let long = words.chars().count() as f32 * 5.6 + 8.0;
    // Lying bars have it standing, and its name at the foot.
    let at = if from.0 == to.0 { (to.0 + 4.0, to.1 - 14.0) } else { (from.0 + 2.0, from.1 - 16.0) };
    sheet.slab(Bounds::new(point(px(at.0 - 3.0), px(at.1 - 0.5)), size(px(long), px(14.0))), [3.0; 4], l.paper.opacity(0.86), None);
    sheet.write(&words, at, 0.0, 10.0, FontWeight::MEDIUM, l.ink.opacity(0.8));
}

fn paint_series(sheet: &mut Sheet, spec: &ChartSpec, b: Bounds<Pixels>, shown: f32, hot: Option<usize>, over: Option<usize>, l: Look) {
    let marks = domain(spec);
    let (low, high) = (marks[0], marks[marks.len() - 1]);
    let (left, top) = (f32::from(b.origin.x), f32::from(b.origin.y) + HEAD);
    let wide = f32::from(b.size.width) - axis_width(spec);
    let tall = f32::from(b.size.height) - HEAD - 17.0;
    let y = |v: f64| top + tall * (1.0 - ((v - low) / (high - low)) as f32);
    let xs: Vec<f32> = places(spec, wide).iter().map(|p| left + p * wide).collect();
    for &mark in &marks {
        sheet.rule((left, y(mark)), (left + wide, y(mark)), 1.0, l.ink.opacity(GRID), None);
        sheet.write(&spec.format(mark, true), (left + wide + 6.0, y(mark) - 6.5), 0.0, 10.0, FontWeight::NORMAL, l.soft);
    }
    // About six labels along the bottom; names all of them while they fit.
    let count = spec.labels.len();
    let longest = spec.labels.iter().map(|s| s.chars().count()).max().unwrap_or(1).min(12) as f32 * 6.0 + 10.0;
    let step = match spec.axis() { Axis::Names => ((count as f32 * longest) / wide).ceil().max(1.0) as usize, _ => count.div_ceil(6).max(1) };
    for i in (0..count).step_by(step) {
        let words = match spec.axis() { Axis::Dates(v) => day(v[i], spec.timed(), false), _ => brief(&spec.labels[i], (wide / count as f32 * step as f32 / 6.0) as usize) };
        let side = if xs[i] - left < 20.0 { 0.0 } else if left + wide - xs[i] < 20.0 { 1.0 } else { 0.5 };
        sheet.write(&words, (xs[i], top + tall + 4.0), side, 10.5, FontWeight::NORMAL, l.soft);
    }
    let live = alive(spec);
    let stacked = spec.stacked && live.len() > 1;
    let faded = |s: usize| if over.is_none_or(|o| o == s) { 1.0 } else { 0.18 };
    if spec.kind == Kind::Bar {
        let n = if stacked { 1.0 } else { live.len() as f32 };
        let thick = ((wide / count as f32 * 0.72 - AIR * (n - 1.0)) / n).clamp(1.0, BAR);
        let group = thick * n + AIR * (n - 1.0);
        for i in 0..count {
            for (k, &s) in live.iter().enumerate() {
                let Some((from, to)) = span(spec, s, i) else { continue };
                let x = xs[i] - group / 2.0 + if stacked { 0.0 } else { k as f32 * (thick + AIR) };
                let (a, z) = (y(from * shown as f64), y(to * shown as f64));
                // Only the end that says the figure is round: the other rests on zero or on the one under it.
                let end = !stacked || live[k + 1..].iter().all(|&s| spec.series[s].values[i].is_none_or(|v| v == 0.0));
                let gap = if stacked && !end && (a - z).abs() > AIR + 1.0 { AIR } else { 0.0 };
                let area = Bounds::new(point(px(x), px(a.min(z) + gap)), size(px(thick), px((a - z).abs() - gap)));
                grain::bar(sheet, area, if to >= from { grain::End::Top } else { grain::End::Foot }, end, color(s, spec.series[s].color.as_deref(), l).opacity(faded(s) * if hot.is_none_or(|h| h == i) { 1.0 } else { 0.3 }));
            }
        }
        // The figure over each bar, or the whole of each pile, while they are few and there is room for all.
        let told: Vec<(f32, f64)> = (0..count).flat_map(|i| {
            let known = |s: usize| span(spec, s, i).map(|v| v.1);
            if stacked { live.iter().filter_map(|&s| known(s)).reduce(f64::max).map(|v| (xs[i], v)).into_iter().collect::<Vec<_>>() }
            else { live.iter().enumerate().filter_map(|(k, &s)| known(s).map(|v| (xs[i] - group / 2.0 + k as f32 * (thick + AIR) + thick / 2.0, v))).collect() }
        }).collect();
        let long = told.iter().map(|t| spec.format(t.1, true).chars().count()).max().unwrap_or(0) as f32 * 5.8;
        let room = if n > 1.0 { thick + AIR } else { wide / count as f32 };
        if told.len() <= 16 && long + 2.0 <= room && over.is_none() {
            for (x, v) in told { sheet.write(&spec.format(v, true), (x, if v < 0.0 { y(v) + 2.0 } else { y(v) - 15.0 }), 0.5, 10.5, FontWeight::SEMIBOLD, l.ink.opacity(0.85 * shown.clamp(0.0, 1.0).powi(4))); }
        }
        if low <= 0.0 { sheet.rule((left, y(0.0)), (left + wide, y(0.0)), 1.0, l.ink.opacity(ZERO), None); }
        aim(sheet, spec, spec.target.as_ref().map_or((0.0, 0.0), |t| (left, y(t.value))), spec.target.as_ref().map_or((0.0, 0.0), |t| (left + wide, y(t.value))), l);
        return;
    }
    if low < 0.0 && high > 0.0 { sheet.rule((left, y(0.0)), (left + wide, y(0.0)), 1.0, l.ink.opacity(ZERO), None); }
    let kind = spec.curve.as_str();
    let points = |run: &[(usize, f64, f64)]| -> Vec<(f32, f32)> { run.iter().map(|&(i, _, z)| (xs[i], y(z))).collect() };
    let draw = |sheet: &mut Sheet| {
        if spec.kind == Kind::Area {
            let bands: Vec<grain::Band> = live.iter().flat_map(|&s| runs(&(0..count).map(|i| span(spec, s, i)).collect::<Vec<_>>()).into_iter().map(move |run| (s, run))).map(|(s, run)| grain::Band {
                line: points(&run), base: run.iter().map(|&(i, a, _)| (xs[i], y(a.max(low)))).collect(), ink: color(s, spec.series[s].color.as_deref(), l).opacity(faded(s)),
            }).collect();
            grain::areas(sheet, grain::boxed(left, top, wide, tall), &bands, kind);
        }
        for &s in &live {
        let ink = color(s, spec.series[s].color.as_deref(), l).opacity(faded(s));
        // A missing value leaves a hole: what is not known is not drawn as if it were.
        for run in runs(&(0..count).map(|i| span(spec, s, i)).collect::<Vec<_>>()) {
            let line = points(&run);
            if line.len() == 1 { sheet.disc(line[0], 3.0, ink, None); continue; }
            if spec.kind == Kind::Area {
                let base: Vec<(f32, f32)> = run.iter().rev().map(|&(i, a, _)| (xs[i], y(a.max(low)))).collect();
                let mut under = Path::default();
                under.go(line[0]).follow(&line, kind).line(base[0]);
                // Backwards the curve is the same one, seen from its other end.
                let turned: Vec<(f32, f32)> = base.iter().map(|p| (-p.0, p.1)).collect();
                under.back(&turned, kind).close();
                let deep = faded(s) * if stacked { 0.2 } else { 0.1 };
                sheet.fill(&under, ink.opacity(deep), ink.opacity(if stacked { deep * 0.6 } else { 0.0 }));
            }
            let mut path = Path::default();
            path.go(line[0]).follow(&line, kind);
            sheet.stroke(&path, if spec.kind == Kind::Area { 2.0 } else { 2.2 }, ink, None);
            if spec.markers { for &p in &line { sheet.disc(p, 4.0, ink, Some((1.5, l.paper))); } }
        }
        }
    };
    // Lines draw themselves from the left.
    match &mut *sheet {
        Sheet::Window(window, cx) if shown < 0.999 => {
            let mask = Bounds::new(point(px(left - 40.0), px(top - 40.0)), size(px((wide + 80.0) * shown.max(0.001)), px(tall + 80.0)));
            window.with_content_mask(Some(ContentMask { bounds: mask, ..Default::default() }), |window| draw(&mut Sheet::Window(window, cx)));
        }
        sheet => draw(sheet),
    }
    if let Some(t) = &spec.target { aim(sheet, spec, (left, y(t.value)), (left + wide, y(t.value)), l); }
    // Where each one ends up, with its figure, while they are few and do not tread on one another.
    if live.len() <= 3 && over.is_none() && shown > 0.9 {
        let mut taken: Vec<f32> = vec![];
        for &s in &live {
            let mut known = (0..count).rev().filter_map(|i| span(spec, s, i).map(|v| (xs[i], y(v.1), spec.series[s].values[i].unwrap_or(v.1))));
            let Some((x, high, value)) = known.next() else { continue };
            sheet.disc((x, high), 4.0, color(s, spec.series[s].color.as_deref(), l), Some((1.5, l.paper)));
            // On the side the line does not come from.
            let falls = known.next().is_some_and(|before| before.1 < high) && high + 20.0 < top + tall;
            let at = if falls { high + 7.0 } else { high - 21.0 };
            if hot.is_some() || taken.iter().any(|t| (t - at).abs() < 16.0) || live.iter().any(|&o| o != s && span(spec, o, count - 1).is_some_and(|v| (y(v.1) - at - 7.0).abs() < 9.0)) { continue; }
            taken.push(at);
            let (words, near) = (spec.format(value, true), left + wide - x < 20.0);
            let (x, side) = if near { (x + 4.0, 1.0) } else { (x, 0.5) };
            let come = ((shown - 0.9) * 10.0).min(1.0);
            // Over the dots of an area it needs a little of the paper to be read.
            if spec.kind == Kind::Area { let long = words.chars().count() as f32 * 6.6 + 8.0; sheet.slab(grain::boxed(x + 4.0 - long + long * (1.0 - side) - if near { 0.0 } else { 4.0 }, at - 1.0, long, 16.0), [4.0; 4], l.paper.opacity(0.88 * come), None); }
            sheet.write(&words, (x, at), side, 11.5, FontWeight::SEMIBOLD, l.ink.opacity(come));
        }
    }
    if let Some(i) = hot.filter(|&i| i < count) {
        sheet.rule((xs[i], top), (xs[i], top + tall), 1.0, l.ink.opacity(0.3), None);
        for &s in &live { if let Some((_, v)) = span(spec, s, i) { sheet.disc((xs[i], y(v)), 5.0, color(s, spec.series[s].color.as_deref(), l), Some((2.0, l.paper))); } }
    }
}
/// The stretches where a series is known, each with its points.
pub fn runs(all: &[Option<(f64, f64)>]) -> Vec<Vec<(usize, f64, f64)>> {
    let mut out: Vec<Vec<(usize, f64, f64)>> = vec![];
    let mut open = false;
    for (i, v) in all.iter().enumerate() {
        match v { Some((a, z)) => { if !open { out.push(vec![]); } out.last_mut().unwrap().push((i, *a, *z)); open = true; } None => open = false }
    }
    out
}
/// A name that fits in so many letters.
fn brief(name: &str, room: usize) -> String { if name.chars().count() <= room.max(4) { name.to_owned() } else { format!("{}…", name.chars().take(room.max(4) - 1).collect::<String>().trim_end()) } }

/// Where a loose point falls.
struct Field { across: Vec<f64>, up: Vec<f64>, left: f32, top: f32, wide: f32, tall: f32 }
impl Field {
    fn new(spec: &ChartSpec, b: Bounds<Pixels>) -> Field {
        let reach = |v: &mut dyn Iterator<Item = f64>| v.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
        let (x, y) = (reach(&mut spec.series.iter().flat_map(|s| s.points.iter().map(|p| p.x))), reach(&mut spec.series.iter().flat_map(|s| s.points.iter().map(|p| p.y))));
        let (across, up) = (ticks(x.0, x.1, 6), ticks(y.0, y.1, 5));
        let side = up.iter().map(|&v| spec.format(v, true).chars().count()).max().unwrap_or(1) as f32 * 5.8 + 8.0;
        Field { across, up, left: f32::from(b.origin.x) + 6.0, top: f32::from(b.origin.y) + 6.0, wide: f32::from(b.size.width) - side - 6.0, tall: f32::from(b.size.height) - 24.0 }
    }
    fn x(&self, v: f64) -> f32 { let (a, b) = (self.across[0], self.across[self.across.len() - 1]); self.left + self.wide * ((v - a) / (b - a)) as f32 }
    fn y(&self, v: f64) -> f32 { let (a, b) = (self.up[0], self.up[self.up.len() - 1]); self.top + self.tall * (1.0 - ((v - a) / (b - a)) as f32) }
    /// Every point in one row: its series, its place in it and where it is.
    fn spots(&self, spec: &ChartSpec) -> Vec<(usize, usize, (f32, f32))> { spec.series.iter().enumerate().flat_map(|(s, all)| all.points.iter().enumerate().map(move |(i, p)| (s, i, (self.x(p.x), self.y(p.y))))).collect() }
}
fn nearest(spec: &ChartSpec, b: Bounds<Pixels>, at: Point<Pixels>) -> Option<usize> {
    let far = |p: (f32, f32)| (p.0 - f32::from(at.x)).hypot(p.1 - f32::from(at.y));
    Field::new(spec, b).spots(spec).iter().map(|s| far(s.2)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).filter(|n| n.1 <= 28.0).map(|n| n.0)
}
fn paint_dots(sheet: &mut Sheet, spec: &ChartSpec, b: Bounds<Pixels>, shown: f32, hot: Option<usize>, over: Option<usize>, l: Look) {
    let f = Field::new(spec, b);
    for &v in &f.up {
        sheet.rule((f.left, f.y(v)), (f.left + f.wide, f.y(v)), 1.0, l.ink.opacity(GRID), None);
        sheet.write(&spec.format(v, true), (f.left + f.wide + 6.0, f.y(v) - 6.5), 0.0, 10.0, FontWeight::NORMAL, l.soft);
    }
    let last = f.across.len() - 1;
    for (i, &v) in f.across.iter().enumerate() {
        sheet.rule((f.x(v), f.top), (f.x(v), f.top + f.tall), 1.0, l.ink.opacity(GRID), None);
        sheet.write(&super::spec::shown(v, spec.xunit.as_deref(), true), (f.x(v), f.top + f.tall + 4.0), if i == 0 { 0.0 } else if i == last { 1.0 } else { 0.5 }, 10.5, FontWeight::NORMAL, l.soft);
    }
    let spots = f.spots(spec);
    for (k, &(s, _, at)) in spots.iter().enumerate() {
        let strong = if over.is_some_and(|o| o != s) { 0.15 } else if hot.is_none_or(|h| h == k) { 1.0 } else { 0.45 };
        dot_of(sheet, s, at, 4.5 * shown.clamp(0.0, 1.0) + if hot == Some(k) { 1.5 } else { 0.0 }, color(s, spec.series[s].color.as_deref(), l).opacity(strong), Some((1.5, l.paper)));
    }
    // Their names, while they are few and none falls on another.
    let named: Vec<_> = spots.iter().filter(|p| !spec.series[p.0].points[p.1].label.is_empty()).collect();
    if named.len() > 16 || shown < 0.9 { return; }
    let mut taken: Vec<(f32, f32, f32, f32)> = spots.iter().map(|p| (p.2.0 - 6.0, p.2.1 - 6.0, p.2.0 + 6.0, p.2.1 + 6.0)).collect();
    for &&(s, i, (x, y)) in &named {
        let words = &spec.series[s].points[i].label;
        let long = words.chars().count() as f32 * 5.7;
        let right = (x + 8.0, y - 7.0, x + 8.0 + long, y + 7.0);
        let left = (x - 8.0 - long, y - 7.0, x - 8.0, y + 7.0);
        let free = |r: &(f32, f32, f32, f32)| r.0 >= f.left && r.2 <= f.left + f.wide && !taken.iter().any(|t| r.0 < t.2 && t.0 < r.2 && r.1 < t.3 && t.1 < r.3);
        let Some(spot) = [right, left].into_iter().find(free) else { continue };
        sheet.write(words, (spot.0, spot.1), 0.0, 10.5, FontWeight::NORMAL, l.soft.opacity(if over.is_some_and(|o| o != s) { 0.3 } else { 1.0 }));
        taken.push(spot);
    }
}

/// Bars lying down: the name over each one and the value at its end.
fn paint_sideways(sheet: &mut Sheet, spec: &ChartSpec, b: Bounds<Pixels>, shown: f32, hot: Option<usize>, over: Option<usize>, l: Look) {
    let marks = domain(spec);
    let (low, high) = (marks[0], marks[marks.len() - 1]);
    let (left, top) = (f32::from(b.origin.x), f32::from(b.origin.y) + 4.0);
    let count = spec.labels.len();
    let live = alive(spec);
    let stacked = spec.stacked && live.len() > 1;
    let n = if stacked { 1 } else { live.len() };
    let single = live.len() == 1;
    let room = if single { spec.series[live[0]].values.iter().flatten().map(|&v| spec.format(v, false).chars().count()).max().unwrap_or(1) as f32 * 6.2 + 10.0 } else { 0.0 };
    let wide = f32::from(b.size.width) - room;
    let band = (f32::from(b.size.height) - 8.0) / count as f32;
    // With the figure at the end of each bar the scale has nothing more to say: the longest one takes all the room.
    let (low, high) = if single && spec.target.is_none() { let v = &spec.series[live[0]].values; (v.iter().flatten().copied().fold(0.0, f64::min), v.iter().flatten().copied().fold(0.0, f64::max)) } else { (low, high) };
    let high = if high > low { high } else { low + 1.0 };
    let x = |v: f64| left + wide * ((v - low) / (high - low)) as f32;
    if !single { for &mark in &marks { sheet.rule((x(mark), top), (x(mark), top + band * count as f32), 1.0, l.ink.opacity(GRID), None); } }
    for i in 0..count {
        let inner = band - 17.0;
        let thick = if n == 1 { (band * 0.5).min(inner) } else { (band * 0.7 / n as f32).min(inner / n as f32) }.min(BAR);
        let start = top + i as f32 * band + 15.0;
        sheet.write(&brief(&spec.labels[i], (wide / 6.0) as usize), (left, start - 15.0), 0.0, 11.0, FontWeight::NORMAL, l.soft);
        for (k, &s) in live.iter().enumerate() {
            let Some((from, to)) = span(spec, s, i) else { continue };
            let y = start + if stacked { 0.0 } else { k as f32 * thick };
            let (a, z) = (x(from * shown as f64), x(to * shown as f64));
            let end = !stacked || live[k + 1..].iter().all(|&s| spec.series[s].values[i].is_none_or(|v| v == 0.0));
            let gap = if stacked && !end && (z - a).abs() > AIR + 1.0 { AIR } else { 0.0 };
            let area = Bounds::new(point(px(a.min(z)), px(y)), size(px((z - a).abs() - gap), px(thick - if n > 1 { AIR } else { 0.0 })));
            grain::bar(sheet, area, if to >= from { grain::End::Right } else { grain::End::Left }, end, color(s, spec.series[s].color.as_deref(), l).opacity((if over.is_none_or(|o| o == s) { 1.0 } else { 0.18 }) * if hot.is_none_or(|h| h == i) { 1.0 } else { 0.3 }));
            if single { sheet.write(&spec.format(to, false), (a.max(z) + 6.0, y + thick / 2.0 - 7.0), 0.0, 11.5, FontWeight::SEMIBOLD, l.ink.opacity(shown.clamp(0.0, 1.0))); }
        }
    }
    if low < 0.0 || !single { sheet.rule((x(0.0), top + 14.0), (x(0.0), top + band * count as f32), 1.0, l.ink.opacity(ZERO), None); }
    if let Some(t) = &spec.target { aim(sheet, spec, (x(t.value), top + 14.0), (x(t.value), top + band * count as f32), l); }
}

#[cfg(test)]
mod tests {
    use super::{Chart, bends, growth, places, reveal, runs, span, ticks};
    use crate::cards::spec::ChartSpec;
    #[test]
    fn marks_are_round_and_close_the_figures() {
        assert_eq!(ticks(0.0, 87.0, 4), [0.0, 50.0, 100.0]);
        assert_eq!(ticks(0.0, 17.0, 4), [0.0, 10.0, 20.0]);
        assert_eq!(ticks(120.0, 180.0, 4), [120.0, 140.0, 160.0, 180.0]);
    }
    #[test]
    fn places_and_stacks() {
        let spec = ChartSpec::read(r#"{"kind":"bar","stacked":true,"labels":["a","b"],"series":[{"name":"x","values":[1,2]},{"name":"y","values":[3,4]}]}"#).unwrap();
        assert_eq!(places(&spec, 100.0), [0.25, 0.75]);
        assert_eq!(span(&spec, 1, 1), Some((2.0, 6.0)));
    }
    #[test]
    fn what_is_not_known_leaves_a_hole() {
        let of = |v: &[Option<f64>]| runs(&v.iter().map(|v| v.map(|v| (0.0, v))).collect::<Vec<_>>()).iter().map(|r| r.iter().map(|p| p.0).collect::<Vec<_>>()).collect::<Vec<_>>();
        assert_eq!(of(&[Some(1.0), Some(2.0), None, None, Some(3.0)]), [vec![0, 1], vec![4]]);
        assert!(of(&[None, None]).is_empty());
    }
    #[test]
    fn a_series_put_away_leaves_its_room_and_the_last_one_stays() {
        let mut c = Chart::new(ChartSpec::read(r#"{"kind":"bar","labels":["a"],"series":[{"name":"x","values":[1]},{"name":"y","values":[90]}]}"#).unwrap());
        c.toggle(1);
        assert_eq!((super::alive(&c.seen()), super::domain(&c.seen()).last().copied()), (vec![0], Some(1.0)));
        c.toggle(0);
        assert_eq!(c.hidden, [false, true]);
        c.toggle(1);
        assert_eq!(super::alive(&c.seen()).len(), 2);
    }
    #[test]
    fn the_entrance_starts_at_nothing_and_ends_whole() {
        assert_eq!((reveal(0.0, 1.1), reveal(1.1, 1.1), growth(0.0), growth(3.0)), (0.0, 1.0, 0.0, 1.0));
        assert!((reveal(0.55, 1.1) - 0.5).abs() < 0.01 && growth(0.3) > 0.4 && growth(0.3) < 1.0);
        // A monotone curve never goes past its points.
        for ((_, a), (_, b)) in bends(&[(0.0, 0.0), (1.0, 10.0), (2.0, 10.0), (3.0, 0.0)], false) { assert!((0.0..=10.0).contains(&a) && (0.0..=10.0).contains(&b)); }
    }
}
