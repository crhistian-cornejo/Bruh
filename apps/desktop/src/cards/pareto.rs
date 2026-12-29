//! Intelligence against cost per task for the models of one maker (`ParetoCard.swift`): each one a line through its efforts, the
//! one in view lit. It goes beside the menu of models, which is not part of the answers: call `cards::pareto` from there.
use super::chart::{disc, write};
use crate::look::*;
use gpui::{prelude::*, *};

#[derive(Clone, Debug, PartialEq)]
pub struct Score { pub slug: String, pub short: String, pub index: f64, pub cost: Option<f64>, pub color: String, pub maker: String, pub release: String, pub effort: Option<String> }
fn label(effort: &str) -> String {
    match effort { "" => "Auto", "low" => t!("Bajo"), "medium" => t!("Medio"), "high" => t!("Alto"), "xhigh" => t!("Muy alto"), "max" => t!("Máximo"), "ultra" => "Ultra", "persistent" => t!("Persistente"), e => e }.to_owned()
}
/// The Pareto frontier: each point is better than every cheaper one.
pub fn frontier(points: &[Score]) -> Vec<Score> {
    let mut all: Vec<Score> = points.iter().filter(|p| p.cost.unwrap_or(0.0) > 0.0).cloned().collect();
    all.sort_by(|a, b| a.cost.unwrap_or(0.0).total_cmp(&b.cost.unwrap_or(0.0)));
    let mut best = f64::NEG_INFINITY;
    all.retain(|p| { let better = p.index > best; if better { best = p.index; } better });
    all
}
pub fn dollars(cost: f64) -> String {
    if cost < 1.0 { format!("${cost:.2}") } else if cost < 10.0 { if cost == cost.round() { format!("${}", cost as i64) } else { format!("${cost:.1}") } } else { format!("${}", cost.round() as i64) }
}
/// Its maker's colour; a near black one in the dark turns light.
fn tint(hex: &str, l: Look) -> Hsla {
    let Some(v) = u32::from_str_radix(hex.trim_start_matches('#'), 16).ok() else { return l.ink };
    let light = 0.3 * (v >> 16 & 0xff) as f32 + 0.59 * (v >> 8 & 0xff) as f32 + 0.11 * (v & 0xff) as f32;
    if light < 60.0 { l.ink } else { rgb(v).into() }
}

pub fn pareto(name: &str, focus: Option<&Score>, lines: &[Vec<Score>], cx: &App) -> AnyElement {
    let l = Look::of(cx);
    let tone = tint(&focus.or_else(|| lines.first().and_then(|a| a.first())).map(|p| p.color.clone()).unwrap_or_default(), l);
    let detail = match focus {
        Some(f) if f.cost.unwrap_or(0.0) > 0.0 => tf!("{} por tarea del índice · {} · {}", dollars(f.cost.unwrap()), f.effort.as_deref().map(label).unwrap_or_default(), f.maker),
        Some(_) => t!("Artificial Analysis aún no publica su coste por tarea").into(),
        None => t!("Artificial Analysis aún no mide este modelo").into(),
    };
    let (focus, lines) = (focus.cloned(), lines.to_vec());
    let head = div().flex().items_center().gap(px(6.0)).child(div().size(px(8.0)).rounded_full().bg(tone))
        .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).line_height(px(15.0)).font_weight(FontWeight::SEMIBOLD).child(focus.as_ref().map_or(name.to_owned(), |f| f.short.clone())))
        .when_some(focus.as_ref(), |d, f| d.child(div().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).child(tf!("IA {}", f.index.round()))));
    let empty = lines.is_empty();
    let plot = canvas(|_, _, _| (), move |b, _, window, cx| paint(focus.as_ref(), &lines, tone, l, b, window, cx)).w_full().h(px(180.0));
    crate::look::floating(&l, 15.0, 0.11).w(px(300.0)).flex().flex_col().gap(px(6.0)).p(px(11.0))
        .shadow(vec![shadow(0.2, 12.0, 4.0)])
        .child(head).child(div().truncate().text_size(px(10.5)).line_height(px(14.0)).text_color(l.soft).child(detail))
        .when(!empty, |d| d.child(plot))
        .child(div().text_size(px(10.0)).line_height(px(12.0)).text_color(l.faint).child(t!("Cada punto es un esfuerzo · Artificial Analysis")))
        .into_any_element()
}

fn paint(focus: Option<&Score>, lines: &[Vec<Score>], tone: Hsla, l: Look, b: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    // Of each model, the efforts no cheaper one of its own beats.
    let curves: Vec<Vec<Score>> = lines.iter().map(|a| frontier(a)).collect();
    let mine: Vec<Score> = focus.and_then(|f| curves.iter().find(|c| c.first().is_some_and(|p| p.release == f.release))).cloned().unwrap_or_default();
    let every: Vec<&Score> = curves.iter().flatten().chain(focus.filter(|f| f.cost.unwrap_or(0.0) > 0.0)).collect();
    if every.is_empty() { return; }
    let costs: Vec<f64> = every.iter().filter_map(|p| p.cost).map(f64::log10).collect();
    let (low, high) = (costs.iter().copied().fold(f64::INFINITY, f64::min) - 0.15, costs.iter().copied().fold(f64::NEG_INFINITY, f64::max) + 0.2);
    let bottom_level = (((every.iter().map(|p| p.index).fold(f64::INFINITY, f64::min) - 3.0) / 10.0).floor() * 10.0).max(0.0);
    let top_level = ((every.iter().map(|p| p.index).fold(f64::NEG_INFINITY, f64::max) + 3.0) / 10.0).ceil() * 10.0;
    let (ox, oy, w, h) = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height));
    let (left, width, height) = (20.0, w - 26.0, h - 20.0);
    let at = |cost: f64, index: f64| (ox + left + ((cost.log10() - low) / (high - low)) as f32 * width, oy + 6.0 + (1.0 - (index - bottom_level) / (top_level - bottom_level)) as f32 * height);
    let spot = |p: &Score| at(p.cost.unwrap_or(1.0), p.index);
    let line = |a: (f32, f32), z: (f32, f32), ink: Hsla, wide: f32, window: &mut Window| super::chart::stroke(&[a, z], "linear", wide, ink, window);
    let mut level = bottom_level;
    while level <= top_level {
        let y = at(1.0, level).1;
        line((ox + left, y), (ox + left + width, y), l.ink.opacity(0.07), 0.5, window);
        write(&format!("{}", level as i64), point(px(ox + left - 4.0), px(y - 5.5)), 1.0, 8.0, FontWeight::NORMAL, l.ink.opacity(0.45), window, cx);
        level += 10.0;
    }
    let mut power = low.ceil();
    while power <= high {
        let x = at(10f64.powf(power), 0.0).0;
        line((x, oy + 6.0), (x, oy + 6.0 + height), l.ink.opacity(0.05), 0.5, window);
        write(&dollars(10f64.powf(power)), point(px(x), px(oy + h - 12.0)), 0.5, 8.0, FontWeight::NORMAL, l.ink.opacity(0.45), window, cx);
        power += 1.0;
    }
    // What the maker reaches for each cost, whatever the model.
    for curve in &curves {
        let (Some(first), Some(last)) = (curve.first(), curve.last()) else { continue };
        let p = |a: (f32, f32)| point(px(a.0), px(a.1));
        let mut area = PathBuilder::fill();
        area.move_to(p((spot(first).0, oy + 6.0 + height)));
        for s in curve { area.line_to(p(spot(s))); }
        area.line_to(p((ox + left + width, spot(last).1)));
        area.line_to(p((ox + left + width, oy + 6.0 + height)));
        area.close();
        if let Ok(area) = area.build() { window.paint_path(area, tone.opacity(0.09)); }
    }
    let own = mine.first().map(|p| p.release.clone());
    for curve in curves.iter().filter(|c| c.first().map(|p| &p.release) != own.as_ref()) {
        let pts: Vec<(f32, f32)> = curve.iter().map(&spot).collect();
        super::chart::stroke(&pts, "linear", 1.2, l.ink.opacity(0.24), window);
        for p in pts { disc(p, 1.9, l.ink.opacity(0.42), None, window); }
    }
    let pts: Vec<(f32, f32)> = mine.iter().map(&spot).collect();
    super::chart::stroke(&pts, "linear", 2.2, tone, window);
    for &p in &pts { disc(p, 3.2, tone, None, window); }
    // The names never cross a dot nor each other: each one takes the first free place around its point, or stays out.
    let mut taken: Vec<(f32, f32, f32, f32)> = every.iter().map(|p| { let c = spot(p); (c.0 - 3.0, c.1 - 3.0, c.0 + 3.0, c.1 + 3.0) }).collect();
    let mut say = |text: &str, c: (f32, f32), size: f32, weight: FontWeight, shade: Hsla, gap: f32, above: bool, window: &mut Window, cx: &mut App| -> bool {
        let (mw, mh) = (super::table::measure(text, size, weight, window), size + 3.0);
        let up = (c.0 - mw / 2.0, c.1 - gap - mh);
        let down = (c.0 - mw / 2.0, c.1 + gap);
        let after = (c.0 + gap + 1.0, c.1 - mh / 2.0);
        let before = (c.0 - gap - 1.0 - mw, c.1 - mh / 2.0);
        let corner = (c.0 - gap / 2.0 - mw, c.1 - gap / 2.0 - mh);
        let under = (c.0 + gap / 2.0, c.1 + gap / 2.0);
        for o in if above { [up, corner, before, after, under, down] } else { [under, after, down, corner, before, up] } {
            let inside = o.0 >= ox + left && o.0 + mw <= ox + w && o.1 >= oy && o.1 + mh <= oy + 6.0 + height;
            if !inside || taken.iter().any(|t| t.0 < o.0 + mw + 1.0 && t.2 > o.0 - 1.0 && t.1 < o.1 + mh && t.3 > o.1) { continue; }
            taken.push((o.0, o.1, o.0 + mw, o.1 + mh));
            write(text, point(px(o.0), px(o.1)), 0.0, size, weight, shade, window, cx);
            return true;
        }
        false
    };
    if let Some(f) = focus.filter(|f| f.cost.unwrap_or(0.0) > 0.0) {
        let c = spot(f);
        disc(c, 8.5, tone.opacity(0.28), None, window);
        disc(c, 5.0, tone, Some((1.5, l.card)), window);
        say(&f.effort.as_deref().map(label).unwrap_or(f.short.clone()), c, 9.0, FontWeight::SEMIBOLD, l.ink.opacity(0.95), 9.0, false, window, cx);
    }
    for p in mine.iter().rev().filter(|p| Some(&p.slug) != focus.map(|f| &f.slug)) { say(&p.effort.as_deref().map(label).unwrap_or_default(), spot(p), 8.0, FontWeight::NORMAL, l.ink.opacity(0.62), 4.0, false, window, cx); }
    for curve in curves.iter().filter(|c| c.first().map(|p| &p.release) != own.as_ref()) {
        for p in curve.iter().rev() { if say(&p.short.replace("Claude ", ""), spot(p), 8.5, FontWeight::MEDIUM, l.ink.opacity(0.6), 4.0, true, window, cx) { break; } }
    }
}

#[cfg(test)]
mod tests {
    // The same case as `Tests/Smoke/Chat.swift`.
    use super::{Score, dollars, frontier};
    #[test]
    fn only_those_worth_paying_for() {
        let p = |slug: &str, index: f64, cost: f64| Score { slug: slug.into(), short: slug.into(), index, cost: Some(cost), color: String::new(), maker: String::new(), release: "m".into(), effort: None };
        let all = frontier(&[p("c", 55.0, 12.0), p("b", 30.0, 8.0), p("a", 41.0, 3.0)]);
        assert_eq!(all.iter().map(|s| s.slug.as_str()).collect::<Vec<_>>(), ["a", "c"]);
        assert_eq!((dollars(0.088), dollars(12.2)), ("$0.09".into(), "$12".into()));
    }
}
