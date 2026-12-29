//! Projects kept in iCloud or OneDrive. The name of a file stays here and its content may be away: reading it waits for the
//! download, which may never come. What Bruh only shows does not wait for them; what decides whether something of the user can
//! be deleted or committed does not come through here, and sees them all.
use crate::process;
use std::{fs, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering}};

/// What `git ls-files` is asked so `among` can read it.
pub(crate) const LIST: [&str; 6] = ["ls-files", "-t", "-c", "-o", "--exclude-standard", "-z"];
/// `git add -A` of all but the files of `but`, which go in by its input: there may be too many for a command.
pub(crate) const BUT: [&str; 5] = ["add", "-A", "--ignore-errors", "--pathspec-from-file=-", "--pathspec-file-nul"];

/// Its content is not on this computer.
pub fn away(path: &Path) -> bool {
    let Ok(_meta) = path.symlink_metadata() else { return false };
    #[cfg(target_os = "macos")]
    { use std::os::macos::fs::MetadataExt; _meta.st_flags() & 0x4000_0000 != 0 }
    #[cfg(windows)]
    { use std::os::windows::fs::MetadataExt; _meta.file_attributes() & (0x1000 | 0x4_0000 | 0x40_0000) != 0 }
    #[cfg(not(any(target_os = "macos", windows)))]
    { false }
}
/// Which of those files are away, and whether each is new for git.
pub(crate) fn among(folder: &Path, list: &[u8]) -> Vec<(bool, String)> { those(folder, list, away) }
/// The same for whatever else has to be told apart.
pub(crate) fn those(folder: &Path, list: &[u8], such: impl Fn(&Path) -> bool) -> Vec<(bool, String)> {
    list.split(|b| *b == 0).filter_map(|line| std::str::from_utf8(line).ok()?.split_once(' ')).filter(|(_, path)| such(&folder.join(path))).map(|(tag, path)| (tag == "?", path.to_owned())).collect()
}
pub(crate) fn but<'a>(paths: impl IntoIterator<Item = &'a String>) -> Vec<u8> {
    std::iter::once(".\0".to_owned()).chain(paths.into_iter().map(|p| format!(":(exclude,literal){p}\0"))).collect::<String>().into_bytes()
}

/// A copy of the index of the user's git where the files that are away count as unchanged, so git does not open them.
/// The real one is not touched, and there is no copy when nothing is away.
#[derive(Default)]
pub struct Index { file: Option<PathBuf> }
impl Index {
    pub fn of(folder: &Path) -> Index {
        let Some(root) = ask(folder, &["rev-parse", "--show-toplevel"]).map(PathBuf::from) else { return Index::default() };
        let Some(list) = git(&root, &["ls-files", "-t", "-c", "-z"], None, &[]) else { return Index::default() };
        Index::without(&root, &among(&root, &list).into_iter().map(|f| f.1).collect::<Vec<_>>())
    }
    fn without(root: &Path, files: &[String]) -> Index {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        if files.is_empty() { return Index::default(); }
        let Some(real) = ask(root, &["rev-parse", "--git-path", "index"]) else { return Index::default() };
        let file = std::env::temp_dir().join(format!("bruh-nube-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        if fs::copy(root.join(real), &file).is_err() { return Index::default(); }
        // From here on it is taken away on leaving, also when git does not take the list.
        let index = Index { file: Some(file) };
        let list: String = files.iter().map(|f| format!("{f}\0")).collect();
        if git(root, &["update-index", "--assume-unchanged", "-z", "--stdin"], Some(list.as_bytes()), &index.env()).is_none() { return Index::default(); }
        index
    }
    pub fn env(&self) -> Vec<(&str, &str)> { self.file.as_ref().and_then(|f| f.to_str()).map(|f| ("GIT_INDEX_FILE", f)).into_iter().collect() }
}
impl Drop for Index { fn drop(&mut self) { if let Some(file) = &self.file { let _ = fs::remove_file(file); } } }

fn git(folder: &Path, args: &[&str], input: Option<&[u8]>, env: &[(&str, &str)]) -> Option<Vec<u8>> {
    let mut all = vec!["-c", "core.fsmonitor=false"];
    all.extend(args);
    process::feed("git", &all, folder, 12, input, env).ok().filter(|r| r.ok).map(|r| r.out)
}
fn ask(folder: &Path, args: &[&str]) -> Option<String> { git(folder, args, None, &[]).map(|o| String::from_utf8_lossy(&o).trim().to_owned()).filter(|o| !o.is_empty()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn git_does_not_look_at_what_is_away() {
        let folder = std::env::temp_dir().join(format!("bruh-indice-nube-{}", crate::model::id()));
        fs::create_dir_all(&folder).unwrap();
        for name in ["aquí.txt", "lejos [1].txt"] { fs::write(folder.join(name), "1\n").unwrap(); }
        for args in [&["init", "-q"][..], &["add", "-A"], &["-c", "user.name=B", "-c", "user.email=b@example.com", "commit", "-qm", "x"]] { assert!(git(&folder, args, None, &[]).is_some()); }
        for name in ["aquí.txt", "lejos [1].txt"] { fs::write(folder.join(name), "22\n").unwrap(); }
        let changed = |index: &Index| String::from_utf8(git(&folder, &["diff", "--name-only", "-z", "HEAD"], None, &index.env()).unwrap()).unwrap();
        let index = Index::without(&folder, &["lejos [1].txt".to_owned()]);
        assert_eq!(changed(&index), "aquí.txt\0");
        let file = index.file.clone().unwrap();
        drop(index);
        assert!(!file.exists());
        // With all of it here there is no copy, and the index of the user still sees both.
        let whole = Index::of(&folder);
        assert!(whole.file.is_none());
        assert_eq!(changed(&whole), "aquí.txt\0lejos [1].txt\0");
        let _ = fs::remove_dir_all(folder);
    }
}
