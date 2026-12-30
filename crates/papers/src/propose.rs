//! What a model or the user want to put in a book, before it is in the file: it is kept beside, seen in the sheet as it would end
//! up, and only written when the user says so. Each time it is written a copy of before stays, to go back.
use crate::{Done, figures::hash, fill::{self, Fill, Outcome}, sheet::{Book, cell, place}};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashSet, fs, hash::{DefaultHasher, Hash, Hasher}, path::{Path, PathBuf}, sync::{Mutex, MutexGuard}};

pub const NAME: &str = "sheet_fill";
/// The most cells there may be at once, the copies of before that are kept of a book, and what is told of what depends on them.
const MOST: usize = 2_000;
const COPIES: usize = 10;
const TOLD: usize = 40;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    #[serde(flatten)] pub fill: Fill,
    /// Where the value comes from: the link of a document, or some words.
    #[serde(default)] pub source: String,
    /// The user wrote it in the sheet.
    #[serde(default)] pub mine: bool,
}
/// A cell that should have something and that is nowhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Missing { pub tab: String, pub cell: String, #[serde(default)] pub why: String }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Copy { pub before: PathBuf, pub count: usize }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Proposal {
    pub path: PathBuf,
    pub cells: Vec<Cell>,
    pub missing: Vec<Missing>,
    /// What was written, the last one at the end.
    pub written: Vec<Copy>,
    /// What the file was when these cells were proposed, to notice that it changed since.
    pub seen: String,
}
impl Proposal {
    pub fn fills(&self) -> Vec<Fill> { self.cells.iter().map(|c| c.fill.clone()).collect() }
    pub fn of(&self, tab: &str, name: &str) -> Option<&Cell> { self.cells.iter().find(|c| c.fill.tab == tab && c.fill.cell == name) }
    /// The last one of a cell stays.
    fn put(&mut self, new: Cell) {
        self.missing.retain(|m| (&m.tab, &m.cell) != (&new.fill.tab, &new.fill.cell));
        match self.cells.iter_mut().find(|c| (&c.fill.tab, &c.fill.cell) == (&new.fill.tab, &new.fill.cell)) { Some(old) => *old = new, None => self.cells.push(new) }
    }
}

/// Two turns, or a turn and the window, may change the same one.
static ONE: Mutex<()> = Mutex::new(());
fn alone() -> MutexGuard<'static, ()> { ONE.lock().unwrap_or_else(|e| e.into_inner()) }
fn folder(home: &Path) -> PathBuf { home.join("hojas") }
fn real(path: &Path) -> PathBuf { path.canonicalize().unwrap_or_else(|_| path.into()) }
fn file(home: &Path, path: &Path) -> PathBuf {
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    folder(home).join(format!("{:016x}.json", h.finish()))
}
/// Those of a book, if it has any or if something was written in it from here.
pub fn of(home: &Path, path: &Path) -> Option<Proposal> {
    let path = real(path);
    serde_json::from_slice::<Proposal>(&fs::read(file(home, &path)).ok()?).ok().filter(|p| p.path == path)
}
fn keep(home: &Path, p: &Proposal) -> Done<()> {
    let odd = |e: std::io::Error| tf!("No pude guardar las propuestas: {}", e);
    let at = file(home, &p.path);
    if p.cells.is_empty() && p.missing.is_empty() && p.written.is_empty() { return match fs::remove_file(&at) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(odd(e)), _ => Ok(()) }; }
    fs::create_dir_all(folder(home)).map_err(odd)?;
    let beside = at.with_extension("nuevo");
    fs::write(&beside, serde_json::to_vec(p).map_err(|e| e.to_string())?).and_then(|()| fs::rename(&beside, &at)).map_err(odd)
}
fn change<T>(home: &Path, path: &Path, with: impl FnOnce(&mut Proposal) -> Done<T>) -> Done<T> {
    let _one = alone();
    let mut p = of(home, path).unwrap_or_else(|| Proposal { path: real(path), ..Proposal::default() });
    if p.cells.is_empty() || p.seen.is_empty() { p.seen = hash(&p.path).unwrap_or_default(); }
    let out = with(&mut p)?;
    keep(home, &p)?;
    Ok(out)
}

/// What the user writes in a cell. It is only accepted if it can be put there.
pub fn write(home: &Path, path: &Path, tab: &str, cell: &str, value: &str) -> Done<Outcome> {
    change(home, path, |p| {
        p.put(Cell { fill: Fill { tab: tab.into(), cell: cell.into(), value: value.into() }, source: String::new(), mine: true });
        fill::preview(&p.path, &p.fills())
    })
}
/// Takes out some of them, or all with `None`. What was missing goes with the last one.
pub fn discard(home: &Path, path: &Path, only: Option<(&str, &str)>) -> Done<()> {
    change(home, path, |p| {
        match only { Some((tab, name)) => { p.cells.retain(|c| (c.fill.tab.as_str(), c.fill.cell.as_str()) != (tab, name)); p.missing.retain(|m| (m.tab.as_str(), m.cell.as_str()) != (tab, name)); } None => p.cells.clear() }
        if p.cells.is_empty() && only.is_none() { p.missing.clear(); }
        Ok(())
    })
}
/// Writes them in the file, all or only one.
pub fn apply(home: &Path, path: &Path, only: Option<(&str, &str)>) -> Done<usize> {
    let _one = alone();
    let mut p = of(home, path).unwrap_or_else(|| Proposal { path: real(path), ..Proposal::default() });
    // They were proposed over another file: what is there now is looked at before writing over it.
    let is = hash(&p.path)?;
    if !p.seen.is_empty() && p.seen != is {
        p.seen = is;
        keep(home, &p)?;
        return Err(t!("El archivo cambió desde que se propusieron las celdas. Revísalas en la hoja y vuelve a aplicar.").into());
    }
    let (now, later): (Vec<Cell>, Vec<Cell>) = p.cells.drain(..).partition(|c| only.is_none_or(|(tab, name)| c.fill.tab == tab && c.fill.cell == name));
    let fills: Vec<Fill> = now.iter().map(|c| c.fill.clone()).collect();
    // Each book has its own copies: two that are alike would share one, and undoing one would take it from the other.
    let copies = folder(home).join("antes").join(file(home, &p.path).file_stem().unwrap_or_default());
    let saved = fill::save(&p.path, &fills, &copies)?;
    p.cells = later;
    if only.is_none() { p.missing.clear(); }
    p.seen = hash(&p.path)?;
    p.written.push(Copy { before: saved.before.clone(), count: fills.len() });
    let old: Vec<Copy> = p.written.drain(..p.written.len().saturating_sub(COPIES)).collect();
    // Without the note there would be no way back, so the file goes back now.
    if let Err(why) = keep(home, &p) { fill::undo(&p.path, &saved.before)?; return Err(why); }
    // The same copy may be of two times: it became what it was.
    for old in old { if !p.written.iter().any(|c| c.before == old.before) { let _ = fs::remove_file(old.before); } }
    Ok(fills.len())
}
/// The file as it was before the last time.
pub fn undo(home: &Path, path: &Path) -> Done<usize> {
    change(home, path, |p| {
        let last = p.written.last().cloned().ok_or(t!("No hay nada que deshacer."))?;
        fill::undo(&p.path, &last.before)?;
        p.seen = hash(&p.path)?;
        p.written.pop();
        if !p.written.iter().any(|c| c.before == last.before) { let _ = fs::remove_file(&last.before); }
        Ok(last.count)
    })
}

pub fn offered() -> Value {
    let text = |about: &str| json!({"type": "string", "description": about});
    json!({"name": NAME, "description": "Propone valores o fórmulas para celdas de un libro .xlsx o .xlsm. No escribe en el archivo: el usuario las ve en verde en la hoja, con lo que cambia en las fórmulas que dependen de ellas, y decide si se aplican. Es la forma de rellenar o corregir un Excel: conserva sus fórmulas, formatos y gráficos. Lee antes la hoja con doc_read para acertar con la celda. No inventes valores: lo que no encuentres va en missing.",
        "inputSchema": {"type": "object", "properties": {
            "path": text("Ruta completa del libro"),
            "cells": {"type": "array", "items": {"type": "object", "properties": {
                "sheet": text("Nombre de la hoja. Se puede omitir si solo hay una"), "cell": text("Una celda, como «B13»"),
                "value": text("Como se escribiría en Excel: «742», «37840,50», «12,5 %», «2026-12-31», un texto o una fórmula que empieza por «=». Vacío para borrar lo que hay"),
                "source": text("De dónde sale el dato: el enlace Markdown que da doc_search o doc_read, o unas palabras")}, "required": ["cell", "value"]}},
            "missing": {"type": "array", "description": "Celdas que deberían llevar un dato que no está en ningún sitio", "items": {"type": "object", "properties": {"sheet": text("Nombre de la hoja"), "cell": text("La celda"), "why": text("Qué falta, en una frase corta")}, "required": ["cell", "why"]}},
            "replace": {"type": "boolean", "description": "true para retirar lo que habías propuesto antes para este libro"}}, "required": ["path"]},
        "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false}, "_meta": {"anthropic/alwaysLoad": true}})
}
/// What the tool does. It takes as long as working out the book: never on the thread that draws.
pub fn offer(home: &Path, path: &Path, input: &Value) -> Done<String> {
    let names = Book::open(path)?.names;
    let text = |v: &Value, key: &str| v[key].as_str().map(str::to_owned).or_else(|| (v[key].is_number() || v[key].is_boolean()).then(|| v[key].to_string())).unwrap_or_default();
    let spot = |v: &Value| -> Done<(String, String)> {
        let said = text(v, "cell").trim().replace('$', "");
        // «Ventas!B13» in the cell says its sheet too.
        let (inside, name) = said.rsplit_once('!').map_or((String::new(), said.as_str()), |(tab, name)| (tab.trim_matches('\'').to_owned(), name));
        let wanted = Some(text(v, "sheet").trim().to_owned()).filter(|t| !t.is_empty()).unwrap_or(inside);
        let tab = if wanted.is_empty() && names.len() == 1 { names[0].clone() } else {
            names.iter().find(|n| **n == wanted).or_else(|| names.iter().find(|n| n.to_lowercase() == wanted.to_lowercase())).cloned().ok_or_else(|| format!("No hay ninguna hoja «{wanted}». Están: {}.", names.join(", ")))?
        };
        let Some((Some(row), Some(column))) = place(name.trim()) else { return Err(format!("«{name}» no es una celda. Escríbela como «B13», de una en una.")) };
        Ok((tab, cell(row, column)))
    };
    let list = |key: &str| input[key].as_array().cloned().unwrap_or_default();
    let mut cells = vec![];
    for v in list("cells") {
        if v["value"].is_null() { return Err("A una de las celdas le falta value.".into()); }
        let (tab, name) = spot(&v)?;
        // A number with decimals is written as the language of the app reads it: in Spanish «12.345» would be thousands.
        let value = text(&v, "value");
        let value = if v["value"].is_f64() && bruh_lang::now() == bruh_lang::Lang::Es { value.replace('.', ",") } else { value };
        cells.push(Cell { fill: Fill { tab, cell: name, value }, source: text(&v, "source").trim().into(), mine: false });
    }
    let mut missing = vec![];
    for v in list("missing") { let (tab, name) = spot(&v)?; missing.push(Missing { tab, cell: name, why: text(&v, "why").trim().into() }); }
    let replace = input["replace"].as_bool().unwrap_or(false);
    if cells.is_empty() && missing.is_empty() && !replace { return Err("Falta cells: las celdas y su valor.".into()); }
    let title = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    change(home, path, |p| {
        // What the user wrote is theirs.
        if replace { p.cells.retain(|c| c.mine); p.missing.clear(); }
        let new: HashSet<(String, String)> = cells.iter().map(|c| (c.fill.tab.clone(), c.fill.cell.clone())).collect();
        for c in cells { p.put(c); }
        for m in missing { if p.of(&m.tab, &m.cell).is_none() { p.missing.retain(|o| (&o.tab, &o.cell) != (&m.tab, &m.cell)); p.missing.push(m); } }
        if p.cells.len() > MOST { return Err(format!("Son demasiadas celdas de una vez: {MOST} como mucho.")); }
        if p.cells.is_empty() { return Ok(format!("No queda ninguna celda propuesta en «{title}».{}", if p.missing.is_empty() { "" } else { " El usuario ve las que faltan." })); }
        let end = fill::preview(&p.path, &p.fills())?;
        let rest: Vec<String> = end.cells.iter().filter(|(tab, r, c, _)| !new.contains(&(tab.clone(), cell(*r, *c)))).map(|(tab, r, c, said)| format!("{tab}!{} = {}", cell(*r, *c), if said.is_empty() { "(vacía)" } else { said })).collect();
        let mut said = format!("Hay {} celdas propuestas en «{title}». Todavía NO están en el archivo: el usuario las ve en la hoja y decide si las aplica. No digas que ya está cambiado ni lo escribas por otro medio.", p.cells.len());
        if !rest.is_empty() { said += &format!("\nCon ellas también cambia: {}{}.", rest[..rest.len().min(TOLD)].join("; "), if rest.len() > TOLD { format!(" y {} más", rest.len() - TOLD) } else { String::new() }); }
        if !end.unknown.is_empty() { said += &format!("\n{} fórmulas no se pueden calcular aquí; Excel lo hará al abrirlo: {}.", end.unknown.len(), end.unknown.iter().take(8).map(|(tab, r, c)| format!("{tab}!{}", cell(*r, *c))).collect::<Vec<_>>().join(", ")); }
        Ok(said)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn book(folder: &Path) -> PathBuf {
        let path = folder.join("Ventas.xlsx");
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (name, text) in [
            ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#),
            ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#),
            ("xl/workbook.xml", r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Ventas" sheetId="1" r:id="r1"/></sheets></workbook>"#),
            ("xl/_rels/workbook.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#),
            ("xl/worksheets/sheet1.xml", r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>10</v></c></row><row r="2"><c r="A2"><v>5</v></c></row><row r="3"><c r="A3"><f>SUM(A1:A2)</f><v>15</v></c></row></sheetData></worksheet>"#),
        ] { zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap(); zip.write_all(text.as_bytes()).unwrap(); }
        zip.finish().unwrap();
        path
    }
    fn home(name: &str) -> (PathBuf, PathBuf) { let f = std::env::temp_dir().join(format!("bruh-propone-{name}-{}", std::process::id())); let _ = fs::remove_dir_all(&f); fs::create_dir_all(&f).unwrap(); let b = book(&f); (f, b) }
    fn read(path: &Path) -> Vec<String> { Book::open(path).unwrap().tab(0).unwrap().rows.into_iter().map(|r| r[0].clone()).collect() }

    #[test]
    fn a_book_that_changed_is_looked_at_again_before_writing() {
        let (home, path) = home("cambiado");
        write(&home, &path, "Ventas", "A1", "20").unwrap();
        let mut bytes = fs::read(&path).unwrap();
        // The same book, saved again by somebody else.
        bytes.extend_from_slice(b" ");
        fs::write(&path, &bytes).unwrap();
        assert!(apply(&home, &path, None).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(apply(&home, &path, None).unwrap(), 1);
    }
    #[test]
    fn what_is_proposed_waits_for_the_user_and_can_be_undone() {
        let (home, path) = home("todo");
        let first = fs::read(&path).unwrap();
        let said = offer(&home, &path, &json!({"cells": [{"cell": "$A$1", "value": 20, "source": "[Pedidos](file:///p.csv)"}], "missing": [{"sheet": "ventas", "cell": "B9", "why": "No está la factura"}]})).unwrap();
        assert!(said.contains("Ventas!A3 = 25") && said.contains("NO están"), "{said}");
        assert_eq!(fs::read(&path).unwrap(), first, "it writes nothing");
        let p = of(&home, &path).unwrap();
        assert_eq!((p.cells.len(), p.cells[0].fill.cell.as_str(), p.cells[0].source.as_str(), p.missing[0].tab.as_str()), (1, "A1", "[Pedidos](file:///p.csv)", "Ventas"));
        write(&home, &path, "Ventas", "A2", "7").unwrap();
        assert_eq!(apply(&home, &path, Some(("Ventas", "A2"))).unwrap(), 1);
        assert_eq!((read(&path), of(&home, &path).unwrap().cells.len()), (vec!["10".into(), "7".into(), "17".into()], 1));
        assert_eq!(apply(&home, &path, None).unwrap(), 1);
        assert_eq!(read(&path), ["20", "7", "27"]);
        assert!(of(&home, &path).unwrap().missing.is_empty());
        assert_eq!((undo(&home, &path).unwrap(), undo(&home, &path).unwrap()), (1, 1));
        assert_eq!(fs::read(&path).unwrap(), first, "the same as it was, byte by byte");
        assert!(undo(&home, &path).is_err() && of(&home, &path).is_none());
        fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn what_cannot_be_put_leaves_what_there_was() {
        let (home, path) = home("mal");
        offer(&home, &path, &json!({"cells": [{"cell": "A1", "value": "1"}]})).unwrap();
        write(&home, &path, "Ventas", "A2", "9").unwrap();
        for bad in [json!({"cells": [{"cell": "A1:A2", "value": "1"}]}), json!({"cells": [{"sheet": "Nada", "cell": "A1", "value": "1"}]}), json!({"cells": [{"cell": "A1"}]}), json!({}), json!({"cells": [{"cell": "A1", "value": "=SUM("}]})] {
            assert!(offer(&home, &path, &bad).is_err(), "{bad}");
        }
        assert_eq!(of(&home, &path).unwrap().fills().iter().map(|f| f.value.clone()).collect::<Vec<_>>(), ["1", "9"]);
        offer(&home, &path, &json!({"replace": true})).unwrap();
        assert_eq!(of(&home, &path).unwrap().cells.len(), 1, "what the user wrote stays");
        discard(&home, &path, None).unwrap();
        assert!(of(&home, &path).is_none());
        fs::remove_dir_all(home).unwrap();
    }
}
