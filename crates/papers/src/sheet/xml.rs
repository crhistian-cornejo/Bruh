//! The XML of a tab, read with where each thing is written, so that a cell can be changed and the rest stay as it was.
use super::formula::Rect;
use quick_xml::{Reader, events::{BytesStart, Event, attributes::Attribute}};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Kind { #[default] Number, Shared, Inline, Text, Bool, Fault, Date }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Way { #[default] Plain, Shared, Array, Table }
/// The `<f>` of a cell. Of a shared formula, only the first cell has the text, and says the cells it is for.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Formula { pub text: String, pub way: Way, pub group: Option<u32>, pub area: Option<Rect>, pub at: Range<usize> }
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Cell {
    pub row: usize, pub col: usize, pub style: Option<usize>, pub kind: Kind,
    pub value: Option<String>, pub formula: Option<Formula>,
    /// Where it is, where its first tag ends, and where its `<v>` is.
    pub at: Range<usize>, pub head: usize, pub stored: Option<Range<usize>>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Row { pub row: usize, pub at: Range<usize>, pub head: usize, pub style: Option<usize>, pub hidden: bool }
#[derive(Clone, Debug, Default)]
pub(crate) struct Frame {
    /// What goes before the name of each element, with its «:», or nothing.
    pub prefix: String,
    /// `<sheetData>`: where it is and where its first tag ends. Without anything inside, both ends are the same.
    pub data: Range<usize>, pub head: usize,
    pub rows: Vec<Row>, pub merged: Vec<Rect>, pub shielded: bool,
    /// The style of whole columns.
    pub columns: Vec<(Range<usize>, usize)>,
    pub dimension: Option<(Range<usize>, Rect)>,
}

pub(crate) fn text(bytes: Vec<u8>) -> Option<String> {
    let text = String::from_utf8(bytes).ok()?;
    Some(match text.strip_prefix('\u{feff}') { Some(rest) => rest.to_owned(), None => text })
}
/// The value of an attribute, as it is meant.
pub(crate) fn attribute(e: &BytesStart, name: &str) -> Option<String> { e.attributes().flatten().find(|a| a.key.local_name().as_ref() == name).map(|a| meant(&a)) }
fn meant(a: &Attribute) -> String { quick_xml::escape::unescape(&a.value).map(|v| v.into_owned()).unwrap_or_else(|_| a.value.clone().into_owned()) }
pub(crate) fn yes(e: &BytesStart, name: &str) -> bool { matches!(attribute(e, name).as_deref(), Some("1" | "true" | "on")) }
/// What an `&…;` stands for.
pub(crate) fn sign(r: &quick_xml::events::BytesRef) -> String { r.resolve_char_ref().ok().flatten().map(String::from).unwrap_or_else(|| match r.as_ref() { "amp" => "&", "lt" => "<", "gt" => ">", "quot" => "\"", "apos" => "'", _ => "" }.into()) }

/// Every cell in its order, until `each` says no. `None` when the XML is broken.
pub(crate) fn scan(xml: &str, mut each: impl FnMut(Cell) -> bool) -> Option<Frame> {
    #[derive(PartialEq)]
    enum In { Nothing, Value, Formula, Words }
    let mut reader = Reader::from_str(xml);
    let mut out = Frame::default();
    let (mut row, mut next, mut data) = (Row::default(), (0usize, 0usize), false);
    let (mut cell, mut inside, mut aside, mut from) = (None::<Cell>, In::Nothing, false, 0usize);
    loop {
        let start = reader.buffer_position() as usize;
        let event = reader.read_event().ok()?;
        let end = reader.buffer_position() as usize;
        let closed = matches!(event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                "sheetData" => { out.prefix = e.name().as_ref().strip_suffix("sheetData").unwrap_or_default().to_owned(); (out.data, out.head) = (start..end, end); data = !closed; }
                "row" if data => {
                    let at = attribute(&e, "r").and_then(|r| r.trim().parse::<usize>().ok()).and_then(|r| r.checked_sub(1)).unwrap_or(next.0);
                    row = Row { row: at, at: start..end, head: end, style: attribute(&e, "s").and_then(|s| s.parse().ok()).filter(|_| yes(&e, "customFormat")), hidden: yes(&e, "hidden") };
                    next = (at + 1, 0);
                    if closed { out.rows.push(row.clone()); }
                }
                "c" if data => {
                    let mut c = Cell { row: row.row, col: next.1, at: start..end, head: end, ..Cell::default() };
                    for a in e.attributes().flatten() {
                        match a.key.as_ref() {
                            "r" => if let Some((_, Some(col))) = super::place(&a.value) { c.col = col; },
                            "s" => c.style = a.value.parse().ok(),
                            "t" => c.kind = match a.value.as_ref() { "s" => Kind::Shared, "inlineStr" => Kind::Inline, "str" => Kind::Text, "b" => Kind::Bool, "e" => Kind::Fault, "d" => Kind::Date, _ => Kind::Number },
                            _ => {}
                        }
                    }
                    next.1 = c.col + 1;
                    if closed { if !each(c) { return Some(out); } } else { cell = Some(c); }
                }
                "f" => if let Some(c) = &mut cell {
                    let way = match attribute(&e, "t").as_deref() { Some("shared") => Way::Shared, Some("array") => Way::Array, Some("dataTable") => Way::Table, _ => Way::Plain };
                    c.formula = Some(Formula { text: String::new(), way, group: attribute(&e, "si").and_then(|s| s.parse().ok()), area: attribute(&e, "ref").and_then(|r| Rect::of(&r)), at: start..end });
                    if !closed { (inside, from) = (In::Formula, start); }
                },
                "v" => if let Some(c) = &mut cell { c.value.get_or_insert_default(); if closed { c.stored = Some(start..end); } else { (inside, from) = (In::Value, start); } },
                // How a word is pronounced is not part of it.
                "rPh" => aside = !closed,
                "t" if !closed && !aside => if let Some(c) = &mut cell && c.kind == Kind::Inline { c.value.get_or_insert_default(); inside = In::Words; },
                "mergeCell" => out.merged.extend(attribute(&e, "ref").and_then(|r| Rect::of(&r))),
                "sheetProtection" => out.shielded = yes(&e, "sheet"),
                "dimension" => out.dimension = attribute(&e, "ref").and_then(|r| Rect::of(&r)).map(|r| (start..end, r)),
                "col" if !data => if let (Some(a), Some(b), Some(s)) = (attribute(&e, "min").and_then(|v| v.parse::<usize>().ok()), attribute(&e, "max").and_then(|v| v.parse::<usize>().ok()), attribute(&e, "style").and_then(|v| v.parse().ok())) { out.columns.push((a.saturating_sub(1)..b, s)); },
                _ => {}
            },
            Event::Text(t) if inside != In::Nothing => put(&mut cell, inside == In::Formula, &t),
            Event::CData(t) if inside != In::Nothing => put(&mut cell, inside == In::Formula, &t),
            Event::GeneralRef(r) if inside != In::Nothing => put(&mut cell, inside == In::Formula, &sign(&r)),
            Event::End(e) => match e.local_name().as_ref() {
                "v" => { if let Some(c) = &mut cell { c.stored = Some(from..end); } inside = In::Nothing; }
                "f" => { if let Some(f) = cell.as_mut().and_then(|c| c.formula.as_mut()) { f.at = from..end; } inside = In::Nothing; }
                "t" => inside = In::Nothing,
                "rPh" => aside = false,
                "c" => if let Some(mut c) = cell.take() { c.at.end = end; if !each(c) { return Some(out); } },
                "row" if data => { row.at.end = end; out.rows.push(row.clone()); }
                "sheetData" => { out.data.end = end; data = false; }
                _ => {}
            },
            Event::Eof => return (!data).then_some(out),
            _ => {}
        }
    }
}
fn put(cell: &mut Option<Cell>, formula: bool, text: &str) {
    let Some(c) = cell else { return };
    if formula { if let Some(f) = &mut c.formula { f.text.push_str(text); } } else if let Some(v) = &mut c.value { v.push_str(text); }
}

/// Excel writes what XML cannot hold as «_x000D_», and the sign of that itself as «_x005F_».
pub(crate) fn unhidden(text: &str) -> String {
    if !text.contains("_x") { return text.to_owned(); }
    let code = |at: usize| { let t = text.get(at..at + 7)?; let hex = t.strip_prefix("_x")?.strip_suffix('_')?; hex.bytes().all(|b| b.is_ascii_hexdigit()).then(|| u16::from_str_radix(hex, 16).ok())? };
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    while let Some(c) = text[at..].chars().next() {
        let mut units = vec![];
        while let Some(u) = code(at) { units.push(u); at += 7; }
        if units.is_empty() { out.push(c); at += c.len_utf8(); } else { out.push_str(&String::from_utf16_lossy(&units)); }
    }
    out
}
/// A text to be written inside an element.
pub(crate) fn hidden(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for (at, c) in text.char_indices() {
        match c {
            '&' => out.push_str("&amp;"), '<' => out.push_str("&lt;"), '>' => out.push_str("&gt;"),
            '\t' | '\n' => out.push(c),
            '_' if text.get(at..at + 7).is_some_and(|t| t.starts_with("_x") && t.ends_with('_') && t[2..6].bytes().all(|b| b.is_ascii_hexdigit())) => out.push_str("_x005F_"),
            c if c < ' ' || matches!(c, '\u{fffe}' | '\u{ffff}') => out.push_str(&format!("_x{:04X}_", c as u32)),
            c => out.push(c),
        }
    }
    out
}
/// A start tag with some of its attributes changed, or taken away with `None`. The rest stay letter by letter.
pub(crate) fn retag(tag: &str, changes: &[(&str, Option<&str>)]) -> Option<String> {
    let mut reader = Reader::from_str(tag);
    let (e, closed) = match reader.read_event().ok()? { Event::Start(e) => (e, false), Event::Empty(e) => (e, true), _ => return None };
    let mut out = format!("<{}", e.name().as_ref());
    let mut left: Vec<&(&str, Option<&str>)> = changes.iter().collect();
    for a in e.attributes() {
        let a = a.ok()?;
        let key = a.key.as_ref();
        let value = match left.iter().position(|c| c.0 == key) { Some(at) => match left.remove(at).1 { Some(new) => new.to_owned(), None => continue }, None => a.value.replace('"', "&quot;") };
        out.push_str(&format!(" {key}=\"{value}\""));
    }
    for (key, value) in left { if let Some(value) = value { out.push_str(&format!(" {key}=\"{value}\"")); } }
    out.push_str(if closed { "/>" } else { ">" });
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tab_is_read_with_its_places() {
        let xml = r#"<x:worksheet xmlns:x="m"><x:dimension ref="A1:B3"/><x:cols><x:col min="2" max="3" style="4"/></x:cols><x:sheetData><x:row r="1"><x:c r="A1" s="2" t="s"><x:v>0</x:v></x:c><x:c><x:f>A1&amp;"x"</x:f><x:v>1.5</x:v></x:c></x:row><x:row r="3" hidden="1"/></x:sheetData><x:mergeCells><x:mergeCell ref="A1:B1"/></x:mergeCells></x:worksheet>"#;
        let mut cells = vec![];
        let f = scan(xml, |c| { cells.push(c); true }).unwrap();
        assert_eq!((f.prefix.as_str(), f.rows.len(), f.rows[1].row, f.rows[1].hidden, f.merged[0].name(), f.columns[0].clone()), ("x:", 2, 2, true, "A1:B1".into(), (1..3, 4)));
        assert_eq!((cells[0].style, cells[0].kind, cells[1].row, cells[1].col), (Some(2), Kind::Shared, 0, 1));
        let g = cells[1].formula.clone().unwrap();
        assert_eq!((g.text.as_str(), &xml[g.at], &xml[cells[1].stored.clone().unwrap()], &xml[cells[1].at.start..cells[1].head]), ("A1&\"x\"", "<x:f>A1&amp;\"x\"</x:f>", "<x:v>1.5</x:v>", "<x:c>"));
        assert!(xml[f.rows[0].at.clone()].ends_with("</x:row>") && xml[f.data.clone()].starts_with("<x:sheetData>") && xml[f.data].ends_with("</x:sheetData>"));
        assert!(scan("<worksheet><sheetData><row>", |_| true).is_none());
    }
    #[test]
    fn what_xml_cannot_hold_comes_and_goes() {
        for text in ["a\r\nb", "_x000D_", "1 < 2 & «3»", "\u{1}😀", "_x_"] { assert_eq!(unhidden(&quick_xml::escape::unescape(&hidden(text)).unwrap()), text); }
        assert_eq!(hidden("a\r"), "a_x000D_");
        assert_eq!(retag(r#"<c r="A1" x:y='a"b' t="s">"#, &[("t", None), ("s", Some("3"))]).unwrap(), r#"<c r="A1" x:y="a&quot;b" s="3">"#);
    }
}
