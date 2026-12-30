//! The pieces of a formula as the file keeps it: enough to move its references, to translate it and to work it out.
use super::{column, place};

pub(crate) const TALL: usize = 1_048_576;
pub(crate) const WIDE: usize = 16_384;

/// Some cells of a tab, counted from 0, with both ends inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Rect { pub top: usize, pub left: usize, pub bottom: usize, pub right: usize }
impl Rect {
    pub fn one(row: usize, col: usize) -> Rect { Rect { top: row, left: col, bottom: row, right: col } }
    /// «B2:D9» or «B7», as the parts of the file write it.
    pub fn of(text: &str) -> Option<Rect> {
        let (from, to) = text.split_once(':').unwrap_or((text, text));
        let ((a, b), (c, d)) = (place(from)?, place(to)?);
        let (top, bottom, left, right) = (a.unwrap_or(0), c.unwrap_or(TALL - 1), b.unwrap_or(0), d.unwrap_or(WIDE - 1));
        Some(Rect { top: top.min(bottom), left: left.min(right), bottom: top.max(bottom), right: left.max(right) })
    }
    pub fn holds(&self, row: usize, col: usize) -> bool { (self.top..=self.bottom).contains(&row) && (self.left..=self.right).contains(&col) }
    pub fn tall(&self) -> usize { self.bottom - self.top + 1 }
    pub fn wide(&self) -> usize { self.right - self.left + 1 }
    pub fn single(&self) -> bool { self.top == self.bottom && self.left == self.right }
    pub fn with(&self, o: Rect) -> Rect { Rect { top: self.top.min(o.top), left: self.left.min(o.left), bottom: self.bottom.max(o.bottom), right: self.right.max(o.right) } }
    pub fn name(&self) -> String { let from = super::cell(self.top, self.left); if self.single() { from } else { format!("{from}:{}", super::cell(self.bottom, self.right)) } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sort { Text, Quoted, Word, Number, Sign, Open, Close, Comma, Semi, Brace, Unbrace, Square, Bang, Colon, Fault, Space, Slash }
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Token<'a> { pub sort: Sort, pub text: &'a str }

/// As Excel writes them in Spanish, and as the file keeps them.
pub(crate) const FAULTS: [(&str, &str); 14] = [("#¡DIV/0!", "#DIV/0!"), ("#DIV/0!", "#DIV/0!"), ("#¡VALOR!", "#VALUE!"), ("#VALUE!", "#VALUE!"), ("#¡REF!", "#REF!"), ("#REF!", "#REF!"), ("#¿NOMBRE?", "#NAME?"), ("#NAME?", "#NAME?"),
    ("#¡NUM!", "#NUM!"), ("#NUM!", "#NUM!"), ("#N/D", "#N/A"), ("#N/A", "#N/A"), ("#¡NULO!", "#NULL!"), ("#NULL!", "#NULL!")];

/// The whole formula, without its «=». `None` when a quote is not closed or there is something no formula has.
pub(crate) fn tokens(text: &str) -> Option<Vec<Token<'_>>> {
    let (mut out, mut rest) = (vec![], text);
    while let Some(first) = rest.chars().next() {
        let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '$' | '?');
        let (sort, long) = match first {
            '"' => (Sort::Text, closed(rest, '"')?),
            '\'' => (Sort::Quoted, closed(rest, '\'')?),
            '[' => (Sort::Square, square(rest)?),
            '#' => match FAULTS.iter().find(|f| rest.get(..f.0.len()).is_some_and(|t| t.to_uppercase() == f.0)) { Some(f) => (Sort::Fault, f.0.len()), None => (Sort::Sign, 1) },
            '0'..='9' => (Sort::Number, number(rest)),
            '.' if rest[1..].starts_with(|c: char| c.is_ascii_digit()) => (Sort::Number, number(rest)),
            c if c.is_whitespace() => (Sort::Space, rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len())),
            c if c.is_alphabetic() || matches!(c, '_' | '$') => (Sort::Word, rest.find(|c| !word(c)).unwrap_or(rest.len())),
            '<' if rest.starts_with("<=") || rest.starts_with("<>") => (Sort::Sign, 2),
            '>' if rest.starts_with(">=") => (Sort::Sign, 2),
            '+' | '-' | '*' | '/' | '^' | '&' | '=' | '<' | '>' | '%' | '@' => (Sort::Sign, 1),
            '(' => (Sort::Open, 1), ')' => (Sort::Close, 1), ',' => (Sort::Comma, 1), ';' => (Sort::Semi, 1), '{' => (Sort::Brace, 1), '}' => (Sort::Unbrace, 1), '!' => (Sort::Bang, 1), ':' => (Sort::Colon, 1), '\\' => (Sort::Slash, 1),
            _ => return None,
        };
        out.push(Token { sort, text: &rest[..long] });
        rest = &rest[long..];
    }
    Some(out)
}
/// Up to the quote that closes: two together are one that is written.
fn closed(text: &str, quote: char) -> Option<usize> {
    let mut all = text.char_indices().skip(1).peekable();
    while let Some((at, c)) = all.next() { if c == quote { if all.peek().is_some_and(|n| n.1 == quote) { all.next(); } else { return Some(at + 1); } } }
    None
}
/// The brackets of a table or of another book, with the ones inside. A «'» frees the sign after it.
fn square(text: &str) -> Option<usize> {
    let (mut deep, mut all) = (0, text.char_indices());
    while let Some((at, c)) = all.next() { match c { '\'' => { all.next(); } '[' => deep += 1, ']' => { deep -= 1; if deep == 0 { return Some(at + 1); } } _ => {} } }
    None
}
fn number(text: &str) -> usize {
    let b = text.as_bytes();
    let digits = |mut at: usize| { while b.get(at).is_some_and(u8::is_ascii_digit) { at += 1; } at };
    let mut at = digits(0);
    if b.get(at) == Some(&b'.') { at = digits(at + 1); }
    if matches!(b.get(at), Some(b'e' | b'E')) { let sign = at + 1 + usize::from(matches!(b.get(at + 1), Some(b'+' | b'-'))); let end = digits(sign); if end > sign { at = end; } }
    at
}

/// One end of a reference: the row and the column, each with whether it is fixed with a «$».
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Corner { pub row: Option<(usize, bool)>, pub col: Option<(usize, bool)> }
pub(crate) fn corner(text: &str) -> Option<Corner> {
    let (col_fixed, rest) = match text.strip_prefix('$') { Some(r) if r.starts_with(|c: char| c.is_ascii_alphabetic()) => (true, r), _ => (false, text) };
    let cut = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
    let (letters, rest) = rest.split_at(cut);
    let (row_fixed, digits) = match rest.strip_prefix('$') { Some(r) => (true, r), None => (false, rest) };
    if !digits.bytes().all(|b| b.is_ascii_digit()) || digits.starts_with('0') || row_fixed && digits.is_empty() || letters.is_empty() && digits.is_empty() || digits.len() > 7 { return None; }
    let (row, col) = place(&format!("{letters}{digits}"))?;
    if row.is_some_and(|r| r >= TALL) || col.is_some_and(|c| c >= WIDE) { return None; }
    Some(Corner { row: row.map(|r| (r, row_fixed)), col: col.map(|c| (c, col_fixed)) })
}
impl Corner {
    pub fn whole(&self) -> bool { self.row.is_some() && self.col.is_some() }
    /// Whether two of them, with a «:» between, are whole rows or whole columns.
    pub fn pairs(&self, o: &Corner) -> bool { self.row.is_some() == o.row.is_some() && self.col.is_some() == o.col.is_some() }
    fn moved(&self, down: isize, across: isize) -> Option<String> {
        let go = |at: Option<(usize, bool)>, by: isize, most: usize| match at { Some((n, false)) => { let n = n.checked_add_signed(by).filter(|n| *n < most)?; Some(Some((n, false))) } other => Some(other) };
        Some(Corner { row: go(self.row, down, TALL)?, col: go(self.col, across, WIDE)? }.said())
    }
    pub fn said(&self) -> String {
        let fixed = |f: bool| if f { "$" } else { "" };
        self.col.map(|(c, f)| format!("{}{}", fixed(f), column(c))).unwrap_or_default() + &self.row.map(|(r, f)| format!("{}{}", fixed(f), r + 1)).unwrap_or_default()
    }
}
/// The corners that begin at a token: the one of a cell, or both of a range of whole rows or columns.
pub(crate) fn corners(all: &[Token], at: usize) -> Option<(Corner, Option<Corner>)> {
    let read = |t: &Token| matches!(t.sort, Sort::Word | Sort::Number).then(|| corner(t.text)).flatten();
    let next = |n: usize| all.get(at + n).map(|t| t.sort);
    let a = read(&all[at])?;
    let b = if next(1) == Some(Sort::Colon) && !matches!(next(3), Some(Sort::Open | Sort::Bang)) { all.get(at + 2).and_then(read).filter(|b| a.pairs(b)) } else { None };
    // «LOG10(» is a function, and «B2!» the name of a sheet.
    if b.is_none() && (!a.whole() || matches!(next(1), Some(Sort::Open | Sort::Bang))) { return None; }
    Some((a, b))
}

/// The same formula written so many rows below and columns to the right, as when it is dragged.
pub(crate) fn shift(text: &str, down: isize, across: isize) -> Option<String> {
    let all = tokens(text)?;
    let (mut out, mut at) = (String::with_capacity(text.len() + 8), 0);
    while at < all.len() {
        match corners(&all, at) {
            Some((a, b)) => {
                let (a, b) = (a.moved(down, across), b.map(|b| b.moved(down, across)));
                let long = if b.is_some() { 3 } else { 1 };
                match (a, b) { (Some(a), None) => out.push_str(&a), (Some(a), Some(Some(b))) => { out.push_str(&a); out.push(':'); out.push_str(&b); } _ => out.push_str("#REF!") }
                at += long;
            }
            None => { out.push_str(all[at].text); at += 1; }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_formula_is_moved_as_when_it_is_dragged() {
        for (from, to) in [("B2*C2", "C4*D4"), ("$B2+B$2+$B$2", "$B4+C$2+$B$2"), ("SUM(B:B,2:2)+LOG10(A1)", "SUM(C:C,4:4)+LOG10(B3)"), ("'Año 1'!A1&\"A1\"", "'Año 1'!B3&\"A1\""), ("Hoja2!A1:B2", "Hoja2!B3:C4"), ("Tabla1[A1]+IVA", "Tabla1[A1]+IVA")] {
            assert_eq!(shift(from, 2, 1).unwrap(), to);
        }
        assert_eq!(shift("A1+B2", -1, 0).unwrap(), "#REF!+B1");
        assert!(tokens("\"sin cerrar").is_none());
    }
    #[test]
    fn a_rect_is_read_and_said() {
        assert_eq!(Rect::of("d9:B2").unwrap().name(), "B2:D9");
        assert_eq!((Rect::of("A1").unwrap(), Rect::of("$B$7").unwrap().name()), (Rect::one(0, 0), "B7".into()));
        assert_eq!((corner("XFD1").is_some(), corner("XFE1"), corner("A0"), corner("A1048577")), (true, None, None, None));
    }
}
