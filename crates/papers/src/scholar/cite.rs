//! References written by rule, never by a model, as Markdown (BibTeX aside). Titles keep the capitals they came with: turning
//! them into sentence or title case by code would break names and acronyms.
use super::{Author, Work, WorkKind};
use bruh_lang::Lang;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style { Apa, Mla, Chicago, Harvard, Ieee, Vancouver, Bibtex }
impl Style {
    pub const ALL: [Style; 7] = [Style::Apa, Style::Mla, Style::Chicago, Style::Harvard, Style::Ieee, Style::Vancouver, Style::Bibtex];
    pub fn name(self) -> &'static str { match self { Style::Apa => "APA 7", Style::Mla => "MLA 9", Style::Chicago => "Chicago 17", Style::Harvard => "Harvard", Style::Ieee => "IEEE", Style::Vancouver => "Vancouver", Style::Bibtex => "BibTeX" } }
    /// As someone asks for it: «apa», «APA 7», «chicago».
    pub fn of(text: &str) -> Option<Style> {
        let t = text.trim().to_ascii_lowercase();
        Style::ALL.into_iter().find(|s| t.starts_with(&s.name().to_ascii_lowercase()[..3]))
    }
    /// These cite by a number that depends on the list, not on the work.
    pub fn numbered(self) -> bool { matches!(self, Style::Ieee | Style::Vancouver) }
}

/// The words that join, in the language of the text being written. Chinese texts cite with the English ones.
struct Say { es: bool }
impl Say {
    fn pick(&self, es: &'static str, en: &'static str) -> &'static str { if self.es { es } else { en } }
    fn and(&self) -> &'static str { self.pick("y", "and") }
    fn inside(&self) -> &'static str { self.pick("En", "In") }
    fn nd(&self) -> &'static str { self.pick("s. f.", "n.d.") }
    fn thesis(&self) -> &'static str { self.pick("Tesis", "Thesis") }
}

/// What would be read as Markdown goes with its backslash.
fn md(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() { if "\\*_`[]<".contains(c) { out.push('\\'); } out.push(c); }
    out
}
fn italic(text: &str) -> String { if text.is_empty() { String::new() } else { format!("*{}*", md(text)) } }
/// A closing period, unless it already ends a sentence (even inside italics or quotes).
fn stop(text: String) -> String {
    if text.is_empty() || text.trim_end_matches(['*', '”', '’', '"']).ends_with(['.', '?', '!', '…']) { text } else { text + "." }
}
/// A title between quotes, with its sign inside them.
fn quoted(title: &str, sign: &str) -> String {
    let sign = if title.ends_with(['.', '?', '!', '…']) { "" } else { sign };
    format!("“{}{sign}”", md(title))
}
fn join(parts: &[String], sep: &str) -> String { parts.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(sep) }

/// `J. M.` of «José María», «Jean-Pierre» → `J.-P.`, and of initials already given («JM», «J.M.»).
fn initials(given: &str, space: &str, dot: &str) -> String {
    let word = |w: &str| -> Vec<String> {
        let all: Vec<&str> = w.split('.').filter(|p| !p.is_empty()).collect();
        all.iter().flat_map(|p| {
            // Two capitals, or three without a vowel, are initials; «ANA» is a name.
            let capitals = p.chars().all(char::is_uppercase) && (p.chars().count() <= 2 || (p.chars().count() == 3 && !p.contains(['A', 'E', 'I', 'O', 'U'])));
            if capitals { p.chars().map(|c| format!("{c}{dot}")).collect::<Vec<_>>() } else { p.chars().next().map(|c| format!("{}{dot}", c.to_uppercase())).into_iter().collect() }
        }).collect()
    };
    given.split_whitespace().flat_map(|w| {
        if w.contains('-') { vec![w.split('-').flat_map(word).collect::<Vec<_>>().join("-")] } else { word(w) }
    }).collect::<Vec<_>>().join(space)
}
/// «García, J. M.»; an organisation as it is.
fn family_initials(a: &Author) -> String { if a.given.is_empty() { md(&a.family) } else { md(&format!("{}, {}", a.family, initials(&a.given, " ", "."))) } }
fn initials_family(a: &Author) -> String { if a.given.is_empty() { md(&a.family) } else { md(&format!("{} {}", initials(&a.given, " ", "."), a.family)) } }
fn inverted(a: &Author) -> String { if a.given.is_empty() { md(&a.family) } else { md(&format!("{}, {}", a.family, a.given)) } }
fn straight(a: &Author) -> String { if a.given.is_empty() { md(&a.family) } else { md(&format!("{} {}", a.given, a.family)) } }
fn run_together(a: &Author) -> String { if a.given.is_empty() { a.family.clone() } else { format!("{} {}", a.family, initials(&a.given, "", "").replace('-', "")) } }

/// `a`, `a y b`, `a, b y c`. `comma` is the one English puts before the last «and».
fn series(names: &[String], and: &str, comma: bool, comma_of_two: bool) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first}{} {and} {second}", if comma_of_two { "," } else { "" }),
        [head @ .., last] => format!("{}{} {and} {last}", head.join(", "), if comma { "," } else { "" }),
    }
}

/// «45–67» from «45-67», «45--67» and the short «127-41». A lone one with letters or very long is the number of the article.
enum Pages { None, Range(String, String), One(String), Article(String) }
fn pages(work: &Work) -> Pages {
    // A number said to be that of the article goes before whatever else some source put as its pages.
    if !work.article.trim().is_empty() && !work.pages.contains(['-', '–']) { return Pages::Article(work.article.trim().into()); }
    let text = work.pages.trim();
    if text.is_empty() { return Pages::None; }
    let parts: Vec<&str> = text.split(['-', '–', '—']).map(str::trim).filter(|p| !p.is_empty()).collect();
    match parts[..] {
        [a, b] if a != b => {
            let digits = |t: &str| t.chars().all(|c| c.is_ascii_digit());
            let b = if digits(a) && digits(b) && b.len() < a.len() { format!("{}{b}", &a[..a.len() - b.len()]) } else { b.into() };
            Pages::Range(a.into(), b)
        }
        [a] | [a, _] => if a.chars().all(|c| c.is_ascii_digit()) && a.len() < 6 { Pages::One(a.into()) } else { Pages::Article(a.into()) },
        _ => Pages::One(text.into()),
    }
}
/// «pp. 45–67», «p. 5» or «Article e12».
fn paged(work: &Work, dash: &str, say: &Say) -> String {
    match pages(work) {
        Pages::None => String::new(),
        Pages::Range(a, b) => md(&format!("pp. {a}{dash}{b}")),
        Pages::One(a) => md(&format!("p. {a}")),
        Pages::Article(a) => md(&format!("{} {a}", say.pick("Artículo", "Article"))),
    }
}
/// The same without «pp.», for the styles that write the numbers bare.
fn bare_pages(work: &Work, dash: &str) -> String {
    match pages(work) { Pages::None => String::new(), Pages::Range(a, b) => md(&format!("{a}{dash}{b}")), Pages::One(a) | Pages::Article(a) => md(&a) }
}

fn doi_url(doi: &str) -> String {
    // Some old ones carry signs that would cut the link.
    format!("https://doi.org/{}", doi.replace('%', "%25").replace(' ', "%20").replace('<', "%3C").replace('>', "%3E"))
}
fn link(work: &Work) -> String {
    if !work.doi.is_empty() { doi_url(&work.doi) } else if !work.url.is_empty() { work.url.replace(' ', "%20") } else if !work.arxiv.is_empty() { format!("https://arxiv.org/abs/{}", work.arxiv) } else { String::new() }
}

/// What a work is for a reference: the data decides when the source did not.
#[derive(Clone, Copy, PartialEq)]
enum Shape { Article, Preprint, Book, Chapter, Thesis, Other }
fn shape(w: &Work) -> Shape {
    match w.kind {
        WorkKind::Article => Shape::Article,
        WorkKind::Preprint => Shape::Preprint,
        WorkKind::Book => Shape::Book,
        WorkKind::Chapter => Shape::Chapter,
        WorkKind::Thesis => Shape::Thesis,
        // Proceedings with volumes are cited as journals are; the rest, as chapters of a book.
        WorkKind::Conference => if w.volume.is_empty() { Shape::Chapter } else { Shape::Article },
        WorkKind::Report | WorkKind::Other => if w.venue.is_empty() { Shape::Other } else { Shape::Article },
    }
}
/// Where a preprint is.
fn repository(w: &Work) -> &str {
    if !w.arxiv.is_empty() && (w.venue.is_empty() || w.venue.eq_ignore_ascii_case("arxiv")) { "arXiv" } else if !w.venue.is_empty() { &w.venue } else { &w.publisher }
}
/// Who granted the thesis.
fn school(w: &Work) -> &str { if w.publisher.is_empty() { &w.venue } else { &w.publisher } }

fn apa(w: &Work, say: &Say) -> String {
    let and = say.pick("y", "&");
    let names = |all: &[Author]| {
        let n: Vec<String> = all.iter().map(family_initials).collect();
        // More than twenty: the first nineteen, three dots and the last.
        if n.len() > 20 { format!("{}, . . . {}", n[..19].join(", "), n[n.len() - 1]) } else { series(&n, and, !say.es, !say.es) }
    };
    let shape = shape(w);
    let title = match shape { Shape::Book | Shape::Thesis | Shape::Preprint | Shape::Other => italic(&w.title), _ => md(&w.title) };
    let title = match shape { Shape::Thesis => format!("{title} \\[{}\\]", md(&join(&[say.thesis().into(), school(w).into()], ", "))), _ => title };
    let date = format!("({}).", w.year.map_or_else(|| say.nd().into(), |y| y.to_string()));
    let editors = |all: &[Author]| series(&all.iter().map(family_initials).collect::<Vec<_>>(), and, !say.es, !say.es);
    let head = if !w.authors.is_empty() { format!("{} {date} {}", stop(names(&w.authors)), stop(title)) }
        else if shape == Shape::Book && !w.editors.is_empty() { format!("{} ({}). {date} {}", editors(&w.editors), if w.editors.len() > 1 { "Eds." } else { "Ed." }, stop(title)) }
        else { format!("{} {date}", stop(title)) };
    let source = match shape {
        Shape::Article => {
            let mut volume = italic(&w.volume);
            if !w.issue.is_empty() { volume += &format!("({})", md(&w.issue)); }
            let pages = match pages(w) { Pages::None => String::new(), Pages::Range(a, b) => md(&format!("{a}–{b}")), Pages::One(a) => md(&a), Pages::Article(a) => md(&format!("{} {a}", say.pick("Artículo", "Article"))) };
            join(&[italic(&w.venue), volume, pages], ", ")
        }
        Shape::Chapter => {
            // «In E. Editor (Ed.), *Book* (pp. 1–2)»: editors are not turned around.
            let eds: Vec<String> = w.editors.iter().map(initials_family).collect();
            let eds = if eds.is_empty() { String::new() } else { format!("{} ({}), ", series(&eds, and, !say.es, false), if eds.len() > 1 { "Eds." } else { "Ed." }) };
            let pages = paged(w, "–", say);
            let pages = if pages.is_empty() { pages } else { format!(" ({pages})") };
            join(&[if w.venue.is_empty() { String::new() } else { stop(format!("{} {eds}{}{pages}", say.inside(), italic(&w.venue))) }, stop(md(&w.publisher))], " ")
        }
        // An author that is also who publishes is not said twice.
        Shape::Book | Shape::Other => if w.authors.len() == 1 && w.authors[0].family == w.publisher { String::new() } else { md(&w.publisher) },
        Shape::Preprint => md(repository(w)),
        Shape::Thesis => String::new(),
    };
    join(&[head, stop(source), link(w)], " ")
}

fn mla(w: &Work, say: &Say) -> String {
    let author = match &w.authors[..] {
        [] => String::new(),
        [one] => inverted(one),
        [one, two] => format!("{}{} {} {}", inverted(one), if say.es { "" } else { "," }, say.and(), straight(two)),
        [one, ..] => format!("{}, et al.", inverted(one)),
    };
    let shape = shape(w);
    let own = matches!(shape, Shape::Book | Shape::Thesis) || (shape == Shape::Other && w.venue.is_empty());
    let title = if own { stop(italic(&w.title)) } else { quoted(&w.title, ".") };
    let year = w.year.map_or(String::new(), |y| y.to_string());
    let number = |label: &str, value: &str| if value.is_empty() { String::new() } else { md(&format!("{label} {value}")) };
    let edited = if w.editors.is_empty() { String::new() } else { format!("{} {}", say.pick("editado por", "edited by"), match &w.editors[..] { [a] => straight(a), [a, b] => format!("{} {} {}", straight(a), say.and(), straight(b)), [a, ..] => format!("{} et al.", straight(a)), [] => String::new() }) };
    let container = match shape {
        Shape::Article => join(&[italic(&w.venue), number("vol.", &w.volume), number("no.", &w.issue), year.clone(), match pages(w) { Pages::Article(a) => md(&a), _ => paged(w, "–", say) }, link(w)], ", "),
        Shape::Chapter => join(&[italic(&w.venue), edited, md(&w.publisher), year.clone(), paged(w, "–", say), link(w)], ", "),
        Shape::Book | Shape::Other => join(&[md(&w.publisher), year.clone(), link(w)], ", "),
        Shape::Preprint => join(&[italic(repository(w)), year.clone(), link(w)], ", "),
        // The year of a thesis goes with its title, and who granted it after.
        Shape::Thesis => join(&[stop(year.clone()), stop(join(&[md(school(w)), say.pick("tesis", "thesis").into()], ", ")), link(w)], " "),
    };
    join(&[stop(author), title, stop(container)], " ")
}

fn chicago(w: &Work, say: &Say) -> String {
    let names = |all: &[Author]| {
        let n: Vec<String> = all.iter().enumerate().map(|(i, a)| if i == 0 { inverted(a) } else { straight(a) }).collect();
        // More than ten: the first seven and «et al.».
        if n.len() > 10 { format!("{}, et al.", n[..7].join(", ")) } else { series(&n, say.and(), !say.es, !say.es) }
    };
    let shape = shape(w);
    let year = stop(w.year.map_or_else(|| say.nd().into(), |y| y.to_string()));
    let title = if matches!(shape, Shape::Book) { stop(italic(&w.title)) } else { quoted(&w.title, ".") };
    let head = if w.authors.is_empty() { format!("{title} {year}") } else { format!("{} {year} {title}", stop(names(&w.authors))) };
    let editors: Vec<String> = w.editors.iter().map(straight).collect();
    let source = match shape {
        Shape::Article => {
            let pages = bare_pages(w, "–");
            let mut s = italic(&w.venue);
            if !w.volume.is_empty() { s += &format!(" {}", md(&w.volume)); }
            if !w.issue.is_empty() { s += &if w.volume.is_empty() { format!(", no. {}", md(&w.issue)) } else { format!(" ({})", md(&w.issue)) }; }
            if !pages.is_empty() { s += &format!("{}{pages}", if w.issue.is_empty() && w.volume.is_empty() { ", " } else { ": " }); }
            stop(s)
        }
        Shape::Chapter => {
            let mut s = if w.venue.is_empty() { String::new() } else { format!("{} {}", say.inside(), italic(&w.venue)) };
            if !editors.is_empty() { s += &format!(", {} {}", say.pick("editado por", "edited by"), series(&editors, say.and(), !say.es, false)); }
            let pages = bare_pages(w, "–");
            if !pages.is_empty() && !s.is_empty() { s += &format!(", {pages}"); }
            join(&[stop(s), stop(md(&w.publisher))], " ")
        }
        Shape::Book | Shape::Other => stop(md(&w.publisher)),
        Shape::Preprint => stop(join(&["Preprint".into(), md(repository(w))], ", ")),
        Shape::Thesis => stop(join(&[say.thesis().into(), md(school(w))], ", ")),
    };
    let url = link(w);
    join(&[head, source, if url.is_empty() { url } else { url + "." }], " ")
}

/// Cite Them Right.
fn harvard(w: &Work, say: &Say) -> String {
    let name = |a: &Author| if a.given.is_empty() { md(&a.family) } else { md(&format!("{}, {}", a.family, initials(&a.given, "", "."))) };
    let names: Vec<String> = w.authors.iter().map(name).collect();
    let shape = shape(w);
    let year = format!("({})", w.year.map_or_else(|| say.pick("s. f.", "no date").into(), |y| y.to_string()));
    let own = matches!(shape, Shape::Book | Shape::Thesis | Shape::Other);
    let title = if own { italic(&w.title) } else { format!("‘{}’", md(&w.title)) };
    let head = if names.is_empty() { format!("{title} {year}") } else { format!("{} {year} {title}", series(&names, say.and(), false, false)) };
    let rest = match shape {
        Shape::Article => {
            let mut volume = md(&w.volume);
            if !w.issue.is_empty() { volume += &format!("({})", md(&w.issue)); }
            format!(", {}.", join(&[italic(&w.venue), volume, paged(w, "–", say)], ", "))
        }
        Shape::Chapter => {
            let editors: Vec<String> = w.editors.iter().map(name).collect();
            let who = if editors.is_empty() { String::new() } else { format!("{} ({}) ", series(&editors, say.and(), false, false), if editors.len() > 1 { "eds." } else { "ed." }) };
            let book = if w.venue.is_empty() { String::new() } else { format!(", {} {who}{}", say.pick("en", "in"), italic(&w.venue)) };
            stop(format!("{book}. {}", join(&[md(&w.publisher), paged(w, "–", say)], ", ")).trim_end().to_string())
        }
        Shape::Book | Shape::Other => stop(format!(". {}", md(&w.publisher)).trim_end().to_string()),
        Shape::Preprint => stop(format!(". {}", md(repository(w))).trim_end().to_string()),
        Shape::Thesis => stop(format!(". {}. {}", say.thesis(), md(school(w))).trim_end().to_string()),
    };
    let url = link(w);
    // Nothing known of where it is leaves «, .»; a title that ends in a sign needs no period after it.
    let rest = if rest == ", ." { ".".into() } else { rest };
    let rest = if w.title.ends_with(['.', '?', '!']) { rest.strip_prefix('.').map_or(rest.clone(), str::to_string) } else { rest };
    join(&[head + &rest, if url.is_empty() { url } else { format!("{}: {url}.", say.pick("Disponible en", "Available at")) }], " ")
}

fn month(w: &Work, say: &Say, dot: bool) -> String {
    let Some(m) = w.month.filter(|m| (1..=12).contains(m)) else { return String::new() };
    let es = ["ene.", "feb.", "mar.", "abr.", "may.", "jun.", "jul.", "ago.", "sept.", "oct.", "nov.", "dic."];
    let en = if dot { ["Jan.", "Feb.", "Mar.", "Apr.", "May", "June", "July", "Aug.", "Sept.", "Oct.", "Nov.", "Dec."] } else { ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"] };
    let name = if say.es { es[m as usize - 1] } else { en[m as usize - 1] };
    if dot { name.into() } else { name.trim_end_matches('.').into() }
}

fn ieee(w: &Work, say: &Say) -> String {
    let n: Vec<String> = w.authors.iter().map(initials_family).collect();
    // More than six: the first and «et al.».
    let authors = if n.len() > 6 { format!("{} et al.", n[0]) } else { series(&n, say.and(), !say.es, false) };
    let shape = shape(w);
    let year = w.year.map_or_else(|| say.nd().into(), |y| y.to_string());
    let dated = join(&[month(w, say, true), year.clone()], " ");
    let number = |label: &str, value: &str| if value.is_empty() { String::new() } else { md(&format!("{label} {value}")) };
    let pages = match pages(w) { Pages::Article(a) => md(&format!("{} {a}", say.pick("art. n.º", "Art. no."))), _ => paged(w, "–", say) };
    let tail = if !w.doi.is_empty() { format!("doi: {}", md(&w.doi)) } else { String::new() };
    let head = if authors.is_empty() { String::new() } else { authors + "," };
    let body = match shape {
        Shape::Book => {
            let title = stop(italic(&w.title));
            join(&[head, title, stop(join(&[md(&w.publisher), year, tail.clone()], ", "))], " ")
        }
        Shape::Preprint if !w.arxiv.is_empty() => join(&[head, quoted(&w.title, ","), stop(join(&[year, md(&format!("arXiv:{}", w.arxiv))], ", "))], " "),
        _ => {
            let parts = match shape {
                Shape::Article => vec![italic(&w.venue), number("vol.", &w.volume), number("no.", &w.issue), pages, dated, tail.clone()],
                Shape::Chapter => {
                    let eds: Vec<String> = w.editors.iter().map(initials_family).collect();
                    let eds = if eds.is_empty() { String::new() } else { format!("{}, {}", series(&eds, say.and(), !say.es, false), if eds.len() > 1 { "Eds." } else { "Ed." }) };
                    let book = if w.venue.is_empty() { String::new() } else { join(&[format!("{} {}", say.pick("en", "in"), italic(&w.venue)), eds.clone()], ", ") };
                    // «Ed.» closes with its period what goes before the publisher.
                    let publisher = md(&w.publisher);
                    let (book, publisher) = if eds.is_empty() || book.is_empty() { (book, publisher) } else { (join(&[book, publisher], " "), String::new()) };
                    vec![book, publisher, year, pages, tail.clone()]
                }
                Shape::Thesis => vec![say.pick("tesis", "thesis").into(), md(school(w)), year, tail.clone()],
                _ => vec![md(if w.publisher.is_empty() { repository(w) } else { &w.publisher }), year, tail.clone()],
            };
            join(&[head, quoted(&w.title, ","), stop(join(&parts, ", "))], " ")
        }
    };
    let url = link(w);
    if tail.is_empty() && !url.is_empty() && !(shape == Shape::Preprint && !w.arxiv.is_empty()) { format!("{body} \\[{}\\]. {}: {url}", say.pick("En línea", "Online"), say.pick("Disponible", "Available")) } else { body }
}

/// As the National Library of Medicine writes it; journals go with their whole name, since their abbreviations are not known.
fn vancouver(w: &Work, say: &Say) -> String {
    let mut n: Vec<String> = w.authors.iter().take(6).map(|a| md(&run_together(a))).collect();
    if w.authors.len() > 6 { n.push("et al.".into()); }
    let authors = n.join(", ");
    let shape = shape(w);
    let year = w.year.map_or_else(|| format!("\\[{}\\]", say.pick("fecha desconocida", "date unknown")), |y| y.to_string());
    let title = md(&w.title);
    let body = match shape {
        Shape::Article => {
            let day = w.month.and(w.day).map_or(String::new(), |d| d.to_string());
            let mut at = join(&[year, month(w, say, false), day], " ");
            let mut volume = md(&w.volume);
            if !w.issue.is_empty() { volume += &format!("({})", md(&w.issue)); }
            if !volume.is_empty() { at += &format!(";{volume}"); }
            let pages = bare_pages(w, "-");
            if !pages.is_empty() { at += &format!(":{pages}"); }
            join(&[stop(title), stop(md(&w.venue)), stop(at)], " ")
        }
        Shape::Chapter => {
            let eds: Vec<String> = w.editors.iter().map(|a| md(&run_together(a))).collect();
            let eds = if eds.is_empty() { String::new() } else { format!("{}, {}. ", eds.join(", "), if eds.len() > 1 { say.pick("editores", "editors") } else { "editor" }) };
            let pages = bare_pages(w, "-");
            let pages = if pages.is_empty() { pages } else { format!("p. {pages}.") };
            let book = if w.venue.is_empty() { String::new() } else { stop(format!("{}: {eds}{}", say.inside(), md(&w.venue))) };
            join(&[stop(title), book, stop(join(&[md(&w.publisher), year], "; ")), pages], " ")
        }
        Shape::Preprint => join(&[stop(format!("{title} \\[Preprint\\]")), stop(join(&[md(repository(w)), year], "; "))], " "),
        Shape::Thesis => join(&[stop(format!("{title} \\[{}\\]", say.pick("tesis", "thesis"))), stop(join(&[md(school(w)), year], "; "))], " "),
        Shape::Book | Shape::Other => join(&[stop(title), stop(join(&[md(&w.publisher), year], "; "))], " "),
    };
    let tail = if !w.doi.is_empty() { format!("doi: {}", md(&w.doi)) } else if !link(w).is_empty() { format!("{}: {}", say.pick("Disponible en", "Available from"), link(w)) } else { String::new() };
    join(&[stop(authors), body, tail], " ")
}

fn tex(text: &str) -> String {
    text.chars().map(|c| match c {
        '&' | '%' | '#' | '_' | '$' | '{' | '}' => format!("\\{c}"),
        '\\' => "\\textbackslash{}".into(), '~' => "\\textasciitilde{}".into(), '^' => "\\textasciicircum{}".into(),
        c => c.into(),
    }).collect()
}
/// `garcia2020evaluacion`.
fn key(w: &Work) -> String {
    let ascii = |t: &str| crate::fold::Folded::new(t).text.chars().filter(char::is_ascii_alphanumeric).collect::<String>();
    let author = w.authors.first().map(|a| ascii(&a.family)).unwrap_or_default();
    let word = super::keywords(&w.title).iter().map(|t| ascii(t)).find(|t| t.len() > 2).unwrap_or_default();
    let key = format!("{author}{}{word}", w.year.map_or(String::new(), |y| y.to_string()));
    if key.is_empty() { "ref".into() } else { key }
}
fn bibtex(w: &Work) -> String {
    let shape = shape(w);
    let (entry, container, publisher) = match shape {
        Shape::Article => ("article", "journal", "publisher"),
        Shape::Book => ("book", "series", "publisher"),
        Shape::Chapter => (if w.kind == WorkKind::Conference { "inproceedings" } else { "incollection" }, "booktitle", "publisher"),
        // BibTeX has no thesis without a degree, and the degree is not known.
        Shape::Thesis => ("misc", "howpublished", "school"),
        Shape::Preprint | Shape::Other => ("misc", "howpublished", "publisher"),
    };
    let people = |all: &[Author]| all.iter().map(|a| if a.given.is_empty() { format!("{{{}}}", tex(&a.family)) } else { format!("{}, {}", tex(&a.family), tex(&a.given)) }).collect::<Vec<_>>().join(" and ");
    let pages = match pages(w) { Pages::None => String::new(), Pages::Range(a, b) => format!("{}--{}", tex(&a), tex(&b)), Pages::One(a) | Pages::Article(a) => tex(&a) };
    let arxiv = !w.arxiv.is_empty() && shape == Shape::Preprint;
    let fields = [
        ("author", people(&w.authors)), ("editor", people(&w.editors)),
        // Double braces keep the capitals as they are.
        ("title", format!("{{{}}}", tex(&w.title))),
        (container, if arxiv { String::new() } else { tex(&w.venue) }), ("volume", tex(&w.volume)), ("number", tex(&w.issue)), ("pages", pages),
        (publisher, tex(if shape == Shape::Thesis { school(w) } else { &w.publisher })),
        ("type", if shape == Shape::Thesis { "Thesis".into() } else { String::new() }),
        ("year", w.year.map_or(String::new(), |y| y.to_string())), ("month", w.month.map_or(String::new(), |m| m.to_string())),
        ("eprint", if arxiv { w.arxiv.clone() } else { String::new() }), ("archivePrefix", if arxiv { "arXiv".into() } else { String::new() }),
        // An address is not typeset: it goes as it is, without what would close the field.
        ("doi", w.doi.replace(['{', '}'], "")), ("url", link(w).replace('{', "%7B").replace('}', "%7D")),
    ];
    let fields: Vec<String> = fields.iter().filter(|f| !f.1.is_empty()).map(|(name, value)| format!("  {name} = {{{value}}}")).collect();
    format!("@{entry}{{{},\n{}\n}}", key(w), fields.join(",\n"))
}

/// The entry of the list of references, without its number in the styles that number it.
pub fn reference(work: &Work, style: Style, lang: Lang) -> String {
    let say = Say { es: lang == Lang::Es };
    match style { Style::Apa => apa(work, &say), Style::Mla => mla(work, &say), Style::Chicago => chicago(work, &say), Style::Harvard => harvard(work, &say), Style::Ieee => ieee(work, &say), Style::Vancouver => vancouver(work, &say), Style::Bibtex => bibtex(work) }
}

/// The page or pages quoted: «p. 5», «pp. 5–7», or bare where the style writes them so.
fn quoted_page(page: &str, labelled: bool) -> String {
    let parts: Vec<&str> = page.split(['-', '–']).map(str::trim).filter(|p| !p.is_empty()).collect();
    match parts[..] { [] => String::new(), [a] => md(&if labelled { format!("p. {a}") } else { a.into() }), [a, .., b] => md(&if labelled { format!("pp. {a}–{b}") } else { format!("{a}–{b}") }) }
}
/// A title standing for the author: its first words, up to any subtitle.
fn brief(title: &str) -> String {
    let main = title.split([':', '.', '?', '!']).next().unwrap_or(title);
    let words: Vec<&str> = main.split_whitespace().collect();
    words[..words.len().min(4)].join(" ").trim_end_matches([',', ';']).into()
}

/// The citation inside the text. In the styles that number, it is the first one of the list: see `in_text_at`.
pub fn in_text(work: &Work, style: Style, page: Option<&str>, lang: Lang) -> String {
    let say = Say { es: lang == Lang::Es };
    if style.numbered() { return in_text_at(1, style, page); }
    if style == Style::Bibtex { return format!("\\cite{{{}}}", key(work)); }
    let page = page.map(str::trim).filter(|p| !p.is_empty());
    let and = if style == Style::Apa { say.pick("y", "&") } else { say.and() };
    let families: Vec<String> = work.authors.iter().map(|a| md(&a.family)).collect();
    // From how many on it is «et al.».
    let many = match style { Style::Apa | Style::Mla => 3, _ => 4 };
    let who = if families.is_empty() {
        let short = brief(&work.title);
        let own = matches!(shape(work), Shape::Book | Shape::Thesis) || (style == Style::Apa && matches!(shape(work), Shape::Preprint | Shape::Other)) || style == Style::Harvard;
        if own { italic(&short) } else { format!("“{}”", md(&short)) }
    } else if families.len() >= many { format!("{} et al.", families[0]) } else { series(&families, and, style == Style::Chicago && !say.es, false) };
    let year = work.year.map_or_else(|| if style == Style::Harvard { say.pick("s. f.", "no date").into() } else { say.nd().into() }, |y| y.to_string());
    let body = match style {
        // The comma of APA goes inside the quotes.
        Style::Apa if who.ends_with('”') => join(&[format!("{},” {year}", who.trim_end_matches('”')), page.map_or(String::new(), |p| quoted_page(p, true))], ", "),
        Style::Mla => join(&[who, page.map_or(String::new(), |p| quoted_page(p, false))], " "),
        Style::Chicago => join(&[if work.year.is_some() { format!("{who} {year}") } else { format!("{who}, {year}") }, page.map_or(String::new(), |p| quoted_page(p, false))], ", "),
        _ => join(&[who, year, page.map_or(String::new(), |p| quoted_page(p, true))], ", "),
    };
    format!("({body})")
}
/// IEEE and Vancouver: the citation of the work that is `number` in the list.
pub fn in_text_at(number: usize, style: Style, page: Option<&str>) -> String {
    let page = page.map(|p| quoted_page(p, true)).filter(|p| !p.is_empty()).map_or(String::new(), |p| format!(", {p}"));
    if style == Style::Ieee { format!("\\[{number}{page}\\]") } else { format!("({number}{page})") }
}
