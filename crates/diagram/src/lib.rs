//! Diagrams written as Mermaid, read and laid out without a browser: flowcharts and sequences, which is what a model draws to
//! explain something. What comes out are boxes and lines in points, so each app only has to paint them with its own ink.
//! What is not understood is `None`, and stays as the code it was: half a diagram would say something else.
#[macro_use]
extern crate bruh_lang;
mod flow;
mod sequence;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape { Box, Round, Pill, Circle, Diamond, Hexagon, Slant, Store, Note, Bar }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tip { None, Arrow, Open, Cross, Dot }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Node { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub shape: Shape, pub lines: Vec<String> }
/// A line through its points; `label` goes centred at `at`. Only one that is marked `curved` bends.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Edge { pub points: Vec<(f32, f32)>, pub dashed: bool, pub thick: bool, pub curved: bool, pub start: Tip, pub end: Tip, pub label: Vec<String>, pub at: (f32, f32) }
/// A frame around some of them, with its name at its top left.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Group { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub title: String }
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Drawing { pub title: Option<String>, pub width: f32, pub height: f32, pub groups: Vec<Group>, pub edges: Vec<Edge>, pub nodes: Vec<Node> }

/// The size of the letters the boxes are made for, and how tall each line is.
pub const LETTER: f32 = 12.5;
pub const LINE: f32 = 16.0;
/// The letters over the lines and of the frames.
pub const SMALL: f32 = 11.0;
/// More than this does not fit in an answer nor is it understood at a glance.
const NODES: usize = 80;
const EDGES: usize = 160;
const LETTERS: usize = 12_000;

pub fn read(text: &str) -> Option<Drawing> {
    if text.len() > LETTERS { return None; }
    let (title, body) = front(text);
    let lines: Vec<&str> = body.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("%%")).collect();
    let (first, rest) = lines.split_first()?;
    let word = first.split([' ', ';']).next()?;
    let mut made = match word {
        "graph" | "flowchart" | "flowchart-elk" => flow::read(first, rest)?,
        "sequenceDiagram" => sequence::read(rest)?,
        _ => return None,
    };
    if made.title.is_none() { made.title = title; }
    Some(made)
}
/// The header between two `---`, from which only the title is taken.
fn front(text: &str) -> (Option<String>, &str) {
    let text = text.trim_start();
    let Some(rest) = text.strip_prefix("---\n") else { return (None, text) };
    let Some((head, body)) = rest.split_once("\n---") else { return (None, text) };
    (head.lines().find_map(|l| l.trim().strip_prefix("title:")).map(clean).filter(|t| !t.is_empty()), body)
}

/// Words as they are read: without quotes, entities nor marks of bold.
fn clean(text: &str) -> String {
    let text = text.trim();
    let text = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(text);
    let text = text.strip_prefix('`').and_then(|t| t.strip_suffix('`')).unwrap_or(text);
    [("#quot;", "\""), ("&quot;", "\""), ("#amp;", "&"), ("&amp;", "&"), ("&lt;", "<"), ("&gt;", ">"), ("#lt;", "<"), ("#gt;", ">"), ("#35;", "#"), ("**", ""), ("<b>", ""), ("</b>", ""), ("<i>", ""), ("</i>", "")].iter().fold(text.to_owned(), |t, (a, b)| t.replace(a, b)).trim().to_owned()
}
/// How wide some words are. There is no font here: an estimate a little generous, so that they always fit.
pub fn wide(text: &str, size: f32) -> f32 {
    text.chars().map(|c| match c {
        'i' | 'l' | 'j' | 'I' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | '¡' | 'í' => 0.3, 'f' | 't' | 'r' | '(' | ')' | '[' | ']' | ' ' | '-' | '/' => 0.38,
        'm' | 'w' | 'M' | 'W' | '@' | '%' | '—' => 0.92, c if c.is_uppercase() => 0.7, c if (c as u32) >= 0x2E80 => 1.05, _ => 0.58,
    }).sum::<f32>() * size
}
/// In lines of at most `most`, broken where the words say (`<br>`) and between words.
fn wrap(text: &str, size: f32, most: f32) -> Vec<String> {
    let text = clean(text).replace("<br/>", "\n").replace("<br />", "\n").replace("<br>", "\n").replace("\\n", "\n");
    let mut out = vec![];
    for part in text.split('\n') {
        let mut line = String::new();
        for word in part.split_whitespace() {
            if !line.is_empty() && wide(&line, size) + wide(word, size) + size * 0.38 > most { out.push(std::mem::take(&mut line)); }
            if !line.is_empty() { line.push(' '); }
            line.push_str(word);
        }
        if !line.is_empty() { out.push(line); }
    }
    out
}
fn widest(lines: &[String], size: f32) -> f32 { lines.iter().map(|l| wide(l, size)).fold(0.0, f32::max) }

#[cfg(test)]
mod tests {
    use super::*;
    /// Nothing over anything else nor out of the page.
    pub fn sound(d: &Drawing) {
        for (i, a) in d.nodes.iter().enumerate() {
            assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= d.width + 0.5 && a.y + a.h <= d.height + 0.5, "out: {a:?} of {} x {}", d.width, d.height);
            for b in &d.nodes[i + 1..] { assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "over: {a:?} {b:?}"); }
        }
        for e in &d.edges { for p in &e.points { assert!(p.0 >= -0.5 && p.1 >= -0.5 && p.0 <= d.width + 0.5 && p.1 <= d.height + 0.5, "line out: {e:?}"); } }
    }
    #[test]
    fn what_is_not_understood_stays_as_it_was() {
        for t in ["", "gantt\n title x", "pie\n \"a\": 1", "graph TD\n A[abierto", "hola", "sequenceDiagram"] { assert_eq!(read(t), None, "{t}"); }
    }
    #[test]
    fn words_are_cleaned_and_broken() {
        assert_eq!(wrap("\"**Uno** dos<br/>tres\"", 12.0, 500.0), ["Uno dos", "tres"]);
        assert_eq!(wrap("palabras que no caben juntas", 12.0, 90.0).len(), 3);
    }
    #[test]
    fn the_title_of_the_header_is_kept() { assert_eq!(read("---\ntitle: Un pedido\n---\nflowchart LR\n A-->B").unwrap().title.as_deref(), Some("Un pedido")); }
}
