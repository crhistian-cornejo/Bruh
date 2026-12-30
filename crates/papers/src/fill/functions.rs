//! The everyday functions, as Excel works them out. One that is not here, or a use of it that depends on the country, is unknown.
use super::{eval::{Cells, Eval, Item, ODD, Out, Stop, alike, bool_of, equal, fault, number_of, order, power, same, text_of}, parse::{Expr, Fault, Op, Value}};
use crate::sheet::{formula::Rect, format::{LAST, date, digits, round, serial}};
use std::cmp::Ordering;

/// They change by themselves, or look at cells the formula does not name.
pub(super) fn restless(name: &str) -> bool { matches!(name, "NOW" | "TODAY" | "RAND" | "RANDBETWEEN" | "RANDARRAY" | "OFFSET" | "INDIRECT" | "CELL" | "INFO" | "FORMULATEXT" | "SHEET" | "SHEETS" | "GETPIVOTDATA" | "RTD") }
/// The ones of a single value, that inside SUMPRODUCT are worked out for each.
fn alone(name: &str) -> bool { matches!(name, "ABS" | "INT" | "ROUND" | "ROUNDUP" | "ROUNDDOWN" | "TRUNC" | "MOD" | "SIGN" | "SQRT" | "LEFT" | "RIGHT" | "MID" | "LEN" | "UPPER" | "LOWER" | "TRIM" | "EXACT" | "YEAR" | "MONTH" | "DAY" | "WEEKDAY" | "ISNUMBER" | "ISTEXT" | "ISBLANK" | "ISERROR" | "ISNA" | "NOT" | "IF" | "IFERROR" | "FIND" | "SEARCH" | "VALUE") }

/// What a cell has to be, as in SUMIF: «>=5», «<>», «Li*».
pub(super) enum Test { Same(Value), Like(Vec<Bit>), Not(Box<Test>), Side(Op, f64), Empty }
/// A piece of a text with wildcards.
#[derive(Debug, PartialEq)]
pub(super) enum Bit { Letter(char), Any, Many }
pub(super) fn wild(text: &str) -> Option<Vec<Bit>> {
    if !text.contains(['*', '?', '~']) { return None; }
    let (mut out, mut all) = (vec![], text.chars());
    while let Some(c) = all.next() { match c { '*' => out.push(Bit::Many), '?' => out.push(Bit::Any), '~' => out.extend(all.next().unwrap_or('~').to_lowercase().map(Bit::Letter)), c => out.extend(c.to_lowercase().map(Bit::Letter)) } }
    Some(out)
}
fn like(bits: &[Bit], text: &str) -> bool {
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let (mut b, mut t, mut back) = (0, 0, None);
    while t < text.len() {
        match bits.get(b) { Some(Bit::Many) => { back = Some((b, t)); b += 1; } Some(Bit::Any) => { b += 1; t += 1; } Some(Bit::Letter(c)) if *c == text[t] => { b += 1; t += 1; } _ => match back { Some((many, from)) => { back = Some((many, from + 1)); b = many + 1; t = from + 1; } None => return false } }
    }
    bits[b..].iter().all(|b| *b == Bit::Many)
}
/// A number with its point, as `loose` writes them. What has digits and could be a date or a number of another country is not known.
fn plain(text: &str) -> Out<Option<f64>> {
    let text = text.trim();
    if text.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '.')) && text.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'e')) && let Ok(n) = text.parse::<f64>() { return Ok(Some(n)); }
    if text.contains(|c: char| c.is_ascii_digit()) && !text.contains(|c: char| c.is_alphabetic() && c != 'e' && c != 'E') || matches!(text.to_uppercase().as_str(), "TRUE" | "FALSE" | "VERDADERO" | "FALSO") { return Err(ODD); }
    Ok(None)
}
impl Test {
    pub fn new(v: &Value) -> Out<Test> {
        let text = match v { Value::Text(t) => t.clone(), Value::Fault(_) => return Err(ODD), Value::Blank => return Ok(Test::Same(Value::Number(0.0))), v => return Ok(Test::Same(v.clone())) };
        let (op, rest) = ["<=", ">=", "<>", "<", ">", "="].iter().find_map(|o| text.strip_prefix(o).map(|r| (*o, r))).unwrap_or(("", &text));
        let what = |rest: &str| -> Out<Test> { Ok(match plain(rest)? { Some(n) => Test::Same(Value::Number(n)), None => wild(rest).map_or_else(|| Test::Same(Value::Text(rest.into())), Test::Like) }) };
        Ok(match op {
            "=" | "<>" => { let t = if rest.is_empty() { Test::Empty } else { what(rest)? }; if op == "=" { t } else { Test::Not(t.into()) } }
            "" => if rest.is_empty() { return Err(ODD) } else { what(rest)? },
            op => match plain(rest)? { Some(n) => Test::Side(match op { "<" => Op::Lt, ">" => Op::Gt, "<=" => Op::Le, _ => Op::Ge }, n), None => return Err(ODD) },
        })
    }
    pub fn takes(&self, v: &Value) -> bool {
        match self {
            Test::Empty => *v == Value::Blank,
            Test::Not(t) => !t.takes(v),
            Test::Like(bits) => matches!(v, Value::Text(t) if like(bits, t)),
            Test::Same(Value::Number(n)) => match v { Value::Number(m) => same(*n, *m), Value::Text(t) => t.trim().parse::<f64>().is_ok_and(|m| same(*n, m)), _ => false },
            Test::Same(Value::Text(a)) => matches!(v, Value::Text(b) if alike(a, b)),
            Test::Same(a) => a == v,
            Test::Side(op, n) => matches!(v, Value::Number(m) if match op { Op::Lt => m < n && !same(*m, *n), Op::Gt => m > n && !same(*m, *n), Op::Le => m <= n || same(*m, *n), _ => m >= n || same(*m, *n) }),
        }
    }
}

fn num(n: f64) -> Out<Item> { if n.is_finite() { Ok(Item::One(Value::Number(n))) } else { fault(Fault::Num) } }
fn truth(b: bool) -> Out<Item> { Ok(Item::One(Value::Bool(b))) }
fn words(t: impl AsRef<str>) -> Out<Item> { if t.as_ref().encode_utf16().count() > 32767 { fault(Fault::Value) } else { Ok(Item::One(Value::Text(t.as_ref().into()))) } }
/// Excel counts some signs as two letters: with one of those, positions are not sure.
fn letters(text: &str) -> Out<Vec<char>> { if text.chars().any(|c| c as u32 > 0xffff) { Err(ODD) } else { Ok(text.chars().collect()) } }
/// Without the decimals after so many, or with the last one up if there were more.
fn cut(n: f64, places: i32, up: bool) -> Out<f64> {
    let (all, at) = digits(n);
    if places.abs() > 300 { return Err(ODD); }
    let keep = (at + places).max(0) as usize;
    let low: String = all.iter().take(keep).map(|d| (b'0' + d) as char).collect();
    let low: f64 = if keep >= all.len() { n.abs() } else { format!("0{low}e{}", -places).parse().unwrap_or(0.0) };
    let out = if up && keep < all.len() { round(low + 10f64.powi(-places), places) } else { low }.copysign(n);
    // A number that carries dust after its fifteen digits, as 0.7 + 0.1, may fall to one side or to the other.
    let scaled = n.abs() * 10f64.powi(places);
    let other = if up { scaled.ceil() } else { scaled.trunc() } / 10f64.powi(places);
    if round(n, 15 - at) != n && !same(other, out.abs()) { Err(ODD) } else { Ok(out) }
}
fn count(n: f64) -> Out<usize> { if n < 0.0 { fault(Fault::Value) } else { Ok(n.trunc().min(1e9) as usize) } }

impl<C: Cells> Eval<'_, C> {
    fn day(&self, n: f64) -> Out<(i64, i64, i64)> {
        let n = if self.old { n + 1462.0 } else { n };
        // Before March of 1900 Excel counts a day there never was.
        if n < 0.0 || n >= LAST { fault(Fault::Num) } else if n < 61.0 { Err(ODD) } else { Ok(date(n.floor() as i64)) }
    }
    fn dated(&self, y: i64, m: i64, d: i64) -> Out<f64> {
        let n = serial(y, m, d);
        if n >= LAST as i64 { return fault(Fault::Num); }
        if n < 61 { return Err(ODD); }
        Ok((if self.old { n - 1462 } else { n }) as f64)
    }
    /// The numbers of some values, as SUM takes them: in a range, only what is a number.
    fn numbers(&self, all: &[Expr]) -> Out<Vec<f64>> {
        let mut out = vec![];
        for e in all {
            match self.item(e)? {
                Item::Area(s, r) => { let mut n = 0; self.cells.each(s, r, &mut |_, _, v| { n += 1; match v { Value::Number(n) => out.push(*n), Value::Fault(f) => return fault(*f), _ => {} } Ok(()) })?; self.spend(n)?; }
                Item::List(l) => for v in l.iter().flatten() { match v { Value::Number(n) => out.push(*n), Value::Fault(f) => return fault(*f), _ => {} } },
                Item::One(v) => out.push(number_of(&v)?),
                Item::Missing => out.push(0.0),
            }
        }
        Ok(out)
    }
    fn area(&self, e: &Expr) -> Out<(usize, Rect)> { if let Item::Area(s, r) = self.item(e)? { Ok((s, r)) } else { Err(ODD) } }
    fn criterion(&self, e: &Expr) -> Out<Test> { let loose = Eval { cells: self.cells, at: self.at, old: self.old, arrays: false, loose: true, left: self.left }; Test::new(&loose.scalar(e)?) }
    /// Calls `see` with the cells of `sum` in the places where every range passes its condition.
    fn where_all(&self, sum: (usize, Rect), tests: &[((usize, Rect), Test)], see: &mut dyn FnMut(&Value) -> Out<()>) -> Out<()> {
        if tests.iter().any(|((_, r), _)| r.tall() != sum.1.tall() || r.wide() != sum.1.wide()) { return fault(Fault::Value); }
        let mut looked = 0;
        self.cells.each(sum.0, sum.1, &mut |row, col, v| {
            looked += 1;
            for ((s, r), test) in tests { looked += 1; if !test.takes(&self.cells.at(*s, r.top + row - sum.1.top, r.left + col - sum.1.left)) { return Ok(()); } }
            see(v)
        })?;
        self.spend(looked * 4)
    }
    fn tests(&self, all: &[Expr]) -> Out<Vec<((usize, Rect), Test)>> { all.chunks(2).map(|p| match p { [r, t] => Ok((self.area(r)?, self.criterion(t)?)), _ => Err(ODD) }).collect() }
    /// How many places pass every condition. An empty one may pass too.
    fn passing(&self, tests: &[((usize, Rect), Test)]) -> Out<f64> {
        let Some(first) = tests.iter().position(|t| !t.1.takes(&Value::Blank)) else {
            let ((sheet, r), _) = &tests[0];
            if tests.len() > 1 {
                if r.tall() * r.wide() > 200_000 { return Err(ODD); }
                self.spend((r.tall() * r.wide() * tests.len()) as u64)?;
                if tests.iter().any(|((_, o), _)| o.tall() != r.tall() || o.wide() != r.wide()) { return fault(Fault::Value); }
                return Ok((0..r.tall()).flat_map(|a| (0..r.wide()).map(move |b| (a, b))).filter(|(a, b)| tests.iter().all(|((s, r), t)| t.takes(&self.cells.at(*s, r.top + a, r.left + b)))).count() as f64);
            }
            let (mut out, mut looked) = ((r.tall() * r.wide()) as f64, 0);
            self.cells.each(*sheet, *r, &mut |_, _, v| { looked += 1; if !tests[0].1.takes(v) { out -= 1.0; } Ok(()) })?;
            self.spend(looked)?;
            return Ok(out);
        };
        let mut out = 0.0;
        self.where_all(tests[first].0, tests, &mut |_| { out += 1.0; Ok(()) })?;
        Ok(out)
    }
    /// The values of a row or a column to look in, up to where there is something.
    fn line(&self, item: Item) -> Out<Vec<Value>> {
        let item = if let Item::Area(s, r) = item { let (tall, wide) = self.cells.used(s); Item::Area(s, Rect { bottom: r.bottom.min(tall.max(r.top + 1) - 1), right: r.right.min(wide.max(r.left + 1) - 1), ..r }) } else { item };
        let l = self.list(item)?;
        if l.len() > 1 && l[0].len() > 1 { return Err(ODD); }
        Ok(l.iter().flatten().cloned().collect())
    }
    /// Where `what` is, as MATCH counts it from 0: the same, or the last that is not over it in a list in order.
    fn seek(&self, what: &Value, line: &[Value], way: i32) -> Out<Option<usize>> {
        if let Value::Fault(f) = what { return fault(*f); }
        let what = if *what == Value::Blank { Value::Number(0.0) } else { what.clone() };
        let kin = |v: &Value| std::mem::discriminant(v) == std::mem::discriminant(&what);
        if way == 0 {
            if let Value::Text(t) = &what && let Some(bits) = wild(t) { return Ok(line.iter().position(|v| matches!(v, Value::Text(t) if like(&bits, t)))); }
            for (at, v) in line.iter().enumerate() { if kin(v) && equal(v, &what)? { return Ok(Some(at)); } }
            return Ok(None);
        }
        // Excel looks by halves: in a list out of order it finds one or another, and here it is not said.
        let (mut found, mut last) = (None, None::<&Value>);
        for (at, v) in line.iter().enumerate().filter(|(_, v)| kin(v)) {
            if let Some(l) = last { let o = order(l, v)?; if o == if way > 0 { Ordering::Greater } else { Ordering::Less } { return Err(ODD); } }
            last = Some(v);
            let o = order(v, &what)?;
            if o == Ordering::Equal && way < 0 && found.is_some_and(|f: usize| order(&line[f], &what).is_ok_and(|o| o == Ordering::Equal)) { continue; }
            if o == Ordering::Equal || o == if way > 0 { Ordering::Less } else { Ordering::Greater } { found = Some(at); }
        }
        Ok(found)
    }

    pub fn call(&self, name: &str, all: &[Expr]) -> Out<Item> {
        // The value a function takes when it is not given, or is left empty.
        let known = super::names::english(name).ok_or(ODD)?;
        if all.len() < known.least || all.len() > known.most { return Err(ODD); }
        if self.arrays && alone(name) {
            let refs: Vec<&Expr> = all.iter().collect();
            let single = Eval { cells: self.cells, at: self.at, old: self.old, arrays: false, loose: self.loose, left: self.left };
            // IF and IFERROR only look at the side they take, but here every side has its values.
            if name == "IFERROR" { let (a, b) = (self.list(self.item(&all[0])?)?, self.scalar(&all[1])?); return Ok(Item::List(a.iter().map(|r| r.iter().map(|v| if matches!(v, Value::Fault(_)) { b.clone() } else { v.clone() }).collect()).collect::<Vec<Vec<_>>>().into())); }
            return self.over(&refs, |v| { if name != "ISERROR" && name != "ISNA" && name != "IF" && let Some(Value::Fault(f)) = v.iter().find(|v| matches!(v, Value::Fault(_))) { return fault(*f); } let all: Vec<Expr> = v.iter().map(|v| Expr::One(v.clone())).collect(); single.scalar(&Expr::Call(name.into(), all)) });
        }
        let given = |at: usize| all.get(at).filter(|e| !matches!(e, Expr::Missing));
        let or = |at: usize, other: f64| given(at).map_or(Ok(other), |e| self.num(e));
        let n = |at: usize| self.num(&all[at]);
        let kind = |at: usize| match self.scalar(&all[at]) { Err(Stop::Fault(f)) => Ok(Value::Fault(f)), other => other };
        match name {
            "SUM" => num(self.numbers(all)?.iter().sum()),
            "PRODUCT" => { let v = self.numbers(all)?; num(if v.is_empty() { 0.0 } else { v.iter().product() }) }
            "SUMSQ" => num(self.numbers(all)?.iter().map(|n| n * n).sum()),
            "AVERAGE" => { let v = self.numbers(all)?; if v.is_empty() { return fault(Fault::Div); } num(v.iter().sum::<f64>() / v.len() as f64) }
            "MIN" => { let v = self.numbers(all)?; num(if v.is_empty() { 0.0 } else { v.into_iter().fold(f64::INFINITY, f64::min) }) }
            "MAX" => { let v = self.numbers(all)?; num(if v.is_empty() { 0.0 } else { v.into_iter().fold(f64::NEG_INFINITY, f64::max) }) }
            "COUNT" | "COUNTA" => {
                let mut out = 0;
                let takes = |v: &Value| if name == "COUNT" { matches!(v, Value::Number(_)) } else { *v != Value::Blank };
                for e in all {
                    match self.item(e) {
                        Ok(Item::Area(s, r)) => { let mut n = 0; self.cells.each(s, r, &mut |_, _, v| { n += 1; if *v == Value::Fault(Fault::Odd) { return Err(ODD); } out += usize::from(takes(v)); Ok(()) })?; self.spend(n)?; }
                        Ok(Item::List(l)) => out += l.iter().flatten().filter(|v| takes(v)).count(),
                        Ok(Item::One(Value::Text(_) | Value::Bool(_))) if name == "COUNT" => return Err(ODD),
                        Ok(Item::One(v)) => out += usize::from(takes(&v)),
                        Ok(Item::Missing) => out += 1,
                        Err(Stop::Fault(_)) => out += usize::from(name == "COUNTA"),
                        Err(e) => return Err(e),
                    }
                }
                num(out as f64)
            }
            "COUNTBLANK" => { let (s, r) = self.area(&all[0])?; let (mut full, mut n) = (0, 0); self.cells.each(s, r, &mut |_, _, v| { n += 1; full += usize::from(!matches!(v, Value::Blank) && !matches!(v, Value::Text(t) if t.is_empty())); Ok(()) })?; self.spend(n)?; num((r.tall() * r.wide() - full) as f64) }
            "COUNTIF" | "COUNTIFS" => num(self.passing(&self.tests(all)?)?),
            "SUMIF" | "AVERAGEIF" => {
                let test = [(self.area(&all[0])?, self.criterion(&all[1])?)];
                // The range to add begins where it says and is as big as the other.
                let (s, r) = given(2).map_or(Ok(test[0].0), |e| self.area(e))?;
                let o = test[0].0.1;
                let (mut sum, mut many) = (0.0, 0);
                self.where_all((s, Rect { bottom: r.top + o.tall() - 1, right: r.left + o.wide() - 1, ..r }), &test, &mut |v| { match v { Value::Number(n) => { sum += n; many += 1; } Value::Fault(f) => return fault(*f), _ => {} } Ok(()) })?;
                if name == "SUMIF" { num(sum) } else if many == 0 { fault(Fault::Div) } else { num(sum / f64::from(many)) }
            }
            "SUMIFS" | "AVERAGEIFS" | "MAXIFS" | "MINIFS" => {
                let mut v = vec![];
                self.where_all(self.area(&all[0])?, &self.tests(&all[1..])?, &mut |c| { match c { Value::Number(n) => v.push(*n), Value::Fault(f) => return fault(*f), _ => {} } Ok(()) })?;
                match name { "SUMIFS" => num(v.iter().sum()), "AVERAGEIFS" => if v.is_empty() { fault(Fault::Div) } else { num(v.iter().sum::<f64>() / v.len() as f64) }, _ if v.is_empty() => num(0.0), "MAXIFS" => num(v.into_iter().fold(f64::NEG_INFINITY, f64::max)), _ => num(v.into_iter().fold(f64::INFINITY, f64::min)) }
            }
            "SUMPRODUCT" => {
                let inner = Eval { cells: self.cells, at: self.at, old: self.old, arrays: true, loose: self.loose, left: self.left };
                let lists: Vec<_> = all.iter().map(|e| inner.list(inner.item(e)?)).collect::<Out<_>>()?;
                let (tall, wide) = (lists[0].len(), lists[0][0].len());
                if lists.iter().any(|l| l.len() != tall || l[0].len() != wide) { return fault(Fault::Value); }
                let mut sum = 0.0;
                for r in 0..tall { for c in 0..wide { let mut one = 1.0; for l in &lists { match &l[r][c] { Value::Number(n) => one *= n, Value::Fault(f) => return fault(*f), _ => one = 0.0 } } sum += one; } }
                num(sum)
            }
            "SUBTOTAL" => {
                let what = n(0)? as i32;
                for e in &all[1..] { let (s, r) = self.area(e)?; if !self.cells.open(s, r) { return Err(ODD); } }
                self.call(match what % 100 { 1 => "AVERAGE", 2 => "COUNT", 3 => "COUNTA", 4 => "MAX", 5 => "MIN", 6 => "PRODUCT", 7 => "STDEV", 8 => "STDEVP", 9 => "SUM", 10 => "VAR", 11 => "VARP", _ => return fault(Fault::Value) }, &all[1..])
            }
            "ROUND" => num(round(n(0)?, n(1)? as i32)),
            "ROUNDUP" | "ROUNDDOWN" | "TRUNC" => cut(n(0)?, or(1, 0.0)? as i32, name == "ROUNDUP").and_then(num),
            "INT" => num(n(0)?.floor()),
            "ABS" => num(n(0)?.abs()), "SIGN" => { let v = n(0)?; num(if v == 0.0 { 0.0 } else { v.signum() }) }
            "SQRT" => { let v = n(0)?; if v < 0.0 { fault(Fault::Num) } else { num(v.sqrt()) } }
            "POWER" => num(power(n(0)?, n(1)?)?),
            "EXP" => num(n(0)?.exp()), "PI" => num(std::f64::consts::PI),
            "LN" | "LOG10" | "LOG" => { let v = n(0)?; if v <= 0.0 { return fault(Fault::Num); } if name == "LN" { return num(v.ln()); } let base = if name == "LOG" { or(1, 10.0)? } else { 10.0 }; if base == 10.0 { return num(v.log10()); } if base <= 0.0 { return fault(Fault::Num); } if base == 1.0 { return fault(Fault::Div); } num(v.ln() / base.ln()) }
            "SIN" => num(n(0)?.sin()), "COS" => num(n(0)?.cos()), "TAN" => num(n(0)?.tan()), "ATAN" => num(n(0)?.atan()), "RADIANS" => num(n(0)?.to_radians()), "DEGREES" => num(n(0)?.to_degrees()),
            "MOD" => { let (a, b) = (n(0)?, n(1)?); if b == 0.0 { return fault(Fault::Div); } if (a / b).abs() > 1e12 { return Err(ODD); } num(a - b * (a / b).floor()) }
            "QUOTIENT" => { let (a, b) = (n(0)?, n(1)?); if b == 0.0 { return fault(Fault::Div); } num((a / b).trunc()) }
            "CEILING" | "FLOOR" => { let (v, step) = (n(0)?, n(1)?); if v == 0.0 { return num(0.0); } if step == 0.0 { return if name == "FLOOR" { fault(Fault::Div) } else { num(0.0) }; } if v > 0.0 && step < 0.0 { return fault(Fault::Num); } let q = v / step; let near = q.round(); let q = if (q - near).abs() < 1e-12 * q.abs() { near } else if name == "CEILING" { q.ceil() } else { q.floor() }; num(round(q * step, 12)) }
            "MROUND" => { let (v, step) = (n(0)?, n(1)?); if v == 0.0 || step == 0.0 { return num(0.0); } if (v < 0.0) != (step < 0.0) { return fault(Fault::Num); } num(round(round(v / step, 0) * step, 12)) }
            "EVEN" | "ODD" => { let v = n(0)?; let up = v.abs().ceil(); let odd = up % 2.0 == 1.0; num(if odd == (name == "ODD") { up } else { up + 1.0 }.copysign(v)) }
            "ISEVEN" | "ISODD" => truth((n(0)?.trunc().abs() % 2.0 == 1.0) == (name == "ISODD")),
            "MEDIAN" | "STDEV" | "STDEV.S" | "STDEVP" | "STDEV.P" | "VAR" | "VAR.S" | "VARP" | "VAR.P" | "MODE" | "MODE.SNGL" | "GEOMEAN" => {
                let mut v = self.numbers(all)?;
                let many = v.len() as f64;
                if name == "MEDIAN" { if v.is_empty() { return fault(Fault::Num); } v.sort_by(f64::total_cmp); let half = v.len() / 2; return num(if v.len().is_multiple_of(2) { (v[half - 1] + v[half]) / 2.0 } else { v[half] }); }
                if name == "GEOMEAN" { if v.is_empty() || v.iter().any(|n| *n <= 0.0) { return fault(Fault::Num); } return num((v.iter().map(|n| n.ln()).sum::<f64>() / many).exp()); }
                // Of two as common, not every program takes the same one.
                if name.starts_with("MODE") { let mut seen = std::collections::HashMap::new(); for n in &v { *seen.entry(n.to_bits()).or_insert(0) += 1; } let most = seen.values().copied().max().unwrap_or(0); if most < 2 { return fault(Fault::Na); } let mut all = seen.iter().filter(|s| *s.1 == most); let one = all.next().map(|s| f64::from_bits(*s.0)); return if all.next().is_some() { Err(ODD) } else { one.map_or_else(|| fault(Fault::Na), num) }; }
                let whole = name.ends_with('P');
                if many < if whole { 1.0 } else { 2.0 } { return fault(Fault::Div); }
                let mean = v.iter().sum::<f64>() / many;
                let var = v.iter().map(|n| (n - mean).powi(2)).sum::<f64>() / if whole { many } else { many - 1.0 };
                num(if name.starts_with("ST") { var.sqrt() } else { var })
            }
            "LARGE" | "SMALL" => { let mut v = self.numbers(&all[..1])?; let k = n(1)?.ceil(); if k < 1.0 || k > v.len() as f64 { return fault(Fault::Num); } v.sort_by(f64::total_cmp); let k = k as usize; num(if name == "SMALL" { v[k - 1] } else { v[v.len() - k] }) }
            "PERCENTILE" | "PERCENTILE.INC" | "QUARTILE" | "QUARTILE.INC" => { let mut v = self.numbers(&all[..1])?; let k = n(1)?; let k = if name.starts_with('Q') { k.trunc() / 4.0 } else { k }; if v.is_empty() || !(0.0..=1.0).contains(&k) { return fault(Fault::Num); } v.sort_by(f64::total_cmp); let at = k * (v.len() - 1) as f64; let low = at.floor() as usize; num(v[low] + (at - low as f64) * (v[(low + 1).min(v.len() - 1)] - v[low])) }
            "RANK" | "RANK.EQ" => { let (v, all_of) = (n(0)?, self.numbers(&all[1..2])?); let up = or(2, 0.0)? != 0.0; if !all_of.iter().any(|o| same(*o, v)) { return fault(Fault::Na); } num(1.0 + all_of.iter().filter(|o| !same(**o, v) && (**o < v) == up).count() as f64) }

            "TRUE" => truth(true), "FALSE" => truth(false), "NA" => fault(Fault::Na),
            "IF" => { if self.arrays { return Err(ODD); } if self.yes(&all[0])? { if matches!(all[1], Expr::Missing) { num(0.0) } else { self.item(&all[1]) } } else { match all.get(2) { None => truth(false), Some(Expr::Missing) => num(0.0), Some(e) => self.item(e) } } }
            "IFS" => { for p in all.chunks(2) { if self.yes(&p[0])? { return self.item(p.get(1).ok_or(ODD)?); } } fault(Fault::Na) }
            "SWITCH" => { let v = self.scalar(&all[0])?; let pairs = &all[1..]; for p in pairs.chunks(2) { if let [k, out] = p { if equal(&v, &self.scalar(k)?)? { return self.item(out); } } else { return self.item(&p[0]); } } fault(Fault::Na) }
            "CHOOSE" => { let at = n(0)?.trunc(); if at < 1.0 || at >= all.len() as f64 { return fault(Fault::Value); } self.item(&all[at as usize]) }
            "IFERROR" | "IFNA" => match self.item(&all[0]).and_then(|i| self.single(i)) { Err(Stop::Fault(f)) | Ok(Value::Fault(f)) if f != Fault::Odd && (name == "IFERROR" || f == Fault::Na) => match self.item(&all[1])? { Item::Missing => num(0.0), i => Ok(i) }, Ok(v) => Ok(Item::One(v)), Err(e) => Err(e) },
            "AND" | "OR" | "XOR" => {
                let mut v = vec![];
                for e in all { match self.item(e)? { Item::Area(s, r) => self.cells.each(s, r, &mut |_, _, c| { match c { Value::Text(_) | Value::Blank => {} c => v.push(bool_of(c)?) } Ok(()) })?, Item::List(l) => for c in l.iter().flatten() { match c { Value::Text(_) | Value::Blank => {} c => v.push(bool_of(c)?) } }, i => v.push(bool_of(&self.single(i)?)?) } }
                if v.is_empty() { return fault(Fault::Value); }
                truth(match name { "AND" => v.iter().all(|b| *b), "OR" => v.iter().any(|b| *b), _ => v.iter().filter(|b| **b).count() % 2 == 1 })
            }
            "NOT" => truth(!self.yes(&all[0])?),
            "ISBLANK" => truth(kind(0)? == Value::Blank), "ISNUMBER" => truth(matches!(kind(0)?, Value::Number(_))), "ISTEXT" => truth(matches!(kind(0)?, Value::Text(_))), "ISNONTEXT" => truth(!matches!(kind(0)?, Value::Text(_))), "ISLOGICAL" => truth(matches!(kind(0)?, Value::Bool(_))),
            "ISERROR" => truth(matches!(kind(0)?, Value::Fault(_))), "ISNA" => truth(kind(0)? == Value::Fault(Fault::Na)), "ISERR" => truth(matches!(kind(0)?, Value::Fault(f) if f != Fault::Na)),
            "N" => match self.scalar(&all[0])? { Value::Number(v) => num(v), Value::Bool(b) => num(f64::from(u8::from(b))), Value::Fault(f) => fault(f), _ => num(0.0) },
            "T" => match self.scalar(&all[0])? { Value::Text(t) => words(t), Value::Fault(f) => fault(f), _ => words("") },

            "ROWS" => { let i = self.item(&all[0])?; num(match i { Item::Area(_, r) => r.tall(), Item::List(l) => l.len(), _ => return Err(ODD) } as f64) }
            "COLUMNS" => { let i = self.item(&all[0])?; num(match i { Item::Area(_, r) => r.wide(), Item::List(l) => l[0].len(), _ => return Err(ODD) } as f64) }
            "ROW" | "COLUMN" => { let (row, col) = match given(0) { None => (self.at.1, self.at.2), Some(e) => { let r = self.area(e)?.1; if !r.single() { return Err(ODD); } (r.top, r.left) } }; num(if name == "ROW" { row } else { col } as f64 + 1.0) }
            "INDEX" => {
                let item = self.item(&all[0])?;
                let (tall, wide) = match &item { Item::Area(_, r) => (r.tall(), r.wide()), Item::List(l) => (l.len(), l[0].len()), _ => return Err(ODD) };
                let (a, b) = (count(or(1, 0.0)?)?, given(2).map(|e| self.num(e)).transpose()?.map(count).transpose()?);
                if all.len() > 3 { return Err(ODD); }
                let (row, col) = match b { Some(b) => (a, b), None if tall == 1 => (1, a), None if wide == 1 => (a, 1), None => return if a == 0 { Err(ODD) } else { fault(Fault::Ref) } };
                if row > tall || col > wide { return fault(Fault::Ref); }
                match item {
                    Item::Area(s, r) => Ok(Item::Area(s, Rect { top: if row == 0 { r.top } else { r.top + row - 1 }, bottom: if row == 0 { r.bottom } else { r.top + row - 1 }, left: if col == 0 { r.left } else { r.left + col - 1 }, right: if col == 0 { r.right } else { r.left + col - 1 } })),
                    Item::List(l) if row > 0 && col > 0 => Ok(Item::One(l[row - 1][col - 1].clone())),
                    _ => Err(ODD),
                }
            }
            "MATCH" => { let v = self.scalar(&all[0])?; let way = or(2, 1.0)?; let line = self.line(self.item(&all[1])?)?; self.seek(&v, &line, if way > 0.0 { 1 } else if way < 0.0 { -1 } else { 0 })?.map_or_else(|| fault(Fault::Na), |at| num(at as f64 + 1.0)) }
            "VLOOKUP" | "HLOOKUP" => {
                let v = self.scalar(&all[0])?;
                let (s, r) = self.area(&all[1])?;
                let at = n(2)?.trunc();
                let down = name == "VLOOKUP";
                if at < 1.0 { return fault(Fault::Value); }
                let near = match all.get(3) { None => true, Some(Expr::Missing) => false, Some(e) => self.yes(e)? };
                let line = self.line(Item::Area(s, if down { Rect { right: r.left, ..r } } else { Rect { bottom: r.top, ..r } }))?;
                if at > if down { r.wide() } else { r.tall() } as f64 { return fault(Fault::Ref); }
                let Some(found) = self.seek(&v, &line, i32::from(near))? else { return fault(Fault::Na) };
                let (row, col) = if down { (r.top + found, r.left + at as usize - 1) } else { (r.top + at as usize - 1, r.left + found) };
                Ok(Item::Area(s, Rect::one(row, col)))
            }
            "XLOOKUP" => {
                let v = self.scalar(&all[0])?;
                if or(4, 0.0)? != 0.0 || or(5, 1.0)? != 1.0 { return Err(ODD); }
                // Here a «*» is only a «*».
                if matches!(&v, Value::Text(t) if t.contains(['*', '?', '~'])) { return Err(ODD); }
                let ((a, from), (b, to)) = (self.area(&all[1])?, self.area(&all[2])?);
                let down = from.wide() == 1;
                if !down && from.tall() > 1 || down && to.wide() != 1 || !down && to.tall() != 1 { return Err(ODD); }
                if from.tall() != to.tall() || from.wide() != to.wide() { return fault(Fault::Value); }
                match self.seek(&v, &self.line(Item::Area(a, from))?, 0)? { Some(at) => Ok(Item::Area(b, if down { Rect::one(to.top + at, to.left) } else { Rect::one(to.top, to.left + at) })), None => given(3).map_or_else(|| fault(Fault::Na), |e| self.item(e)) }
            }
            "LOOKUP" => {
                let inner = Eval { cells: self.cells, at: self.at, old: self.old, arrays: true, loose: self.loose, left: self.left };
                let v = self.scalar(&all[0])?;
                let line = inner.line(inner.item(&all[1])?)?;
                let Some(at) = self.seek(&v, &line, 1)? else { return fault(Fault::Na) };
                let out = match given(2) { Some(e) => inner.line(inner.item(e)?)?, None => line };
                Ok(Item::One(out.get(at).cloned().unwrap_or_default()))
            }

            "CONCATENATE" | "CONCAT" => {
                let mut out = String::new();
                for e in all { match self.item(e)? { Item::Area(s, r) if name == "CONCAT" => self.cells.each(s, r, &mut |_, _, v| { out.push_str(&text_of(v, self.loose)?); Ok(()) })?, i => out.push_str(&text_of(&self.single(i)?, self.loose)?) } }
                words(out)
            }
            "TEXTJOIN" => {
                let (sign, skip) = (self.text(&all[0])?, self.yes(&all[1])?);
                let mut out = vec![];
                for e in &all[2..] { for v in self.list(self.item(e)?)?.iter().flatten() { let t = text_of(v, self.loose)?; if !skip || !t.is_empty() { out.push(t); } } }
                words(out.join(&sign))
            }
            "LEN" => num(self.text(&all[0])?.encode_utf16().count() as f64),
            "LEFT" | "RIGHT" => { let t = letters(&self.text(&all[0])?)?; let many = count(or(1, 1.0)?)?.min(t.len()); words(if name == "LEFT" { &t[..many] } else { &t[t.len() - many..] }.iter().collect::<String>()) }
            "MID" => { let t = letters(&self.text(&all[0])?)?; let (from, many) = (n(1)?.trunc(), count(n(2)?)?); if from < 1.0 { return fault(Fault::Value); } words(t.iter().skip(from as usize - 1).take(many).collect::<String>()) }
            "TRIM" => words(self.text(&all[0])?.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")),
            "UPPER" => words(self.text(&all[0])?.to_uppercase()), "LOWER" => words(self.text(&all[0])?.to_lowercase()),
            "EXACT" => truth(self.text(&all[0])? == self.text(&all[1])?),
            "REPT" => { let (t, many) = (self.text(&all[0])?, count(n(1)?)?); if t.len().saturating_mul(many) > 200_000 { return fault(Fault::Value); } words(t.repeat(many)) }
            "SUBSTITUTE" => {
                let (t, from, to) = (self.text(&all[0])?, self.text(&all[1])?, self.text(&all[2])?);
                if from.is_empty() { return words(t); }
                let Some(which) = given(3) else { return words(t.replace(&*from, &to)) };
                let which = self.num(which)?.trunc();
                if which < 1.0 { return fault(Fault::Value); }
                words(match t.match_indices(&*from).nth(which as usize - 1) { Some((at, _)) => format!("{}{to}{}", &t[..at], &t[at + from.len()..]), None => t.to_string() })
            }
            "REPLACE" => { let t = letters(&self.text(&all[0])?)?; let (from, many) = (n(1)?.trunc(), count(n(2)?)?); if from < 1.0 { return fault(Fault::Value); } let from = (from as usize - 1).min(t.len()); words(t[..from].iter().collect::<String>() + &self.text(&all[3])? + &t[(from + many).min(t.len())..].iter().collect::<String>()) }
            "FIND" | "SEARCH" => {
                let (what, inside) = (self.text(&all[0])?, self.text(&all[1])?);
                let small = |t: &str| if name == "SEARCH" { t.chars().flat_map(char::to_lowercase).collect() } else { t.to_owned() };
                if name == "SEARCH" && what.contains(['*', '?', '~']) { return Err(ODD); }
                let (what, inside) = (letters(&small(&what))?, letters(&small(&inside))?);
                let from = or(2, 1.0)?.trunc();
                if from < 1.0 || from > inside.len() as f64 + 1.0 { return fault(Fault::Value); }
                let from = from as usize - 1;
                (from..=inside.len()).find(|at| inside[*at..].starts_with(&what)).map_or_else(|| fault(Fault::Value), |at| num(at as f64 + 1.0))
            }
            "VALUE" => num(n(0)?),
            // Only the zeros mean the same everywhere: the rest of a format is written in the language of the computer.
            "TEXT" => { let (v, f) = (n(0)?, self.text(&all[1])?); if f.is_empty() || !f.bytes().all(|b| b == b'0') || v < 0.0 || v > 1e14 { return Err(ODD); } words(format!("{:0wide$}", round(v, 0) as u64, wide = f.len())) }

            "DATE" => { let (y, m, d) = (n(0)?.trunc() as i64, n(1)?.trunc() as i64, n(2)?.trunc() as i64); if !(0..=9999).contains(&y) || m.abs() > 100_000 || d.abs() > 10_000_000 { return fault(Fault::Num); } num(self.dated(if y < 1900 { y + 1900 } else { y }, m, d)?) }
            "YEAR" => num(self.day(n(0)?)?.0 as f64), "MONTH" => num(self.day(n(0)?)?.1 as f64), "DAY" => num(self.day(n(0)?)?.2 as f64),
            "HOUR" | "MINUTE" | "SECOND" => { let v = n(0)?; if v < 0.0 { return fault(Fault::Num); } let s = (v.fract() * 86400.0).round() as i64 % 86400; num(match name { "HOUR" => s / 3600, "MINUTE" => s / 60 % 60, _ => s % 60 } as f64) }
            "TIME" => { let s = n(0)?.trunc() * 3600.0 + n(1)?.trunc() * 60.0 + n(2)?.trunc(); if s < 0.0 { return fault(Fault::Num); } num(s % 86400.0 / 86400.0) }
            "DAYS" => num(n(0)?.trunc() - n(1)?.trunc()),
            "EDATE" | "EOMONTH" => {
                let ((y, m, d), more) = (self.day(n(0)?)?, n(1)?.trunc() as i64);
                if more.abs() > 200_000 { return fault(Fault::Num); }
                let last = serial(y, m + more + 1, 1) - serial(y, m + more, 1);
                num(self.dated(y, m + more, if name == "EDATE" { d.min(last) } else { last })?)
            }
            "WEEKDAY" => { let v = n(0)?; self.day(v)?; let day = v.floor() as i64 + if self.old { 1462 } else { 0 } - 1; num(match or(1, 1.0)? as i64 { 1 => day.rem_euclid(7) + 1, 2 => (day - 1).rem_euclid(7) + 1, 3 => (day - 1).rem_euclid(7), t @ 11..=17 => (day - (t - 10)).rem_euclid(7) + 1, _ => return fault(Fault::Num) } as f64) }
            "ISOWEEKNUM" => { let v = n(0)?; self.day(v)?; let day = v.floor() as i64 + if self.old { 1462 } else { 0 }; let thursday = day - (day - 2).rem_euclid(7) + 3; num(((thursday - serial(date(thursday).0, 1, 1)) / 7 + 1) as f64) }
            "DATEDIF" => {
                let ((a, b), what) = ((n(0)?, n(1)?), self.text(&all[2])?.to_uppercase());
                if a > b { return fault(Fault::Num); }
                let ((y, m, d), (y2, m2, d2)) = (self.day(a)?, self.day(b)?);
                let months = (y2 - y) * 12 + m2 - m - i64::from(d2 < d);
                num(match what.as_str() { "D" => b.floor() - a.floor(), "M" => months as f64, "Y" => (months / 12) as f64, "YM" => (months % 12) as f64, _ => return Err(ODD) })
            }
            "NETWORKDAYS" | "WORKDAY" => {
                let off: Vec<i64> = given(2).map_or(Ok(vec![]), |e| self.numbers(std::slice::from_ref(e)))?.iter().map(|n| n.floor() as i64).collect();
                let (from, much) = (n(0)?, n(1)?);
                self.day(from)?;
                let works = |day: i64| (day + if self.old { 1462 } else { 0 } - 2).rem_euclid(7) < 5 && !off.contains(&day);
                let from = from.floor() as i64;
                if name == "NETWORKDAYS" { self.day(much)?; let to = much.floor() as i64; let (a, b) = (from.min(to), from.max(to)); self.spend((b - a) as u64)?; let many = (a..=b).filter(|d| works(*d)).count() as f64; return num(if to < from { -many } else { many }); }
                let (mut day, mut left, step) = (from, much.trunc().abs() as i64, if much < 0.0 { -1 } else { 1 });
                if left > 1_000_000 { return Err(ODD); }
                while left > 0 { day += step; if works(day) { left -= 1; } }
                self.day(day as f64)?;
                num(day as f64)
            }

            "PMT" | "PV" | "FV" | "NPER" | "IPMT" | "PPMT" => {
                let shift = usize::from(name.ends_with("PMT") && name.len() == 4);
                let (rate, a, b) = (n(0)?, n(1 + shift)?, or(2 + shift, 0.0)?);
                let (c, early) = (or(3 + shift, 0.0)?, f64::from(u8::from(or(4 + shift, 0.0)? != 0.0)));
                let grown = |t: f64| if rate == 0.0 { (1.0, t) } else { let g = (1.0 + rate).powf(t); (g, (1.0 + rate * early) * (g - 1.0) / rate) };
                let pay = |times: f64, now: f64, then: f64| { let (g, s) = grown(times); -(now * g + then) / s };
                num(match name {
                    "PMT" => { if a == 0.0 { return fault(Fault::Num); } pay(a, b, c) }
                    "FV" => { let (g, s) = grown(a); -(c * g + b * s) }
                    "PV" => { let (g, s) = grown(a); -(c + b * s) / g }
                    "NPER" => { if rate == 0.0 { if a == 0.0 { return fault(Fault::Num); } -(b + c) / a } else { let k = a * (1.0 + rate * early) / rate; let r = (k - c) / (b + k); if r <= 0.0 { return fault(Fault::Num); } r.ln() / (1.0 + rate).ln() } }
                    _ => {
                        let at = n(1)?;
                        if at < 1.0 || at >= a + 1.0 || early != 0.0 { return if early != 0.0 { Err(ODD) } else { fault(Fault::Num) }; }
                        let each = pay(a, b, c);
                        let (g, s) = grown(at - 1.0);
                        let interest = (b * g + each * s) * rate;
                        if name == "IPMT" { -interest } else { each + interest }
                    }
                })
            }
            "SLN" => { let life = n(2)?; if life == 0.0 { return fault(Fault::Div); } num((n(0)? - n(1)?) / life) }
            "NPV" => { let rate = n(0)?; if rate == -1.0 { return fault(Fault::Div); } num(self.numbers(&all[1..])?.iter().enumerate().map(|(i, v)| v / (1.0 + rate).powi(i as i32 + 1)).sum()) }
            "IRR" => {
                let v = self.numbers(&all[..1])?;
                if !v.iter().any(|n| *n > 0.0) || !v.iter().any(|n| *n < 0.0) { return fault(Fault::Num); }
                // Only with one change of sign there is one answer.
                let signs: Vec<bool> = v.iter().filter(|n| **n != 0.0).map(|n| *n > 0.0).collect();
                if signs.windows(2).filter(|w| w[0] != w[1]).count() != 1 { return Err(ODD); }
                let worth = |r: f64| v.iter().enumerate().map(|(i, n)| n / (1.0 + r).powi(i as i32)).sum::<f64>();
                let (mut low, mut high) = (-0.99, 10.0);
                if worth(low).signum() == worth(high).signum() { return Err(ODD); }
                for _ in 0..200 { let half = (low + high) / 2.0; if worth(half).signum() == worth(low).signum() { low = half; } else { high = half; } }
                num((low + high) / 2.0)
            }
            _ => Err(ODD),
        }
    }
}
