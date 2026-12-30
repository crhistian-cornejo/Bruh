//! The parts of a workbook inside its zip, and what they say of each other.
use super::{formula::Rect, xml::{attribute, sign, text, unhidden, yes}};
use quick_xml::{Reader, events::Event};
use std::io::{Read, Seek};
use zip::ZipArchive;

pub(crate) struct Sheet { pub name: String, pub part: String, /** Not a tab of charts alone. */ pub cells: bool }
/// A name given to some cells or to a value, in the whole book or only in one tab.
pub(crate) struct Named { pub name: String, pub sheet: Option<usize>, pub text: String }
/// A table of a tab: its first row of titles, its rows and the ones of totals.
#[derive(Clone, Debug)]
pub(crate) struct Table { pub name: String, pub sheet: usize, pub area: Rect, pub heads: usize, pub totals: usize, pub columns: Vec<String> }
pub(crate) struct Pack<R> {
    pub zip: ZipArchive<R>, pub workbook: String, pub sheets: Vec<Sheet>, pub names: Vec<Named>,
    /// Days are counted from 1904, as old Macs did.
    pub old: bool,
    /// It keeps only the decimals that are seen.
    pub short: bool,
    /// Formulas may call themselves, a number of times.
    pub loops: bool,
}
/// Where a part says another is, from its own folder or from the root.
fn within(from: &str, target: &str) -> String {
    if let Some(root) = target.strip_prefix('/') { return root.to_owned(); }
    let mut all: Vec<&str> = from.split('/').collect();
    all.pop();
    for piece in target.split('/') { match piece { ".." => { all.pop(); } "." | "" => {} p => all.push(p) } }
    all.join("/")
}
pub(crate) fn links(part: &str) -> String { let (folder, name) = part.rsplit_once('/').unwrap_or(("", part)); if folder.is_empty() { format!("_rels/{name}.rels") } else { format!("{folder}/_rels/{name}.rels") } }

impl<R: Read + Seek> Pack<R> {
    /// `None` if there is no workbook inside.
    pub fn new(zip: ZipArchive<R>) -> Option<Pack<R>> {
        let mut out = Pack { zip, workbook: String::new(), sheets: vec![], names: vec![], old: false, short: false, loops: false };
        out.workbook = out.related("", "officeDocument").into_iter().next().map(|r| r.1).unwrap_or_else(|| "xl/workbook.xml".into());
        let xml = out.part(&out.workbook.clone())?;
        let near = out.relations(&out.workbook.clone());
        let (mut reader, mut name) = (Reader::from_str(&xml), None::<Named>);
        loop {
            match reader.read_event().ok()? {
                Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                    "sheet" => if let (Some(name), Some(id)) = (attribute(&e, "name"), e.attributes().flatten().find(|a| a.key.local_name().as_ref() == "id" && a.key.as_ref() != "id").map(|a| a.value.into_owned())) {
                        let link = near.iter().find(|r| r.0 == id);
                        out.sheets.push(Sheet { name, part: link.map(|l| l.2.clone()).unwrap_or_default(), cells: link.is_some_and(|l| l.1 == "worksheet") });
                    },
                    "workbookPr" => out.old = yes(&e, "date1904"),
                    "calcPr" => { out.short = matches!(attribute(&e, "fullPrecision").as_deref(), Some("0" | "false")); out.loops = yes(&e, "iterate"); }
                    "definedName" => name = Some(Named { name: attribute(&e, "name").unwrap_or_default(), sheet: attribute(&e, "localSheetId").and_then(|n| n.parse().ok()), text: String::new() }),
                    _ => {}
                },
                Event::Text(t) => if let Some(n) = &mut name { n.text.push_str(&t); },
                Event::GeneralRef(r) => if let Some(n) = &mut name { n.text.push_str(&sign(&r)); },
                Event::End(e) if e.local_name().as_ref() == "definedName" => out.names.extend(name.take()),
                Event::Eof => break,
                _ => {}
            }
        }
        (!out.sheets.is_empty()).then_some(out)
    }
    pub fn part(&mut self, name: &str) -> Option<String> {
        let at = self.zip.index_for_name(name)?;
        let mut out = vec![];
        self.zip.by_index(at).ok()?.take(super::UNFOLDED).read_to_end(&mut out).ok()?;
        text(out)
    }
    pub fn has(&self, name: &str) -> bool { self.zip.index_for_name(name).is_some() }
    /// The id, the kind and the place of each part this one points at.
    pub fn relations(&mut self, part: &str) -> Vec<(String, String, String)> {
        let Some(xml) = self.part(&links(part)) else { return vec![] };
        let (mut reader, mut out) = (Reader::from_str(&xml), vec![]);
        loop {
            match reader.read_event() {
                Ok(Event::Start(e) | Event::Empty(e)) if e.local_name().as_ref() == "Relationship" && attribute(&e, "TargetMode").as_deref() != Some("External") => {
                    if let (Some(id), Some(kind), Some(to)) = (attribute(&e, "Id"), attribute(&e, "Type"), attribute(&e, "Target")) { out.push((id, kind.rsplit('/').next().unwrap_or_default().to_owned(), within(part, &to))); }
                }
                Ok(Event::Eof) | Err(_) => return out,
                _ => {}
            }
        }
    }
    /// The ones of a kind.
    pub fn related(&mut self, part: &str, kind: &str) -> Vec<(String, String)> { self.relations(part).into_iter().filter(|r| r.1 == kind).map(|r| (r.0, r.2)).collect() }
    /// The texts the cells share, by their number.
    pub fn strings(&mut self) -> Vec<String> {
        let Some(xml) = self.related(&self.workbook.clone(), "sharedStrings").pop().and_then(|r| self.part(&r.1)) else { return vec![] };
        let (mut reader, mut out, mut one, mut inside, mut aside) = (Reader::from_str(&xml), vec![], String::new(), false, false);
        loop {
            match reader.read_event() {
                Ok(Event::Empty(e)) if e.local_name().as_ref() == "si" => out.push(String::new()),
                Ok(Event::Start(e)) => match e.local_name().as_ref() { "si" => one.clear(), "rPh" => aside = true, "t" => inside = !aside, _ => {} },
                Ok(Event::Text(t)) if inside => one.push_str(&t),
                Ok(Event::CData(t)) if inside => one.push_str(&t),
                Ok(Event::GeneralRef(r)) if inside => one.push_str(&sign(&r)),
                Ok(Event::End(e)) => match e.local_name().as_ref() { "si" => out.push(unhidden(&one)), "rPh" => aside = false, "t" => inside = false, _ => {} },
                Ok(Event::Eof) | Err(_) => return out,
                _ => {}
            }
        }
    }
    /// The tables of a tab, and the places its pivot tables fill.
    pub fn tables(&mut self, sheet: usize) -> (Vec<Table>, Vec<Rect>) {
        let (mut tables, mut pivots) = (vec![], vec![]);
        for (_, kind, part) in self.relations(&self.sheets[sheet].part.clone()) {
            if kind != "table" && kind != "pivotTable" { continue; }
            let Some(xml) = self.part(&part) else { continue };
            let (mut reader, mut table) = (Reader::from_str(&xml), None::<Table>);
            loop {
                match reader.read_event() {
                    Ok(Event::Start(e) | Event::Empty(e)) => match e.local_name().as_ref() {
                        "table" => if let (Some(name), Some(area)) = (attribute(&e, "displayName").or(attribute(&e, "name")), attribute(&e, "ref").and_then(|r| Rect::of(&r))) {
                            let count = |name: &str, other: usize| attribute(&e, name).and_then(|n| n.parse().ok()).unwrap_or(other);
                            table = Some(Table { name, sheet, area, heads: count("headerRowCount", 1), totals: count("totalsRowCount", 0), columns: vec![] });
                        },
                        "tableColumn" => if let Some(t) = &mut table { t.columns.push(unhidden(&attribute(&e, "name").unwrap_or_default())); },
                        "location" => pivots.extend(attribute(&e, "ref").and_then(|r| Rect::of(&r))),
                        _ => {}
                    },
                    Ok(Event::Eof) | Err(_) => break,
                    _ => {}
                }
            }
            tables.extend(table);
        }
        (tables, pivots)
    }
}
