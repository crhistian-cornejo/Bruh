//! Takes the words of an automation to the user's phone. The address is the one saved in the settings: no model chooses it.
use std::sync::Arc;

use crate::{Done, daily, prefs::Prefs, words::rule};

/// Where an automation says what it found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Way { #[serde(alias = "telegram")] Notice, Messages }

/// Sends by Messages, only on the Mac.
pub trait Post: Send + Sync { fn message(&self, words: &str, address: &str) -> Done<()>; }

#[derive(Clone)]
pub struct Courier { pub post: Arc<dyn Post>, pub prefs: Prefs }

impl Courier {
    pub fn send(&self, text: &str, way: Way) -> Done<()> {
        let words = plain(text);
        if words.is_empty() { return Err(t!("No había nada que enviar.").into()) }
        match way {
            Way::Notice => Ok(()),
            Way::Messages => self.post.message(&words, &clean(&self.address(), &daily::region()).ok_or(t!("Falta tu número en Ajustes → Automatizaciones."))?),
        }
    }
    pub fn address(&self) -> String { self.prefs.text("automation.address") }
    pub fn set_address(&self, address: &str) { self.prefs.set("automation.address", address) }
}

/// A number with its country, or an email. Nothing when it is neither.
pub fn clean(text: &str, region: &str) -> Option<String> {
    let text = text.trim();
    if text.contains('@') { return rule!(r"^[^\s@]+@[^\s@]+\.[^\s@]+$").is_match(text).then(|| text.into()) }
    if !text.chars().all(|c| c.is_ascii_digit() || " +-().".contains(c)) || text.chars().filter(char::is_ascii_digit).count() < 7 { return None }
    daily::international(text, region).map(|n| format!("+{n}"))
}

/// Messages does not draw Markdown: the marks go and the addresses stay.
pub fn plain(text: &str) -> String {
    let mut text = text.replace("\r\n", "\n");
    let steps = [
        (rule!(r"!?\[([^\]\n]*)\]\((https?://[^\s)]+)\)"), "$1: $2"), (rule!(r"(?m)^\s{0,3}#{1,6}\s+"), ""), (rule!(r"\*\*([^*\n]+)\*\*"), "$1"), (rule!(r"(?m)^(\s*)[*+-]\s+"), "$1• "),
        (rule!(r"(?m)^```.*$\n?"), ""), (rule!(r"`([^`\n]+)`"), "$1"), (rule!(r"(?m)^>\s?"), ""), (rule!(r"\n{3,}"), "\n\n"),
    ];
    for (mark, left) in steps { text = mark.replace_all(&text, left).into_owned() }
    // A link whose name is its own address says it once.
    let text = rule!(r"(https?://\S+): (https?://\S+)").replace_all(&text, |c: &regex::Captures| c[2].strip_prefix(&c[1]).map_or(c[0].to_string(), |rest| format!("{}{rest}", &c[1])));
    text.trim().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_for_a_phone() {
        let said = plain("## Hoy\n\n**Tres** cosas:\n- [Uno](https://a.b/1)\n* `dos`\n\n\n\n> tres\n[https://a.b](https://a.b)\n```rust\nlet x\n```");
        assert_eq!(said, "Hoy\n\nTres cosas:\n• Uno: https://a.b/1\n• dos\n\ntres\nhttps://a.b\nlet x");
    }
    #[test]
    fn addresses() {
        assert_eq!(clean(" ana@correo.pe ", "PE").as_deref(), Some("ana@correo.pe"));
        assert_eq!(clean("987 654 321", "PE").as_deref(), Some("+51987654321"));
        assert_eq!(clean("+34 600 11 22 33", "PE").as_deref(), Some("+34600112233"));
        for no in ["ana@", "hola", "123", "987654321; rm", ""] { assert_eq!(clean(no, "PE"), None, "{no}") }
        assert_eq!(clean("987 654 321", "ZZ"), None);
    }

    struct NoPost;
    impl Post for NoPost { fn message(&self, _: &str, address: &str) -> Done<()> { Err(address.into()) } }

    #[test]
    fn it_goes_to_the_saved_address() {
        let courier = Courier { post: Arc::new(NoPost), prefs: Prefs::memory() };
        assert!(courier.send(" ", Way::Notice).is_err() && courier.send("hola", Way::Notice).is_ok());
        assert!(courier.send("hola", Way::Messages).unwrap_err().contains("Falta tu número"));
        courier.set_address("+51 987 654 321");
        assert_eq!(courier.send("hola", Way::Messages).unwrap_err(), "+51987654321");
    }
}
