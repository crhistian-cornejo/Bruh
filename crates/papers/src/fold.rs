//! Finding words as a person looks for them: «informacion» finds «Informa-\nción».
use std::ops::Range;

/// A text in small letters, without accents and with one space where there was any blank. It knows where each piece was.
pub struct Folded { pub text: String, from: Vec<u32> }
impl Folded {
    pub fn new(raw: &str) -> Folded {
        let mut out = Folded { text: String::with_capacity(raw.len()), from: Vec::with_capacity(raw.len() + 1) };
        let mut all = raw.char_indices().peekable();
        while let Some((at, c)) = all.next() {
            // A word cut at the end of its line is one word. «\u{ad}» is a cut that is not even seen.
            if c == '\u{ad}' { continue; }
            if c == '-' && all.peek().is_some_and(|n| n.1 == '\n') && out.text.ends_with(char::is_alphabetic) { all.next(); continue; }
            if c.is_whitespace() { if !out.text.is_empty() && !out.text.ends_with(' ') { out.add(at, ' '); } continue; }
            for c in c.to_lowercase() { if let Some(c) = bare(c) { out.add(at, c); } }
        }
        if out.text.ends_with(' ') { out.text.pop(); out.from.pop(); }
        out.from.push(raw.len() as u32);
        out
    }
    /// Also without what parts the thousands of its numbers, so that «37840», «37.840», «37,840» and «37 840» are the same.
    pub fn joined(self) -> Folded {
        let all = self.text.as_bytes();
        let digit = |at: usize| all.get(at).is_some_and(u8::is_ascii_digit);
        let parts = |at: usize| matches!(all[at], b'.' | b',' | b' ') && at > 0 && digit(at - 1) && (1..=3).all(|n| digit(at + n)) && !digit(at + 4);
        let cuts: Vec<usize> = (0..all.len()).filter(|at| parts(*at)).collect();
        if cuts.is_empty() { return self; }
        let mut out = Folded { text: String::with_capacity(self.text.len()), from: Vec::with_capacity(self.from.len()) };
        let mut start = 0;
        for cut in cuts.into_iter().chain([self.text.len()]) {
            out.text.push_str(&self.text[start..cut]);
            out.from.extend_from_slice(&self.from[start..cut]);
            start = cut + 1;
        }
        out.from.extend(self.from.last());
        out
    }
    fn add(&mut self, at: usize, c: char) { self.text.push(c); self.from.extend(std::iter::repeat_n(at as u32, c.len_utf8())); }
    /// Where it is in the text as it was. `what` comes folded.
    pub fn find(&self, what: &str) -> Vec<Range<usize>> {
        if what.is_empty() { return vec![]; }
        self.text.match_indices(what).filter_map(|(at, _)| self.raw(at..at + what.len())).collect()
    }
    /// A piece of this text in the text as it was.
    pub fn raw(&self, at: Range<usize>) -> Option<Range<usize>> {
        if at.is_empty() { return None; }
        let last = *self.from.get(at.end - 1)? as usize;
        let next = self.from[at.end..].iter().map(|n| *n as usize).find(|n| *n > last).unwrap_or(last + 1);
        Some(self.from[at.start] as usize..next)
    }
}
fn bare(c: char) -> Option<char> {
    Some(match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a', 'é' | 'è' | 'ë' | 'ê' => 'e', 'í' | 'ì' | 'ï' | 'î' => 'i', 'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o', 'ú' | 'ù' | 'ü' | 'û' => 'u', 'ñ' => 'n', 'ç' => 'c',
        '’' | '‘' => '\'', '“' | '”' | '«' | '»' => '"', '–' | '—' | '‑' => '-',
        // The accent on its own, after its letter.
        '\u{300}'..='\u{36f}' => return None,
        c => c,
    })
}
/// The words around a place, in one line, and where the place is among them.
pub fn around(text: &str, at: Range<usize>, reach: usize) -> (String, Range<usize>) {
    let line = |t: &str| { let mut out = String::with_capacity(t.len()); for c in t.chars() { if c.is_whitespace() { if !out.ends_with(' ') { out.push(' '); } } else { out.push(c); } } out };
    let from = text[..at.start].char_indices().rev().take(reach).last().map_or(at.start, |c| c.0);
    let to = text[at.end..].char_indices().nth(reach).map_or(text.len(), |c| at.end + c.0);
    // Never from the middle of a word.
    let from = if from == 0 { 0 } else { text[from..at.start].find(char::is_whitespace).map_or(from, |n| from + n) };
    let to = if to == text.len() { to } else { text[at.end..to].rfind(char::is_whitespace).map_or(to, |n| at.end + n) };
    let mut out = String::from(if from > 0 { "…" } else { "" });
    out.push_str(line(&text[from..at.start]).trim_start());
    let start = out.len();
    out.push_str(line(&text[at.clone()]).trim());
    let range = start..out.len();
    out.push_str(line(&text[at.end..to]).trim_end());
    if to < text.len() { out.push('…'); }
    (out, range)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_finds_as_a_person_looks() {
        let raw = "La Informa-\nción del\n  AÑO";
        let found = Folded::new(raw).find(&Folded::new("informacion  del año").text);
        assert_eq!(found.len(), 1);
        assert_eq!(&raw[found[0].clone()], "Informa-\nción del\n  AÑO");
        assert!(Folded::new(raw).find(&Folded::new("nada").text).is_empty());
        assert_eq!(&raw[Folded::new(raw).find("cion")[0].clone()], "ción");
    }
    #[test]
    fn a_number_is_the_same_with_or_without_its_thousands() {
        let raw = "Total: 1.037.840,50 € y pi 3,14159 en 2026.";
        let text = Folded::new(raw).joined();
        assert_eq!(text.text, "total: 1037840,50 € y pi 3,14159 en 2026.");
        assert_eq!(&raw[text.find("1037840")[0].clone()], "1.037.840");
        assert_eq!(&raw[text.find("2026.")[0].clone()], "2026.");
        for way in ["37840", "37.840", "37,840", "37 840", "37\u{a0}840"] { assert_eq!(Folded::new(way).joined().text, "37840"); }
        assert_eq!(Folded::new("").joined().text, "");
    }
    #[test]
    fn around_says_where_it_is() {
        let (said, at) = around("uno dos tres cuatro\ncinco seis", 8..12, 5);
        assert_eq!((said.as_str(), &said[at]), ("…dos tres…", "tres"));
        let (said, at) = around("hola mundo", 5..10, 90);
        assert_eq!((said.as_str(), &said[at]), ("hola mundo", "mundo"));
    }
}
