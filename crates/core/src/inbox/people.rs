//! What the user calls each number and each address: the names of their contacts, told by whoever may read them. They live in
//! memory while the app is open and are never written.
use std::{collections::HashMap, sync::{Arc, RwLock}};

#[derive(Default)]
pub struct People {
    /// By digits or by mail address, as it is.
    exact: HashMap<String, String>,
    /// Numbers kept without their country, by their digits.
    loose: Vec<(String, String)>,
}
/// Fewer digits than this at the end of a number do not say whose it is.
const ENOUGH: usize = 8;

fn digits(text: &str) -> String { text.chars().filter(char::is_ascii_digit).collect() }
/// What a number or a mail address is looked up by. A sender with a name for a number has none.
fn key(address: &str) -> Option<String> {
    let address = address.trim();
    if address.contains('@') { return Some(address.to_lowercase()); }
    if address.chars().any(char::is_alphabetic) { return None; }
    let digits = digits(address);
    let digits = digits.strip_prefix("00").map(str::to_owned).unwrap_or(digits);
    (!digits.is_empty()).then_some(digits)
}

impl People {
    /// Of pairs of address and name, as the contacts have them.
    pub fn of(all: impl IntoIterator<Item = (String, String)>) -> People {
        let mut people = People::default();
        for (address, name) in all {
            let name = name.trim();
            let (Some(key), false) = (key(&address), name.is_empty()) else { continue };
            let whole = address.contains('@') || address.trim().starts_with('+') || address.trim().starts_with("00");
            if !whole { let tail = key.trim_start_matches('0'); if tail.len() >= ENOUGH { people.loose.push((tail.to_owned(), name.to_owned())); } }
            people.exact.entry(key).or_insert_with(|| name.to_owned());
        }
        people
    }
    fn is_empty(&self) -> bool { self.exact.is_empty() && self.loose.is_empty() }
    /// The name of an address. One kept without its country is the one that ends the same, unless two people do.
    pub fn called(&self, address: &str) -> Option<&str> {
        let key = key(address)?;
        if let Some(name) = self.exact.get(&key) { return Some(name); }
        if key.contains('@') { return None; }
        let mut found = self.loose.iter().filter(|(tail, _)| key.ends_with(tail.as_str())).map(|(_, name)| name.as_str());
        let first = found.next()?;
        found.all(|other| other == first).then_some(first)
    }
}

static KNOWN: RwLock<Option<Arc<People>>> = RwLock::new(None);
pub fn know(people: Option<People>) { *KNOWN.write().unwrap_or_else(|e| e.into_inner()) = people.map(Arc::new); }
/// Whether the contacts are here: without them nobody can be called a stranger.
pub fn ready() -> bool { KNOWN.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|p| !p.is_empty()) }
pub fn called(address: &str) -> Option<String> {
    let people = KNOWN.read().unwrap_or_else(|e| e.into_inner()).clone()?;
    people.called(address).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn made(all: &[(&str, &str)]) -> People { People::of(all.iter().map(|(a, n)| (a.to_string(), n.to_string()))) }

    #[test]
    fn a_number_is_the_same_however_it_was_kept() {
        let people = made(&[("+1 (415) 825-1762", "Grok Bot"), ("987 654 321", "Ana"), ("0034 600 000 001", "Leo"), ("Eva@Correo.pe", "Eva"), ("(269) 486-3618", "Iris"), ("611", "Operadora"), ("+51 900 000 000", " ")]);
        for (address, name) in [("+14158251762", "Grok Bot"), ("14158251762", "Grok Bot"), ("+51987654321", "Ana"), ("+34600000001", "Leo"), ("eva@correo.pe", "Eva"), ("12694863618", "Iris"), ("611", "Operadora")] {
            assert_eq!(people.called(address), Some(name), "{address}");
        }
        // A company that signs with its name, a short code, a stranger, and one kept with no name.
        for address in ["ENTEL", "85999", "+51987654322", "otra@correo.pe", "+51900000000", "", "+51611"] { assert_eq!(people.called(address), None, "{address}"); }
    }

    #[test]
    fn with_no_contacts_nobody_is_a_stranger() {
        assert!(People::default().is_empty() && made(&[("ENTEL", "Entel"), ("+51 900 000 000", " ")]).is_empty() && !made(&[("987654321", "Ana")]).is_empty());
    }

    #[test]
    fn two_that_end_the_same_are_nobody() {
        let people = made(&[("987654321", "Ana"), ("987 654 321", "Luis"), ("911111111", "Eva"), ("911-111-111", "Eva")]);
        assert_eq!((people.called("+51987654321"), people.called("+51911111111")), (None, Some("Eva")));
    }
}
