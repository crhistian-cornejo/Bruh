//! How an answer is read: by lines, as `ReplyBlock.swift` does, and inside each line by its marks. Plain logic, without a window.
use crate::math::{self, find};
use regex::Regex;
use std::{borrow::Cow, ops::Range, sync::LazyLock};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub text: String, pub heading: bool, pub bullet: Option<String>, pub code: bool, pub language: String,
    /// A fence still waiting for its end, while the answer is being written.
    pub open: bool,
    pub table: Vec<Vec<String>>, pub space: f32,
    /// Words of somebody else, a line across, and how deep a list is inside another.
    pub quote: bool, pub rule: bool, pub depth: u8,
    /// A formula on its own line: `text` is its LaTeX, and `open` says its end has not arrived.
    pub math: bool,
}
impl Block {
    /// Drawn on its own, with its own frame: code, a table or a picture.
    pub fn stands(&self) -> bool { self.code || !self.table.is_empty() || self.picture() }
    pub fn picture(&self) -> bool { !self.code && self.bullet.is_none() && self.text.starts_with("![") && self.text.ends_with(')') }
    /// What it was written as, for who draws the pieces that stand alone.
    pub fn source(&self) -> String {
        if self.code { return format!("```{}\n{}\n```", self.language, self.text); }
        if !self.table.is_empty() {
            let row = |r: &[String]| format!("| {} |", r.join(" | "));
            let mut out = vec![row(&self.table[0]), row(&vec!["---".to_owned(); self.table[0].len()])];
            out.extend(self.table[1..].iter().map(|r| row(r)));
            return out.join("\n");
        }
        self.text.clone()
    }
}

fn numbered(line: &str) -> Option<usize> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let bytes = line.as_bytes();
    ((1..=3).contains(&digits) && matches!(bytes.get(digits), Some(b'.' | b')')) && bytes.get(digits + 1) == Some(&b' ')).then_some(digits + 2)
}

/// Two spaces or a tab for each list it is inside of, four at most.
fn deep(row: &str) -> u8 { (row.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 2 } else { 1 }).sum::<usize>() / 2).min(4) as u8 }

/// The sign of the fence a line opens or closes, ``` or ~~~. Inside one, only its own sign closes it.
pub fn fence(line: &str, inside: Option<char>) -> Option<char> {
    let sign = if line.starts_with("```") { '`' } else if line.starts_with("~~~") { '~' } else { return None };
    inside.is_none_or(|open| open == sign).then_some(sign)
}

/// The few tags answers use for what Markdown lacks. Only a pair is taken away, and never inside code: a tag that is spoken
/// of stays. None when nothing is left of the line.
fn untagged(line: &str) -> Option<Cow<'_, str>> {
    static TAGS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| [(r"<br\s*/?>", " "), (r"<kbd>(.*?)</kbd>", "`$1`"), (r"<summary>(.*?)</summary>", "**$1**"),
        (r"<sub>(.*?)</sub>", "$1"), (r"<sup>(.*?)</sup>", "$1"), (r"<u>(.*?)</u>", "$1"), (r"^</?details(\s[^>]*)?>$", "")].map(|(p, n)| (Regex::new(&format!("(?i){p}")).expect("pattern"), n)).into());
    if !line.contains('<') { return Some(Cow::Borrowed(line)); }
    let pieces: Vec<&str> = line.split('`').collect();
    let whole = pieces.len() % 2 == 1;
    let out = pieces.iter().enumerate().map(|(i, piece)| {
        let mut piece = Cow::Borrowed(*piece);
        if whole && i % 2 == 0 { for (tag, new) in TAGS.iter() { if tag.is_match(&piece) { piece = Cow::Owned(tag.replace_all(&piece, *new).into_owned()); } } }
        piece
    }).collect::<Vec<_>>().join("`");
    (!out.trim().is_empty()).then(|| Cow::Owned(out.trim().to_owned()))
}

/// The mark of a footnote inside a line, small and high: «[^1]» is «¹». Not in code nor in a formula.
pub fn noted(text: &str) -> Cow<'_, str> {
    static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\^(\d{1,3})\]").expect("pattern"));
    if !text.contains("[^") { return Cow::Borrowed(text); }
    let formulas = find::spans(text);
    MARK.replace_all(text, |c: &regex::Captures| {
        let at = c.get(0).unwrap().start();
        if text[..at].matches('`').count() % 2 == 1 || formulas.iter().any(|(r, _)| r.contains(&at)) { return c[0].to_owned(); }
        c[1].bytes().map(|d| ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][(d - b'0') as usize]).collect()
    })
}
/// The code that begins at `n` by its indent alone, and how many lines it takes: four spaces after an empty line, unless
/// they go on with a point of a list.
pub fn indented(rows: &[&str], n: usize) -> Option<(String, usize)> {
    let deep = |r: &str| (r.starts_with("    ") || r.starts_with('\t')) && !r.trim().is_empty();
    if !deep(rows[n]) || !n.checked_sub(1).is_none_or(|above| rows[above].trim().is_empty()) { return None; }
    for row in rows[..n].iter().rev() {
        let line = row.trim();
        if line.is_empty() { continue; }
        if ["- ", "* ", "+ "].iter().any(|m| line.starts_with(m)) || numbered(line).is_some() { return None; }
        if !row.starts_with([' ', '\t']) { break; }
    }
    let mut end = rows[n..].iter().take_while(|r| r.trim().is_empty() || deep(r)).count();
    while rows[n + end - 1].trim().is_empty() { end -= 1; }
    let bare = |r: &&str| r.strip_prefix('\t').or_else(|| r.strip_prefix("    ")).unwrap_or(r).trim_end().to_owned();
    Some((rows[n..n + end].iter().map(bare).collect::<Vec<_>>().join("\n"), end))
}
/// What a footnote says, with its name: «[^1]: …».
fn footnote(line: &str) -> Option<(&str, &str)> {
    let (name, said) = line.strip_prefix("[^")?.split_once("]:")?;
    (!name.is_empty() && !name.contains([' ', ']'])).then(|| (name, said.trim()))
}

/// What a line starts with: the hashes of a heading or the mark of a list.
fn marked(item: &mut Block, line: &str, row: &str) {
    let hashes = line.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
        item.heading = true;
        item.text = line[hashes + 1..].to_owned();
    } else if ["- ", "* ", "+ "].iter().any(|m| line.starts_with(m)) {
        let mut rest = &line[2..];
        let mut sign = "•";
        for (mark, s) in [("[ ] ", "☐"), ("[x] ", "☑"), ("[X] ", "☑")] { if let Some(r) = rest.strip_prefix(mark) { rest = r; sign = s; } }
        item.bullet = Some(sign.into());
        item.text = rest.to_owned();
        item.depth = deep(row);
    } else if let Some(end) = numbered(line) {
        item.bullet = Some(line[..end - 1].to_owned());
        item.text = line[end..].to_owned();
        item.depth = deep(row);
    }
}

pub fn parse(text: &str) -> Vec<Block> {
    let mut result: Vec<Block> = Vec::new();
    let (mut inside, mut gap) = (None, 0.0f32);
    let rows: Vec<&str> = text.split('\n').collect();
    let mut skip = 0;
    for (n, row) in rows.iter().copied().enumerate() {
        if n < skip { continue; }
        let line = row.trim();
        if let Some(sign) = fence(line, inside) {
            inside = if inside.is_none() { Some(sign) } else { None };
            let fenced = inside.is_some();
            if fenced { result.push(Block { code: true, language: line.trim_start_matches(sign).trim().to_lowercase(), open: true, space: if result.is_empty() { 0.0 } else { 9.0 }, ..Block::default() }); }
            else if result.last().is_some_and(|b| b.code && b.text.is_empty()) { result.pop(); }
            else if let Some(b) = result.last_mut().filter(|b| b.code) {
                b.open = false;
                if let Some(tex) = find::fenced(&b.language, &b.text) { *b = Block { math: true, text: tex.to_owned(), space: b.space, ..Block::default() }; }
            }
            gap = if fenced { 0.0 } else { 9.0 };
            continue;
        }
        if inside.is_some() { if let Some(b) = result.last_mut() { if !b.text.is_empty() { b.text.push('\n'); } b.text.push_str(row.trim_end_matches('\r')); continue; } }
        if line.is_empty() { gap = 9.0; continue; }
        if let Some(found) = find::display(&rows[n..]) {
            result.push(Block { math: true, text: found.tex, open: !found.closed, space: if result.is_empty() { 0.0 } else { 9.0 }, ..Block::default() });
            (skip, gap) = (n + found.lines, 9.0);
            continue;
        }
        // A backslash at the end only asks for the break the line already has.
        let line = line.strip_suffix('\\').filter(|l| !l.ends_with('\\')).map_or(line, str::trim_end);
        if let Some((text, lines)) = indented(&rows, n) {
            result.push(Block { code: true, text, space: if result.is_empty() { 0.0 } else { 9.0 }, ..Block::default() });
            (skip, gap) = (n + lines, 9.0);
            continue;
        }
        if let Some((name, said)) = footnote(line) {
            add(&mut result, Block { bullet: Some(format!("{name}.")), text: said.to_owned(), space: gap, ..Block::default() });
            gap = 0.0;
            continue;
        }
        let Some(line) = untagged(line) else { gap = 9.0; continue };
        let line = noted(&line);
        let line: &str = &line;
        // A row of dashes under a line with bars turns both into a table.
        if line.starts_with('|') {
            let cells = find::cells(line);
            let rule = cells.iter().all(|c| !c.is_empty() && c.chars().all(|c| "-: ".contains(c)));
            if gap == 0.0 && result.last().is_some_and(|b| !b.table.is_empty()) { if !rule { result.last_mut().unwrap().table.push(cells); } }
            else if !rule { result.push(Block { table: vec![cells], space: if result.is_empty() { 0.0 } else { 9.0 }, ..Block::default() }); gap = 0.0; }
            continue;
        }
        if result.last().is_some_and(|b| !b.table.is_empty()) && gap == 0.0 { gap = 9.0; }
        if line.len() >= 3 && ['-', '*', '_'].iter().any(|m| line.chars().all(|c| c == *m)) { result.push(Block { rule: true, space: 9.0, ..Block::default() }); gap = 9.0; continue; }
        let mut item = Block { text: line.to_owned(), space: gap, ..Block::default() };
        if let Some(said) = line.strip_prefix('>') {
            let said = said.trim_start_matches('>');
            let said = said.strip_prefix(' ').unwrap_or(said);
            (item.quote, item.text) = (true, said.trim_start().to_owned());
            // A quote holds lists and headings of its own.
            marked(&mut item, said.trim_start(), said);
        } else {
            marked(&mut item, line, row);
            if item.heading { item.space = if result.is_empty() { 0.0 } else { 14.0 }; }
        }
        add(&mut result, item);
        gap = 0.0;
    }
    result
}

/// A line, parted where one of its formulas needs a line to itself.
fn add(result: &mut Vec<Block>, item: Block) {
    if !item.text.contains(['$', '\\']) { return result.push(item); }
    let parts = find::parted(&item.text, math::tall);
    if let [find::Part::Words(_)] = parts[..] { return result.push(item); }
    for (n, part) in parts.into_iter().enumerate() {
        let mut next = item.clone();
        if n > 0 {
            next.space = 4.0;
            // What goes on stands under the words of its point, without another mark.
            if next.bullet.take().is_some() { next.depth += 1; }
            next.heading = false;
        }
        match part { find::Part::Words(words) => next.text = words.to_owned(), find::Part::Formula(tex) => { next = Block { math: true, text: tex.to_owned(), space: next.space.max(4.0), quote: next.quote, depth: next.depth + next.bullet.is_some() as u8, ..Block::default() }; } }
        result.push(next);
    }
}

/// The blocks of a text that grows: what is before its last blank line outside code does not change, so it is read once.
#[derive(Default)]
pub struct Parsed { text: String, stable: usize, fixed: usize, pub blocks: Vec<Block> }
impl Parsed {
    pub fn update(&mut self, text: &str) {
        if self.text == text { return; }
        if !text.starts_with(&self.text[..self.stable]) { (self.stable, self.fixed) = (0, 0); self.blocks.clear(); }
        self.blocks.truncate(self.fixed);
        let mut more = parse(&text[self.stable..]);
        if let (false, Some(first)) = (self.blocks.is_empty(), more.first_mut()) { if first.heading { first.space = 14.0; } else { first.space = 9.0; } }
        self.blocks.extend(more);
        // The next boundary: the last blank line with every fence before it closed, once what follows is known not to be
        // indented: that may go on with what is above.
        let mut at = self.stable;
        let (mut inside, mut cut, mut blank) = (None, None, None);
        for row in text[self.stable..].split_inclusive('\n') {
            if !row.trim().is_empty() { if let (Some(_), false) = (blank.take(), row.starts_with([' ', '\t'])) { cut = Some(at); } }
            at += row.len();
            let line = row.trim();
            if let Some(sign) = fence(line, inside) { inside = if inside.is_none() { Some(sign) } else { None }; } else if line.is_empty() && inside.is_none() && row.ends_with('\n') { blank = Some(()); }
        }
        if let Some(cut) = cut { if cut > self.stable { self.fixed += parse(&text[self.stable..cut]).len(); self.stable = cut; } }
        self.text = text.to_owned();
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Mark { pub bold: bool, pub italic: bool, pub code: bool, pub strike: bool }
/// A formula among the words: its LaTeX, and how it was written, which is what is copied.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Math { pub tex: String, pub source: String }
/// What holds the place of a formula until the line is laid out.
pub const HOLE: &str = "\u{FFFC}";
/// A line without its marks: where each style, each link and each formula are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line { pub text: String, pub marks: Vec<(Range<usize>, Mark)>, pub links: Vec<(Range<usize>, String)>, pub maths: Vec<(Range<usize>, Math)>,
    /// The files and folders named in code: their logo goes before them, and `names.rs` opens those that are in the project.
    pub names: Vec<Range<usize>>,
    /// The chips of the pages it cites, made by `cites.rs` once it is known what was looked at.
    pub cites: Vec<super::cites::Cite> }
impl Line {
    /// Its words, with each formula as it was written.
    pub fn said(&self) -> String {
        let mut out = self.text.clone();
        for (range, math) in self.maths.iter().rev() { out.replace_range(range.clone(), &math.source); }
        out
    }
    fn push(&mut self, piece: &str, mark: Mark) {
        if piece.is_empty() { return; }
        let from = self.text.len();
        self.text.push_str(piece);
        if mark == Mark::default() { return; }
        match self.marks.last_mut() { Some((r, m)) if r.end == from && *m == mark => r.end = self.text.len(), _ => self.marks.push((from..self.text.len(), mark)) }
    }
}
/// The room a file takes before its name, for its icon. None of it lets the line end there: the icon stays with its name.
pub const CHIP: &str = "\u{202F}\u{00A0}\u{00A0}\u{00A0}\u{00A0}\u{00A0}";
/// Narrower room for the 13 px badge inside inline code file names, so the gap to the name matches file links and tables.
pub const NAME_CHIP: &str = "\u{202F}\u{00A0}\u{00A0}\u{00A0}\u{202F}";

/// The end of what an opening mark opens, if it closes in this line.
fn closing(text: &str, mark: &str) -> Option<usize> {
    let mut from = 0;
    // The signs of a formula close nothing.
    let maths = if text.contains(['$', '\\']) { find::spans(text) } else { vec![] };
    while let Some(at) = text[from..].find(mark) {
        let mut at = from + at;
        if let Some((range, _)) = maths.iter().find(|(r, _)| r.contains(&at)) { from = range.end; continue; }
        // In `**a *b***` the last two close the outer one.
        if mark.len() == 2 { while text[at + 2..].starts_with(&mark[..1]) { at += 1; } }
        // It closes right after a word, never after a space or with nothing inside.
        if at > 0 && !text[..at].ends_with(' ') && !(mark.len() == 1 && text[at + 1..].starts_with(mark)) { return Some(at); }
        from = at + mark.len();
    }
    None
}
/// `[title](url)`: the title, the url and how much it takes.
fn link(text: &str) -> Option<(&str, &str, usize)> {
    let mut depth = 0;
    let close = text.char_indices().find(|(_, c)| { if *c == '[' { depth += 1 } else if *c == ']' { depth -= 1 } depth == 0 })?.0;
    let rest = &text[close + 1..];
    if !rest.starts_with('(') { return None; }
    let mut depth = 0;
    let end = rest.char_indices().find(|(_, c)| { if *c == '(' { depth += 1 } else if *c == ')' { depth -= 1 } depth == 0 })?.0;
    let url = rest[1..end].trim().trim_start_matches('<').trim_end_matches('>');
    Some((&text[1..close], url, close + 1 + end + 1))
}
pub fn web(url: &str) -> bool { url.starts_with("https://") || url.starts_with("http://") }
/// A file of this computer, as a model writes it. Never another computer of the network.
pub fn file(url: &str) -> Option<&str> {
    let path = url.strip_prefix("file://").unwrap_or(url);
    let drive = path.as_bytes().get(1) == Some(&b':') && path.as_bytes()[0].is_ascii_alphabetic();
    ((path.starts_with('/') && !path.starts_with("//") && !path.starts_with("/\\")) || drive).then_some(path)
}

/// Whether a piece of code is only the name of a file of a language with a logo, with its folders or without them.
pub fn named(code: &str) -> bool {
    let code = bruh_core::files::bare(code);
    let whole = code.chars().all(|c| c.is_alphanumeric() || "._-/\\@+~".contains(c));
    if code.ends_with('/') { return whole && (3..=120).contains(&code.len()) && !code.contains("//") && code.chars().any(char::is_alphabetic); }
    let leaf = code.rsplit(['/', '\\']).next().unwrap_or(code);
    whole && code.len() <= 120 && leaf.rsplit_once('.').is_some_and(|(stem, end)| !stem.is_empty() && super::brand::known(&end.to_lowercase()))
}

fn inline(src: &str, mark: Mark, out: &mut Line, depth: u8) {
    let mut plain = 0;
    let mut at = 0;
    while at < src.len() {
        let rest = &src[at..];
        let c = rest.chars().next().unwrap();
        let before = src[..at].chars().next_back();
        let mut took = None;
        if let Some(found) = if c == '$' || c == '\\' { find::at(src, at) } else { None } {
            out.push(&src[plain..at], mark);
            let source = &rest[..found.len];
            // One that cannot be read stays as it was written.
            if math::set(found.tex, false).is_some() {
                let from = out.text.len();
                out.push(HOLE, mark);
                out.maths.push((from..out.text.len(), Math { tex: found.tex.to_owned(), source: source.to_owned() }));
            } else { out.push(source, Mark { code: true, ..mark }); }
            took = Some(found.len);
        } else if c == '\\' && rest[1..].chars().next().is_some_and(|n| n.is_ascii_punctuation()) {
            out.push(&src[plain..at], mark);
            let n = rest[1..].chars().next().unwrap();
            out.push(&rest[1..1 + n.len_utf8()], mark);
            took = Some(1 + n.len_utf8());
        } else if c == '`' {
            let ticks = rest.bytes().take_while(|b| *b == b'`').count();
            if let Some(end) = rest[ticks..].find(&rest[..ticks]) {
                out.push(&src[plain..at], mark);
                let code = rest[ticks..ticks + end].trim_matches(' ');
                let from = out.text.len();
                if named(code) { out.push(NAME_CHIP, Mark { code: false, ..mark }); }
                out.push(code, Mark { code: true, ..mark });
                if named(code) { out.names.push(from..out.text.len()); }
                took = Some(ticks * 2 + end);
            }
        } else if c == '*' || c == '_' || c == '~' {
            let twice = rest[1..].starts_with(c);
            let token = &rest[..if twice { 2 } else { 1 }];
            // `_` inside a word, as in file_name, is only a letter.
            let inside = c == '_' && before.is_some_and(char::is_alphanumeric);
            let opens = rest[token.len()..].chars().next().is_some_and(|n| !n.is_whitespace()) && !inside && (c != '~' || twice) && depth < 6;
            if opens { if let Some(end) = closing(&rest[token.len()..], token) {
                out.push(&src[plain..at], mark);
                let next = match (c, twice) { ('~', _) => Mark { strike: true, ..mark }, (_, true) => Mark { bold: true, ..mark }, _ => Mark { italic: true, ..mark } };
                inline(&rest[token.len()..token.len() + end], next, out, depth + 1);
                took = Some(token.len() * 2 + end);
            } }
        } else if c == '[' {
            if let Some((title, url, len)) = link(rest) {
                out.push(&src[plain..at], mark);
                let from = out.text.len();
                if file(url).is_some() { out.push(CHIP, Mark::default()); if title.chars().count() <= 12 { inline(&title.replace(' ', "\u{00A0}"), mark, out, depth + 1) } else { inline(title, mark, out, depth + 1) } out.push("\u{202F}", Mark::default()); }
                else { inline(title, mark, out, depth + 1); }
                out.links.push((from..out.text.len(), url.to_owned()));
                took = Some(len);
            }
        } else if c == '<' && (rest[1..].starts_with("https://") || rest[1..].starts_with("http://")) {
            if let Some(end) = rest.find('>') {
                out.push(&src[plain..at], mark);
                let from = out.text.len();
                out.push(&rest[1..end], mark);
                out.links.push((from..out.text.len(), rest[1..end].to_owned()));
                took = Some(end + 1);
            }
        } else if c == 'h' && web(rest) && !before.is_some_and(char::is_alphanumeric) {
            let mut end = rest.find(|c: char| c.is_whitespace() || "<>\"`|".contains(c)).unwrap_or(rest.len());
            while end > 0 && ".,;:!?)]*_'".contains(rest[..end].chars().next_back().unwrap()) { end -= 1; }
            if end > 8 {
                out.push(&src[plain..at], mark);
                let from = out.text.len();
                out.push(&rest[..end], mark);
                out.links.push((from..out.text.len(), rest[..end].to_owned()));
                took = Some(end);
            }
        }
        match took { Some(n) => { at += n; plain = at; } None => at += c.len_utf8() }
    }
    out.push(&src[plain..], mark);
}
pub fn line(src: &str) -> Line { let mut out = Line::default(); inline(src, Mark::default(), &mut out, 0); out }
/// While it is written, a mark still open is closed for the eye, so the words do not jump when it closes.
pub fn partial(src: &str) -> String {
    let mut s = find::settled(src).to_owned();
    if s.matches("**").count() % 2 == 1 { if s.ends_with("**") { s.truncate(s.len() - 2); } else { s.push_str("**"); } }
    if s.ends_with('*') && !s.ends_with("**") { s.pop(); }
    if s.matches('`').count() % 2 == 1 && !s.contains("```") { if s.ends_with('`') { s.pop(); } else { s.push('`'); } }
    s
}
/// Without the marks, in one line: for a quote.
pub fn plain(text: &str) -> String {
    let rule = |l: &str| !l.is_empty() && l.chars().all(|c| "|:- \t".contains(c));
    let mut words = String::new();
    // The data of what Bruh draws says nothing read aloud or quoted.
    let mut drawn = false;
    for row in text.lines().filter(|l| {
        let fence = l.trim_start().strip_prefix("```").map(str::trim);
        let hide = drawn || fence.is_some_and(|name| bruh_core::ui::LANGUAGES.contains(&name) || name == "chart");
        drawn = hide && !(drawn && fence == Some(""));
        !hide && fence.is_none() && !rule(l.trim())
    }) {
        let mut bare = row.trim();
        let hashes = bare.bytes().take_while(|b| *b == b'#').count();
        if hashes > 0 && bare[hashes..].starts_with(' ') { bare = &bare[hashes..]; }
        for m in ["- ", "* ", "• ", "> "] { if let Some(r) = bare.strip_prefix(m) { bare = r; } }
        words.push_str(&line(bare).said().replace('|', " "));
        words.push(' ');
    }
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn notes_and_indented_code() {
        let all = parse("Ver[^1] y `[^1]`.\n\n    let a = 1;\n\n      b\n\nSigue.\n\n- uno\n\n    del punto\n\n[^1]: La nota.");
        let seen: Vec<_> = all.iter().map(|b| (b.code, b.bullet.as_deref().unwrap_or(""), b.text.as_str())).collect();
        assert_eq!(seen, [(false, "", "Ver¹ y `[^1]`."), (true, "", "let a = 1;\n\n  b"), (false, "", "Sigue."), (false, "•", "uno"), (false, "", "del punto"), (false, "1.", "La nota.")]);
    }
    #[test]
    fn the_data_of_a_block_is_not_read() {
        assert_eq!(super::plain("Mira:\n```places\n{\"places\":[]}\n```\nY ya.\n```sh\nls\n```"), "Mira: Y ya. ls");
    }
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{CHIP, Mark, Parsed, file, line, parse, partial, plain};

    #[test]
    fn lines_become_blocks_as_in_swift() {
        let all = parse("# Título\nUno\n\n- a\n- [x] b\n2. c\n```rust\nfn a() {}\n\n```\n| x | y |\n|---|---|\n| 1 | 2 |\nfin");
        assert!(all[0].heading && all[0].space == 0.0);
        assert_eq!((all[1].text.as_str(), all[1].space), ("Uno", 0.0));
        assert_eq!((all[2].bullet.as_deref(), all[2].space), (Some("•"), 9.0));
        assert_eq!(all[3].bullet.as_deref(), Some("☑"));
        assert_eq!((all[4].bullet.as_deref(), all[4].text.as_str()), (Some("2."), "c"));
        assert!(all[5].code && !all[5].open && all[5].language == "rust" && all[5].text == "fn a() {}\n");
        assert_eq!(all[6].table, vec![vec!["x", "y"], vec!["1", "2"]]);
        assert_eq!((all[7].text.as_str(), all[7].space), ("fin", 9.0));
        assert!(parse("```py\nx")[0].open);
    }
    #[test]
    fn reading_as_it_grows_is_the_same_as_reading_it_all() {
        let whole = "## Plan\n\n$$\na = b\n$$\n\nCon $x$ y $$\n\ny ya.\n\nPrimero esto.\nY esto.\n\n```sh\necho a\n\necho b\n```\n\n- uno\n- dos\n\n# Fin\n\n| a |\n|-|\n| 1 |\n\nYa.";
        let mut grown = Parsed::default();
        for (i, c) in whole.char_indices() { grown.update(&whole[..i + c.len_utf8()]); assert_eq!(grown.blocks, parse(&whole[..i + c.len_utf8()]), "at {i}"); }
        grown.update("otra cosa");
        assert_eq!(grown.blocks, parse("otra cosa"));
    }
    #[test]
    fn quotes_rules_and_lists_inside_lists() {
        let all = parse("- uno\n  - dos\n\t1. tres\n\n> dijo\n---\nfin");
        assert_eq!(all.iter().map(|b| b.depth).collect::<Vec<_>>(), [0, 1, 1, 0, 0, 0]);
        assert!(all[3].quote && all[3].text == "dijo" && all[4].rule && all[5].text == "fin");
        assert!(!parse("**\n--")[0].rule);
    }
    #[test]
    fn marks_become_styles_and_links() {
        let l = line("Un **muy *fino*** `a_b` de file_name_x y [web](https://x.dev/a(1)) o https://y.dev.");
        assert_eq!(l.text, "Un muy fino a_b de file_name_x y web o https://y.dev.");
        assert!(l.marks.iter().any(|(r, m)| &l.text[r.clone()] == "fino" && *m == Mark { bold: true, italic: true, ..Mark::default() }));
        assert!(l.marks.iter().any(|(r, m)| &l.text[r.clone()] == "a_b" && m.code));
        assert_eq!(l.links.iter().map(|(r, u)| (&l.text[r.clone()], u.as_str())).collect::<Vec<_>>(), [("web", "https://x.dev/a(1)"), ("https://y.dev", "https://y.dev")]);
        let f = line("Mira [a.rs](/tmp/a.rs).");
        assert_eq!(f.text, format!("Mira {CHIP}a.rs\u{202F}."));
        assert_eq!(line("2 * 3 * 4").text, "2 * 3 * 4");
        assert_eq!(line("\\*no\\*").text, "*no*");
    }
    #[test]
    fn tildes_quoted_lists_and_the_few_tags() {
        let all = parse("~~~js\n```\n~~~\n> - uno\n> 2. dos\nFin\\\nUn<br>dos con <kbd>K</kbd> y `<br>`, la etiqueta <div>.\n<details>\n<summary>Más</summary>\n</details>");
        assert_eq!((all[0].code, all[0].language.as_str(), all[0].text.as_str(), all[0].open), (true, "js", "```", false));
        assert_eq!(all[1..].iter().map(|b| (b.quote, b.bullet.as_deref(), b.text.as_str())).collect::<Vec<_>>(),
            [(true, Some("•"), "uno"), (true, Some("2."), "dos"), (false, None, "Fin"), (false, None, "Un dos con `K` y `<br>`, la etiqueta <div>."), (false, None, "**Más**")]);
    }
    #[test]
    fn formulas_keep_their_place_among_the_words() {
        let l = line("Si **$x_1$** y $y_2$, cuesta $5 y luego $10.");
        assert_eq!(l.text, format!("Si {h} y {h}, cuesta $5 y luego $10.", h = super::HOLE));
        assert_eq!(l.maths.iter().map(|(_, m)| m.tex.as_str()).collect::<Vec<_>>(), ["x_1", "y_2"]);
        assert!(l.marks.iter().any(|(r, m)| *r == l.maths[0].0 && m.bold));
        assert_eq!(l.said(), "Si $x_1$ y $y_2$, cuesta $5 y luego $10.");
        assert_eq!(line("$\\nosuch{1}$").text, "$\\nosuch{1}$");
        let all = parse("Uno\n$$\nx=1\n$$\n- queda $$y$$ así\n\n```math\nz\n```\n$$\nw =");
        assert_eq!(all.iter().map(|b| (b.math, b.text.as_str(), b.open)).collect::<Vec<_>>(), [(false, "Uno", false), (true, "x=1", false), (false, "queda", false), (true, "y", false), (false, "así", false), (true, "z", false), (true, "w =", true)]);
    }
    #[test]
    fn only_local_files_are_opened() {
        assert_eq!(file("file:///tmp/a"), Some("/tmp/a"));
        assert_eq!(file("C:\\a"), Some("C:\\a"));
        assert!(file("//server/share").is_none() && file("file:////server/x").is_none() && file("javascript:alert(1)").is_none() && file("a.txt").is_none());
    }
    #[test]
    fn half_written_marks_and_quotes() {
        assert_eq!(partial("es **muy"), "es **muy**");
        assert_eq!(partial("es **"), "es ");
        assert_eq!(partial("es *"), "es ");
        assert_eq!(plain("## Uno\n- **dos**\n|---|\n| 3 | 4 |"), "Uno dos 3 4");
    }
}
