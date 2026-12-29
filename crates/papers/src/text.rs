//! The words of everything that is read as running text: Word, OpenDocument, RTF, EPUB, and plain, Markdown or HTML files. What a
//! document says is data: it is never followed, only read. Every read has a ceiling.
use crate::{Done, office};
use quick_xml::{Reader, events::Event};
use std::{fs::File, io::Read, path::Path};

/// The most of a file of plain text that is read.
const PLAIN: u64 = 20_000_000;

pub fn words(path: &Path) -> Done<String> {
    let end = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let said = match end.as_str() {
        "docx" | "docm" => office::words(path)?,
        "odt" => odt(&office::piece(&mut office::open(path)?, "content.xml").ok_or(t!("El documento está dañado."))?),
        "epub" => epub(path)?,
        "rtf" => rtf(&bytes(path)?),
        "html" | "htm" | "xhtml" => html(&decoded(bytes(path)?)),
        _ => decoded(bytes(path)?),
    };
    Ok(said)
}
fn bytes(path: &Path) -> Done<Vec<u8>> {
    let mut out = vec![];
    File::open(path).map_err(|_| t!("El archivo ya no está donde estaba."))?.take(PLAIN + 1).read_to_end(&mut out).map_err(|e| e.to_string())?;
    if out.len() as u64 > PLAIN { return Err(t!("Es demasiado grande para leerlo aquí.").into()); }
    Ok(out)
}
/// UTF-8, UTF-16 with its mark, or the old one of one byte per letter.
pub fn decoded(data: Vec<u8>) -> String {
    let wide = |rest: &[u8], big: bool| String::from_utf16_lossy(&rest.chunks_exact(2).map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect::<Vec<_>>());
    match data.as_slice() {
        [0xff, 0xfe, rest @ ..] => wide(rest, false),
        [0xfe, 0xff, rest @ ..] => wide(rest, true),
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8(data).unwrap_or_else(|e| e.into_bytes().iter().map(|&b| latin(b)).collect()),
    }
}
/// Windows-1252, which is what old files without a mark mostly are.
fn latin(b: u8) -> char {
    const HIGH: [char; 32] = ['€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ'];
    if (0x80..0xa0).contains(&b) { HIGH[(b - 0x80) as usize] } else { b as char }
}

/// Paragraphs, headings, lists and tables of an OpenDocument text.
fn odt(xml: &str) -> String {
    let mut reader = Reader::from_str(xml);
    let mut out = String::new();
    let (mut line, mut head, mut list, mut cells, mut row, mut skip) = (String::new(), 0usize, 0usize, 0usize, Vec::<String>::new(), 0usize);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                // Deleted text and comments are not what the document says.
                "tracked-changes" | "annotation" => skip += 1,
                "h" => head = office::value(&e, "outline-level").and_then(|v| v.parse().ok()).unwrap_or(1),
                "list" => list += 1,
                "table-cell" => cells += 1,
                _ => {}
            },
            Ok(Event::Empty(e)) => match e.local_name().as_ref() {
                "s" => line.push_str(&" ".repeat(office::value(&e, "c").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).min(80))),
                "tab" => line.push('\t'),
                "line-break" => line.push('\n'),
                _ => {}
            },
            Ok(Event::Text(t)) if skip == 0 => line.push_str(&t),
            Ok(Event::GeneralRef(r)) if skip == 0 => line.push_str(&r.resolve_char_ref().ok().flatten().map(String::from).unwrap_or_else(|| entity(&r))),
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                "tracked-changes" | "annotation" => { skip = skip.saturating_sub(1); }
                "p" | "h" if cells > 0 => line.push(' '),
                "p" | "h" => {
                    let text = line.trim();
                    if !text.is_empty() {
                        if head > 0 { out.push_str(&format!("{} {text}\n\n", "#".repeat(head.min(6)))); }
                        else if list > 0 { out.push_str(&format!("{}- {text}\n", "  ".repeat((list - 1).min(6)))); }
                        else { if !out.is_empty() && !out.ends_with("\n\n") { out.push('\n'); } out.push_str(text); out.push_str("\n\n"); }
                    }
                    (head, line) = (0, String::new());
                }
                "list" => list = list.saturating_sub(1),
                "table-cell" => { cells = cells.saturating_sub(1); row.push(line.trim().replace('|', "\\|").replace('\n', " ")); line.clear(); }
                "table-row" => { if row.iter().any(|c| !c.is_empty()) { out.push_str(&format!("| {} |\n", row.join(" | "))); } row.clear(); }
                "table" => out.push('\n'),
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out.trim_end().to_owned()
}

/// The chapters of a book in the order of its spine. Only names inside the zip are followed, never the disk.
fn epub(path: &Path) -> Done<String> {
    let mut zip = office::open(path)?;
    let broken = t!("El libro está dañado o protegido.");
    let container = office::piece(&mut zip, "META-INF/container.xml").ok_or(broken)?;
    let package = attributes(&container, "rootfile").into_iter().find_map(|a| get(&a, "full-path")).ok_or(broken)?;
    let opf = office::piece(&mut zip, &package).ok_or(broken)?;
    let base = package.rsplit_once('/').map_or("", |p| p.0);
    let items: std::collections::HashMap<String, String> = attributes(&opf, "item").into_iter().filter_map(|a| Some((get(&a, "id")?, get(&a, "href")?))).collect();
    let (mut out, mut read) = (String::new(), 0usize);
    for href in attributes(&opf, "itemref").into_iter().filter_map(|a| get(&a, "idref")).filter_map(|id| items.get(&id)).take(2_000) {
        let Some(chapter) = office::piece(&mut zip, &inside(base, href)) else { continue };
        read += chapter.len();
        if read > office::WHOLE { return Err(t!("El libro es demasiado grande para leerlo aquí.").into()); }
        let text = html(&chapter);
        if !text.is_empty() { out.push_str(&text); out.push_str("\n\n"); }
    }
    Ok(out.trim_end().to_owned())
}
fn get(all: &[(String, String)], name: &str) -> Option<String> { all.iter().find(|a| a.0 == name).map(|a| a.1.clone()) }
/// The attributes of every element of that name.
fn attributes(xml: &str, element: &str) -> Vec<Vec<(String, String)>> {
    let mut reader = Reader::from_str(xml);
    let mut out = vec![];
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if e.local_name().as_ref() == element => out.push(e.attributes().flatten().map(|a| (a.key.local_name().as_ref().to_owned(), a.value.into_owned())).collect()),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}
/// The name in the zip of a link found in the folder `base`. `..` never leaves it.
fn inside(base: &str, href: &str) -> String {
    let href = href.split(['#', '?']).next().unwrap_or("");
    let mut bytes = vec![];
    let mut at = 0;
    while at < href.len() {
        match href.get(at + 1..at + 3).and_then(|h| u8::from_str_radix(h, 16).ok()).filter(|_| href.as_bytes()[at] == b'%') { Some(b) => { bytes.push(b); at += 3; } None => { bytes.push(href.as_bytes()[at]); at += 1; } }
    }
    let href = String::from_utf8_lossy(&bytes);
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for part in href.split('/') { match part { "" | "." => {} ".." => { parts.pop(); } p => parts.push(p) } }
    parts.join("/")
}

fn entity(name: &str) -> String {
    match name {
        "amp" => "&", "lt" => "<", "gt" => ">", "quot" => "\"", "apos" => "'", "nbsp" => " ", "aacute" => "á", "eacute" => "é", "iacute" => "í", "oacute" => "ó", "uacute" => "ú", "ntilde" => "ñ", "uuml" => "ü",
        "Aacute" => "Á", "Eacute" => "É", "Iacute" => "Í", "Oacute" => "Ó", "Uacute" => "Ú", "Ntilde" => "Ñ", "iquest" => "¿", "iexcl" => "¡", "mdash" => "—", "ndash" => "–", "hellip" => "…", "laquo" => "«", "raquo" => "»",
        "ldquo" => "“", "rdquo" => "”", "lsquo" => "‘", "rsquo" => "’", "copy" => "©", "deg" => "°", "euro" => "€", "times" => "×", "middot" => "·", "bull" => "•",
        _ => "",
    }.into()
}
/// What a page says, without its code, its styles or its comments. Real pages are rarely well formed, so it is read by hand.
pub fn html(text: &str) -> String {
    let mut out = String::new();
    let (mut rest, mut pre) = (text, false);
    let gap = |out: &mut String, lines: usize| {
        let end = out.trim_end_matches(' ').len();
        out.truncate(end);
        if !out.is_empty() { let have = out.len() - out.trim_end_matches('\n').len(); out.push_str(&"\n".repeat(lines.saturating_sub(have))); }
    };
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("<!--") { rest = after.find("-->").map_or("", |n| &after[n + 3..]); continue; }
        if rest.starts_with('<') && rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!' || c == '?') {
            let Some(close) = rest.find('>') else { break };
            let inner = &rest[1..close];
            rest = &rest[close + 1..];
            let ending = inner.starts_with('/');
            let name = inner.trim_start_matches('/').split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("").to_ascii_lowercase();
            match name.as_str() {
                "script" | "style" | "svg" | "template" | "head" if !ending && !inner.ends_with('/') => {
                    let stop = format!("</{name}");
                    let at = rest.as_bytes().windows(stop.len()).position(|w| w.eq_ignore_ascii_case(stop.as_bytes()));
                    rest = at.map_or("", |n| &rest[n..]);
                    rest = rest.find('>').map_or("", |n| &rest[n + 1..]);
                }
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => { gap(&mut out, 2); if !ending { out.push_str(&"#".repeat((name.as_bytes()[1] - b'0') as usize)); out.push(' '); } }
                "li" if !ending => { gap(&mut out, 1); out.push_str("- "); }
                "br" => out.push('\n'),
                "tr" => gap(&mut out, 1),
                "td" | "th" if ending => out.push_str(" | "),
                "pre" => { pre = !ending; gap(&mut out, 2); }
                "p" | "div" | "section" | "article" | "ul" | "ol" | "table" | "blockquote" | "body" | "nav" | "header" | "footer" => gap(&mut out, 2),
                _ => {}
            }
            continue;
        }
        let Some(c) = rest.chars().next() else { break };
        // Looked for only this near: a page full of loose `&` would be read to its end for each one.
        if c == '&' && let Some(end) = rest.bytes().take(11).position(|b| b == b';') {
            let name = &rest[1..end];
            let said = match name.strip_prefix('#') {
                Some(n) => n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32).map(String::from).unwrap_or_default(),
                None => entity(name),
            };
            if !said.is_empty() { out.push_str(&said); rest = &rest[end + 1..]; continue; }
        }
        rest = &rest[c.len_utf8()..];
        if !pre && c.is_whitespace() { if !out.is_empty() && !out.ends_with([' ', '\n']) { out.push(' '); } } else { out.push(c); }
    }
    out.trim().to_owned()
}

/// RTF by hand: the words, the breaks and the letters written as codes. What is not text (fonts, colours, pictures) is skipped.
pub fn rtf(data: &[u8]) -> String {
    let mut out: Vec<u16> = vec![];
    // Per open group: whether it is skipped, and how many letters stand in for a `\u`.
    let mut groups: Vec<(bool, usize)> = vec![];
    let (mut skip, mut uc, mut pending, mut at) = (false, 1usize, 0usize, 0);
    let put = |out: &mut Vec<u16>, c: char| { let mut two = [0; 2]; out.extend_from_slice(c.encode_utf16(&mut two)); };
    while at < data.len() {
        let b = data[at];
        at += 1;
        match b {
            b'{' => { if groups.len() < 1_000 { groups.push((skip, uc)); } }
            b'}' => { if let Some(g) = groups.pop() { (skip, uc) = g; } pending = 0; }
            b'\r' | b'\n' => {}
            b'\\' => {
                let Some(&next) = data.get(at) else { break };
                if next.is_ascii_alphabetic() {
                    let from = at;
                    while at < data.len() && data[at].is_ascii_alphabetic() && at - from < 32 { at += 1; }
                    let word = &data[from..at];
                    let number = at;
                    if data.get(at) == Some(&b'-') { at += 1; }
                    while at < data.len() && data[at].is_ascii_digit() && at - number < 11 { at += 1; }
                    let value: Option<i64> = std::str::from_utf8(&data[number..at]).ok().and_then(|n| n.parse().ok());
                    if data.get(at) == Some(&b' ') { at += 1; }
                    match word {
                        b"fonttbl" | b"colortbl" | b"stylesheet" | b"info" | b"pict" | b"object" | b"header" | b"footer" | b"listtable" | b"listoverridetable" | b"themedata" | b"datastore" | b"expandedcolortbl" | b"NeXTGraphic" => skip = true,
                        b"par" | b"line" | b"sect" | b"page" | b"row" if !skip => put(&mut out, '\n'),
                        b"tab" | b"cell" if !skip => put(&mut out, '\t'),
                        b"emdash" if !skip => put(&mut out, '—'), b"endash" if !skip => put(&mut out, '–'), b"bullet" if !skip => put(&mut out, '•'),
                        b"lquote" if !skip => put(&mut out, '‘'), b"rquote" if !skip => put(&mut out, '’'), b"ldblquote" if !skip => put(&mut out, '“'), b"rdblquote" if !skip => put(&mut out, '”'),
                        b"uc" => uc = value.unwrap_or(1).clamp(0, 16) as usize,
                        b"u" => { if let (false, Some(v)) = (skip, value) { out.push(v as u16); } pending = uc; }
                        b"bin" => at = at.saturating_add(value.unwrap_or(0).max(0) as usize),
                        _ => {}
                    }
                } else {
                    at += 1;
                    match next {
                        b'\'' => {
                            let code = data.get(at..at + 2).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
                            at += 2;
                            if pending > 0 { pending -= 1; } else if let (false, Some(code)) = (skip, code) { put(&mut out, latin(code)); }
                        }
                        b'*' => skip = true,
                        b'\\' | b'{' | b'}' => if !skip { put(&mut out, next as char) },
                        b'~' => if !skip { put(&mut out, ' ') },
                        // Apple writes a paragraph as a backslash at the end of the line.
                        b'\r' | b'\n' => if !skip { put(&mut out, '\n') },
                        _ => {}
                    }
                }
            }
            _ => if pending > 0 { pending -= 1; } else if !skip { put(&mut out, latin(b)) },
        }
    }
    String::from_utf16_lossy(&out).trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rtf_gives_its_words() {
        let text = rtf(br"{\rtf1\ansi{\fonttbl{\f0 Helvetica;}}{\*\expandedcolortbl;;}\f0 M\'e9todo y an\u225 ?lisis\par Segunda l\'ednea\
{\pict 0123}fin \{ok\}}");
        assert_eq!(text, "Método y análisis\nSegunda línea\nfin {ok}");
        assert_eq!(rtf(b"{\\rtf1 \\'"), "");
    }
    #[test]
    fn a_page_gives_what_it_says() {
        let page = "<html><head><title>x</title><style>p{}</style></head><body><h2>Uno &amp; dos</h2><p>Hola\n <b>mundo</b>&#33; 2 < 3</p><ul><li>a</li></ul><script>alert('<p>no</p>')</script><!-- no --></body></html>";
        assert_eq!(html(page), "## Uno & dos\n\nHola mundo! 2 < 3\n\n- a");
        assert_eq!(html("<p>sin cerrar <script>var a"), "sin cerrar");
    }
    #[test]
    fn a_link_never_leaves_the_book() {
        assert_eq!(inside("OEBPS/text", "../c%201.xhtml#a"), "OEBPS/c 1.xhtml");
        assert_eq!(inside("OEBPS", "../../../../etc/passwd"), "etc/passwd");
    }
    #[test]
    fn open_document_text() {
        let xml = r#"<office:document-content><office:body><office:text><text:tracked-changes><text:p>borrado</text:p></text:tracked-changes><text:h text:outline-level="2">Datos</text:h><text:p>Sube<text:s/>un <text:span>12 %</text:span></text:p><text:list><text:list-item><text:p>Uno</text:p></text:list-item></text:list><table:table><table:table-row><table:table-cell><text:p>A</text:p></table:table-cell><table:table-cell><text:p>B</text:p></table:table-cell></table:table-row></table:table></office:text></office:body></office:document-content>"#;
        assert_eq!(odt(xml), "## Datos\n\nSube un 12 %\n\n- Uno\n| A | B |");
    }
    #[test]
    fn old_letters_are_read() { assert_eq!(decoded(vec![b'a', 0xf1, b'o']), "año"); assert_eq!(decoded(vec![0xff, 0xfe, b'h', 0, b'i', 0]), "hi"); }
    #[test]
    fn a_page_full_of_loose_signs_is_read_at_once() {
        let started = std::time::Instant::now();
        assert_eq!(html(&"& ".repeat(400_000)).len(), 799_999);
        assert!(started.elapsed().as_secs() < 5);
        assert_eq!(html("ma&ntilde;ana &x;"), "mañana &x;");
    }
}
