//! The branch of a folder and what it has not committed, read off the interface thread, at most every few seconds
//! (`GitHead` in `ProjectPill.swift`).
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Head {
    pub branch: String,
    /// It has something committed, so a worktree can come out of it.
    pub born: bool,
    pub files: usize, pub added: usize, pub removed: usize,
    /// Where else in the project it can work.
    pub places: Places,
}
/// The branches of a project, the last one used first; those that are only on the server, and its other worktrees with their branch.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Places { pub branch: String, pub branches: Vec<String>, pub remote: Vec<String>, pub trees: Vec<Tree> }
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Tree { pub root: String, pub branch: String }
pub fn places(project: &Path) -> Places { bruh_core::git::places(project).ok().and_then(|p| serde_json::from_value(p).ok()).unwrap_or_default() }

/// «3 files changed, 14 insertions(+), 2 deletions(-)».
pub fn shortstat(text: &str) -> (usize, usize) {
    let number = |word: &str| text.split(',').find(|p| p.contains(word)).and_then(|p| p.split_whitespace().next()?.parse().ok()).unwrap_or(0);
    (number("insertion"), number("deletion"))
}
pub fn read(folder: &Path) -> Head {
    let branch = bruh_core::git::branch(folder);
    if branch.is_empty() { return Head::default(); }
    let index = bruh_core::cloud::Index::of(folder);
    // A folder the user opens may carry its own hooks and watchers: neither is run.
    let run = |args: &[&str]| {
        let mut all = vec!["--no-optional-locks", "-c", "core.fsmonitor=false", "-c", if cfg!(windows) { "core.hooksPath=NUL" } else { "core.hooksPath=/dev/null" }];
        all.extend_from_slice(args);
        bruh_core::process::feed("git", &all, folder, 4, None, &index.env()).map(|r| r.text()).unwrap_or_default()
    };
    let files = run(&["status", "--porcelain", "--untracked-files=normal"]).lines().filter(|l| !l.trim().is_empty()).count();
    let born = !run(&["rev-parse", "-q", "--verify", "HEAD"]).trim().is_empty();
    let (added, removed) = if files > 0 { shortstat(&run(&["diff", "--shortstat", "HEAD"])) } else { (0, 0) };
    Head { branch, born, files, added, removed, ..Head::default() }
}
/// The path as it is read: the home folder is «~».
pub fn shortened(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) { Ok(rest) => PathBuf::from("~").join(rest).display().to_string(), Err(_) => path.display().to_string() }
}

#[cfg(test)]
mod tests {
    use super::{shortened, shortstat};
    use std::path::Path;
    #[test]
    fn the_numbers_of_what_changed() {
        assert_eq!(shortstat(" 3 files changed, 14 insertions(+), 2 deletions(-)"), (14, 2));
        assert_eq!(shortstat(" 1 file changed, 1 deletion(-)"), (0, 1));
        assert!(shortened(Path::new("/Users/x/p/a"), Path::new("/Users/x")).starts_with('~'));
    }
}
