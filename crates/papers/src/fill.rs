//! Fills cells of an .xlsx as a person would, seeing first how everything that depends on them ends up. The book is not written again:
//! its zip is opened, the XML of those cells is changed, and all the rest is left as it was, byte by byte.
//!
//! A shared formula that loses its first cell passes its text to the next one, so that cell changes too. What Excel would not let do
//! (a cell inside a combined one, part of a formula of several cells, the titles of a table, a protected cell) is refused, and says why.
mod disk;
mod eval;
mod functions;
mod model;
mod names;
mod parse;
mod patch;
#[cfg(test)]
mod tests;
mod translate;
mod typed;

use crate::{Done, fold::Folded, sheet::{self, Book, format::Use, formula::{TALL, WIDE}, pack::Pack, place}};
use model::{Model, Settled};
pub(crate) use parse::Value;
use patch::Write;
use serde::{Deserialize, Serialize};
use std::{cell::Cell, collections::{BTreeMap, HashMap, HashSet}, io::Cursor, path::{Path, PathBuf}};
use typed::Typed;
use zip::ZipArchive;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fill {
    pub tab: String,
    /// «B13».
    pub cell: String,
    /// As a person would write it in Excel: «742», «37.840,50», «12,5 %», «texto», «=SUM(B2:B12)», «=SUMA(B2:B12)», or nothing to empty it.
    pub value: String,
}
/// Cells by the name of their tab, their row and their column from 0.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// Every cell that is seen different, the filled ones and the ones that depend on them, with how it is now shown.
    pub cells: Vec<(String, usize, usize, String)>,
    /// The ones whose formula could not be worked out here: Excel does it when it opens.
    pub unknown: Vec<(String, usize, usize)>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Saved { pub outcome: Outcome, /** An exact copy of how it was. */ pub before: PathBuf }

/// How the book would end up. It writes nothing.
pub fn preview(path: &Path, fills: &[Fill]) -> Done<Outcome> { roomy(|| { let bytes = read(path)?; Ok(Ready::new(path, &bytes, fills)?.outcome) }) }

/// Fills the cells in the file, and leaves in `keep` a copy of how it was.
pub fn save(path: &Path, fills: &[Fill], keep: &Path) -> Done<Saved> { roomy(|| put(path, fills, keep)) }
fn put(path: &Path, fills: &[Fill], keep: &Path) -> Done<Saved> {
    // Through a link, what changes is the file it points at.
    let path = &std::fs::canonicalize(path).map_err(|_| t!("El archivo ya no está donde estaba."))?;
    disk::locked(path)?;
    if fills.is_empty() { return Err(t!("No hay nada que guardar.").into()); }
    let bytes = read(path)?;
    let mut ready = Ready::new(path, &bytes, fills)?;
    let broken = || t!("No pude cambiar las celdas sin tocar lo demás, y no se guardó nada.");
    let changes = ready.changes().ok_or(broken())?;
    let new = disk::build(&bytes, &changes)?;
    let mut before = None;
    disk::swap(path, &bytes, &new, |made| {
        if !disk::intact(&bytes, &new, &changes) || !ready.right(made, &changes) { return Err(broken().into()); }
        before = Some(disk::keep(path, &bytes, made, keep)?);
        Ok(())
    })?;
    Ok(Saved { outcome: ready.outcome, before: before.ok_or(broken())? })
}

/// Puts back the copy of before. If the file changed after it was saved, it refuses: something would be lost.
pub fn undo(path: &Path, saved: &Path) -> Done<()> { disk::back(path, saved) }

/// A long formula is a deep tree, and the threads that work behind a window have little room to go down it.
fn roomy<T: Send>(work: impl FnOnce() -> Done<T> + Send) -> Done<T> {
    std::thread::scope(|s| std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, work).map_err(|e| e.to_string())?.join().unwrap_or_else(|_| Err(t!("No pude leer la hoja: está dañada o no es de Excel.").into())))
}
fn read(path: &Path) -> Done<Vec<u8>> {
    if !path.extension().is_some_and(|e| ["xlsx", "xlsm"].iter().any(|k| e.eq_ignore_ascii_case(k))) { return Err(t!("Solo se pueden cambiar los libros .xlsx y .xlsm.").into()); }
    if std::fs::metadata(path).map_err(|_| t!("El archivo ya no está donde estaba."))?.len() > sheet::HEAVY { return Err(t!("Es demasiado grande para leerlo aquí. Ábrelo en su app.").into()); }
    std::fs::read(path).map_err(|_| t!("El archivo ya no está donde estaba.").into())
}

/// A book with the cells filled and everything worked out.
struct Ready<'a> { pack: Pack<Cursor<&'a [u8]>>, model: Model, typed: HashMap<(usize, usize, usize), Typed>, settled: Settled, outcome: Outcome }
impl<'a> Ready<'a> {
    fn new(path: &Path, bytes: &'a [u8], fills: &[Fill]) -> Done<Ready<'a>> {
        // With a password it is not a zip: `Book` knows how to say it.
        let mut zip = match ZipArchive::new(Cursor::new(bytes)) { Ok(z) => z, Err(_) => return Err(Book::open(path).err().unwrap_or_else(|| t!("No pude leer la hoja: está dañada o no es de Excel.").into())) };
        sheet::fits(&mut zip)?;
        let mut pack = Pack::new(zip).ok_or(t!("No pude leer la hoja: está dañada o no es de Excel."))?;
        let mut model = Model::load(&mut pack)?;
        let mut typed = HashMap::new();
        for f in fills {
            let (at, what) = understood(&model, f)?;
            model.write(at.0, at.1, at.2, &what);
            typed.insert(at, what);
        }
        let settled = model.settle()?;
        let lost: HashSet<_> = settled.unknown.iter().copied().collect();
        let name = |at: &(usize, usize, usize)| model.names[at.0].clone();
        let mut cells = vec![];
        for w in &model.written { let at = (w.0, w.1, w.2); if !lost.contains(&at) { cells.push((name(&at), at.1, at.2, shown(&model, &model.value(at.0, at.1, at.2), w.3))); } }
        for at in &settled.changed {
            let style = model.style(at.0, at.1, at.2);
            let now = shown(&model, &model.value(at.0, at.1, at.2), style);
            if now != shown(&model, &model.before(at.0, at.1, at.2), style) { cells.push((name(at), at.1, at.2, now)); }
        }
        let outcome = Outcome { cells, unknown: settled.unknown.iter().map(|at| (name(at), at.1, at.2)).collect() };
        Ok(Ready { pack, model, typed, settled, outcome })
    }
    /// What goes in each tab: the cells written and the ones that give something else.
    fn tabs(&self) -> BTreeMap<usize, (BTreeMap<(usize, usize), Write>, BTreeMap<(usize, usize), Value>)> {
        let mut out = BTreeMap::<usize, (BTreeMap<_, _>, BTreeMap<_, _>)>::new();
        for w in &self.model.written {
            let at = (w.0, w.1, w.2);
            let what = self.typed[&at].clone();
            let value = (matches!(what, Typed::Formula(_)) && !self.settled.unknown.contains(&at)).then(|| self.model.value(at.0, at.1, at.2));
            out.entry(at.0).or_default().0.insert((at.1, at.2), Write { what, style: w.3, value });
        }
        for at in &self.settled.changed { out.entry(at.0).or_default().1.insert((at.1, at.2), self.model.value(at.0, at.1, at.2)); }
        out
    }
    /// The parts of the zip that change, and the ones that go. `None` if something is not where it should.
    fn changes(&mut self) -> Option<HashMap<String, Option<String>>> {
        let (mut out, mut heirs) = (HashMap::new(), self.model.heirs());
        for (at, (writes, values)) in self.tabs() {
            let part = self.model.sheets[at].part.clone();
            let own: Vec<_> = heirs.extract_if(.., |h| h.sheet == at).collect();
            let xml = self.pack.part(&part)?;
            out.insert(part, Some(patch::tab(&xml, &writes, &values, &own)?));
        }
        let book = self.pack.workbook.clone();
        out.insert(book.clone(), Some(patch::workbook(&self.pack.part(&book)?)?));
        // The order in which Excel works the formulas out: with one more or one less it would say the file is broken, and it makes it again.
        if self.model.formulas_moved {
            for (id, chain) in self.pack.related(&book, "calcChain") {
                let links = sheet::pack::links(&book);
                let now = match out.remove(&links) { Some(Some(xml)) => xml, _ => self.pack.part(&links)? };
                out.insert(links, Some(patch::without(&now, "Relationship", "Id", &id)?));
                let types = "[Content_Types].xml";
                let now = match out.remove(types) { Some(Some(xml)) => xml, _ => self.pack.part(types)? };
                out.insert(types.into(), Some(patch::without(&now, "Override", "PartName", &format!("/{chain}"))?));
                if self.pack.has(&chain) { out.insert(chain, None); }
            }
        }
        Some(out)
    }
    /// Opens what was made as any other book, and looks for each cell.
    fn right(&self, made: &Path, changes: &HashMap<String, Option<String>>) -> bool {
        let Ok(mut book) = Book::open(made) else { return false };
        self.tabs().into_iter().all(|(at, (writes, values))| {
            let seen: Vec<((usize, usize), Value)> = writes.iter().filter_map(|(p, w)| Some((*p, match &w.what { Typed::Nothing => Value::Blank, Typed::Number(n) => Value::Number(*n), Typed::Text(t) => Value::Text(t.as_str().into()), Typed::Bool(b) => Value::Bool(*b), Typed::Formula(_) => w.value.clone()? }))).collect();
            changes.get(&self.model.sheets[at].part).and_then(|x| x.as_deref()).is_some_and(|xml| patch::holds(xml, &writes, &values)) && book.shows(&self.model.names[at], &seen)
        })
    }
}
/// Where a fill goes and what it means.
fn understood(model: &Model, f: &Fill) -> Done<((usize, usize, usize), Typed)> {
    let want = Folded::new(&f.tab).text;
    let sheet = model.names.iter().position(|n| *n == f.tab).or_else(|| model.names.iter().position(|n| Folded::new(n).text == want)).ok_or_else(|| tf!("No hay ninguna hoja «{name}». Están: {}.", model.names.join(", "), name = f.tab))?;
    let Some((Some(row), Some(col))) = place(&f.cell).filter(|p| p.0.is_some_and(|r| r < TALL) && p.1.is_some_and(|c| c < WIDE)) else { return Err(tf!("«{}» no es una celda: escríbela como B13.", f.cell)) };
    if let Some(why) = model.refuses(sheet, row, col) { return Err(why); }
    let lang = bruh_lang::now();
    let what = match typed::read(&f.value, model.look(model.style(sheet, row, col)).format.used, model.old, lang) {
        Typed::Formula(text) => Typed::Formula(translate::translate(&text, &model.scope(sheet, (row, col), &Cell::new(5_000)), lang).map_err(|why| format!("{}: {why}", sheet::cell(row, col)))?),
        Typed::Text(t) if t.encode_utf16().count() > 32_767 => return Err(tf!("El texto de «{}» es más largo de lo que cabe en una celda.", sheet::cell(row, col))),
        other => other,
    };
    Ok(((sheet, row, col), what))
}
/// As `Book` shows it.
fn shown(model: &Model, v: &Value, style: Option<usize>) -> String {
    match v {
        Value::Blank => String::new(), Value::Text(t) => t.trim_end().to_owned(), Value::Fault(f) => f.said().into(),
        Value::Bool(b) => if *b { t!("VERDADERO") } else { t!("FALSO") }.into(),
        Value::Number(n) => { let format = model.look(style).format; format.show(*n, model.old, bruh_lang::now()).unwrap_or_else(|| if matches!(format.used, Use::Date(_) | Use::Hour) { sheet::dated(*n, model.old) } else { sheet::number(*n) }) }
    }
}
