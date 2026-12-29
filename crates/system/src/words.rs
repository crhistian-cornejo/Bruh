//! Words as they are compared: without capitals, without accents and without what does not count.
use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
use unicode_segmentation::UnicodeSegmentation;

/// A rule that is compiled once, where it is used.
macro_rules! rule {
    ($text:expr) => {{
        static RULE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new($text).unwrap());
        &*RULE
    }};
}
pub(crate) use rule;

/// Neither capitals nor accents.
pub fn fold(text: &str) -> String { text.nfd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase().nfc().collect() }

/// The same with only one space between words.
pub fn single(text: &str) -> String { text.split_whitespace().collect::<Vec<_>>().join(" ") }

/// The words alone.
pub fn parts(text: &str) -> Vec<String> { fold(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(Into::into).collect() }

/// What a person sees as letters.
pub fn length(text: &str) -> usize { text.graphemes(true).count() }

pub fn first(text: &str, most: usize) -> String { text.graphemes(true).take(most).collect() }

/// A question as it is compared with the ones he knows: without marks, his name or courtesies.
pub fn question(text: &str) -> String {
    static STEPS: LazyLock<[Regex; 3]> = LazyLock::new(|| {
        [r"[¡!¿?.,;:]", r"^\s*(oye |hey )?bruh\b", r"\b(por favor|porfa|porfavor)\b"].map(|x| Regex::new(x).unwrap())
    });
    let line = fold(text);
    let line = STEPS[0].replace_all(&line, " ");
    let line = STEPS[1].replace(&line, "");
    single(&STEPS[2].replace_all(&line, ""))
}

/// Words inside an address: only letters without accents, numbers and `-._~` stay as they are.
pub fn quoted(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) { out.push(byte as char) } else { out += &format!("%{byte:02X}") }
    }
    out
}

/// An address with its questions.
pub fn address(base: &str, query: &[(&str, &str)]) -> String {
    let query: Vec<_> = query.iter().map(|(name, value)| format!("{name}={}", quoted(value))).collect();
    if query.is_empty() { base.into() } else { format!("{base}?{}", query.join("&")) }
}

pub(crate) fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|c| c.to_uppercase().collect::<String>() + &letters.as_str().to_lowercase()).unwrap_or_default()
}

/// Seconds of the wall clock.
pub fn now() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) }

/// Seconds of a clock that only goes forward.
pub fn clock() -> f64 {
    static START: LazyLock<std::time::Instant> = LazyLock::new(std::time::Instant::now);
    START.elapsed().as_secs_f64() + 1.0
}

/// A number below `n`, for what only has to vary.
pub(crate) fn any(n: usize) -> usize {
    use std::hash::{BuildHasher, Hasher};
    if n == 0 { 0 } else { (std::collections::hash_map::RandomState::new().build_hasher().finish() % n as u64) as usize }
}

pub(crate) fn shuffle<T>(rows: &mut [T]) { for i in (1..rows.len()).rev() { rows.swap(i, any(i + 1)) } }

#[cfg(test)]
mod tests {
    #[test]
    fn compared() {
        assert_eq!(super::fold("BÍCEP Año"), "bicep ano");
        assert_eq!(super::question("Bruh, ¿qué suena?"), "que suena");
        assert_eq!(super::quoted("Matisse & Sadko ñ"), "Matisse%20%26%20Sadko%20%C3%B1");
        assert_eq!(super::parts("Error: log 2"), ["error", "log", "2"]);
    }
}
