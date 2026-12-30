//! Figures worked out here from a spreadsheet or a CSV of the user, by a recipe: which columns, how they are grouped and what is
//! done with them. No number goes through a model, so the same file and the same recipe always give the same figure. What it was
//! made with can be taken away: the clean data and a Python program that works it out again.
use crate::{Done, Kind, fold::Folded, kind, sheet::{self, Book}, text};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, path::Path};

pub const KINDS: [&str; 7] = ["bar", "line", "area", "pie", "donut", "scatter", "stat"];
pub const OPERATIONS: [&str; 8] = ["none", "sum", "mean", "median", "count", "min", "max", "sd"];
pub const TESTS: [&str; 7] = ["=", "!=", ">", ">=", "<", "<=", "contains"];
/// What the drawing takes.
const SERIES: usize = 8;
const POINTS: usize = 2000;
const ROWS: usize = 200_000;
/// How far down the names of the columns may be: many sheets have a title over them.
const HEAD: usize = 30;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filter { pub column: String, pub is: String, pub value: String }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recipe {
    pub path: String, pub sheet: String, pub range: String,
    pub kind: String, pub x: String, pub y: Vec<String>,
    /// The column whose values make each series.
    pub by: String,
    pub operation: String,
    /// `month` or `year`: the dates of `x`, together.
    pub every: String,
    /// `name`, `up` or `down`; as they come if empty.
    pub order: String,
    /// Only the first so many, once in order. All if it is 0.
    pub most: usize,
    pub filters: Vec<Filter>,
    pub title: String, pub unit: String, pub xunit: String, pub horizontal: bool, pub stacked: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Made {
    /// The chart, as the `chart` block takes it.
    pub spec: Value,
    /// The rows it was made with, already clean, with the names of their columns first.
    pub data: Vec<Vec<String>>,
    /// Rows of the file, rows used, and cells left out for not being a number.
    pub rows: usize, pub used: usize, pub blank: usize,
    pub hash: String,
}

/// Tells whether a file is the same one, not who made it: FNV-1a over its bytes.
pub fn hash(path: &Path) -> Done<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|_| t!("El archivo ya no está donde estaba."))?;
    let (mut h, mut long, mut some) = (0xcbf2_9ce4_8422_2325u64, 0u64, vec![0u8; 1 << 16]);
    loop {
        let n = file.read(&mut some).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        long += n as u64;
        for b in &some[..n] { h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3); }
    }
    Ok(format!("{h:016x}-{long:x}"))
}

/// The rows of a text of values apart by a sign, whichever it is.
fn separated(text: &str) -> (Vec<Vec<String>>, char) {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let mark = ['\t', ';', ',', '|'].into_iter().max_by_key(|m| (first.matches(*m).count(), *m == ',')).unwrap_or(',');
    let (mut rows, mut row, mut cell, mut quoted) = (vec![], vec![], String::new(), false);
    let mut all = text.chars().peekable();
    while let Some(c) = all.next() {
        match c {
            '"' if quoted && all.peek() == Some(&'"') => { all.next(); cell.push('"'); }
            '"' if quoted || cell.trim().is_empty() => { quoted = !quoted; if quoted { cell.clear(); } }
            c if c == mark && !quoted => row.push(std::mem::take(&mut cell).trim().to_owned()),
            '\r' if !quoted => {}
            '\n' if !quoted => { row.push(std::mem::take(&mut cell).trim().to_owned()); rows.push(std::mem::take(&mut row)); if rows.len() > ROWS + HEAD { break; } }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() { row.push(cell.trim().to_owned()); rows.push(row); }
    let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
    for r in &mut rows { r.resize(wide, String::new()); }
    (rows, mark)
}
struct Table { rows: Vec<Vec<String>>, sheet: bool, /** Decimals after a comma. */ comma: bool }
fn table(path: &Path, r: &Recipe) -> Done<Table> {
    let too = || tf!("Tiene más de {} filas: usa una parte con range.", ROWS);
    let (mut rows, sheet, comma) = match kind(path) {
        Some(Kind::Sheet) => {
            let tab = Book::open(path)?.named(&r.sheet)?;
            // Half a sheet would give a wrong figure that looks right.
            if tab.cut && r.range.is_empty() { return Err(tf!("La hoja tiene {} filas y solo puedo calcular con {}: usa una parte con range.", tab.total, sheet::ROWS)); }
            (tab.numbers(), true, false)
        }
        Some(Kind::Text) if path.extension().is_some_and(|e| ["csv", "tsv", "txt"].iter().any(|k| e.eq_ignore_ascii_case(k))) => {
            let (rows, mark) = separated(&text::words(path)?);
            if rows.len() > ROWS { return Err(too()); }
            (rows, false, mark == ';')
        }
        _ => return Err(t!("Las figuras se hacen con un Excel, un OpenDocument o un CSV.").into()),
    };
    if !r.range.trim().is_empty() {
        let (down, across) = sheet::span(&r.range, rows.len(), rows.first().map_or(0, Vec::len)).filter(|(a, b)| !a.is_empty() && !b.is_empty()).ok_or_else(|| tf!("No entiendo el rango «{}». Escríbelo como B2:D40.", r.range))?;
        rows = rows[down].iter().map(|r| r[across.clone()].to_vec()).collect();
    }
    Ok(Table { rows, sheet, comma })
}

/// What stands for nothing.
fn empty(cell: &str) -> bool { matches!(cell.trim().to_lowercase().as_str(), "" | "-" | "–" | "—" | "na" | "n/a" | "nan" | "null" | "none" | "s/d" | "#n/a") }
fn number(cell: &str, comma: bool, sheet: bool) -> Option<f64> {
    if sheet && let Ok(n) = cell.parse::<f64>() { return Some(n).filter(|n| n.is_finite()); }
    let minus = cell.trim_start().starts_with(['-', '−']) || cell.trim().starts_with('(') && cell.trim().ends_with(')');
    // The point of «S/. 20» is of the sign, not of the figure.
    let bare: String = cell.replace("S/.", "").chars().filter(|c| !c.is_whitespace() && *c != '\'').collect();
    let bare = bare.trim_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').trim_end_matches(['.', ',']);
    // What has letters inside is a name with digits, not a figure.
    if !bare.contains(|c: char| c.is_ascii_digit()) || bare.contains(|c: char| c.is_alphabetic() && c != 'e' && c != 'E') || cell.chars().filter(|c| c.is_alphabetic()).count() > 3 { return None; }
    let plain = if comma { bare.replace('.', "").replace(',', ".") } else { bare.replace(',', "") };
    plain.parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| if minus { -n.abs() } else { n })
}
/// Whether the decimals of a column go after a comma: one that cannot be read otherwise says it for all.
fn commas(cells: &[&String], semicolon: bool) -> bool {
    let after = |c: &str| c.rfind(',').map(|n| c[n + 1..].chars().take_while(char::is_ascii_digit).count());
    cells.iter().any(|c| c.matches(',').count() == 1 && c.rfind('.') < c.rfind(',') && after(c).is_some_and(|n| n != 3 && n > 0)) || semicolon && cells.iter().any(|c| c.contains(','))
}
fn written(n: f64) -> String {
    let n = tidy(n);
    if n == n.trunc() && n.abs() < 1e15 { format!("{}", n as i64) } else { n.to_string() }
}
/// 0.1 + 0.2 is 0.3.
fn tidy(n: f64) -> f64 { format!("{n:.12e}").parse().unwrap_or(n) }

/// «31/12/2026 10:30» as «2026-12-31 10:30». `None` if it is not a date.
fn dated(cell: &str, month_first: bool) -> Option<String> {
    let (day, time) = cell.split_once([' ', 'T']).unwrap_or((cell, ""));
    let parts: Vec<&str> = day.split(['/', '-', '.']).collect();
    let [a, b, c] = parts[..] else { return (parts.len() == 2 && parts[0].len() == 4).then(|| cell.to_owned()).filter(|_| parts[1].parse::<u8>().is_ok_and(|m| (1..=12).contains(&m))) };
    let (y, m, d) = if a.len() == 4 { (a, b, c) } else if month_first { (c, a, b) } else { (c, b, a) };
    let (y, m, d) = (y.parse::<u32>().ok()?, m.parse::<u32>().ok()?, d.parse::<u32>().ok()?);
    let y = if y < 100 { 2000 + y } else { y };
    if !(1000..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) { return None; }
    Some(format!("{y:04}-{m:02}-{d:02}{}", if time.is_empty() { String::new() } else { format!(" {time}") }))
}
/// All of a column as dates, or none.
fn dates(cells: &[&String]) -> Option<Vec<String>> {
    let parts: Vec<Vec<&str>> = cells.iter().filter(|c| !empty(c)).map(|c| c.split([' ', 'T']).next().unwrap_or("").split(['/', '-', '.']).collect()).collect();
    let over = |at: usize| parts.iter().any(|p| p.len() == 3 && p[0].len() < 4 && p[at].parse::<u32>().is_ok_and(|n| n > 12));
    // The day goes first unless some date can only be the other way.
    let month_first = over(1) && !over(0);
    if parts.is_empty() { return None; }
    cells.iter().map(|c| if empty(c) { Some(String::new()) } else { dated(c.trim(), month_first) }).collect()
}

fn work(operation: &str, all: &[f64]) -> Option<f64> {
    let (n, sum) = (all.len() as f64, all.iter().sum::<f64>());
    if operation == "count" { return Some(n); }
    if all.is_empty() { return None; }
    Some(tidy(match operation {
        "sum" => sum,
        "mean" => sum / n,
        "median" => { let mut s = all.to_vec(); s.sort_by(f64::total_cmp); let h = s.len() / 2; if s.len() % 2 == 0 { (s[h - 1] + s[h]) / 2.0 } else { s[h] } }
        "min" => all.iter().copied().fold(f64::INFINITY, f64::min),
        "max" => all.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        // Of a sample, as every program of statistics gives it.
        "sd" => { if all.len() < 2 { return None; } let mean = sum / n; (all.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt() }
        _ => all[0],
    }))
}

pub fn make(path: &Path, r: &Recipe) -> Done<Made> {
    let known = |all: &[&str], said: &str, name: &str| if all.contains(&said) { Ok(()) } else { Err(tf!("«{said}» no vale en {name}. Usa: {}.", all.join(", "), said = said, name = name)) };
    known(&KINDS, &r.kind, "kind")?;
    let operation = if r.operation.is_empty() { "none" } else { r.operation.as_str() };
    known(&OPERATIONS, operation, "operation")?;
    known(&["", "month", "year"], &r.every, "every")?;
    known(&["", "name", "up", "down"], &r.order, "order")?;
    let (dots, single) = (r.kind == "scatter", r.kind == "stat");
    if dots && operation != "none" { return Err(t!("Una figura de puntos muestra cada fila: no lleva operación.").into()); }
    if single && operation == "none" { return Err(t!("Una sola cifra necesita una operación, como mean o sum.").into()); }
    if !single && r.x.trim().is_empty() { return Err(t!("Falta x: la columna de los nombres o del eje.").into()); }
    if r.y.is_empty() && operation != "count" { return Err(t!("Falta y: la columna de los números.").into()); }
    if r.y.len() > 1 && (!r.by.is_empty() || dots || single) { return Err(t!("Con by, puntos o una sola cifra solo cabe una columna en y.").into()); }
    let table = table(path, r)?;

    // The columns, by their name or their letter, under the first row that has them all.
    let asked: Vec<&str> = std::iter::once(r.x.as_str()).chain(r.y.iter().map(String::as_str)).chain(std::iter::once(r.by.as_str())).chain(r.filters.iter().map(|f| f.column.as_str())).filter(|n| !n.trim().is_empty()).collect();
    let find = |row: &[String], name: &str| { let want = Folded::new(name).text; row.iter().position(|c| c == name).or_else(|| row.iter().position(|c| !c.is_empty() && Folded::new(c).text == want)) };
    let head = (0..table.rows.len().min(HEAD)).find(|n| asked.iter().all(|a| find(&table.rows[*n], a).is_some()));
    let Some(head) = head else {
        let first = table.rows.iter().find(|r| r.iter().filter(|c| !c.is_empty()).count() > 1).or(table.rows.first()).cloned().unwrap_or_default();
        return Err(tf!("No encuentro todas las columnas {}. Las que hay: {}.", asked.join(", "), first.iter().filter(|c| !c.is_empty()).take(40).cloned().collect::<Vec<_>>().join(", ")));
    };
    let names = table.rows[head].clone();
    let at = |name: &str| if name.trim().is_empty() { None } else { find(&names, name) };
    let body: Vec<&Vec<String>> = table.rows[head + 1..].iter().filter(|r| r.iter().any(|c| !c.is_empty())).collect();
    let style = |c: usize| { let all: Vec<&String> = body.iter().map(|r| &r[c]).collect(); commas(&all, table.comma) };
    let styles: HashMap<usize, bool> = asked.iter().filter_map(|n| at(n)).map(|c| (c, style(c))).collect();
    let read = |row: &[String], c: usize| number(&row[c], styles[&c], table.sheet);

    for f in &r.filters { known(&TESTS, &f.is, "filters.is")?; }
    let passes = |row: &[String]| r.filters.iter().all(|f| {
        let c = at(&f.column).unwrap_or(0);
        let (cell, want) = (Folded::new(&row[c]).text, Folded::new(&f.value).text);
        let both = read(row, c).zip(f.value.trim().parse::<f64>().ok().or_else(|| number(&f.value, styles[&c], false)));
        match f.is.as_str() {
            "contains" => cell.contains(&want),
            "=" => both.map_or(cell == want, |(a, b)| a == b), "!=" => both.map_or(cell != want, |(a, b)| a != b),
            sign => {
                // Dates are told apart by how they are written, from the year down.
                let order = both.and_then(|(a, b)| a.partial_cmp(&b)).or_else(|| Some(dated(&row[c], false)?.cmp(&dated(&f.value, false)?)));
                order.is_some_and(|o| match sign { ">" => o.is_gt(), ">=" => o.is_ge(), "<" => o.is_lt(), _ => o.is_le() })
            }
        }
    });
    let kept: Vec<&Vec<String>> = body.iter().copied().filter(|r| passes(r)).collect();
    if kept.is_empty() { return Err(t!("Ninguna fila cumple lo que pides.").into()); }

    let (x, by) = (at(&r.x), at(&r.by));
    let ys: Vec<usize> = r.y.iter().filter_map(|n| at(n)).collect();
    let mut axis: Vec<String> = match x {
        None => vec![String::new(); kept.len()],
        Some(c) => { let all: Vec<&String> = kept.iter().map(|r| &r[c]).collect(); if dots { all.into_iter().cloned().collect() } else { dates(&all).unwrap_or_else(|| all.into_iter().cloned().collect()) } }
    };
    if !r.every.is_empty() {
        let long = if r.every == "month" { 7 } else { 4 };
        for (a, row) in axis.iter_mut().zip(&kept) {
            if a.is_empty() { continue; }
            if dated(&row[x.unwrap_or(0)], false).is_none() && dated(a, false).is_none() { return Err(tf!("«{}» no tiene fechas que juntar con every.", r.x)); }
            *a = a.chars().take(long).collect();
        }
    }
    // The clean rows: nothing from here on looks at the file again.
    let mut data: Vec<Vec<String>> = vec![x.iter().chain(&by).chain(&ys).map(|c| names[*c].clone()).collect()];
    let (mut blank, mut used) = (0, 0);
    struct Row { x: String, by: String, y: Vec<Option<f64>> }
    let mut rows: Vec<Row> = vec![];
    for (row, name) in kept.iter().zip(axis) {
        if x.is_some() && empty(&name) || by.is_some_and(|c| empty(&row[c])) { blank += 1; continue; }
        let name = if dots { match x.and_then(|c| read(row, c)) { Some(n) => written(n), None => { blank += 1; continue; } } } else { name };
        let y: Vec<Option<f64>> = ys.iter().map(|c| read(row, *c)).collect();
        blank += y.iter().filter(|v| v.is_none()).count();
        if !y.is_empty() && y.iter().all(Option::is_none) { continue; }
        used += 1;
        let by = by.map(|c| row[c].clone()).unwrap_or_default();
        data.push(x.map(|_| name.clone()).into_iter().chain(at(&r.by).map(|_| by.clone())).chain(y.iter().map(|v| v.map(written).unwrap_or_default())).collect());
        rows.push(Row { x: name, by, y });
    }
    if used == 0 { return Err(tf!("No hay números en {}.", r.y.join(", "))); }

    let mut spec = json!({"kind": r.kind});
    for (key, value) in [("title", &r.title), ("unit", &r.unit), ("xunit", &r.xunit)] { if !value.trim().is_empty() { spec[key] = json!(value.trim()); } }
    if r.horizontal { spec["horizontal"] = json!(true); }
    if r.stacked { spec["stacked"] = json!(true); }
    let place = |all: &mut Vec<String>, one: &str| all.iter().position(|a| a == one).unwrap_or_else(|| { all.push(one.into()); all.len() - 1 });
    let many = |n: usize| if n > SERIES { Err(tf!("«{}» daría {n} series y caben {SERIES}: usa filters u otra columna.", r.by, n = n, SERIES = SERIES)) } else { Ok(()) };
    let mut groups: Vec<String> = vec![];
    if single {
        let all: Vec<f64> = if ys.is_empty() { vec![0.0; rows.len()] } else { rows.iter().filter_map(|r| r.y[0]).collect() };
        spec["value"] = json!(work(operation, &all).ok_or(t!("No hay bastantes números para calcularla."))?);
    } else if dots {
        if rows.len() > POINTS { return Err(tf!("Son {} puntos y caben {POINTS}: usa filters o range.", rows.len(), POINTS = POINTS)); }
        let mut series: Vec<Vec<Value>> = vec![];
        for row in &rows { let g = place(&mut groups, &row.by); if g == series.len() { series.push(vec![]); } series[g].push(json!([row.x.parse::<f64>().unwrap_or(0.0), row.y[0]])); }
        many(groups.len())?;
        spec["subtitle"] = json!(tf!("{} según {}", names[ys[0]], names[x.unwrap_or(0)]));
        spec["series"] = groups.iter().zip(series).map(|(name, points)| json!({"name": name, "points": points})).collect();
    } else {
        let (mut labels, mut cells): (Vec<String>, HashMap<(usize, usize), Vec<f64>>) = (vec![], HashMap::new());
        let mut index: HashMap<String, usize> = HashMap::new();
        for row in &rows {
            let l = *index.entry(row.x.clone()).or_insert_with(|| { labels.push(row.x.clone()); labels.len() - 1 });
            let g = if by.is_some() { place(&mut groups, &row.by) } else { 0 };
            if ys.is_empty() { cells.entry((g, l)).or_default().push(0.0); }
            for (n, v) in row.y.iter().enumerate() { if let Some(v) = v { cells.entry((if by.is_some() { g } else { n }, l)).or_default().push(*v); } }
        }
        if by.is_none() { groups = if ys.is_empty() { vec![t!("Filas").into()] } else { ys.iter().map(|c| names[*c].clone()).collect() }; }
        many(groups.len())?;
        // Two rows with the same name and no word of what to do with them: one of the two would be lost.
        if operation == "none" && let Some(((_, l), _)) = cells.iter().find(|c| c.1.len() > 1) { return Err(tf!("«{}» sale en varias filas: elige una operación, como mean o sum.", labels[*l])); }
        let value = |g: usize, l: usize| cells.get(&(g, l)).and_then(|all| work(operation, all)).or((operation == "count").then_some(0.0));
        let mut order: Vec<usize> = (0..labels.len()).collect();
        let total = |l: usize| (0..groups.len()).filter_map(|g| value(g, l)).sum::<f64>();
        let numbers: Option<Vec<f64>> = labels.iter().map(|l| l.parse().ok()).collect();
        let running = matches!(r.kind.as_str(), "line" | "area") && (numbers.is_some() || labels.iter().all(|l| dated(l, false).is_some())) || !r.every.is_empty();
        match r.order.as_str() {
            "up" => order.sort_by(|a, b| total(*a).total_cmp(&total(*b))),
            "down" => order.sort_by(|a, b| total(*b).total_cmp(&total(*a))),
            o if o == "name" || running => match &numbers { Some(n) => order.sort_by(|a, b| n[*a].total_cmp(&n[*b])), None => order.sort_by_cached_key(|n| Folded::new(&labels[*n]).text) },
            _ => {}
        }
        if r.most > 0 { order.truncate(r.most); }
        if order.len() > POINTS { return Err(tf!("Son {} puntos y caben {POINTS}: usa filters o range.", order.len(), POINTS = POINTS)); }
        let names: Vec<&String> = order.iter().map(|l| &labels[*l]).collect();
        if matches!(r.kind.as_str(), "pie" | "donut") {
            if groups.len() > 1 { return Err(t!("Un reparto lleva una sola serie.").into()); }
            spec["slices"] = order.iter().filter_map(|l| Some(json!({"label": labels[*l], "value": value(0, *l)?}))).collect();
        } else {
            spec["labels"] = json!(names);
            spec["series"] = groups.iter().enumerate().map(|(g, name)| json!({"name": name, "values": order.iter().map(|l| value(g, *l)).collect::<Vec<_>>()})).collect();
        }
    }
    Ok(Made { spec, data, rows: body.len(), used, blank, hash: hash(path)? })
}

/// The clean data as a CSV any program reads.
pub fn csv(data: &[Vec<String>]) -> String {
    let cell = |c: &String| if c.contains([',', '"', '\n', '\r']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() };
    data.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join(",") + "\n").collect()
}
/// A Python program that works the figure out again from `datos.csv`. The sums need nothing but Python; the drawing, matplotlib.
pub fn script(r: &Recipe) -> String {
    let lit = |t: &str| serde_json::to_string(t).unwrap_or_default();
    let flag = |b: bool| if b { "True" } else { "False" };
    let operation = if r.operation.is_empty() { "none" } else { &r.operation };
    format!(r#"# Figura hecha con Bruh. Vuelve a calcularla con los datos de datos.csv:
#   python3 figura.py             muestra los números
#   python3 figura.py figura.png  además la dibuja (necesita matplotlib)
import csv, statistics, sys
from pathlib import Path

TIPO, OPERACION, ORDEN, MAXIMO = {kind}, {operation}, {order}, {most}
TITULO, UNIDAD, UNIDAD_X = {title}, {unit}, {xunit}
CON_X, CON_GRUPO, POR_FECHAS = {x}, {by}, {every}
HORIZONTAL, APILADA = {horizontal}, {stacked}

OPERACIONES = {{
    "none": lambda v: v[0], "sum": sum, "mean": statistics.fmean, "median": statistics.median, "count": len,
    "min": min, "max": max, "sd": lambda v: statistics.stdev(v) if len(v) > 1 else None,
}}

with open(Path(__file__).with_name("datos.csv"), encoding="utf-8", newline="") as archivo:
    cabecera, *filas = list(csv.reader(archivo))
primera = int(CON_X) + int(CON_GRUPO)
columnas = cabecera[primera:] or ["Filas"]

def numero(texto):
    try: return float(texto)
    except ValueError: return None

if TIPO == "scatter":
    series = {{}}
    for fila in filas:
        series.setdefault(fila[1] if CON_GRUPO else "", []).append((float(fila[0]), float(fila[primera])))
    for nombre, puntos in series.items():
        for x, y in puntos: print(nombre, x, y, sep="\t")
else:
    celdas, nombres, series = {{}}, [], ([] if CON_GRUPO else list(columnas))
    for fila in filas:
        x = fila[0] if CON_X else ""
        if x not in nombres: nombres.append(x)
        if CON_GRUPO and fila[1] not in series: series.append(fila[1])
        valores = [numero(v) for v in fila[primera:]] if len(cabecera) > primera else [0.0]
        for columna, valor in zip(columnas, valores):
            if valor is not None: celdas.setdefault((fila[1] if CON_GRUPO else columna, x), []).append(valor)
    def valor(serie, x):
        todos = celdas.get((serie, x), [])
        return OPERACIONES[OPERACION](todos) if todos else (0 if OPERACION == "count" else None)
    def total(x): return sum(v for v in (valor(s, x) for s in series) if v is not None)
    numeros = all(numero(x) is not None for x in nombres)
    fechas = all(len(x) >= 7 and x[:4].isdigit() and x[4] == "-" for x in nombres)
    if ORDEN in ("up", "down"): nombres.sort(key=total, reverse=ORDEN == "down")
    elif ORDEN == "name" or POR_FECHAS or (TIPO in ("line", "area") and (numeros or fechas)): nombres.sort(key=numero if numeros else str.lower)
    if MAXIMO: nombres = nombres[:MAXIMO]
    print("", *series, sep="\t")
    for x in nombres: print(x, *(valor(s, x) for s in series), sep="\t")

if len(sys.argv) > 1:
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    figura, eje = plt.subplots(figsize=(7.2, 4.4), layout="constrained")
    if TIPO == "scatter":
        for nombre, puntos in series.items(): eje.scatter(*zip(*puntos), s=18, label=nombre)
        eje.set_xlabel(cabecera[0] + (f" ({{UNIDAD_X}})" if UNIDAD_X else ""))
        eje.set_ylabel(cabecera[primera] + (f" ({{UNIDAD}})" if UNIDAD else ""))
    elif TIPO == "stat":
        eje.axis("off")
        eje.text(0.5, 0.5, f"{{valor(series[0], ''):g}} {{UNIDAD}}", ha="center", va="center", fontsize=40)
    elif TIPO in ("pie", "donut"):
        eje.pie([valor(series[0], x) or 0 for x in nombres], labels=nombres, autopct="%1.0f%%", wedgeprops={{"width": 0.4}} if TIPO == "donut" else None)
    else:
        sitios, bases, ancho = range(len(nombres)), [0.0] * len(nombres), 0.8 / (1 if APILADA else len(series))
        for n, serie in enumerate(series):
            alturas = [valor(serie, x) for x in nombres]
            llenas = [a if a is not None else float("nan") for a in alturas]
            if TIPO == "bar":
                en = [s if APILADA else s - 0.4 + ancho * (n + 0.5) for s in sitios]
                if HORIZONTAL: eje.barh(en, llenas, ancho, left=bases, label=serie)
                else: eje.bar(en, llenas, ancho, bottom=bases, label=serie)
            else:
                arriba = [a + b for a, b in zip(llenas, bases)]
                eje.plot(sitios, arriba, label=serie)
                if TIPO == "area": eje.fill_between(sitios, bases, arriba, alpha=0.3)
            if APILADA: bases = [b + (a or 0) for a, b in zip(alturas, bases)]
        if TIPO == "bar" and HORIZONTAL:
            eje.set_yticks(sitios, nombres); eje.invert_yaxis(); eje.set_xlabel(UNIDAD)
        else:
            paso = max(1, len(nombres) // 12)
            eje.set_xticks(list(sitios)[::paso], nombres[::paso], rotation=0 if len(nombres) < 8 else 45); eje.set_ylabel(UNIDAD)
    if TIPO not in ("pie", "donut", "stat") and len(series) > 1: eje.legend(frameon=False)
    if TITULO: eje.set_title(TITULO)
    figura.savefig(sys.argv[1], dpi=200)
"#, kind = lit(&r.kind), operation = lit(operation), order = lit(&r.order), most = r.most, title = lit(&r.title), unit = lit(&r.unit), xunit = lit(&r.xunit),
        x = flag(!r.x.trim().is_empty()), by = flag(!r.by.trim().is_empty()), every = flag(!r.every.is_empty()), horizontal = flag(r.horizontal), stacked = flag(r.stacked))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(name: &str, text: &str) -> std::path::PathBuf { let p = std::env::temp_dir().join(format!("bruh-figures-{}-{name}", std::process::id())); std::fs::write(&p, text).unwrap(); p }
    fn recipe(kind: &str, x: &str, y: &[&str], operation: &str) -> Recipe { Recipe { kind: kind.into(), x: x.into(), y: y.iter().map(|t| t.to_string()).collect(), operation: operation.into(), ..Recipe::default() } }
    const SALES: &str = "Ventas de la tienda;;;\nFecha;Zona;Total;Unidades\n15/01/2026;Norte;1.200,50;3\n20/01/2026;Sur;800;2\n03/02/2026;Norte;S/ 100,5;1\n28/02/2026;Sur;n/a;4\n01/03/2026;Norte;-50;1\n";

    #[test]
    fn a_figure_comes_out_of_its_file() {
        let path = file("a.csv", SALES);
        let made = make(&path, &Recipe { every: "month".into(), ..recipe("line", "fecha", &["total"], "sum") }).unwrap();
        assert_eq!(made.spec, json!({"kind": "line", "labels": ["2026-01", "2026-02", "2026-03"], "series": [{"name": "Total", "values": [2000.5, 100.5, -50.0]}]}));
        assert_eq!((made.rows, made.used, made.blank), (5, 4, 1));
        assert_eq!(csv(&made.data), "Fecha,Total\n2026-01,1200.5\n2026-01,800\n2026-02,100.5\n2026-03,-50\n");
        let zones = make(&path, &Recipe { order: "down".into(), ..recipe("bar", "Zona", &["Total"], "mean") }).unwrap();
        assert_eq!((&zones.spec["labels"], &zones.spec["series"][0]["values"]), (&json!(["Sur", "Norte"]), &json!([800.0, 417.0])));
        let split = make(&path, &Recipe { by: "Zona".into(), every: "month".into(), ..recipe("bar", "Fecha", &["Unidades"], "sum") }).unwrap();
        assert_eq!(split.spec["series"], json!([{"name": "Norte", "values": [3.0, 1.0, 1.0]}, {"name": "Sur", "values": [2.0, 4.0, null]}]));
        let count = make(&path, &Recipe { filters: vec![Filter { column: "Unidades".into(), is: ">=".into(), value: "2".into() }], ..recipe("pie", "Zona", &[], "count") }).unwrap();
        assert_eq!(count.spec["slices"], json!([{"label": "Norte", "value": 1.0}, {"label": "Sur", "value": 2.0}]));
        let one = make(&path, &recipe("stat", "", &["Unidades"], "median")).unwrap();
        assert_eq!(one.spec["value"], json!(2.0));
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn what_would_mislead_is_refused() {
        let path = file("b.csv", SALES);
        let why = |r: Recipe| make(&path, &r).unwrap_err();
        assert!(why(recipe("bar", "Zona", &["Total"], "none")).contains("varias filas"));
        assert!(why(recipe("bar", "Región", &["Total"], "sum")).contains("Unidades") || why(recipe("bar", "Región", &["Total"], "sum")).contains("Región"));
        assert!(why(recipe("radar", "Zona", &["Total"], "sum")).contains("bar, line"));
        assert!(why(recipe("bar", "Total", &["Zona"], "sum")).contains("No hay números"));
        assert!(why(Recipe { every: "month".into(), ..recipe("bar", "Zona", &["Total"], "sum") }).contains("fechas"));
        assert!(make(Path::new("/x.pdf"), &recipe("bar", "a", &["b"], "sum")).is_err());
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn a_file_that_changed_is_told() {
        let path = file("c.csv", SALES);
        let before = hash(&path).unwrap();
        assert_eq!(before, hash(&path).unwrap());
        std::fs::write(&path, SALES.replace("800", "801")).unwrap();
        assert_ne!(before, hash(&path).unwrap());
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn values_apart_by_signs_are_read_with_their_quotes() {
        assert_eq!(separated("a,b\n\"uno, dos\",\"di \"\"sí\"\"\"\n3\n").0, [["a", "b"], ["uno, dos", "di \"sí\""], ["3", ""]]);
        assert_eq!([number("1,234.5", false, false), number("1.234,5", true, false), number("(12)", false, false), number("82 %", false, false), number("Zona 3", false, false)], [Some(1234.5), Some(1234.5), Some(-12.0), Some(82.0), None]);
        let (a, b) = ("03/25/2026".to_owned(), "04/02/2026".to_owned());
        assert_eq!(dates(&[&a, &b]), Some(vec!["2026-03-25".into(), "2026-04-02".into()]));
    }
    /// The program that is taken away gives the same numbers. Without Python there is nothing to compare with.
    #[test]
    fn python_works_out_the_same() {
        let python = if cfg!(windows) { "python" } else { "python3" };
        if !std::process::Command::new(python).arg("--version").output().is_ok_and(|o| o.status.success()) { return; }
        let path = file("d.csv", SALES);
        let folder = std::env::temp_dir().join(format!("bruh-figures-py-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for r in [Recipe { by: "Zona".into(), every: "month".into(), ..recipe("line", "Fecha", &["Total"], "sum") }, Recipe { order: "down".into(), ..recipe("bar", "Zona", &["Total", "Unidades"], "sd") }, Recipe { most: 1, ..recipe("bar", "Zona", &["Unidades"], "median") }, recipe("bar", "Zona", &[], "count")] {
            let made = make(&path, &r).unwrap();
            std::fs::write(folder.join("datos.csv"), csv(&made.data)).unwrap();
            std::fs::write(folder.join("figura.py"), script(&r)).unwrap();
            let out = std::process::Command::new(python).arg("-I").arg(folder.join("figura.py")).env("PYTHONIOENCODING", "utf-8").output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            let said = String::from_utf8(out.stdout).unwrap();
            let rows: Vec<Vec<&str>> = said.lines().skip(1).map(|l| l.split('\t').collect()).collect();
            assert_eq!(rows.iter().map(|r| r[0]).collect::<Vec<_>>(), made.spec["labels"].as_array().unwrap().iter().filter_map(Value::as_str).collect::<Vec<_>>());
            for (s, serie) in made.spec["series"].as_array().unwrap().iter().enumerate() { for (l, value) in serie["values"].as_array().unwrap().iter().enumerate() {
                let other = rows[l][s + 1].parse::<f64>().ok();
                assert!(match (value.as_f64(), other) { (Some(a), Some(b)) => (a - b).abs() < 1e-9 * a.abs().max(1.0), (a, b) => a.is_none() && b.is_none() }, "{value} {other:?}\n{said}");
            } }
        }
        std::fs::remove_dir_all(folder).unwrap();
        std::fs::remove_file(path).unwrap();
    }
}
