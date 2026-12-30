//! What xl/styles.xml says of each style: how its numbers are shown, its colour and whether it may be changed.
use super::{format::Format, pack::Pack, xml::{attribute, yes}};
use quick_xml::{Reader, events::{BytesStart, Event}};
use std::{collections::HashMap, io::{Read, Seek}, sync::Arc};

#[derive(Clone, Debug)]
pub(crate) struct Style { pub format: Arc<Format>, pub bold: bool, pub fill: Option<u32>, /** `None` when each thing goes to its own side. */ pub right: Option<bool>, pub locked: bool }
impl Default for Style { fn default() -> Style { Style { format: Arc::default(), bold: false, fill: None, right: None, locked: true } } }

/// The colours of old workbooks, by their number.
const OLD: [u32; 64] = [0x000000, 0xffffff, 0xff0000, 0x00ff00, 0x0000ff, 0xffff00, 0xff00ff, 0x00ffff, 0x000000, 0xffffff, 0xff0000, 0x00ff00, 0x0000ff, 0xffff00, 0xff00ff, 0x00ffff,
    0x800000, 0x008000, 0x000080, 0x808000, 0x800080, 0x008080, 0xc0c0c0, 0x808080, 0x9999ff, 0x993366, 0xffffcc, 0xccffff, 0x660066, 0xff8080, 0x0066cc, 0xccccff, 0x000080, 0xff00ff, 0xffff00, 0x00ffff, 0x800080, 0x800000, 0x008080, 0x0000ff,
    0x00ccff, 0xccffff, 0xccffcc, 0xffff99, 0x99ccff, 0xff99cc, 0xcc99ff, 0xffcc99, 0x3366ff, 0x33cccc, 0x99cc00, 0xffcc00, 0xff9900, 0xff6600, 0x666699, 0x969696, 0x003366, 0x339966, 0x003300, 0x333300, 0x993300, 0x993366, 0x333399, 0x333333];

pub(crate) fn styles<R: Read + Seek>(pack: &mut Pack<R>) -> Vec<Style> {
    let book = pack.workbook.clone();
    let theme = pack.related(&book, "theme").pop().and_then(|r| pack.part(&r.1)).map(|xml| palette(&xml)).unwrap_or_default();
    pack.related(&book, "styles").pop().and_then(|r| pack.part(&r.1)).map(|xml| read(&xml, &theme)).unwrap_or_default()
}
fn read(xml: &str, theme: &[u32]) -> Vec<Style> {
    let (mut reader, mut deep) = (Reader::from_str(xml), Vec::<String>::new());
    let (mut codes, mut bolds, mut fills, mut out) = (HashMap::new(), Vec::<bool>::new(), Vec::<Option<u32>>::new(), vec![]);
    let (mut solid, mut ready) = (false, HashMap::<usize, Arc<Format>>::new());
    // With colours of its own, the ones by number would be wrong.
    let old: &[u32] = if xml.contains("indexedColors") { &[] } else { &OLD };
    loop {
        match reader.read_event() {
            Ok(event @ (Event::Start(_) | Event::Empty(_))) => {
                let closed = matches!(event, Event::Empty(_));
                let (Event::Start(e) | Event::Empty(e)) = event else { continue };
                let name = e.local_name().as_ref().to_owned();
                // A style for a condition has fonts and fills of its own, and they are not in these lists.
                let of = |list: &str| deep.get(1).is_some_and(|d| d == list);
                match name.as_str() {
                    "numFmt" if of("numFmts") => if let (Some(id), Some(code)) = (attribute(&e, "numFmtId").and_then(|n| n.parse::<usize>().ok()), attribute(&e, "formatCode")) { codes.insert(id, code); },
                    "font" if of("fonts") => bolds.push(false),
                    "b" if of("fonts") => if let Some(b) = bolds.last_mut() { *b = !matches!(attribute(&e, "val").as_deref(), Some("0" | "false")); },
                    "fill" if of("fills") => { fills.push(None); solid = false; }
                    "patternFill" if of("fills") => solid = attribute(&e, "patternType").as_deref() == Some("solid"),
                    "fgColor" if of("fills") && solid => if let Some(f) = fills.last_mut() { *f = colour(&e, theme, old); },
                    "xf" if of("cellXfs") => {
                        let id = |name: &str| attribute(&e, name).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
                        let format = ready.entry(id("numFmtId")).or_insert_with_key(|n| Arc::new(Format::new(*n, codes.get(n).map(String::as_str)))).clone();
                        out.push(Style { format, bold: bolds.get(id("fontId")).copied().unwrap_or(false), fill: fills.get(id("fillId")).copied().flatten(), right: None, locked: true });
                    }
                    "alignment" if of("cellXfs") => if let Some(s) = out.last_mut() { s.right = match attribute(&e, "horizontal").as_deref() { None | Some("general") => None, Some(side) => Some(side == "right") }; },
                    "protection" if of("cellXfs") => if let Some(s) = out.last_mut() { s.locked = attribute(&e, "locked").is_none() || yes(&e, "locked"); },
                    _ => {}
                }
                if !closed { deep.push(name); }
            }
            Ok(Event::End(_)) => { deep.pop(); }
            Ok(Event::Eof) | Err(_) => return out,
            _ => {}
        }
    }
}
fn hex(text: &str) -> Option<u32> { u32::from_str_radix(text.get(text.len().checked_sub(6)?..)?, 16).ok() }
fn colour(e: &BytesStart, theme: &[u32], old: &[u32]) -> Option<u32> {
    let base = if let Some(rgb) = attribute(e, "rgb") { hex(&rgb)? } else if let Some(n) = attribute(e, "theme") { *theme.get(n.parse::<usize>().ok()?)? } else { *old.get(attribute(e, "indexed")?.parse::<usize>().ok()?)? };
    Some(match attribute(e, "tint").and_then(|t| t.parse::<f64>().ok()) { Some(t) if t != 0.0 => tinted(base, t), _ => base })
}
/// The colours of the theme in the order the cells count them: each light one goes before its dark one.
fn palette(xml: &str) -> Vec<u32> {
    let (mut reader, mut out, mut inside) = (Reader::from_str(xml), vec![], false);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => match e.local_name().as_ref() {
                "clrScheme" => inside = true,
                "srgbClr" if inside => out.push(attribute(&e, "val").and_then(|v| hex(&v)).unwrap_or(0)),
                "sysClr" if inside => out.push(attribute(&e, "lastClr").and_then(|v| hex(&v)).unwrap_or(0)),
                _ => {}
            },
            Ok(Event::End(e)) if e.local_name().as_ref() == "clrScheme" => break,
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    if out.len() >= 4 { out.swap(0, 1); out.swap(2, 3); }
    out
}
/// Lighter or darker, as Excel does: only its light changes.
fn tinted(rgb: u32, tint: f64) -> u32 {
    let part = |n: u32| f64::from(rgb >> n & 0xff) / 255.0;
    let (r, g, b) = (part(16), part(8), part(0));
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let (light, far) = ((most + least) / 2.0, most - least);
    let full = if far == 0.0 { 0.0 } else { far / (1.0 - (2.0 * light - 1.0).abs()) };
    let hue = if far == 0.0 { 0.0 } else if most == r { ((g - b) / far).rem_euclid(6.0) } else if most == g { (b - r) / far + 2.0 } else { (r - g) / far + 4.0 };
    let light = if tint < 0.0 { light * (1.0 + tint.max(-1.0)) } else { light * (1.0 - tint.min(1.0)) + tint.min(1.0) };
    let c = (1.0 - (2.0 * light - 1.0).abs()) * full;
    let (x, m) = (c * (1.0 - (hue % 2.0 - 1.0).abs()), light - c / 2.0);
    let (r, g, b) = match hue as u32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    [r, g, b].iter().fold(0, |all, p| all << 8 | ((p + m) * 255.0).round().clamp(0.0, 255.0) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn styles_say_their_colour_and_their_weight() {
        let theme = palette(r#"<a:theme xmlns:a="a"><a:clrScheme name="x"><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="1F497D"/></a:dk2><a:lt2><a:srgbClr val="EEECE1"/></a:lt2><a:accent1><a:srgbClr val="4F81BD"/></a:accent1></a:clrScheme></a:theme>"#);
        assert_eq!(theme, [0xffffff, 0x000000, 0xeeece1, 0x1f497d, 0x4f81bd]);
        let all = read(r#"<styleSheet><numFmts><numFmt numFmtId="164" formatCode="0.0&quot; x&quot;"/></numFmts><fonts><font><sz val="11"/></font><font><b/></font><font><b val="0"/></font></fonts>
            <fills><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFFFCC00"/></patternFill></fill><fill><patternFill patternType="solid"><fgColor theme="4" tint="0.8"/></patternFill></fill><fill><patternFill patternType="solid"><fgColor indexed="22"/></patternFill></fill></fills>
            <cellStyleXfs><xf numFmtId="9"/></cellStyleXfs><cellXfs><xf/><xf numFmtId="164" fontId="1" fillId="1"><alignment horizontal="right"/><protection locked="0"/></xf><xf fontId="2" fillId="2"/><xf fillId="3"/></cellXfs><dxfs><dxf><font><b/></font></dxf></dxfs></styleSheet>"#, &theme);
        assert_eq!(all.iter().map(|s| (s.bold, s.fill, s.right, s.locked)).collect::<Vec<_>>(), [(false, None, None, true), (true, Some(0xffcc00), Some(true), false), (false, Some(0xdce6f2), None, true), (false, Some(0xc0c0c0), None, true)]);
        assert_eq!(all[1].format.show(2.0, false, bruh_lang::Lang::Es).unwrap(), "2,0 x");
    }
}
