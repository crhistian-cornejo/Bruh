//! The words of a Word document or of some slides, as Markdown.
use crate::Done;
use quick_xml::{Reader, events::{BytesStart, Event}};
use std::{fs::File, io::Read, path::Path};

/// A file that says it is small may unfold into something huge: the most of one piece, and of all the pieces of a document.
const MOST: u64 = 40_000_000;
pub(crate) const WHOLE: usize = 80_000_000;

pub(crate) fn piece(zip: &mut zip::ZipArchive<File>, name: &str) -> Option<String> {
    let mut out = vec![];
    zip.by_name(name).ok()?.take(MOST).read_to_end(&mut out).ok()?;
    Some(String::from_utf8_lossy(&out).into_owned())
}
pub(crate) fn open(path: &Path) -> Done<zip::ZipArchive<File>> {
    zip::ZipArchive::new(File::open(path).map_err(|_| t!("El archivo ya no está donde estaba."))?).map_err(|_| t!("El documento está dañado o tiene contraseña.").into())
}
pub fn words(path: &Path) -> Done<String> {
    let xml = piece(&mut open(path)?, "word/document.xml").ok_or(t!("El documento está dañado."))?;
    Ok(markdown(&xml))
}
/// Each slide with its texts.
pub fn slides(path: &Path) -> Done<Vec<String>> {
    let mut zip = open(path)?;
    let mut names: Vec<(usize, String)> = zip.file_names().flatten().filter_map(|n| Some((n.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?.parse().ok()?, n.to_string()))).collect();
    names.sort();
    if names.is_empty() { return Err(t!("No hay ninguna diapositiva dentro.").into()); }
    let (mut out, mut read) = (vec![], 0);
    for (_, name) in names.into_iter().take(2_000) {
        let Some(xml) = piece(&mut zip, &name) else { continue };
        read += xml.len();
        if read > WHOLE { return Err(t!("La presentación es demasiado grande para leerla aquí.").into()); }
        out.push(markdown(&xml));
    }
    Ok(out)
}
pub(crate) fn value(e: &BytesStart, name: &str) -> Option<String> { e.attributes().flatten().find(|a| a.key.local_name().as_ref() == name).map(|a| a.value.into_owned()) }

/// Both kinds name their paragraphs, runs and tables alike once the prefix is left out.
fn markdown(xml: &str) -> String {
    let mut reader = Reader::from_str(xml);
    let mut out = String::new();
    let (mut line, mut head, mut item, mut bold, mut open, mut said) = (String::new(), 0usize, None::<usize>, false, false, false);
    let mut table: Vec<Vec<String>> = vec![];
    let mut deep = 0u32;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if matches!(e.local_name().as_ref(), "pStyle" | "numPr" | "ilvl" | "b" | "tab" | "br" | "type") => match e.local_name().as_ref() {
                "pStyle" => { let v = value(&e, "val").unwrap_or_default().to_lowercase(); if v == "title" || v == "ttulo" { head = 1 } else if v.starts_with("heading") || v.starts_with("ttulo") { head = v.chars().last().and_then(|c| c.to_digit(10)).unwrap_or(1) as usize } }
                "numPr" => item = Some(0),
                "ilvl" => item = value(&e, "val").and_then(|v| v.parse().ok()).or(Some(0)),
                "b" => bold = !matches!(value(&e, "val").as_deref(), Some("0" | "false")),
                _ if deep > 0 => line.push(' '),
                "tab" => line.push('\t'),
                "br" => line.push('\n'),
                _ => {}
            },
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                "p" => { if deep == 0 { line.clear(); } else if !line.is_empty() { line.push(' '); } (head, item, open) = (0, None, false); }
                "r" => bold = false,
                "rPr" => bold = value(&e, "b").as_deref() == Some("1"),
                "t" => said = true,
                "tbl" => { deep += 1; if deep == 1 { table.clear(); } }
                "tr" if deep == 1 => table.push(vec![]),
                "tc" if deep == 1 => line.clear(),
                _ => {}
            },
            Ok(Event::Text(t)) if said => add(&mut line, &t, bold && head == 0 && deep == 0, &mut open),
            Ok(Event::GeneralRef(r)) if said => {
                let c = r.resolve_char_ref().ok().flatten().map(String::from).unwrap_or_else(|| match r.as_ref() { "amp" => "&", "lt" => "<", "gt" => ">", "quot" => "\"", "apos" => "'", _ => "" }.into());
                line.push_str(&c);
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                "t" => said = false,
                "p" if deep == 0 => {
                    if open { line.push_str("**"); }
                    let text = line.trim();
                    if !text.is_empty() {
                        match (head, item) {
                            (n @ 1.., _) => out.push_str(&format!("{} {text}\n\n", "#".repeat(n.min(6)))),
                            (_, Some(n)) => out.push_str(&format!("{}- {text}\n", "  ".repeat(n.min(6)))),
                            _ => { if !out.is_empty() && !out.ends_with("\n\n") { out.push('\n'); } out.push_str(text); out.push_str("\n\n"); }
                        }
                    }
                    line.clear();
                }
                "tc" if deep == 1 => { if let Some(row) = table.last_mut() { row.push(line.trim().replace('|', "\\|").replace('\n', " ")); } line.clear(); }
                "tbl" => {
                    deep = deep.saturating_sub(1);
                    if deep == 0 && !table.is_empty() {
                        let wide = table.iter().map(Vec::len).max().unwrap_or(0);
                        if !out.is_empty() && !out.ends_with("\n\n") { out.push('\n'); }
                        for (n, row) in table.iter().enumerate() {
                            out.push_str(&format!("| {} |\n", (0..wide).map(|i| row.get(i).map_or("", String::as_str)).collect::<Vec<_>>().join(" | ")));
                            if n == 0 { out.push_str(&format!("|{}\n", "---|".repeat(wide))); }
                        }
                        out.push('\n');
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out.trim_end().to_owned()
}
fn add(line: &mut String, text: &str, bold: bool, open: &mut bool) {
    if bold != *open && !text.trim().is_empty() {
        if bold { line.push_str("**"); } else { let end = line.trim_end().len(); let rest = line.split_off(end); line.push_str("**"); line.push_str(&rest); }
        *open = bold;
    }
    line.push_str(text);
}

#[cfg(test)]
mod tests {
    use super::markdown;
    #[test]
    fn a_document_becomes_markdown() {
        let xml = r#"<w:document><w:body><w:p><w:pPr><w:pStyle w:val="Heading2"/></w:pPr><w:r><w:t>Ventas &amp; más</w:t></w:r></w:p>
        <w:p><w:r><w:t xml:space="preserve">Sube un </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">12 % </w:t></w:r><w:r><w:t>este mes</w:t></w:r></w:p>
        <w:p><w:pPr><w:numPr><w:ilvl w:val="1"/></w:numPr></w:pPr><w:r><w:t>Uno</w:t></w:r></w:p>
        <w:tbl><w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p><w:p><w:r><w:t>C</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:body></w:document>"#;
        assert_eq!(markdown(xml), "## Ventas & más\n\nSube un **12 %** este mes\n\n  - Uno\n\n| A | B C |\n|---|---|");
    }
}
