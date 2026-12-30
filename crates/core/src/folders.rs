//! The folders a user puts the results of a conversation in, inside the format each one is of, and the ones they took out of the
//! list. A result is known by the keys of its versions and not by its file, so one that is moved or erased outside of Bruh
//! breaks nothing, and a new version comes to the folder of the ones before.
use crate::versions::{Notes, Piece, Sort};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The names of the colours a folder may have. Kept by name: one from a later version of Bruh is only not shown.
pub const COLORS: [&str; 8] = ["red", "orange", "yellow", "green", "teal", "blue", "purple", "pink"];
/// The longest name of a folder.
const NAME: usize = 60;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folder {
    pub id: String, pub name: String, /** The format it is in. */ pub sort: Sort,
    /// One of `COLORS`, or none.
    #[serde(skip_serializing_if = "String::is_empty")] pub color: String,
    /// It is folded.
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub shut: bool,
    /// The versions that are in it.
    pub keys: Vec<String>,
}
impl Folder { pub fn has(&self, p: &Piece) -> bool { self.sort == p.sort && p.versions.iter().any(|v| self.keys.contains(&v.key)) } }
/// A version the user erased, and when: the same file made again later is something new.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gone { pub key: String, pub at: f64 }

fn keys(pieces: &[&Piece]) -> Vec<String> { pieces.iter().flat_map(|p| p.versions.iter().map(|v| v.key.clone())).collect() }

impl Notes {
    pub fn folder_of(&self, p: &Piece) -> Option<&Folder> { self.folders.iter().find(|f| f.has(p)) }
    /// Into that folder, out of the one each was in. With none, back to its format. Only what is of the format of the folder goes in.
    pub fn put(&mut self, pieces: &[&Piece], folder: Option<&str>) {
        let sort = folder.and_then(|id| self.folders.iter().find(|f| f.id == id)).map(|f| f.sort);
        // A folder that was undone meanwhile takes nothing from where it is.
        if folder.is_some() && sort.is_none() { return; }
        let those: Vec<&Piece> = pieces.iter().copied().filter(|p| sort.is_none_or(|s| s == p.sort)).collect();
        let keys = keys(&those);
        for f in &mut self.folders { f.keys.retain(|k| !keys.contains(k)); }
        if let Some(f) = self.folders.iter_mut().find(|f| Some(f.id.as_str()) == folder) { f.keys.extend(keys); }
    }
    /// A new folder with them, one in each format they are of. It goes before the others, where it is seen. Answers their names.
    pub fn gather(&mut self, pieces: &[&Piece], name: &str) -> Vec<String> {
        let mut made = vec![];
        for sort in Sort::ALL {
            let those: Vec<&Piece> = pieces.iter().copied().filter(|p| p.sort == sort).collect();
            if those.is_empty() { continue; }
            let id = crate::model::id();
            self.folders.insert(0, Folder { id: id.clone(), name: self.free(sort, name), sort, ..Folder::default() });
            self.put(&those, Some(&id));
            made.push(id);
        }
        made
    }
    /// That name, or with a number when another folder of the format has it.
    fn free(&self, sort: Sort, name: &str) -> String {
        let taken = |name: &str| self.folders.iter().any(|f| f.sort == sort && f.name == name);
        if !taken(name) { return name.into(); }
        (2..).map(|n| format!("{name} {n}")).find(|n| !taken(n)).unwrap_or_default()
    }
    /// One with nothing written keeps the name it had.
    pub fn call(&mut self, id: &str, name: &str) {
        let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(NAME).collect();
        if let Some(f) = self.folders.iter_mut().find(|f| f.id == id && !name.is_empty()) { f.name = name; }
    }
    pub fn paint(&mut self, id: &str, color: &str) { if let Some(f) = self.folders.iter_mut().find(|f| f.id == id) { f.color = color.into(); } }
    pub fn fold(&mut self, id: &str, shut: bool) { if let Some(f) = self.folders.iter_mut().find(|f| f.id == id) { f.shut = shut; } }
    /// The folder goes and what was in it stays in its format.
    pub fn undo(&mut self, id: &str) { self.folders.retain(|f| f.id != id); }
    /// Out of the list for good.
    pub fn forget(&mut self, pieces: &[&Piece], at: f64) {
        let keys = keys(pieces);
        for f in &mut self.folders { f.keys.retain(|k| !keys.contains(k)); }
        for key in keys { if !self.gone.iter().any(|g| g.key == key) { self.gone.push(Gone { key, at }); } }
    }
    /// Whether that file was erased and nothing of what is left shows it.
    pub fn hides(&self, left: &[Piece], path: &Path) -> bool {
        self.gone.iter().any(|g| g.key.split_once('|').is_some_and(|(_, file)| Path::new(file) == path)) && !left.iter().any(|p| p.versions.iter().any(|v| v.file == path))
    }
    /// Another number when something of this changed: it is looked at with every word that is written.
    pub fn stamp(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        (self.back.len(), self.apart.len(), self.gone.len()).hash(&mut h);
        for f in &self.folders { (&f.id, &f.name, &f.color, f.shut, &f.keys).hash(&mut h); }
        h.finish()
    }
}

/// What a format shows: its folders with what is in each, and then the rest. Everything in the order it came.
pub fn laid<'a>(all: &'a [Piece], folders: &'a [Folder], sort: Sort) -> (Vec<(&'a Folder, Vec<&'a Piece>)>, Vec<&'a Piece>) {
    let mut out: Vec<(&Folder, Vec<&Piece>)> = folders.iter().filter(|f| f.sort == sort).map(|f| (f, vec![])).collect();
    let mut loose = vec![];
    for p in all.iter().filter(|p| p.sort == sort) { match out.iter_mut().find(|(f, _)| f.has(p)) { Some((_, of)) => of.push(p), None => loose.push(p) } }
    (out, loose)
}
/// From one to the other, both of them, whichever comes first. Nothing when one is not in the list.
pub fn span(order: &[String], from: &str, to: &str) -> Vec<String> {
    let at = |key: &str| order.iter().position(|k| k == key);
    match (at(from), at(to)) { (Some(a), Some(b)) => order[a.min(b)..=a.max(b)].to_vec(), _ => vec![] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::Item, versions::{Kept, pieces}};

    fn answer(n: u32, files: &[&str]) -> Item {
        let kept = files.iter().map(|f| Kept { file: f.to_string(), copy: String::new(), size: 1, time: n as f64 }).collect();
        Item { id: format!("a{n}"), created: n as f64 * 10.0, files: files.iter().map(|f| f.to_string()).collect(), kept, ..Item::note("Listo", false) }
    }
    fn named<'a>(all: &'a [Piece], names: &[&str]) -> Vec<&'a Piece> { names.iter().map(|n| all.iter().find(|p| p.name() == *n).unwrap()).collect() }
    fn told(all: &[Piece], notes: &Notes, sort: Sort) -> String {
        let names = |of: &[&Piece]| of.iter().map(|p| p.name()).collect::<Vec<_>>().join(" ");
        let (folders, loose) = laid(all, &notes.folders, sort);
        folders.iter().map(|(f, of)| format!("{}[{}] ", f.name, names(of))).collect::<String>() + &names(&loose)
    }

    #[test]
    fn results_go_in_a_folder_to_another_and_back() {
        let items = [answer(1, &["/p/sol.png", "/p/luna.png", "/p/mar.png", "/p/film.mp4"])];
        let mut notes = Notes::default();
        let all = pieces(&items, &notes);
        let a = notes.gather(&named(&all, &["sol", "luna"]), "Cielo");
        assert_eq!((a.len(), told(&all, &notes, Sort::Image)), (1, "Cielo[sol luna] mar".into()));
        let b = notes.gather(&named(&all, &["mar"]), "Agua");
        notes.put(&named(&all, &["luna"]), Some(&b[0]));
        assert_eq!(told(&all, &notes, Sort::Image), "Agua[luna mar] Cielo[sol] ");
        // A film does not go in a folder of pictures, and stays where it was.
        notes.put(&named(&all, &["film"]), Some(&b[0]));
        assert_eq!((told(&all, &notes, Sort::Image).as_str(), told(&all, &notes, Sort::Video).as_str()), ("Agua[luna mar] Cielo[sol] ", "film"));
        notes.put(&named(&all, &["mar", "luna"]), None);
        assert_eq!(told(&all, &notes, Sort::Image), "Agua[] Cielo[sol] luna mar");
        // To one that is no longer there, nothing moves.
        notes.put(&named(&all, &["sol"]), Some("otra"));
        assert_eq!(told(&all, &notes, Sort::Image), "Agua[] Cielo[sol] luna mar");
        notes.undo(&a[0]);
        assert_eq!((told(&all, &notes, Sort::Image), pieces(&items, &notes).len()), ("Agua[] sol luna mar".into(), 4));
    }
    #[test]
    fn a_folder_of_two_formats_is_one_in_each() {
        let items = [answer(1, &["/p/sol.png", "/p/film.mp4"])];
        let mut notes = Notes::default();
        let all = pieces(&items, &notes);
        assert_eq!(notes.gather(&named(&all, &["sol", "film"]), "Viaje").len(), 2);
        assert_eq!((told(&all, &notes, Sort::Image).as_str(), told(&all, &notes, Sort::Video).as_str()), ("Viaje[sol] ", "Viaje[film] "));
    }
    #[test]
    fn names_do_not_repeat_and_an_empty_one_changes_nothing() {
        let items = [answer(1, &["/p/sol.png", "/p/luna.png"])];
        let mut notes = Notes::default();
        let all = pieces(&items, &notes);
        let (a, b) = (notes.gather(&named(&all, &["sol"]), "Carpeta"), notes.gather(&named(&all, &["luna"]), "Carpeta"));
        assert_eq!(notes.folders.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Carpeta 2", "Carpeta"]);
        notes.call(&a[0], "  Para   el  cliente ");
        notes.call(&b[0], "  ");
        assert_eq!(notes.folders.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Carpeta 2", "Para el cliente"]);
    }
    #[test]
    fn a_new_version_comes_to_the_folder_of_the_ones_before() {
        let mut items = vec![answer(1, &["/p/sol.png", "/p/luna.png"])];
        let mut notes = Notes::default();
        let all = pieces(&items, &notes);
        notes.gather(&named(&all, &["sol"]), "Cielo");
        items.push(answer(2, &["/p/sol-v2.png"]));
        let all = pieces(&items, &notes);
        assert_eq!(told(&all, &notes, Sort::Image), "Cielo[sol] luna");
        // Set apart from the others, it goes with none.
        notes.apart.push("a2|/p/sol-v2.png".into());
        assert_eq!(told(&pieces(&items, &notes), &notes, Sort::Image), "Cielo[sol] sol-v2 luna");
    }
    #[test]
    fn what_was_erased_does_not_come_back_until_it_is_made_again() {
        let mut items = vec![answer(1, &["/p/sol.png", "/p/luna.png"]), answer(2, &["/p/sol.png"])];
        // Shown once more as it was: it is no version, and erasing it does not bring it out as a new one.
        let mut again = answer(3, &["/p/sol.png"]);
        again.kept[0].time = 2.0;
        items.push(again);
        let mut notes = Notes::default();
        let all = pieces(&items, &notes);
        notes.gather(&named(&all, &["sol"]), "Cielo");
        notes.forget(&named(&all, &["sol"]), 35.0);
        let left = pieces(&items, &notes);
        assert_eq!((told(&left, &notes, Sort::Image), notes.gone.len()), ("Cielo[] luna".into(), 2));
        assert!(notes.hides(&left, Path::new("/p/sol.png")) && !notes.hides(&left, Path::new("/p/luna.png")));
        items.push(answer(5, &["/p/sol.png"]));
        let left = pieces(&items, &notes);
        assert_eq!(left.iter().map(|p| (p.name(), p.versions.len())).collect::<Vec<_>>(), [("sol".to_owned(), 1), ("luna".into(), 1)]);
        assert!(!notes.hides(&left, Path::new("/p/sol.png")));
    }
    #[test]
    fn one_from_before_versions_that_was_erased_is_new_when_it_is_made_again() {
        let old = Item { kept: vec![], ..answer(1, &["/p/sol.png"]) };
        let mut notes = Notes::default();
        let first = pieces(std::slice::from_ref(&old), &notes);
        notes.forget(&first.iter().collect::<Vec<_>>(), 15.0);
        assert!(pieces(std::slice::from_ref(&old), &notes).is_empty());
        assert_eq!(pieces(&[old, answer(2, &["/p/sol.png"])], &notes).len(), 1);
    }
    #[test]
    fn notes_from_before_folders_are_read_and_new_ones_go_and_come_back() {
        let old: Notes = serde_json::from_str(r#"{"apart":["a1|/p/x.png"]}"#).unwrap();
        assert!(old.folders.is_empty() && old.gone.is_empty() && !old.is_empty());
        assert!(serde_json::from_str::<Notes>("{}").unwrap().is_empty());
        let items = [answer(1, &["/p/sol.png", "/p/luna.png"])];
        let mut notes = Notes::default();
        let all = pieces(&items, &notes);
        let id = notes.gather(&named(&all, &["sol"]), "Cielo").remove(0);
        notes.paint(&id, "teal");
        notes.fold(&id, true);
        assert!(!notes.is_empty());
        assert_eq!(serde_json::from_str::<Notes>(&serde_json::to_string(&notes).unwrap()).unwrap(), notes);
        // What a later version may write is not a reason to lose the conversation.
        let later: Notes = serde_json::from_str(r#"{"folders":[{"id":"x","name":"Tres","sort":"model","color":"gold","size":3}]}"#).unwrap();
        assert_eq!((later.folders[0].sort, later.folders[0].color.as_str()), (Sort::Document, "gold"));
    }
    #[test]
    fn a_stretch_goes_both_ways_and_only_in_its_list() {
        let order = ["a", "b", "c", "d"].map(String::from);
        assert_eq!(span(&order, "c", "a"), ["a", "b", "c"]);
        assert_eq!(span(&order, "b", "b"), ["b"]);
        assert!(span(&order, "a", "z").is_empty());
    }
}
