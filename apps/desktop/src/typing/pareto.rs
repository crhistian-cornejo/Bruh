//! Intelligence against cost per task, as Artificial Analysis measures it, for the models of one maker: each one a line through
//! its efforts, and the one in view lit, with its efforts named and a ring on the one chosen. Beside the menu of models.
//! From `ParetoCard.swift`.
use super::{catalog, menu_view::{ground, shade}, scores::Point};
use crate::look::Look;
use gpui::{prelude::*, *};
use gpui_component::ActiveTheme as _;

pub const WIDTH: f32 = 300.0;

/// The Pareto frontier: each point is better than every cheaper one.
pub fn frontier(points: &[Point]) -> Vec<Point> {
    let mut all: Vec<Point> = points.iter().filter(|p| p.cost.unwrap_or(0.0) > 0.0).cloned().collect();
    all.sort_by(|a, b| a.cost.unwrap_or(0.0).total_cmp(&b.cost.unwrap_or(0.0)));
    let mut best = f64::MIN;
    all.retain(|p| if p.index > best { best = p.index; true } else { false });
    all
}
pub fn dollars(cost: f64) -> String { if cost < 1.0 { format!("${cost:.2}") } else if cost < 10.0 { if cost == cost.round() { format!("${}", cost as i64) } else { format!("${cost:.1}") } } else { format!("${}", cost.round() as i64) } }
/// Its maker's colour; a near black one in the dark turns light.
fn tint(sample: Option<&Point>, l: &Look) -> Hsla {
    let Some(value) = sample.and_then(|p| u32::from_str_radix(p.color.trim_start_matches('#'), 16).ok()) else { return l.ink };
    let light = 0.3 * (value >> 16 & 0xff) as f64 + 0.59 * (value >> 8 & 0xff) as f64 + 0.11 * (value & 0xff) as f64;
    if light < 60.0 { if l.paper.l < 0.5 { white() } else { rgb(0x262626).into() } } else { rgb(value).into() }
}

pub fn card(name: String, focus: Option<Point>, lines: Vec<Vec<Point>>, cx: &App) -> Div {
    let l = Look::of(cx);
    let tone = tint(focus.as_ref().or_else(|| lines.first().and_then(|l| l.first())), &l);
    let words = match &focus {
        Some(p) if p.cost.unwrap_or(0.0) > 0.0 => tf!("{} por tarea del índice · {} · {}", dollars(p.cost.unwrap_or(0.0)), p.effort.as_deref().map(catalog::label).unwrap_or(""), p.maker),
        Some(_) => t!("Artificial Analysis aún no publica su coste por tarea").into(),
        None => t!("Artificial Analysis aún no mide este modelo").into(),
    };
    crate::look::floating(&l, 15.0, 0.11).w(px(WIDTH)).p(px(11.0)).flex().flex_col().gap(px(6.0)).shadow(vec![shade(0.2, 12.0, 4.0)]).text_color(l.ink)
        .child(div().flex().items_center().gap(px(6.0)).child(div().size(px(8.0)).flex_none().rounded_full().bg(tone))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(focus.as_ref().map(Point::short).unwrap_or(name)))
            .children(focus.as_ref().map(|p| div().flex_none().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).child(tf!("IA {}", p.index.round() as i64)))))
        .child(div().truncate().text_size(px(10.5)).text_color(l.soft).child(words))
        .when(!lines.is_empty(), |d| d.child(plot(focus, lines, tone, l).h(px(180.0))))
        .child(div().truncate().text_size(px(10.0)).text_color(l.faint).child(t!("Cada punto es un esfuerzo · Artificial Analysis")))
}

fn text(words: &str, size: f32, color: Hsla, bold: FontWeight, window: &Window, cx: &App) -> ShapedLine {
    let mut face = font(cx.theme().font_family.clone());
    face.weight = bold;
    window.text_system().shape_line(words.to_owned().into(), px(size), &[TextRun { len: words.len(), font: face, color, background_color: None, underline: None, strikethrough: None }], None)
}
fn dot(window: &mut Window, c: (f32, f32), r: f32, color: Hsla) { window.paint_quad(fill(Bounds::new(point(px(c.0 - r), px(c.1 - r)), size(px(r * 2.0), px(r * 2.0))), color).corner_radii(px(r))); }
fn stroke(window: &mut Window, points: &[(f32, f32)], width: f32, color: Hsla) {
    if points.len() < 2 { return; }
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(point(px(points[0].0), px(points[0].1)));
    for p in &points[1..] { path.line_to(point(px(p.0), px(p.1))); }
    if let Ok(path) = path.build() { window.paint_path(path, color); }
}
type Box4 = (f32, f32, f32, f32);
fn crosses(a: Box4, b: Box4) -> bool { a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3 }
fn around(c: (f32, f32), r: f32) -> Box4 { (c.0 - r, c.1 - r, r * 2.0, r * 2.0) }

fn plot(focus: Option<Point>, lines: Vec<Vec<Point>>, tone: Hsla, l: Look) -> impl IntoElement + Styled {
    canvas(|_, _, _| {}, move |b, _, window, cx| {
        // Of each model, the efforts no cheaper one of its own beats.
        let curves: Vec<Vec<Point>> = lines.iter().map(|c| frontier(c)).collect();
        let release = focus.as_ref().map(|f| f.release.clone()).unwrap_or_default();
        let mine: Vec<Point> = curves.iter().find(|c| c.first().is_some_and(|p| p.release == release)).cloned().unwrap_or_default();
        let every: Vec<&Point> = curves.iter().flatten().chain(focus.iter().filter(|p| p.cost.unwrap_or(0.0) > 0.0)).collect();
        if every.is_empty() { return; }
        let costs: Vec<f64> = every.iter().filter_map(|p| p.cost.map(f64::log10)).collect();
        let (low, high) = (costs.iter().copied().fold(f64::MAX, f64::min) - 0.15, costs.iter().copied().fold(f64::MIN, f64::max) + 0.2);
        let bottom = (((every.iter().map(|p| p.index).fold(f64::MAX, f64::min) - 3.0) / 10.0).floor() * 10.0).max(0.0);
        let top = ((every.iter().map(|p| p.index).fold(f64::MIN, f64::max) + 3.0) / 10.0).ceil() * 10.0;
        let (ox, oy, w, h) = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height));
        let (left, under) = (20.0, 14.0);
        let (width, height) = (w - left - 6.0, h - under - 6.0);
        let at = move |cost: f64, index: f64| (ox + left + ((cost.log10() - low) / (high - low)) as f32 * width, oy + 6.0 + (1.0 - (index - bottom) / (top - bottom)) as f32 * height);
        let spot = |p: &Point| at(p.cost.unwrap_or(1.0), p.index);
        let ink = l.ink;
        let mut level = bottom;
        while level <= top {
            let y = at(1.0, level).1;
            window.paint_quad(fill(Bounds::new(point(px(ox + left), px(y)), size(px(width), px(0.5))), ink.opacity(0.07)));
            let label = text(&format!("{}", level as i64), 8.0, ink.opacity(0.45), FontWeight::NORMAL, window, cx);
            let _ = label.paint(point(px(ox + left - 4.0) - label.width, px(y - 5.0)), px(10.0), TextAlign::Left, None, window, cx);
            level += 10.0;
        }
        let mut power = low.ceil();
        while power <= high {
            let x = at(10f64.powf(power), 0.0).0;
            window.paint_quad(fill(Bounds::new(point(px(x), px(oy + 6.0)), size(px(0.5), px(height))), ink.opacity(0.05)));
            let label = text(&dollars(10f64.powf(power)), 8.0, ink.opacity(0.45), FontWeight::NORMAL, window, cx);
            let _ = label.paint(point(px(x) - label.width / 2.0, px(oy + h - 11.0)), px(10.0), TextAlign::Left, None, window, cx);
            power += 1.0;
        }
        // What the maker reaches for each cost, whatever the model.
        for curve in &curves {
            let (Some(first), Some(last)) = (curve.first(), curve.last()) else { continue };
            let mut path = PathBuilder::fill();
            path.move_to(point(px(spot(first).0), px(oy + 6.0 + height)));
            for p in curve { let c = spot(p); path.line_to(point(px(c.0), px(c.1))); }
            path.line_to(point(px(ox + left + width), px(spot(last).1)));
            path.line_to(point(px(ox + left + width), px(oy + 6.0 + height)));
            path.close();
            if let Ok(path) = path.build() { window.paint_path(path, tone.opacity(0.09)); }
        }
        let other = |c: &&Vec<Point>| c.first().map(|p| &p.release) != mine.first().map(|p| &p.release);
        for curve in curves.iter().filter(other) {
            stroke(window, &curve.iter().map(&spot).collect::<Vec<_>>(), 1.2, ink.opacity(0.24));
            for p in curve { dot(window, spot(p), 1.9, ink.opacity(0.42)); }
        }
        stroke(window, &mine.iter().map(&spot).collect::<Vec<_>>(), 2.2, tone);
        for p in &mine { dot(window, spot(p), 3.2, tone); }
        // The names never cross a dot nor each other: each one takes the first free place around its point, or stays out.
        let mut taken: Vec<Box4> = every.iter().map(|p| around(spot(p), 3.0)).collect();
        let write = |words: &str, c: (f32, f32), size_: f32, color: Hsla, bold: FontWeight, gap: f32, above: bool, taken: &mut Vec<Box4>, window: &mut Window, cx: &mut App| -> bool {
            if words.is_empty() { return false; }
            let label = text(words, size_, color, bold, window, cx);
            let (mw, mh) = (f32::from(label.width), size_ + 2.0);
            let (up, down) = ((c.0 - mw / 2.0, c.1 - gap - mh), (c.0 - mw / 2.0, c.1 + gap));
            let (after, before) = ((c.0 + gap + 1.0, c.1 - mh / 2.0), (c.0 - gap - 1.0 - mw, c.1 - mh / 2.0));
            let (corner, below) = ((c.0 - gap / 2.0 - mw, c.1 - gap / 2.0 - mh), (c.0 + gap / 2.0, c.1 + gap / 2.0));
            let order = if above { [up, corner, before, after, below, down] } else { [below, after, down, corner, before, up] };
            for o in order {
                let place = (o.0, o.1, mw, mh);
                let inside = o.0 >= ox + left && o.1 >= oy && o.0 + mw <= ox + w && o.1 + mh <= oy + 6.0 + height;
                if !inside || taken.iter().any(|t| crosses(*t, (place.0 - 1.0, place.1, place.2 + 2.0, place.3))) { continue; }
                taken.push(place);
                let _ = label.paint(point(px(o.0), px(o.1)), px(mh), TextAlign::Left, None, window, cx);
                return true;
            }
            false
        };
        if let Some(f) = focus.as_ref().filter(|f| f.cost.unwrap_or(0.0) > 0.0) {
            let c = spot(f);
            dot(window, c, 8.5, tone.opacity(0.28));
            dot(window, c, 5.75, ground(&l));
            dot(window, c, 4.25, tone);
            taken.push(around(c, 8.0));
            let words = f.effort.as_deref().map(catalog::label).map(str::to_owned).unwrap_or_else(|| f.short());
            write(&words, c, 9.0, ink.opacity(0.95), FontWeight::SEMIBOLD, 9.0, false, &mut taken, window, cx);
        }
        for p in mine.iter().rev().filter(|p| focus.as_ref().is_none_or(|f| f.slug != p.slug)) {
            write(p.effort.as_deref().map(catalog::label).unwrap_or(""), spot(p), 8.0, ink.opacity(0.62), FontWeight::NORMAL, 4.0, false, &mut taken, window, cx);
        }
        // The other names keep off the line in view too.
        for pair in mine.windows(2) {
            let (a, b) = (spot(&pair[0]), spot(&pair[1]));
            let steps = (((b.0 - a.0).hypot(b.1 - a.1) / 4.0) as usize).max(1);
            for i in 0..=steps { let t = i as f32 / steps as f32; taken.push(around((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), 1.5)); }
        }
        for curve in curves.iter().filter(other) {
            // Beside its best, or along the line where there is room.
            for p in curve.iter().rev() { if write(&p.short().replace("Claude ", ""), spot(p), 8.5, ink.opacity(0.6), FontWeight::MEDIUM, 4.0, true, &mut taken, window, cx) { break; } }
        }
    }).w_full()
}

#[cfg(test)]
mod tests {
    use super::{Point, dollars, frontier};
    #[test]
    fn only_the_efforts_worth_paying_for() {
        let p = |cost: f64, index: f64| Point { cost: Some(cost), index, ..Point::default() };
        assert_eq!(frontier(&[p(2.0, 40.0), p(1.0, 45.0), p(3.0, 60.0), p(0.0, 99.0)]).iter().map(|p| p.index).collect::<Vec<_>>(), [45.0, 60.0]);
        assert_eq!((dollars(0.5), dollars(3.0), dollars(2.5), dollars(12.4)), ("$0.50".into(), "$3".into(), "$2.5".into(), "$12".into()));
    }
}
