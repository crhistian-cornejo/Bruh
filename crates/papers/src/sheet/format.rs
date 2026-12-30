//! How a number is shown in its cell: decimals, thousands, money, percentages, dates and hours, as the format of the cell says.
use bruh_lang::Lang;

#[derive(Clone, Debug, PartialEq)]
enum Bit { Word(String), Digit(char), Point, Comma, Percent, Power(bool), At, General, Gap, Slash, Part(char, usize), Half(bool), Span(char, usize) }
/// What a cell is for, by its format: it says how something typed in it is understood.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Use { #[default] Plain, Text, Number, Percent, /** Whether the day goes before the month, when it says. */ Date(Option<bool>), Hour }
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Format { /** `None` where it is not understood: the value is shown as it is. */ parts: Vec<Option<Vec<Bit>>>, tongue: Option<Lang>, pub used: Use }

/// The formats every workbook has without saying them. The ones that change with the country are left out.
fn known(id: usize) -> Option<&'static str> {
    Some(match id {
        1 => "0", 2 => "0.00", 3 => "#,##0", 4 => "#,##0.00", 9 => "0%", 10 => "0.00%", 11 => "0.00E+00", 15 => "d-mmm-yy", 16 => "d-mmm", 17 => "mmm-yy", 18 => "h:mm AM/PM", 19 => "h:mm:ss AM/PM", 20 => "h:mm", 21 => "h:mm:ss",
        // Money, without saying which: that is of the computer that opens it.
        5 | 6 => "#,##0;-#,##0", 7 | 8 => "#,##0.00;-#,##0.00", 37 | 38 => "#,##0;(#,##0)", 39 | 40 => "#,##0.00;(#,##0.00)", 41 | 42 => "#,##0;-#,##0;\"-\"", 43 | 44 => "#,##0.00;-#,##0.00;\"-\"",
        45 => "mm:ss", 46 => "[h]:mm:ss", 47 => "mm:ss.0", 49 => "@",
        _ => return None,
    })
}
impl Format {
    pub fn new(id: usize, code: Option<&str>) -> Format {
        let Some(code) = code.or(known(id)) else { return Format { used: match id { 14 | 22 | 27..=31 | 36 | 50..=54 | 57 | 58 => Use::Date(Some(true)), 32..=35 | 55 | 56 => Use::Hour, _ => Use::Plain }, ..Format::default() } };
        let mut out = Format::default();
        for part in sections(code) { let part = read(part, &mut out.tongue); out.parts.push(part); }
        let seen = rough(code);
        let (day, month, year) = (seen.find('d'), seen.find('m'), seen.find('y'));
        let digits = seen.contains(['0', '#', '?']);
        out.used = if day.is_some() || year.is_some() || month.is_some() && !seen.contains(['h', 's']) && !digits {
            // With the year in front there is nothing to go by.
            Use::Date(match (day, month) { (Some(d), Some(m)) if year.is_none_or(|y| y > d.min(m)) => Some(d < m), _ => None })
        } else if seen.contains(['h', 's']) || month.is_some() { Use::Hour } else if seen.contains('%') { Use::Percent } else if digits { Use::Number } else if seen.trim() == "@" { Use::Text } else { Use::Plain };
        out
    }
    /// The number as it is seen, or `None` if the format says nothing that is understood.
    pub fn show(&self, n: f64, old: bool, lang: Lang) -> Option<String> {
        if !n.is_finite() { return None; }
        let numbers = self.parts.iter().take(3).take_while(|p| !p.as_ref().is_some_and(|b| b.contains(&Bit::At))).count();
        let at = if n < 0.0 && numbers >= 2 { 1 } else if n == 0.0 && numbers >= 3 { 2 } else { 0 };
        if at >= numbers { return None; }
        let bits = self.parts[at].as_ref()?;
        let minus = n < 0.0 && at == 0;
        let text = if bits.iter().any(|b| matches!(b, Bit::Part(..) | Bit::Span(..))) { clock(bits, n, old, self.tongue.unwrap_or(lang))? } else { count(bits, n.abs(), lang)? };
        let mut out = String::with_capacity(text.len() + 1);
        if minus && bits.iter().any(|b| matches!(b, Bit::Digit(_) | Bit::General)) { out.push('-'); }
        for c in text.chars() { if c != ' ' || !out.ends_with(' ') { out.push(c); } }
        // A format that shows nothing would hide that there is something.
        Some(out.trim().to_owned()).filter(|t| !t.is_empty())
    }
}
/// The parts for what is positive, negative, zero and text.
fn sections(code: &str) -> Vec<&str> {
    let (mut out, mut from, mut quoted, mut all) = (vec![], 0, false, code.char_indices());
    while let Some((at, c)) = all.next() { match c { '"' => quoted = !quoted, '\\' if !quoted => { all.next(); } ';' if !quoted => { out.push(&code[from..at]); from = at + 1; } _ => {} } }
    out.push(&code[from..]);
    out
}
/// The first part without what is written as it is, to know what it is for.
fn rough(code: &str) -> String {
    let (mut out, mut all, mut quoted) = (String::new(), sections(code)[0].chars(), false);
    while let Some(c) = all.next() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '\\' | '_' | '*' => { all.next(); }
            '[' => { let inside: String = all.by_ref().take_while(|c| *c != ']').collect(); if inside.chars().all(|c| "hmsHMS".contains(c)) { out.push_str(&inside.to_lowercase()); } }
            c => out.push(c.to_ascii_lowercase()),
        }
    }
    if out.contains("general") { String::new() } else { out.replace("am/pm", "h").replace("a/p", "h") }
}
fn read(code: &str, tongue: &mut Option<Lang>) -> Option<Vec<Bit>> {
    let (mut out, mut all): (Vec<Bit>, _) = (vec![], code.chars().peekable());
    let word = |out: &mut Vec<Bit>, c: char| if let Some(Bit::Word(w)) = out.last_mut() { w.push(c) } else { out.push(Bit::Word(c.into())) };
    while let Some(c) = all.next() {
        match c {
            '"' => for c in all.by_ref().take_while(|c| *c != '"') { word(&mut out, c); },
            '\\' => word(&mut out, all.next()?),
            '_' | '*' => { all.next(); out.push(Bit::Gap); }
            '[' => {
                let inside: String = all.by_ref().take_while(|c| *c != ']').collect();
                let small = inside.to_lowercase();
                if let Some(money) = inside.strip_prefix('$') {
                    let (sign, place) = money.rsplit_once('-').unwrap_or((money, ""));
                    let place = u32::from_str_radix(place, 16).unwrap_or(0);
                    // The long date and the hour of the computer that opens it.
                    if matches!(place, 0xf800 | 0xf400) || place > 0xffff { return None; }
                    match place & 0x3ff { 0x0a => *tongue = Some(Lang::Es), 0x09 => *tongue = Some(Lang::En), 0x04 => *tongue = Some(Lang::Zh), _ => {} }
                    for c in sign.chars() { word(&mut out, c); }
                } else if !small.is_empty() && small.chars().all(|c| c == 'h') || small.chars().all(|c| c == 'm') && !small.is_empty() || small.chars().all(|c| c == 's') && !small.is_empty() { out.push(Bit::Span(small.chars().next()?, small.len())); }
                else if !(["black", "blue", "cyan", "green", "magenta", "red", "white", "yellow"].contains(&small.as_str()) || small.starts_with("color")) { return None; }
            }
            '0' | '#' | '?' => out.push(Bit::Digit(c)),
            '.' => out.push(Bit::Point), ',' => out.push(Bit::Comma), '%' => out.push(Bit::Percent), '@' => out.push(Bit::At), '/' => out.push(Bit::Slash),
            'E' | 'e' if matches!(all.peek(), Some('+' | '-')) => out.push(Bit::Power(all.next() == Some('+'))),
            'A' | 'a' if { let rest: String = all.clone().take(4).collect(); rest.eq_ignore_ascii_case("m/pm") } => { for _ in 0..4 { all.next(); } out.push(Bit::Half(false)); }
            'A' | 'a' if { let rest: String = all.clone().take(2).collect(); rest.eq_ignore_ascii_case("/p") } => { all.next(); all.next(); out.push(Bit::Half(true)); }
            'G' | 'g' if { let rest: String = all.clone().take(6).collect(); rest.eq_ignore_ascii_case("eneral") } => { for _ in 0..6 { all.next(); } out.push(Bit::General); }
            'y' | 'Y' | 'm' | 'M' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' => { let c = c.to_ascii_lowercase(); let mut many = 1; while all.peek().is_some_and(|n| n.eq_ignore_ascii_case(&c)) { all.next(); many += 1; } out.push(Bit::Part(c, many)); }
            // Other calendars.
            'e' | 'E' | 'b' | 'B' | 'g' => return None,
            c => word(&mut out, c),
        }
    }
    if out.iter().any(|b| matches!(b, Bit::Part(..) | Bit::Span(..) | Bit::Half(_))) { return dated(out); }
    // A fraction.
    if out.contains(&Bit::Slash) && out.iter().any(|b| matches!(b, Bit::Digit(_))) { return None; }
    Some(out.into_iter().map(|b| if b == Bit::Slash { Bit::Word("/".into()) } else { b }).collect())
}
/// In a date the points are only points, and an «m» beside the hours or the seconds is of minutes («n»).
fn dated(bits: Vec<Bit>) -> Option<Vec<Bit>> {
    let mut out: Vec<Bit> = vec![];
    let mut all = bits.into_iter().peekable();
    let clock = |b: &Bit| match b { Bit::Part(c, _) | Bit::Span(c, _) => Some(*c), _ => None };
    while let Some(bit) = all.next() {
        if matches!(bit, Bit::Part('s', _)) && let Some(Bit::Part(c @ 'm', 1..=2)) = out.iter_mut().rev().find(|b| clock(b).is_some()) { *c = 'n'; }
        out.push(match bit {
            Bit::Point if out.last().and_then(clock) == Some('s') && all.peek() == Some(&Bit::Digit('0')) => { let mut many = 0; while all.peek() == Some(&Bit::Digit('0')) { all.next(); many += 1; } Bit::Part('f', many) }
            Bit::Point => Bit::Word(".".into()), Bit::Comma => Bit::Word(",".into()), Bit::Slash => Bit::Word("/".into()),
            Bit::Digit(_) | Bit::Percent | Bit::Power(_) | Bit::At | Bit::General => return None,
            Bit::Part('m', n) if n <= 2 && out.iter().rev().find_map(clock) == Some('h') => Bit::Part('n', n),
            other => other,
        });
    }
    Some(out)
}

/// The digits a number means, up to fifteen, and where its point goes: «0.d1d2d3… × 10^at».
pub(crate) fn digits(n: f64) -> (Vec<u8>, i32) {
    if n == 0.0 || !n.is_finite() { return (vec![], 0); }
    let text = format!("{:.14e}", n.abs());
    let (body, power) = text.split_once('e').unwrap_or((&text, "0"));
    let mut all: Vec<u8> = body.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
    while all.last() == Some(&0) { all.pop(); }
    (all, power.parse::<i32>().unwrap_or(0) + 1)
}
/// With so many decimals, and the half upwards, as Excel does. The whole part comes without zeros in front.
fn rounded(mut all: Vec<u8>, mut at: i32, places: i32) -> (String, String) {
    let keep = at + places;
    if keep < 0 { all.clear(); } else if (keep as usize) < all.len() {
        let up = all[keep as usize] >= 5;
        all.truncate(keep as usize);
        if up { let mut n = all.len(); loop { if n == 0 { all.insert(0, 1); at += 1; break; } n -= 1; if all[n] == 9 { all[n] = 0; } else { all[n] += 1; break; } } }
    }
    let digit = |n: i32| if n < 0 { '0' } else { all.get(n as usize).map_or('0', |d| (b'0' + d) as char) };
    let whole: String = (0..at).map(digit).collect();
    (whole.trim_start_matches('0').to_owned(), (0..places).map(|n| digit(at + n)).collect())
}
/// `n` with so many decimals, or with zeros before the point if they are negative.
pub(crate) fn round(n: f64, places: i32) -> f64 {
    let (all, at) = digits(n);
    let out = if places >= 0 { let (a, b) = rounded(all, at, places.min(330)); format!("0{a}.{b}0").parse().unwrap_or(n) } else { rounded(all, at + places, 0).0.parse().unwrap_or(0.0) * 10f64.powi(-places) };
    if n < 0.0 { -out } else { out }
}

fn count(bits: &[Bit], n: f64, lang: Lang) -> Option<String> {
    let (point, thousand) = if lang == Lang::Es { (",", ".") } else { (".", ",") };
    let places: Vec<usize> = (0..bits.len()).filter(|i| matches!(bits[*i], Bit::Digit(_))).collect();
    let Some((first, last)) = places.first().copied().zip(places.last().copied()) else {
        return Some(bits.iter().map(|b| match b { Bit::Word(w) => w.clone(), Bit::General => super::number(n), Bit::Percent => "%".into(), Bit::Point => ".".into(), Bit::Comma => ",".into(), _ => " ".into() }).collect());
    };
    if bits.iter().any(|b| matches!(b, Bit::General | Bit::At)) || bits.iter().filter(|b| **b == Bit::Point).count() > 1 { return None; }
    let power = bits.iter().position(|b| matches!(b, Bit::Power(_)));
    let end = power.unwrap_or(bits.len());
    let dot = bits[..end].iter().position(|b| *b == Bit::Point);
    // Commas after the last digit take away three zeros each; one among them parts the thousands.
    let whole_end = dot.unwrap_or(end);
    let tail = |from: usize| bits[from + 1..].iter().take_while(|b| **b == Bit::Comma).count();
    let last_whole = places.iter().copied().rfind(|p| *p < whole_end);
    let shrink = tail(last) + if last_whole.is_some_and(|w| w != last) { last_whole.map_or(0, tail) } else { 0 };
    let grouped = last_whole.is_some_and(|w| bits[first..w].contains(&Bit::Comma));
    let decimals: Vec<char> = dot.map_or(vec![], |d| bits[d..end].iter().filter_map(|b| if let Bit::Digit(c) = b { Some(*c) } else { None }).collect());
    let (all, mut at) = digits(n);
    at += 2 * bits.iter().filter(|b| **b == Bit::Percent).count() as i32 - 3 * shrink as i32;
    let mut raised = 0;
    if power.is_some() {
        if places.iter().filter(|p| **p < whole_end).count() != 1 { return None; }
        if !all.is_empty() { raised = at - 1; at = 1; }
        // 9.99 may round to 10.
        if rounded(all.clone(), at, decimals.len() as i32).0.len() > 1 { raised += 1; at -= 1; }
    }
    let (whole, part) = rounded(all, at, decimals.len() as i32);
    let mut left: Vec<char> = whole.chars().collect();
    let mut back: Vec<String> = vec![];
    let mut said = 0;
    for i in (0..whole_end).rev() {
        match &bits[i] {
            Bit::Digit(kind) => {
                let mut put = |c: char, back: &mut Vec<String>| { if grouped && said > 0 && said % 3 == 0 { back.push(thousand.into()); } back.push(c.into()); said += 1; };
                match (left.pop(), kind) { (Some(c), _) => put(c, &mut back), (None, '0') => put('0', &mut back), (None, '?') => back.push(" ".into()), _ => {} }
                if i == first { while let Some(c) = left.pop() { put(c, &mut back); } }
            }
            Bit::Word(w) => back.push(w.clone()), Bit::Percent => back.push("%".into()), Bit::Gap => back.push(" ".into()),
            _ => {}
        }
    }
    let mut out: String = back.into_iter().rev().collect();
    if last_whole.is_none() { out.extend(left); }
    let (mut n, mut raising) = (0, false);
    let mut power_digits = power.map_or(0, |p| places.iter().filter(|i| **i > p).count());
    for bit in &bits[whole_end..] {
        match bit {
            Bit::Point => out.push_str(point),
            Bit::Power(sign) => { out.push('E'); if raised < 0 { out.push('-'); } else if *sign { out.push('+'); } raising = true; }
            Bit::Digit(_) if raising => if power_digits > 0 { out.push_str(&format!("{:0power_digits$}", raised.abs())); power_digits = 0; },
            Bit::Digit(kind) => { let rest = part[n..].bytes().all(|b| b == b'0'); if !rest || *kind == '0' { out.push(part.as_bytes()[n] as char); } else if *kind == '?' { out.push(' '); } n += 1; }
            Bit::Word(w) => out.push_str(w), Bit::Percent => out.push('%'), Bit::Gap => out.push(' '),
            _ => {}
        }
    }
    Some(out)
}

const MONTHS: [[&str; 12]; 2] = [["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"], ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]];
const DAYS: [[&str; 7]; 3] = [["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"], ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"], ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"]];
/// The last day there is, the end of the year 9999.
pub(crate) const LAST: f64 = 2_958_466.0;
fn clock(bits: &[Bit], n: f64, old: bool, lang: Lang) -> Option<String> {
    let n = if old { n + 1462.0 } else { n };
    if !(0.0..LAST).contains(&n) { return None; }
    let fine = bits.iter().find_map(|b| if let Bit::Part('f', n) = b { Some(*n as u32) } else { None }).unwrap_or(0);
    if fine > 3 { return None; }
    let scale = 10i64.pow(fine);
    let all = (n * 86400.0 * scale as f64).round() as i64;
    let (seconds, part) = (all / scale, all % scale);
    let (days, h, min, s) = (seconds / 86400, seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    let calendar = bits.iter().any(|b| matches!(b, Bit::Part('y' | 'm' | 'd', _)));
    if calendar && days < 1 { return None; }
    let (y, m, d) = date(days);
    let week = (days + 6).rem_euclid(7) as usize;
    let half = bits.iter().any(|b| matches!(b, Bit::Half(_)));
    let tongue = if lang == Lang::Es { 0 } else { 1 };
    let short = |t: &str| t.chars().take(3).collect::<String>();
    let two = |n: i64, many: usize| if many >= 2 { format!("{n:02}") } else { n.to_string() };
    let mut out = String::new();
    for bit in bits {
        out.push_str(&match bit {
            Bit::Word(w) => w.clone(), Bit::Gap => " ".into(),
            Bit::Part('y', many) => if *many > 2 { format!("{y:04}") } else { format!("{:02}", y % 100) },
            Bit::Part('m', many @ 1..=2) => two(m, *many),
            Bit::Part('m', _) if lang == Lang::Zh => format!("{m}月"),
            Bit::Part('m', many) => { let name = MONTHS[tongue][m as usize - 1]; match many { 3 => short(name), 5 => name.chars().next()?.to_uppercase().collect(), _ => name.into() } }
            Bit::Part('d', many @ 1..=2) => two(d, *many),
            Bit::Part('d', many) => { let name = DAYS[lang as usize][week]; if *many > 3 { name.into() } else if lang == Lang::Zh { name.replace("星期", "周") } else { short(name) } }
            Bit::Part('h', many) => two(if half { (h + 11) % 12 + 1 } else { h }, *many),
            Bit::Part('n', many) => two(min, *many), Bit::Part('s', many) => two(s, *many),
            Bit::Part('f', many) => format!("{}{part:0many$}", if lang == Lang::Es { "," } else { "." }),
            Bit::Half(short) => match (h < 12, short) { (true, false) => "AM", (false, false) => "PM", (true, true) => "A", (false, true) => "P" }.into(),
            Bit::Span(c, many) => { let n = match c { 'h' => seconds / 3600, 'm' => seconds / 60, _ => seconds }; format!("{n:0many$}") }
            _ => return None,
        });
    }
    Some(out)
}
/// The year, the month and the day of a day of Excel, that believes there was a 29th of February in 1900.
pub(crate) fn date(day: i64) -> (i64, i64, i64) {
    if day == 60 { return (1900, 2, 29); }
    let z = if day < 60 { day + 1 } else { day } - 25_569 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}
/// The day of Excel of a date, from March of 1900. Months and days may go past their end, as in DATE.
pub(crate) fn serial(y: i64, m: i64, d: i64) -> i64 {
    let (y, m) = (y + (m - 1).div_euclid(12), (m - 1).rem_euclid(12) + 1);
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy + d - 1 - 719_468 + 25_569
}

#[cfg(test)]
mod tests {
    use super::*;
    fn all(code: &str, lang: Lang, cases: &[(f64, &str)]) { let f = Format::new(200, Some(code)); for (n, said) in cases { assert_eq!(f.show(*n, false, lang).as_deref(), Some(*said), "{code} of {n}"); } }
    #[test]
    fn numbers_are_shown_as_their_cell_says() {
        all("#,##0.00 \"€\"", Lang::Es, &[(37840.0, "37.840,00 €"), (-1234567.891, "-1.234.567,89 €"), (0.5, "0,50 €"), (1.005, "1,01 €")]);
        all("[$$-409]#,##0.00", Lang::En, &[(37840.5, "$37,840.50")]);
        all("_-* #,##0.00\\ \"€\"_-;\\-* #,##0.00\\ \"€\"_-;_-* \"-\"??\\ \"€\"_-;_-@_-", Lang::Es, &[(1234.5, "1.234,50 €"), (-2.0, "- 2,00 €"), (0.0, "- €")]);
        all("#,##0;[Red](#,##0)", Lang::En, &[(1500.0, "1,500"), (-1500.0, "(1,500)")]);
        all("0.0%", Lang::Es, &[(0.125, "12,5%"), (1.0, "100,0%"), (-0.0725, "-7,3%")]);
        all("#,##0.0,,\" M\"", Lang::Es, &[(12_345_678.0, "12,3 M")]);
        all("000-000", Lang::Es, &[(12345.0, "012-345")]);
        all("0.00E+00", Lang::En, &[(12345.0, "1.23E+04"), (0.00999, "9.99E-03"), (9.999, "1.00E+01"), (0.0, "0.00E+00")]);
        all("#.##", Lang::En, &[(0.5, ".5"), (12.0, "12.")]);
        all("General\" km\"", Lang::Es, &[(12.5, "12.5 km")]);
        assert_eq!((Format::new(4, None).show(1234.5, false, Lang::Zh).unwrap(), Format::new(0, None).show(1234.5, false, Lang::Es)), ("1,234.50".into(), None));
        // Not understood, or that would hide it.
        for code in ["# ?/?", ";;;", "[<100]0;0.0", "[$-F800]dddd"] { assert_eq!(Format::new(200, Some(code)).show(5.0, false, Lang::Es), None, "{code}"); }
    }
    #[test]
    fn dates_and_hours() {
        all("dd/mm/yyyy", Lang::Es, &[(46387.0, "31/12/2026"), (1.0, "01/01/1900"), (61.0, "01/03/1900")]);
        all("d \"de\" mmmm \"de\" yyyy", Lang::Es, &[(46387.0, "31 de diciembre de 2026")]);
        all("[$-409]ddd, d mmm yy", Lang::Es, &[(46387.0, "Thu, 31 Dec 26")]);
        all("yyyy-mm-dd hh:mm:ss", Lang::En, &[(46387.75, "2026-12-31 18:00:00")]);
        all("h:mm AM/PM", Lang::En, &[(0.75, "6:00 PM"), (0.0, "12:00 AM")]);
        all("[h]:mm", Lang::Es, &[(1.5, "36:00")]);
        all("mm:ss.0", Lang::Es, &[(0.5 / 86400.0, "00:00,5")]);
        assert_eq!(Format::new(200, Some("dd/mm/yyyy")).show(44925.0, true, Lang::Es).unwrap(), "31/12/2026");
        for day in [61, 366, 25_569, 46_387, 2_958_465] { let (y, m, d) = date(day); assert_eq!(serial(y, m, d), day); }
    }
    #[test]
    fn a_format_says_what_its_cell_is_for() {
        for (code, used) in [("dd/mm/yyyy", Use::Date(Some(true))), ("m/d/yy h:mm", Use::Date(Some(false))), ("yyyy-mm-dd", Use::Date(None)), ("h:mm", Use::Hour), ("[mm]:ss", Use::Hour), ("0.0%", Use::Percent), ("#,##0 \"días\"", Use::Number), ("@", Use::Text), ("General", Use::Plain), ("mmm-yy", Use::Date(None)), ("[Red]0", Use::Number)] { assert_eq!(Format::new(200, Some(code)).used, used, "{code}"); }
    }
    #[test]
    fn the_half_goes_up() { assert_eq!([round(1.005, 2), round(-2.5, 0), round(1250.0, -2), round(0.04, 1), round(99.95, 1), round(4.0, -2)], [1.01, -3.0, 1300.0, 0.0, 100.0, 0.0]); }
}
