//! The faces and covers of what was listened to. The history only keeps names, so the pictures are looked for once, a few at a time, and
//! where they are is remembered on this computer.
use std::{collections::{BTreeMap, BTreeSet}, path::PathBuf, sync::{Arc, Mutex, mpsc}};

use super::{Play, find_song, Pick, shop};
use crate::{net::Net, words::fold};

#[derive(Clone, Debug)]
pub(super) enum Wish { Face(String), Sleeve(String, String) }
impl Wish {
    fn key(&self) -> String { match self { Self::Face(name) => format!("a\u{1F}{}", fold(name)), Self::Sleeve(artist, title) => format!("t\u{1F}{}", Play::key_of(artist, title)) } }
    /// Only this name is sent, to Apple's catalogue.
    fn look(&self, net: &dyn Net, country: &str) -> Option<String> {
        match self {
            Self::Face(name) => shop::face(net, &shop::who(net, name, country)?.link?)?.photo,
            Self::Sleeve(artist, title) => find_song(net, &Pick::new(&super::lead(artist), title, ""), country)?.art,
        }
    }
}
pub(super) struct Wardrobe { file: PathBuf, kept: BTreeMap<String, String>, asked: BTreeSet<String>, waiting: usize, line: Option<mpsc::Sender<Wish>> }
impl Wardrobe {
    pub fn new(file: PathBuf) -> Self {
        let kept = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { file, kept, asked: BTreeSet::new(), waiting: 0, line: None }
    }
    pub fn learn(&mut self, name: &str, photo: &str) { self.kept.insert(Wish::Face(name.into()).key(), photo.into()); }
    /// What is known. Otherwise it is asked for once, and `back` tells when it comes.
    pub fn want(&mut self, wish: Wish, net: &Arc<dyn Net>, country: &str, back: impl Fn(String, Option<String>) + Send + Sync + 'static) -> Option<String> {
        let key = wish.key();
        if let Some(known) = self.kept.get(&key) { return Some(known.clone()) }
        if !self.asked.insert(key) { return None }
        self.waiting += 1;
        let line = self.line.get_or_insert_with(|| {
            let (line, wishes) = mpsc::channel::<Wish>();
            let (wishes, back) = (Arc::new(Mutex::new(wishes)), Arc::new(back));
            for _ in 0..3 {
                let (wishes, back, net, country) = (wishes.clone(), back.clone(), net.clone(), country.to_string());
                std::thread::spawn(move || loop {
                    let next = wishes.lock().unwrap().recv();
                    let Ok(wish) = next else { return };
                    back(wish.key(), wish.look(&*net, &country));
                });
            }
            line
        });
        let _ = line.send(wish);
        None
    }
    pub fn came(&mut self, key: String, found: Option<String>) {
        self.waiting = self.waiting.saturating_sub(1);
        if let Some(found) = found { self.kept.insert(key, found); }
        // Written once they have all come, and only for this user.
        if self.waiting == 0 && let Ok(all) = serde_json::to_vec(&self.kept) { let _ = crate::prefs::keep(&self.file, &all); }
    }
}
