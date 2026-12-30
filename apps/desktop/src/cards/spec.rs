//! A chart the model asks for in a ```chart block, as `ChartSpec.swift`. Only these kinds exist; anything else is refused with the reason.
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Line, Area, Bar, Pie, Donut, Sparkline, Stat, Scatter, Stats }
const KINDS: [(&str, Kind); 9] = [("line", Kind::Line), ("area", Kind::Area), ("bar", Kind::Bar), ("pie", Kind::Pie), ("donut", Kind::Donut), ("sparkline", Kind::Sparkline), ("stat", Kind::Stat), ("scatter", Kind::Scatter), ("stats", Kind::Stats)];
const ALIASES: [(&str, &str); 18] = [("doughnut", "donut"), ("dona", "donut"), ("column", "bar"), ("columns", "bar"), ("barras", "bar"), ("linea", "line"), ("línea", "line"), ("área", "area"), ("pastel", "pie"), ("tarta", "pie"), ("kpi", "stat"), ("metric", "stat"), ("number", "stat"), ("area", "area"), ("puntos", "scatter"), ("dispersion", "scatter"), ("dispersión", "scatter"), ("kpis", "stats")];
#[derive(Clone, Debug, PartialEq)]
pub struct Series { pub name: String, pub values: Vec<Option<f64>>, pub color: Option<String>, /// Only of a `scatter`: across, up and what it is.
    pub points: Vec<Dot> }
#[derive(Clone, Debug, PartialEq)]
pub struct Dot { pub x: f64, pub y: f64, pub label: String }
/// One of the figures of `stats`.
#[derive(Clone, Debug, PartialEq)]
pub struct Figure { pub label: String, pub value: f64, pub unit: Option<String>, pub delta: Option<f64>, pub caption: Option<String>, pub falls: bool }
/// A line to reach or to compare with.
#[derive(Clone, Debug, PartialEq)]
pub struct Target { pub value: f64, pub label: String }
#[derive(Clone, Debug, PartialEq)]
pub struct Slice { pub label: String, pub value: f64, pub color: Option<String> }
/// Where the points lie: in time (seconds), on a scale of numbers, or by name.
#[derive(Clone, Debug, PartialEq)]
pub enum Axis { Dates(Vec<f64>), Numbers(Vec<f64>), Names }
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSpec {
    pub kind: Kind, pub title: Option<String>, pub subtitle: Option<String>, pub unit: Option<String>,
    pub labels: Vec<String>, pub series: Vec<Series>, pub slices: Vec<Slice>,
    pub stacked: bool, pub horizontal: bool, pub curve: String, pub markers: bool,
    pub value: Option<f64>, pub delta: Option<f64>, pub caption: Option<String>,
    /// Going down is the good news: a cost, a delay.
    pub falls: bool,
    pub target: Option<Target>, pub xunit: Option<String>, pub figures: Vec<Figure>,
    /// What the small slices folded into «Otros» were, for who copies the figures.
    pub folded: Vec<Slice>,
    /// Worked out here from a file: which one it is, what it says of itself and the name of the file.
    pub origin: Option<Origin>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Origin { pub id: String, pub how: String, pub source: String }
#[derive(Debug, PartialEq)]
pub struct Problem(pub String);

pub(super) const LIMIT_SERIES: usize = 8;
pub(super) const LIMIT_POINTS: usize = 2000;
const LIMIT_SLICES: usize = 200;
const LIMIT_FIGURES: usize = 8;
/// More parts than these are not told apart: the smallest go together.
pub const PARTS: usize = 7;
/// Signs that go before the figure. The euro goes after it in Spanish, as prices are written there, and so do the codes everywhere.
const MONEY: [&str; 10] = ["$", "£", "¥", "S/", "S/.", "US$", "MX$", "R$", "₹", "₩"];
const CODES: [&str; 4] = ["€", "EUR", "USD", "PEN"];

/// A whole number without «.0», as it is written.
fn written(n: f64) -> String { if n == n.round() && n.abs() < 1e15 { format!("{}", n as i64) } else { n.to_string() } }
/// Thousands with a point and decimals with a comma in Spanish, the other way round in the rest; at most `places` of them.
pub fn number(n: f64, places: usize) -> String { grouped(n, places, 5) }
/// The same, with the thousands apart from so many digits on: a price has them from four.
fn grouped(n: f64, places: usize, from: usize) -> String {
    let text = format!("{:.*}", places, n.abs());
    let (whole, mut part) = text.split_once('.').map(|(a, b)| (a, b.trim_end_matches('0').to_owned())).unwrap_or((&text, String::new()));
    let (group, decimal) = if bruh_lang::now() == bruh_lang::Lang::Es { ('.', ',') } else { (',', '.') };
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 && whole.len() >= from { grouped.push(group); }
        grouped.push(c);
    }
    if !part.is_empty() { part.insert(0, decimal); }
    let zero = grouped == "0" && part.is_empty();
    format!("{}{grouped}{part}", if n < 0.0 && !zero { "-" } else { "" })
}

/// Seconds since 1970 of «2026-01-31», «2026-01» or «2026-01-31T10:30».
pub fn date(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.len() < 7 || !text.starts_with(|c: char| c.is_ascii_digit()) || !text.contains('-') { return None; }
    let (day, time) = text.split_once(['T', ' ']).unwrap_or((text, ""));
    let mut parts = day.split('-');
    let (y, m) = (parts.next()?.parse::<i64>().ok()?, parts.next()?.parse::<i64>().ok()?);
    let d = match parts.next() { Some(d) => d.parse::<i64>().ok()?, None => 1 };
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) { return None; }
    let mut seconds = 0.0;
    if !time.is_empty() {
        let clock = time.split(['Z', '+', '-']).next()?;
        let mut t = clock.split(':');
        seconds = t.next()?.parse::<f64>().ok()? * 3600.0 + t.next()?.parse::<f64>().ok()? * 60.0 + t.next().map_or(Some(0.0), |s| s.parse().ok())?;
    }
    // Days from the civil calendar.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    Some(days as f64 * 86400.0 + seconds)
}
/// «1 ene» for an axis, «1 ene 2026» or «1 ene, 10:30» for the card of values.
pub fn day(seconds: f64, timed: bool, year: bool) -> String {
    let z = (seconds / 86400.0).floor() as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    let base = bruh_lang::day_month(d as u32, m as u32);
    if timed { let s = seconds.rem_euclid(86400.0) as u64; format!("{base}, {}:{:02}", s / 3600, s / 60 % 60) } else if !year { base } else {
        match bruh_lang::now() { bruh_lang::Lang::Es => format!("{base} {y}"), bruh_lang::Lang::En => format!("{base}, {y}"), bruh_lang::Lang::Zh => format!("{y}年{base}") }
    }
}

/// What is optional and comes of the wrong kind is left out, as in `bruh_core::ui`: a slip in a detail does not cost the chart.
fn text_of(v: &Value, key: &str) -> Option<String> {
    match &v[key] { Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()), Value::Number(n) => Some(written(n.as_f64()?)), _ => None }
}
fn wrong(key: &str) -> Problem { Problem(tf!("Tipo equivocado en «{key}».", key = key)) }
fn num_of(v: &Value, key: &str) -> Option<f64> { figure(&v[key]) }
fn bool_of(v: &Value, key: &str) -> bool { match &v[key] { Value::Bool(b) => *b, Value::String(s) => s.trim() == "true", _ => false } }
fn list<T>(v: &Value, key: &str, item: impl Fn(&Value) -> Result<T, Problem>) -> Result<Vec<T>, Problem> {
    match &v[key] { Value::Null => Ok(vec![]), Value::Array(all) => all.iter().map(item).collect(), _ => Err(wrong(key)) }
}
fn need(v: &Value, key: &str) -> Result<String, Problem> { text_of(v, key).ok_or_else(|| Problem(tf!("Falta «{key}».", key = key))) }
fn falls(v: &Value) -> bool { matches!(v["better"].as_str(), Some("down" | "lower")) }

/// A number, or one written between quotes: «12», «12,5», «$1.234,50», «82 %». When its only sign could be of thousands or of
/// decimals («1.234») it is not guessed, except in a price, which has no three decimals.
fn figure(v: &Value) -> Option<f64> {
    let text = match v { Value::Number(n) => return n.as_f64().filter(|n| n.is_finite()), Value::String(s) => s, _ => return None };
    // The point of «S/. 20» is of the sign, not of the figure.
    let text = text.replace("S/.", "S/");
    // The minus may go before the sign of the money: «-$3».
    let (less, rest) = match text.trim().strip_prefix(['-', '−']) { Some(rest) => (true, rest), None => (false, text.trim()) };
    let bare = rest.trim_start_matches(|c: char| !c.is_ascii_digit() && !"-−+.,".contains(c)).trim_end_matches(|c: char| !c.is_ascii_digit());
    let bare: String = bare.chars().filter(|c| !c.is_whitespace()).map(|c| if c == '−' { '-' } else { c }).collect();
    let bare = if less { format!("-{bare}") } else { bare };
    let (points, commas) = (bare.matches('.').count(), bare.matches(',').count());
    let clean = match (points, commas) {
        (0, 0) => bare,
        // Both: the last one is of the decimals.
        (p, c) if p > 0 && c > 0 => if bare.rfind('.') > bare.rfind(',') { bare.replace(',', "") } else { bare.replace('.', "").replace(',', ".") },
        (p, c) if p + c > 1 => bare.replace(['.', ','], ""),
        _ => {
            let (whole, part) = bare.split_once(['.', ','])?;
            let whole_digits = whole.trim_start_matches(['-', '+']);
            if part.len() == 3 && (1..=3).contains(&whole_digits.len()) && whole_digits != "0" {
                if !MONEY.iter().chain(&CODES).any(|m| text.contains(m)) { return None; }
                bare.replace(['.', ','], "")
            } else { bare.replace(',', ".") }
        }
    };
    clean.parse().ok().filter(|n: &f64| n.is_finite())
}
/// The names other charts give to the same fields. The one of here wins when both come.
fn known_names(mut v: Value) -> Value {
    fn call(v: &mut Value, names: &[(&str, &str)]) {
        let Some(all) = v.as_object_mut() else { return };
        for (other, own) in names { if !all.contains_key(*own) && let Some(value) = all.remove(*other) { all.insert((*own).into(), value); } }
    }
    call(&mut v, &[("type", "kind"), ("categories", "labels"), ("datasets", "series"), ("segments", "slices"), ("stats", "items"), ("goal", "target")]);
    let dots = v["kind"].as_str().is_some_and(|k| { let k = k.trim().to_lowercase(); ALIASES.iter().find(|a| a.0 == k).map_or(k == "scatter", |a| a.1 == "scatter") });
    for (list, names) in [("series", &[("label", "name"), ("data", if dots { "points" } else { "values" })]), ("slices", &[("name", "label"), ("amount", "value")]), ("items", &[("name", "label"), ("amount", "value")])] {
        if let Some(all) = v.get_mut(list).and_then(Value::as_array_mut) { all.iter_mut().for_each(|one| call(one, names)); }
    }
    if let Some(one) = v.get_mut("target") { call(one, &[("name", "label")]); }
    v
}
/// One value of a series: nothing, a number, or why not.
fn value_of(v: &Value) -> Result<Option<f64>, Problem> {
    match v { Value::Null => Ok(None), Value::String(s) if matches!(s.trim(), "" | "-" | "—" | "–" | "null" | "N/A") => Ok(None), v => figure(v).map(Some).ok_or_else(|| wrong("series.values")) }
}
fn dot_of(v: &Value) -> Result<Dot, Problem> {
    let (x, y, label) = match v { Value::Array(all) => (all.first(), all.get(1), all.get(2)), v => (v.get("x"), v.get("y"), v.get("label")) };
    let read = |n: Option<&Value>| n.and_then(figure).ok_or_else(|| wrong("series.points"));
    Ok(Dot { x: read(x)?, y: read(y)?, label: label.and_then(Value::as_str).unwrap_or_default().trim().to_owned() })
}

/// A figure with its unit, as it is written in the language of the app.
pub fn shown(n: f64, unit: Option<&str>, short: bool) -> String {
    let unit = unit.unwrap_or("").trim();
    let (before, after) = (MONEY.contains(&unit) || unit == "€" && bruh_lang::now() != bruh_lang::Lang::Es, CODES.contains(&unit));
    let size = n.abs();
    let plain = if before { size } else { n };
    let text = if short && size >= 10_000.0 {
        let (by, mark) = if size >= 1e9 { (1e9, t!(" mil M")) } else if size >= 1e6 { (1e6, " M") } else { (1e3, t!(" mil")) };
        number(plain / by, 1) + mark
    } else { grouped(plain, if size < 10.0 { 2 } else if size < 1000.0 { 1 } else { 0 }, if before || after { 4 } else { 5 }) };
    // «S/ 12», as it is written there; the rest of the signs touch the figure.
    let gap = if unit.starts_with("S/") { "\u{a0}" } else { "" };
    if unit.is_empty() { text } else if before { format!("{}{unit}{gap}{text}", if n < 0.0 { "-" } else { "" }) } else { format!("{text}\u{a0}{unit}") }
}

impl ChartSpec {
    pub fn comparison(labels: Vec<String>, series: Vec<Series>, unit: Option<String>, kind: Kind) -> ChartSpec {
        let title = Some(series.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(" · "));
        let horizontal = kind == Kind::Bar && labels.len() <= 8 && labels.iter().any(|s| s.chars().count() > 14);
        ChartSpec {
            kind, title, subtitle: None, unit, labels, series, slices: vec![], stacked: false, horizontal,
            curve: "linear".into(), markers: true, value: None, delta: None, caption: None, falls: false,
            target: None, xunit: None, figures: vec![], folded: vec![], origin: None,
        }
    }

    /// The chart in a JSON text, made whole, or why it cannot be drawn.
    pub fn read(text: &str) -> Result<ChartSpec, Problem> {
        let text = text.trim();
        if text.is_empty() { return Err(Problem(t!("El bloque está vacío.").into())); }
        let v: Value = serde_json::from_str(text).map_err(|_| Problem(t!("No es un JSON válido.").into()))?;
        let v = known_names(v);
        let said = need(&v, "kind")?.to_lowercase().trim().to_owned();
        let known = ALIASES.iter().find(|a| a.0 == said).map_or(said.as_str(), |a| a.1);
        let kind = KINDS.iter().find(|k| k.0 == known).map(|k| k.1).ok_or_else(|| Problem(tf!("«{said}» no es un tipo de gráfica. Usa: {}", KINDS.map(|k| k.0).join(", "), said = said)))?;
        let labels = list(&v, "labels", |l| match l { Value::String(s) => Ok(s.clone()), Value::Number(n) => Ok(written(n.as_f64().unwrap_or(0.0))), _ => Err(wrong("labels")) })?;
        let series = list(&v, "series", |s| Ok(Series {
            // One series alone needs no name: the title says it.
            name: text_of(s, "name").unwrap_or_default(), color: text_of(s, "color"),
            points: if kind == Kind::Scatter { list(s, "points", dot_of)? } else { vec![] },
            values: match &s["values"] { Value::Array(all) => all.iter().map(value_of).collect::<Result<_, _>>()?, Value::Null if kind == Kind::Scatter => vec![], Value::Null => return Err(Problem(t!("Falta «values».").into())), _ => return Err(wrong("series.values")) },
        }))?;
        let slices = list(&v, "slices", |s| Ok(Slice { label: need(s, "label")?, color: text_of(s, "color"), value: num_of(s, "value").ok_or_else(|| Problem(t!("Falta «value».").into()))? }))?;
        let figures = list(&v, "items", |s| Ok(Figure { label: need(s, "label")?, value: num_of(s, "value").ok_or_else(|| Problem(t!("Falta «value».").into()))?, unit: text_of(s, "unit"), delta: num_of(s, "delta"), caption: text_of(s, "caption"), falls: falls(s) }))?;
        let kind = if kind == Kind::Stat && !figures.is_empty() { Kind::Stats } else { kind };
        let target = figure(&v["target"]).map(|value| Target { value, label: t!("Objetivo").into() })
            .or_else(|| Some(Target { value: num_of(&v["target"], "value")?, label: text_of(&v["target"], "label").unwrap_or(t!("Objetivo").into()) }));
        ChartSpec {
            kind, title: text_of(&v, "title"), subtitle: text_of(&v, "subtitle"), unit: text_of(&v, "unit"), labels, series, slices,
            stacked: bool_of(&v, "stacked"), horizontal: bool_of(&v, "horizontal"), // The drawing says «linear»; the models are told «straight».
            curve: text_of(&v, "curve").map(|c| if c == "straight" { "linear".into() } else { c }).unwrap_or_default(), markers: bool_of(&v, "markers"),
            value: num_of(&v, "value"), delta: num_of(&v, "delta"), caption: text_of(&v, "caption"), falls: falls(&v), target, xunit: text_of(&v, "xunit"), figures, folded: vec![],
            origin: text_of(&v, "figure").map(|id| Origin { id, how: text_of(&v, "how").unwrap_or_default(), source: text_of(&v, "source").unwrap_or_default() }),
        }.checked()
    }
    /// Ready to draw: a pie's slices from its labels and first series, and every count checked.
    fn checked(mut self) -> Result<ChartSpec, Problem> {
        let fail = |t: String| Err(Problem(t));
        let name = KINDS.iter().find(|k| k.1 == self.kind).map(|k| k.0).unwrap_or_default();
        match self.kind {
            Kind::Pie | Kind::Donut => {
                if self.slices.is_empty() { if let Some(first) = self.series.first() { if self.labels.len() == first.values.len() {
                    self.slices = self.labels.iter().zip(&first.values).filter_map(|(l, v)| v.map(|value| Slice { label: l.clone(), value, color: None })).collect();
                } } }
                if self.slices.is_empty() { return fail(tf!("Una gráfica {name} necesita «slices»: [{{\"label\":…,\"value\":…}}].", name = name)); }
                if self.slices.len() > LIMIT_SLICES { return fail(tf!("Como mucho {LIMIT_SLICES} porciones; junta las pequeñas en «Otros».", LIMIT_SLICES = LIMIT_SLICES)); }
                if self.slices.iter().any(|s| !s.value.is_finite() || s.value < 0.0) { return fail(t!("Las porciones no pueden ser negativas.").into()); }
                if self.slices.iter().map(|s| s.value).sum::<f64>() <= 0.0 { return fail(t!("Todas las porciones valen cero.").into()); }
                self.fold();
            }
            Kind::Stats => {
                if self.figures.is_empty() { return fail(t!("Una gráfica stats necesita «items»: [{\"label\":…,\"value\":…}].").into()); }
                self.figures.truncate(LIMIT_FIGURES);
            }
            Kind::Scatter => {
                if self.series.iter().all(|s| s.points.is_empty()) { return fail(t!("Una gráfica scatter necesita «series»: [{\"name\":…,\"points\":[[x,y],…]}].").into()); }
                if self.series.len() > LIMIT_SERIES { return fail(tf!("Como mucho {LIMIT_SERIES} series.", LIMIT_SERIES = LIMIT_SERIES)); }
                if self.series.iter().map(|s| s.points.len()).sum::<usize>() > LIMIT_POINTS { return fail(tf!("Como mucho {LIMIT_POINTS} puntos por serie.", LIMIT_POINTS = LIMIT_POINTS)); }
            }
            Kind::Stat => {
                if self.value.is_none() { return fail(t!("Una gráfica stat necesita «value», un número.").into()); }
                // A trend needs two points at least.
                if self.series.first().map_or(0, |s| s.values.iter().flatten().count()) < 2 { self.series.clear(); }
            }
            _ => {
                if self.series.is_empty() { return fail(tf!("Una gráfica {name} necesita «series»: [{{\"name\":…,\"values\":[…]}}].", name = name)) };
                if self.series.len() > LIMIT_SERIES { return fail(tf!("Como mucho {LIMIT_SERIES} series.", LIMIT_SERIES = LIMIT_SERIES)); }
                // Lists of different length: what is missing at the end is not known, and is a hole as any other.
                let count = self.series.iter().map(|s| s.values.len()).max().unwrap_or(0).max(self.labels.len());
                if count == 0 { return fail(tf!("La serie «{}» no tiene valores.", self.series[0].name)); }
                if count > LIMIT_POINTS { return fail(tf!("Como mucho {LIMIT_POINTS} puntos por serie.", LIMIT_POINTS = LIMIT_POINTS)); }
                for s in &mut self.series { s.values.resize(count, None); }
                if !self.series.iter().any(|s| s.values.iter().any(Option::is_some)) { return fail(t!("Faltan valores numéricos.").into()); }
                for i in self.labels.len()..count { self.labels.push((i + 1).to_string()); }
            }
        }
        Ok(self)
    }
    /// The smallest slices go together once there are more than can be told apart. The ones that stay keep their order.
    fn fold(&mut self) {
        if self.slices.len() <= PARTS { return; }
        let rest = |s: &Slice| { let l = s.label.to_lowercase(); matches!(l.as_str(), "otros" | "otras" | "other" | "others" | "resto" | "其他") };
        let mut order: Vec<usize> = (0..self.slices.len()).collect();
        // What the model already called «Otros» goes in first.
        order.sort_by(|&a, &b| rest(&self.slices[a]).cmp(&rest(&self.slices[b])).then(self.slices[b].value.total_cmp(&self.slices[a].value)));
        let small: Vec<usize> = order[PARTS - 1..].to_vec();
        let all = std::mem::take(&mut self.slices);
        for (i, s) in all.into_iter().enumerate() { if small.contains(&i) { self.folded.push(s); } else { self.slices.push(s); } }
        self.slices.push(Slice { label: tf!("Otros ({})", self.folded.len()), value: self.folded.iter().map(|s| s.value).sum(), color: None });
    }
    /// Whether that slice is the one of the small ones: it is drawn in grey, not as one more.
    pub fn rest(&self, i: usize) -> bool { !self.folded.is_empty() && i + 1 == self.slices.len() }
    /// Bars always go by name.
    pub fn axis(&self) -> Axis {
        if self.kind == Kind::Bar || self.labels.is_empty() { return Axis::Names; }
        if let Some(d) = self.labels.iter().map(|l| date(l)).collect::<Option<Vec<_>>>() { return Axis::Dates(d); }
        match self.labels.iter().map(|l| l.replace(',', ".").parse::<f64>().ok()).collect::<Option<Vec<_>>>() {
            Some(n) if n.windows(2).all(|w| w[0] <= w[1]) => Axis::Numbers(n),
            _ => Axis::Names,
        }
    }
    pub fn timed(&self) -> bool { self.labels.iter().any(|l| l.contains(':')) }
    /// «$1.234», «1.234 €», «82 %», «12,5 ms».
    pub fn format(&self, n: f64, short: bool) -> String { shown(n, self.unit.as_deref(), short) }
    /// Its figures as a table, to paste them in a spreadsheet.
    pub fn rows(&self) -> Vec<Vec<String>> {
        let text = |v: Option<f64>| v.map(written).unwrap_or_default();
        let value = || self.title.clone().unwrap_or(t!("Valor").into());
        if !self.figures.is_empty() {
            // Each one has its own unit: it goes with its name, so that the figure stays a number in the spreadsheet.
            let name = |f: &Figure| f.unit.as_ref().map_or(f.label.clone(), |u| format!("{} ({u})", f.label));
            return std::iter::once(vec![String::new(), t!("Valor").into()]).chain(self.figures.iter().map(|f| vec![name(f), text(Some(f.value))])).collect();
        }
        if self.kind == Kind::Scatter {
            return std::iter::once(vec![String::new(), t!("Serie").into(), self.xunit.clone().unwrap_or("x".into()), self.unit.clone().unwrap_or("y".into())])
                .chain(self.series.iter().flat_map(|s| s.points.iter().map(|p| vec![p.label.clone(), s.name.clone(), written(p.x), written(p.y)]))).collect();
        }
        let whole = if self.folded.is_empty() { self.slices.len() } else { self.slices.len() - 1 };
        if !self.slices.is_empty() { return std::iter::once(vec![String::new(), value()]).chain(self.slices[..whole].iter().chain(&self.folded).map(|s| vec![s.label.clone(), text(Some(s.value))])).collect(); }
        if self.series.is_empty() { return vec![vec![value(), text(self.value)]]; }
        let count = self.series.iter().map(|s| s.values.len()).max().unwrap_or(0);
        std::iter::once(std::iter::once(String::new()).chain(self.series.iter().map(|s| s.name.clone())).collect())
            .chain((0..count).map(|i| std::iter::once(self.labels.get(i).cloned().unwrap_or((i + 1).to_string())).chain(self.series.iter().map(|s| text(s.values.get(i).copied().flatten()))).collect())).collect()
    }
    /// What the chart says, for who cannot see it.
    pub fn summary(&self) -> String {
        let name = self.title.as_ref().map_or(t!("sin título").into(), |t| tf!("«{t}»", t = t));
        match self.kind {
            Kind::Stats => tf!("Datos {name}: {}", self.figures.iter().map(|f| format!("{} {}", f.label, shown(f.value, f.unit.as_deref(), false))).collect::<Vec<_>>().join(", "), name = name),
            Kind::Scatter => tf!("Gráfica de puntos {name}, {} puntos", self.series.iter().map(|s| s.points.len()).sum::<usize>(), name = name),
            Kind::Stat => tf!("Dato {name}: {}", self.format(self.value.unwrap_or(0.0), false), name = name) + &self.delta.map_or(String::new(), |d| format!(", {}{} %", if d >= 0.0 { "+" } else { "" }, number(d, 1))),
            Kind::Pie | Kind::Donut => { let total: f64 = self.slices.iter().map(|s| s.value).sum(); tf!("Reparto {name}: {}", self.slices.iter().map(|s| format!("{} {} %", s.label, (s.value / total.max(1e-12) * 100.0).round())).collect::<Vec<_>>().join(", "), name = name) }
            k => (match k { Kind::Bar => tf!("Gráfica de barras {name}, {} puntos: ", self.labels.len(), name = name), Kind::Area => tf!("Gráfica de áreas {name}, {} puntos: ", self.labels.len(), name = name), _ => tf!("Gráfica de líneas {name}, {} puntos: ", self.labels.len(), name = name) }) + &self.series.iter().map(|s| {
                let low = s.values.iter().flatten().copied().fold(f64::INFINITY, f64::min);
                let high = s.values.iter().flatten().copied().fold(f64::NEG_INFINITY, f64::max);
                tf!("{} de {} a {}", s.name, self.format(if low.is_finite() { low } else { 0.0 }, false), self.format(if high.is_finite() { high } else { 0.0 }, false))
            }).collect::<Vec<_>>().join("; "),
        }
    }
}

#[cfg(test)]
mod tests {
    // The same cases as `Tests/Smoke/Chat.swift`.
    use super::{Axis, ChartSpec, Kind, day, date};
    fn spec(t: &str) -> ChartSpec { ChartSpec::read(t).unwrap() }
    fn problem(t: &str) -> String { ChartSpec::read(t).unwrap_err().0 }
    #[test]
    fn charts_are_read_and_made_whole() {
        let line = spec(r#"{"kind":"line","title":"Ventas","unit":"$","labels":["2026-01-01","2026-02-01","2026-03-01"],"series":[{"name":"2026","values":[120,null,180]}]}"#);
        assert_eq!((line.kind, &line.series[0].values), (Kind::Line, &vec![Some(120.0), None, Some(180.0)]));
        assert!(matches!(line.axis(), Axis::Dates(d) if d.len() == 3));
        assert_eq!((line.format(1234.5, false).as_str(), line.format(-3.0, false).as_str()), ("$1.234", "-$3"));
        assert_eq!(line.format(21500.0, true), "$21,5 mil");
        assert_eq!(spec(r#"{"kind":"Doughnut","slices":[{"label":"A","value":3}]}"#).kind, Kind::Donut);
        let bars = spec(r#"{"kind":"column","labels":[2024,2025],"series":[{"name":"x","values":[1,2]}]}"#);
        assert!(bars.kind == Kind::Bar && bars.labels == ["2024", "2025"] && bars.axis() == Axis::Names);
        assert_eq!(spec(r#"{"kind":"area","labels":[1,2,3],"series":[{"name":"x","values":[1,2,3]}]}"#).axis(), Axis::Numbers(vec![1.0, 2.0, 3.0]));
        assert_eq!(spec(r#"{"kind":"sparkline","series":[{"name":"x","values":[4,5,6]}]}"#).labels, ["1", "2", "3"]);
        assert_eq!(spec(r#"{"kind":"pie","labels":["A","B"],"series":[{"name":"x","values":[1,3]}]}"#).slices.iter().map(|s| s.value).collect::<Vec<_>>(), [1.0, 3.0]);
        assert!(spec(r#"{"kind":"stat","value":42,"delta":-3.5,"series":[{"name":"t","values":[1]}]}"#).series.is_empty());
        let goals = spec(r#"{"kind":"bar","labels":["A","B"],"series":[{"name":"Goles","values":[3,null]}]}"#);
        assert_eq!(goals.rows(), [["", "Goles"], ["A", "3"], ["B", ""]]);
    }
    #[test]
    fn a_slip_in_a_detail_does_not_cost_the_chart() {
        let bars = spec(r#"{"kind":"bar","title":7,"stacked":"true","horizontal":3,"labels":["a","b","c","d"],"series":[{"values":["12","1.234,5","82 %",""]}]}"#);
        assert_eq!((bars.series[0].values.as_slice(), bars.stacked, bars.horizontal), (&[Some(12.0), Some(1234.5), Some(82.0), None][..], true, false));
        let one = |t: &str| super::figure(&serde_json::json!(t));
        assert_eq!((one("$1,234,567"), one("-3,5 €"), one("−4"), one("0.125"), one("S/. 20")), (Some(1234567.0), Some(-3.5), Some(-4.0), Some(0.125), Some(20.0)));
        assert_eq!((one("-$3"), one("-S/ 20,5"), one("1.200 €"), one("$1,200")), (Some(-3.0), Some(-20.5), Some(1200.0), Some(1200.0)));
        let other = spec(r#"{"type":"bar","categories":["a","b","c"],"datasets":[{"label":"x","data":[1,2,3]},{"label":"y","data":[4]}]}"#);
        assert_eq!((other.series[1].name.as_str(), other.series[1].values.as_slice()), ("y", &[Some(4.0), None, None][..]));
        assert_eq!(spec(r#"{"kind":"scatter","series":[{"data":[[1,2]]}]}"#).series[0].points.len(), 1);
        // It may be a thousand or one and a bit: it is not guessed.
        assert_eq!((one("1.234"), one("doce")), (None, None));
    }
    #[test]
    fn money_goes_where_it_is_written() {
        let of = |unit| super::shown(2200.0, Some(unit), false);
        assert_eq!((of("€").as_str(), of("$").as_str(), of("S/").as_str(), of("ms").as_str()), ("2.200\u{a0}€", "$2.200", "S/\u{a0}2.200", "2200\u{a0}ms"));
    }
    #[test]
    fn small_slices_go_together_and_are_still_copied() {
        let all: Vec<_> = (0..10).map(|i| serde_json::json!({"label": if i == 0 { "Otros".to_owned() } else { format!("p{i}") }, "value": i + 1})).collect();
        let pie = spec(&serde_json::json!({"kind": "pie", "slices": all}).to_string());
        assert_eq!(pie.slices.iter().map(|s| s.value).collect::<Vec<_>>(), [5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 10.0]);
        assert!(pie.rest(6) && !pie.rest(5) && pie.rows().len() == 11);
    }
    #[test]
    fn dots_figures_and_targets() {
        let dots = spec(r#"{"kind":"scatter","xunit":"kg","unit":"$","series":[{"name":"a","points":[[1,2],{"x":3,"y":4,"label":"tres"}]}]}"#);
        assert_eq!((dots.series[0].points[1].label.as_str(), dots.rows()[2].join("|").as_str()), ("tres", "tres|a|3|4"));
        assert_eq!(spec(r#"{"kind":"stat","items":[{"label":"a","value":1},{"label":"b","value":"2","better":"down"}]}"#).figures.iter().map(|f| f.falls).collect::<Vec<_>>(), [false, true]);
        assert_eq!(spec(r#"{"kind":"stats","items":[{"label":"Ventas","value":12450,"unit":"S/"},{"label":"Pedidos","value":184}]}"#).rows()[1..], [["Ventas (S/)", "12450"], ["Pedidos", "184"]]);
        assert_eq!(spec(r#"{"kind":"bar","target":{"value":5,"label":"Meta"},"series":[{"values":[1]}]}"#).target.unwrap().label, "Meta");
        assert!(problem(r#"{"kind":"scatter","series":[{"name":"a","values":[1]}]}"#).contains("points") && problem(r#"{"kind":"stats"}"#).contains("items"));
    }
    #[test]
    fn what_cannot_be_drawn_says_why() {
        assert!(problem(r#"{"kind":"radar"}"#).contains("line, area, bar"));
        assert!(problem(r#"{"kind":"pie","slices":[{"label":"A","value":-1}]}"#).contains("negativas") && problem(r#"{"kind":"stat"}"#).contains("value"));
        assert_eq!((problem("{no"), problem(r#"{"title":"x"}"#)), ("No es un JSON válido.".into(), "Falta «kind».".into()));
    }
    #[test]
    fn dates_go_and_come_back() {
        assert_eq!(date("1970-01-02"), Some(86400.0));
        assert_eq!(day(date("2026-03-09").unwrap(), false, true), "9 mar 2026");
        assert_eq!(day(date("2026-12-31 18:05").unwrap(), true, false), "31 dic, 18:05");
    }
}
