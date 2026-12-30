//! The files a command of the terminal rewrites. Many agents change code with a short script and not with a tool of theirs, and then
//! nobody tells what changed: the file is looked at before it runs and after it, and only the files that the command names.
use crate::{change::Code, model::Step, review::secret};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}};

/// Past this a file is not looked at; how many are kept in mind, and how many of one command.
const MOST: u64 = 400_000;
const KEPT: usize = 48;
const NAMED: usize = 8;
/// How many of its words are looked at.
const WORDS: usize = 400;

#[derive(Default)]
pub(super) struct Rewrites {
    /// The client only tells a command once it is over: what was read before is all that is known of what there was.
    late: bool,
    /// How each file was when it was last read.
    known: HashMap<PathBuf, String>,
    /// How the files of a command were when it began. None for one that was not there.
    before: HashMap<String, Vec<(PathBuf, Option<String>)>>,
}
fn text(path: &Path) -> Option<String> { std::fs::metadata(path).ok().filter(|m| m.is_file() && m.len() <= MOST)?; std::fs::read_to_string(path).ok() }
/// It has something that writes. That it says yes to one that does not only costs a look at the files it names.
fn writes(command: &str) -> bool { ["<<", ">", "write", "sed -i", "perl -", "tee ", "open(", "apply_patch"].iter().any(|w| command.contains(w)) }
/// The files of the folder that it names. A script is full of words with a dot in them (`self.tempo`), so the files that are there go
/// first, and of what is not there, that it may be about to create, only a few are kept.
fn named(command: &str, folder: &Path) -> Vec<PathBuf> {
    let (mut there, mut new, mut seen): (Vec<PathBuf>, Vec<PathBuf>, HashSet<&str>) = Default::default();
    for word in command.split(|c: char| c.is_whitespace() || "\"'`()[]{}<>|;,=&:\\".contains(c)) {
        if word.len() < 3 || word.len() > 300 || word.starts_with('-') || Path::new(word).extension().is_none_or(|e| e.is_empty()) || word.contains("..") || secret(word) || !seen.insert(word) { continue; }
        let path = folder.join(word);
        if !path.starts_with(folder) || there.contains(&path) { continue; }
        if path.is_file() { there.push(path); } else if new.len() < NAMED && !new.contains(&path) && path.parent().is_some_and(Path::is_dir) { new.push(path); }
        if there.len() == NAMED || seen.len() == WORDS { break; }
    }
    there.extend(new);
    there
}
impl Rewrites {
    pub fn new(late: bool) -> Rewrites { Rewrites { late, ..Rewrites::default() } }
    /// A file that some step read, or `changed` with a tool of its own.
    pub fn saw(&mut self, path: &Path, changed: bool) {
        if !self.late || self.known.contains_key(path) != changed || self.known.len() >= KEPT && !changed || secret(&path.to_string_lossy()) { return; }
        match text(path) { Some(now) => { self.known.insert(path.into(), now); } None => { self.known.remove(path); } }
    }
    /// What a command changed, once it is over.
    pub fn of(&mut self, step: &Step, folder: &Path) -> Option<Code> {
        if folder.as_os_str().is_empty() { return None; }
        if !writes(&step.detail) { if self.late && !step.running { for path in named(&step.detail, folder) { self.saw(&path, false); } } return None; }
        let was = |known: &HashMap<PathBuf, String>, path: &PathBuf| known.get(path).cloned();
        if step.running {
            if !self.before.contains_key(&step.id) { let all = named(&step.detail, folder).into_iter().map(|p| { let was = was(&self.known, &p).or_else(|| text(&p)); (p, was) }).collect(); self.before.insert(step.id.clone(), all); }
            return None;
        }
        // Of one that was never seen at work, only what was read before is known.
        let all = self.before.remove(&step.id).unwrap_or_else(|| named(&step.detail, folder).into_iter().filter_map(|p| Some((p.clone(), Some(was(&self.known, &p)?)))).collect());
        let mut codes: Vec<Code> = all.into_iter().filter_map(|(path, was)| {
            let now = text(&path)?;
            if was.as_ref() == Some(&now) { return None; }
            let code = Code::between(&path.to_string_lossy(), was.as_deref(), &now);
            if self.late && (self.known.len() < KEPT || self.known.contains_key(&path)) { self.known.insert(path, now); }
            code
        }).collect();
        if codes.is_empty() { return None; }
        let mut first = codes.remove(0);
        first.also = codes;
        Some(first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{change::Hands, model::Kind};
    fn step(id: &str, detail: &str, running: bool) -> Step { Step { id: id.into(), kind: Kind::Command, detail: detail.into(), running, ..Step::default() } }

    #[test]
    fn what_a_script_changes_is_known() {
        let folder = std::env::temp_dir().join(format!("bruh-guion-{}", crate::model::id()));
        std::fs::create_dir_all(folder.join("src")).unwrap();
        let at = |name: &str| folder.join(name);
        let put = |name: &str, what: &str| std::fs::write(at(name), what).unwrap();
        let lines = |swap: &[(usize, &str)]| (0..60).map(|n| swap.iter().find(|s| s.0 == n).map_or(format!("line {n}\n"), |s| format!("{}\n", s.1))).collect::<String>();
        put("src/a.rs", &lines(&[]));
        put("b.css", "a\n");
        put(".env", "KEY=1\n");
        let mut r = Rewrites::default();
        let script = "python3 - <<'PY'\nfor f in ['src/a.rs', \"b.css\", '.env', '../x.rs']: open(f, 'w').write(x)\nPY";
        assert!(r.of(&step("1", script, true), &folder).is_none());
        put("src/a.rs", &lines(&[(5, "five"), (50, "fifty")]));
        put("b.css", "a\nb\n");
        put(".env", "KEY=2\n");
        let code = r.of(&step("1", script, false), &folder).unwrap();
        // Two places far apart are two, and the other file goes with it. What holds keys is not even looked at.
        assert_eq!((code.pieces.len(), code.pieces[0].new.contains("five"), code.pieces[1].new.contains("fifty"), code.pieces[0].old.lines().count() < 8), (2, true, true, true));
        assert_eq!(code.also.iter().map(|c| c.path.clone()).collect::<Vec<_>>(), [at("b.css").to_string_lossy()]);
        // The words with a dot of a long script do not take the place of the files that come after them.
        let long = format!("python3 - <<'PY'\n{}\nopen('b.css', 'w')\nPY", (0..40).map(|n| format!("self.field{n} = p.read_text(0.{n})")).collect::<Vec<_>>().join("\n"));
        assert_eq!(named(&long, &folder)[0], at("b.css"));
        // Only told once it is over: from what it had read. Of a file nobody read nothing is known.
        let mut r = Rewrites::new(true);
        assert!(r.of(&step("0", "ls; tail -3 b.css", false), &folder).is_none());
        put("b.css", "a\nc\n");
        put("src/a.rs", "otra\n");
        let code = r.of(&step("2", "sed -i '' s/b/c/ b.css src/a.rs", false), &folder).unwrap();
        assert_eq!((code.path.clone(), code.also.len(), code.pieces[0].new.contains('c')), (at("b.css").to_string_lossy().into_owned(), 0, true));
        // A new one is written whole, and one that writes nothing says nothing.
        assert!(r.of(&step("3", "cat > nuevo.md <<'E'\nx\nE", true), &folder).is_none());
        put("nuevo.md", "x\n");
        assert_eq!(r.of(&step("3", "cat > nuevo.md <<'E'\nx\nE", false), &folder).unwrap().hands, Hands::Writes);
        assert!(r.of(&step("4", "cargo test 2>&1 | tail b.css", false), &folder).is_none() && r.of(&step("5", "cat b.css", false), &folder).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
