//! The languages of Bruh. The Spanish text is the key: it stays in the code as it was, and English and Chinese come from
//! `words/*.json`, as `{"texto": ["text", "文字"]}`. A test reads the sources and fails when a marked text has no words.
mod dates;
pub use dates::*;

use std::{collections::HashMap, fmt::Display, sync::{OnceLock, atomic::{AtomicU8, Ordering}}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang { Es, En, Zh }

impl Lang {
    /// As it is kept in the preferences.
    pub fn code(self) -> &'static str { match self { Lang::Es => "es", Lang::En => "en", Lang::Zh => "zh" } }
    pub fn of(code: &str) -> Option<Lang> {
        match code.split(['-', '_']).next()? { "es" => Some(Lang::Es), "en" => Some(Lang::En), "zh" => Some(Lang::Zh), _ => None }
    }
    /// How a prompt written in Spanish names it, to ask a model to answer in it.
    pub fn in_prompt(self) -> &'static str { match self { Lang::Es => "español", Lang::En => "inglés", Lang::Zh => "chino simplificado" } }
}

/// Spanish until the app says otherwise, so what never chooses (the tests) reads as it always did.
static NOW: AtomicU8 = AtomicU8::new(0);
pub fn now() -> Lang { match NOW.load(Ordering::Relaxed) { 1 => Lang::En, 2 => Lang::Zh, _ => Lang::Es } }
pub fn set(lang: Lang) { NOW.store(lang as u8, Ordering::Relaxed) }

/// The language the user speaks to Bruh, which may be another than the one of the app: what listens and what answers follow it.
static SPOKEN: AtomicU8 = AtomicU8::new(u8::MAX);
pub fn spoken() -> Lang { match SPOKEN.load(Ordering::Relaxed) { 0 => Lang::Es, 1 => Lang::En, 2 => Lang::Zh, _ => now() } }
pub fn speak(lang: Lang) { SPOKEN.store(lang as u8, Ordering::Relaxed) }
/// Learns it from something the user wrote or said. `true` when it is another than before. What is not clear changes nothing.
pub fn heard(text: &str) -> bool {
    let before = spoken();
    let Some(lang) = tongue(text) else { return false };
    speak(lang);
    lang != before
}
/// The language of a text, by its commonest words: only when they leave no doubt. Code and addresses say nothing.
pub fn tongue(text: &str) -> Option<Lang> {
    const ES: [&str; 44] = ["el", "la", "los", "las", "un", "una", "de", "del", "que", "qué", "en", "y", "es", "por", "para", "con", "como", "cómo", "se", "lo", "mi", "me", "te", "esta", "este", "esto", "hay", "está", "pero", "si", "más", "muy", "quiero", "puedes", "haz", "abre", "pon", "hola", "gracias", "ahora", "dónde", "cuánto", "al", "sobre"];
    const EN: [&str; 44] = ["the", "a", "an", "of", "and", "to", "is", "are", "in", "on", "for", "with", "that", "this", "it", "my", "you", "i", "what", "how", "where", "when", "why", "can", "could", "do", "does", "please", "not", "be", "was", "open", "make", "hello", "hi", "thanks", "from", "your", "me", "should", "would", "have", "has", "there"];
    let text: String = text.split("```").step_by(2).collect::<Vec<_>>().join(" ").chars().take(1500).collect();
    let han = text.chars().filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c)).count();
    let latin = text.chars().filter(|c| c.is_ascii_alphabetic()).count();
    // A Chinese character is worth a whole word of the others.
    if han >= 2 && han * 4 > latin { return Some(Lang::Zh); }
    let (mut es, mut en) = (0, 0);
    for word in text.split_whitespace().filter(|w| !w.contains(['/', '_', '`', '@'])) {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        es += usize::from(ES.contains(&word.as_str())) + usize::from(word.contains(['ñ', 'á', 'é', 'í', 'ó', 'ú']));
        en += usize::from(EN.contains(&word.as_str()));
    }
    es += text.matches(['¿', '¡']).count() * 2;
    if es >= 2 && es > en * 2 { Some(Lang::Es) } else if en >= 2 && en > es * 2 { Some(Lang::En) } else { None }
}

/// What the user chose, or else the language of the computer.
pub fn choose(chosen: &str) -> Lang { Lang::of(chosen).unwrap_or_else(system) }

/// The first of the languages of the computer that Bruh speaks. English for any other.
pub fn system() -> Lang {
    if let Some(lang) = std::env::var("BRUH_LANG").ok().and_then(|code| Lang::of(&code)) { return lang }
    preferred().iter().find_map(|code| Lang::of(code)).unwrap_or(Lang::En)
}
#[cfg(target_os = "macos")]
fn preferred() -> Vec<String> { objc2_foundation::NSLocale::preferredLanguages().iter().map(|one| one.to_string()).collect() }
#[cfg(windows)]
fn preferred() -> Vec<String> {
    let mut name = [0u16; 85];
    let length = unsafe { windows_sys::Win32::Globalization::GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
    if length > 1 { vec![String::from_utf16_lossy(&name[..length as usize - 1])] } else { vec![] }
}
#[cfg(not(any(target_os = "macos", windows)))]
fn preferred() -> Vec<String> { std::env::var("LANG").into_iter().collect() }

const FILES: [&str; 21] = [
    include_str!("../words/room.json"), include_str!("../words/scenery.json"), include_str!("../words/canvas.json"),
    include_str!("../words/cards.json"), include_str!("../words/typing.json"), include_str!("../words/app.json"),
    include_str!("../words/core.json"), include_str!("../words/system.json"), include_str!("../words/hands.json"),
    include_str!("../words/voice.json"), include_str!("../words/papers.json"), include_str!("../words/link.json"),
    include_str!("../words/computer.json"), include_str!("../words/phones.json"), include_str!("../words/browser.json"),
    include_str!("../words/board.json"), include_str!("../words/pulls.json"), include_str!("../words/vault.json"),
    include_str!("../words/design.json"), include_str!("../words/templates.json"), include_str!("../words/git.json"),
];
fn words() -> &'static HashMap<String, [String; 2]> {
    static WORDS: OnceLock<HashMap<String, [String; 2]>> = OnceLock::new();
    WORDS.get_or_init(|| FILES.iter().flat_map(|file| serde_json::from_str::<HashMap<String, [String; 2]>>(file).expect("words")).collect())
}

/// A text in the language of now. One with no words stays in Spanish.
pub fn tr(es: &'static str) -> &'static str { in_lang(now(), es) }
pub fn in_lang(lang: Lang, es: &'static str) -> &'static str {
    let at = match lang { Lang::Es => return es, Lang::En => 0, Lang::Zh => 1 };
    words().get(es).map_or(es, |both| both[at].as_str())
}

/// Puts the values in their places: `{}` in order, `{0}` by number and `{name}` by name, so a language can move them.
pub fn fill(pattern: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(pattern.len() + 16);
    let (mut rest, mut next) = (pattern, 0);
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if tail.starts_with("{{") || tail.starts_with("}}") { out.push_str(&tail[..1]); rest = &tail[2..]; continue; }
        let Some(end) = tail.find('}').filter(|_| tail.starts_with('{')) else { out.push_str(&tail[..1]); rest = &tail[1..]; continue; };
        let key = &tail[1..end];
        let value = if key.is_empty() { next += 1; values.get(next - 1) } else {
            key.parse::<usize>().ok().and_then(|i| values.get(i)).or_else(|| values.iter().find(|v| v.0 == key))
        };
        match value { Some(value) => out.push_str(&value.1.to_string()), None => out.push_str(&tail[..=end]) }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

/// `t!("Ajustes")`: the text in the language of now.
#[macro_export]
macro_rules! t { ($es:literal) => { $crate::tr($es) }; }
/// `tf!("Quedan {} de {total}", left, total = all)`: like `format!`, with the pattern in the language of now. Every value is
/// passed, and one with a format of its own (`{:02}`) is formatted before.
#[macro_export]
macro_rules! tf {
    ($es:literal $(, $($rest:tt)*)?) => { $crate::__tf!([] $crate::tr($es); $($($rest)*)?) };
}
#[doc(hidden)]
#[macro_export]
macro_rules! __tf {
    ([$($done:tt)*] $p:expr;) => { $crate::fill($p, &[$($done)*]) };
    ([$($done:tt)*] $p:expr; $name:ident = $value:expr $(, $($rest:tt)*)?) => { $crate::__tf!([$($done)* (stringify!($name), &$value),] $p; $($($rest)*)?) };
    ([$($done:tt)*] $p:expr; $value:expr $(, $($rest:tt)*)?) => { $crate::__tf!([$($done)* ("", &$value),] $p; $($($rest)*)?) };
}
/// `mark!("General")`: stays in Spanish, for a constant; `tr` turns it where it is shown.
#[macro_export]
macro_rules! mark { ($es:literal) => { $es }; }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filled() {
        assert_eq!(tf!("{} de {}", 2, 5), "2 de 5");
        assert_eq!(fill("{b}, {a} {{x}} {1}", &[("a", &1), ("b", &2)]), "2, 1 {x} 2");
        let name = "Ana";
        assert_eq!(tf!("Hola, {name}", name = name), "Hola, Ana");
    }
    #[test]
    fn languages() {
        assert_eq!((Lang::of("zh-Hans-CN"), Lang::of("es_PE"), Lang::of("fr")), (Some(Lang::Zh), Some(Lang::Es), None));
        assert_eq!(choose("en"), Lang::En);
    }
}

#[cfg(test)]
mod tongues {
    use super::{Lang, tongue};
    #[test]
    fn the_language_of_what_was_said() {
        assert_eq!(tongue("si el sistema esta en ingles bruh debe responder en el idioma que se le hable"), Some(Lang::Es));
        assert_eq!(tongue("¿Cuánto falta?"), Some(Lang::Es));
        assert_eq!(tongue("Can you open the settings and make it darker?"), Some(Lang::En));
        assert_eq!(tongue("把 README 翻译成英文"), Some(Lang::Zh));
        // A borrowed word, a path or a block of code say nothing.
        for text in ["ok", "src/main.rs", "```\nif this is the end\n```", "commit", ""] { assert_eq!(tongue(text), None, "{text}"); }
        assert_eq!(tongue("haz un commit con el fix de «the button is not on the left»"), None);
    }
}
