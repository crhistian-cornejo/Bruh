//! Writes over the XML of a workbook only what changes. All the rest keeps its letters.
use super::{model::Heir, parse::Value, typed::Typed};
use crate::sheet::{cell, formula::Rect, xml::{Cell, Kind, Row, attribute, hidden, retag, scan}};
use quick_xml::{Reader, events::Event};
use std::{collections::BTreeMap, ops::Range};

pub(super) struct Write { pub what: Typed, pub style: Option<usize>, /** What its formula gives, when it is known. */ pub value: Option<Value> }
type Place = (usize, usize);
type Edits = Vec<(Range<usize>, String)>;

/// So that it is read back as the same number.
fn exact(n: f64) -> String { if n == 0.0 { "0".into() } else if (1e-5..1e21).contains(&n.abs()) { n.to_string() } else { format!("{n:E}") } }
fn kind(v: &Value) -> Option<&'static str> { match v { Value::Text(_) => Some("str"), Value::Bool(_) => Some("b"), Value::Fault(_) => Some("e"), _ => None } }
fn stored(p: &str, v: &Value) -> String { let v = match v { Value::Blank => return String::new(), Value::Number(n) => exact(*n), Value::Text(t) => hidden(t), Value::Bool(b) => u8::from(*b).to_string(), Value::Fault(f) => f.said().into() }; format!("<{p}v>{v}</{p}v>") }
fn spaced(text: &str) -> &'static str { if text.starts_with(char::is_whitespace) || text.ends_with(char::is_whitespace) || text.contains(['\n', '\t']) || text.contains("  ") { " xml:space=\"preserve\"" } else { "" } }
/// The kind of a cell and what goes inside it.
fn inside(p: &str, w: &Write) -> (Option<&'static str>, String) {
    match &w.what {
        Typed::Nothing => (None, String::new()),
        Typed::Number(n) => (None, stored(p, &Value::Number(*n))),
        Typed::Bool(b) => (Some("b"), stored(p, &Value::Bool(*b))),
        Typed::Text(t) => (Some("inlineStr"), format!("<{p}is><{p}t{}>{}</{p}t></{p}is>", spaced(t), hidden(t))),
        Typed::Formula(f) => (w.value.as_ref().and_then(kind), format!("<{p}f>{}</{p}f>{}", hidden(f), w.value.as_ref().map(|v| stored(p, v)).unwrap_or_default())),
    }
}
/// A start tag without its end, to go on with it or to close it.
fn opened(tag: &str) -> &str { tag.strip_suffix("/>").or(tag.strip_suffix('>')).unwrap_or(tag) }
fn element(tag: &str, name: &str, inside: &str) -> String { if inside.is_empty() { format!("{}/>", opened(tag)) } else { format!("{}>{inside}</{name}>", opened(tag)) } }
fn fresh(p: &str, at: Place, w: &Write) -> String {
    let (kind, inside) = inside(p, w);
    let tag = format!("<{p}c r=\"{}\"{}{}>", cell(at.0, at.1), w.style.map(|s| format!(" s=\"{s}\"")).unwrap_or_default(), kind.map(|k| format!(" t=\"{k}\"")).unwrap_or_default());
    element(&tag, &format!("{p}c"), &inside)
}
fn apply(xml: &str, mut edits: Edits) -> Option<String> {
    edits.sort_by_key(|e| (e.0.start, e.0.end));
    let (mut out, mut at) = (String::with_capacity(xml.len() + 256), 0);
    for (range, text) in edits { out.push_str(xml.get(at..range.start)?); out.push_str(&text); at = range.end; }
    out.push_str(xml.get(at..)?);
    Some(out)
}
/// Where the end tag of an element begins.
fn before_end(xml: &str, at: &Range<usize>) -> Option<usize> { Some(at.start + xml[at.clone()].rfind("</")?) }

/// `writes` are the cells somebody wrote, and `values` the ones whose formula gives something else now.
pub(super) fn tab(xml: &str, writes: &BTreeMap<Place, Write>, values: &BTreeMap<Place, Value>, heirs: &[Heir]) -> Option<String> {
    let (mut found, mut lines) = (BTreeMap::<Place, Cell>::new(), BTreeMap::<usize, Vec<(usize, Range<usize>)>>::new());
    for (row, _) in writes.keys() { lines.entry(*row).or_default(); }
    let frame = scan(xml, |c| {
        if let Some(line) = lines.get_mut(&c.row) { line.push((c.col, c.at.clone())); }
        let place = (c.row, c.col);
        if writes.contains_key(&place) || values.contains_key(&place) || heirs.iter().any(|h| (h.row, h.col) == place) { found.insert(place, c); }
        true
    })?;
    let p = frame.prefix.as_str();
    let mut edits: Edits = vec![];
    for (place, value) in values {
        let c = found.get(place)?;
        let formula = c.formula.as_ref()?;
        let tag = &xml[c.at.start..c.head];
        // «vm» is what a value of another kind had.
        let new = retag(tag, &[("t", kind(value)), ("vm", None)])?;
        if c.kind != match value { Value::Text(_) => Kind::Text, Value::Bool(_) => Kind::Bool, Value::Fault(_) => Kind::Fault, _ => Kind::Number } || tag.contains("vm=") { edits.push((c.at.start..c.head, new)); }
        edits.push((c.stored.clone().unwrap_or(formula.at.end..formula.at.end), stored(p, value)));
    }
    for h in heirs {
        let f = found.get(&(h.row, h.col))?.formula.as_ref()?;
        let end = f.at.start + xml[f.at.clone()].find('>')? + 1;
        edits.push((f.at.clone(), element(&retag(&xml[f.at.start..end], &[("ref", Some(&h.area.name()))])?, &format!("{p}f"), &hidden(&h.text))));
    }
    let mut rows = BTreeMap::<usize, String>::new();
    let mut widest = None::<Rect>;
    for (place, w) in writes {
        if let Some(c) = found.get(place) {
            let (kind, inside) = inside(p, w);
            let tag = retag(&xml[c.at.start..c.head], &[("r", Some(&cell(place.0, place.1))), ("t", kind), ("cm", None), ("vm", None), ("ph", None)])?;
            edits.push((c.at.clone(), element(&tag, &format!("{p}c"), &inside)));
            continue;
        }
        // Emptying what is empty is nothing.
        if w.what == Typed::Nothing { continue; }
        let one = Rect::one(place.0, place.1);
        widest = Some(widest.map_or(one, |r: Rect| r.with(one)));
        let new = fresh(p, *place, w);
        match frame.rows.iter().find(|r| r.row == place.0) {
            Some(row) if row.at.end > row.head => { let at = match lines[&place.0].iter().find(|c| c.0 > place.1) { Some(next) => next.1.start, None => before_end(xml, &row.at)? }; edits.push((at..at, new)); }
            _ => rows.entry(place.0).or_default().push_str(&new),
        }
    }
    // The row says the columns it has.
    for row in &frame.rows {
        let Some(new) = writes.iter().filter(|(p, w)| p.0 == row.row && w.what != Typed::Nothing && !found.contains_key(p)).map(|(p, _)| p.1 + 1).fold(None, |r: Option<(usize, usize)>, c| Some(r.map_or((c, c), |r| (r.0.min(c), r.1.max(c))))) else { continue };
        let tag = spans(&xml[row.at.start..row.head], new)?;
        match rows.remove(&row.row) { Some(cells) => edits.push((row.at.clone(), element(&tag, &format!("{p}row"), &cells))), None => edits.push((row.at.start..row.head, tag)) }
    }
    if !rows.is_empty() {
        let line = |(row, cells): (usize, String)| format!("<{p}row r=\"{}\">{cells}</{p}row>", row + 1);
        if frame.data.end == frame.head { edits.push((frame.data.clone(), element(&xml[frame.data.clone()], &format!("{p}sheetData"), &rows.into_iter().map(line).collect::<String>()))); }
        else {
            let end = before_end(xml, &frame.data)?;
            for (row, cells) in rows { let at = frame.rows.iter().find(|r: &&Row| r.row > row).map_or(end, |r| r.at.start); edits.push((at..at, line((row, cells)))); }
        }
    }
    if let (Some((at, was)), Some(more)) = (&frame.dimension, widest) && was.with(more) != *was { edits.push((at.clone(), retag(&xml[at.clone()], &[("ref", Some(&was.with(more).name()))])?)); }
    apply(xml, edits)
}
fn spans(tag: &str, new: (usize, usize)) -> Option<String> {
    let mut reader = Reader::from_str(tag);
    let (Event::Start(e) | Event::Empty(e)) = reader.read_event().ok()? else { return None };
    let Some(was) = attribute(&e, "spans") else { return Some(tag.to_owned()) };
    let ends: Vec<(usize, usize)> = was.split_whitespace().filter_map(|s| { let (a, b) = s.split_once(':')?; Some((a.parse().ok()?, b.parse().ok()?)) }).collect();
    if ends.iter().any(|(a, b)| *a <= new.0 && new.1 <= *b) { return Some(tag.to_owned()); }
    let (a, b) = ends.into_iter().fold(new, |r, s| (r.0.min(s.0), r.1.max(s.1)));
    retag(tag, &[("spans", Some(&format!("{a}:{b}")))])
}
/// Whether each cell written is there as it was wanted, reading it again from the start.
pub(super) fn holds(xml: &str, writes: &BTreeMap<Place, Write>, values: &BTreeMap<Place, Value>) -> bool {
    let (mut left, mut good) = (writes.iter().filter(|w| w.1.what != Typed::Nothing).count() + values.len(), true);
    let whole = scan(xml, |c| {
        let place = (c.row, c.col);
        let text = c.value.as_deref().map(crate::sheet::xml::unhidden);
        let is = |v: &Value| match v { Value::Number(n) => c.kind == Kind::Number && text.as_deref().and_then(|t| t.parse::<f64>().ok()) == Some(*n), Value::Text(t) => matches!(c.kind, Kind::Text | Kind::Inline) && text.as_deref().unwrap_or("") == &**t, Value::Bool(b) => c.kind == Kind::Bool && text.as_deref() == Some(if *b { "1" } else { "0" }), Value::Fault(f) => c.kind == Kind::Fault && text.as_deref() == Some(f.said()), Value::Blank => text.is_none() };
        if let Some(w) = writes.get(&place) {
            good &= c.style == w.style || w.style.is_none() && c.style == Some(0);
            good &= match &w.what { Typed::Nothing => is(&Value::Blank) && c.formula.is_none(), Typed::Number(n) => is(&Value::Number(*n)) && c.formula.is_none(), Typed::Bool(b) => is(&Value::Bool(*b)) && c.formula.is_none(), Typed::Text(t) => is(&Value::Text(t.as_str().into())) && c.formula.is_none(), Typed::Formula(f) => c.formula.as_ref().is_some_and(|o| o.text == *f) && w.value.as_ref().map_or(text.is_none(), is) };
            left -= usize::from(w.what != Typed::Nothing);
        } else if let Some(v) = values.get(&place) { good &= is(v) && c.formula.is_some(); left -= 1; }
        true
    });
    whole.is_some() && good && left == 0
}

/// Asks Excel to work everything out when it opens the book.
pub(super) fn workbook(xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    let (mut after, mut prefix) = (None, String::new());
    loop {
        let start = reader.buffer_position() as usize;
        let event = reader.read_event().ok()?;
        let end = reader.buffer_position() as usize;
        match event {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "calcPr" => return apply(xml, vec![(start..end, retag(&xml[start..end], &[("fullCalcOnLoad", Some("1"))])?)]),
            Event::Empty(e) if matches!(e.local_name().as_ref(), "sheets" | "functionGroups" | "externalReferences" | "definedNames") => after = Some(end),
            Event::End(e) if matches!(e.local_name().as_ref(), "sheets" | "functionGroups" | "externalReferences" | "definedNames") => { prefix = e.name().as_ref().strip_suffix(e.local_name().as_ref()).unwrap_or_default().to_owned(); after = Some(end); }
            Event::Eof => break,
            _ => {}
        }
    }
    let at = after?;
    apply(xml, vec![(at..at, format!("<{prefix}calcPr fullCalcOnLoad=\"1\"/>"))])
}
/// Takes away the elements of a name whose attribute is that value.
pub(super) fn without(xml: &str, name: &str, key: &str, value: &str) -> Option<String> {
    let (mut reader, mut edits, mut open) = (Reader::from_str(xml), vec![], None);
    loop {
        let start = reader.buffer_position() as usize;
        let event = reader.read_event().ok()?;
        let end = reader.buffer_position() as usize;
        match &event {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == name && attribute(e, key).is_some_and(|v| v.eq_ignore_ascii_case(value)) => if matches!(event, Event::Empty(_)) { edits.push((start..end, String::new())); } else { open = Some(start); },
            Event::End(e) if e.local_name().as_ref() == name => if let Some(from) = open.take() { edits.push((from..end, String::new())); },
            Event::Eof => return apply(xml, edits),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn write(what: Typed) -> Write { Write { what, style: Some(3), value: None } }
    #[test]
    fn only_the_cell_changes() {
        let xml = r#"<worksheet><dimension ref="A1:C3"/><sheetData><row r="1" spans="1:3"><c r="A1" s="2"><v>1</v></c><c r="C1" s="5" t="s" cm="1"><v>0</v></c></row><row r="3" spans="1:1" ht="20"/></sheetData><extLst><ext uri="x"/></extLst></worksheet>"#;
        let writes = [((0, 1), write(Typed::Text(" a<b".into()))), ((0, 2), Write { style: Some(5), ..write(Typed::Number(37840.5)) }), ((0, 4), write(Typed::Bool(true))), ((1, 0), write(Typed::Formula("A1&\"x\"".into()))), ((2, 1), write(Typed::Number(1e-9))), ((9, 0), write(Typed::Number(2.0))), ((9, 9), write(Typed::Nothing))].into();
        let out = tab(xml, &writes, &BTreeMap::new(), &[]).unwrap();
        assert_eq!(out, r#"<worksheet><dimension ref="A1:E10"/><sheetData><row r="1" spans="1:5"><c r="A1" s="2"><v>1</v></c><c r="B1" s="3" t="inlineStr"><is><t xml:space="preserve"> a&lt;b</t></is></c><c r="C1" s="5"><v>37840.5</v></c><c r="E1" s="3" t="b"><v>1</v></c></row><row r="2"><c r="A2" s="3"><f>A1&amp;"x"</f></c></row><row r="3" spans="1:2" ht="20"><c r="B3" s="3"><v>1E-9</v></c></row><row r="10"><c r="A10" s="3"><v>2</v></c></row></sheetData><extLst><ext uri="x"/></extLst></worksheet>"#);
        assert!(holds(&out, &writes, &BTreeMap::new()) && !holds(xml, &writes, &BTreeMap::new()));
    }
    #[test]
    fn an_empty_tab_and_one_with_its_own_prefix() {
        let writes = [((1, 1), Write { style: None, ..write(Typed::Number(5.0)) })].into();
        assert_eq!(tab("<x:worksheet xmlns:x=\"m\"><x:sheetData/></x:worksheet>", &writes, &BTreeMap::new(), &[]).unwrap(), "<x:worksheet xmlns:x=\"m\"><x:sheetData><x:row r=\"2\"><x:c r=\"B2\"><x:v>5</x:v></x:c></x:row></x:sheetData></x:worksheet>");
    }
    #[test]
    fn the_book_is_told_to_work_everything_out() {
        assert_eq!(workbook(r#"<workbook><sheets><sheet/></sheets><calcPr calcId="1"/></workbook>"#).unwrap(), r#"<workbook><sheets><sheet/></sheets><calcPr calcId="1" fullCalcOnLoad="1"/></workbook>"#);
        assert_eq!(workbook("<x:workbook><x:sheets><x:sheet/></x:sheets><x:definedNames/><x:extLst/></x:workbook>").unwrap(), "<x:workbook><x:sheets><x:sheet/></x:sheets><x:definedNames/><x:calcPr fullCalcOnLoad=\"1\"/><x:extLst/></x:workbook>");
        assert_eq!(without(r#"<T><O P="/xl/a.xml"/><O P="/xl/b.xml"></O></T>"#, "O", "P", "/xl/B.xml").unwrap(), r#"<T><O P="/xl/a.xml"/></T>"#);
    }
}
