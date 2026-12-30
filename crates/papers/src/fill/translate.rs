//! A formula as a person writes it, in Spanish or in English, turned into the one the file keeps.
//!
//! «;» between values, or a function that only has a name in Spanish, say it is in Spanish: there the «;» parts the values and the
//! comma the decimals. Without a «;», a comma parts values inside a function («SUMA(A1,B1)») and decimals out of all of them
//! («B2*1,21»). Between two digits inside a function («SUMA(1,5)») there is no way to know, unless its names are in English and the app
//! is not in Spanish: it is refused instead of guessed. The point is always of decimals. What goes between quotes is not touched.
use super::{names, parse::{Scope, Wrong, parse}};
use crate::{Done, sheet::formula::{FAULTS, Sort, Token, corners, tokens}};
use bruh_lang::Lang;

/// Without its «=», in and out.
pub(super) fn translate(text: &str, scope: &Scope, lang: Lang) -> Done<String> {
    let odd = || tf!("No entiendo la fórmula «={}».", text);
    let all = tokens(text).ok_or_else(odd)?;
    let sort = |at: usize| all.get(at).map(|t| t.sort);
    let calls = |at: usize| all[at].sort == Sort::Word && sort(at + 1) == Some(Sort::Open);
    let mut braces = 0;
    let semi = all.iter().any(|t| { match t.sort { Sort::Brace => braces += 1, Sort::Unbrace => braces -= 1, _ => {} } t.sort == Sort::Semi && braces == 0 });
    let only = (0..all.len()).any(|at| calls(at) && names::english(all[at].text).is_none() && names::spanish(all[at].text).is_some());
    let (mut out, mut deep, mut braces, mut at) = (String::with_capacity(text.len() + 8), 0usize, 0usize, 0usize);
    let doubt = || tf!("En «={}» no se sabe si la coma separa decimales o valores: usa «;» entre los valores.", text);
    while at < all.len() {
        let Token { sort: kind, text: said } = all[at];
        if let Some((a, b)) = corners(&all, at) {
            out.push_str(&a.said());
            if let Some(b) = b { out.push(':'); out.push_str(&b.said()); at += 2; }
            at += 1;
            continue;
        }
        match kind {
            Sort::Word if sort(at + 1) == Some(Sort::Open) => {
                let (es, en) = (names::spanish(said), names::english(said));
                let known = if semi || only { es.or(en) } else { en.or(es) }.ok_or_else(|| tf!("Excel no tiene la función «{}», o aquí no se sabe guardar.", said))?;
                if known.spreads() { return Err(tf!("«{}» reparte su resultado en varias celdas, y eso aquí no se sabe guardar.", said)); }
                out.push_str(&known.filed());
            }
            Sort::Word if sort(at + 1) != Some(Sort::Bang) => out.push_str(match said.to_uppercase().as_str() { "VERDADERO" => "TRUE", "FALSO" => "FALSE", _ => said }),
            Sort::Fault => out.push_str(FAULTS.iter().find(|f| f.0 == said.to_uppercase()).map_or(said, |f| f.1)),
            Sort::Square => out.push_str(&square(said)),
            Sort::Open => { deep += 1; out.push('('); }
            Sort::Close => { deep = deep.saturating_sub(1); out.push(')'); }
            Sort::Brace => { braces += 1; out.push('{'); }
            Sort::Unbrace => { braces = braces.saturating_sub(1); out.push('}'); }
            Sort::Semi if braces == 0 => out.push(','),
            Sort::Slash if braces > 0 => out.push(','),
            Sort::Comma => {
                let whole = |t: Option<&Token>| t.is_some_and(|t| t.sort == Sort::Number && t.text.bytes().all(|b| b.is_ascii_digit()));
                let digits = at > 0 && whole(all.get(at - 1)) && all.get(at + 1).is_some_and(|t| t.sort == Sort::Number && !t.text.contains('.'));
                let decimal = if semi { if !digits { return Err(odd()); } true } else if !digits { false } else if deep == 0 && braces == 0 { true } else if only || lang == Lang::Es { return Err(doubt()) } else { false };
                out.push(if decimal { '.' } else { ',' });
            }
            Sort::Space => out.push(' '),
            _ => out.push_str(said),
        }
        at += 1;
    }
    check(&out, text, scope)?;
    Ok(out)
}
/// What is not right would make Excel say that the file is broken.
fn check(out: &str, text: &str, scope: &Scope) -> Done<()> {
    let odd = || tf!("No entiendo la fórmula «={}».", text);
    if out.encode_utf16().count() > 8192 { return Err(odd()); }
    let (tree, wrong) = parse(out, scope).map_err(|_| odd())?;
    match wrong { Some(Wrong::Sheet(name)) => return Err(tf!("No hay ninguna hoja «{}» en el libro.", name)), Some(Wrong::Name(name)) => return Err(tf!("No hay nada que se llame «{}» en el libro.", name)), Some(Wrong::Grammar) => return Err(odd()), None => {} }
    if let Some((name, many)) = counts(out) { return Err(tf!("A «{0}» le faltan o le sobran valores: tiene {1}.", name, many)); }
    let wide = matches!(&tree, super::parse::Expr::Area(_, r) if !r.single()) || matches!(tree, super::parse::Expr::List(_));
    if wide || tree.spreads(false) { return Err(tf!("«={}» da un resultado por cada celda de un rango, y eso aquí no se sabe guardar. Usa SUMAPRODUCTO, o una fórmula por celda.", text)); }
    Ok(())
}
/// The first function with fewer or more values than it takes, and how many it has.
fn counts(text: &str) -> Option<(String, usize)> {
    let all: Vec<Token> = tokens(text)?.into_iter().filter(|t| t.sort != Sort::Space).collect();
    let mut open: Vec<(Option<&str>, usize, bool)> = vec![];
    for (at, t) in all.iter().enumerate() {
        match t.sort {
            Sort::Open => open.push((at.checked_sub(1).map(|n| all[n]).filter(|t| t.sort == Sort::Word).map(|t| t.text), 0, all.get(at + 1).is_some_and(|t| t.sort == Sort::Close))),
            Sort::Brace => open.push((None, 0, false)),
            Sort::Comma => if let Some(o) = open.last_mut() { o.1 += 1; },
            Sort::Unbrace => { open.pop(); }
            Sort::Close => if let Some((Some(name), commas, empty)) = open.pop() && let Some(k) = names::english(name) {
                let many = if empty { 0 } else { commas + 1 };
                // Pairs of a range and its condition.
                let odd = match k.name { "SUMIFS" | "AVERAGEIFS" | "MAXIFS" | "MINIFS" => many % 2 == 0, "COUNTIFS" | "IFS" => many % 2 == 1, _ => false };
                if many < k.least || many > k.most || odd { return Some((k.name.into(), many)); }
            },
            _ => {}
        }
    }
    None
}
/// «Ventas[@Importe]» and the parts of a table in Spanish.
fn square(text: &str) -> String {
    let mut out = text.to_owned();
    for (es, en) in [("#Todo", "#All"), ("#Datos", "#Data"), ("#Encabezados", "#Headers"), ("#Totales", "#Totals"), ("#Esta fila", "#This Row")] { out = out.replace(&format!("[{es}]"), &format!("[{en}]")); }
    if let Some(rest) = out.strip_prefix("[@") {
        let name = rest.strip_suffix(']').unwrap_or(rest);
        return if name.is_empty() { "[#This Row]".into() } else if name.starts_with('[') { format!("[[#This Row],{name}]") } else { format!("[[#This Row],[{name}]]") };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn say(text: &str, lang: Lang) -> Done<String> { let sheets = ["Hoja1".to_owned(), "Año 1".to_owned()]; translate(text, &Scope { sheets: &sheets, names: &[], tables: &[], sheet: 0, cell: (0, 0), left: &std::cell::Cell::new(9) }, lang) }
    #[test]
    fn a_formula_in_spanish_is_kept_in_english() {
        for (text, kept) in [("SUMA(b2:b12)", "SUM(B2:B12)"), ("SI(A1>1,5;\"Sí; o SUMA(1,5)\";PROMEDIO(B1:B3))", "IF(A1>1.5,\"Sí; o SUMA(1,5)\",AVERAGE(B1:B3))"), ("BUSCARV(A1;'Año 1'!A:C;2;FALSO)", "VLOOKUP(A1,'Año 1'!A:C,2,FALSE)"), ("CONTAR.SI(A1:A9;\">=5\")", "COUNTIF(A1:A9,\">=5\")"),
            ("B2*1,21", "B2*1.21"), ("SUMA(A1,B1)", "SUM(A1,B1)"), ("SUM(A1:A3)", "SUM(A1:A3)"), ("Año(HOY())", "YEAR(TODAY())"), ("SUMAPRODUCTO({1\\2;3\\4})", "SUMPRODUCT({1,2;3,4})"), ("BUSCARX(A1;B:B;C:C;#N/D)", "_xlfn.XLOOKUP(A1,B:B,C:C,#N/A)"), ("DECIMAL(A1;2)", "FIXED(A1,2)"), ("DECIMAL(\"ff\",A1)", "_xlfn.DECIMAL(\"ff\",A1)"), ("ROUND(1.5,0)", "ROUND(1.5,0)")] {
            assert_eq!(say(text, Lang::Es).as_deref(), Ok(kept), "{text}");
        }
        assert_eq!(say("MAX(1,5)", Lang::En).unwrap(), "MAX(1,5)");
    }
    #[test]
    fn what_would_break_the_file_is_said() {
        for (text, why) in [("SUMITA(A1)", "SUMITA"), ("SUMA(1,5)", "coma"), ("MAX(1,5)", "coma"), ("SUMA(A1", "No entiendo"), ("REDONDEAR(A1)", "valores"), ("Otra!A1", "hoja «Otra»"), ("IVA*2", "IVA"), ("A1:A3*2", "SUMAPRODUCTO"), ("A1:A3", "SUMAPRODUCTO"), ("FILTRAR(A1:A3;B1:B3)", "reparte"), ("SUMAR.SI.CONJUNTO(A:A;B:B)", "valores"), ("LAMBDA(x;x+1)", "LAMBDA")] {
            let said = say(text, Lang::Es).unwrap_err();
            assert!(said.contains(why), "{text}: {said}");
        }
    }
    #[test]
    fn a_table_is_named_as_in_the_file() { assert_eq!(["[@Importe]", "[@[a b]]", "[[#Totales],[x]]", "[x]"].map(square), ["[[#This Row],[Importe]]", "[[#This Row],[a b]]", "[[#Totals],[x]]", "[x]"]); }
}
