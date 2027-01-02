//! Only compare complete measures. The looser parser used for sorting also accepts things like product codes.
use super::{Answer, Table, amount, plain};
use super::super::{blocks::Block, chart::Chart, spec::{ChartSpec, Kind, LIMIT_POINTS, LIMIT_SERIES, Series}};
use crate::{feel::tap, look::*, speech::tip::Named as _, typing::menu::{self, Entry}};
use gpui::{prelude::*, *};
use regex::Regex;
use std::sync::LazyLock;

pub(super) struct Measure {
    unit: String,
    columns: Vec<usize>,
    title: String,
}

fn figure(text: &str) -> Option<(f64, &str)> {
    static VALUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"^(?:[+−-]\s*)?(US\$|MX\$|R\$|S/\.?|[$€£¥₹₩])?\s*(?:[+−-]\s*)?([0-9]{1,3}(?:\.[0-9]{3})+(?:,[0-9]+)?|[0-9]{1,3}(?:,[0-9]{3})+(?:\.[0-9]+)?|[0-9]+(?:\s[0-9]{3})*(?:[.,][0-9]+)?)\s*(%|[$€£¥₹₩]|[\p{L}]{1,6}(?:/[\p{L}]{1,3})?)?$"
    ).unwrap());
    let m = VALUE.captures(text.trim())?;
    if m.get(1).is_some() && m.get(3).is_some() || text.matches(['+', '−', '-']).count() > 1 { return None; }
    let unit = m.get(1).or(m.get(3)).map_or("", |v| v.as_str());
    let n = amount(&m[2])?;
    if !n.is_finite() || n > 1e15 { return None; }
    Some((if text.contains(['−', '-']) { -n } else { n }, unit))
}

#[cfg(test)]
mod tests {
    use super::{Kind, Table, figure};

    fn table<const N: usize>(rows: &[[&str; N]]) -> Table {
        Table::new(rows.iter().map(|r| r.map(str::to_owned).to_vec()).collect())
    }

    #[test]
    fn ranked_data_follows_the_sort_and_keeps_missing_values() {
        let mut t = table(&[["#", "Marca", "Alcance", "Cuota", "Precio"],
            ["1", "**Sur**", "62%", "24 %", "1.234,5 €"], ["2", "Norte", "55%", "—", "950 €"], ["3", "Este", "40%", "14%", "−2,50 €"]]);
        assert_eq!(t.measures.len(), 2);
        t.turn(2);
        let sorted = t.seen();
        t.show(Some(Kind::Bar));
        let spec = &t.chart.as_ref().unwrap().spec;
        assert_eq!(spec.labels, ["Este", "Norte", "Sur"]);
        assert_eq!(spec.unit.as_deref(), Some("%"));
        assert_eq!(spec.series[1].values, [Some(14.0), None, Some(24.0)]);
        t.selected = 1;
        t.show(Some(Kind::Line));
        let spec = &t.chart.as_ref().unwrap().spec;
        assert_eq!(spec.series[0].values, [Some(-2.5), Some(950.0), Some(1234.5)]);
        t.show(None);
        assert_eq!(t.seen(), sorted);
    }

    #[test]
    fn only_statistics_are_coloured() {
        let ranking = [["#", "Marca", "Alcance", "Cuota", "Nota"], ["1", "A", "60%", "24%", "7"], ["2", "B", "50%", "**20%**", "8"], ["3", "C", "40%", "—", "6"], ["4", "D", "30%", "9%", "5"], ["5", "E", "20%", "5%", "4"]];
        assert_eq!(table(&ranking).heat, [None, None, Some(60.0), Some(24.0), None]);
        // A discount among prices, a change that also falls, and words with some percentage.
        assert!(table(&[["Mes", "Precio", "Margen"], ["Enero", "10 €", "12%"], ["Febrero", "12 €", "18%"], ["Marzo", "9 €", "21%"]]).heat.iter().all(Option::is_none));
        assert!(table(&[["A", "Cambio"]].into_iter().chain([["x", "-3%"], ["y", "5%"]].into_iter().cycle().take(10)).collect::<Vec<_>>()).heat.iter().all(Option::is_none));
        assert!(table(&[["Plan", "Qué da", "Para quién", "Rebaja"]].into_iter().chain([["x", "algo", "alguien", "5%"]; 9]).collect::<Vec<_>>()).heat.iter().all(Option::is_none));
    }

    #[test]
    fn no_plot_for_prose_codes_or_incompatible_values() {
        for pair in [["ayer", "hoy"], ["1 €", "$2"], ["3 kg", "900 g"], ["1", "—"], ["7/10", "4/5"], ["v1.2", "v1.3"], ["1.2.3", "2.3.4"]] {
            assert!(table(&[["Nombre", "Dato"], ["A", pair[0]], ["B", pair[1]]]).measures.is_empty());
        }
        assert_eq!(figure("S/ 1,245.50"), Some((1245.5, "S/")));
        assert_eq!(figure("$-20"), Some((-20.0, "$")));
    }
}

fn missing(text: &str) -> bool { matches!(text.trim(), "" | "-" | "—" | "–") || text.eq_ignore_ascii_case("n/a") }

pub(super) fn label(head: &[String]) -> usize {
    usize::from(matches!(head[0].trim().to_lowercase().as_str(), "#" | "nº" | "n.º" | "rank" | "puesto" | "posición") && head.len() > 2)
}

pub(super) fn measures(rows: &[Vec<String>]) -> Vec<Measure> {
    let Some(head) = rows.first().filter(|h| h.len() > 1 && (3..=LIMIT_POINTS + 1).contains(&rows.len())) else { return vec![] };
    let key = label(head);
    if rows[1..].iter().any(|r| r.get(key).is_none_or(|s| missing(&plain(s)))) { return vec![]; }
    let mut groups: Vec<Measure> = vec![];
    for (j, name) in head.iter().enumerate().skip(key + 1) {
        let title = plain(name);
        if title.trim().is_empty() { continue; }
        let mut cells = rows[1..].iter().filter_map(|r| r.get(j)).map(|s| plain(s)).filter(|s| !missing(s));
        let Some(first) = cells.next() else { continue };
        let Some((_, unit)) = figure(&first) else { continue };
        let mut cells = cells.peekable();
        if cells.peek().is_none() || !cells.all(|s| figure(&s).is_some_and(|(_, u)| u == unit)) { continue; }
        // Bare counts might be unrelated (e.g. price and stock). Only group explicit matching units.
        if !unit.is_empty() && let Some(group) = groups.iter_mut().find(|g| g.unit == unit && g.columns.len() < LIMIT_SERIES) {
            group.columns.push(j);
            group.title.push_str(" · ");
            group.title.push_str(&title);
        } else { groups.push(Measure { title, unit: unit.into(), columns: vec![j] }); }
    }
    groups
}

/// From this many percentages on, a table is a study to be read by its colour, and not a price with its discount.
const STUDY: usize = 8;

pub(super) fn share(text: &str) -> Option<f64> { figure(&plain(text)).filter(|(n, unit)| *unit == "%" && *n >= 0.0).map(|f| f.0) }

/// The greatest value of each column of percentages, only in a table of statistics: mostly figures, with enough to compare.
pub(super) fn heat(rows: &[Vec<String>]) -> Vec<Option<f64>> {
    let count = rows.iter().map(Vec::len).max().unwrap_or(0);
    let none = vec![None; count];
    let Some(head) = rows.first().filter(|h| h.len() > 1) else { return none };
    let marks = super::marks(rows);
    let (mut figures, mut shares) = (0, 0);
    let most = (0..count).map(|j| {
        let cells: Vec<_> = rows[1..].iter().filter_map(|r| r.get(j)).map(|s| plain(s)).filter(|s| !missing(s)).collect();
        if cells.is_empty() || !cells.iter().all(|s| figure(s).is_some()) { return None; }
        if j > label(head) { figures += 1; }
        if marks[j] { return None; }
        let all = cells.iter().map(|s| share(s)).collect::<Option<Vec<_>>>()?;
        shares += all.len();
        Some(all.into_iter().fold(0.0, f64::max)).filter(|n| *n > 0.0)
    }).collect();
    if shares >= STUDY && figures * 2 > count - 1 - label(head) { most } else { none }
}

impl Measure {
    fn spec(&self, rows: &[Vec<String>], kind: Kind) -> ChartSpec {
        let key = label(&rows[0]);
        let labels = rows[1..].iter().map(|r| plain(&r[key])).collect();
        let series = self.columns.iter().map(|&j| Series {
            name: plain(&rows[0][j]), color: None, points: vec![],
            values: rows[1..].iter().map(|r| r.get(j).and_then(|s| figure(&plain(s)).map(|v| v.0))).collect(),
        }).collect();
        ChartSpec::comparison(labels, series, (!self.unit.is_empty()).then(|| self.unit.clone()), kind)
    }
}

impl Table {
    pub(super) fn show(&mut self, kind: Option<Kind>) {
        self.chart = kind.map(|kind| Box::new(Chart::new(self.measures[self.selected].spec(&self.seen(), kind))));
    }
}

pub(super) fn toolbar(at: usize, table: &Table, copy: AnyElement, cx: &mut Context<Answer>) -> Div {
    let l = Look::of(cx);
    let current = table.chart.as_ref().map(|c| c.spec.kind);
    let selected = table.selected;
    let mut title = div().min_w_0().flex().items_center().gap(px(6.0)).text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD)
        .child(glyph("chart-column", 15.0, l.soft)).child(div().min_w_0().truncate().child(table.measures[selected].title.clone()));
    let title = if table.measures.len() > 1 {
        let names: Vec<_> = table.measures.iter().map(|m| m.title.clone()).collect();
        let me = cx.weak_entity();
        title = title.child(glyph("chevron-down", 12.0, l.soft));
        menu::trigger(("table-metric", at), true, move |_, _| names.iter().enumerate().map(|(i, name)| {
            let me = me.clone();
            Entry::row(name.clone(), move |_, cx| { let _ = me.update(cx, |a, cx| {
                if let Some(Block::Table(t)) = a.blocks.get_mut(at) && i < t.measures.len() {
                    t.selected = i;
                    t.show(current);
                    cx.notify();
                }
            }); }).on(i == selected)
        }).collect(), title).max_w_full().cursor_pointer().into_any_element()
    } else { title.into_any_element() };
    let modes = [(None, "table", t!("Ver la tabla")), (Some(Kind::Bar), "chart-column", t!("Gráfica de barras")), (Some(Kind::Line), "chart-line", t!("Gráfica de líneas"))];
    let mut strip = div().flex().flex_none().items_center().rounded(crate::look::corner::TILE).p(px(2.0)).bg(l.ink.opacity(0.035));
    for (i, (kind, icon, tip)) in modes.into_iter().enumerate() {
        let on = current == kind;
        strip = strip.child(tap(("table-view", at * 3 + i), move |p, _, _| {
            div().size(px(26.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON)
                .bg(if on { if l.paper.l < 0.5 { l.ink.opacity(0.14) } else { white().opacity(0.8) } } else { l.ink.opacity(p.light * 0.07) })
                .child(glyph(icon, 15.0 * p.scale, if on { l.ink } else { l.soft }))
        }).size(px(26.0)).aria_label(tip).aria_selected(on).says(tip, "")
            .on_click(cx.listener(move |a, _, _, cx| if !on && let Some(Block::Table(t)) = a.blocks.get_mut(at) {
                t.show(kind);
                cx.notify();
            })));
    }
    div().flex().items_center().gap(px(8.0)).pl(px(12.0)).pr(px(8.0)).py(px(6.0)).border_b_1().border_color(l.ink.opacity(0.08))
        .child(div().flex_1().min_w_0().overflow_hidden().child(title)).child(strip).child(copy)
}
