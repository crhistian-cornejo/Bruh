//! What a person means by what they type in a cell.
//!
//! A number may come as it is written in Spanish or in English. With both signs, the last one parts the decimals. With one alone
//! that is repeated, or that has groups of three, it parts the thousands. A single one with three digits after it («37.840») is the
//! only doubt, and the language of the app settles it: thousands in Spanish and decimals in English for a point, and the other way
//! round for a comma. «37.84» and «0.125» leave no doubt. What would lose something as a number stays a text: «00123», a phone with
//! its «+», more digits than Excel keeps, a date in a cell that is not for dates.
use crate::sheet::format::{Use, serial};
use bruh_lang::Lang;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Typed { Nothing, Number(f64), Text(String), Bool(bool), /** Without its «=». */ Formula(String) }

pub(super) fn read(value: &str, used: Use, old: bool, lang: Lang) -> Typed {
    if value.is_empty() { return Typed::Nothing; }
    let value = &value.replace("\r\n", "\n");
    let text = value.trim();
    if let Some(formula) = text.strip_prefix('=') && !formula.trim().is_empty() { return Typed::Formula(formula.trim().to_owned()); }
    // The sign that in Excel keeps a text from being read as something else.
    if let Some(rest) = value.strip_prefix('\'') { return Typed::Text(rest.to_owned()); }
    if used == Use::Text { return Typed::Text(value.to_owned()); }
    match text.to_uppercase().as_str() { "VERDADERO" | "TRUE" => return Typed::Bool(true), "FALSO" | "FALSE" => return Typed::Bool(false), _ => {} }
    let day = match used { Use::Date(first) => moment(text, first.unwrap_or(lang == Lang::Es), old), Use::Hour => hour(text), _ => None };
    if let Some(n) = day { return Typed::Number(n); }
    match number(text, lang) {
        // As Excel does: in a cell of percentages, «12,5» is 12,5 % and «0,125» too.
        Some((n, false)) if used == Use::Percent && n.abs() >= 1.0 => Typed::Number(hundredth(n)),
        Some((n, _)) => Typed::Number(n),
        None => Typed::Text(value.to_owned()),
    }
}
/// Through its digits, since 12.3 / 100 is not 0.123 for a computer.
fn hundredth(n: f64) -> f64 { format!("{n}e-2").parse().unwrap_or(n / 100.0) }

/// The number, and whether it said it was a percentage.
fn number(text: &str, lang: Lang) -> Option<(f64, bool)> {
    let (mut text, mut minus, mut percent, mut money) = (text.replace('−', "-"), false, false, false);
    if text.starts_with('(') && text.ends_with(')') { minus = true; text = text[1..text.len() - 1].trim().to_owned(); }
    let blank = |c: char| c.is_whitespace();
    // The signs around, in any order: «-€ 5», «5 €», «US$ 5», «5 %».
    loop {
        let before = text.len();
        text = text.trim_matches(blank).to_owned();
        if let Some(rest) = text.strip_prefix('-') { if minus { return None; } minus = true; text = rest.to_owned(); }
        if let Some(rest) = text.strip_suffix('%') { if percent { return None; } percent = true; text = rest.to_owned(); }
        for sign in ["US$", "S/.", "S/", "€", "$", "£", "¥", "₹", "₽", "₩", "EUR", "USD", "PEN", "GBP", "MXN"] {
            if money { break; }
            if let Some(rest) = text.strip_prefix(sign).or(text.strip_suffix(sign)) { money = true; text = rest.to_owned(); }
        }
        if text.len() == before { break; }
    }
    if let Some(rest) = text.strip_prefix('+') { if rest.chars().filter(char::is_ascii_digit).count() >= 7 { return None; } text = rest.to_owned(); }
    let n = plain(&text, money, lang)?;
    let n = if percent { hundredth(n) } else { n };
    Some((if minus { -n } else { n }, percent))
}
fn plain(text: &str, money: bool, lang: Lang) -> Option<f64> {
    if !text.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '.' | ',')) || !text.ends_with(|c: char| c.is_ascii_digit()) { return None; }
    // «1,5E+10», but not «12E5», that may be a code.
    if let Some((body, power)) = text.split_once(['E', 'e']) {
        if !power.starts_with(['+', '-']) || !power[1..].bytes().all(|b| b.is_ascii_digit()) || power.len() < 2 { return None; }
        return format!("{}e{power}", plain(body, false, lang)?).parse::<f64>().ok().filter(|n| n.is_finite());
    }
    // A space only parts thousands beside money or decimals: «987 654 321» may be a phone. The narrow ones do it always.
    let spaced = text.contains(' ');
    if spaced && !money && !text.contains([',', '.']) { return None; }
    let text = text.replace(['\u{a0}', '\u{202f}', '\u{2009}'], " ");
    if text.contains(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | ' ' | '\''))) { return None; }
    let (points, commas) = (text.matches('.').count(), text.matches(',').count());
    let decimal = match (points, commas) {
        (0, 0) => None,
        (0, 1) | (1, 0) => {
            let sign = if commas == 1 { ',' } else { '.' };
            let (whole, rest) = text.split_once(sign)?;
            let thousands = rest.len() == 3 && (1..=3).contains(&whole.len()) && !whole.starts_with('0') && (sign == '.') == (lang == Lang::Es);
            (!thousands).then_some(sign)
        }
        (0, _) | (_, 0) => None,
        _ => { let sign = if text.rfind(',') > text.rfind('.') { ',' } else { '.' }; if text.matches(sign).count() > 1 { return None; } Some(sign) }
    };
    let (whole, part) = decimal.map_or((text.as_str(), ""), |sign| text.split_once(sign).unwrap_or((&text, "")));
    if !part.bytes().all(|b| b.is_ascii_digit()) { return None; }
    let groups: Vec<&str> = whole.split(['.', ',', ' ', '\'']).collect();
    if groups.len() > 1 && (groups[0].is_empty() || groups[0].len() > 3 || groups[0].starts_with('0') || groups[1..].iter().any(|g| g.len() != 3)) { return None; }
    // Only one sign parts them.
    if whole.chars().filter(|c| !c.is_ascii_digit()).collect::<std::collections::HashSet<_>>().len() > 1 { return None; }
    let whole = groups.concat();
    if whole.len() > 1 && whole.starts_with('0') { return None; }
    let all = format!("{whole}{part}");
    if all.trim_start_matches('0').trim_end_matches('0').len() > 15 { return None; }
    format!("{}.{}", if whole.is_empty() { "0" } else { &whole }, if part.is_empty() { "0" } else { part }).parse().ok()
}

/// «31/12/2026», «2026-12-31», and with an hour after it.
fn moment(text: &str, first: bool, old: bool) -> Option<f64> {
    let (day, rest) = text.split_once([' ', 'T']).map_or((text, None), |(d, r)| (d, Some(r.trim())));
    let time = match rest { Some(r) => hour(r)?, None => 0.0 };
    let sign = day.chars().find(|c| !c.is_ascii_digit())?;
    if !matches!(sign, '/' | '-' | '.') { return None; }
    let p: Vec<i64> = day.split(sign).map(|p| if p.is_empty() || p.len() > 4 || !p.bytes().all(|b| b.is_ascii_digit()) { None } else { p.parse().ok() }).collect::<Option<_>>()?;
    let [a, b, c] = p[..] else { return None };
    let long = |at: usize| day.split(sign).nth(at).is_some_and(|p| p.len() == 4);
    let (y, m, d) = if long(0) { (a, b, c) } else {
        let y = if long(2) { c } else if c < 30 && day.split(sign).nth(2).is_some_and(|p| p.len() == 2) { c + 2000 } else if (30..100).contains(&c) { c + 1900 } else { return None };
        // As the cell shows its dates; the other way only if that one cannot be.
        if first && b <= 12 || a > 12 { (y, b, a) } else { (y, a, b) }
    };
    let n = serial(y, m, d);
    // From March of 1900: before it, the days of Excel are not the ones there were.
    if !(1..=12).contains(&m) || !(1900..=9999).contains(&y) || n < 61 || crate::sheet::format::date(n) != (y, m, d) { return None; }
    let n = if old { n - 1462 } else { n };
    (n >= 0).then_some(n as f64 + time)
}
/// «14:30», «2:30 PM», «14:30:05».
fn hour(text: &str) -> Option<f64> {
    let small = text.to_lowercase().replace([' ', '.', '\u{a0}'], "");
    let (clock, half) = if let Some(t) = small.strip_suffix("pm") { (t, Some(12)) } else if let Some(t) = small.strip_suffix("am") { (t, Some(0)) } else { (small.as_str(), None) };
    let p: Vec<u32> = clock.split(':').map(|p| if p.is_empty() || p.len() > 2 || !p.bytes().all(|b| b.is_ascii_digit()) { None } else { p.parse().ok() }).collect::<Option<_>>()?;
    let (h, m, s) = match p[..] { [h, m] => (h, m, 0), [h, m, s] => (h, m, s), _ => return None };
    let h = match half { Some(more) => { if !(1..=12).contains(&h) { return None; } h % 12 + more } None => h };
    (h < 24 && m < 60 && s < 60).then(|| f64::from(h * 3600 + m * 60 + s) / 86400.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn say(text: &str, used: Use, lang: Lang) -> Typed { read(text, used, false, lang) }
    #[test]
    fn a_number_is_read_in_spanish_and_in_english() {
        for (text, es, en) in [("742", 742.0, 742.0), ("37.840", 37840.0, 37.84), ("37,840", 37.84, 37840.0), ("37.84", 37.84, 37.84), ("37,84", 37.84, 37.84), ("37.840,50", 37840.5, 37840.5), ("37,840.50", 37840.5, 37840.5), ("1.234.567", 1234567.0, 1234567.0), ("1,234,567.891", 1234567.891, 1234567.891),
            ("0.125", 0.125, 0.125), ("1234.567", 1234.567, 1234.567), ("-5", -5.0, -5.0), ("(1.234,5)", -1234.5, -1234.5), ("37 840,5 €", 37840.5, 37840.5), ("€ 37 840", 37840.0, 37840.0), ("S/ 12,50", 12.5, 12.5), ("-$5", -5.0, -5.0), ("12,5 %", 0.125, 0.125), ("7%", 0.07, 0.07), ("+5", 5.0, 5.0), ("1,5E+3", 1500.0, 1500.0), (".5", 0.5, 0.5), ("0", 0.0, 0.0)] {
            assert_eq!((say(text, Use::Plain, Lang::Es), say(text, Use::Plain, Lang::En)), (Typed::Number(es), Typed::Number(en)), "{text}");
        }
    }
    #[test]
    fn what_would_lose_something_stays_a_text() {
        for text in ["00123", "+51 999 888 777", "987 654 321", "4539123456789012345", "12E5", "1.2.3", "192.168.1.1", "1/2", "31/12/2026", "2026-12-31", "12-34", "12.34.567", "1.234,567.8", "hola", "5 kg", "N/A", "€", "-", "1.", " ", "--5", "="] { assert_eq!(say(text, Use::Number, Lang::Es), Typed::Text(text.into()), "{text}"); }
        assert_eq!(say("742", Use::Text, Lang::Es), Typed::Text("742".into()));
        assert_eq!(say("'742", Use::Plain, Lang::Es), Typed::Text("742".into()));
        assert_eq!((say("", Use::Plain, Lang::Es), say("verdadero", Use::Plain, Lang::En), say(" =SUMA(A1) ", Use::Plain, Lang::Es)), (Typed::Nothing, Typed::Bool(true), Typed::Formula("SUMA(A1)".into())));
    }
    #[test]
    fn a_date_is_one_in_a_cell_for_dates() {
        for (text, n) in [("31/12/2026", 46387.0), ("2026-12-31", 46387.0), ("31-12-26", 46387.0), ("31.12.2026", 46387.0), ("12/31/2026", 46387.0), ("2026-12-31 18:00", 46387.75), ("03/04/2026", 46115.0), ("742", 742.0)] { assert_eq!(say(text, Use::Date(Some(true)), Lang::Es), Typed::Number(n), "{text}"); }
        assert_eq!(say("04/03/2026", Use::Date(None), Lang::En), Typed::Number(46115.0));
        assert_eq!(say("30/02/2026", Use::Date(Some(true)), Lang::Es), Typed::Text("30/02/2026".into()));
        assert_eq!(read("31/12/2026", Use::Date(Some(true)), true, Lang::Es), Typed::Number(44925.0));
        assert_eq!((say("18:00", Use::Hour, Lang::Es), say("6:00 p. m.", Use::Hour, Lang::Es), say("25:00", Use::Hour, Lang::Es)), (Typed::Number(0.75), Typed::Number(0.75), Typed::Text("25:00".into())));
    }
    #[test]
    fn a_percentage_goes_as_excel_takes_it() { assert_eq!([say("12,5", Use::Percent, Lang::Es), say("0,125", Use::Percent, Lang::Es), say("12,5 %", Use::Percent, Lang::Es), say("0,5 %", Use::Percent, Lang::Es)], [0.125, 0.125, 0.125, 0.005].map(Typed::Number)); }
}
