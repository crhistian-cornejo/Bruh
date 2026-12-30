//! What the user does with the results of a conversation: folders for them, and the ones they erase.
use super::*;
use crate::{folders::Folder, versions::{self, Kept, Notes, Piece}};
use std::collections::HashSet;

/// What erasing some results would do, to say it before.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fate { pub all: usize, /** With versions before the last, which go with it. */ pub many: usize, /** Whose file is no longer there. */ pub missing: usize }
/// How it went. The ones that could not go to the trash are still in the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Erased { pub files: Vec<PathBuf>, pub count: usize, pub failed: Option<String> }

/// The files of a result that are where they were left, once each. The others were written over or moved.
fn there(p: &Piece) -> Vec<&Path> {
    let mut all: Vec<&Path> = vec![];
    for v in p.versions.iter().filter(|v| !v.over) { if v.file.exists() && !all.contains(&v.file.as_path()) { all.push(&v.file); } }
    all
}
fn chosen<'a>(all: &'a [Piece], keys: &[String]) -> Vec<&'a Piece> { all.iter().filter(|p| p.versions.iter().any(|v| keys.contains(&v.key))).collect() }

impl Desk {
    pub fn folders(&self, chat: &str) -> Vec<Folder> { self.read(|s| s.chat(chat).map(|c| c.versions.folders.clone()).unwrap_or_default()) }
    /// Changes the folders of a conversation, told which of its results are the ones with those keys.
    pub fn arrange<T: Default>(&self, chat: &str, keys: &[String], how: impl FnOnce(&mut Notes, &[&Piece]) -> T) -> T {
        let all = if keys.is_empty() { vec![] } else { self.pieces(chat) };
        let mut out = T::default();
        self.edit(chat, |c| out = how(&mut c.versions, &chosen(&all, keys)));
        out
    }
    /// It reads the disk.
    pub fn fate(&self, chat: &str, keys: &[String]) -> Fate {
        let all = self.pieces(chat);
        let those = chosen(&all, keys);
        Fate { all: those.len(), many: those.iter().filter(|p| p.versions.len() > 1).count(), missing: those.iter().filter(|p| there(p).is_empty()).count() }
    }
    /// Those results leave the list with all their versions. Their files go to the trash, which is given by who knows the system,
    /// and so do the versions of which only the copy of Bruh was left. It works on the disk, so it is called away from the window.
    pub fn discard(&self, chat: &str, keys: &[String], trash: &dyn Fn(&Path) -> Result<(), String>) -> Done<Erased> {
        // What is missing when an answer ends would be told as something it erased.
        if self.read(|s| s.live.contains_key(chat)) { return Err(t!("Espera a que termine o detén la tarea.").into()); }
        let all = self.pieces(chat);
        let those = chosen(&all, keys);
        let stays = |p: &Path| all.iter().filter(|a| !those.iter().any(|t| std::ptr::eq(*t, *a))).any(|a| a.versions.iter().any(|v| !v.over && v.file == p || v.copy.as_deref() == Some(p)));
        let own = self.home.join("versiones");
        // A conversation that came out of this one shows the same copies.
        let shared: HashSet<String> = self.read(|s| s.chats.iter().filter(|c| c.id != chat).flat_map(|c| c.items.iter().flat_map(|i| &i.kept).chain(c.versions.back.iter().map(|b| &b.kept)).map(|k| k.copy.clone())).filter(|c| !c.is_empty()).collect());
        let (mut out, mut gone) = (Erased::default(), vec![]);
        for p in those.iter().copied() {
            let mut sent: Vec<Kept> = vec![];
            let mut why = None;
            for file in there(p) {
                // The same file may be of another result that stays.
                if stays(file) || out.files.iter().any(|f| f == file) { continue; }
                let was = versions::now(file);
                match trash(file) { Ok(()) => { sent.extend(was); out.files.push(file.into()); } Err(e) => { why = Some(e); break; } }
            }
            if let Some(why) = why { out.failed.get_or_insert(why); continue; }
            let mut seen: HashSet<&Path> = HashSet::new();
            for copy in p.versions.iter().filter_map(|v| v.copy.as_deref()) {
                if !seen.insert(copy) || !copy.starts_with(&own) || !copy.is_file() || stays(copy) || shared.contains(&*copy.to_string_lossy()) { continue; }
                // The copy of what has just gone to the trash is the same thing twice. Any other is all that is left of its version.
                let twice = p.versions.iter().any(|v| v.copy.as_deref() == Some(copy) && sent.iter().any(|k| Path::new(&k.file) == v.file && v.is(k)));
                if if twice { std::fs::remove_file(copy).is_ok() } else { trash(copy).is_ok() } { if let Some(folder) = copy.parent() { let _ = std::fs::remove_dir(folder); } }
            }
            gone.push(p);
        }
        out.count = gone.len();
        self.edit(chat, |c| c.versions.forget(&gone, now()));
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A conversation in a folder of its own, with a trash that is another folder.
    struct Bench { home: PathBuf, desk: Arc<Desk>, chat: String }
    impl Bench {
        fn new() -> Bench {
            let home = std::env::temp_dir().join(format!("bruh-results-{}", id()));
            std::fs::create_dir_all(home.join("papelera")).unwrap();
            let desk = Desk::open(home.join("casa"), Default::default());
            let chat = desk.start(New::default());
            Bench { home, desk, chat }
        }
        fn answer(&self, files: &[(&str, &str)]) {
            for (f, words) in files { std::fs::write(self.home.join(f), words).unwrap(); }
            let mut item = Item { files: files.iter().map(|(f, _)| self.home.join(f).to_string_lossy().into()).collect(), ..Item::note("Listo", false) };
            item.kept = self.desk.keep_versions(&self.chat, &item);
            self.desk.edit(&self.chat, |c| c.items.push(item));
        }
        fn trash(&self) -> impl Fn(&Path) -> Result<(), String> + use<> {
            let to = self.home.join("papelera");
            move |p| std::fs::rename(p, to.join(format!("{}-{}", std::fs::read_dir(&to).unwrap().count(), p.file_name().unwrap().to_string_lossy()))).map_err(|e| e.to_string())
        }
        fn trashed(&self) -> Vec<String> { let mut all: Vec<String> = std::fs::read_dir(self.home.join("papelera")).unwrap().flatten().map(|e| std::fs::read_to_string(e.path()).unwrap()).collect(); all.sort(); all }
        fn key(&self, name: &str) -> String { self.desk.pieces(&self.chat).iter().find(|p| p.name() == name).unwrap().key().into() }
        fn names(&self) -> Vec<String> { let mut all: Vec<String> = self.desk.pieces(&self.chat).iter().map(Piece::name).collect(); all.sort(); all }
    }
    impl Drop for Bench { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.home); } }

    #[test]
    fn the_whole_result_goes_to_the_trash_and_nothing_is_lost() {
        let b = Bench::new();
        b.answer(&[("sol.png", "primera"), ("luna.png", "luna")]);
        b.answer(&[("sol.png", "la segunda")]);
        let sol = b.key("sol");
        assert_eq!(b.desk.fate(&b.chat, &[sol.clone(), b.key("luna")]), Fate { all: 2, many: 1, missing: 0 });
        let done = b.desk.discard(&b.chat, &[sol], &b.trash()).unwrap();
        assert_eq!((done.count, done.files.len(), done.failed), (1, 1, None));
        // The first version was only in the copy of Bruh. The second is there once and not twice.
        assert_eq!((b.trashed(), b.names()), (vec!["la segunda".into(), "primera".into()], vec!["luna".into()]));
        assert!(b.home.join("luna.png").exists());
        // Made again, it is there again.
        b.answer(&[("sol.png", "otra más")]);
        assert_eq!(b.names(), ["luna", "sol"]);
    }
    #[test]
    fn one_whose_file_is_gone_only_leaves_the_list() {
        let b = Bench::new();
        b.answer(&[("sol.png", "sol"), ("luna.png", "luna")]);
        let folder = b.desk.arrange(&b.chat, &[b.key("sol"), b.key("luna")], |n, those| n.gather(those, "Cielo")).remove(0);
        std::fs::rename(b.home.join("sol.png"), b.home.join("movido.png")).unwrap();
        // It is still in its folder, with nothing broken.
        assert_eq!((b.names().len(), b.desk.folders(&b.chat)[0].keys.len()), (2, 2));
        assert_eq!(b.desk.fate(&b.chat, &[b.key("sol")]), Fate { all: 1, many: 0, missing: 1 });
        let done = b.desk.discard(&b.chat, &[b.key("sol")], &b.trash()).unwrap();
        assert_eq!((done.count, done.files.len(), b.names()), (1, 0, vec!["luna".to_owned()]));
        assert!(b.home.join("movido.png").exists());
        b.desk.arrange(&b.chat, &[], |n, _| n.undo(&folder));
        assert_eq!((b.names().len(), b.desk.folders(&b.chat).len()), (1, 0));
    }
    #[test]
    fn what_the_trash_does_not_take_stays() {
        let b = Bench::new();
        b.answer(&[("sol.png", "sol"), ("luna.png", "luna")]);
        let real = b.trash();
        let done = b.desk.discard(&b.chat, &[b.key("sol"), b.key("luna")], &move |p| if p.ends_with("sol.png") { Err("no".into()) } else { real(p) }).unwrap();
        assert_eq!((done.count, done.failed.as_deref(), b.names()), (1, Some("no"), vec!["sol".to_owned()]));
        assert!(b.home.join("sol.png").exists() && b.desk.pieces(&b.chat)[0].last().copy.as_ref().unwrap().exists());
    }
    #[test]
    fn nothing_is_erased_while_it_works() {
        let b = Bench::new();
        b.answer(&[("sol.png", "sol")]);
        b.desk.stand(|s| { s.live.insert(b.chat.clone(), Live::pretend("", vec![])); });
        assert!(b.desk.discard(&b.chat, &[b.key("sol")], &b.trash()).is_err());
        assert!(b.home.join("sol.png").exists() && b.names().len() == 1);
    }
    #[test]
    fn folders_are_still_there_when_bruh_opens_again() {
        let b = Bench::new();
        b.answer(&[("sol.png", "sol")]);
        let folder = b.desk.arrange(&b.chat, &[b.key("sol")], |n, those| n.gather(those, "Cielo")).remove(0);
        b.desk.arrange(&b.chat, &[], |n, _| n.paint(&folder, "teal"));
        b.desk.save();
        let again = Desk::open(b.home.join("casa"), Default::default());
        let all = again.folders(&b.chat);
        assert_eq!((all.len(), all[0].name.as_str(), all[0].color.as_str(), all[0].keys.len()), (1, "Cielo", "teal", 1));
    }
}
