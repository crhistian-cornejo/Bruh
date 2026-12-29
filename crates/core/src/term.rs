//! The cells of a terminal, and what programs do to them with their control codes (`TermGrid.swift`). It only knows about
//! text, so it can be checked without a window.
mod codes;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, VecDeque};
use unicode_segmentation::UnicodeSegmentation;

/// -1 is the colour of the theme, 0 to 255 the palette, and from 1 << 24 a colour of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style { pub ink: i32, pub back: i32, pub bold: bool, pub dim: bool, pub italic: bool, pub underline: bool, pub inverse: bool }
impl Default for Style { fn default() -> Style { Style { ink: -1, back: -1, bold: false, dim: false, italic: false, underline: false, inverse: false } } }

/// From here on the number of a cell is not a character but the place of a cluster of several.
const MANY: u32 = 0x8000_0000;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    code: u32,
    pub style: Style,
    /// The second half of a wide character.
    pub tail: bool,
}
impl Default for Cell { fn default() -> Cell { Cell { code: ' ' as u32, style: Style::default(), tail: false } } }
impl Cell {
    /// Nothing to draw in it.
    pub fn blank(&self) -> bool { self.code == ' ' as u32 }
    /// One character that draws alone and as wide as a letter: a run of these is written at once.
    pub fn ascii(&self) -> Option<char> { (!self.tail && self.code < 128).then(|| self.code as u8 as char) }
}

pub const LIMIT: usize = 5000;

/// What the program asked to be told, and how the commands of this piece ended.
#[derive(Default, Debug)]
pub struct Fed { pub reply: String, pub told: Vec<i32> }

#[derive(Clone, Copy)]
enum State { Ground, Escape, Control, Words, WordsEscape, Charset }

struct Other { lines: Vec<Vec<Cell>>, x: usize, y: usize, style: Style }

pub struct Grid {
    pub columns: usize,
    pub rows: usize,
    lines: Vec<Vec<Cell>>,
    /// What went off the top, oldest first.
    past: VecDeque<Vec<Cell>>,
    pub x: usize,
    pub y: usize,
    pub shows_cursor: bool,
    pub app_keys: bool,
    pub bracketed: bool,
    style: Style,
    top: usize,
    bottom: usize,
    wraps: bool,
    full: bool,
    saved: (usize, usize, Style),
    other: Option<Box<Other>>,
    state: State,
    codes: String,
    bytes: Vec<u8>,
    wanted: usize,
    last: u32,
    joins: bool,
    /// The clusters of several characters, each one kept once.
    many: Vec<String>,
    known: HashMap<String, u32>,
    /// How many lines the past lost at its start, ever: a place kept from before moves back by what was lost since.
    pub dropped: usize,
}

/// Wide in this table or drawn as a picture.
pub fn is_wide(c: char) -> bool {
    match c as u32 {
        0x1100..=0x115F | 0x2E80..=0x303E | 0x3041..=0x33FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xA000..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x20000..=0x3FFFD => true,
        v => v > 0x2000 && (unicode_width::UnicodeWidthChar::width(c) == Some(2) || (0x1F1E6..=0x1F1FF).contains(&v)),
    }
}
/// Accents and the pieces of an emoji, which join the character before them. A skin tone does not: it is a picture of its own.
fn joins(c: char) -> bool { c >= '\u{300}' && unicode_width::UnicodeWidthChar::width(c) == Some(0) && format!("a{c}").graphemes(true).count() == 1 }

impl Grid {
    pub fn new(columns: usize, rows: usize) -> Grid {
        let (columns, rows) = (columns.max(2), rows.max(1));
        Grid {
            columns, rows, lines: vec![vec![Cell::default(); columns]; rows], past: VecDeque::new(), x: 0, y: 0, shows_cursor: true, app_keys: false, bracketed: false,
            style: Style::default(), top: 0, bottom: rows - 1, wraps: true, full: false, saved: (0, 0, Style::default()), other: None, state: State::Ground, codes: String::new(),
            bytes: vec![], wanted: 0, last: ' ' as u32, joins: false, many: vec![], known: HashMap::new(), dropped: 0,
        }
    }
    pub fn alternate(&self) -> bool { self.other.is_some() }
    /// Lines that went off the top.
    pub fn past(&self) -> usize { self.past.len() }
    /// All the lines, those that went off the top included.
    pub fn count(&self) -> usize { self.past.len() + self.rows }
    /// Empty outside what there is, so a place kept from before never breaks it.
    pub fn line(&self, i: usize) -> &[Cell] {
        let all = if i < self.past.len() { &self.past[i] } else if let Some(l) = self.lines.get(i - self.past.len()) { l } else { return &[] };
        &all[..all.len().min(self.columns)]
    }
    pub fn write(&self, cell: &Cell, into: &mut String) {
        if cell.code >= MANY { into.push_str(&self.many[(cell.code - MANY) as usize]); } else { into.push(char::from_u32(cell.code).unwrap_or(' ')); }
    }
    pub fn words<'a>(&self, cells: impl Iterator<Item = &'a Cell>) -> String {
        let mut out = String::new();
        for cell in cells.filter(|c| !c.tail) { self.write(cell, &mut out); }
        out
    }
    /// What is between two places (line and column), without the spaces at the end of each line.
    pub fn text(&self, from: (usize, usize), to: (usize, usize)) -> String {
        (from.0..=from.0.max(to.0)).filter(|&i| i < self.count()).map(|i| {
            let cells = self.line(i);
            let first = if i == from.0 { from.1 } else { 0 };
            let end = if i == to.0 { to.1 } else { cells.len() };
            let row = self.words(cells.iter().skip(first).take(end.saturating_sub(first)));
            row.trim_end_matches(' ').to_owned()
        }).collect::<Vec<_>>().join("\n")
    }

    pub fn feed(&mut self, data: &[u8]) -> Fed {
        let mut fed = Fed::default();
        for &byte in data {
            if self.wanted > 0 {
                if byte & 0xC0 == 0x80 {
                    self.bytes.push(byte);
                    self.wanted -= 1;
                    if self.wanted == 0 { for c in String::from_utf8_lossy(&std::mem::take(&mut self.bytes)).chars() { self.take(c, &mut fed); } }
                    continue;
                }
                self.wanted = 0;
                self.take('\u{FFFD}', &mut fed);
            }
            if byte < 0x80 { self.take(byte as char, &mut fed) }
            else if (0xC2..0xF5).contains(&byte) { self.bytes = vec![byte]; self.wanted = if byte < 0xE0 { 1 } else if byte < 0xF0 { 2 } else { 3 }; }
            else { self.take('\u{FFFD}', &mut fed) }
        }
        fed
    }
    pub fn resize(&mut self, columns: usize, rows: usize) {
        let (wide, tall) = (columns.max(2), rows.max(1));
        if (wide, tall) == (self.columns, self.rows) { return; }
        // Lines keep what does not fit, so making it wider again brings it back.
        fn widen(line: &mut Vec<Cell>, wide: usize) { if line.len() < wide { line.resize(wide, Cell::default()); } }
        fn cut(all: &mut Vec<Vec<Cell>>, y: &mut usize, mut keeps: Option<&mut VecDeque<Vec<Cell>>>, wide: usize, tall: usize) {
            while all.len() > tall {
                if *y + 1 < all.len() { all.pop(); } else { let gone = all.remove(0); if let Some(past) = &mut keeps { past.push_back(gone); } *y = y.saturating_sub(1); }
            }
            while all.len() < tall {
                if let Some(mut back) = keeps.as_mut().and_then(|past| past.pop_back()) { widen(&mut back, wide); all.insert(0, back); *y += 1; } else { all.push(vec![Cell::default(); wide]); }
            }
            *y = (*y).min(tall - 1);
        }
        self.columns = wide;
        for line in &mut self.lines { widen(line, wide); }
        let plain = self.other.is_none();
        cut(&mut self.lines, &mut self.y, plain.then_some(&mut self.past), wide, tall);
        if let Some(other) = &mut self.other {
            for line in &mut other.lines { widen(line, wide); }
            cut(&mut other.lines, &mut other.y, Some(&mut self.past), wide, tall);
        }
        self.rows = tall;
        (self.top, self.bottom) = (0, tall - 1);
        self.x = self.x.min(wide - 1);
        self.full = false;
    }
}

/// The languages whose blocks are commands for a shell.
const SHELLS: [&str; 7] = ["bash", "sh", "zsh", "shell", "console", "terminal", "shell-session"];
/// What can be run of a block of code: only shell. Of an example with the output, only the lines typed.
pub fn commands(text: &str, language: &str) -> Option<String> {
    let language = language.to_lowercase();
    if !SHELLS.contains(&language.as_str()) && language != "shellsession" { return None; }
    let lines: Vec<&str> = text.split('\n').collect();
    let typed: Vec<&str> = lines.iter().filter(|l| l.starts_with("$ ") || l.starts_with("% ")).map(|l| &l[2..]).collect();
    let all = if typed.is_empty() { lines } else { typed };
    let joined = all.join("\n");
    let trimmed = joined.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}
/// What is sent of a text that is pasted: without codes that would act on their own.
pub fn pasted(text: &str, bracketed: bool) -> String {
    let clean: String = text.replace("\r\n", "\n").chars().filter(|&c| c == '\n' || c == '\t' || !(c < ' ' || c == '\u{7f}' || ('\u{80}'..='\u{9f}').contains(&c))).map(|c| if c == '\n' { '\r' } else { c }).collect();
    if bracketed { format!("\x1b[200~{clean}\x1b[201~") } else { clean }
}
