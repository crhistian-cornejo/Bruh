//! What keeps the versions of what a conversation made: a copy with each answer, and the ones the user brings back.
use super::*;
use crate::versions::{self, Back, Kept, Piece};

impl Desk {
    fn versions_of(&self, chat: &str) -> PathBuf { self.home.join("versiones").join(chat) }
    pub fn pieces(&self, chat: &str) -> Vec<Piece> { self.read(|s| s.chat(chat).map(|c| versions::pieces(&c.items, &c.versions)).unwrap_or_default()) }
    /// A copy of what an answer leaves. It reads the disk, so it is asked with the state free.
    pub(super) fn keep_versions(&self, chat: &str, answer: &Item) -> Vec<Kept> {
        let (files, before) = self.read(|s| s.chat(chat).map(|c| (versions::left(answer, &c.items), c.items.iter().flat_map(|i| i.kept.clone()).chain(c.versions.back.iter().map(|b| b.kept.clone())).collect::<Vec<_>>())).unwrap_or_default());
        let (folder, before) = (self.versions_of(chat), before.iter().collect::<Vec<_>>());
        files.iter().filter_map(|f| { let f = Path::new(f); versions::keep(f, &folder, &before, files::beside(f, &self.home)) }).collect()
    }
    /// A version from before is the last one again. The ones in between stay, and nothing the user has is lost.
    pub fn bring_back(&self, chat: &str, key: &str) -> Done<PathBuf> {
        if self.read(|s| s.live.contains_key(chat)) { return Err(t!("Espera a que termine o detén la tarea.").into()); }
        let all = self.pieces(chat);
        let gone = || t!("Esa versión ya no está.").to_owned();
        let piece = all.iter().find(|p| p.versions.iter().any(|v| v.key == key)).ok_or_else(gone)?;
        let (old, last) = (piece.versions.iter().find(|v| v.key == key).ok_or_else(gone)?, piece.last());
        let from = old.place().to_path_buf();
        if !from.is_file() { return Err(gone()); }
        // Written over in its place only when what is there now has its own copy, just as it is.
        let safe = old.file == last.file && last.copy.as_ref().is_some_and(|c| c.is_file()) && versions::now(&last.file).is_none_or(|n| last.is(&n));
        let to = if safe { last.file.clone() } else { piece.next() };
        let cannot = |e: std::io::Error| tf!("No pude guardar el archivo: {e}", e = e);
        let part = to.with_file_name(format!(".{}.parte", id()));
        std::fs::create_dir_all(to.parent().unwrap_or(&self.home)).map_err(cannot)?;
        if let Err(e) = std::fs::copy(&from, &part).and_then(|_| std::fs::File::options().write(true).open(&part)?.set_modified(std::time::SystemTime::now())).and_then(|_| std::fs::rename(&part, &to)) { let _ = std::fs::remove_file(&part); return Err(cannot(e)); }
        let kept = versions::keep(&to, &self.versions_of(chat), &[], files::beside(&to, &self.home)).ok_or_else(gone)?;
        let back = Back { id: id(), of: key.into(), number: old.number, kept, created: now() };
        self.edit(chat, |c| c.versions.back.push(back));
        Ok(to)
    }
    /// That version is something else, or it is one of them again.
    pub fn set_apart(&self, chat: &str, key: &str, on: bool) {
        self.edit(chat, |c| { c.versions.apart.retain(|k| k != key); if on { c.versions.apart.push(key.into()); } });
    }
    /// With its conversation go its copies, unless one that came out of it still shows them.
    pub(super) fn drop_versions(&self, chat: &str) {
        let folder = self.versions_of(chat);
        let used = self.read(|s| s.chats.iter().filter(|c| c.id != chat).any(|c| c.items.iter().flat_map(|i| &i.kept).chain(c.versions.back.iter().map(|b| &b.kept)).any(|k| Path::new(&k.copy).starts_with(&folder))));
        if !used { let _ = std::fs::remove_dir_all(folder); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_version_comes_back_and_the_others_stay() {
        let home = std::env::temp_dir().join(format!("bruh-back-{}", id()));
        std::fs::create_dir_all(&home).unwrap();
        let desk = Desk::open(home.join("casa"), Default::default());
        let chat = desk.start(New::default());
        let file = home.join("portada.png");
        let answer = |words: &str| {
            std::fs::write(&file, words).unwrap();
            let mut item = Item { files: vec![file.to_string_lossy().into()], ..Item::note("Listo", false) };
            item.kept = desk.keep_versions(&chat, &item);
            desk.edit(&chat, |c| c.items.extend([Item::mine(words), item]));
        };
        answer("día"); answer("noche oscura");
        let read = |p: &Path| std::fs::read_to_string(p).unwrap();
        let all = desk.pieces(&chat);
        assert_eq!((all.len(), all[0].versions.len(), read(all[0].versions[0].place())), (1, 2, "día".into()));
        // In its own place, as what was there has its copy.
        assert_eq!(desk.bring_back(&chat, &all[0].versions[0].key).unwrap(), file);
        let all = desk.pieces(&chat);
        assert_eq!(all[0].versions.iter().map(|v| read(v.place())).collect::<Vec<_>>(), ["día", "noche oscura", "día"]);
        // Touched by hand since, it is not written over.
        std::fs::write(&file, "a mano").unwrap();
        let to = desk.bring_back(&chat, &all[0].versions[1].key).unwrap();
        assert_eq!((to.file_name().unwrap().to_string_lossy().into_owned(), read(&to), read(&file)), ("portada-v4.png".into(), "noche oscura".into(), "a mano".into()));
        let key = desk.pieces(&chat)[0].versions[1].key.clone();
        desk.set_apart(&chat, &key, true);
        assert_eq!(desk.pieces(&chat).len(), 2);
        desk.set_apart(&chat, &key, false);
        assert_eq!(desk.pieces(&chat).len(), 1);
        desk.delete(&chat, true).unwrap();
        assert!(!home.join("casa/versiones").join(&chat).exists() && file.exists());
        let _ = std::fs::remove_dir_all(home);
    }
}
