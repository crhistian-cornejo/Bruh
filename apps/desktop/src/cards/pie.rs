//! The pie and the donut that sweep in, the small lines and the figure that matters (`ChartCard.swift`).
use super::{Answer, grain, blocks::Block, chart::{self, Chart, color}, ink::{Path, Sheet}, spec::{ChartSpec, Kind, number, shown}};
use crate::{feel::{ease_out, curve}, look::*};
use gpui::{prelude::*, *};
use std::f32::consts::{FRAC_PI_2, TAU};

/// The angles of each slice for a sweep that has gone this far, from the top and clockwise.
pub fn sectors(values: &[f64], sweep: f32) -> Vec<(f32, f32)> {
    let total: f64 = values.iter().sum::<f64>().max(1e-12);
    let mut at = -FRAC_PI_2;
    values.iter().map(|v| { let from = at; at += (v / total) as f32 * TAU * sweep; (from, at) }).collect()
}
/// The slices: a wash of each ink, its dots, denser towards the rim, and the rim drawn whole.
fn slices(sheet: &mut Sheet, c: (f32, f32), inner: f32, outer: impl Fn(usize) -> f32, all: &[(f32, f32)], ink: impl Fn(usize) -> Hsla) {
    const RIM: f32 = 3.0;
    let round = if inner > 0.0 { 3.0 } else { 2.0 };
    for (i, &(from, to)) in all.iter().enumerate() { let ink = ink(i); sector(sheet, c, inner, outer(i), from, to, round, ink.opacity(ink.a * 0.2)); }
    let most = (0..all.len()).map(&outer).fold(0.0, f32::max);
    grain::fill(sheet, grain::boxed(c.0 - most, c.1 - most, most * 2.0, most * 2.0), |x| { let (outer, ink) = (&outer, &ink); move |y| {
        let (dx, dy) = (x - c.0, y - c.1);
        let (far, angle) = (dx.hypot(dy), (dy.atan2(dx) + FRAC_PI_2).rem_euclid(TAU) - FRAC_PI_2);
        let i = all.iter().position(|s| angle >= s.0 && angle < s.1)?;
        // Whole dots only: none is cut by the edge of its slice.
        let edge = (angle - all[i].0).min(all[i].1 - angle) * far;
        let rim = outer(i) - RIM;
        (far > inner + 1.0 && far < rim && edge > 2.6).then(|| (1.0 - 0.7 * (rim - far) / (rim - inner), ink(i)))
    } });
    for (i, &(from, to)) in all.iter().enumerate() { sector(sheet, c, outer(i) - RIM, outer(i), from, to, 1.0, ink(i)); }
}
/// One slice with its corners rounded and a hair of air at each side.
fn sector(sheet: &mut Sheet, center: (f32, f32), inner: f32, outer: f32, from: f32, to: f32, corner: f32, ink: Hsla) {
    let at = |r: f32, a: f32| (center.0 + r * a.cos(), center.1 + r * a.sin());
    let (o0, o1) = (from + 1.2 / outer, to - 1.2 / outer);
    let (i0, i1) = if inner > 0.0 { (from + 1.2 / inner, to - 1.2 / inner) } else { (from, from) };
    if o1 - o0 <= 0.001 { return; }
    let c = corner.min((outer - inner) / 3.0).min((o1 - o0) * outer / 3.0);
    let turn = c / outer;
    let mut path = Path::default();
    let arc = |path: &mut Path, r: f32, a: f32, b: f32| { let n = ((b - a).abs() * r / 2.0).ceil().max(2.0) as usize; for i in 1..=n { path.line(at(r, a + (b - a) * i as f32 / n as f32)); } };
    path.go(at(outer, o0 + turn));
    arc(&mut path, outer, o0 + turn, o1 - turn);
    path.bend(at(outer - c, o1), at(outer, o1));
    if inner > 0.0 && i1 > i0 {
        let back = (c / inner.max(1.0)).min((i1 - i0) / 2.0);
        path.line(at(inner + c, i1)).bend(at(inner, i1 - back), at(inner, i1));
        arc(&mut path, inner, i1 - back, i0 + back);
        path.bend(at(inner + c, i0), at(inner, i0));
    } else { path.line(center); }
    path.line(at(outer - c, o0)).bend(at(outer, o0 + turn), at(outer, o0)).close();
    sheet.fill(&path, ink, ink);
}
const ROUND: f32 = 75.0;
/// How far in the hole of a donut reaches.
const HOLE: f32 = 0.6;
/// The room it takes in the picture that is saved.
pub fn tall(spec: &ChartSpec) -> f32 { 190f32.max(spec.slices.len() as f32 * 26.0 + 8.0) }
/// The same pie on the page that is saved: the round at the left and its parts beside.
pub fn plate(sheet: &mut Sheet, spec: &ChartSpec, b: Bounds<Pixels>, l: Look) {
    let values: Vec<f64> = spec.slices.iter().map(|s| s.value).collect();
    let total: f64 = values.iter().sum();
    let (left, top, wide, tall) = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height));
    let (round, donut) = (90.0, spec.kind == Kind::Donut);
    let c = (left + round + 4.0, top + tall / 2.0);
    slices(sheet, c, if donut { round * HOLE } else { 0.0 }, |_| round, &sectors(&values, 1.0), |i| chart::slice(spec, i, l));
    if donut { sheet.write(t!("Total"), (c.0, c.1 - 17.0), 0.5, 11.0, FontWeight::NORMAL, l.soft); sheet.write(&spec.format(total, true), (c.0, c.1 - 3.0), 0.5, 18.0, FontWeight::SEMIBOLD, l.ink); }
    let (x, end) = (left + round * 2.0 + 40.0, left + wide);
    let start = c.1 - values.len() as f32 * 13.0;
    for (i, s) in spec.slices.iter().enumerate() {
        let y = start + i as f32 * 26.0;
        sheet.slab(Bounds::new(point(px(x), px(y + 8.0)), size(px(10.0), px(10.0))), [2.5; 4], chart::slice(spec, i, l), None);
        sheet.write(&s.label, (x + 18.0, y + 4.0), 0.0, 12.5, FontWeight::NORMAL, l.ink);
        sheet.write(&spec.format(s.value, true), (end - 62.0, y + 4.0), 1.0, 12.0, FontWeight::NORMAL, l.soft);
        sheet.write(&format!("{} %", number(s.value / total * 100.0, 1)), (end, y + 4.0), 1.0, 12.0, FontWeight::SEMIBOLD, l.ink);
    }
}

fn set_row(a: &mut Answer, at: usize, make: impl FnOnce(&mut Chart), cx: &mut Context<Answer>) {
    if let Some(Block::Chart(c)) = a.blocks.get_mut(at) { make(c); cx.notify(); }
}

pub fn pie(at: usize, chart: &mut Chart, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let spec = chart.spec.clone();
    let donut = spec.kind == Kind::Donut;
    let grow = chart::reveal(super::since(&mut chart.since, cx), 1.1);
    let values: Vec<f64> = spec.slices.iter().map(|s| s.value).collect();
    let total: f64 = values.iter().sum();
    let hot = super::picked(cx).filter(|&i| i < values.len()).or(chart.row).or(chart.hot);
    let still = cx.reduce_motion();
    let mut moving = grow < 0.999 && super::frozen(cx).is_none();
    let swell: Vec<f32> = chart.swell.iter_mut().enumerate().map(|(i, m)| {
        let goal = if hot == Some(i) { 1.0 } else { 0.0 };
        if still || super::frozen(cx).is_some() { m.jump(goal) } else { m.ease(goal, 0.15, ease_out) }
        moving |= m.moving();
        m.value()
    }).collect();
    if moving { window.request_animation_frame(); }
    let inks: Vec<Hsla> = spec.slices.iter().enumerate().map(|(i, _)| chart::slice(&spec, i, l).opacity(if hot.is_none_or(|h| h == i) { 1.0 } else { 0.3 })).collect();
    let place = chart.place.clone();
    let paint = { let values = values.clone(); move |b: Bounds<Pixels>, _: (), window: &mut Window, cx: &mut App| {
        place.set(b);
        let c = (f32::from(b.center().x), f32::from(b.center().y));
        slices(&mut Sheet::Window(window, cx), c, if donut { ROUND * HOLE } else { 0.0 }, |i| ROUND * (0.93 + 0.07 * swell[i]), &sectors(&values, grow), |i| inks[i]);
    } };
    let (plot, over) = (chart.place.clone(), values.clone());
    let moved = cx.listener(move |a: &mut Answer, e: &MouseMoveEvent, _, cx| {
        let b = plot.get();
        let (dx, dy) = (f32::from(e.position.x - b.center().x), f32::from(e.position.y - b.center().y));
        let angle = (dy.atan2(dx) + FRAC_PI_2).rem_euclid(TAU) - FRAC_PI_2;
        let far = dx.hypot(dy);
        let found = (far <= ROUND && (!donut || far >= ROUND * HOLE)).then(|| sectors(&over, 1.0).iter().position(|&(a, b)| angle >= a && angle <= b)).flatten();
        set_row(a, at, |c| c.hot = found, cx);
    });
    let center = donut.then(|| {
        let words = hot.map_or(t!("Total").to_owned(), |i| spec.slices[i].label.clone());
        div().absolute().inset_0().flex().flex_col().items_center().justify_center().px(px(33.0))
            .child(div().max_w_full().truncate().text_size(px(10.5)).line_height(px(13.0)).text_color(l.soft).child(words))
            .child(div().text_size(px(17.0)).line_height(px(21.0)).font_weight(FontWeight::SEMIBOLD).child(crate::finish::morph(("pie-center", at), spec.format(hot.map_or(total, |i| values[i]), true), 0.15)))
    });
    let most = values.iter().copied().fold(0.0, f64::max).max(1e-12);
    let rows = spec.slices.iter().enumerate().map(|(i, s)| {
        let ink = chart::slice(&spec, i, l);
        // The bar fills what would be empty between the name and its figure, and compares them better than the round does.
        let bar = div().flex_1().min_w(px(6.0)).h(px(4.0)).child(div().h_full().w(relative((s.value / most) as f32 * grow)).min_w(px(2.0)).rounded_full().bg(ink.opacity(0.55)));
        div().id(("slice", at * 100 + i)).flex().items_center().gap(px(8.0)).line_height(px(15.0)).opacity(if hot.is_none_or(|h| h == i) { 1.0 } else { 0.4 })
            .on_hover(cx.listener(move |a, on: &bool, _, cx| { let on = *on; set_row(a, at, |c| if on { c.row = Some(i) } else if c.row == Some(i) { c.row = None }, cx) }))
            .child(div().flex_none().size(px(9.0)).rounded(px(2.5)).bg(ink))
            .child(div().w(relative(0.34)).min_w_0().truncate().text_size(px(11.5)).child(s.label.clone())).child(bar)
            .child(div().flex_none().min_w(px(52.0)).flex().justify_end().text_size(px(11.0)).font_features(super::frame::tabular()).text_color(l.soft).child(spec.format(s.value, true)))
            .child(div().flex_none().min_w(px(42.0)).flex().justify_end().text_size(px(11.0)).font_features(super::frame::tabular()).font_weight(FontWeight::SEMIBOLD).child(format!("{} %", number(s.value / total * 100.0, 1))))
    }).collect::<Vec<_>>();
    div().flex().items_center().gap(px(18.0))
        .child(div().id(("pie", at)).relative().flex_none().size(px(150.0)).on_mouse_move(moved).on_hover(cx.listener(move |a, on: &bool, _, cx| if !on { set_row(a, at, |c| c.hot = None, cx) }))
            .child(canvas(|_, _, _| (), paint).size_full()).children(center))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(5.0)).children(rows))
        .into_any_element()
}

/// A small line with no axes, for a trend at a glance.
fn sparkline(values: Vec<Option<f64>>, ink: Hsla, shown: f32) -> impl IntoElement {
    canvas(|_, _, _| (), move |b: Bounds<Pixels>, _, window, cx| {
        let known: Vec<(usize, f64)> = values.iter().enumerate().filter_map(|(i, v)| v.map(|v| (i, v))).collect();
        let (low, high) = known.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), k| (a.min(k.1), b.max(k.1)));
        let (left, top, wide, tall) = (f32::from(b.origin.x), f32::from(b.origin.y) + 1.0, f32::from(b.size.width), f32::from(b.size.height) - 2.0);
        let last = values.len().saturating_sub(1).max(1) as f32;
        let place = |i: usize, v: f64| (left + wide * i as f32 / last, top + tall * if high > low { 1.0 - ((v - low) / (high - low)) as f32 } else { 0.5 });
        let mask = Bounds::new(point(px(left - 4.0), px(top - 5.0)), size(px((wide + 8.0) * shown.max(0.001)), px(tall + 10.0)));
        window.with_content_mask(Some(ContentMask { bounds: mask, ..Default::default() }), |window| {
            for run in chart::runs(&values.iter().map(|v| v.map(|v| (0.0, v))).collect::<Vec<_>>()) {
                let line: Vec<(f32, f32)> = run.iter().map(|&(i, _, v)| place(i, v)).collect();
                let base: Vec<(f32, f32)> = line.iter().map(|p| (p.0, top + tall)).collect();
                if line.len() == 1 { chart::disc(line[0], 1.6, ink, None, window); }
                grain::areas(&mut Sheet::Window(window, cx), b, &[grain::Band { line: line.clone(), base, ink: ink.opacity(0.75) }], "");
                chart::stroke(&line, "", 1.6, ink, window);
            }
        });
    }).size_full()
}
fn drawn(chart: &mut Chart, window: &mut Window, cx: &App) -> f32 {
    let shown = curve(0.85, 0.0, 0.15, 1.0)(super::since(&mut chart.since, cx) / 0.9);
    if shown < 0.999 && super::frozen(cx).is_none() { window.request_animation_frame(); }
    shown
}

/// A title, the last value and its line beside.
pub fn spark_rows(chart: &mut Chart, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let shown = drawn(chart, window, cx);
    let spec = chart.spec.clone();
    div().flex().flex_col().gap(px(8.0)).children(spec.series.iter().enumerate().map(|(s, line)| {
        let last = line.values.iter().rev().flatten().next().copied();
        let name = if spec.series.len() > 1 { line.name.clone() } else { spec.title.clone().unwrap_or(line.name.clone()) };
        div().flex().items_center().gap(px(12.0))
            .child(div().min_w(px(90.0)).flex().flex_col().gap(px(1.0)).child(div().text_size(px(11.5)).line_height(px(14.0)).text_color(l.soft).child(name))
                .when_some(last, |d, v| d.child(div().text_size(px(15.0)).line_height(px(19.0)).font_weight(FontWeight::SEMIBOLD).child(spec.format(v, false)))))
            .child(div().flex_1().h(px(34.0)).child(sparkline(line.values.clone(), color(s, line.color.as_deref(), l), shown)))
    })).into_any_element()
}

/// The change of a figure, green when it is good news: a cost that goes down is.
fn change(delta: f64, falls: bool) -> (Div, Hsla) {
    let ink = if delta == 0.0 || (delta > 0.0) != falls { chart::up() } else { chart::down() };
    (div().flex().flex_none().items_center().gap(px(3.0)).px(px(6.0)).py(px(2.0)).rounded(crate::look::corner::SMALL).bg(ink.opacity(0.13)).text_color(ink).text_size(px(11.0)).line_height(px(14.0)).font_weight(FontWeight::SEMIBOLD)
        .child(glyph(if delta >= 0.0 { "arrow-up-right" } else { "arrow-down-right" }, 14.0, ink)).child(format!("{}{} %", if delta >= 0.0 { "+" } else { "" }, number(delta, 1))), ink)
}
/// One figure that matters, its change and, when there is one, its trend.
pub fn stat(chart: &mut Chart, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let shown = drawn(chart, window, cx);
    let spec = chart.spec.clone();
    let (delta, tone) = spec.delta.map(|d| change(d, spec.falls)).unzip();
    let trend = spec.series.first().map(|s| div().flex_1().min_w(px(80.0)).h(px(44.0)).child(sparkline(s.values.clone(), tone.unwrap_or(l.ink), shown)));
    div().flex().items_center().gap(px(24.0))
        .child(div().flex().flex_none().flex_col().gap(px(3.0))
            .when_some(spec.title.clone(), |d, t| d.child(div().text_size(px(11.5)).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(t)))
            .child(div().flex().items_center().gap(px(8.0)).child(div().text_size(px(26.0)).line_height(px(32.0)).font_weight(FontWeight::SEMIBOLD).child(spec.format(spec.value.unwrap_or(0.0), false))).children(delta))
            .when_some(spec.caption.clone().or_else(|| spec.subtitle.clone()), |d, c| d.child(div().text_size(px(11.0)).line_height(px(14.0)).text_color(l.soft).child(c))))
        .children(trend).into_any_element()
}
/// Several figures side by side, that go down to another line where they do not fit.
pub fn stats(chart: &mut Chart, _: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let spec = chart.spec.clone();
    div().flex().flex_wrap().gap_x(px(20.0)).gap_y(px(14.0)).py(px(2.0)).children(spec.figures.iter().map(|f| {
        div().flex_1().min_w(px(124.0)).flex().flex_col().gap(px(2.0))
            .child(div().truncate().text_size(px(11.5)).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(f.label.clone()))
            .child(div().flex().flex_wrap().items_center().gap_x(px(7.0)).child(div().text_size(px(20.0)).line_height(px(26.0)).font_weight(FontWeight::SEMIBOLD).child(shown(f.value, f.unit.as_deref().or(spec.unit.as_deref()), f.value.abs() >= 1e6))).children(f.delta.map(|d| change(d, f.falls).0)))
            .when_some(f.caption.clone(), |d, c| d.child(div().text_size(px(11.0)).line_height(px(14.0)).text_color(l.soft).child(c)))
    })).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::sectors;
    #[test]
    fn slices_sweep_around_from_the_top() {
        let all = sectors(&[1.0, 3.0], 1.0);
        let top = -std::f32::consts::FRAC_PI_2;
        assert!((all[0].0 - top).abs() < 1e-5 && (all[1].1 - (top + std::f32::consts::TAU)).abs() < 1e-5);
        assert!((sectors(&[1.0, 3.0], 0.5)[1].1 - (top + std::f32::consts::PI)).abs() < 1e-5);
    }
}
