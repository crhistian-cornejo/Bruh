//! A piece of a Markdown document, or a line of a file of code, ready to draw (`Document.swift`).
use super::{code, table};
use crate::math::find;
use regex::{Captures, Regex};
use std::{collections::HashMap, ops::Range, path::Path, sync::LazyLock};

#[derive(Clone, Debug, PartialEq)]
pub struct Picture { pub name: String, pub source: String, pub width: Option<f32> }
#[derive(Clone, Debug, PartialEq)]
pub enum Kind { Heading(usize), Text, Item(String), Code(String), Table(Vec<Vec<String>>), Pictures(Vec<Picture>), Rule, Source, Math }
#[derive(Clone, Debug)]
pub struct Part { pub kind: Kind, pub text: String, pub indent: usize, pub quoted: bool, pub line: usize, pub spans: Vec<(Range<usize>, code::Tone)> }
impl Part {
    fn new(kind: Kind, text: impl Into<String>) -> Part { Part { kind, text: text.into(), indent: 0, quoted: false, line: 0, spans: vec![] } }
}

fn extension(path: &Path) -> String { path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
const MARKDOWN: [&str; 5] = ["md", "markdown", "mdown", "mkd", "mdx"];
pub fn readable(path: &Path) -> bool { extension(path) == "txt" || MARKDOWN.contains(&extension(path).as_str()) || code::language(path).is_some() || office(path) }
/// Words with no format of their own, as a licence or the settings of a tool. It looks inside: never while drawing.
pub fn wordy(path: &Path) -> bool {
    use std::io::Read;
    let mut start = vec![];
    if std::fs::File::open(path).and_then(|f| f.take(8_000).read_to_end(&mut start)).is_err() || start.contains(&0) || path.is_dir() { return false; }
    // The last letter may be cut in two.
    std::str::from_utf8(&start).map_or_else(|e| e.error_len().is_none(), |_| true)
}
/// Word and slides are read as their text; how they look is for their app.
fn office(path: &Path) -> bool { matches!(bruh_papers::kind(path), Some(bruh_papers::Kind::Words | bruh_papers::Kind::Slides)) }
/// «%20» and the like, as they were.
pub fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%').then(|| text.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        match hex { Some(b) => { out.push(b); i += 3; } None => { out.push(bytes[i]); i += 1; } }
    }
    String::from_utf8_lossy(&out).into_owned()
}
/// Its first heading, for the card: a folder may have many files called README.
pub(super) fn title(path: &Path, file: std::fs::File) -> std::io::Result<Option<String>> {
    use std::io::Read;
    if !readable(path) || code::language(path).is_some() || office(path) { return Ok(None); }
    let mut data = vec![];
    file.take(4096).read_to_end(&mut data)?;
    Ok(parse(&String::from_utf8_lossy(&data)).into_iter().find(|p| matches!(p.kind, Kind::Heading(_))).map(|p| table::plain(&p.text)))
}
pub fn load(path: &Path) -> Result<Vec<Part>, String> {
    let size = std::fs::metadata(path).map_err(|e| super::files::FileError::from(e).message(path))?.len();
    match bruh_papers::kind(path) {
        Some(bruh_papers::Kind::Words) => return bruh_papers::text::words(path).map(|t| parse(&t)),
        Some(bruh_papers::Kind::Slides) => return bruh_papers::office::slides(path).map(|all| parse(&all.iter().enumerate().map(|(n, t)| tf!("## Diapositiva {}\n\n{t}", n + 1, t = t)).collect::<Vec<_>>().join("\n\n---\n\n"))),
        _ => {}
    }
    if matches!(extension(path).as_str(), "html" | "htm") { return page(path, size); }
    if size >= 2_000_000 { return Err(t!("Es demasiado grande para leerlo aquí. Ábrelo en su app.").into()); }
    let data = std::fs::read(path).map_err(|e| super::files::FileError::from(e).message(path))?;
    let text = String::from_utf8(data).unwrap_or_else(|e| e.into_bytes().iter().map(|&b| b as char).collect());
    if let Some(language) = code::language(path) { return Ok(lines(&text, language)); }
    Ok(match extension(path).as_str() { "txt" => paragraphs(&text), end if MARKDOWN.contains(&end) => parse(&text), _ => lines(&text, "") })
}
/// The code of a page. What weighs in one are the pictures and the sounds it carries as letters, that nobody reads: their place says
/// how much each takes, and the rest of it is read however heavy the file is.
fn page(path: &Path, size: u64) -> Result<Vec<Part>, String> {
    if size > 200_000_000 { return Err(t!("Es demasiado grande para leerlo aquí. Ábrelo en su app.").into()); }
    let data = std::fs::read(path).map_err(|e| super::files::FileError::from(e).message(path))?;
    let mut text = folded(&String::from_utf8_lossy(&data));
    if text.len() > 2_000_000 {
        let end = (0..=2_000_000).rev().find(|n| text.is_char_boundary(*n)).unwrap_or(0);
        text.truncate(end);
        // A line of a million letters cannot be laid out.
        text = text.lines().map(|l| if l.chars().count() > 4000 { l.chars().take(4000).chain(['…']).collect() } else { l.to_owned() }).collect::<Vec<_>>().join("\n");
        text.push_str(&format!("\n<!-- {} -->", t!("El código sigue: ábrelo en su app para verlo entero.")));
    }
    Ok(lines(&text, "html"))
}
fn folded(text: &str) -> String {
    static DATA: LazyLock<Regex> = LazyLock::new(|| re(r"(;base64,)([a-z0-9+/=]{200,})"));
    DATA.replace_all(text, |c: &Captures| format!("{}…{}…", &c[1], super::files::weight(c[2].len() as u64 * 3 / 4))).into_owned()
}
/// Plain text by paragraphs, so a citation can go to one. A long run without blank lines is cut every few lines.
fn paragraphs(text: &str) -> Vec<Part> {
    let mut out = vec![];
    let (mut now, mut count) = (String::new(), 0);
    for line in text.lines() {
        if (line.trim().is_empty() || count == 12) && !now.is_empty() { out.push(Part::new(Kind::Text, std::mem::take(&mut now))); count = 0; }
        if line.trim().is_empty() { continue; }
        if !now.is_empty() { now.push('\n'); }
        now.push_str(line);
        count += 1;
    }
    if !now.is_empty() { out.push(Part::new(Kind::Text, now)); }
    out
}
/// The lines of a file, each with its colours.
pub fn lines(text: &str, language: &str) -> Vec<Part> {
    let spans = code::ink(text, language, 400_000);
    let mut out = vec![];
    let (mut start, mut first) = (0, 0);
    for (n, line) in text.split('\n').enumerate() {
        let end = start + line.len();
        let line = line.strip_suffix('\r').unwrap_or(line);
        while first < spans.len() && spans[first].0.end <= start { first += 1; }
        let mut part = Part::new(Kind::Source, line);
        part.line = n + 1;
        part.spans = spans[first..].iter().take_while(|s| s.0.start < end).filter_map(|(r, t)| {
            let (a, b) = (r.start.max(start) - start, r.end.min(start + line.len()).saturating_sub(start));
            (a < b).then_some((a..b, *t))
        }).collect();
        out.push(part);
        start = end + 1;
    }
    // The empty line after the last newline is not a line of the file.
    if out.len() > 1 && out.last().is_some_and(|p| p.text.is_empty()) { out.pop(); }
    out
}

fn re(pattern: &str) -> Regex { Regex::new(&format!("(?i){pattern}")).expect("pattern") }
macro_rules! rule { ($name:ident, $pattern:expr) => { static $name: LazyLock<Regex> = LazyLock::new(|| re($pattern)); } }
rule!(BADGE, r"\[!\[([^\]]*)\]\([^)]*\)\]\(([^)\s]+)[^)]*\)");
rule!(PICTURE, r#"!\[([^\]]*)\]\(\s*<?([^)\s>]+)>?(?:\s+=?["'\d][^)]*)?\)(?:\{[^}]*\})?"#);
rule!(IMAGE, r"<img\b[^>]*>");
rule!(ANCHOR, r#"<a\b[^>]*href\s*=\s*["']([^"']+)["'][^>]*>(.*?)</a>"#);
rule!(REFERENCE, r"\[([^\]]+)\]\[([^\]]*)\]");
rule!(LISTED, r"^([-*+]|\d{1,3}[.)])\s+");
rule!(ALT, r#"\balt\s*=\s*["']([^"']*)["']"#);
rule!(SRC, r#"\bsrc\s*=\s*["']([^"']*)["']"#);
rule!(WIDTH, r#"\bwidth\s*=\s*["']([^"']*)["']"#);
rule!(HEADING, r"<h([1-6])\b[^>]*>");
rule!(EMPTY, r"\[\s*\]\([^)]*\)");
rule!(HASHES, r"\s+#+$");
rule!(DEFINED, r"^\[([^\]^][^\]]*)\]:\s*<?([^\s>]+)>?");
rule!(FOOTNOTE, r"^\[\^([^\]]+)\]:\s*(.*)$");
static TAGS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| [(r"<br\s*/?>", " "), (r"<hr\s*/?>", "---"), (r"</?(strong|b)>", "**"), (r"</?(em|i)>", "*"), (r"</?(code|kbd)>", "`"), (r"<li\b[^>]*>", "- "),
    (r"</?(p|div|span|center|details|summary|sub|sup|picture|source|table|tr|td|th|thead|tbody|ul|ol|li|u|small|video|figure|figcaption|section|font|h[1-6])\b[^>]*>", "")].map(|(p, n)| (re(p), n)).into());

/// The few HTML tags that documents use, as Markdown. What is inside code stays as it is.
fn plain(line: &str) -> String {
    if !line.contains('<') { return line.to_owned(); }
    let pieces: Vec<&str> = line.split('`').collect();
    let even = pieces.len() % 2 == 1;
    pieces.iter().enumerate().map(|(i, piece)| {
        if !(!even || i % 2 == 0) || !piece.contains('<') { return (*piece).to_owned(); }
        let attribute = |r: &Regex, tag: &str| r.captures(tag).map(|c| c[1].to_owned());
        let mut text = IMAGE.replace_all(piece, |c: &Captures| format!("![{}]({}){}", attribute(&ALT, &c[0]).unwrap_or_default(), attribute(&SRC, &c[0]).unwrap_or_default().replace(' ', "%20"), attribute(&WIDTH, &c[0]).map(|w| format!("{{{w}}}")).unwrap_or_default())).into_owned();
        text = ANCHOR.replace_all(&text, |c: &Captures| format!("[{}]({})", &c[2], &c[1])).into_owned();
        text = HEADING.replace_all(&text, |c: &Captures| format!("{} ", "#".repeat(c[1].parse().unwrap_or(1)))).into_owned();
        for (rule, new) in TAGS.iter() { text = rule.replace_all(&text, *new).into_owned(); }
        text
    }).collect::<Vec<_>>().join("`")
}
/// Takes the pictures of the disk out of a line. The ones on the web stay as links: opening a document must not call anyone.
pub fn pictures(line: &str) -> (String, Vec<Picture>) {
    if !line.contains("![") { return (line.to_owned(), vec![]); }
    let mut found = vec![];
    let remote = |s: &str| s.contains("://") || s.starts_with("//") || s.starts_with("data:");
    let text = BADGE.replace_all(line, |c: &Captures| if c[0].contains("](http") { format!("[{}]({})", if c[1].is_empty() { &c[2] } else { &c[1] }, &c[2]) } else { c[0].to_owned() });
    let text = PICTURE.replace_all(&text, |c: &Captures| {
        let (name, source) = (c[1].to_owned(), c[2].to_owned());
        if remote(&source) { return if name.is_empty() || source.starts_with("data:") { name } else { format!("[{name}]({source})") }; }
        let width = c[0].ends_with('}').then(|| c[0].rsplit('{').next().and_then(|w| w.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok())).flatten();
        found.push(Picture { name, source, width });
        String::new()
    });
    (EMPTY.replace_all(&text, "").trim().to_owned(), found)
}
fn dashes(line: &str) -> bool { line.contains('-') && line.contains('|') && line.chars().all(|c| "|-: \t".contains(c)) }

pub fn parse(raw: &str) -> Vec<Part> {
    let raw = raw.replace("\r\n", "\n");
    let mut lines: Vec<&str> = raw.split('\n').collect();
    // The data some tools write before the text.
    if lines.first() == Some(&"---") { if let Some(end) = lines.iter().skip(1).position(|l| *l == "---").map(|i| i + 1) { if end < 60 { lines.drain(..=end); } } }
    let links: HashMap<String, String> = lines.iter().filter_map(|l| DEFINED.captures(l).map(|c| (c[1].to_lowercase(), c[2].to_owned()))).collect();
    let mut parts: Vec<Part> = vec![];
    let (mut fence, mut margin, mut comment, mut open, mut blank, mut i) = (String::new(), 0, false, false, true, 0);
    while i < lines.len() {
        let row = lines[i];
        i += 1;
        let mut line = row.trim().to_owned();
        let lead: usize = row.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum();
        if !fence.is_empty() {
            if line.starts_with(&fence) && line.chars().all(|c| Some(c) == fence.chars().next()) { fence.clear(); blank = true; continue; }
            if let Some(last) = parts.last_mut() {
                if !last.text.is_empty() { last.text.push('\n'); }
                last.text.push_str(&row[margin.min(row.chars().take_while(|c| *c == ' ').count())..]);
            }
            continue;
        }
        if comment || line.starts_with("<!--") {
            comment = !line.contains("-->");
            if let Some(end) = line.find("-->") { line = line[end + 3..].trim().to_owned(); }
            if comment || line.is_empty() { continue; }
        }
        if line.starts_with("```") || line.starts_with("~~~") {
            let sign = line.chars().next().unwrap();
            fence = line.chars().take_while(|&c| c == sign).collect();
            (margin, open) = (lead, false);
            let name: String = line.trim_start_matches(sign).trim().chars().take_while(|c| c.is_alphanumeric() || "+#-".contains(*c)).collect();
            parts.push(Part::new(Kind::Code(name.to_lowercase()), ""));
            continue;
        }
        if line.is_empty() { open = false; blank = true; continue; }
        if let Some(formula) = find::display(&lines[i - 1..]).filter(|f| f.closed) {
            let mut part = Part::new(Kind::Math, formula.tex);
            part.indent = match parts.last() { Some(Part { kind: Kind::Item(_), indent, .. }) if lead >= 2 => indent + 1, _ => 0 };
            parts.push(part);
            (i, open, blank) = (i + formula.lines - 1, false, false);
            continue;
        }
        if lead >= 4 && blank && !matches!(parts.last(), Some(Part { kind: Kind::Item(_), .. })) {
            let code: String = row.chars().skip(if row.starts_with('\t') { 1 } else { 4 }).collect();
            match parts.last_mut() { Some(last) if last.kind == Kind::Code(" ".into()) => { last.text.push('\n'); last.text.push_str(&code); } _ => parts.push(Part::new(Kind::Code(" ".into()), code)) }
            continue;
        }
        blank = false;
        let mut quoted = false;
        while line.starts_with('>') { quoted = true; line = line[1..].trim().to_owned(); }
        if line.is_empty() { open = false; continue; }
        if !links.is_empty() {
            if DEFINED.is_match(&line) { continue; }
            line = REFERENCE.replace_all(&line, |c: &Captures| links.get(&(if c[2].is_empty() { &c[1] } else { &c[2] }).to_lowercase()).map_or(c[0].to_owned(), |to| format!("[{}]({to})", &c[1]))).into_owned();
        }
        line = plain(&line).trim().to_owned();
        if line.is_empty() { continue; }
        // A line of signs under a text makes it a heading.
        if open && parts.last().is_some_and(|p| p.kind == Kind::Text) && line.len() > 2 && (line.chars().all(|c| c == '=') || line.chars().all(|c| c == '-')) {
            parts.last_mut().unwrap().kind = Kind::Heading(if line.starts_with('=') { 1 } else { 2 });
            open = false;
            continue;
        }
        let bare: String = line.chars().filter(|c| *c != ' ').collect();
        if bare.len() > 2 { if let Some(sign) = bare.chars().next() { if "-*_".contains(sign) && bare.chars().all(|c| c == sign) { parts.push(Part::new(Kind::Rule, "")); open = false; continue; } } }
        if line.contains('|') && i < lines.len() && dashes(lines[i].trim()) {
            let mut rows = vec![find::cells(&line)];
            i += 1;
            while i < lines.len() && lines[i].contains('|') { rows.push(find::cells(&plain(lines[i]))); i += 1; }
            let mut part = Part::new(Kind::Table(rows), "");
            part.quoted = quoted;
            parts.push(part);
            open = false;
            continue;
        }
        // A footnote stands as a point of its own, under the mark the text calls it by.
        if let Some(c) = FOOTNOTE.captures(&line) {
            let mut p = Part::new(Kind::Item(format!("[{}]", &c[1])), c[2].to_owned());
            p.quoted = quoted;
            parts.push(p);
            open = false;
            continue;
        }
        let hashes = line.chars().take_while(|&c| c == '#').count();
        let hard = row.ends_with("  ") || row.ends_with('\\');
        if hard && line.ends_with('\\') { line.pop(); }
        let (text, found) = pictures(&line);
        'words: {
            if text.is_empty() { break 'words; }
            if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
                let title = HASHES.replace(text.trim_start_matches('#').trim(), "").into_owned();
                if !title.is_empty() { let mut p = Part::new(Kind::Heading(hashes), title); p.quoted = quoted; parts.push(p); }
                open = false;
            } else if let Some(m) = LISTED.find(&text) {
                let mut mark = m.as_str().trim().to_owned();
                let mut rest = text[m.end()..].to_owned();
                if mark.len() == 1 { mark = "•".into(); }
                for (boxed, sign) in [("[ ] ", "☐"), ("[x] ", "☑"), ("[X] ", "☑")] { if rest.starts_with(boxed) { mark = sign.into(); rest = rest[4..].to_owned(); } }
                let mut p = Part::new(Kind::Item(mark), rest);
                (p.indent, p.quoted) = ((lead / 2).min(4), quoted);
                parts.push(p);
                open = !hard;
            } else if open && parts.last().is_some_and(|p| p.quoted == quoted) {
                // Lines that follow each other are one paragraph.
                let last = parts.last_mut().unwrap();
                last.text.push(' ');
                last.text.push_str(&text);
                open = !hard;
            } else {
                // What goes on under a point of a list stays with it.
                let indent = match parts.last() { Some(Part { kind: Kind::Item(_), indent, .. }) if lead >= 2 => indent + 1, _ => 0 };
                let mut p = Part::new(Kind::Text, text.clone());
                (p.indent, p.quoted) = (indent, quoted);
                parts.push(p);
                open = !hard;
            }
        }
        if !found.is_empty() { let mut p = Part::new(Kind::Pictures(found), ""); p.quoted = quoted; parts.push(p); open = false; }
    }
    parts.retain(|p| !matches!(p.kind, Kind::Code(_)) || !p.text.is_empty());
    for part in &mut parts {
        if let Kind::Code(language) = &part.kind && let Some(tex) = find::fenced(language, &part.text).map(str::to_owned) { (part.kind, part.text) = (Kind::Math, tex); }
    }
    parts
}

#[cfg(test)]
mod tests {
    // The same case as `Tests/Smoke/Smoke.swift`.
    use super::{Kind, Picture, lines, parse, pictures, readable};
    use std::path::Path;
    #[test]
    fn documents_are_read_as_in_the_swift_app() {
        let doc = parse("---\ntitle: x\n---\n<!-- nota\nlarga -->\n<h1 align=\"center\">Hola</h1>\n<p align=\"center\"><img src=\"a b.png\" width=\"128\" alt=\"Logo\"></p>\n\nUna línea\nque sigue con `<p>`.\n\n- uno\n  - dos\n    sigue\n1. [x] hecho\n\n> cita\n> junta\n\nTítulo\n---\n\n| A | B |\n|---|:-:|\n| ![c](c.png) | x \\| y |\n\n```swift\n# no\n\nlet a = 1\n```\n***\nVer [guía][g] y ![web](https://x.test/a.png)\n[g]: docs/guia.md\n");
        let item = |m: &str| Kind::Item(m.into());
        let kinds = [Kind::Heading(1), Kind::Pictures(vec![Picture { name: "Logo".into(), source: "a%20b.png".into(), width: Some(128.0) }]), Kind::Text, item("•"), item("•"), item("☑"), Kind::Text, Kind::Heading(2),
            Kind::Table(vec![vec!["A".into(), "B".into()], vec!["![c](c.png)".into(), "x | y".into()]]), Kind::Code("swift".into()), Kind::Rule, Kind::Text];
        assert_eq!(doc.iter().map(|p| p.kind.clone()).collect::<Vec<_>>(), kinds);
        assert!(doc[0].text == "Hola" && doc[2].text == "Una línea que sigue con `<p>`." && doc[4].text == "dos sigue" && doc[4].indent == 1 && doc[6].quoted && doc[6].text == "cita junta");
        assert!(doc[9].text == "# no\n\nlet a = 1" && doc[11].text == "Ver [guía](docs/guia.md) y [web](https://x.test/a.png)", "{doc:?}");
        assert_eq!(pictures("[![ci](https://x.test/b.svg)](https://x.test)").0, "[ci](https://x.test)");
        assert!(readable(Path::new("/a/README.MD")) && !readable(Path::new("/a/x.png")));
        let maths = parse("Sea:\n$$\nx \\\\\ny\n$$\n\n```math\nz\n```\n| $|a|$ | b \\| c |\n|--|--|\n$$ de la shell");
        assert_eq!(maths.iter().map(|p| (p.kind.clone(), p.text.as_str())).collect::<Vec<_>>(),
            [(Kind::Text, "Sea:"), (Kind::Math, "x \\\\\ny"), (Kind::Math, "z"), (Kind::Table(vec![vec!["$|a|$".into(), "b | c".into()]]), ""), (Kind::Text, "$$ de la shell")]);
        let notes = parse("Ver[^1].\n\n[^1]: La nota.\n[^dos]: Otra.");
        assert_eq!(notes.iter().map(|p| (p.kind.clone(), p.text.as_str())).collect::<Vec<_>>(), [(Kind::Text, "Ver[^1]."), (Kind::Item("[1]".into()), "La nota."), (Kind::Item("[dos]".into()), "Otra.")]);
        assert!(parse("").is_empty() && parse("```").is_empty() && parse("a\n\n    codigo").last().unwrap().kind == Kind::Code(" ".into()));
        let code = lines("let a = 1\n// b\n", "swift");
        assert!(code.len() == 2 && code[1].line == 2 && code[1].spans.len() == 1);
    }
}
