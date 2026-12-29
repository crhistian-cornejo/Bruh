use fancy_regex::Regex;
use std::sync::LazyLock;

/// What has been said so far. The recogniser starts again after a pause, so finished phrases are kept apart.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dictation {
    fixed: String,
    live: String,
}

impl Dictation {
    pub fn text(&self) -> String {
        [self.fixed.as_str(), &self.live].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join(" ")
    }
    pub fn hear(&mut self, phrase: &str) {
        let first = |s: &str| s.split(' ').find(|word| !word.is_empty()).map(str::to_lowercase);
        if phrase.chars().count() * 2 < self.live.chars().count() && first(phrase) != first(&self.live) {
            self.settle();
        }
        if !phrase.is_empty() {
            self.live = phrase.to_owned();
        }
    }
    pub fn settle(&mut self) {
        self.fixed = self.text();
        self.live.clear();
    }
}

static WAKE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:hey|ey|ei|oye|hola)[ ,]+(?:bro|bruh|dude|bru|brother|brú|du[d]?)\b[ ,.!?]*").expect("rule"));

/// What comes after «Hey Bro», or nothing when it was not said.
pub fn wake_phrase(phrase: &str) -> Option<&str> {
    WAKE.find(phrase).ok().flatten().map(|found| &phrase[found.end()..])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_follows_the_call() {
        assert_eq!(wake_phrase("Hey Bro, abre un bubble"), Some("abre un bubble"));
        assert_eq!(wake_phrase("Texto sin activación"), None);
        assert_eq!(wake_phrase("Oye bruh"), Some(""));
    }
    #[test]
    fn phrases_add_up() {
        let mut said = Dictation::default();
        said.hear("revisa el");
        said.hear("Revisa el reproductor de música");
        assert_eq!(said.text(), "Revisa el reproductor de música");
        said.hear("y dime");
        assert_eq!(said.text(), "Revisa el reproductor de música y dime");
        said.settle();
        said.hear("");
        said.hear("algo");
        assert!(said.text().ends_with("y dime algo"));
    }
}
