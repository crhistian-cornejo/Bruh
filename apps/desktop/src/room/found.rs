//! What the search of the bar has read of each conversation. Folding every message again in each frame, and again for each letter,
//! is what made it slow: here each one is folded once, and only again when it changes.
use crate::sides::list::{finds, fold};
use bruh_core::model::Chat;
use std::collections::HashMap;

/// What tells that the messages are no longer the ones that were read.
type Stamp = (u64, usize, usize);
struct Read { stamp: Stamp, text: String, last: (String, bool) }
#[derive(Default)]
pub struct Found { chats: HashMap<String, Read> }
impl Found {
    /// The same as `list::finds` with every message.
    pub fn finds(&mut self, query: &str, c: &Chat) -> bool {
        // The name and the project are short: when they have it, no message is read.
        if finds(query, &c.title, c.project.as_deref(), std::iter::empty()) { return true; }
        let wanted = fold(query.trim());
        let stamp = (c.updated.to_bits(), c.items.len(), c.items.iter().map(|i| i.text.len()).sum());
        if !self.chats.get(&c.id).is_some_and(|r| r.stamp == stamp) {
            // Each message apart, so nothing is found across two of them.
            let text = c.items.iter().map(|i| fold(&i.text)).collect::<Vec<_>>().join("\0");
            self.chats.insert(c.id.clone(), Read { stamp, text, last: Default::default() });
        }
        let Some(read) = self.chats.get_mut(&c.id) else { return false };
        let (before, hit) = (read.last.0.as_str(), read.last.1);
        if before == wanted { return hit; }
        // What did not have the beginning does not have the whole.
        let hit = !(!before.is_empty() && !hit && wanted.starts_with(before)) && read.text.contains(&wanted);
        read.last = (wanted, hit);
        hit
    }
    pub fn clear(&mut self) { self.chats = HashMap::new(); }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::Found;
    use crate::sides::list::finds;
    use bruh_core::model::{Chat, Item};

    #[test]
    fn it_finds_what_the_plain_way_finds_and_sees_what_changes() {
        let mut chat = Chat { id: "a".into(), title: "Canción".into(), project: Some("/x/Música".into()), items: vec![Item::mine("Hola ÁRBOL"), Item::note("verde", false)], ..Chat::default() };
        let mut found = Found::default();
        for q in ["", "can", "cancion", "musica", "arbol", "arbolv", "arbol verde", "zz", "zzz", "ver"] {
            let plain = finds(q, &chat.title, chat.project.as_deref(), chat.items.iter().map(|i| i.text.as_str()));
            assert_eq!(found.finds(q, &chat), plain, "{q}");
        }
        assert!(!found.finds("azul", &chat));
        chat.items[1].text = "azul".into();
        assert!(found.finds("azul", &chat));
        chat.title = "Otra".into();
        assert!(!found.finds("cancion", &chat));
    }
}
