//! Reviewing what an answer cites, without a model: that the phrase is on the page it names, that the figures of the sentence are
//! there too, and that a reference is of the work its DOI belongs to. It says what it did not find; it never says that something
//! is false, because a figure may have been worked out from others.
use crate::{Done, Kind, bases::{self, Record}, fold::Folded, kind, office, pdf::Paper, scholar::Work, sheet::{Book, Tab, span}, text};
use std::{collections::HashMap, ops::Range, path::{Path, PathBuf}};

/// The place a citation names inside its file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place { pub page: Option<usize>, pub find: String, pub sheet: String, pub cell: String }
#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Right,
    /// It does not agree, and what does not.
    Wrong(String),
    /// It could not be looked at, and why.
    Unknown(String),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Check { pub label: String, pub url: String, pub verdict: Verdict }

/// The most citations of one answer that are looked at.
const MOST: usize = 60;
/// The most pages searched for a phrase that is not where it was said.
const PAGES: usize = 600;

/// Whether there is anything to review, by its words alone.
pub fn worth(text: &str) -> bool { links(text).iter().any(|l| l.kind != Goes::Else) }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Goes { File, Work, Card, Else }
#[derive(Clone, Debug)]
struct Link { all: Range<usize>, label: String, url: String, kind: Goes }
fn goes(url: &str) -> Goes {
    if url.starts_with("file://") && url.contains('#') { Goes::File } else if work_id(url).is_some() { Goes::Work } else if bases::card(url).is_some() { Goes::Card } else { Goes::Else }
}
/// The DOI or the number in arXiv of an address, in small letters.
fn work_id(url: &str) -> Option<String> {
    let low = url.to_lowercase();
    let rest = low.strip_prefix("https://").or_else(|| low.strip_prefix("http://"))?;
    let rest = rest.trim_start_matches("www.").trim_start_matches("dx.");
    if let Some(doi) = rest.strip_prefix("doi.org/").filter(|d| d.starts_with("10.")) { return Some(doi.replace("%2f", "/")); }
    let id = rest.strip_prefix("arxiv.org/abs/").or_else(|| rest.strip_prefix("arxiv.org/pdf/"))?.trim_end_matches(".pdf");
    // The version is not part of it.
    let id = id.rsplit_once('v').filter(|(a, v)| !a.is_empty() && !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit())).map_or(id, |p| p.0);
    (!id.is_empty()).then(|| format!("arxiv:{id}"))
}
/// The links of a text, the bare addresses of works among them. What is inside a fence is not looked at.
fn links(text: &str) -> Vec<Link> {
    let (mut out, mut fenced, mut at) = (Vec::<Link>::new(), false, 0);
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") { fenced = !fenced; continue; }
        if fenced { continue; }
        let mut from = 0;
        while let Some(mid) = line[from..].find("](").map(|n| n + from) {
            from = mid + 2;
            // A label may carry brackets of its own.
            let mut deep = 0;
            let Some(open) = line[..mid].char_indices().rev().find(|(_, c)| match c { ']' => { deep += 1; false } '[' if deep == 0 => true, '[' => { deep -= 1; false } _ => false }).map(|p| p.0) else { continue };
            let rest = &line[from..];
            let (skip, end) = if rest.starts_with('<') { (1, rest.find('>')) } else { let mut deep = 0; (0, rest.char_indices().find(|(_, c)| match c { '(' => { deep += 1; false } ')' if deep == 0 => true, ')' => { deep -= 1; false } _ => false }).map(|p| p.0)) };
            let Some(end) = end else { continue };
            let url = rest[skip..end].split(" \"").next().unwrap_or("").trim().to_owned();
            let close = from + end + 1 + skip;
            out.push(Link { all: start + open..start + close.min(line.len()), label: line[open + 1..mid].replace(['*', '_', '`'], ""), kind: goes(&url), url });
            from = close.min(line.len());
        }
        for (n, _) in line.match_indices("http") {
            if out.iter().any(|l| l.all.contains(&(start + n))) { continue; }
            let url: String = line[n..].chars().take_while(|c| !c.is_whitespace() && !"<>\"«»*]".contains(*c)).collect();
            let url = url.trim_end_matches(['.', ',', ';', ')']).to_owned();
            if goes(&url) == Goes::Work { out.push(Link { all: start + n..start + n + url.len(), label: String::new(), kind: Goes::Work, url }); }
        }
    }
    out.sort_by_key(|l| l.all.start);
    out
}

/// A figure as it is written. What could be read in two ways («1.234») has both.
#[derive(Clone, Debug, PartialEq)]
struct Figure { said: String, values: Vec<(f64, usize)>, scales: Vec<f64>, at: usize }
impl Figure {
    /// Whether another figure is this one, or rounds to it.
    fn fits(&self, other: f64) -> bool {
        self.values.iter().any(|&(v, places)| self.scales.iter().any(|scale| {
            let (n, step) = ((other / scale).abs(), 10f64.powi(places as i32));
            (n - v).abs() <= v.abs() * 1e-9 || ((n * step + 1e-7).round() / step - v).abs() < 1e-9 * v.max(1.0) || (n * step).round() / step == v
        }))
    }
}
/// Its readings, with how many decimals each has.
fn readings(raw: &str) -> Vec<(f64, usize)> {
    let raw: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let (points, commas) = (raw.matches('.').count(), raw.matches(',').count());
    let whole = |t: &str| t.replace(['.', ','], "").parse::<f64>().ok().map(|v| (v, 0));
    let part = |at: usize| format!("0{}.{}", raw[..at].replace(['.', ','], ""), &raw[at + 1..]).parse::<f64>().ok().map(|v| (v, raw.len() - at - 1));
    let last = raw.rfind(['.', ',']);
    match (points + commas, last) {
        (0, _) | (_, None) => whole(&raw).into_iter().collect(),
        (1, Some(at)) if raw.len() - at == 4 && (1..=3).contains(&at) && !raw.starts_with('0') => whole(&raw).into_iter().chain(part(at)).collect(),
        (1, Some(at)) => part(at).into_iter().collect(),
        (_, Some(at)) if points > 0 && commas > 0 => part(at).into_iter().collect(),
        _ => whole(&raw).into_iter().collect(),
    }
}
/// The figures of a text. `loose` also gives each piece of the ones with spaces inside, which in a page may be two columns.
fn figures(text: &str, loose: bool) -> Vec<Figure> {
    let all: Vec<(usize, char)> = text.char_indices().collect();
    let digit = |n: usize| all.get(n).is_some_and(|c| c.1.is_ascii_digit());
    let blank = |n: usize| all.get(n).is_some_and(|c| matches!(c.1, ' ' | '\u{a0}' | '\u{202f}' | '\u{2009}'));
    let (mut out, mut n) = (vec![], 0);
    while n < all.len() {
        let dotted = all[n].1 == '.' && digit(n + 1) && (n == 0 || !all[n - 1].1.is_alphanumeric());
        if !digit(n) && !dotted { n += 1; continue; }
        let (from, mut spaced) = (n, vec![]);
        n += 1;
        loop {
            if digit(n) { n += 1; }
            else if all.get(n).is_some_and(|c| matches!(c.1, '.' | ',')) && digit(n + 1) { n += 1; }
            // Thousands apart by a space: three digits and no more.
            else if blank(n) && (1..=3).all(|k| digit(n + k)) && !digit(n + 4) && (n - from <= 3 || !spaced.is_empty()) && !all[from..n].iter().any(|c| matches!(c.1, '.' | ',')) { spaced.push(n); n += 4; }
            else { break; }
        }
        let end = all.get(n).map_or(text.len(), |c| c.0);
        // Part of a name or of a date, an hour or an address.
        let before = from.checked_sub(1).map(|p| all[p].1);
        let after = all.get(n).map(|c| c.1);
        let tied = before.is_some_and(|c| c.is_alphabetic() || "/:_#".contains(c)) || before.is_some_and(|c| c == '-') && from > 1 && all[from - 2].1.is_alphanumeric()
            || after.is_some_and(|c| "/:_".contains(c)) && digit(n + 1) || after.is_some_and(|c| c == '-') && digit(n + 1) && all[from..n].len() == 4;
        if tied && !loose { continue; }
        let rest = text[end..].trim_start_matches([' ', '\u{a0}', '\u{202f}', '*']);
        let word: String = rest.chars().take_while(|c| c.is_alphabetic()).collect::<String>().to_lowercase();
        let scales = if rest.starts_with('%') { vec![1.0, 0.01] } else { match word.as_str() { "millones" | "millón" | "million" | "millions" | "m" => vec![1.0, 1e6], "mil" | "thousand" | "k" => vec![1.0, 1e3], "billion" => vec![1.0, 1e9], _ => vec![1.0] } };
        let start = all[from].0;
        let mut add = |a: usize, b: usize| { let values = readings(&text[a..b]); if !values.is_empty() { out.push(Figure { said: if rest.starts_with('%') && b == end { format!("{} %", &text[a..b]) } else { text[a..b].to_owned() }, values, scales: scales.clone(), at: a }); } };
        add(start, end);
        if loose && !spaced.is_empty() { let mut a = start; for s in &spaced { add(a, all[*s].0); a = all[*s + 1].0; } add(a, end); }
    }
    out
}
/// The figures of a sentence that say something of its source: not the years, the counts of a few, nor the numbers that name a
/// page, a table or a reference.
fn claimed(sentence: &str) -> Vec<Figure> {
    const NAMES: [&str; 31] = ["p", "pp", "pag", "pags", "pagina", "paginas", "page", "pages", "tabla", "table", "figura", "figure", "fig", "capitulo", "chapter", "cap", "seccion", "section", "anexo", "articulo", "ecuacion", "equation", "n", "no", "vol", "version", "paso", "hoja", "fila", "row", "celda"];
    figures(sentence, false).into_iter().filter(|f| {
        let (before, after) = (sentence[..f.at].trim_end_matches(|c: char| c.is_whitespace() || c == '.' || c == '°' || c == 'º'), &sentence[f.at + f.said.trim_end_matches(" %").len()..]);
        let plain = f.scales.len() == 1 && f.values.iter().all(|v| v.1 == 0);
        let value = f.values[0].0;
        if plain && (value <= 10.0 || (1500.0..=2100.0).contains(&value) && f.said.len() == 4) { return false; }
        if before.ends_with('[') && after.starts_with(']') || before.trim_matches(['#', '-', '*', ' ', '|']).is_empty() && after.starts_with(['.', ')']) { return false; }
        let word: String = before.chars().rev().take_while(|c| c.is_alphabetic()).collect::<Vec<_>>().into_iter().rev().collect();
        !NAMES.contains(&Folded::new(&word).text.as_str())
    }).collect()
}

/// The sentences of a line. The links are out of it already, so that the point of «p. 4» ends nothing.
fn sentences(line: &str) -> Vec<Range<usize>> {
    let (mut out, mut from) = (vec![], 0);
    let all: Vec<(usize, char)> = line.char_indices().collect();
    for n in 0..all.len() {
        if !matches!(all[n].1, '.' | '!' | '?' | '…') { continue; }
        let mut k = n + 1;
        while all.get(k).is_some_and(|c| "»\")*".contains(c.1)) { k += 1; }
        if !all.get(k).is_some_and(|c| c.1.is_whitespace()) { continue; }
        while all.get(k).is_some_and(|c| c.1.is_whitespace() || "*«\"(".contains(c.1)) { k += 1; }
        // A citation after the point is of the sentence that ended.
        while all.get(k).is_some_and(|c| c.1 == MARK || c.1 == ')' || c.1.is_whitespace()) { k += 1; }
        if all.get(k).is_some_and(|c| c.1.is_uppercase() || c.1.is_ascii_digit() && all[n - n.min(1)].1.is_ascii_digit() || "¿¡".contains(c.1) || c.1 > '\u{2e80}') && all[k].0 > from { out.push(from..all[k].0); from = all[k].0; }
    }
    out.push(from..line.len());
    out
}
/// Stands where a link was.
const MARK: char = '\u{1}';

/// Letters and digits alone: a phrase copied with another comma is the same phrase.
fn bones(text: &str) -> String { Folded::new(text).text.chars().filter(|c| c.is_alphanumeric()).collect() }

enum Doc { Paper(Paper), Book(Box<Book>), Words(String) }
fn open(path: &Path) -> Done<Doc> {
    Ok(match kind(path).ok_or_else(|| t!("Bruh no sabe leer ese documento."))? {
        Kind::Pdf => { let paper = Paper::open(path)?; if !paper.speaks() { return Err(t!("Es un PDF escaneado, sin texto que comparar.").into()); } Doc::Paper(paper) }
        Kind::Sheet => Doc::Book(Box::new(Book::open(path)?)),
        Kind::Slides => Doc::Words(office::slides(path)?.join("\n\n")),
        _ => Doc::Words(text::words(path)?),
    })
}
/// Where the figures of a sentence may be.
enum Ground { Words(String), Cells(Vec<f64>) }
impl Ground { fn has(&self, f: &Figure) -> bool { match self { Ground::Words(text) => figures(text, true).iter().any(|o| o.values.iter().any(|v| f.fits(v.0))), Ground::Cells(all) => all.iter().any(|v| f.fits(*v)) } } }

/// The figures of some cells, and the ones that come out of them all: a total cited by its column is not made up.
fn cells(tab: &Tab, place: &str) -> Option<(String, Vec<f64>)> {
    let wide = tab.rows.first().map_or(0, Vec::len);
    let (rows, columns) = if place.is_empty() { (0..tab.rows.len(), 0..wide) } else { span(place, tab.rows.len(), wide)? };
    let inside: Vec<&String> = tab.rows[rows.clone()].iter().flat_map(|r| &r[columns.clone()]).filter(|c| !c.is_empty()).collect();
    if inside.is_empty() { return None; }
    let read = |c: &String| c.parse::<f64>().ok().filter(|n| n.is_finite());
    // The words are the ones on the sheet, and the figures those behind them: «37.840» is not 37,84.
    let plain = tab.numbers();
    let mut all: Vec<f64> = plain[rows.clone()].iter().flat_map(|r| &r[columns.clone()]).filter_map(read).collect();
    if all.len() > 1 {
        let (sum, count) = (all.iter().sum::<f64>(), all.len() as f64);
        let mut sorted = all.clone();
        sorted.sort_by(f64::total_cmp);
        let half = sorted.len() / 2;
        all.extend([sum, sum / count, count, if sorted.len() % 2 == 0 { (sorted[half - 1] + sorted[half]) / 2.0 } else { sorted[half] }]);
    }
    all.push(inside.len() as f64);
    // The sentence may also say the rest of the row.
    all.extend(plain[rows].iter().flatten().filter_map(read));
    let words = inside.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(" ");
    Some((words, all))
}
fn look(doc: &mut Doc, place: &Place) -> Result<Ground, Verdict> {
    let wrong = |why: String| Err(Verdict::Wrong(why));
    let look = bones(&place.find);
    match doc {
        Doc::Paper(paper) => {
            let count = paper.len();
            let Some(page) = place.page else {
                if !look.is_empty() && !(0..count.min(PAGES)).any(|p| bones(&paper.words(p).text).contains(&look)) { return wrong(t!("Esa frase no está en el documento.").into()); }
                return Ok(Ground::Words((0..count.min(PAGES)).map(|p| paper.words(p).text.clone()).collect::<Vec<_>>().join("\n")));
            };
            if page > count { return wrong(tf!("El documento solo tiene {count} páginas.", count = count)); }
            // A sentence may end on the next page.
            let mut said = paper.words(page - 1).text.clone();
            if page < count { said.push('\n'); said.push_str(&paper.words(page).text); }
            if !look.is_empty() && !bones(&said).contains(&look) {
                return wrong(match (0..count.min(PAGES)).find(|p| bones(&paper.words(*p).text).contains(&look)) { Some(p) => tf!("Esa frase está en la página {}, no en la {page}.", p + 1, page = page), None => t!("Esa frase no está en el documento.").into() });
            }
            Ok(Ground::Words(said))
        }
        Doc::Book(book) => {
            let tab = book.named(&place.sheet).map_err(Verdict::Wrong)?;
            let Some((words, all)) = cells(&tab, &place.cell) else { return wrong(if place.cell.is_empty() { t!("Esa hoja está vacía.").into() } else { tf!("En {} no hay nada.", place.cell) }) };
            if !look.is_empty() && !bones(&words).contains(&look) { return wrong(t!("Esa frase no está en esas celdas.").into()); }
            Ok(Ground::Cells(all))
        }
        Doc::Words(all) => if !look.is_empty() && !bones(all).contains(&look) { wrong(t!("Esa frase no está en el documento.").into()) } else { Ok(Ground::Words(all.clone())) },
    }
}

/// A reference against the work of its DOI, or a mere link to it.
fn work(link: &Link, line: &str, known: &[Work]) -> Verdict {
    let id = work_id(&link.url).unwrap_or_default();
    let Some(work) = known.iter().find(|w| w.doi.to_lowercase() == id || !w.arxiv.is_empty() && id == format!("arxiv:{}", w.arxiv.to_lowercase())) else { return Verdict::Unknown(t!("Ese trabajo no salió de una búsqueda de Bruh. Ábrelo para comprobarlo.").into()) };
    if work.retracted { return Verdict::Wrong(t!("Es un trabajo retractado: no sirve como prueba.").into()); }
    let words = line.replace(link.url.as_str(), " ");
    let years: Vec<i32> = figures(&words, true).iter().filter(|f| f.said.len() == 4).filter_map(|f| f.said.parse().ok()).filter(|y| (1500..=2100).contains(y)).collect();
    // Only a whole reference says who and what: it is long, has a year and ends in its address.
    let ends = line.trim_end().trim_end_matches(['.', ')', '>', '*']).ends_with(link.url.trim_end_matches(')'));
    if !ends || years.is_empty() || words.chars().count() < 60 { return Verdict::Right; }
    let said = bones(&words);
    let title: String = bones(work.title.split([':', '.', '?']).next().unwrap_or("")).chars().take(30).collect();
    if !title.is_empty() && !said.contains(&title) { return Verdict::Wrong(tf!("Ese DOI es de otro trabajo: «{}».", work.title.chars().take(90).collect::<String>())); }
    if let Some(first) = work.authors.first().filter(|a| !a.family.is_empty()) && !said.contains(&bones(&first.family)) { return Verdict::Wrong(tf!("Según su fuente, el primer autor es {}.", first.family)); }
    if let Some(year) = work.year && !years.contains(&year) { return Verdict::Wrong(tf!("Según su fuente, es de {year}.", year = year)); }
    Verdict::Right
}

/// Every citation of an answer, in its order. `place` turns an address into the file and the place it names, if it is there. It
/// reads whole documents: never on the thread that draws.
pub fn review(text: &str, known: &[Work], cards: &[Record], place: &dyn Fn(&str) -> Option<(PathBuf, Place)>) -> Vec<Check> {
    let all = links(text);
    let mut docs: HashMap<PathBuf, Done<Doc>> = HashMap::new();
    let mut out: Vec<Check> = vec![];
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let (start, end) = (at, at + line.len());
        at = end;
        let here: Vec<&Link> = all.iter().filter(|l| l.all.start >= start && l.all.start < end).collect();
        if here.iter().all(|l| l.kind == Goes::Else) { continue; }
        // The line without its links, and where each one was.
        let (mut bare, mut from, mut spots) = (String::new(), start, vec![]);
        for l in &here { bare.push_str(&text[from..l.all.start.max(from)]); spots.push(bare.len()); bare.push(MARK); from = l.all.end.min(end); }
        bare.push_str(&text[from..end]);
        for one in sentences(&bare) {
            let cited: Vec<usize> = (0..here.len()).filter(|n| one.contains(&spots[*n])).collect();
            let mut made: Vec<(usize, Verdict, Option<Ground>)> = vec![];
            for &n in &cited {
                let link = here[n];
                match link.kind {
                    Goes::Else => {}
                    Goes::Work => made.push((n, work(link, line, known), None)),
                    // Its figures are looked for in what the database said, that was kept when it came.
                    Goes::Card => made.push(match bases::cited(cards, &link.url) {
                        Some(card) => (n, Verdict::Right, Some(Ground::Words(card.words()))),
                        None => (n, Verdict::Unknown(t!("Esa ficha no salió de una consulta de Bruh. Ábrela para comprobarla.").into()), None),
                    }),
                    Goes::File => {
                        let Some((path, place)) = place(&link.url) else { made.push((n, Verdict::Unknown(t!("El archivo ya no está donde estaba.").into()), None)); continue };
                        let doc = docs.entry(path.clone()).or_insert_with(|| open(&path));
                        let (verdict, ground) = match doc { Err(why) => (Verdict::Unknown(why.clone()), None), Ok(doc) => match look(doc, &place) {
                            Ok(g) => (Verdict::Right, Some(g)),
                            // Its page is still read, to know of the figures of the others.
                            Err(v) => { let ground = look(doc, &Place { find: String::new(), ..place }).ok(); (v, ground) }
                        } };
                        made.push((n, verdict, ground));
                    }
                }
            }
            // With a source that was not read, a figure may well come from it.
            if made.iter().any(|m| m.2.is_some()) && made.len() == cited.len() && made.iter().all(|m| m.2.is_some()) {
                let words = &bare[one.clone()];
                let mut missing: HashMap<usize, Vec<String>> = HashMap::new();
                for f in claimed(words) {
                    if made.iter().any(|m| m.2.as_ref().is_some_and(|g| g.has(&f))) { continue; }
                    // The one that holds a figure up is the first that comes after it.
                    let whose = made.iter().position(|m| spots[m.0] >= one.start + f.at).unwrap_or(made.len() - 1);
                    missing.entry(whose).or_default().push(f.said.clone());
                }
                for (whose, all) in missing {
                    let why = if all.len() == 1 { tf!("La cifra {} no aparece ahí. Puede estar calculada: compruébala.", all[0]) } else { tf!("Las cifras {} no aparecen ahí. Pueden estar calculadas: compruébalas.", all.join(", ")) };
                    made[whose].1 = Verdict::Wrong(match &made[whose].1 { Verdict::Wrong(before) => format!("{before} {why}"), _ => why });
                }
            }
            for (n, verdict, _) in made {
                let link = here[n];
                let label = if link.label.is_empty() { work_id(&link.url).unwrap_or_default() } else { link.label.clone() };
                // The same citation again says nothing new, unless it is the one that fails.
                match out.iter().position(|c| c.url == link.url) {
                    Some(old) => if out[old].verdict == Verdict::Right { out[old].verdict = verdict; },
                    None => if out.len() < MOST { out.push(Check { label, url: link.url.clone(), verdict }) },
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scholar::Author;
    fn said(text: &str) -> Vec<String> { claimed(text).into_iter().map(|f| f.said).collect() }
    fn page(text: &str, name: &str) -> PathBuf { let path = std::env::temp_dir().join(format!("bruh-review-{}-{name}", std::process::id())); std::fs::write(&path, text).unwrap(); path }
    fn wrong(c: &Check) -> &str { match &c.verdict { Verdict::Wrong(w) => w, _ => "" } }

    #[test]
    fn the_figures_that_say_something_are_told_from_the_rest() {
        assert_eq!(said("En 2023 subió 45,3 % (p < .05) en 3 de 12 casos, véase la tabla 14 y [27]"), ["45,3 %", ".05", "12"]);
        assert_eq!(said("El COVID-19 dejó 1.234.567 casos el 12/03/2024 a las 10:30"), ["1.234.567"]);
        assert_eq!(said("12. Costó 1 250 soles"), ["1 250"]);
        assert!(said("Hay 5 razones en la página 88").is_empty());
    }
    #[test]
    fn a_figure_is_the_same_however_it_is_written() {
        let has = |want: &str, page: &str| Ground::Words(page.into()).has(&claimed(want)[0]);
        for (want, page) in [("45,3 %", "a 45.3% rise"), ("45 %", "0.45 of them"), ("45 %", "45.28 per cent"), ("1.234 casos", "1,234 cases"), ("3,5 millones", "a total of 3,512,000"), ("1 250 soles", "S/ 1250"), ("12,5", "12.50"), ("0,05", "p < .05")] { assert!(has(want, page), "{want} in {page}"); }
        for (want, page) in [("45,3 %", "45.1%"), ("46 %", "45.3%"), ("120 casos", "1200 cases"), ("12,55", "12.5")] { assert!(!has(want, page), "{want} not in {page}"); }
        // Two columns of a table are not one figure, and one apart by spaces is.
        assert!(has("45 casos y ya, 45 %", "total 45 120") && has("45.120", "total 45 120"));
    }
    #[test]
    fn each_citation_answers_for_its_sentence() {
        let path = page("La muestra fue de 312 personas. El sueño mejoró un 18,4 % con la terapia nocturna.", "a.txt");
        let open = |url: &str| -> Option<(PathBuf, Place)> { let (_, anchor) = url.split_once('#')?; Some((path.clone(), Place { find: anchor.strip_prefix("find=")?.replace("%20", " "), ..Place::default() })) };
        let look = |text: &str| review(text, &[], &[], &open);
        let ok = look("Participaron 312 personas [a](file:///a.txt#find=muestra%20fue). El sueño mejoró un 18 %. ([b](file:///a.txt#find=terapia%20nocturna))");
        assert_eq!(ok.iter().map(|c| c.verdict.clone()).collect::<Vec<_>>(), [Verdict::Right, Verdict::Right], "{ok:?}");
        let bad = look("Participaron 412 personas [a](file:///a.txt#find=muestra). Bajó mucho [b](file:///a.txt#find=efecto%20adverso).\n\n```\n[c](file:///a.txt#find=no)\n```");
        assert!(bad.len() == 2 && wrong(&bad[0]).contains("412") && wrong(&bad[1]).contains("no está en el documento"), "{bad:?}");
        let both = look("Fueron 999 personas [a](file:///a.txt#find=efecto%20adverso)");
        assert!(wrong(&both[0]).contains("no está en el documento") && wrong(&both[0]).contains("999"), "{both:?}");
        // With another source beside it that cannot be read here, nothing is said of the figure.
        assert_eq!(look("Fueron 999 según [a](file:///a.txt#find=muestra) y [web](https://a.b)")[0].verdict, Verdict::Right);
        assert!(!worth("Mira [la web](https://a.b) y [el archivo](file:///a.txt)") && worth("https://doi.org/10.1/a"));
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn a_reference_is_of_the_work_of_its_doi() {
        let one = Work { title: "Sleep and memory: a review".into(), authors: vec![Author { family: "Pérez".into(), given: "Ana".into() }], year: Some(2021), doi: "10.1/AB".into(), ..Work::default() };
        let look = |text: &str, w: &Work| review(text, std::slice::from_ref(w), &[], &|_| None).remove(0);
        let good = "Pérez, A. (2021). Sleep and memory: A review. *Revista de Pruebas, 4*(2), 1–9. https://doi.org/10.1/ab";
        assert_eq!(look(good, &one).verdict, Verdict::Right);
        assert!(wrong(&look(&good.replace("2021", "2019"), &one)).contains("2021"));
        assert!(wrong(&look(&good.replace("Pérez", "Ruiz"), &one)).contains("Pérez"));
        assert!(wrong(&look(&good.replace("Sleep and memory", "Dreams of electric sheep"), &one)).contains("otro trabajo"));
        assert!(wrong(&look(good, &Work { retracted: true, ..one.clone() })).contains("retractado"));
        assert!(matches!(look(&good.replace("10.1/ab", "10.9/zz"), &one).verdict, Verdict::Unknown(_)));
        assert_eq!(look("Lo dice [este estudio de 2019](https://doi.org/10.1/ab), entre otros.", &one).verdict, Verdict::Right, "a mere link is not a reference");
        assert_eq!(work_id("https://arxiv.org/pdf/1706.03762v7").as_deref(), Some("arxiv:1706.03762"));
    }
    #[test]
    fn a_total_of_the_cells_is_not_made_up() {
        let tab = Tab { rows: vec![vec!["Mes".into(), "Ventas".into()], vec!["Ene".into(), "100".into()], vec!["Feb".into(), "250.5".into()]], ..Tab::default() };
        let (_, all) = cells(&tab, "B2:B3").unwrap();
        let has = |t: &str| Ground::Cells(all.clone()).has(&claimed(t)[0]);
        assert!(has("350,5 soles") && has("250,5") && has("175,25 de media") && !has("360 soles"));
        assert!(cells(&tab, "C9").is_none());
    }
    #[test]
    fn a_figure_is_looked_for_in_the_card_it_cites() {
        let card = Record { id: "P01308".into(), name: "Insulin".into(), facts: vec![("longitud".into(), "110 aminoácidos".into()), ("masa".into(), "11981 Da".into())], url: "https://www.uniprot.org/uniprotkb/P01308/entry".into(), ..Record::default() };
        let of = |text: &str| review(text, &[], std::slice::from_ref(&card), &|_| None).remove(0).verdict;
        assert_eq!(of("Tiene 110 aminoácidos y pesa 11 981 Da. [UniProt](https://www.uniprot.org/uniprotkb/P01308/entry)"), Verdict::Right);
        assert!(matches!(of("Tiene 120 aminoácidos. [UniProt](https://www.uniprot.org/uniprotkb/P01308)"), Verdict::Wrong(w) if w.contains("120")));
        assert!(matches!(of("Tiene 110. [UniProt](https://www.uniprot.org/uniprotkb/P99999/entry)"), Verdict::Unknown(_)));
    }
}
