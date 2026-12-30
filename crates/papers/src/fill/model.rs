//! The whole book in memory: the value of each cell as it was and as it will be, and which formulas look at which cells.
use super::{eval::{Cells, Eval, ODD, Out, same}, functions::restless, parse::{Expr, Fault, Scope, Value, body, parse}, typed::Typed};
use crate::{Done, sheet::{cell, formula::{Rect, shift}, looks::{Style, styles}, pack::{Named, Pack, Table}, xml::{Frame, Kind, Way, scan, unhidden}}};
use std::{cell::Cell as Mutable, collections::{BTreeMap, HashMap, HashSet}, io::{Read, Seek}, rc::Rc};

/// How much a preview may look at: enough for a big book, and it ends even with one made to be endless.
const WORK: u64 = 400_000_000;
/// A range as small as this is kept cell by cell.
const FEW: usize = 32;

/// A cell with something, or with a style. `formula` counts from 1.
#[derive(Clone, Debug, Default)]
struct Slot { col: usize, style: Option<usize>, before: Value, now: Value, formula: usize }
#[derive(Default)]
pub(super) struct Sheet { pub part: String, pub cells: bool, pub frame: Frame, rows: Vec<(usize, Vec<Slot>)>, tables: Vec<Table>, pivots: Vec<Rect>, wide: usize }
/// How far a formula has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State { /** Nothing it looks at changes. */ Apart, Waiting, Open, Known, Unknown }
struct Node { sheet: usize, row: usize, col: usize, expr: Option<Expr>, areas: Vec<(usize, Rect)>, state: State, /** Written now. */ new: bool, arrays: bool, /** The cells a formula of several fills. */ cover: Option<Rect>, subtotal: bool, gone: bool }
/// For each tab and column, the row and the number of each formula.
type Waiting = Vec<BTreeMap<usize, Vec<(usize, usize)>>>;
/// The first cell of a shared formula: from it come all the others.
struct Master { sheet: usize, row: usize, col: usize, text: String, others: Vec<(usize, usize)> }
/// A shared formula whose first cell is written over: another takes its place.
pub(super) struct Heir { pub sheet: usize, pub row: usize, pub col: usize, pub text: String, pub area: Rect }

pub(super) struct Model {
    pub names: Vec<String>, pub sheets: Vec<Sheet>, styles: Vec<Style>, pub old: bool, short: bool, loops: bool, signed: bool,
    named: Vec<Named>, tables: Vec<Table>, nodes: Vec<Node>, masters: Vec<Master>,
    /// The cells written, in their order, with the style they have or take.
    pub written: Vec<(usize, usize, usize, Option<usize>)>,
    /// A formula came or went.
    pub formulas_moved: bool,
}
/// What becomes of the formulas around the cells that change.
#[derive(Default)]
pub(super) struct Settled { pub changed: Vec<(usize, usize, usize)>, pub unknown: Vec<(usize, usize, usize)> }

impl Model {
    pub fn load<R: Read + Seek>(pack: &mut Pack<R>) -> Done<Model> {
        let broken = || t!("No pude leer la hoja: está dañada o no es de Excel.");
        let strings: Vec<Rc<str>> = pack.strings().into_iter().map(Rc::from).collect();
        let styles = styles(pack);
        let mut out = Model { names: pack.sheets.iter().map(|s| s.name.clone()).collect(), sheets: vec![], styles, old: pack.old, short: pack.short, loops: pack.loops, signed: pack.zip.file_names().flatten().any(|n| n.starts_with("_xmlsignatures/")), named: std::mem::take(&mut pack.names), tables: vec![], nodes: vec![], masters: vec![], written: vec![], formulas_moved: false };
        let mut texts: Vec<Option<String>> = vec![];
        for at in 0..pack.sheets.len() {
            let mut sheet = Sheet { part: pack.sheets[at].part.clone(), cells: pack.sheets[at].cells, ..Sheet::default() };
            if sheet.cells {
                let xml = pack.part(&sheet.part).ok_or(broken())?;
                (sheet.tables, sheet.pivots) = pack.tables(at);
                // The number of a shared formula may be used again further down.
                let mut groups = HashMap::<u32, usize>::new();
                let (nodes, masters, rows, wide) = (&mut out.nodes, &mut out.masters, &mut sheet.rows, &mut sheet.wide);
                sheet.frame = scan(&xml, |c| {
                    let mut before = match (c.kind, c.value) {
                        (Kind::Text, None) if c.formula.is_some() => Value::Text("".into()),
                        (_, None) => Value::Blank,
                        (Kind::Number, Some(v)) => if v.trim().is_empty() { Value::Blank } else { v.trim().parse().map_or(Value::Fault(Fault::Odd), Value::Number) },
                        (Kind::Shared, Some(v)) => v.trim().parse::<usize>().ok().and_then(|n| strings.get(n)).map_or(Value::Fault(Fault::Odd), |t| Value::Text(t.clone())),
                        (Kind::Inline | Kind::Text, Some(v)) => Value::Text(unhidden(&v).into()),
                        (Kind::Bool, Some(v)) => Value::Bool(v.trim() == "1" || v.trim() == "true"),
                        (Kind::Fault, Some(v)) => Value::Fault(Fault::of(v.trim())),
                        (Kind::Date, Some(_)) => Value::Fault(Fault::Odd),
                    };
                    let mut formula = 0;
                    if let Some(f) = c.formula {
                        // Never worked out: whoever reads it cannot know.
                        if before == Value::Blank { before = Value::Fault(Fault::Odd); }
                        let text = match f.group.filter(|_| f.way == Way::Shared) {
                            Some(g) if !f.text.is_empty() => { groups.insert(g, masters.len()); masters.push(Master { sheet: at, row: c.row, col: c.col, text: f.text.clone(), others: vec![] }); Some(f.text) }
                            Some(g) => groups.get(&g).and_then(|m| { let m = &mut masters[*m]; m.others.push((c.row, c.col)); shift(&m.text, c.row as isize - m.row as isize, c.col as isize - m.col as isize) }),
                            None => Some(f.text),
                        };
                        nodes.push(Node { sheet: at, row: c.row, col: c.col, expr: None, areas: vec![], state: State::Apart, new: false, arrays: f.way == Way::Array, cover: f.area.filter(|r| f.way == Way::Table || f.way == Way::Array && !r.single()), subtotal: false, gone: false });
                        texts.push(text.filter(|_| f.way != Way::Table));
                        formula = nodes.len();
                    }
                    if rows.last().is_none_or(|r| r.0 != c.row) { rows.push((c.row, vec![])); }
                    *wide = (*wide).max(c.col + 1);
                    if let Some(row) = rows.last_mut() { row.1.push(Slot { col: c.col, style: c.style, now: before.clone(), before, formula }); }
                    true
                }).ok_or(broken())?;
                // Nothing says they come in order.
                if !sheet.rows.is_sorted_by(|a, b| a.0 < b.0) || sheet.rows.iter().any(|r| !r.1.is_sorted_by(|a, b| a.col < b.col)) { return Err(broken().into()); }
                out.tables.extend(sheet.tables.iter().cloned());
            }
            out.sheets.push(sheet);
        }
        for (at, text) in texts.into_iter().enumerate() { if let Some(text) = text { out.read(at, &text); } }
        Ok(out)
    }
    pub fn scope<'a>(&'a self, sheet: usize, cell: (usize, usize), left: &'a Mutable<usize>) -> Scope<'a> { Scope { sheets: &self.names, names: &self.named, tables: &self.tables, sheet, cell, left } }
    fn read(&mut self, at: usize, text: &str) {
        let (sheet, row, col) = { let n = &self.nodes[at]; (n.sheet, n.row, n.col) };
        let left = Mutable::new(5_000);
        if let Ok((expr, _)) = parse(text, &self.scope(sheet, (row, col), &left)) {
            let mut areas = vec![];
            expr.areas(&mut areas);
            areas.sort_unstable();
            areas.dedup();
            let subtotal = expr.calls(&|n| matches!(n, "SUBTOTAL" | "AGGREGATE"));
            let node = &mut self.nodes[at];
            (node.expr, node.areas, node.subtotal) = (Some(expr), areas, subtotal);
        }
    }

    fn slot(&self, sheet: usize, row: usize, col: usize) -> Option<&Slot> {
        let rows = &self.sheets.get(sheet)?.rows;
        let cells = &rows[rows.binary_search_by_key(&row, |r| r.0).ok()?].1;
        Some(&cells[cells.binary_search_by_key(&col, |c| c.col).ok()?])
    }
    fn make(&mut self, sheet: usize, row: usize, col: usize) -> &mut Slot {
        let s = &mut self.sheets[sheet];
        s.wide = s.wide.max(col + 1);
        let at = s.rows.binary_search_by_key(&row, |r| r.0).unwrap_or_else(|at| { s.rows.insert(at, (row, vec![])); at });
        let cells = &mut s.rows[at].1;
        let at = cells.binary_search_by_key(&col, |c| c.col).unwrap_or_else(|at| { cells.insert(at, Slot { col, ..Slot::default() }); at });
        &mut cells[at]
    }
    /// The style of a cell, or the one it takes when it is written for the first time: that of the one above, of its row or of its column.
    pub fn style(&self, sheet: usize, row: usize, col: usize) -> Option<usize> {
        if let Some(s) = self.slot(sheet, row, col) { return s.style; }
        let frame = &self.sheets[sheet].frame;
        row.checked_sub(1).and_then(|r| self.slot(sheet, r, col)).and_then(|s| s.style)
            .or_else(|| frame.rows.iter().find(|r| r.row == row).and_then(|r| r.style))
            .or_else(|| frame.columns.iter().find(|c| c.0.contains(&col)).map(|c| c.1)).filter(|s| *s > 0)
    }
    pub fn look(&self, style: Option<usize>) -> Style { self.styles.get(style.unwrap_or(0)).cloned().unwrap_or_default() }
    pub fn value(&self, sheet: usize, row: usize, col: usize) -> Value { self.slot(sheet, row, col).map(|s| s.now.clone()).unwrap_or_default() }
    pub fn before(&self, sheet: usize, row: usize, col: usize) -> Value { self.slot(sheet, row, col).map(|s| s.before.clone()).unwrap_or_default() }

    /// Why a cell cannot be written, if it cannot.
    pub fn refuses(&self, sheet: usize, row: usize, col: usize) -> Option<String> {
        let (s, place) = (&self.sheets[sheet], cell(row, col));
        let holds = |r: &Rect| r.holds(row, col);
        if self.signed { return Some(t!("El libro lleva una firma digital y dejaría de valer. Cámbialo en Excel.").into()); }
        if !s.cells { return Some(tf!("«{}» no es una hoja de celdas.", self.names[sheet])); }
        if s.frame.shielded && self.look(self.style(sheet, row, col)).locked { return Some(tf!("La hoja «{0}» está protegida y «{1}» no se puede cambiar. Quítale la protección en Excel.", self.names[sheet], place)); }
        if let Some(r) = s.frame.merged.iter().find(|r| holds(r)) && (r.top, r.left) != (row, col) { return Some(tf!("«{0}» está combinada con otras: escribe en «{1}», que es la primera.", place, cell(r.top, r.left))); }
        if let Some(r) = self.nodes.iter().filter(|n| n.sheet == sheet).filter_map(|n| n.cover).find(holds) { return Some(tf!("«{0}» es parte de una fórmula que llena {1}: cámbiala en Excel.", place, r.name())); }
        if s.pivots.iter().any(holds) { return Some(tf!("«{}» es de una tabla dinámica: cambia sus datos y actualízala en Excel.", place)); }
        if let Some(t) = s.tables.iter().find(|t| holds(&t.area)) && !body(t).is_some_and(|r| holds(&r)) { return Some(tf!("«{0}» es del título o de los totales de la tabla «{1}»: cámbiala en Excel.", place, t.name)); }
        None
    }
    /// Puts what was typed in a cell. A formula comes in English, as the file keeps it.
    pub fn write(&mut self, sheet: usize, row: usize, col: usize, what: &Typed) {
        let style = self.style(sheet, row, col);
        let value = match what { Typed::Nothing => Value::Blank, Typed::Number(n) => Value::Number(*n), Typed::Text(t) => Value::Text(t.as_str().into()), Typed::Bool(b) => Value::Bool(*b), Typed::Formula(_) => Value::Fault(Fault::Odd) };
        let old = self.slot(sheet, row, col).map_or(0, |s| s.formula);
        if old > 0 { self.nodes[old - 1].gone = true; }
        self.formulas_moved |= (old > 0) != matches!(what, Typed::Formula(_));
        let mut formula = 0;
        if let Typed::Formula(text) = what {
            self.nodes.push(Node { sheet, row, col, expr: None, areas: vec![], state: State::Apart, new: true, arrays: false, cover: None, subtotal: false, gone: false });
            formula = self.nodes.len();
            self.read(formula - 1, text);
        }
        let slot = self.make(sheet, row, col);
        (slot.style, slot.now, slot.formula) = (style, value, formula);
        self.written.retain(|w| (w.0, w.1, w.2) != (sheet, row, col));
        self.written.push((sheet, row, col, style));
    }
    /// The shared formulas that lose their first cell, with the one that takes its place.
    pub fn heirs(&self) -> Vec<Heir> {
        let written: HashSet<(usize, usize, usize)> = self.written.iter().map(|w| (w.0, w.1, w.2)).collect();
        self.masters.iter().filter(|m| written.contains(&(m.sheet, m.row, m.col))).filter_map(|m| {
            let left: Vec<_> = m.others.iter().filter(|o| !written.contains(&(m.sheet, o.0, o.1))).collect();
            let (row, col) = **left.first()?;
            let area = left.iter().fold(Rect::one(row, col), |r, o| r.with(Rect::one(o.0, o.1)));
            Some(Heir { sheet: m.sheet, row, col, text: shift(&m.text, row as isize - m.row as isize, col as isize - m.col as isize)?, area })
        }).collect()
    }

    /// Works out what depends on the cells written. It fails if one of them ends up calling itself.
    pub fn settle(&mut self) -> Done<Settled> {
        let order = self.reach();
        let left = Mutable::new(WORK);
        // The ones that wait, by column and then by row, to know which of them a range holds.
        let mut waiting: Waiting = vec![BTreeMap::new(); self.sheets.len()];
        for at in &order { let n = &self.nodes[*at]; waiting[n.sheet].entry(n.col).or_default().push((n.row, *at)); }
        for w in waiting.iter_mut().flat_map(BTreeMap::values_mut) { w.sort_unstable(); }
        let covers: Vec<(usize, Rect)> = order.iter().map(|a| &self.nodes[*a]).filter_map(|n| Some((n.sheet, n.cover?))).collect();
        for start in &order {
            let mut path = vec![*start];
            while let Some(&at) = path.last() {
                if matches!(self.nodes[at].state, State::Known | State::Unknown) { path.pop(); continue; }
                self.nodes[at].state = State::Open;
                match self.first(at, &waiting, &covers, &left) {
                    Ok(None) => { let value = self.work(at, &left); let n = &mut self.nodes[at]; n.state = if value.is_ok() { State::Known } else { State::Unknown }; let place = (n.sheet, n.row, n.col); if let Ok(v) = value { self.make(place.0, place.1, place.2).now = v; } }
                    Ok(Some(next)) => match self.nodes[next].state {
                        State::Waiting | State::Apart => path.push(next),
                        // It came back to one that was waiting for it.
                        State::Open => {
                            let round = path.iter().position(|p| *p == next).unwrap_or(0);
                            if !self.loops && let Some(n) = path[round..].iter().map(|p| &self.nodes[*p]).find(|n| n.new) { return Err(tf!("La fórmula de «{}» acaba dependiendo de sí misma.", cell(n.row, n.col))); }
                            self.nodes[at].state = State::Unknown;
                        }
                        _ => self.nodes[at].state = State::Unknown,
                    },
                    Err(_) => self.nodes[at].state = State::Unknown,
                }
            }
        }
        let mut out = Settled::default();
        for at in order {
            let n = &self.nodes[at];
            match (n.state, n.cover) {
                (State::Known, _) if n.new => {}
                (State::Known, _) => { let s = self.slot(n.sheet, n.row, n.col); if s.is_some_and(|s| !alike(&s.before, &s.now)) { out.changed.push((n.sheet, n.row, n.col)); } }
                (_, Some(r)) if r.tall() * r.wide() <= 10_000 => out.unknown.extend((r.top..=r.bottom).flat_map(|a| (r.left..=r.right).map(move |b| (n.sheet, a, b)))),
                _ => out.unknown.push((n.sheet, n.row, n.col)),
            }
        }
        out.changed.sort_unstable();
        out.unknown.sort_unstable();
        out.unknown.dedup();
        Ok(out)
    }
    /// Every formula that looks at a cell that changes, or at one that looks at it. The ones that change by themselves, or that were not
    /// understood and may look at anything, are always among them.
    fn reach(&mut self) -> Vec<usize> {
        let (mut near, mut wide) = (HashMap::<(usize, usize, usize), Vec<usize>>::new(), HashMap::<(usize, Rect), Vec<usize>>::new());
        let mut queue: Vec<(usize, Rect)> = self.written.iter().map(|w| (w.0, Rect::one(w.1, w.2))).collect();
        let mut out = vec![];
        for (at, n) in self.nodes.iter_mut().enumerate().filter(|n| !n.1.gone) {
            let lost = match &n.expr { None => true, Some(e) => e.calls(&restless) };
            if lost || n.new { n.state = if lost || self.short { State::Unknown } else { State::Waiting }; out.push(at); queue.push((n.sheet, n.cover.unwrap_or(Rect::one(n.row, n.col)))); }
            for (sheet, r) in &n.areas {
                if r.tall() * r.wide() <= FEW { for row in r.top..=r.bottom { for col in r.left..=r.right { near.entry((*sheet, row, col)).or_default().push(at); } } } else { wide.entry((*sheet, *r)).or_default().push(at); }
            }
        }
        let mut wide: Vec<_> = wide.into_iter().collect();
        while let Some((sheet, area)) = queue.pop() {
            let mut found = vec![];
            // A range that was reached has said all its formulas.
            wide.retain_mut(|((s, r), all)| { let hit = *s == sheet && r.top <= area.bottom && area.top <= r.bottom && r.left <= area.right && area.left <= r.right; if hit { found.append(all); } !hit });
            for row in area.top..=area.bottom { for col in area.left..=area.right { found.extend(near.remove(&(sheet, row, col)).unwrap_or_default()); } }
            for at in found {
                let n = &mut self.nodes[at];
                if n.state != State::Apart { continue; }
                n.state = if n.cover.is_some() || self.short { State::Unknown } else { State::Waiting };
                out.push(at);
                queue.push((n.sheet, n.cover.unwrap_or(Rect::one(n.row, n.col))));
            }
        }
        out.sort_unstable();
        out
    }
    /// One of the formulas this one looks at that keeps it from being worked out: it still waits, or it will never be known.
    fn first(&self, at: usize, waiting: &Waiting, covers: &[(usize, Rect)], left: &Mutable<u64>) -> Out<Option<usize>> {
        for (sheet, r) in &self.nodes[at].areas {
            if covers.iter().any(|(s, c)| s == sheet && r.top <= c.bottom && c.top <= r.bottom && r.left <= c.right && c.left <= r.right) { return Err(ODD); }
            for all in waiting[*sheet].range(r.left..=r.right).map(|c| c.1) {
                let mut looked = 1;
                let found = all[all.partition_point(|w| w.0 < r.top)..].iter().take_while(|w| w.0 <= r.bottom).inspect(|_| looked += 1).find(|w| self.nodes[w.1].state != State::Known);
                left.set(left.get().checked_sub(looked).ok_or(ODD)?);
                if let Some(f) = found { return Ok(Some(f.1)); }
            }
        }
        Ok(None)
    }
    fn work(&self, at: usize, left: &Mutable<u64>) -> Out<Value> {
        let n = &self.nodes[at];
        let expr = n.expr.as_ref().ok_or(ODD)?;
        let run = |now: bool| Eval { cells: &View { model: self, now }, at: (n.sheet, n.row, n.col), old: self.old, arrays: n.arrays, loose: false, left }.result(expr);
        // Only one that gives what Excel gave, with what there was, is trusted with something else.
        if !n.new && !alike(&run(false)?, &self.before(n.sheet, n.row, n.col)) { return Err(ODD); }
        run(true)
    }
}
/// The same result, but for the last digits of a sum.
fn alike(a: &Value, b: &Value) -> bool { match (a, b) { (Value::Number(a), Value::Number(b)) => same(*a, *b) || (a - b).abs() <= a.abs().max(b.abs()) * 1e-11, (Value::Fault(Fault::Odd), _) => false, _ => a == b } }

struct View<'a> { model: &'a Model, now: bool }
impl Cells for View<'_> {
    fn at(&self, sheet: usize, row: usize, col: usize) -> Value { if self.now { self.model.value(sheet, row, col) } else { self.model.before(sheet, row, col) } }
    fn each(&self, sheet: usize, r: Rect, see: &mut dyn FnMut(usize, usize, &Value) -> Out<()>) -> Out<()> {
        let rows = &self.model.sheets[sheet].rows;
        for (row, cells) in rows[rows.partition_point(|x| x.0 < r.top)..].iter().take_while(|x| x.0 <= r.bottom) {
            for c in cells[cells.partition_point(|c| c.col < r.left)..].iter().take_while(|c| c.col <= r.right) { let v = if self.now { &c.now } else { &c.before }; if *v != Value::Blank { see(*row, c.col, v)?; } }
        }
        Ok(())
    }
    fn used(&self, sheet: usize) -> (usize, usize) { let s = &self.model.sheets[sheet]; (s.rows.last().map_or(0, |r| r.0 + 1), s.wide) }
    fn open(&self, sheet: usize, r: Rect) -> bool {
        !self.model.sheets[sheet].frame.rows.iter().any(|x| x.hidden && (r.top..=r.bottom).contains(&x.row)) && !self.model.nodes.iter().any(|n| n.subtotal && n.sheet == sheet && r.holds(n.row, n.col))
    }
}
