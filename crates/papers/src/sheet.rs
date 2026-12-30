//! A spreadsheet: its tabs, and the cells of each as they are read.
use crate::{Done, fill::Value, fold::Folded};
use calamine::{Data, ExcelDateTime, ExcelDateTimeType, Reader, Sheets, open_workbook_auto};
use std::{collections::HashMap, fs::File, io::{BufReader, Read, Seek}, path::Path};

pub(crate) mod format;
pub(crate) mod formula;
pub(crate) mod looks;
pub(crate) mod pack;
pub(crate) mod xml;

pub(crate) const HEAVY: u64 = 80_000_000;
/// The most a sheet may unfold to. It is counted by unfolding it, since what the zip says of itself may be a lie.
pub(crate) const UNFOLDED: u64 = 300_000_000;
/// The most of a tab that is drawn.
pub const ROWS: usize = 20_000;
pub const COLUMNS: usize = 400;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tab {
    pub name: String,
    /// From A1, with every row as long as the widest.
    pub rows: Vec<Vec<String>>,
    /// Those with something in them, before cutting.
    pub total: usize,
    pub cut: bool,
    /// Of an .xlsx or an .xlsm: what a cell works out, by its row and its column from 0, with its «=» and as the file has it (in English, with commas).
    pub formulas: HashMap<(usize, usize), String>,
    /// The cells that are not drawn like the rest.
    pub looks: HashMap<(usize, usize), Look>,
    /// The numbers that `rows` shows with the format of their cell, as they are: to count with them or to look for them.
    pub plain: HashMap<(usize, usize), String>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look { pub bold: bool, /** 0xRRGGBB. */ pub fill: Option<u32>, /** Against the right side, where Excel puts what is a number or a date. */ pub right: bool }
impl Tab {
    /// The rows with their numbers as they are, without thousands, signs of money nor percentages.
    pub fn numbers(&self) -> Vec<Vec<String>> {
        let mut rows = self.rows.clone();
        for ((r, c), n) in &self.plain { rows[*r][*c].clone_from(n); }
        rows
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Found { pub tab: String, pub cell: String, pub value: String, pub row: Vec<String> }

/// What calamine does not say of an .xlsx: its formulas and its formats.
struct Dress { pack: pack::Pack<File>, styles: Vec<looks::Style> }
pub struct Book { inner: Sheets<BufReader<File>>, pub names: Vec<String>, dress: Option<Dress> }
impl Book {
    pub fn open(path: &Path) -> Done<Book> {
        if std::fs::metadata(path).map_err(|_| t!("El archivo ya no está donde estaba."))?.len() > HEAVY { return Err(t!("Es demasiado grande para leerlo aquí. Ábrelo en su app.").into()); }
        if let Ok(mut zip) = File::open(path).map_err(drop).and_then(|f| zip::ZipArchive::new(f).map_err(drop)) { fits(&mut zip)?; }
        let inner = open_workbook_auto(path).map_err(|e| { let e = e.to_string(); if e.to_lowercase().contains("password") { t!("La hoja tiene contraseña. Ábrela en su app.").to_owned() } else { t!("No pude leer la hoja: está dañada o no es de Excel.").into() } })?;
        let names = inner.sheet_names().to_vec();
        if names.is_empty() { return Err(t!("No hay ninguna hoja dentro.").into()); }
        let dress = if matches!(inner, Sheets::Xlsx(_)) { File::open(path).ok().and_then(|f| zip::ZipArchive::new(f).ok()).and_then(pack::Pack::new).map(|mut pack| { let styles = looks::styles(&mut pack); Dress { pack, styles } }) } else { None };
        Ok(Book { inner, names, dress })
    }
    /// Whether `fill` knows how to change it.
    pub fn writable(&self) -> bool { matches!(self.inner, Sheets::Xlsx(_)) }
    pub fn tab(&mut self, at: usize) -> Done<Tab> {
        let name = self.names.get(at).cloned().ok_or(t!("No existe esa hoja."))?;
        let range = self.inner.worksheet_range(&name).map_err(|e| tf!("No pude leer «{name}»: {e}", name = name, e = e))?;
        let (total, wide) = range.end().map_or((0, 0), |(r, c)| (r as usize + 1, c as usize + 1));
        let (tall, across) = (total.min(ROWS), wide.min(COLUMNS));
        let rows = (0..tall).map(|r| (0..across).map(|c| range.get_value((r as u32, c as u32)).map(said).unwrap_or_default()).collect()).collect();
        let mut tab = Tab { name, rows, total, cut: total > tall || wide > across, ..Tab::default() };
        if let Some(dress) = &mut self.dress { dress.put(&mut tab); }
        Ok(tab)
    }
    /// Whether some cells have that value, for who has just written them.
    pub(crate) fn shows(&mut self, name: &str, cells: &[((usize, usize), Value)]) -> bool {
        let Ok(range) = self.inner.worksheet_range(name) else { return false };
        cells.iter().all(|((r, c), want)| match (range.get_value((*r as u32, *c as u32)).unwrap_or(&Data::Empty), want) {
            (Data::Empty, Value::Blank) => true,
            (Data::Empty, Value::Text(t)) => t.is_empty(),
            (Data::Int(n), Value::Number(m)) => *n as f64 == *m,
            (Data::Float(n), Value::Number(m)) => n == m,
            (Data::DateTime(d), Value::Number(m)) => d.as_f64() == *m,
            (Data::String(s), Value::Text(t)) => **s == **t,
            (Data::Bool(a), Value::Bool(b)) => a == b,
            (Data::Error(e), Value::Fault(f)) => e.to_string() == f.said(),
            _ => false,
        })
    }
    /// The one of that name, or the first.
    pub fn named(&mut self, name: &str) -> Done<Tab> {
        if name.trim().is_empty() { return self.tab(0); }
        let want = Folded::new(name).text;
        let at = self.names.iter().position(|n| n == name).or_else(|| self.names.iter().position(|n| Folded::new(n).text == want));
        self.tab(at.ok_or_else(|| tf!("No hay ninguna hoja «{name}». Están: {}.", self.names.join(", "), name = name))?)
    }
    pub fn find(&mut self, what: &str, most: usize) -> Done<Vec<Found>> {
        let (what, mut out) = (Folded::new(what).text, vec![]);
        if what.is_empty() { return Ok(out); }
        let bare = joined(&what);
        for at in 0..self.names.len() {
            let Ok(tab) = self.tab(at) else { continue };
            for (r, row) in tab.rows.iter().enumerate() { for (c, value) in row.iter().enumerate() {
                if value.is_empty() { continue; }
                // «37840» finds «37.840 €», and «37.840» finds 37840.
                let text = Folded::new(value).text;
                if !text.contains(&what) && !tab.plain.get(&(r, c)).is_some_and(|n| n.contains(&bare)) && !(bare.starts_with(|c: char| c.is_ascii_digit()) && joined(&text).contains(&bare)) { continue; }
                out.push(Found { tab: tab.name.clone(), cell: cell(r, c), value: value.clone(), row: row.clone() });
                if out.len() == most { return Ok(out); }
            } }
        }
        Ok(out)
    }
}

/// Refuses what unfolds into something huge.
pub(crate) fn fits<R: Read + Seek>(zip: &mut zip::ZipArchive<R>) -> Done<()> {
    let mut left = UNFOLDED;
    for at in 0..zip.len() {
        let Ok(entry) = zip.by_index(at) else { continue };
        let read = std::io::copy(&mut entry.take(left + 1), &mut std::io::sink()).unwrap_or(0);
        left = left.checked_sub(read).ok_or(t!("Es demasiado grande para leerlo aquí. Ábrelo en su app."))?;
    }
    Ok(())
}
/// Without what parts its thousands: a point, a comma or a space between a digit and other three.
fn joined(text: &str) -> String {
    let all: Vec<char> = text.chars().collect();
    let digit = |at: usize| all.get(at).is_some_and(char::is_ascii_digit);
    all.iter().enumerate().filter(|(i, c)| !(matches!(c, '.' | ',' | ' ' | '\u{a0}' | '\u{202f}') && *i > 0 && digit(i - 1) && (1..=3).all(|n| digit(i + n)) && !digit(i + 4))).map(|c| *c.1).collect()
}
impl Dress {
    /// Puts the formulas and the formats on what calamine read.
    fn put(&mut self, tab: &mut Tab) {
        let Some(part) = self.pack.sheets.iter().find(|s| s.name == tab.name && s.cells).map(|s| s.part.clone()) else { return };
        let Some(xml) = self.pack.part(&part) else { return };
        let (old, lang, wide) = (self.pack.old, bruh_lang::now(), tab.rows.first().map_or(0, Vec::len));
        let (mut masters, mut across) = (HashMap::<u32, (usize, usize, String)>::new(), wide);
        let mut looks = vec![];
        xml::scan(&xml, |cell| {
            let at = (cell.row, cell.col);
            if at.0 >= ROWS { return false; }
            if at.1 >= COLUMNS { return true; }
            if let Some(f) = cell.formula {
                let text = match (f.group.filter(|_| f.way == xml::Way::Shared), f.text.is_empty()) {
                    (Some(group), true) => masters.get(&group).and_then(|m| formula::shift(&m.2, at.0 as isize - m.0 as isize, at.1 as isize - m.1 as isize)),
                    (Some(group), false) => { masters.insert(group, (at.0, at.1, f.text.clone())); Some(f.text) }
                    (None, false) => Some(f.text),
                    _ => None,
                };
                if let Some(text) = text {
                    // One that was never worked out has no value, and is there all the same.
                    if tab.rows.len() <= at.0 { tab.rows.resize_with(at.0 + 1, || vec![String::new(); wide]); }
                    across = across.max(at.1 + 1);
                    tab.formulas.insert(at, format!("={text}"));
                }
            }
            let number = if cell.kind == xml::Kind::Number { cell.value.as_deref().and_then(|v| v.trim().parse::<f64>().ok()) } else { None };
            let style = self.styles.get(cell.style.unwrap_or(0));
            if let (Some(n), Some(seen)) = (number, tab.rows.get_mut(at.0).and_then(|r| r.get_mut(at.1))) && let Some(shown) = style.and_then(|s| s.format.show(n, old, lang)) {
                let plain = if matches!(style.map(|s| s.format.used), Some(format::Use::Date(_) | format::Use::Hour)) { std::mem::take(seen) } else { self::number(n) };
                if plain != shown { tab.plain.insert(at, plain); }
                *seen = shown;
            }
            let look = Look { bold: style.is_some_and(|s| s.bold), fill: style.and_then(|s| s.fill), right: style.and_then(|s| s.right).unwrap_or(number.is_some()) };
            if look != Look::default() { looks.push((at, look)); }
            true
        });
        for row in &mut tab.rows { row.resize(across, String::new()); }
        tab.total = tab.total.max(tab.rows.len());
        let tall = tab.rows.len();
        tab.looks.extend(looks.into_iter().filter(|((r, c), _)| *r < tall && *c < across));
    }
}

/// As the cell is read. A number keeps no more digits than it means.
fn said(value: &Data) -> String {
    match value {
        Data::Empty => String::new(),
        Data::String(s) => s.trim_end().to_owned(),
        Data::Int(n) => n.to_string(),
        Data::Float(n) => number(*n),
        Data::Bool(b) => if *b { t!("VERDADERO") } else { t!("FALSO") }.into(),
        Data::DateTime(d) if d.is_datetime() => {
            let (y, m, day, h, min, s, _) = d.to_ymd_hms_milli();
            let time = if s > 0 { format!("{h:02}:{min:02}:{s:02}") } else { format!("{h:02}:{min:02}") };
            // Without a day it is an hour.
            if d.as_f64() < 1.0 { time } else if h == 0 && min == 0 && s == 0 { format!("{day:02}/{m:02}/{y}") } else { format!("{day:02}/{m:02}/{y} {time}") }
        }
        Data::DateTime(d) => { let s = (d.as_f64() * 86400.0).round() as i64; format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(e) => e.to_string(),
    }
}
/// A date or an hour whose format says nothing that is understood.
pub(crate) fn dated(n: f64, old: bool) -> String { said(&Data::DateTime(ExcelDateTime::new(n, ExcelDateTimeType::DateTime, old))) }
/// 0.1 + 0.2 is 0.3 for whoever reads it.
pub(crate) fn number(n: f64) -> String {
    if n == n.trunc() && n.abs() < 1e15 { return format!("{}", n as i64); }
    if n.abs() >= 1e15 || n.abs() < 1e-6 { return format!("{n:e}"); }
    let digits = (12 - n.abs().log10().floor() as i32).clamp(0, 12) as usize;
    let text = format!("{n:.digits$}");
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_owned() } else { text }
}

/// 0 is «A», 27 is «AB».
pub fn column(mut at: usize) -> String {
    let mut out = vec![];
    loop { out.push(b'A' + (at % 26) as u8); if at < 26 { break; } at = at / 26 - 1; }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}
pub fn cell(row: usize, at: usize) -> String { format!("{}{}", column(at), row + 1) }
/// The row and the column of «B7», from 0. With only letters, or only a number, the other is not said.
pub fn place(text: &str) -> Option<(Option<usize>, Option<usize>)> {
    let text = text.trim().replace('$', "").to_uppercase();
    let cut = text.find(|c: char| c.is_ascii_digit()).unwrap_or(text.len());
    let (letters, digits) = text.split_at(cut);
    if text.is_empty() || letters.len() > 3 || digits.len() > 8 || !letters.chars().all(|c| c.is_ascii_uppercase()) { return None; }
    let at = letters.bytes().fold(0usize, |n, b| n * 26 + (b - b'A' + 1) as usize).checked_sub(1);
    let row = if digits.is_empty() { None } else { Some(digits.parse::<usize>().ok()?.checked_sub(1)?) };
    Some((row, at))
}
/// The rows and columns of «B2:D9», «B:D», «2:9» or «B7», within what there is.
pub fn span(text: &str, tall: usize, wide: usize) -> Option<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    let (from, to) = text.split_once(':').unwrap_or((text, text));
    let (a, b) = (place(from)?, place(to)?);
    let range = |a: Option<usize>, b: Option<usize>, most: usize| { let (a, b) = (a.unwrap_or(0), b.unwrap_or(most.saturating_sub(1))); let (a, b) = (a.min(b), a.max(b)); a.min(most)..(b + 1).min(most) };
    Some((range(a.0, b.0, tall), range(a.1, b.1, wide)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_go_and_come_back() {
        for (n, name) in [(0, "A"), (25, "Z"), (26, "AA"), (27, "AB"), (701, "ZZ"), (702, "AAA")] { assert_eq!(column(n), name); assert_eq!(place(name), Some((None, Some(n)))); }
        assert_eq!((cell(6, 1), place("$B$7")), ("B7".into(), Some((Some(6), Some(1)))));
        assert_eq!((place(""), place("A0"), place("ñ1")), (None, None, None));
        assert_eq!(span("d9:B2", 100, 50), Some((1..9, 1..4)));
        assert_eq!((span("B:B", 10, 5), span("3:4", 10, 5), span("Z99", 10, 5)), (Some((0..10, 1..2)), Some((2..4, 0..5)), Some((10..10, 5..5))));
    }
    #[test]
    fn numbers_are_read_as_they_are_meant() {
        assert_eq!([number(0.1 + 0.2), number(12.0), number(1234.5), number(-0.25), number(1.0 / 3.0)], ["0.3", "12", "1234.5", "-0.25", "0.333333333333"]);
    }
}
