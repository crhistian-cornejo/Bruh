//! A formula as a tree, with the cells it looks at.
use super::names;
use crate::sheet::{formula::{Rect, Sort, TALL, Token, WIDE, corner, corners, tokens}, pack::{Named, Table}};
use std::rc::Rc;

/// An error a cell may have. `Odd` is any other: nothing is worked out with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault { Null, Div, Value, Ref, Name, Num, Na, Odd }
const FAULTS: [(Fault, &str); 7] = [(Fault::Null, "#NULL!"), (Fault::Div, "#DIV/0!"), (Fault::Value, "#VALUE!"), (Fault::Ref, "#REF!"), (Fault::Name, "#NAME?"), (Fault::Num, "#NUM!"), (Fault::Na, "#N/A")];
impl Fault {
    pub fn of(text: &str) -> Fault { FAULTS.iter().find(|f| f.1 == text).map_or(Fault::Odd, |f| f.0) }
    pub fn said(self) -> &'static str { FAULTS.iter().find(|f| f.0 == self).map_or("#ERROR!", |f| f.1) }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Value { #[default] Blank, Number(f64), Text(Rc<str>), Bool(bool), Fault(Fault) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Op { Add, Less, Times, Over, Power, Join, Eq, Ne, Lt, Gt, Le, Ge }
#[derive(Clone, Debug)]
pub(super) enum Expr {
    One(Value), Missing, Area(usize, Rect), List(Rc<Vec<Vec<Value>>>), Call(Rc<str>, Vec<Expr>),
    Minus(Box<Expr>), Plus(Box<Expr>), Percent(Box<Expr>), Pair(Op, Box<Expr>, Box<Expr>),
    /// Well written, but not worked out here. It still says the cells it looks at.
    Strange(Vec<Expr>),
}
impl Expr {
    pub fn areas(&self, out: &mut Vec<(usize, Rect)>) {
        match self {
            Expr::Area(sheet, area) => out.push((*sheet, *area)),
            Expr::Call(_, all) | Expr::Strange(all) => for e in all { e.areas(out); },
            Expr::Minus(e) | Expr::Plus(e) | Expr::Percent(e) => e.areas(out),
            Expr::Pair(_, a, b) => { a.areas(out); b.areas(out); }
            Expr::One(_) | Expr::Missing | Expr::List(_) => {}
        }
    }
    pub fn calls(&self, some: &impl Fn(&str) -> bool) -> bool {
        match self {
            Expr::Call(name, all) => some(name) || all.iter().any(|e| e.calls(some)),
            Expr::Strange(all) => all.iter().any(|e| e.calls(some)),
            Expr::Minus(e) | Expr::Plus(e) | Expr::Percent(e) => e.calls(some),
            Expr::Pair(_, a, b) => a.calls(some) || b.calls(some),
            _ => false,
        }
    }
    /// Whether it needs a result for each cell of a range where Excel gives only one, unless it is told so with a mark that is not written here.
    pub fn spreads(&self, inside: bool) -> bool {
        let wide = |e: &Expr| matches!(e, Expr::Area(_, r) if !r.single()) || matches!(e, Expr::List(_));
        match self {
            Expr::Pair(_, a, b) => !inside && (wide(a) || wide(b)) || a.spreads(inside) || b.spreads(inside),
            Expr::Minus(e) | Expr::Plus(e) | Expr::Percent(e) => !inside && wide(e) || e.spreads(inside),
            Expr::Call(name, all) => { let known = names::english(name); let (ranges, arrays) = known.map_or((true, false), |k| (k.ranges(), k.arrays())); all.iter().any(|e| !inside && !ranges && wide(e) || e.spreads(inside || arrays)) }
            Expr::Strange(all) => all.iter().any(|e| e.spreads(inside)),
            _ => false,
        }
    }
}

/// Why a formula is not one.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Wrong { Grammar, Sheet(String), Name(String) }
/// The book a formula is in, and the cell.
pub(super) struct Scope<'a> { pub sheets: &'a [String], pub names: &'a [Named], pub tables: &'a [Table], pub sheet: usize, pub cell: (usize, usize), /** How many names it may still open: one made of others made of others has no end. */ pub left: &'a std::cell::Cell<usize> }

/// The tree, and the first name or tab in it that does not exist.
pub(super) fn parse(text: &str, scope: &Scope) -> Result<(Expr, Option<Wrong>), Wrong> { within(text, scope, 0) }
fn within(text: &str, scope: &Scope, deep: usize) -> Result<(Expr, Option<Wrong>), Wrong> {
    let all = tokens(text).ok_or(Wrong::Grammar)?;
    let mut p = Parser { gaps: vec![], all: vec![], at: 0, deep, scope, wrong: None };
    let mut gap = false;
    for t in all { if t.sort == Sort::Space { gap = true; } else { p.gaps.push(std::mem::take(&mut gap)); p.all.push(t); } }
    let out = p.pair(0)?;
    if p.at < p.all.len() { return Err(Wrong::Grammar); }
    Ok((out, p.wrong))
}
struct Parser<'a> { all: Vec<Token<'a>>, /** Whether each token has a space before. */ gaps: Vec<bool>, at: usize, deep: usize, scope: &'a Scope<'a>, wrong: Option<Wrong> }
type Read = Result<Expr, Wrong>;
impl<'a> Parser<'a> {
    fn sort(&self, more: usize) -> Option<Sort> { self.all.get(self.at + more).map(|t| t.sort) }
    fn take(&mut self, sort: Sort) -> bool { let is = self.sort(0) == Some(sort); self.at += usize::from(is); is }
    fn op(&self) -> Option<(Op, u8)> {
        let t = self.all.get(self.at).filter(|t| t.sort == Sort::Sign)?;
        Some(match t.text { "=" => (Op::Eq, 1), "<>" => (Op::Ne, 1), "<" => (Op::Lt, 1), ">" => (Op::Gt, 1), "<=" => (Op::Le, 1), ">=" => (Op::Ge, 1), "&" => (Op::Join, 2), "+" => (Op::Add, 3), "-" => (Op::Less, 3), "*" => (Op::Times, 4), "/" => (Op::Over, 4), "^" => (Op::Power, 5), _ => return None })
    }
    fn pair(&mut self, least: u8) -> Read {
        self.deep += 1;
        // A formula made to break who reads it. Excel itself goes no deeper than 64.
        if self.deep > 150 { return Err(Wrong::Grammar); }
        let mut left = self.one()?;
        let mut long = 0;
        while let Some((op, force)) = self.op().filter(|o| o.1 > least) { self.at += 1; long += 1; if long > 1000 { return Err(Wrong::Grammar); } let right = self.pair(force)?; left = Expr::Pair(op, left.into(), right.into()); }
        self.deep -= 1;
        Ok(left)
    }
    /// With its sign before and its «%» after.
    fn one(&mut self) -> Read {
        let mut minus = vec![];
        while let Some(t) = self.all.get(self.at).filter(|t| t.sort == Sort::Sign && matches!(t.text, "-" | "+")) { minus.push(t.text == "-"); self.at += 1; }
        let mut out = self.reference()?;
        for m in minus.into_iter().rev() { out = if m { Expr::Minus(out.into()) } else { Expr::Plus(out.into()) }; }
        while self.all.get(self.at).is_some_and(|t| t.text == "%" && t.sort == Sort::Sign) { self.at += 1; out = Expr::Percent(out.into()); }
        Ok(out)
    }
    /// What it names, with the «:» and the space that join two references.
    fn reference(&mut self) -> Read {
        let mut out = self.thing()?;
        loop {
            if self.take(Sort::Colon) {
                let other = self.thing()?;
                out = match (&out, &other) {
                    (Expr::Area(a, x), Expr::Area(b, y)) if a == b => Expr::Area(*a, x.with(*y)),
                    _ => { let mut all = vec![]; out.areas(&mut all); other.areas(&mut all); let whole = all.iter().copied().reduce(|a, b| if a.0 == b.0 { (a.0, a.1.with(b.1)) } else { a }); Expr::Strange([Some(out), Some(other), whole.map(|w| Expr::Area(w.0, w.1))].into_iter().flatten().collect()) }
                };
            } else if self.gaps.get(self.at) == Some(&true) && matches!(self.sort(0), Some(Sort::Word | Sort::Quoted | Sort::Open)) && matches!(out, Expr::Area(..) | Expr::Strange(_)) {
                out = Expr::Strange(vec![out, self.thing()?]);
            } else { return Ok(out); }
        }
    }
    fn thing(&mut self) -> Read {
        let t = *self.all.get(self.at).ok_or(Wrong::Grammar)?;
        let next = self.sort(1);
        match t.sort {
            // «Enero:Marzo!A1», the same cells of several tabs.
            Sort::Word if next == Some(Sort::Colon) && self.sort(3) == Some(Sort::Bang) => { self.at += 4; let (a, b) = (self.tab(t.text), self.tab(self.all[self.at - 2].text)); self.across(a, b) }
            Sort::Quoted if next == Some(Sort::Bang) => {
                self.at += 2;
                let name = t.text[1..t.text.len() - 1].replace("''", "'");
                if name.contains('[') { self.thing()?; return Ok(Expr::Strange(vec![])); }
                if let Some((a, b)) = name.split_once(':') { let (a, b) = (self.tab(a), self.tab(b)); return self.across(a, b); }
                let tab = self.tab(&name);
                self.inside(tab)
            }
            Sort::Word | Sort::Number if next == Some(Sort::Bang) => { self.at += 2; let tab = self.tab(t.text); self.inside(tab) }
            // Another book.
            Sort::Square => { self.at += 1; if self.sort(0) == Some(Sort::Bang) || self.sort(1) == Some(Sort::Bang) { while !self.take(Sort::Bang) { self.at += 1; } self.thing()?; Ok(Expr::Strange(vec![])) } else { Err(Wrong::Grammar) } }
            Sort::Word | Sort::Number => {
                if next == Some(Sort::Open) && t.sort == Sort::Word { return self.call(t.text); }
                if let Some((a, b)) = corners(&self.all, self.at) { self.at += if b.is_some() { 3 } else { 1 }; return Ok(Expr::Area(self.scope.sheet, joined(a, b))); }
                self.at += 1;
                if t.sort == Sort::Number { return t.text.parse().map(|n| Expr::One(Value::Number(n))).map_err(|_| Wrong::Grammar); }
                if self.sort(0) == Some(Sort::Square) { self.at += 1; return self.table(t.text, self.all[self.at - 1].text); }
                match t.text.to_uppercase().as_str() { "TRUE" => return Ok(Expr::One(Value::Bool(true))), "FALSE" => return Ok(Expr::One(Value::Bool(false))), _ => {} }
                Ok(self.named(t.text, self.scope.sheet))
            }
            Sort::Text => { self.at += 1; Ok(Expr::One(Value::Text(t.text[1..t.text.len() - 1].replace("\"\"", "\"").into()))) }
            Sort::Fault => { self.at += 1; Ok(Expr::One(Value::Fault(Fault::of(&t.text.to_uppercase())))) }
            Sort::Open => {
                self.at += 1;
                let mut all = vec![self.pair(0)?];
                while self.take(Sort::Comma) { all.push(self.pair(0)?); }
                if !self.take(Sort::Close) { return Err(Wrong::Grammar); }
                Ok(if all.len() == 1 { all.remove(0) } else { Expr::Strange(all) })
            }
            Sort::Brace => self.list(),
            _ => Err(Wrong::Grammar),
        }
    }
    fn call(&mut self, name: &str) -> Read {
        self.at += 2;
        let mut all = vec![];
        if !self.take(Sort::Close) {
            loop {
                all.push(if matches!(self.sort(0), Some(Sort::Comma | Sort::Close)) { Expr::Missing } else { self.pair(0)? });
                if self.take(Sort::Close) { break; }
                if !self.take(Sort::Comma) { return Err(Wrong::Grammar); }
            }
        }
        Ok(Expr::Call(names::bare(name).into(), all))
    }
    fn list(&mut self) -> Read {
        self.at += 1;
        let mut rows = vec![vec![]];
        loop {
            let minus = self.all.get(self.at).is_some_and(|t| t.text == "-");
            self.at += usize::from(minus);
            let value = match self.thing()? { Expr::One(Value::Number(n)) => Value::Number(if minus { -n } else { n }), Expr::One(v) if !minus => v, _ => return Err(Wrong::Grammar) };
            rows.last_mut().ok_or(Wrong::Grammar)?.push(value);
            if self.take(Sort::Semi) { rows.push(vec![]); } else if self.take(Sort::Unbrace) { break; } else if !self.take(Sort::Comma) { return Err(Wrong::Grammar); }
        }
        if rows.iter().any(|r| r.len() != rows[0].len()) { return Err(Wrong::Grammar); }
        Ok(Expr::List(rows.into()))
    }
    fn tab(&mut self, name: &str) -> Option<usize> {
        let found = self.scope.sheets.iter().position(|s| s.to_lowercase() == name.to_lowercase());
        if found.is_none() { self.wrong.get_or_insert(Wrong::Sheet(name.to_owned())); }
        found
    }
    /// What comes after «Hoja1!».
    fn inside(&mut self, tab: Option<usize>) -> Read {
        let t = *self.all.get(self.at).ok_or(Wrong::Grammar)?;
        if t.sort == Sort::Fault { return self.thing(); }
        let found = corners(&self.all, self.at);
        self.at += if found.is_some_and(|f| f.1.is_some()) { 3 } else { 1 };
        match (found, tab) {
            // «Hoja1!A1:B2» is a range, and the second end has no tab.
            (Some((a, None)), Some(tab)) if self.sort(0) == Some(Sort::Colon) && self.all.get(self.at + 1).and_then(|t| corner(t.text)).is_some_and(|b| b.whole()) && self.sort(2) != Some(Sort::Bang) => { let b = corner(self.all[self.at + 1].text); self.at += 2; Ok(Expr::Area(tab, joined(a, b))) }
            (Some((a, b)), Some(tab)) => Ok(Expr::Area(tab, joined(a, b))),
            (Some(_), None) => Ok(Expr::Strange(vec![])),
            (None, Some(tab)) if t.sort == Sort::Word => Ok(self.named(t.text, tab)),
            _ => Err(Wrong::Grammar),
        }
    }
    fn across(&mut self, a: Option<usize>, b: Option<usize>) -> Read {
        let what = self.inside(a.or(Some(0)))?;
        let (Some(a), Some(b), Expr::Area(_, area)) = (a, b, what) else { return Ok(Expr::Strange(vec![])) };
        Ok(Expr::Strange((a.min(b)..=a.max(b)).map(|s| Expr::Area(s, area)).collect()))
    }
    fn named(&mut self, name: &str, sheet: usize) -> Expr {
        let is = |n: &&Named| n.name.to_lowercase() == name.to_lowercase();
        let all = self.scope.names;
        let Some(found) = all.iter().filter(is).find(|n| n.sheet == Some(sheet)).or_else(|| all.iter().filter(is).find(|n| n.sheet.is_none())) else {
            // The name of a table alone is its rows.
            if let Some(t) = self.scope.tables.iter().find(|t| t.name.to_lowercase() == name.to_lowercase()) { return body(t).map_or(Expr::Strange(vec![]), |r| Expr::Area(t.sheet, r)); }
            self.wrong.get_or_insert(Wrong::Name(name.to_owned()));
            return Expr::Strange(vec![]);
        };
        // One name may call another, and even itself.
        if self.deep > 100 || self.scope.left.get() == 0 { return Expr::Strange(vec![]); }
        self.scope.left.set(self.scope.left.get() - 1);
        let scope = Scope { sheet, ..*self.scope };
        match within(&found.text, &scope, self.deep + 15) {
            // Without its «$» a reference moves with the cell that uses the name.
            Ok((e, _)) if fixed(&found.text) => e,
            Ok((e, _)) => Expr::Strange(vec![e]),
            Err(_) => Expr::Strange(vec![]),
        }
    }
    /// «Ventas[Importe]», «Ventas[[#Totals],[Importe]]», «Ventas[[#This Row],[a]:[b]]».
    fn table(&mut self, name: &str, what: &str) -> Read {
        let Some(t) = self.scope.tables.iter().find(|t| t.name.to_lowercase() == name.to_lowercase()) else { self.wrong.get_or_insert(Wrong::Name(name.to_owned())); return Ok(Expr::Strange(vec![])) };
        let whole = Expr::Strange(vec![Expr::Area(t.sheet, t.area)]);
        let inner = what[1..what.len() - 1].trim();
        let mut pieces = vec![];
        if inner.starts_with('[') {
            let mut rest = inner;
            loop {
                let Some(end) = ends(rest) else { return Err(Wrong::Grammar) };
                pieces.push(rest[1..end].to_owned());
                rest = rest[end + 1..].trim_start();
                if rest.is_empty() { break; }
                let Some(next) = rest.strip_prefix([',', ':']) else { return Err(Wrong::Grammar) };
                rest = next.trim_start();
                if !rest.starts_with('[') { return Err(Wrong::Grammar); }
            }
        } else if !inner.is_empty() { pieces.push(inner.to_owned()); }
        let (mut rows, mut across) = (None::<(usize, usize)>, None::<(usize, usize)>);
        let data = body(t);
        for piece in pieces {
            let part = match piece.to_lowercase().as_str() {
                "#all" => Some((t.area.top, t.area.bottom)),
                "#data" => match data { Some(d) => Some((d.top, d.bottom)), None => return Ok(whole) },
                "#headers" if t.heads > 0 => Some((t.area.top, t.area.top + t.heads - 1)),
                "#totals" if t.totals > 0 => Some((t.area.bottom + 1 - t.totals, t.area.bottom)),
                "#this row" if t.sheet == self.scope.sheet && data.is_some_and(|d| (d.top..=d.bottom).contains(&self.scope.cell.0)) => Some((self.scope.cell.0, self.scope.cell.0)),
                p if p.starts_with('#') => return Ok(whole),
                _ => None,
            };
            if let Some((a, b)) = part { rows = Some(rows.map_or((a, b), |r| (r.0.min(a), r.1.max(b)))); continue; }
            let mut plain = String::new();
            let mut all = piece.chars();
            while let Some(c) = all.next() { plain.push(if c == '\'' { all.next().unwrap_or(c) } else { c }); }
            let Some(at) = t.columns.iter().position(|c| c.to_lowercase() == plain.to_lowercase()) else { self.wrong.get_or_insert(Wrong::Name(format!("{name}[{plain}]"))); return Ok(whole) };
            let at = t.area.left + at;
            across = Some(across.map_or((at, at), |c| (c.0.min(at), c.1.max(at))));
        }
        let Some((top, bottom)) = rows.or(data.map(|d| (d.top, d.bottom))) else { return Ok(whole) };
        let (left, right) = across.unwrap_or((t.area.left, t.area.right));
        Ok(Expr::Area(t.sheet, Rect { top, left, bottom, right }))
    }
}
/// The rows of a table, without its titles nor its totals.
pub(super) fn body(t: &Table) -> Option<Rect> { let (top, bottom) = (t.area.top + t.heads, (t.area.bottom + 1).checked_sub(t.totals + 1)?); (top <= bottom).then_some(Rect { top, bottom, ..t.area }) }
fn ends(text: &str) -> Option<usize> { let mut all = text.char_indices(); while let Some((at, c)) = all.next() { match c { '\'' => { all.next(); } ']' => return Some(at), _ => {} } } None }
fn joined(a: crate::sheet::formula::Corner, b: Option<crate::sheet::formula::Corner>) -> Rect {
    let b = b.unwrap_or(a);
    let ends = |a: Option<(usize, bool)>, b: Option<(usize, bool)>, most: usize| match (a, b) { (Some(a), Some(b)) => (a.0.min(b.0), a.0.max(b.0)), _ => (0, most - 1) };
    let ((top, bottom), (left, right)) = (ends(a.row, b.row, TALL), ends(a.col, b.col, WIDE));
    Rect { top, left, bottom, right }
}
fn fixed(text: &str) -> bool {
    let Some(all) = tokens(text) else { return false };
    let mut at = 0;
    while at < all.len() {
        let Some((a, b)) = corners(&all, at) else { at += 1; continue };
        if [Some(a), b].into_iter().flatten().any(|c| c.row.is_some_and(|r| !r.1) || c.col.is_some_and(|c| !c.1)) { return false; }
        at += if b.is_some() { 3 } else { 1 };
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    fn book() -> (Vec<String>, Vec<Named>, Vec<Table>) {
        let name = |name: &str, text: &str| Named { name: name.into(), sheet: None, text: text.into() };
        (vec!["Hoja 1".into(), "Datos".into(), "Fin".into()], vec![name("IVA", "Datos!$B$1"), name("Suelto", "Datos!B1"), name("Yo", "Yo+1")],
            vec![Table { name: "Ventas".into(), sheet: 1, area: Rect::of("A4:C9").unwrap(), heads: 1, totals: 1, columns: vec!["Mes".into(), "Importe".into(), "Año #1".into()] }])
    }
    fn areas(text: &str) -> (String, Option<Wrong>) {
        let (sheets, names, tables) = book();
        let scope = Scope { sheets: &sheets, names: &names, tables: &tables, sheet: 1, cell: (5, 7), left: &std::cell::Cell::new(9) };
        let (e, wrong) = parse(text, &scope).unwrap_or_else(|w| panic!("{text}: {w:?}"));
        let mut all = vec![];
        e.areas(&mut all);
        (all.iter().map(|(s, r)| format!("{s}!{}", r.name())).collect::<Vec<_>>().join(" "), wrong)
    }
    #[test]
    fn a_formula_says_the_cells_it_looks_at() {
        for (text, said) in [("SUM(B2:B12)+$C$1", "1!B2:B12 1!C1"), ("'Hoja 1'!A1*2%", "0!A1"), ("'Hoja 1'!A1:B2", "0!A1:B2"), ("-IVA^2&\"A1\"", "1!B1"), ("SUM(Fin!B:B, 3:4)", "2!B1:B1048576 1!A3:XFD4"), ("SUM(Datos:Fin!A1)", "1!A1 2!A1"), ("Ventas[Importe]", "1!B5:B8"),
            ("SUM(Ventas[[#Totals],[Importe]:[Año '#1]])", "1!B9:C9"), ("Ventas[[#This Row],[Mes]]", "1!A6"), ("Ventas", "1!A5:C8"), ("Ventas[#All]", "1!A4:C9"), ("A1:INDEX(C1:C9,3)", "1!A1 1!C1:C9 1!A1:C9"), ("[1]Otro!A1+B1", "1!B1"), ("'[libro.xlsx]Otro 2'!A1", ""), ("IF(A1,,\"x\")", "1!A1"), ("SUM({1,-2;3,4})", ""), ("Yo", ""), ("Suelto", "1!B1"), ("A1:B2 B1:B9", "1!A1:B2 1!B1:B9")] {
            assert_eq!(areas(text), (said.into(), None), "{text}");
        }
        assert_eq!((areas("Nada!A1").1, areas("Foo+1").1, areas("Ventas[Otra]").1), (Some(Wrong::Sheet("Nada".into())), Some(Wrong::Name("Foo".into())), Some(Wrong::Name("Ventas[Otra]".into()))));
    }
    #[test]
    fn what_is_not_a_formula_is_refused() {
        let (sheets, names, tables) = book();
        let scope = Scope { sheets: &sheets, names: &names, tables: &tables, sheet: 0, cell: (0, 0), left: &std::cell::Cell::new(9) };
        for text in ["SUM(A1", "A1+", "1 2", "A1 5", ")", "{1,2;3}", "SUM(A1;A2)", "\"a", "*3", "A1!", "Ventas[Mes", "@A1", "A1#"] { assert_eq!(parse(text, &scope).map(|_| ()), Err(Wrong::Grammar), "{text}"); }
        assert!(parse(&"(".repeat(100_000), &scope).is_err() && parse(&"1+".repeat(50_000), &scope).is_err());
        let spreads = |text: &str| parse(text, &scope).unwrap().0.spreads(false);
        assert!(["A1:A3*2", "SUM(A1:A3*B1:B3)", "ABS(A1:A3)", "IF(A1:A3>1,1,0)", "-A1:A3"].iter().all(|t| spreads(t)) && ["SUMPRODUCT(A1:A3*B1:B3)", "SUM(A1:A3)*2", "SUMPRODUCT(--(A1:A3>1))", "VLOOKUP(A1,B:C,2,0)"].iter().all(|t| !spreads(t)));
    }
}
