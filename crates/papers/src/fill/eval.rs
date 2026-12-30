//! Works out a formula with the values of the cells. What it is not sure of it does not say: `Stop::Unknown`.
use super::parse::{Expr, Fault, Op, Value};
use crate::sheet::{formula::Rect, format::digits, number};
use std::{cell::Cell, cmp::Ordering, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Stop { Fault(Fault), Unknown }
pub(super) type Out<T> = Result<T, Stop>;
pub(super) const ODD: Stop = Stop::Unknown;
pub(super) fn fault<T>(f: Fault) -> Out<T> { Err(if f == Fault::Odd { ODD } else { Stop::Fault(f) }) }

/// The cells of a book, as they were or as they will be.
pub(super) trait Cells {
    fn at(&self, sheet: usize, row: usize, col: usize) -> Value;
    /// The ones with something, in the order they are read.
    fn each(&self, sheet: usize, area: Rect, see: &mut dyn FnMut(usize, usize, &Value) -> Out<()>) -> Out<()>;
    /// Up to where there is something.
    fn used(&self, sheet: usize) -> (usize, usize);
    /// Whether a subtotal can be trusted there: no row is hidden and there is no other subtotal inside.
    fn open(&self, sheet: usize, area: Rect) -> bool;
}
#[derive(Clone, Debug)]
pub(super) enum Item { One(Value), Area(usize, Rect), List(Rc<Vec<Vec<Value>>>), Missing }
pub(super) struct Eval<'a, C> {
    pub cells: &'a C, pub at: (usize, usize, usize), pub old: bool,
    /// Works value by value, as inside SUMPRODUCT.
    pub arrays: bool,
    /// A number becomes text with its point: only to look for it, never to show it.
    pub loose: bool,
    /// How much may still be looked at, among all the formulas: a preview does not last forever.
    pub left: &'a Cell<u64>,
}

/// Two numbers are the same for Excel when their first fifteen digits are.
pub(super) fn same(a: f64, b: f64) -> bool { a == b || (a < 0.0) == (b < 0.0) && (a - b).abs() <= a.abs().max(b.abs()) * 1e-13 && digits(a) == digits(b) }
/// A text that is a whole number without any doubt. What only looks like one depends on the country of who opens it.
fn whole(text: &str) -> Out<Option<f64>> {
    let text = text.trim();
    let bare = text.strip_prefix(['-', '+']).unwrap_or(text);
    if !bare.is_empty() && bare.len() <= 15 && bare.bytes().all(|b| b.is_ascii_digit()) { return Ok(text.parse().ok()); }
    if text.contains(|c: char| c.is_numeric()) || matches!(text.to_uppercase().as_str(), "TRUE" | "FALSE" | "VERDADERO" | "FALSO") { return Err(ODD); }
    Ok(None)
}
pub(super) fn number_of(v: &Value) -> Out<f64> {
    match v { Value::Blank => Ok(0.0), Value::Number(n) => Ok(*n), Value::Bool(b) => Ok(f64::from(u8::from(*b))), Value::Text(t) => whole(t)?.map_or_else(|| fault(Fault::Value), Ok), Value::Fault(f) => fault(*f) }
}
pub(super) fn text_of(v: &Value, loose: bool) -> Out<Rc<str>> {
    match v {
        Value::Blank => Ok("".into()), Value::Text(t) => Ok(t.clone()), Value::Fault(f) => fault(*f),
        Value::Number(n) if *n == n.trunc() && n.abs() < 1e15 || loose => Ok(number(*n).into()),
        // «12,5» or «12.5», «TRUE» or «VERDADERO»: that is of the computer that opens it.
        Value::Number(_) | Value::Bool(_) => Err(ODD),
    }
}
pub(super) fn bool_of(v: &Value) -> Out<bool> { match v { Value::Bool(b) => Ok(*b), Value::Blank => Ok(false), Value::Number(n) => Ok(*n != 0.0), Value::Text(t) => { whole(t)?; fault(Fault::Value) } Value::Fault(f) => fault(*f) } }
/// Which goes first: numbers, then texts, then what is true or false.
pub(super) fn order(a: &Value, b: &Value) -> Out<Ordering> {
    let blank = |v: &Value, o: &Value| match (v, o) { (Value::Blank, Value::Text(_)) => Value::Text("".into()), (Value::Blank, Value::Bool(_)) => Value::Bool(false), (Value::Blank, _) => Value::Number(0.0), _ => v.clone() };
    let (a, b) = (blank(a, b), blank(b, a));
    let rank = |v: &Value| match v { Value::Number(_) | Value::Blank => 0, Value::Text(_) => 1, _ => 2 };
    match (&a, &b) {
        (Value::Fault(f), _) | (_, Value::Fault(f)) => fault(*f),
        (Value::Number(a), Value::Number(b)) => Ok(if same(*a, *b) { Ordering::Equal } else { a.total_cmp(b) }),
        (Value::Bool(a), Value::Bool(b)) => Ok(a.cmp(b)),
        (Value::Text(a), Value::Text(b)) => {
            let (a, b) = (a.to_lowercase(), b.to_lowercase());
            // Accents and signs are put in order by the language of the computer.
            let plain = |t: &str| t.bytes().all(|c| c.is_ascii_alphanumeric() || c == b' ');
            if a == b { Ok(Ordering::Equal) } else if a.is_empty() || b.is_empty() || plain(&a) && plain(&b) { Ok(a.cmp(&b)) } else { Err(ODD) }
        }
        _ => Ok(rank(&a).cmp(&rank(&b))),
    }
}
/// The same word in small letters or in capitals.
pub(super) fn alike(a: &str, b: &str) -> bool { if a.is_ascii() && b.is_ascii() { a.eq_ignore_ascii_case(b) } else { a == b || a.to_lowercase() == b.to_lowercase() } }
/// Only whether they are the same: that does not need an order.
pub(super) fn equal(a: &Value, b: &Value) -> Out<bool> { if let (Value::Text(a), Value::Text(b)) = (a, b) { return Ok(alike(a, b)); } Ok(order(a, b)? == Ordering::Equal) }
fn finite(n: f64) -> Out<f64> { if n.is_finite() { Ok(n) } else { fault(Fault::Num) } }

impl<C: Cells> Eval<'_, C> {
    /// The value a cell would show.
    pub fn result(&self, e: &Expr) -> Out<Value> {
        let out = match self.scalar(e) { Err(Stop::Fault(f)) => return Ok(Value::Fault(f)), other => other? };
        Ok(match (out, e) {
            (Value::Blank, _) => Value::Number(0.0),
            // Excel takes as nothing what is left by the last digits, if adding is the last thing it does.
            (Value::Number(n), Expr::Pair(Op::Add | Op::Less, a, _)) if n != 0.0 && !self.arrays && n.abs() < self.num(a)?.abs() * 4e-16 => Value::Number(0.0),
            (Value::Fault(Fault::Odd), _) => return Err(ODD),
            (v, _) => v,
        })
    }
    pub fn spend(&self, much: u64) -> Out<()> { let left = self.left.get().checked_sub(much).ok_or(ODD)?; self.left.set(left); Ok(()) }
    pub fn scalar(&self, e: &Expr) -> Out<Value> { let item = self.item(e)?; self.single(item) }
    pub fn single(&self, item: Item) -> Out<Value> {
        match item {
            Item::One(v) => Ok(v), Item::Missing => Ok(Value::Blank),
            Item::Area(s, r) if r.single() => Ok(self.cells.at(s, r.top, r.left)),
            // A formula of ranges keeps in its cell the first of its results.
            Item::Area(s, r) if self.arrays => Ok(self.cells.at(s, r.top, r.left)),
            Item::List(l) if self.arrays || l.len() == 1 && l[0].len() == 1 => Ok(l[0][0].clone()),
            _ => Err(ODD),
        }
    }
    pub fn num(&self, e: &Expr) -> Out<f64> { number_of(&self.scalar(e)?) }
    pub fn text(&self, e: &Expr) -> Out<Rc<str>> { text_of(&self.scalar(e)?, self.loose) }
    pub fn yes(&self, e: &Expr) -> Out<bool> { bool_of(&self.scalar(e)?) }
    /// The values one by one, by rows.
    pub fn list(&self, item: Item) -> Out<Rc<Vec<Vec<Value>>>> {
        Ok(match item {
            Item::One(v) => vec![vec![v]].into(), Item::Missing => vec![vec![Value::Blank]].into(), Item::List(l) => l,
            Item::Area(s, r) => {
                let size = r.tall() as u64 * r.wide() as u64;
                if size > 3_000_000 { return Err(ODD); }
                self.spend(size)?;
                let mut out = vec![vec![Value::Blank; r.wide()]; r.tall()];
                self.cells.each(s, r, &mut |row, col, v| { out[row - r.top][col - r.left] = v.clone(); Ok(()) })?;
                out.into()
            }
        })
    }
    pub fn item(&self, e: &Expr) -> Out<Item> {
        Ok(match e {
            Expr::One(Value::Fault(Fault::Odd)) | Expr::Strange(_) => return Err(ODD),
            Expr::One(v) => Item::One(v.clone()), Expr::Missing => Item::Missing, Expr::Area(s, r) => Item::Area(*s, *r), Expr::List(l) => Item::List(l.clone()),
            Expr::Plus(e) => self.item(e)?,
            Expr::Minus(e) => self.over(&[e], |v| Ok(Value::Number(-number_of(&v[0])?)))?,
            Expr::Percent(e) => self.over(&[e], |v| Ok(Value::Number(number_of(&v[0])? / 100.0)))?,
            Expr::Pair(op, a, b) => self.over(&[a, b], |v| self.pair(*op, &v[0], &v[1]))?,
            Expr::Call(name, all) => self.call(name, all)?,
        })
    }
    /// One result, or one for each value when it works with lists.
    pub fn over(&self, all: &[&Expr], work: impl Fn(&[Value]) -> Out<Value>) -> Out<Item> {
        let items: Vec<Item> = all.iter().map(|e| self.item(e)).collect::<Out<_>>()?;
        let many = |i: &Item| matches!(i, Item::Area(_, r) if !r.single()) || matches!(i, Item::List(_));
        if !self.arrays || !items.iter().any(many) { return Ok(Item::One(work(&items.into_iter().map(|i| self.single(i)).collect::<Out<Vec<_>>>()?)?)); }
        let lists: Vec<_> = items.into_iter().map(|i| self.list(i)).collect::<Out<_>>()?;
        let (tall, wide) = lists.iter().fold((1, 1), |(t, w), l| (t.max(l.len()), w.max(l[0].len())));
        // A single row or column goes with all; any other difference would leave holes.
        if lists.iter().any(|l| l.len() != 1 && l.len() != tall || l[0].len() != 1 && l[0].len() != wide) { return Err(ODD); }
        let mut out = Vec::with_capacity(tall);
        for r in 0..tall {
            let mut row = Vec::with_capacity(wide);
            for c in 0..wide {
                let values: Vec<Value> = lists.iter().map(|l| { let row = &l[if l.len() == 1 { 0 } else { r }]; row[if row.len() == 1 { 0 } else { c }].clone() }).collect();
                row.push(match work(&values) { Err(Stop::Fault(f)) => Value::Fault(f), other => other? });
            }
            out.push(row);
        }
        Ok(Item::List(out.into()))
    }
    fn pair(&self, op: Op, a: &Value, b: &Value) -> Out<Value> {
        // The error of the first goes before the one of the second.
        for v in [a, b] { if let Value::Fault(f) = v { return fault(*f); } }
        let n = || -> Out<(f64, f64)> { Ok((number_of(a)?, number_of(b)?)) };
        Ok(Value::Number(finite(match op {
            Op::Add => { let (a, b) = n()?; a + b } Op::Less => { let (a, b) = n()?; a - b } Op::Times => { let (a, b) = n()?; a * b }
            Op::Over => { let (a, b) = n()?; if b == 0.0 { return fault(Fault::Div); } a / b }
            Op::Power => { let (a, b) = n()?; return power(a, b).map(Value::Number); }
            Op::Join => return Ok(Value::Text(format!("{}{}", text_of(a, self.loose)?, text_of(b, self.loose)?).into())),
            Op::Eq => return Ok(Value::Bool(equal(a, b)?)), Op::Ne => return Ok(Value::Bool(!equal(a, b)?)),
            Op::Lt => return Ok(Value::Bool(order(a, b)?.is_lt())), Op::Gt => return Ok(Value::Bool(order(a, b)?.is_gt())),
            Op::Le => return Ok(Value::Bool(order(a, b)?.is_le())), Op::Ge => return Ok(Value::Bool(order(a, b)?.is_ge())),
        })?))
    }
}
pub(super) fn power(a: f64, b: f64) -> Out<f64> {
    if a == 0.0 && b == 0.0 { return fault(Fault::Num); }
    if a == 0.0 && b < 0.0 { return fault(Fault::Div); }
    finite(a.powf(b))
}
