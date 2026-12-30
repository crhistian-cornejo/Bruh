//! The layers of a design: every element of its HTML with an id a model can name, so it reads little and changes one part.
//! It walks the page by byte positions and rewrites only what it is asked to: everything else stays byte for byte.
use serde::Deserialize;
use serde_json::{Map, Value};
use std::{collections::{HashMap, HashSet}, ops::Range};

/// How deep an outline goes when nothing is said.
pub const DEPTH: usize = 8;
const LINES: usize = 400;
const FOUND: usize = 50;
const PREVIEW: usize = 48;
const VOID: [&str; 15] = ["area", "base", "br", "col", "embed", "hr", "img", "input", "keygen", "link", "meta", "param", "source", "track", "wbr"];
/// What is inside is not markup: a «</div>» in a script is only words.
const RAW: [&str; 4] = ["script", "style", "textarea", "title"];
/// They are not part of what is seen, so they are not listed. They can still be named (`head>style`).
const UNSEEN: [&str; 8] = ["head", "script", "style", "meta", "link", "title", "base", "noscript"];
/// HTML lets these go without their end tag.
const OPTIONAL: [&str; 12] = ["p", "li", "dt", "dd", "tr", "td", "th", "thead", "tbody", "tfoot", "option", "body"];
const BLOCKS: [&str; 30] = ["address", "article", "aside", "blockquote", "details", "div", "dl", "fieldset", "figcaption", "figure", "footer", "form", "h1", "h2", "h3", "h4", "h5", "h6", "header", "hr", "main", "menu", "nav", "ol", "p", "pre", "section", "table", "ul", "summary"];
const WHOLE: [&str; 3] = ["html", "head", "body"];

struct Attr { name: String, value: String, /// With the blanks before it.
    span: Range<usize> }
struct El {
    tag: String, attrs: Vec<Attr>, start: usize, inner: Range<usize>, end: usize,
    /// Where a new attribute goes.
    tail: usize,
    void: bool, parent: Option<usize>, children: Vec<usize>,
    /// The runs of text directly in it.
    words: Vec<Range<usize>>,
}
impl El { fn attr(&self, name: &str) -> Option<&Attr> { self.attrs.iter().find(|a| a.name == name) } }
struct Doc<'a> {
    html: &'a str, all: Vec<El>, ids: Vec<String>,
    /// Something was left open or closed without being open: a piece like that would swallow what follows it.
    loose: bool,
}

/// Whether a new `next` ends an `open` that has no end tag.
fn ends(open: &str, next: &str) -> bool {
    match open {
        "p" => BLOCKS.contains(&next) || matches!(next, "li" | "dt" | "dd"),
        "li" => next == "li",
        "dt" | "dd" => matches!(next, "dt" | "dd"),
        "td" | "th" => matches!(next, "td" | "th" | "tr" | "tbody" | "tfoot"),
        "tr" => matches!(next, "tr" | "tbody" | "tfoot"),
        "thead" | "tbody" => matches!(next, "tbody" | "tfoot"),
        "option" => matches!(next, "option" | "optgroup"),
        "head" => next == "body",
        _ => false,
    }
}
fn blank(c: u8) -> bool { c.is_ascii_whitespace() }
/// The name of a tag from `at`, and where it ends.
fn word(html: &str, at: usize) -> (String, usize) {
    let end = html[at..].find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>').map_or(html.len(), |p| at + p);
    (html[at..end].to_ascii_lowercase(), end)
}
/// Where the raw text of `tag` ends, looking from `from`.
fn raw_end(html: &str, from: usize, tag: &str) -> Option<usize> {
    let b = html.as_bytes();
    html[from..].match_indices("</").map(|(p, _)| from + p).find(|&at| {
        let end = at + 2 + tag.len();
        b.get(at + 2..end).is_some_and(|n| n.eq_ignore_ascii_case(tag.as_bytes())) && b.get(end).is_none_or(|&c| blank(c) || c == b'/' || c == b'>')
    })
}

fn parse(html: &str) -> Doc<'_> {
    let (b, len) = (html.as_bytes(), html.len());
    let (mut all, mut open): (Vec<El>, Vec<usize>) = (vec![], vec![]);
    let (mut loose, mut i, mut text) = (false, 0, 0);
    let said = |all: &mut Vec<El>, open: &[usize], run: Range<usize>| if let Some(&top) = open.last() && !run.is_empty() { all[top].words.push(run); };
    let shut = |el: &mut El, at: usize, end: usize| { el.inner.end = at; el.end = end; };
    while let Some(at) = html[i..].find('<').map(|p| i + p) {
        let next = b.get(at + 1).copied().unwrap_or(0);
        if next == b'!' || next == b'?' {
            said(&mut all, &open, text..at);
            let end = if html[at..].starts_with("<!--") { html[at + 2..].find("-->").map(|p| at + p + 5) } else { html[at..].find('>').map(|p| at + p + 1) };
            loose |= end.is_none();
            i = end.unwrap_or(len);
            text = i;
        } else if next == b'/' && b.get(at + 2).is_some_and(u8::is_ascii_alphabetic) {
            said(&mut all, &open, text..at);
            let (tag, after) = word(html, at + 2);
            let end = html[after..].find('>').map(|p| after + p + 1);
            loose |= end.is_none();
            let end = end.unwrap_or(len);
            match open.iter().rposition(|&k| all[k].tag == tag) {
                Some(p) => {
                    for k in open.drain(p + 1..) { loose |= !OPTIONAL.contains(&all[k].tag.as_str()); shut(&mut all[k], at, at); }
                    if let Some(k) = open.pop() { shut(&mut all[k], at, end); }
                }
                None => loose = true,
            }
            i = end;
            text = i;
        } else if next.is_ascii_alphabetic() {
            said(&mut all, &open, text..at);
            let (tag, after) = word(html, at + 1);
            let (mut k, mut attrs, mut closed) = (after, Vec::<Attr>::new(), false);
            loop {
                let from = k;
                while k < len && (blank(b[k]) || b[k] == b'/') { k += 1; }
                if k >= len { break; }
                if b[k] == b'>' { closed = true; break; }
                let name = k;
                k += 1;
                while k < len && !blank(b[k]) && !matches!(b[k], b'=' | b'>' | b'/') { k += 1; }
                let named = k;
                let mut j = k;
                while j < len && blank(b[j]) { j += 1; }
                let mut value = 0..0;
                if b.get(j) == Some(&b'=') {
                    j += 1;
                    while j < len && blank(b[j]) { j += 1; }
                    match b.get(j) {
                        Some(&q @ (b'"' | b'\'')) => match html[j + 1..].find(q as char) { Some(p) => { value = j + 1..j + 1 + p; k = j + p + 2; } None => k = len },
                        _ => { k = j; while k < len && !blank(b[k]) && b[k] != b'>' { k += 1; } value = j..k; }
                    }
                }
                attrs.push(Attr { name: html[name..named].to_ascii_lowercase(), value: decode(&html[value]), span: from..k });
            }
            let after_tag = if closed { k + 1 } else { len };
            loose |= !closed;
            let foreign = tag == "svg" || tag == "math" || open.iter().any(|&p| matches!(all[p].tag.as_str(), "svg" | "math"));
            if !foreign { while let Some(&top) = open.last() && ends(&all[top].tag, &tag) { shut(&mut all[top], at, at); open.pop(); } }
            // «<div />» opens a div, as a browser reads it; only inside drawings does it close itself.
            let selfed = foreign && closed && b[k - 1] == b'/' && attrs.last().is_none_or(|a| a.span.end < k);
            let void = selfed || (!foreign && VOID.contains(&tag.as_str()));
            let parent = open.last().copied();
            let me = all.len();
            if let Some(p) = parent { all[p].children.push(me); }
            let tail = attrs.last().map_or(after, |a| a.span.end);
            let raw = !void && RAW.contains(&tag.as_str());
            all.push(El { tag, attrs, start: at, inner: after_tag..after_tag, end: after_tag, tail, void, parent, children: vec![], words: vec![] });
            i = after_tag;
            if raw {
                let close = raw_end(html, after_tag, &all[me].tag);
                let end = close.and_then(|c| html[c..].find('>').map(|p| c + p + 1));
                loose |= end.is_none();
                let close = close.unwrap_or(len);
                if close > after_tag { all[me].words.push(after_tag..close); }
                shut(&mut all[me], close, end.unwrap_or(len));
                i = all[me].end;
            } else if !void { open.push(me); }
            text = i;
        } else {
            i = at + 1;
        }
    }
    said(&mut all, &open, text..len);
    for k in open { loose |= !OPTIONAL.contains(&all[k].tag.as_str()) && all[k].tag != "html"; shut(&mut all[k], len, len); }
    let ids = ids(&all);
    Doc { html, all, ids, loose }
}

/// Its own id when no other has it, and if not, the way to it from the body or from the nearest one with an id.
fn ids(all: &[El]) -> Vec<String> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for id in all.iter().filter_map(|e| e.attr("id")) { *count.entry(&id.value).or_default() += 1; }
    let own: Vec<Option<&str>> = all.iter().map(|e| e.attr("id").map(|a| a.value.as_str()).filter(|v| count[v] == 1 && !v.is_empty() && !v.starts_with('#') && !v.contains(|c: char| c.is_whitespace() || matches!(c, '>' | '[' | ']' | '«' | '»')))).collect();
    let mut paths: Vec<String> = Vec::with_capacity(all.len());
    let mut seen: HashMap<(Option<usize>, &str), usize> = HashMap::new();
    for el in all {
        let n = seen.entry((el.parent, &el.tag)).or_default();
        *n += 1;
        if WHOLE.contains(&el.tag.as_str()) && *n == 1 { paths.push(el.tag.clone()); continue; }
        let step = if *n == 1 { el.tag.clone() } else { format!("{}[{n}]", el.tag) };
        paths.push(match el.parent {
            None => step,
            Some(p) if all[p].tag == "body" => step,
            Some(p) if matches!(all[p].tag.as_str(), "head" | "html") => format!("{}>{step}", all[p].tag),
            Some(p) => match own[p] { Some(id) => format!("#{id}>{step}"), None => format!("{}>{step}", paths[p]) },
        });
    }
    let taken: HashSet<&str> = paths.iter().zip(&own).filter(|(_, own)| own.is_none()).map(|(p, _)| p.as_str()).collect();
    all.iter().enumerate().map(|(i, e)| match own[i] {
        _ if WHOLE.contains(&e.tag.as_str()) => paths[i].clone(),
        // An id that reads as the way to another one is told apart.
        Some(id) if taken.contains(id) || WHOLE.contains(&id) => format!("#{id}"),
        Some(id) => id.into(),
        None => paths[i].clone(),
    }).collect()
}

impl Doc<'_> {
    fn body(&self) -> Option<usize> { self.all.iter().position(|e| e.tag == "body") }
    /// What an outline and a search begin with.
    fn top(&self) -> Vec<usize> {
        match self.body() { Some(b) => self.all[b].children.clone(), None => (0..self.all.len()).filter(|&i| self.all[i].parent.is_none_or(|p| self.all[p].tag == "html") && !WHOLE.contains(&self.all[i].tag.as_str())).collect() }
    }
    /// The element a model names: by its id, by its `id` attribute or by the way to it, also written longer than needed.
    fn resolve(&self, name: &str) -> Option<usize> {
        let name = name.trim();
        if name.is_empty() { return None; }
        if let Some(i) = self.ids.iter().position(|id| id == name) { return Some(i); }
        let only = |id: &str| { let mut all = self.all.iter().enumerate().filter(|(_, e)| e.attr("id").is_some_and(|a| a.value == id)); all.next().filter(|_| all.next().is_none()).map(|(i, _)| i) };
        if let Some(i) = only(name.strip_prefix('#').unwrap_or(name)) { return Some(i); }
        let mut at: Option<usize> = None;
        for step in name.split('>').map(str::trim) {
            if let Some(id) = step.strip_prefix('#') { at = Some(only(id).filter(|&i| at.is_none_or(|a| self.all[i].parent == Some(a)))?); continue; }
            let (tag, n) = match step.split_once('[') { Some((t, n)) => (t, n.strip_suffix(']')?.parse::<usize>().ok()?), None => (step.split(":nth-of-type").next()?, 1) };
            let among = match at { Some(a) => self.all[a].children.clone(), None if WHOLE.contains(&tag) => (0..self.all.len()).filter(|&i| self.all[i].tag == tag).collect(), None => self.top() };
            at = Some(*among.iter().filter(|&&i| self.all[i].tag.eq_ignore_ascii_case(tag)).nth(n.checked_sub(1)?)?);
        }
        at
    }
    /// The elements of the body, in the order the page counts them (`dress` in `frame.js`).
    fn counted(&self) -> Vec<usize> {
        let inside = |mut at: usize| loop { match self.all[at].parent { Some(p) if self.all[p].tag == "body" => return true, Some(p) => at = p, None => return false } };
        // A piece with no body of its own gets one: all of it is in there.
        let bare = !self.all.iter().any(|e| e.tag == "body");
        (0..self.all.len()).filter(|&i| bare || inside(i)).collect()
    }
    /// Its words and those of what it holds, up to about `most` bytes.
    fn text(&self, i: usize, most: usize, out: &mut String) {
        let el = &self.all[i];
        if matches!(el.tag.as_str(), "script" | "style") { return; }
        let (mut words, mut kids) = (el.words.iter().peekable(), el.children.iter().peekable());
        while out.len() < most {
            match (words.peek(), kids.peek()) {
                (Some(w), k) if k.is_none_or(|&&k| w.start < self.all[k].start) => { out.push_str(&decode(&self.html[(*w).clone()])); words.next(); }
                (_, Some(&&k)) => {
                    let apart = BLOCKS.contains(&self.all[k].tag.as_str()) || matches!(self.all[k].tag.as_str(), "br" | "li" | "td" | "th");
                    if apart { out.push(' '); }
                    self.text(k, most, out);
                    if apart { out.push(' '); }
                    kids.next();
                }
                _ => break,
            }
        }
    }
    fn said(&self, i: usize, most: usize) -> String {
        let mut out = String::new();
        self.text(i, most, &mut out);
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    /// What tells one element apart: its words, or what stands for them.
    fn line(&self, i: usize, words: bool) -> String {
        let el = &self.all[i];
        let mut line = format!("{} <{}", self.ids[i], el.tag);
        if let Some(class) = el.attr("class").and_then(|c| c.value.split_whitespace().next()) { line += &format!(".{class}"); }
        line.push('>');
        let mut said = if words && el.tag != "svg" { self.said(i, PREVIEW * 8) } else { String::new() };
        if said.is_empty() { said = ["aria-label", "alt", "placeholder", "value"].iter().find_map(|n| el.attr(n)).map(|a| a.value.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default(); }
        if !said.is_empty() {
            let cut = said.chars().count() > PREVIEW;
            line += &format!(" «{}{}»", said.chars().take(PREVIEW).collect::<String>().trim_end(), if cut { "…" } else { "" });
        }
        line
    }
    fn seen(&self, i: usize) -> Vec<usize> { self.all[i].children.iter().copied().filter(|&c| !UNSEEN.contains(&self.all[c].tag.as_str())).collect() }
    fn count(&self, i: usize) -> usize { 1 + if self.all[i].tag == "svg" { 0 } else { self.seen(i).iter().map(|&c| self.count(c)).sum() } }
    fn walk(&self, i: usize, level: usize, depth: usize, root: Option<usize>, lines: &mut Vec<String>, left: &mut usize) {
        if lines.len() >= LINES { *left += self.count(i); return; }
        let el = &self.all[i];
        // A drawing is one thing, unless it is what was asked for.
        let drawing = el.tag == "svg" && root != Some(i);
        let kids = if drawing { vec![] } else { self.seen(i) };
        let open = level + 1 < depth && !kids.is_empty();
        let own = el.words.iter().any(|w| !self.html[w.clone()].trim().is_empty());
        let mut line = format!("{}{}", "  ".repeat(level), self.line(i, own || !open));
        if !open && !kids.is_empty() { line += &format!(" +{} dentro", kids.len()); }
        lines.push(line);
        if open { for k in kids { self.walk(k, level + 1, depth, root, lines, left); } }
    }
}

/// One line per layer: its id, tag, main class and a little of its text, inside `inside` or the whole page.
pub fn outline(html: &str, inside: Option<&str>, depth: usize) -> String {
    let doc = parse(html);
    let root = match inside { Some(name) => match doc.resolve(name) { Some(i) => Some(i), None => return format!("No hay ninguna capa «{name}».") }, None => None };
    let starts = root.map_or_else(|| doc.top().into_iter().filter(|&i| !UNSEEN.contains(&doc.all[i].tag.as_str())).collect(), |i| vec![i]);
    let (mut lines, mut left) = (vec![], 0);
    for i in starts { doc.walk(i, 0, depth.clamp(1, 30), root, &mut lines, &mut left); }
    if left > 0 { lines.push(format!("… {left} capas más: pide una parte para ver dentro.")); }
    lines.join("\n")
}
/// The layers that say or are called like that, the deepest of each place.
pub fn find(html: &str, text: &str) -> Vec<String> {
    let doc = parse(html);
    let want = text.trim().to_lowercase();
    if want.is_empty() { return vec![]; }
    let full: Vec<String> = (0..doc.all.len()).map(|i| doc.said(i, usize::MAX).to_lowercase()).collect();
    let mut next = doc.top();
    next.reverse();
    let mut found = vec![];
    while let Some(i) = next.pop() {
        let el = &doc.all[i];
        if UNSEEN.contains(&el.tag.as_str()) { continue; }
        let named = el.tag == want || el.attrs.iter().any(|a| matches!(a.name.as_str(), "id" | "class" | "alt" | "title" | "placeholder" | "aria-label" | "href" | "value" | "name") && a.value.to_lowercase().contains(&want));
        if named || (full[i].contains(&want) && !el.children.iter().any(|&c| full[c].contains(&want))) { found.push(doc.line(i, true)); }
        if found.len() == FOUND { break; }
        next.extend(el.children.iter().rev());
    }
    found
}
/// The code of one layer, as it is written.
pub fn source<'a>(html: &'a str, layer: &str) -> Option<&'a str> {
    let doc = parse(html);
    doc.resolve(layer).map(|i| &html[doc.all[i].start..doc.all[i].end])
}
/// Which element of the body it is, counted as the page that takes the picture counts them (`dress` in `frame.js`), and its name.
pub fn number(html: &str, layer: &str) -> Option<(usize, String)> {
    let doc = parse(html);
    let i = doc.resolve(layer)?;
    let n = doc.counted().iter().position(|&x| x == i)?;
    let el = &doc.all[i];
    let name = el.attr("id").map(|a| a.value.clone()).filter(|v| !v.is_empty()).unwrap_or_else(|| el.tag.clone());
    Some((n, name))
}

/// The same the other way: the layer that the page counts with that number.
pub fn layer_at(html: &str, n: usize) -> Option<String> {
    let doc = parse(html);
    let all = doc.counted();
    all.get(n).map(|&i| doc.ids[i].clone())
}
/// The words `set_text` would change in it, with its line breaks. Nothing when it holds other layers.
pub fn words(html: &str, layer: &str) -> Option<String> {
    let doc = parse(html);
    let el = &doc.all[doc.resolve(layer)?];
    if el.void || matches!(el.tag.as_str(), "script" | "style" | "svg" | "html" | "head" | "body") { return None; }
    let kids: Vec<&El> = el.children.iter().map(|&c| &doc.all[c]).collect();
    let tidy = |r: &Range<usize>| decode(&html[r.clone()]).split_whitespace().collect::<Vec<_>>().join(" ");
    if kids.iter().all(|k| k.tag == "br") {
        let mut out = String::new();
        let mut from = el.inner.start;
        for k in &kids { out += &tidy(&(from..k.start)); out.push('\n'); from = k.end; }
        out += &tidy(&(from..el.inner.end));
        // A box that is only drawn has no words to offer.
        return (!out.trim().is_empty()).then_some(out);
    }
    let runs: Vec<&Range<usize>> = el.words.iter().filter(|w| !html[(*w).clone()].trim().is_empty()).collect();
    (runs.len() == 1 && kids.iter().all(|k| matches!(k.tag.as_str(), "svg" | "img" | "br"))).then(|| tidy(runs[0]))
}

/// What is written in the element itself about how it looks.
pub fn styles(html: &str, layer: &str) -> Vec<(String, String)> {
    let doc = parse(html);
    let Some(text) = doc.resolve(layer).and_then(|i| doc.all[i].attr("style").map(|a| a.value.clone())) else { return vec![] };
    split(&text).0.into_iter().filter_map(|r| { let part = &text[r]; declaration(part).map(|(name, at)| (property(name), part[at].trim().to_owned())) }).collect()
}

/// The marks of an element that comes from a component.
pub const COMPONENT: &str = "data-component";
pub const VARIANT: &str = "data-variant";
/// An element that comes from a component: which one it is, and of what.
#[derive(Clone, PartialEq, Debug)]
pub struct Use { pub n: usize, pub name: String, pub variant: String }
pub fn uses(html: &str) -> Vec<Use> {
    if !html.contains(COMPONENT) { return vec![]; }
    let doc = parse(html);
    let value = |i: usize, name: &str| doc.all[i].attr(name).map(|a| a.value.clone()).unwrap_or_default();
    doc.counted().into_iter().enumerate().filter(|(_, i)| doc.all[*i].attr(COMPONENT).is_some()).map(|(n, i)| Use { n, name: value(i, COMPONENT), variant: value(i, VARIANT) }).collect()
}
/// The element and those beside it that are made the same way, as the cards of a row: same tag, same classes and the same tags inside.
pub fn alike(html: &str, n: usize) -> Vec<String> {
    let doc = parse(html);
    let all = doc.counted();
    let Some(&own) = all.get(n) else { return vec![] };
    fn bones(doc: &Doc, i: usize, out: &mut String) { out.push_str(&doc.all[i].tag); out.push('('); for &c in &doc.all[i].children { bones(doc, c, out); } out.push(')'); }
    let form = |i: usize| { let mut out = String::new(); bones(&doc, i, &mut out); out };
    let class = |i: usize| doc.all[i].attr("class").map(|a| a.value.clone()).unwrap_or_default();
    // Without a class there is nothing that says they are the same thing.
    if class(own).is_empty() && doc.all[own].children.is_empty() { return vec![doc.ids[own].clone()]; }
    let (shape, named, tag) = (form(own), class(own), doc.all[own].tag.clone());
    all.into_iter().filter(|&i| i == own || doc.all[i].parent == doc.all[own].parent && doc.all[i].tag == tag && class(i) == named && form(i) == shape).map(|i| doc.ids[i].clone()).collect()
}

fn decode(text: &str) -> String {
    if !text.contains('&') { return text.into(); }
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let found = rest[1..].find(';').filter(|&p| p <= 8).and_then(|p| {
            let name = &rest[1..p + 1];
            let c = match name { "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => '\u{a0}',
                _ => { let n = name.strip_prefix('#')?; char::from_u32(match n.strip_prefix(['x', 'X']) { Some(hex) => u32::from_str_radix(hex, 16).ok()?, None => n.parse().ok()? })? } };
            Some((c, p + 2))
        });
        let (c, used) = found.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[used..];
    }
    out + rest
}
fn escape(text: &str) -> String { text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }
fn quoted(value: &str) -> String { escape(value).replace('"', "&quot;") }

// MARK: Styles

/// Where the comment or string that begins at `i` ends, and whether it did end.
fn over(b: &[u8], i: usize) -> Option<(usize, bool)> {
    if b[i] == b'/' && b.get(i + 1) == Some(&b'*') { return Some(b[i + 2..].windows(2).position(|w| w == b"*/").map_or((b.len(), false), |p| (i + p + 4, true))); }
    if !matches!(b[i], b'"' | b'\'') { return None; }
    let mut k = i + 1;
    while k < b.len() { if b[k] == b'\\' { k += 2; } else if b[k] == b[i] { return Some((k + 1, true)); } else { k += 1; } }
    Some((b.len(), false))
}
/// The parts of a list of declarations: cut at the «;» that are in no string, comment or parenthesis. And whether all of those close.
fn split(css: &str) -> (Vec<Range<usize>>, bool) {
    let b = css.as_bytes();
    let (mut parts, mut from, mut i, mut deep, mut whole) = (vec![], 0, 0, 0i32, true);
    while i < b.len() {
        if let Some((next, closed)) = over(b, i) { whole &= closed; i = next; continue; }
        match b[i] { b'(' => deep += 1, b')' => deep -= 1, b';' if deep <= 0 => { parts.push(from..i); from = i + 1; } _ => {} }
        i += 1;
    }
    parts.push(from..b.len());
    (parts, whole && deep == 0)
}
/// The name of a declaration and where its value is in it, past the comments before it.
fn declaration(part: &str) -> Option<(&str, Range<usize>)> {
    let mut at = part.len() - part.trim_start().len();
    while part[at..].starts_with("/*") { at += part[at..].find("*/")? + 2; at += part[at..].len() - part[at..].trim_start().len(); }
    let colon = at + part[at..].find(':')?;
    let value = &part[colon + 1..];
    let from = colon + 1 + value.len() - value.trim_start().len();
    Some((part[at..colon].trim_end(), from..from + value.trim().len()))
}
/// What is between the braces of every `:root` rule that is not inside another.
fn roots(css: &str) -> Vec<Range<usize>> {
    let b = css.as_bytes();
    let (mut found, mut selector, mut i) = (vec![], String::new(), 0);
    let mut from = 0;
    while i < b.len() {
        if let Some((next, _)) = over(b, i) { if b[i] != b'/' { selector += &css[from..next]; } else { selector += &css[from..i]; } i = next; from = i; continue; }
        match b[i] {
            b';' => { selector.clear(); from = i + 1; }
            b'{' => {
                selector += &css[from..i];
                let (mut deep, mut k) = (1, i + 1);
                while k < b.len() && deep > 0 {
                    if let Some((next, _)) = over(b, k) { k = next; continue; }
                    match b[k] { b'{' => deep += 1, b'}' => deep -= 1, _ => {} }
                    k += 1;
                }
                let end = if deep == 0 { k - 1 } else { b.len() };
                if selector.split(',').any(|s| s.trim() == ":root") { found.push(i + 1..end); }
                selector.clear();
                (i, from) = (k, k);
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    found
}
/// Every variable of `:root`, where it is in the page: its name, the whole declaration and its value.
fn declared(doc: &Doc) -> Vec<(String, Range<usize>, Range<usize>)> {
    let mut all = vec![];
    for style in doc.all.iter().filter(|e| e.tag == "style") {
        let css = &doc.html[style.inner.clone()];
        for block in roots(css) {
            for part in split(&css[block.clone()]).0 {
                let at = style.inner.start + block.start + part.start;
                let text = &doc.html[at..at + part.len()];
                if let Some((name, value)) = declaration(text) && name.starts_with("--") { all.push((name.to_owned(), at..at + part.len(), at + value.start..at + value.end)); }
            }
        }
    }
    all
}
/// The variables of `:root`, in the order they appear, each with the value that wins.
pub fn variables(html: &str) -> Vec<(String, String)> {
    let doc = parse(html);
    let mut all: Vec<(String, String)> = vec![];
    for (name, _, value) in declared(&doc) {
        let value = html[value].to_owned();
        match all.iter_mut().find(|v| v.0 == name) { Some(v) => v.1 = value, None => all.push((name, value)) }
    }
    all
}
/// A value that stays inside its declaration.
fn value_of(name: &str, value: &str) -> Result<String, String> {
    let value = value.trim().trim_end_matches(';').trim_end();
    let (parts, whole) = split(value);
    if !whole || parts.len() > 1 || value.contains(['{', '}', '<']) { return Err(format!("El valor de «{name}» no es un valor de CSS.")); }
    Ok(value.into())
}
/// Changes the variables of `:root`, adding the ones that are not there. An empty value takes one away.
pub fn set_variables(html: &str, changes: &[(String, String)]) -> Result<String, String> {
    let mut page = html.to_owned();
    for (said, value) in changes {
        let name = format!("--{}", said.trim().trim_start_matches('-'));
        if name.len() == 2 || !name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') { return Err(format!("«{said}» no es un nombre de variable.")); }
        let value = value_of(&name, value)?;
        let doc = parse(&page);
        let found: Vec<_> = declared(&doc).into_iter().filter(|d| d.0 == name).collect();
        let styles: Vec<&El> = doc.all.iter().filter(|e| e.tag == "style").collect();
        let root = styles.iter().find_map(|s| roots(&page[s.inner.clone()]).first().map(|r| s.inner.start + r.start..s.inner.start + r.end));
        let (at, with) = if value.is_empty() {
            for (_, all, _) in found.iter().rev() { let end = all.end + usize::from(page.as_bytes().get(all.end) == Some(&b';')); page.replace_range(all.start..end, ""); }
            continue;
        } else if let Some((_, _, old)) = found.last() {
            (old.clone(), value)
        } else if let Some(block) = root {
            let kept = page[block.clone()].trim_end();
            let at = block.start + kept.len();
            let cut = if kept.is_empty() || kept.ends_with(';') || kept.ends_with("*/") { "" } else { ";" };
            (at..at, format!("{cut}{name}:{value};"))
        } else if let Some(style) = styles.first() {
            (style.inner.start..style.inner.start, format!(":root{{{name}:{value};}}\n"))
        } else {
            let head = doc.all.iter().find(|e| e.tag == "head").map(|e| e.inner.end);
            let at = head.or_else(|| doc.body().map(|b| doc.all[b].inner.start)).unwrap_or(0);
            (at..at, format!("<style>:root{{{name}:{value};}}</style>"))
        };
        page.replace_range(at, &with);
    }
    Ok(page)
}

// MARK: Changes

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Place { Before, After, Start, #[default] End }

/// One change to a design, as a model says it.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    SetText { layer: String, text: String },
    SetStyles { layer: String, styles: Map<String, Value> },
    SetAttributes { layer: String, attributes: Map<String, Value> },
    Replace { layer: String, html: String },
    Insert { layer: String, #[serde(default)] position: Place, html: String },
    Remove { layer: String },
    Move { layer: String, to: String, #[serde(default)] position: Place },
    Duplicate { layer: String },
    SetVariables { variables: Map<String, Value> },
}
impl Op {
    fn names(&self) -> Vec<&str> {
        match self {
            Op::SetText { layer, .. } | Op::SetStyles { layer, .. } | Op::SetAttributes { layer, .. } | Op::Replace { layer, .. } | Op::Insert { layer, .. } | Op::Remove { layer } | Op::Duplicate { layer } => vec![layer],
            Op::Move { layer, to, .. } => vec![layer, to],
            Op::SetVariables { .. } => vec![],
        }
    }
    /// What it does, in a few words for the receipt.
    pub fn told(&self) -> String {
        match self {
            Op::SetText { layer, .. } => format!("texto de {layer}"),
            Op::SetStyles { layer, .. } => format!("estilos de {layer}"),
            Op::SetAttributes { layer, .. } => format!("atributos de {layer}"),
            Op::Replace { layer, .. } => format!("reemplazada {layer}"),
            Op::Insert { layer, .. } => format!("añadido junto a {layer}"),
            Op::Remove { layer } => format!("quitada {layer}"),
            Op::Move { layer, .. } => format!("movida {layer}"),
            Op::Duplicate { layer } => format!("duplicada {layer}"),
            Op::SetVariables { variables } => format!("variables {}", variables.keys().map(String::as_str).collect::<Vec<_>>().join(", ")),
        }
    }
}
/// Numbers come as numbers and nothing as null.
fn plain(value: &Value) -> Option<String> {
    match value { Value::String(s) => Some(s.clone()), Value::Number(n) => Some(n.to_string()), Value::Bool(true) => Some(String::new()), _ => None }
}

/// Where each named layer begins, as the model saw the page: the ways to them change as the changes are made.
type Marks = HashMap<String, Option<usize>>;
fn splice(page: &mut String, marks: &mut Marks, at: Range<usize>, with: &str) {
    for mark in marks.values_mut() {
        if let Some(p) = *mark { *mark = if p >= at.end { Some(p + with.len() - at.len()) } else if p >= at.start { None } else { Some(p) }; }
    }
    page.replace_range(at, with);
}
fn target(doc: &Doc, marks: &Marks, name: &str) -> Result<usize, String> {
    match marks.get(name) {
        Some(mark) => mark.and_then(|p| doc.all.binary_search_by_key(&p, |e| e.start).ok()).ok_or_else(|| format!("la capa «{name}» ya no está: la quitó o la reemplazó una operación anterior.")),
        None => doc.resolve(name).ok_or_else(|| format!("no hay ninguna capa «{name}»; míralas con read_canvas.")),
    }
}
fn whole(el: &El) -> Result<(), String> { if WHOLE.contains(&el.tag.as_str()) { Err(format!("eso no se puede hacer con {}.", el.tag)) } else { Ok(()) } }
fn spot(el: &El, position: Place) -> Result<usize, String> {
    match position {
        Place::Before | Place::After => { whole(el)?; Ok(if position == Place::Before { el.start } else { el.end }) }
        _ if el.void => Err(format!("un <{}> no tiene nada dentro; usa before o after.", el.tag)),
        Place::Start => Ok(el.inner.start),
        Place::End => Ok(el.inner.end),
    }
}
/// A piece of HTML that is still being written, with what it has open closed: it can already be put in.
pub fn closed(html: &str) -> String {
    let doc = parse(html);
    let open: String = doc.all.iter().rev().filter(|e| !e.void && e.inner.end == html.len()).map(|e| format!("</{}>", e.tag)).collect();
    format!("{html}{open}")
}
/// A piece of HTML that is put in: whole, so it does not swallow what comes after.
fn piece(html: &str) -> Result<Doc<'_>, String> {
    let doc = parse(html);
    if html.trim().is_empty() { return Err("html está vacío.".into()); }
    if doc.loose { return Err("el html tiene etiquetas o comillas sin cerrar.".into()); }
    Ok(doc)
}
fn attribute(page: &mut String, marks: &mut Marks, i: usize, name: &str, value: Option<&str>) {
    let doc = parse(page);
    let el = &doc.all[i];
    let (at, with) = match (el.attr(&name.to_ascii_lowercase()), value) {
        (Some(old), Some(value)) => {
            let text = &page[old.span.clone()];
            let from = old.span.start + text.len() - text.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/').len();
            // Its name as written: in drawings the capitals matter.
            (from..old.span.end, format!("{}=\"{}\"", &page[from..from + old.name.len()], quoted(value)))
        }
        (Some(old), None) => (old.span.clone(), String::new()),
        (None, Some(value)) => (el.tail..el.tail, format!(" {name}=\"{}\"", quoted(value))),
        (None, None) => return,
    };
    drop(doc);
    splice(page, marks, at, &with);
}
/// The name of a property as CSS writes it, also when it comes as in JavaScript.
fn property(name: &str) -> String {
    let name = name.trim();
    if name.starts_with("--") { return name.into(); }
    name.chars().fold(String::new(), |mut out, c| { if c.is_ascii_uppercase() && !out.is_empty() && !out.ends_with('-') { out.push('-'); } out.push(c.to_ascii_lowercase()); out })
}
fn styled(old: &str, changes: &Map<String, Value>) -> Result<String, String> {
    let mut parts: Vec<(String, String)> = split(old).0.into_iter().filter_map(|r| { let part = old[r].trim(); (!part.is_empty()).then(|| (declaration(part).map_or_else(String::new, |d| property(d.0)), part.to_owned())) }).collect();
    for (name, value) in changes {
        let name = property(name);
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') { return Err(format!("«{name}» no es una propiedad de CSS.")); }
        let value = value_of(&name, &plain(value).unwrap_or_default())?;
        let at = parts.iter().position(|p| p.0 == name);
        parts.retain(|p| p.0 != name);
        if !value.is_empty() { let text = format!("{name}: {value}"); parts.insert(at.unwrap_or(parts.len()).min(parts.len()), (name, text)); }
    }
    Ok(parts.into_iter().map(|p| p.1).collect::<Vec<_>>().join("; "))
}

fn apply(page: &mut String, marks: &mut Marks, op: &Op) -> Result<(), String> {
    if let Op::SetVariables { variables } = op {
        let changes: Vec<(String, String)> = variables.iter().map(|(k, v)| (k.clone(), plain(v).unwrap_or_default())).collect();
        let next = set_variables(page, &changes)?;
        // Only the styles changed: each mark moves with what is before it.
        if let Some(from) = page.bytes().zip(next.bytes()).position(|(a, b)| a != b) {
            let tail = page.as_bytes()[from..].iter().rev().zip(next.as_bytes()[from..].iter().rev()).take_while(|(a, b)| a == b).count();
            for mark in marks.values_mut().flatten() { if *mark >= page.len() - tail { *mark = *mark + next.len() - page.len(); } }
        }
        *page = next;
        return Ok(());
    }
    let doc = parse(page);
    match op {
        Op::SetText { layer, text } => {
            let i = target(&doc, marks, layer)?;
            let el = &doc.all[i];
            if el.void || matches!(el.tag.as_str(), "script" | "style" | "svg" | "html" | "head") { return Err(format!("un <{}> no tiene texto; usa set_attributes o replace.", el.tag)); }
            let raw = RAW.contains(&el.tag.as_str());
            let new = if raw { escape(text) } else { text.split('\n').map(|l| escape(l.trim_end_matches('\r'))).collect::<Vec<_>>().join("<br>") };
            let kids: Vec<&El> = el.children.iter().map(|&c| &doc.all[c]).collect();
            let at = if kids.iter().all(|k| k.tag == "br") {
                el.inner.clone()
            } else {
                // Beside an icon there is one run of words: the icon stays.
                let runs: Vec<&Range<usize>> = el.words.iter().filter(|w| !page[(*w).clone()].trim().is_empty()).collect();
                if runs.len() != 1 || !kids.iter().all(|k| matches!(k.tag.as_str(), "svg" | "img" | "br")) { return Err(format!("«{layer}» tiene capas dentro y set_text las borraría: cambia el texto en la capa que lo tiene, o usa replace.")); }
                let run = &page[runs[0].clone()];
                runs[0].start + run.len() - run.trim_start().len()..runs[0].start + run.trim_end().len()
            };
            drop(doc);
            splice(page, marks, at, &new);
        }
        Op::SetStyles { layer, styles } => {
            let i = target(&doc, marks, layer)?;
            let style = styled(doc.all[i].attr("style").map_or("", |a| &a.value), styles)?;
            drop(doc);
            attribute(page, marks, i, "style", Some(style.as_str()).filter(|s| !s.is_empty()));
        }
        Op::SetAttributes { layer, attributes } => {
            let i = target(&doc, marks, layer)?;
            drop(doc);
            for (name, value) in attributes {
                let low = name.to_ascii_lowercase();
                if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.')) { return Err(format!("«{name}» no es un nombre de atributo.")); }
                if low.starts_with("on") { return Err(format!("«{name}» no se puede poner: el JavaScript va en el <script>.")); }
                let value = plain(value);
                // A browser ignores blanks and control characters inside the scheme.
                let bare: String = value.iter().flat_map(|v| v.chars()).filter(|c| !c.is_whitespace() && !c.is_control()).collect::<String>().to_ascii_lowercase();
                if matches!(low.as_str(), "href" | "src" | "xlink:href" | "action" | "formaction") && bare.starts_with("javascript:") { return Err(format!("«{name}» no puede llevar javascript:.")); }
                attribute(page, marks, i, name, value.as_deref());
            }
        }
        Op::Replace { layer, html } => {
            let i = target(&doc, marks, layer)?;
            let el = &doc.all[i];
            if matches!(el.tag.as_str(), "html" | "head") { return Err(format!("eso no se puede hacer con {}.", el.tag)); }
            let first = piece(html)?.all.first().map(|e| e.start);
            let at = el.start..el.end;
            drop(doc);
            // What takes its place answers to its name.
            let same: Vec<String> = marks.iter().filter(|(_, m)| **m == Some(at.start)).map(|(n, _)| n.clone()).collect();
            let start = at.start;
            splice(page, marks, at, html);
            for name in same { marks.insert(name, first.map(|f| start + f)); }
        }
        Op::Insert { layer, position, html } => {
            let i = target(&doc, marks, layer)?;
            let at = spot(&doc.all[i], *position)?;
            piece(html)?;
            drop(doc);
            splice(page, marks, at..at, html);
        }
        Op::Remove { layer } => {
            let i = target(&doc, marks, layer)?;
            let el = &doc.all[i];
            whole(el)?;
            let at = el.start..el.end;
            drop(doc);
            splice(page, marks, at, "");
        }
        Op::Move { layer, to, position } => {
            let (i, j) = (target(&doc, marks, layer)?, target(&doc, marks, to)?);
            let (el, into) = (&doc.all[i], &doc.all[j]);
            whole(el)?;
            let (from, mut at) = (el.start..el.end, spot(into, *position)?);
            if from.contains(&into.start) { return Err(format!("«{layer}» no se puede mover dentro de sí misma.")); }
            drop(doc);
            if at == from.start || at == from.end { return Ok(()); }
            let text = page[from.clone()].to_owned();
            // What is inside goes with it.
            let inside: Vec<(String, usize)> = marks.iter().filter_map(|(n, m)| m.filter(|p| from.contains(p)).map(|p| (n.clone(), p - from.start))).collect();
            if at >= from.end { at -= from.len(); }
            splice(page, marks, from, "");
            splice(page, marks, at..at, &text);
            for (name, offset) in inside { marks.insert(name, Some(at + offset)); }
        }
        Op::Duplicate { layer } => {
            let i = target(&doc, marks, layer)?;
            let el = &doc.all[i];
            whole(el)?;
            let mut copy = page[el.start..el.end].to_owned();
            let mut used: HashSet<String> = doc.all.iter().filter_map(|e| e.attr("id")).map(|a| a.value.clone()).collect();
            // Ids of its own, so the first one keeps the ones it had. From the end, so the places hold.
            let mut renamed: Vec<(Range<usize>, String)> = doc.all.iter().filter(|e| (el.start..el.end).contains(&e.start)).filter_map(|e| e.attr("id")).map(|a| {
                let new = (2..).map(|n| format!("{}-{n}", a.value)).find(|n| !used.contains(n)).unwrap_or_default();
                used.insert(new.clone());
                let text = &page[a.span.clone()];
                let lead = text.len() - text.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/').len();
                (a.span.start + lead - el.start..a.span.end - el.start, format!("id=\"{}\"", quoted(&new)))
            }).collect();
            renamed.reverse();
            for (at, with) in renamed { copy.replace_range(at, &with); }
            let before = &page[..el.start];
            let lead = &before[before.trim_end().len()..];
            let (at, text) = (el.end, format!("{lead}{copy}"));
            drop(doc);
            splice(page, marks, at..at, &text);
        }
        Op::SetVariables { .. } => {}
    }
    Ok(())
}

/// Makes all the changes or none, and says which one could not be made.
pub fn edit(html: &str, ops: &[Op]) -> Result<String, String> {
    let first = parse(html);
    let mut marks: Marks = ops.iter().flat_map(Op::names).filter_map(|name| first.resolve(name).map(|i| (name.to_owned(), Some(first.all[i].start)))).collect();
    let mut page = html.to_owned();
    for (n, op) in ops.iter().enumerate() {
        apply(&mut page, &mut marks, op).map_err(|e| format!("Operación {} ({}): {e} No se cambió nada.", n + 1, op.told()))?;
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_number_and_its_layer_go_both_ways() {
        let html = "<!doctype html><html><head><title>x</title></head><body><main><h1>Uno<br>dos &amp; tres</h1><a class=\"b\"><svg><path/></svg> Ir </a><i></i></main></body></html>";
        for n in 0..7 { assert_eq!(number(html, &layer_at(html, n).unwrap()).unwrap().0, n); }
        assert_eq!(layer_at(html, 7), None);
        let words = |n| words(html, &layer_at(html, n).unwrap());
        assert_eq!((words(0), words(1).as_deref(), words(3).as_deref(), words(6)), (None, Some("Uno\ndos & tres"), Some("Ir"), None));
    }
    #[test]
    fn what_comes_from_a_component_is_found_with_its_twins() {
        let html = r#"<body><div><article class="c"><h3>a</h3></article><article class="c"><h3>b</h3></article><article class="c"><p>c</p></article></div><article class="c"><h3>d</h3></article></body>"#;
        let twins = alike(html, 1);
        assert_eq!(twins.len(), 2);
        let marks = |v: &str| serde_json::json!({ COMPONENT: "Tarjeta", VARIANT: v }).as_object().unwrap().clone();
        let next = edit(html, &twins.iter().map(|l| Op::SetAttributes { layer: l.clone(), attributes: marks("Base") }).collect::<Vec<_>>()).unwrap();
        assert_eq!(uses(&next), [1, 3].map(|n| Use { n, name: "Tarjeta".into(), variant: "Base".into() }));
        assert!(uses(html).is_empty());
    }
    #[test]
    fn a_layer_is_counted_as_the_page_counts_it() {
        let html = "<!doctype html><html><head><style>a{}</style></head><body><main id=\"m\"><h1>Hola</h1><img src=\"x\"><p id=\"p\">a</p></main></body></html>";
        assert_eq!(number(html, "m"), Some((0, "m".into())));
        assert_eq!(number(html, "p"), Some((3, "p".into())));
        assert_eq!(number("<main id=\"m\"><p id=\"p\">a</p></main>", "p"), Some((1, "p".into())));
        assert_eq!(number(html, "head>style"), None);
        assert_eq!(number(html, "nada"), None);
    }
    use serde_json::json;

    const PAGE: &str = "<!doctype html>\n<html lang=\"es\">\n<head>\n<meta charset=\"utf-8\">\n<title>Café</title>\n<style>\n/* :root{--no:1} */\n:root { --acento: #c60; --aire: 24px }\n@media (prefers-color-scheme: dark) { :root { --acento: #fa3 } }\nbody{margin:0}\n</style>\n</head>\n<body>\n<header id=\"cabecera\"><h1 class=\"titulo grande\">Café «Luna» ☕️</h1><a href=\"#carta\" class='boton' data-x=\"a>b\">Ver la carta</a></header>\n<main>\n  <section><h2>Uno</h2><p>Primero</p></section>\n  <section><h2>Dos</h2><p>Segundo <em>muy</em> bueno</p><img src=\"a.png\" alt=\"Taza\"><br></section>\n</main>\n<script>const s = \"</div><p>no soy una capa\"; if (1 < 2) {}</script>\n</body>\n</html>\n";

    fn op(value: serde_json::Value) -> Op { serde_json::from_value(value).unwrap() }
    fn one(html: &str, value: serde_json::Value) -> String { edit(html, &[op(value)]).unwrap() }
    fn no(html: &str, value: serde_json::Value) -> String { edit(html, &[op(value)]).unwrap_err() }

    #[test]
    fn every_element_has_a_line_and_an_id_that_names_it() {
        let all = outline(PAGE, None, DEPTH);
        assert!(all.starts_with("cabecera <header>\n  #cabecera>h1 <h1.titulo> «Café «Luna» ☕️»\n  #cabecera>a <a.boton> «Ver la carta»\nmain <main>\n  main>section <section>\n    main>section>h2 <h2> «Uno»"), "{all}");
        assert!(all.contains("main>section[2]>p <p> «Segundo muy bueno»") && all.contains("main>section[2]>p>em <em> «muy»") && all.contains("main>section[2]>img <img> «Taza»"), "{all}");
        assert!(!all.contains("script") && !all.contains("no soy"), "{all}");
        for line in all.lines() { let id = line.trim_start().split(" <").next().unwrap(); assert!(source(PAGE, id).is_some(), "{id}"); }
    }
    #[test]
    fn what_is_half_written_can_be_put_in() {
        assert_eq!(closed("<div><p>a <b>b"), "<div><p>a <b>b</b></p></div>");
        assert_eq!(closed("<ul><li>a</li><li>b"), "<ul><li>a</li><li>b</li></ul>");
        assert_eq!((closed("<p>a</p>"), closed("<br>"), closed("a{b:c")), ("<p>a</p>".into(), "<br>".into(), "a{b:c".into()));
        // Cut after any tag, a whole block goes in.
        let block = "<div id=\"t\"><p>Pan</p><svg viewBox=\"0 0 9 9\"><g fill=\"red\"><path d=\"M0 0\"/><circle r=\"1\"/></g></svg><img src=\"x\"><script>let a=1</script></div>";
        for (at, _) in block.match_indices('>') { assert!(piece(&closed(&block[..=at])).is_ok(), "{}", closed(&block[..=at])); }
    }
    #[test]
    fn an_outline_can_stop_early_or_begin_inside() {
        assert_eq!(outline(PAGE, Some("main"), 1), "main <main> «Uno Primero Dos Segundo muy bueno» +2 dentro");
        assert_eq!(outline(PAGE, Some("main>section[2]>p"), 5), "main>section[2]>p <p> «Segundo muy bueno»\n  main>section[2]>p>em <em> «muy»");
        assert_eq!(outline(PAGE, Some("nada"), 5), "No hay ninguna capa «nada».");
        let long = format!("<body>{}</body>", "<p>x</p>".repeat(450));
        assert!(outline(&long, None, 3).ends_with("… 50 capas más: pide una parte para ver dentro."));
        let art = "<body><svg viewBox=\"0 0 9 9\" aria-label=\"Luna\"><g><path d=\"M0 0\"/><circle r=\"1\"/></g></svg><p>fin</p></body>";
        assert_eq!(outline(art, None, DEPTH), "svg <svg> «Luna»\np <p> «fin»");
        assert!(outline(art, Some("svg"), DEPTH).contains("svg>g>circle <circle>"));
    }
    #[test]
    fn a_long_text_is_cut_between_letters() {
        let html = format!("<body><p>{}</p></body>", "ñ☕️".repeat(80));
        let line = outline(&html, None, DEPTH);
        assert!(line.ends_with("…»") && line.chars().filter(|c| *c == 'ñ').count() <= 24, "{line}");
    }
    #[test]
    fn the_code_of_a_layer_is_the_one_written() {
        assert_eq!(source(PAGE, "#cabecera>a"), Some("<a href=\"#carta\" class='boton' data-x=\"a>b\">Ver la carta</a>"));
        assert_eq!(source(PAGE, "body>main>section[1]>h2"), Some("<h2>Uno</h2>"));
        assert_eq!(source(PAGE, "#cabecera"), source(PAGE, "cabecera"));
        assert!(source(PAGE, "head>style").unwrap().ends_with("</style>"));
        assert!(source(PAGE, "body>script").unwrap().ends_with("{}</script>"));
        assert_eq!(source(PAGE, "main>section[3]"), None);
    }
    #[test]
    fn repeated_ids_fall_back_to_the_way_and_nested_tags_close_in_order() {
        let html = "<body><div id=\"a\"><div><div>hondo</div></div></div><div id=\"a\">otro</div><div id=\"main\">m</div><main>n</main></body>";
        let all = outline(html, None, DEPTH);
        assert_eq!(all, "div <div>\n  div>div <div>\n    div>div>div <div> «hondo»\ndiv[2] <div> «otro»\n#main <div> «m»\nmain <main> «n»");
        assert_eq!(source(html, "div"), Some("<div id=\"a\"><div><div>hondo</div></div></div>"));
        assert_eq!(source(html, "#main"), Some("<div id=\"main\">m</div>"));
    }
    #[test]
    fn end_tags_that_may_be_left_out_and_comments_are_read() {
        let html = "<body><ul><li>uno<li>dos<ul><li>dentro</ul><li>tres</ul><p>a<div>b</div><!-- <p>no</p> --><table><tr><td>1<td>2<tr><td>3</table></body>";
        let all = outline(html, None, DEPTH);
        assert!(all.contains("ul>li[2]>ul>li <li> «dentro»") && all.contains("ul>li[3] <li> «tres»") && all.contains("p <p> «a»\ndiv <div> «b»") && all.contains("table>tr[2]>td <td> «3»") && !all.contains("«no»"), "{all}");
    }
    #[test]
    fn looking_for_something_gives_the_deepest_layers() {
        assert_eq!(find(PAGE, "segundo MUY"), ["main>section[2]>p <p> «Segundo muy bueno»"]);
        assert_eq!(find(PAGE, "boton"), ["#cabecera>a <a.boton> «Ver la carta»"]);
        assert_eq!(find(PAGE, "taza"), ["main>section[2]>img <img> «Taza»"]);
        assert!(find(PAGE, "no soy una capa").is_empty() && find(PAGE, " ").is_empty());
    }
    #[test]
    fn what_is_not_touched_stays_byte_for_byte() {
        let next = one(PAGE, json!({"op": "set_text", "layer": "main>section>h2", "text": "Uno <b> & «dos»"}));
        assert_eq!(next, PAGE.replace("<h2>Uno</h2>", "<h2>Uno &lt;b&gt; &amp; «dos»</h2>"));
        let next = one(PAGE, json!({"op": "set_text", "layer": "#cabecera>h1", "text": "Luna\nllena 🌕"}));
        assert_eq!(next, PAGE.replace("Café «Luna» ☕️</h1>", "Luna<br>llena 🌕</h1>"));
        let icon = "<body><button><svg><path/></svg> Pedir </button></body>";
        assert_eq!(one(icon, json!({"op": "set_text", "layer": "button", "text": "Pagar"})), "<body><button><svg><path/></svg> Pagar </button></body>");
        assert!(no(PAGE, json!({"op": "set_text", "layer": "main", "text": "x"})).contains("capas dentro"));
        assert!(no(PAGE, json!({"op": "set_text", "layer": "main>section[2]>img", "text": "x"})).contains("no tiene texto"));
    }
    #[test]
    fn styles_are_merged_and_an_empty_value_takes_one_away() {
        let html = "<body><div style=\"color: red; background:url('data:a;b') ; margin:0\">x</div><p>y</p></body>";
        let next = one(html, json!({"op": "set_styles", "layer": "div", "styles": {"color": "#000", "margin": "", "fontSize": "20px", "opacity": 0.5}}));
        assert_eq!(next, html.replace("color: red; background:url('data:a;b') ; margin:0", "color: #000; background:url('data:a;b'); font-size: 20px; opacity: 0.5"));
        assert_eq!(one(html, json!({"op": "set_styles", "layer": "p", "styles": {"color": "red"}})), html.replace("<p>", "<p style=\"color: red\">"));
        assert_eq!(one("<body><p style=\"color:red\">y</p></body>", json!({"op": "set_styles", "layer": "p", "styles": {"color": null}})), "<body><p>y</p></body>");
        assert!(no(html, json!({"op": "set_styles", "layer": "p", "styles": {"color": "red; display:none"}})).contains("no es un valor"));
        assert!(no(html, json!({"op": "set_styles", "layer": "p", "styles": {"font-family": "\"Avenir"}})).contains("no es un valor"));
    }
    #[test]
    fn attributes_are_written_and_scripts_in_them_refused() {
        let html = "<body><a  href='#a' >x</a><br/><svg viewBox=\"0 0 1 1\"></svg></body>";
        let next = one(html, json!({"op": "set_attributes", "layer": "a", "attributes": {"href": "#b\"c", "title": "Ir <ya>", "data-x": 2}}));
        // The new ones come after, in the order they were sent or by name: it depends on how the reader of JSON was built.
        let new = [r#"data-x="2" title="Ir &lt;ya&gt;""#, r#"title="Ir &lt;ya&gt;" data-x="2""#];
        assert!(new.iter().any(|n| next.starts_with(&format!("<body><a  href=\"#b&quot;c\" {n} >x</a>"))), "{next}");
        assert_eq!(one(html, json!({"op": "set_attributes", "layer": "a", "attributes": {"href": null}})), html.replace("  href='#a'", ""));
        assert!(one(html, json!({"op": "set_attributes", "layer": "svg", "attributes": {"viewbox": "0 0 2 2"}})).contains("viewBox=\"0 0 2 2\""));
        assert!(one(html, json!({"op": "set_attributes", "layer": "br", "attributes": {"class": "c"}})).contains("<br class=\"c\"/>"));
        for bad in [json!({"onclick": "x()"}), json!({"OnLoad": "x"}), json!({"href": " JaVa\tScript:alert(1)"}), json!({"src": "javascript:1"}), json!({"a\" b": "1"})] {
            assert!(edit(html, &[op(json!({"op": "set_attributes", "layer": "a", "attributes": bad}))]).is_err(), "{bad}");
        }
    }
    #[test]
    fn pieces_are_put_in_taken_out_moved_and_copied() {
        let html = "<body>\n<ul>\n  <li id=\"a\">A</li>\n  <li id=\"b\"><i id=\"c\">B</i></li>\n</ul>\n<p>fin</p>\n</body>";
        assert_eq!(one(html, json!({"op": "insert", "layer": "a", "position": "before", "html": "<li>0</li>"})), html.replace("<li id=\"a\">", "<li>0</li><li id=\"a\">"));
        assert_eq!(one(html, json!({"op": "insert", "layer": "ul", "position": "start", "html": "<li>0</li>"})), html.replace("<ul>", "<ul><li>0</li>"));
        assert_eq!(one(html, json!({"op": "insert", "layer": "ul", "html": "<li>z</li>"})), html.replace("</ul>", "<li>z</li></ul>"));
        assert_eq!(one(html, json!({"op": "replace", "layer": "p", "html": "<h2>FIN</h2>"})), html.replace("<p>fin</p>", "<h2>FIN</h2>"));
        assert_eq!(one(html, json!({"op": "remove", "layer": "a"})), html.replace("<li id=\"a\">A</li>", ""));
        assert_eq!(one(html, json!({"op": "move", "layer": "p", "to": "a", "position": "before"})), "<body>\n<ul>\n  <p>fin</p><li id=\"a\">A</li>\n  <li id=\"b\"><i id=\"c\">B</i></li>\n</ul>\n\n</body>");
        assert_eq!(one(html, json!({"op": "move", "layer": "a", "to": "b", "position": "after"})), "<body>\n<ul>\n  \n  <li id=\"b\"><i id=\"c\">B</i></li><li id=\"a\">A</li>\n</ul>\n<p>fin</p>\n</body>");
        assert_eq!(one(html, json!({"op": "duplicate", "layer": "b"})), html.replace("B</i></li>", "B</i></li>\n  <li id=\"b-2\"><i id=\"c-2\">B</i></li>"));
        assert!(no(html, json!({"op": "move", "layer": "b", "to": "c"})).contains("dentro de sí misma"));
        assert!(no(html, json!({"op": "remove", "layer": "body"})).contains("no se puede"));
        assert!(no(html, json!({"op": "insert", "layer": "a", "html": "<div><p>x</p>"})).contains("sin cerrar"));
        assert!(no(html, json!({"op": "replace", "layer": "a", "html": "x</li>"})).contains("sin cerrar"));
        assert!(no("<body><img></body>", json!({"op": "insert", "layer": "img", "html": "<b>x</b>"})).contains("no tiene nada dentro"));
    }
    #[test]
    fn layers_are_named_as_they_were_seen_and_a_failure_changes_nothing() {
        let html = "<body><p>uno</p><p>dos</p><p>tres</p></body>";
        // Without the first, «p[3]» is still the third one the model read.
        let ops = [op(json!({"op": "remove", "layer": "p"})), op(json!({"op": "set_text", "layer": "p[3]", "text": "TRES"})), op(json!({"op": "move", "layer": "p[3]", "to": "p[2]", "position": "before"})), op(json!({"op": "set_styles", "layer": "p[2]", "styles": {"color": "red"}}))];
        assert_eq!(edit(html, &ops).unwrap(), "<body><p>TRES</p><p style=\"color: red\">dos</p></body>");
        let said = edit(html, &[ops[0].clone(), op(json!({"op": "set_text", "layer": "p", "text": "x"}))]).unwrap_err();
        assert!(said.starts_with("Operación 2 (texto de p): la capa «p» ya no está") && said.ends_with("No se cambió nada."), "{said}");
        assert!(edit(html, &[op(json!({"op": "set_text", "layer": "p", "text": "x"})), op(json!({"op": "remove", "layer": "h9"}))]).unwrap_err().starts_with("Operación 2 (quitada h9): no hay ninguna capa"));
        // What takes the place of one answers to its name.
        let ops = [op(json!({"op": "replace", "layer": "p[2]", "html": "\n<h2>x</h2>"})), op(json!({"op": "set_text", "layer": "p[2]", "text": "y"}))];
        assert_eq!(edit(html, &ops).unwrap(), "<body><p>uno</p>\n<h2>y</h2><p>tres</p></body>");
    }
    #[test]
    fn the_variables_of_root_are_read_and_changed_where_they_are() {
        assert_eq!(variables(PAGE), [("--acento".into(), "#c60".into()), ("--aire".into(), "24px".into())]);
        let next = set_variables(PAGE, &[("acento".into(), "#06c".into()), ("--radio".into(), "8px".into())]).unwrap();
        assert_eq!(next, PAGE.replace("--acento: #c60;", "--acento: #06c;").replace("--aire: 24px }", "--aire: 24px;--radio:8px; }"));
        assert_eq!(set_variables(PAGE, &[("--aire".into(), "".into())]).unwrap(), PAGE.replace(" --aire: 24px ", ""));
        assert_eq!(set_variables("<head><style>p{}</style></head>", &[("a".into(), "1px".into())]).unwrap(), "<head><style>:root{--a:1px;}\np{}</style></head>");
        assert_eq!(set_variables("<head></head><body></body>", &[("a".into(), "1px".into())]).unwrap(), "<head><style>:root{--a:1px;}</style></head><body></body>");
        for bad in ["red}body{display:none", "</style><script>", "url(", "a;b:c"] { assert!(set_variables(PAGE, &[("a".into(), bad.into())]).is_err(), "{bad}"); }
        // A change of variables moves what comes after it, and the ways still hold.
        let ops = [op(json!({"op": "set_variables", "variables": {"--acento": "rebeccapurple"}})), op(json!({"op": "set_text", "layer": "main>section>h2", "text": "I"}))];
        assert_eq!(edit(PAGE, &ops).unwrap(), PAGE.replace("#c60", "rebeccapurple").replace("<h2>Uno</h2>", "<h2>I</h2>"));
    }
    #[test]
    fn nothing_breaks_on_pages_cut_short() {
        for html in ["", "<", "<div", "<div a=\"", "<!--", "</", "<p>a</p></div>", "<script>", "<style>:root{--a:\"", "a < b > c", "<é>ñ</é>"] {
            let _ = (outline(html, None, DEPTH), find(html, "a"), variables(html), source(html, "div"));
            let _ = edit(html, &[op(json!({"op": "set_styles", "layer": "div", "styles": {"color": "red"}}))]);
        }
        // Every cut of a real page, also in the middle of a letter of several bytes.
        for (at, _) in PAGE.char_indices() { let _ = (outline(&PAGE[..at], None, DEPTH), variables(&PAGE[..at])); }
    }
}
