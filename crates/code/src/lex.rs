//! Reads code from left to right, so that whatever opens first wins: a `//` inside a string is not a comment and a quote
//! inside a comment is not a string. What it paints is blanked in `plain`, where the word rules then look.
use super::Tone;
use std::ops::Range;

/// Nesting past this is painted flat: a file of ten thousand open tags must not end the stack.
const DEEP: usize = 120;

pub struct Lex<'a> {
    text: &'a str, b: &'a [u8], language: &'a str,
    pub paint: Vec<Option<Tone>>, pub plain: Vec<u8>, pub strings: Vec<Range<usize>>,
    /// The word that ends the heredoc opened on this line.
    heredoc: Option<&'a str>, depth: usize,
}
fn word(c: u8) -> bool { c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80 }

impl<'a> Lex<'a> {
    pub fn new(text: &'a str, language: &'a str) -> Lex<'a> {
        Lex { text, b: text.as_bytes(), language, paint: vec![None; text.len()], plain: text.as_bytes().to_vec(), strings: vec![], heredoc: None, depth: 0 }
    }
    fn is(&self, all: &[&str]) -> bool { all.contains(&self.language) }
    fn at(&self, i: usize, s: &str) -> bool { self.b[i.min(self.b.len())..].starts_with(s.as_bytes()) }
    fn byte(&self, i: usize) -> u8 { self.b.get(i).copied().unwrap_or(0) }
    fn mark(&mut self, r: Range<usize>, tone: Option<Tone>) {
        let r = r.start.min(self.b.len())..r.end.min(self.b.len());
        self.paint[r.clone()].fill(tone);
        for c in &mut self.plain[r] { if *c != b'\n' { *c = b' '; } }
    }
    fn comment(&mut self, from: usize, to: usize) -> usize { self.mark(from..to, Some(Tone::Comment)); to.min(self.b.len()) }
    fn string(&mut self, from: usize, to: usize) -> usize { let to = to.min(self.b.len()); self.mark(from..to, Some(Tone::Str)); self.strings.push(from..to); to }
    /// Just past `end`, or the end of the text: an answer still being written has not closed it yet.
    fn past(&self, from: usize, end: &str) -> usize { self.text.get(from..).and_then(|t| t.find(end)).map_or(self.b.len(), |n| from + n + end.len()) }
    /// Just past the quote that closes, skipping escapes. Nothing if the line (or the text) ends first.
    fn closes(&self, mut i: usize, quote: &str, escapes: bool, lines: bool) -> Option<usize> {
        while i < self.b.len() {
            if escapes && self.b[i] == b'\\' { i += 2; continue; }
            if self.at(i, quote) { return Some(i + quote.len()); }
            if !lines && self.b[i] == b'\n' { return None; }
            i += 1;
        }
        None
    }
    /// The last thing written before `i`, comments and strings aside.
    fn before(&self, i: usize) -> (u8, &[u8]) {
        let code = self.plain[..i].trim_ascii_end();
        let from = code.iter().rposition(|&c| !word(c)).map_or(0, |n| n + 1);
        (code.last().copied().unwrap_or(0), &code[from..])
    }

    fn comment_at(&mut self, i: usize) -> Option<usize> {
        let line = |s: &Lex| s.b[i..].iter().position(|&c| c == b'\n').map_or(s.b.len(), |n| i + n);
        let spaced = i == 0 || self.b[i - 1].is_ascii_whitespace() || self.b[i - 1] == b';';
        let hash = self.b[i] == b'#' && (self.is(&["python", "ruby", "toml", "elixir", "r", "graphql"]) || (self.language == "php" && self.byte(i + 1) != b'[') || (spaced && self.is(&["shell", "yaml", "dockerfile", "makefile", "powershell", "nix"])));
        let slashed = !self.is(&["python", "ruby", "toml", "elixir", "r", "graphql", "shell", "yaml", "dockerfile", "makefile", "powershell", "nix", "sql", "lua", "haskell"]);
        if self.language == "lua" && self.at(i, "--[[") { let to = self.past(i + 4, "]]"); return Some(self.comment(i, to)); }
        if self.language == "haskell" && self.at(i, "{-") { let to = self.past(i + 2, "-}"); return Some(self.comment(i, to)); }
        if self.language == "powershell" && self.at(i, "<#") { let to = self.past(i + 2, "#>"); return Some(self.comment(i, to)); }
        if self.language == "ruby" && self.at(i, "=begin") && (i == 0 || self.b[i - 1] == b'\n') { let to = self.past(i, "\n=end"); return Some(self.comment(i, to)); }
        if (slashed || self.language == "sql" || self.language == "nix") && self.at(i, "/*") {
            let nests = self.is(&["rust", "swift", "kotlin", "scala"]);
            let (mut j, mut open) = (i + 2, 1);
            while j < self.b.len() && open > 0 {
                if self.at(j, "*/") { open -= 1; j += 2; } else if nests && self.at(j, "/*") { open += 1; j += 2; } else { j += 1; }
            }
            return Some(self.comment(i, j));
        }
        // In a style sheet `url(http://…)` has no quotes.
        let slashes = slashed && self.at(i, "//") && !(self.language == "css" && i > 0 && self.b[i - 1] == b':');
        let dashes = self.at(i, "--") && self.is(&["sql", "lua", "haskell"]);
        (hash || slashes || dashes).then(|| { let to = line(self); self.comment(i, to) })
    }

    fn string_at(&mut self, i: usize) -> Option<usize> {
        let c = self.b[i];
        let alone = i == 0 || !word(self.b[i - 1]);
        // Raw strings, where a quote or a backslash inside means nothing.
        if self.language == "rust" && alone && matches!(c, b'r' | b'b' | b'c') {
            let start = i + if self.at(i, "br") || self.at(i, "cr") { 2 } else if c == b'r' { 1 } else { return None };
            let hashes = self.b[start.min(self.b.len())..].iter().take_while(|&&c| c == b'#').count();
            if self.byte(start + hashes) == b'"' { let to = self.past(start + hashes + 1, &format!("\"{}", "#".repeat(hashes))); return Some(self.string(i, to)); }
        }
        if self.is(&["cpp", "c", "objc"]) && self.at(i, "R\"") {
            let open = self.b[i + 2..].iter().take(20).position(|&c| c == b'(')?;
            let to = self.past(i + 3 + open, &format!("){}\"", &self.text[i + 2..i + 2 + open]));
            return Some(self.string(i, to));
        }
        if self.language == "csharp" && (self.at(i, "@\"") || self.at(i, "$@\"") || self.at(i, "@$\"")) {
            let mut j = i + if c == b'@' && self.byte(i + 1) == b'"' { 2 } else { 3 };
            while j < self.b.len() { if self.b[j] == b'"' { if self.byte(j + 1) == b'"' { j += 2; continue; } break; } j += 1; }
            return Some(self.string(i, j + 1));
        }
        if self.language == "swift" && c == b'#' {
            let hashes = self.b[i..].iter().take_while(|&&c| c == b'#').count();
            if self.byte(i + hashes) == b'"' {
                let quote = if self.at(i + hashes, "\"\"\"") { "\"\"\"" } else { "\"" };
                let to = self.past(i + hashes + quote.len(), &format!("{quote}{}", "#".repeat(hashes)));
                return Some(self.string(i, to));
            }
        }
        if (c == b'"' && self.at(i, "\"\"\"") && self.is(&["swift", "python", "java", "kotlin", "scala", "csharp", "toml", "elixir", "dart", "graphql"])) || (c == b'\'' && self.at(i, "'''") && self.is(&["python", "toml", "dart", "elixir"])) {
            let quote = if c == b'"' { "\"\"\"" } else { "'''" };
            let to = self.closes(i + 3, quote, true, true).unwrap_or(self.b.len());
            return Some(self.string(i, to));
        }
        if c == b'`' {
            if self.is(&["javascript", "typescript"]) { return Some(self.template(i)); }
            if !self.is(&["go", "shell", "ruby", "php", "sql", "dart", "text"]) { return None; }
            let to = self.closes(i + 1, "`", self.language != "go", true).unwrap_or(self.b.len());
            return Some(self.string(i, to));
        }
        if c != b'"' && c != b'\'' { return None; }
        if c == b'\'' {
            // A lifetime or a label, unless it closes right after one character.
            if self.language == "rust" {
                let next = self.text[i + 1..].chars().next()?;
                if next != '\\' && self.byte(i + 1 + next.len_utf8()) != b'\'' {
                    let to = i + 1 + self.b[i + 1..].iter().take_while(|&&c| word(c)).count();
                    self.mark(i..to, Some(Tone::Attribute));
                    return Some(to);
                }
            }
            // 1'000'000, and the primes of Haskell.
            if self.is(&["cpp", "c"]) && i > 0 && self.b[i - 1].is_ascii_digit() && self.byte(i + 1).is_ascii_hexdigit() { return None; }
            if self.language == "haskell" && !alone { return None; }
        }
        // An apostrophe in the middle of a plain YAML value opens nothing.
        if self.language == "yaml" && !matches!(self.b[..i].iter().rev().find(|&&c| c != b' ' && c != b'\t'), None | Some(b'\n' | b':' | b'-' | b'[' | b'{' | b',')) { return None; }
        let quote = if c == b'"' { "\"" } else { "'" };
        let lines = self.is(&["shell", "ruby", "php", "sql"]) || (self.language == "rust" && c == b'"');
        let to = self.closes(i + 1, quote, !(c == b'\'' && self.language == "shell"), lines)?;
        Some(self.string(i, to))
    }

    /// A template string: what goes in `${…}` is code.
    fn template(&mut self, i: usize) -> usize {
        let (mut from, mut j) = (i, i + 1);
        while j < self.b.len() {
            match self.b[j] {
                b'\\' => j += 2,
                b'`' => return self.string(from, j + 1),
                b'$' if self.byte(j + 1) == b'{' && self.depth < DEEP => {
                    self.string(from, j + 2);
                    self.depth += 1;
                    j = self.code(j + 2, true);
                    self.depth -= 1;
                    from = j;
                    j += 1;
                }
                _ => j += 1,
            }
        }
        self.string(from, self.b.len())
    }

    /// A regular expression of JavaScript, told apart from a division by what is before it.
    fn pattern_at(&mut self, i: usize) -> Option<usize> {
        let (last, said) = self.before(i);
        if !(last == 0 || b"(,=:[!&|?{};+-*%^~".contains(&last) || [&b"return"[..], b"typeof", b"case"].contains(&said)) { return None; }
        let (mut j, mut class) = (i + 1, false);
        while j < self.b.len() {
            match self.b[j] { b'\n' => return None, b'\\' => j += 1, b'[' => class = true, b']' => class = false, b'/' if !class => { let flags = self.b[j + 1..].iter().take_while(|c| c.is_ascii_alphabetic()).count(); return Some(self.string(i, j + 1 + flags)); } _ => {} }
            j += 1;
        }
        None
    }

    fn name(&self, i: usize) -> usize { i + self.b[i.min(self.b.len())..].iter().take_while(|&&c| word(c) || matches!(c, b'-' | b'.' | b':' | b'@')).count() }

    /// Whether the `<` here opens an element of JSX rather than comparing or giving a type.
    fn jsx(&self, i: usize) -> bool {
        if self.depth >= DEEP || !(self.byte(i + 1).is_ascii_alphabetic() || self.byte(i + 1) == b'>') { return false; }
        let (last, said) = self.before(i);
        if !(last == 0 || b"(=,:?{};&|>[".contains(&last) || said == b"return" || said == b"default") { return false; }
        let end = self.name(i + 1);
        let next = self.byte(end);
        if !(next.is_ascii_whitespace() || next == b'/' || next == b'>') { return false; }
        if next == b'>' && self.text[end + 1..].trim_start().starts_with('(') { return false; }
        if next.is_ascii_whitespace() && self.text[end..].trim_start().starts_with("extends ") { return false; }
        self.text[end..].contains(&format!("</{}", &self.text[i + 1..end])) || self.text[end..].contains("/>")
    }

    /// One tag from its `<`: where it ends and whether it opens something to close.
    pub fn tag(&mut self, i: usize, jsx: bool) -> (usize, bool) {
        let closing = self.byte(i + 1) == b'/';
        let mut j = self.name(i + if closing || matches!(self.byte(i + 1), b'!' | b'?') { 2 } else { 1 });
        self.mark(i..j, Some(Tone::Keyword));
        while j < self.b.len() {
            let c = self.b[j];
            if c == b'>' { self.mark(j..j + 1, Some(Tone::Keyword)); return (j + 1, !closing && !matches!(self.byte(i + 1), b'!' | b'?')); }
            if self.at(j, "/>") || self.at(j, "?>") { self.mark(j..j + 2, Some(Tone::Keyword)); return (j + 2, false); }
            if c == b'"' || c == b'\'' { let to = self.closes(j + 1, if c == b'"' { "\"" } else { "'" }, false, true).unwrap_or(self.b.len()); j = self.string(j, to); }
            else if c == b'{' && jsx && self.depth < DEEP { self.depth += 1; j = self.code(j + 1, true) + 1; self.depth -= 1; }
            else if c == b'<' { break; }
            else if word(c) { let to = self.name(j).max(j + 1); self.mark(j..to, Some(Tone::Number)); j = to; }
            else { self.mark(j..j + 1, None); j += 1; }
        }
        (j, false)
    }

    /// An element of JSX with all inside it: text is plain, and what goes in braces is code.
    fn element(&mut self, i: usize) -> usize {
        let (mut j, open) = if self.byte(i + 1) == b'>' { self.mark(i..i + 2, Some(Tone::Keyword)); (i + 2, true) } else { self.tag(i, true) };
        if !open { return j; }
        self.depth += 1;
        while j < self.b.len() {
            if self.at(j, "</>") { self.mark(j..j + 3, Some(Tone::Keyword)); j += 3; break; }
            if self.at(j, "</") { j = self.tag(j, true).0; break; }
            if self.b[j] == b'{' && self.depth < DEEP { j = self.code(j + 1, true) + 1; }
            else if self.b[j] == b'<' && self.depth < DEEP && (self.byte(j + 1).is_ascii_alphabetic() || self.byte(j + 1) == b'>') { j = self.element(j); }
            else { self.mark(j..j + 1, None); j += 1; }
        }
        self.depth -= 1;
        j
    }

    /// Code from `i` on; with `braces`, up to the `}` that closes what was opened before it.
    pub fn code(&mut self, mut i: usize, braces: bool) -> usize {
        let mut open = 0usize;
        while i < self.b.len() {
            let c = self.b[i];
            if braces && c == b'{' { open += 1; }
            if braces && c == b'}' { if open == 0 { return i; } open -= 1; }
            if let Some(next) = self.comment_at(i) { i = next.max(i + 1); continue; }
            if let Some(next) = self.string_at(i) { i = next.max(i + 1); continue; }
            if self.is(&["javascript", "typescript"]) {
                if c == b'<' && self.jsx(i) { i = self.element(i); continue; }
                if c == b'/' && let Some(next) = self.pattern_at(i) { i = next; continue; }
            }
            if self.is(&["c", "cpp", "objc"]) && c == b'<' && self.before(i).1 == b"include" && let Some(to) = self.closes(i + 1, ">", false, false) { i = self.string(i, to); continue; }
            if c == b'\\' && self.language == "shell" { i += 2; continue; }
            if c == b'<' && self.is(&["shell", "ruby", "php"]) && self.at(i, "<<") {
                let mut j = i + if self.at(i, "<<<") { 3 } else { 2 };
                if matches!(self.byte(j), b'-' | b'~') { j += 1; }
                if matches!(self.byte(j), b'\'' | b'"') { j += 1; }
                let to = j + self.b[j.min(self.b.len())..].iter().take_while(|&&c| word(c)).count();
                // In a shell three are a word handed as input, not a document.
                if to > j && !self.byte(j).is_ascii_digit() && !(self.language == "shell" && self.at(i, "<<<")) { self.heredoc = self.text.get(j..to); i = to + usize::from(matches!(self.byte(to), b'\'' | b'"')); continue; }
                i = j.max(i + 2);
                continue;
            }
            if c == b'\n' && let Some(end) = self.heredoc.take() {
                let mut to = i + 1;
                for line in self.text[i + 1..].split_inclusive('\n') { to += line.len(); if line.trim().trim_end_matches([';', ',', ')']) == end { break; } }
                i = self.string(i + 1, to);
                continue;
            }
            i += 1;
        }
        self.b.len()
    }
}
