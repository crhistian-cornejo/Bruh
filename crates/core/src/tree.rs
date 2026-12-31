//! What a project has on the disk, one folder at a time as each is opened, and what git says of it. A project may have a hundred
//! thousand files: nothing is read that nobody asked to see.
use crate::{process, review};
use std::{collections::{HashMap, HashSet}, path::Path};

#[derive(Clone, Debug, PartialEq)]
pub struct Entry { pub name: String, pub folder: bool }

/// What nobody opens: the inside of git and what the systems leave behind.
const HIDDEN: [&str; 4] = [".git", ".DS_Store", "Thumbs.db", "desktop.ini"];

/// What is in a folder: the folders first, and each kind by its name as a person would order it.
pub fn inside(folder: &Path) -> std::io::Result<Vec<Entry>> {
    let mut all: Vec<Entry> = std::fs::read_dir(folder)?.flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        // A link is what it leads to. One that leads nowhere is still there to be seen.
        let folder = e.file_type().is_ok_and(|k| k.is_dir() || k.is_symlink() && e.path().is_dir());
        (!HIDDEN.contains(&name.as_str())).then_some(Entry { name, folder })
    }).collect();
    all.sort_by(|a, b| b.folder.cmp(&a.folder).then_with(|| review::natural(&a.name, &b.name)).then_with(|| a.name.cmp(&b.name)));
    Ok(all)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark { New, Changed, Ignored }

/// What git says of the paths of a folder, told from that folder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks { by: HashMap<String, Mark>, /** The folders with something new or changed in them. */ over: HashSet<String> }
impl Marks {
    /// Nothing when the folder is not in git.
    pub fn of(folder: &Path) -> Marks {
        let ask = |args: &[&str]| process::feed("git", args, folder, 60, None, &[]).ok().filter(|ran| ran.ok).map(|ran| ran.out);
        // Without its locks: it is asked now and then while an agent may be committing.
        let Some(all) = ask(&["--no-optional-locks", "-c", "core.quotepath=false", "-c", "core.fsmonitor=false", "status", "--porcelain=v1", "-z", "--no-renames", "--untracked-files=normal", "--ignored=traditional", "--", "."]) else { return Marks::default() };
        let base = ask(&["rev-parse", "--show-prefix"]).map(|out| String::from_utf8_lossy(&out).trim_end_matches(['\r', '\n']).to_owned()).unwrap_or_default();
        Marks::read(&String::from_utf8_lossy(&all), &base)
    }
    /// Git names everything from its own root: `base` is where the folder is in it.
    fn read(said: &str, base: &str) -> Marks {
        let mut marks = Marks::default();
        for row in said.split('\0') {
            let (Some(state), Some(path)) = (row.get(..2), row.get(3..).and_then(|p| p.strip_prefix(base))) else { continue };
            let path = path.trim_end_matches('/');
            if path.is_empty() { continue; }
            let mark = match state { "!!" => Mark::Ignored, "??" => Mark::New, s if s.contains('A') => Mark::New, _ => Mark::Changed };
            if mark != Mark::Ignored {
                let mut up = path;
                while let Some((over, _)) = up.rsplit_once('/') { if !marks.over.insert(over.to_owned()) { break; } up = over; }
            }
            marks.by.insert(path.to_owned(), mark);
        }
        marks
    }
    /// The mark of a path. A folder that is new or ignored is told whole, and what is in it is not named.
    pub fn mark(&self, path: &str) -> Option<Mark> {
        if let Some(mark) = self.by.get(path) { return Some(*mark); }
        let mut up = path;
        while let Some((over, _)) = up.rsplit_once('/') {
            if let Some(mark) = self.by.get(over).filter(|m| **m != Mark::Changed) { return Some(*mark); }
            up = over;
        }
        None
    }
    /// Whether something in that folder is new or has changed.
    pub fn stirred(&self, folder: &str) -> bool { self.over.contains(folder) }
}

/// A line of what is seen.
#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub path: String, pub name: String, pub folder: bool, pub depth: usize, pub open: bool }

/// The folders that are open and what was read of each. The paths go with `/` from the project, whose own is empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree { open: HashSet<String>, read: HashMap<String, Vec<Entry>> }
impl Tree {
    pub fn is_open(&self, path: &str) -> bool { self.open.contains(path) }
    pub fn any_open(&self) -> bool { !self.open.is_empty() }
    pub fn open(&mut self, path: &str) { self.open.insert(path.to_owned()); }
    pub fn shut(&mut self, path: &str) { self.open.remove(path); }
    pub fn shut_all(&mut self) { self.open.clear(); }
    /// Opens all that is over a path, for it to be seen.
    pub fn reveal(&mut self, path: &str) {
        let mut up = path;
        while let Some((over, _)) = up.rsplit_once('/') { self.open(over); up = over; }
    }
    /// The folders to read: the project and the open ones.
    pub fn wanted(&self) -> Vec<String> { std::iter::once(String::new()).chain(self.open.iter().cloned()).collect() }
    /// Keeps what was read of some folders. One that could not be read is no longer there. Says whether anything changed.
    pub fn learn(&mut self, found: Vec<(String, Option<Vec<Entry>>)>) -> bool {
        let mut changed = false;
        for (path, all) in found {
            match all {
                Some(all) => if self.read.get(&path) != Some(&all) { self.read.insert(path, all); changed = true; },
                None => changed |= self.read.remove(&path).is_some() | self.open.remove(&path),
            }
        }
        changed
    }
    /// Whether the project itself was read.
    pub fn known(&self) -> bool { self.read.contains_key("") }
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = vec![];
        self.gather("", 0, &mut rows);
        rows
    }
    fn gather(&self, at: &str, depth: usize, rows: &mut Vec<Row>) {
        for e in self.read.get(at).into_iter().flatten() {
            let path = if at.is_empty() { e.name.clone() } else { format!("{at}/{}", e.name) };
            let open = e.folder && self.is_open(&path);
            rows.push(Row { path: path.clone(), name: e.name.clone(), folder: e.folder, depth, open });
            if open { self.gather(&path, depth + 1, rows); }
        }
    }
}

/// Reads those folders of a project. For another thread.
pub fn read(root: &Path, folders: Vec<String>) -> Vec<(String, Option<Vec<Entry>>)> {
    folders.into_iter().map(|path| { let all = inside(&root.join(&path)).ok(); (path, all) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> std::path::PathBuf {
        let home = std::env::temp_dir().join(format!("bruh-tree-{}", crate::model::id()));
        for path in ["src/parte 10.rs", "src/parte 2.rs", "src/web/a.ts", "Notas.md", "build/x.o", "nuevo/uno/dos.txt", ".env"] {
            let file = home.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "x").unwrap();
        }
        home
    }
    fn seen(tree: &Tree) -> Vec<String> { tree.rows().iter().map(|r| format!("{}{}{}", "  ".repeat(r.depth), r.name, if r.folder { "/" } else { "" })).collect() }

    #[test]
    fn folders_go_first_and_only_what_is_open_is_read() {
        let home = home();
        std::fs::create_dir_all(home.join(".git")).unwrap();
        let mut tree = Tree::default();
        assert!(!tree.known() && tree.learn(read(&home, tree.wanted())));
        assert_eq!(seen(&tree), ["build/", "nuevo/", "src/", ".env", "Notas.md"]);
        // The numbers of the names count as numbers.
        tree.open("src");
        tree.learn(read(&home, tree.wanted()));
        assert_eq!(seen(&tree)[2..6], ["src/", "  web/", "  parte 2.rs", "  parte 10.rs"]);
        assert!(!tree.learn(read(&home, tree.wanted())), "nothing changed on the disk");
        // One that goes away while it is open is no longer looked for.
        std::fs::remove_dir_all(home.join("src")).unwrap();
        assert!(tree.learn(read(&home, tree.wanted())) && !tree.is_open("src"));
        assert_eq!(seen(&tree), ["build/", "nuevo/", ".env", "Notas.md"]);
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn a_file_is_revealed_through_all_that_is_over_it() {
        let home = home();
        let mut tree = Tree::default();
        tree.reveal("src/web/a.ts");
        tree.learn(read(&home, tree.wanted()));
        assert!(tree.rows().iter().any(|r| r.path == "src/web/a.ts" && r.depth == 2));
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn git_says_what_is_new_changed_and_ignored() {
        let home = home();
        let git = |args: &[&str]| assert!(crate::git::say(&home, args).is_ok(), "{args:?}");
        std::fs::write(home.join(".gitignore"), "build/\n").unwrap();
        git(&["init", "-q"]);
        git(&["add", "src", "Notas.md", ".gitignore"]);
        git(&["-c", "user.name=a", "-c", "user.email=a@b.c", "commit", "-qm", "uno"]);
        std::fs::write(home.join("src/web/a.ts"), "otro").unwrap();
        let marks = Marks::of(&home);
        assert_eq!((marks.mark("src/web/a.ts"), marks.mark("Notas.md"), marks.mark(".env")), (Some(Mark::Changed), None, Some(Mark::New)));
        // What is in a folder told whole is as the folder.
        assert_eq!((marks.mark("nuevo/uno/dos.txt"), marks.mark("build/x.o")), (Some(Mark::New), Some(Mark::Ignored)));
        assert!(marks.stirred("src") && marks.stirred("src/web") && !marks.stirred("build"));
        // From a folder inside, the same without what is over it.
        assert_eq!(Marks::of(&home.join("src")).mark("web/a.ts"), Some(Mark::Changed));
        assert_eq!(Marks::of(&std::env::temp_dir()), Marks::default());
        let _ = std::fs::remove_dir_all(home);
    }
}
