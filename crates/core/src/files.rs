//! The files of a project that «@» offers to whoever writes from far away, the phone: what git would keep, so nothing ignored is
//! shown, and without git a short walk that passes over what nobody writes by hand.
use crate::{git, review};
use std::{collections::HashMap, path::Path};

/// How many are looked at, at most: a huge folder must not hold the answer.
const LOOKED: usize = 20_000;
const DEEPEST: usize = 6;
const PASSED: [&str; 7] = ["node_modules", "target", "build", "dist", "out", "Pods", "vendor"];

/// The paths inside the folder that hold the words, the best ones first and at most `most`.
pub fn list(folder: &Path, query: &str, most: usize) -> Vec<String> {
    let all = all(folder);
    let wanted = query.trim().to_lowercase();
    let mut found: Vec<(u8, usize, String)> = all.into_iter().filter_map(|path| {
        let low = path.to_lowercase();
        let name = low.rsplit('/').next().unwrap_or(&low);
        let rank = if wanted.is_empty() || name.starts_with(&wanted) { 0 } else if name.contains(&wanted) { 1 } else if low.contains(&wanted) { 2 } else { return None };
        Some((rank, path.matches('/').count(), path))
    }).collect();
    // The closest match, then the nearest to the root, then by name.
    found.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then_with(|| review::natural(&a.2, &b.2)));
    found.into_iter().take(most).map(|f| f.2).collect()
}

/// What is the user's own in a folder.
pub(crate) fn all(folder: &Path) -> Vec<String> { listed(folder).unwrap_or_else(|| walked(folder)) }
/// What git has and what is new and not ignored, told from the folder itself. Nothing when the folder is not in git.
fn listed(folder: &Path) -> Option<Vec<String>> {
    let said = git::say(folder, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"]).ok()?;
    Some(said.split('\0').filter(|path| !path.is_empty() && folder.join(path).is_file()).take(LOOKED).map(str::to_owned).collect())
}

fn walked(folder: &Path) -> Vec<String> {
    let (mut all, mut left, mut looked) = (vec![], vec![(folder.to_path_buf(), 0)], 0);
    while let Some((here, deep)) = left.pop() {
        for entry in std::fs::read_dir(&here).into_iter().flatten().flatten() {
            looked += 1;
            if looked > LOOKED { return all; }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') { continue; }
            // A link is not followed: it may lead outside the project.
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if deep < DEEPEST && !PASSED.contains(&name.as_str()) { left.push((entry.path(), deep + 1)); }
            } else if kind.is_file() && let Ok(path) = entry.path().strip_prefix(folder) {
                all.push(path.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"));
            }
        }
    }
    all
}

/// Every file and folder of a project by its last name, to know at once whether something said in an answer is in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Index { by: HashMap<String, Vec<String>> }
impl Index {
    pub fn of(folder: &Path) -> Index { Index::new(all(folder)) }
    fn new(all: Vec<String>) -> Index {
        let mut by: HashMap<String, Vec<String>> = HashMap::new();
        let mut folders = std::collections::BTreeSet::new();
        for path in all {
            let mut up = path.as_str();
            // A folder already seen has all of those over it seen too.
            while let Some((over, _)) = up.rsplit_once('/') { if !folders.insert(over.to_owned()) { break; } up = over; }
            by.entry(leaf(&path).to_owned()).or_default().push(path);
        }
        for path in folders { by.entry(leaf(&path).to_owned()).or_default().push(path + "/"); }
        for all in by.values_mut() { all.sort_by(|a, b| a.matches('/').count().cmp(&b.matches('/').count()).then_with(|| review::natural(a, b))); }
        Index { by }
    }
    /// The project-relative files already indexed for completion, without the directory entries.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.by.values().flatten().map(String::as_str).filter(|p| !p.ends_with('/'))
    }
    /// The paths that end in what was written, whole names only. The one that is exactly it goes alone.
    pub fn find(&self, said: &str) -> Vec<String> {
        let said = said.replace('\\', "/");
        let said = said.trim_start_matches("./");
        let (name, folder) = (said.trim_end_matches('/'), said.ends_with('/'));
        // A word alone, without a point nor a bar, is not a path: `cards` can be anything.
        if name.is_empty() || !folder && !name.contains(['/', '.']) { return vec![]; }
        let all: Vec<&String> = self.by.get(leaf(name)).into_iter().flatten().filter(|p| {
            let path = p.trim_end_matches('/');
            (!folder || p.ends_with('/')) && path.strip_suffix(name).is_some_and(|before| before.is_empty() || before.ends_with('/'))
        }).collect();
        if let Some(whole) = all.iter().find(|p| p.trim_end_matches('/') == name) { return vec![(*whole).clone()]; }
        all.into_iter().cloned().collect()
    }
}
fn leaf(path: &str) -> &str { path.trim_end_matches('/').rsplit('/').next().unwrap_or(path) }

/// Whether a piece of code can be a path at all: it is asked of every one that is painted.
pub fn looks(code: &str) -> bool {
    let name = bare(code);
    (3..=200).contains(&name.len()) && name.contains(['/', '.', '\\']) && !name.contains("//")
        // `||` and not `|`: the cut is only safe after a point, for the first letter may take more than one byte.
        && (!name.starts_with('.') || name.starts_with("./") || name[1..].contains(['.', '/']))
        && name.chars().all(|c| c.is_alphanumeric() || "._-/\\@+~:() ".contains(c)) && !name.ends_with(['.', ' ']) && !name.contains("()")
}
/// Without the line that may follow it: `stage.rs:418`, `stage.rs:418-430`, `stage.rs:418:9`.
pub fn bare(code: &str) -> &str { split(code).0 }
pub fn line(code: &str) -> Option<usize> { split(code).1 }
fn split(code: &str) -> (&str, Option<usize>) {
    let (mut name, mut line) = (code, None);
    while let Some((before, after)) = name.rsplit_once(':') {
        let digits: String = after.trim_start_matches('L').chars().take_while(char::is_ascii_digit).collect();
        if before.len() < 2 || digits.is_empty() || !after.chars().all(|c| c.is_ascii_digit() || "-–L".contains(c)) { break; }
        (name, line) = (before, digits.parse().ok().filter(|n| *n > 0));
    }
    (name, line)
}

#[cfg(test)]
mod tests {
    use super::{Index, bare, line, list, looks};
    #[test]
    fn what_an_answer_names_is_found_where_it_is() {
        let of = |all: &[&str]| Index::new(all.iter().map(|p| (*p).to_owned()).collect());
        let index = of(&["app/src/frost.rs", "app/src/cards/mod.rs", "core/src/mod.rs", "app/src/cards/code.rs", "README.md", "app/README.md", "vendor/gpui/src/lib.rs"]);
        assert_eq!(index.find("frost.rs"), ["app/src/frost.rs"]);
        assert_eq!(index.find("cards/code.rs"), ["app/src/cards/code.rs"]);
        assert_eq!(index.find("mod.rs"), ["core/src/mod.rs", "app/src/cards/mod.rs"]);
        // The one that is exactly what was said goes alone.
        assert_eq!(index.find("README.md"), ["README.md"]);
        assert_eq!((index.find("cards/"), index.find("vendor/gpui"), index.find("./app/src")), (vec!["app/src/cards/".into()], vec!["vendor/gpui/".into()], vec!["app/src/".to_owned()]));
        // Half a name, a word alone and what is not there are nothing.
        assert!(index.find("ost.rs").is_empty() && index.find("cards").is_empty() && index.find("nada.rs").is_empty() && index.find("ards/code.rs").is_empty());
    }
    #[test]
    fn a_path_may_carry_its_line() {
        assert_eq!((bare("stage.rs:418"), line("stage.rs:418")), ("stage.rs", Some(418)));
        assert_eq!((bare("a/b.rs:12:9"), line("a/b.rs:12:9"), line("a/b.rs:12-40"), line("a/b.rs#L3")), ("a/b.rs", Some(12), Some(12), None));
        assert_eq!((bare("C:/x/y.rs"), line("std::fs")), ("C:/x/y.rs", None));
        assert!(looks("frost.rs") && looks("cards/") && looks(".github/x.yml") && looks("~/flow-mcp/a.ts") && looks("stage.rs:4"));
        assert!(!looks("cargo test") && !looks("https://a.b/c") && !looks("a.b()") && !looks("x = 1.0") && !looks(".."));
        // The first letter may take more than one byte: this closed the app.
        assert!(looks("ñandú.rs") && looks("índice/a.md") && !looks("¿a.b?") && !looks("«a.b»") && !looks("→ a.b") && !looks("🎵.wav"));
    }
    #[test]
    fn what_git_ignores_is_never_offered() {
        let home = std::env::temp_dir().join(format!("bruh-files-{}", crate::model::id()));
        for path in ["src/pago.rs", "src/total.rs", "notas/pago viejo.md", "node_modules/a/pago.js", ".secreto/pago", "clave.env"] {
            let file = home.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "x").unwrap();
        }
        // Without git: the hidden and the built are passed over.
        assert_eq!(list(&home, "pago", 10), ["notas/pago viejo.md", "src/pago.rs"]);
        assert_eq!(list(&home, "", 2).len(), 2);
        // With git, what it ignores does not show, and what was never added does.
        assert!(crate::git::say(&home, &["init", "-q"]).is_ok());
        std::fs::write(home.join(".gitignore"), "clave.env\nnode_modules/\n.secreto/\n").unwrap();
        assert_eq!(list(&home, "env", 10), Vec::<String>::new());
        assert_eq!(list(&home, "total", 10), ["src/total.rs"]);
        let _ = std::fs::remove_dir_all(home);
    }
}
