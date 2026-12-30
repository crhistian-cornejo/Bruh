//! Which files of a folder are documents. Everything a person may have put there is; what a program made for itself is not.
//!
//! A project of code is full of texts that nobody would call documents: its pages, its fixtures, its licences, the READMEs of
//! what it uses. They are not lost, since a model may look for something in them, but they go apart (`code`): they are not
//! listed, do not count and are read the last.
use super::store::Stamp;
use crate::{Kind, kind};
use std::{collections::VecDeque, fs::{self, Metadata}, io::Read, path::{Path, PathBuf}, time::UNIX_EPOCH};

/// Ceilings no folder of a person gets to. They are there for whoever opens a whole disk, and reaching one is said.
const DOCUMENTS: usize = 20_000;
const CODE: usize = 5_000;
const ENTRIES: usize = 500_000;
const DEEP: usize = 40;

/// What a walk could not get to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reach { /** There are more documents, or more folders, than are looked at. */ pub cut: bool, /** Folders that this user may not open. */ pub closed: usize }
pub(super) struct Seen { pub path: PathBuf, pub stamp: Stamp, pub code: bool, /** Its content is in the cloud and not here. */ pub away: bool }
#[derive(Default)]
pub(super) struct Walked { pub all: Vec<Seen>, pub reach: Reach }

/// What tells that a folder is of a program being written. A `.git` does not: notes and papers are kept with it too.
const PROJECT: [&str; 24] = ["Cargo.toml", "package.json", "go.mod", "pyproject.toml", "setup.py", "requirements.txt", "Pipfile", "pom.xml", "build.gradle", "build.gradle.kts", "settings.gradle", "Gemfile", "composer.json", "CMakeLists.txt", "Makefile", "Package.swift", "Podfile", "pubspec.yaml", "mix.exs", "tsconfig.json", "deno.json", "build.sbt", "stack.yaml", "meson.build"];
fn project(name: &str) -> bool { PROJECT.contains(&name) || [".xcodeproj", ".sln", ".csproj", ".fsproj", ".cabal"].iter().any(|e| name.ends_with(e)) }
/// Folders that a program fills and empties on its own, wherever they are.
const CACHES: [&str; 6] = ["node_modules", "bower_components", "__pycache__", "site-packages", "DerivedData", "$RECYCLE.BIN"];
/// The same, but only beside the code they come from: a person may well name a folder like this.
const MADE: [&str; 2] = ["target", "Pods"];
/// Folders that the system shows as one thing: an app, a library of photos.
const WHOLE: [&str; 6] = [".app", ".framework", ".bundle", ".photoslibrary", ".musiclibrary", ".tvlibrary"];
/// What is made or brought from outside, in a project. Its PDF may be the manual somebody looks for; its texts are not of the project.
const BROUGHT: [&str; 13] = ["build", "dist", "out", "vendor", "third_party", "thirdparty", "coverage", "bin", "obj", "release", "debug", "deps", "htmlcov"];
const TESTS: [&str; 9] = ["test", "tests", "__tests__", "spec", "specs", "fixtures", "testdata", "snapshots", "__snapshots__"];
const SOURCE: [&str; 11] = ["src", "source", "lib", "static", "public", "assets", "templates", "locales", "i18n", "res", "resources"];

/// What a folder says of the texts inside it.
#[derive(Clone, Copy, Default)]
struct Ground { project: bool, source: bool, foreign: bool }
impl Ground {
    fn inside(self, name: &str) -> Ground {
        if !self.project { return self; }
        let low = name.to_lowercase();
        let one = |all: &[&str]| all.contains(&low.as_str());
        Ground { project: true, source: self.source || one(&SOURCE), foreign: self.foreign || one(&BROUGHT) || one(&TESTS) }
    }
    fn code(self, name: &str) -> bool {
        if !self.project { return false; }
        let low = name.to_lowercase();
        let (stem, end) = low.rsplit_once('.').unwrap_or((&low, ""));
        self.foreign || match end {
            "html" | "htm" | "xhtml" => true,
            "txt" | "csv" | "tsv" => self.source || ["requirements", "constraints", "cmakelists", "license", "licence", "copying", "notice", "third", "robots", "humans", "version", "manifest", "authors"].iter().any(|n| stem.starts_with(n)),
            _ => false,
        }
    }
}

fn stamp(m: &Metadata) -> Stamp { Stamp { size: m.len(), when: m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64) } }
/// Reading it would bring it from the cloud, however big it is.
fn away(m: &Metadata) -> bool {
    #[cfg(target_os = "macos")]
    { use std::os::macos::fs::MetadataExt; const DATALESS: u32 = 0x4000_0000; m.st_flags() & DATALESS != 0 }
    #[cfg(windows)]
    { use std::os::windows::fs::MetadataExt; const RECALL: u32 = 0x0040_0000 | 0x0004_0000 | 0x1000; m.file_attributes() & RECALL != 0 }
    #[cfg(not(any(target_os = "macos", windows)))]
    { let _ = m; false }
}
/// An old document of iWork is a folder. Its own date is not the one of what is inside.
fn package(path: &Path) -> Option<Stamp> {
    let end = path.extension()?.to_str()?.to_lowercase();
    if !matches!(end.as_str(), "pages" | "numbers" | "key") { return None; }
    if let Ok(m) = fs::symlink_metadata(path.join("QuickLook/Preview.pdf")) { return Some(stamp(&m)); }
    ["Index", "Index.zip", "index.xml", "index.xml.gz", "index.apxl", "index.apxl.gz"].iter().find_map(|n| fs::symlink_metadata(path.join(n)).ok()).map(|m| stamp(&m))
}
/// A `.key` is more often the key of a server than a Keynote, and those are not to be read.
fn keynote(path: &Path) -> bool {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("key")) { return true; }
    let mut first = [0; 2];
    fs::File::open(path).and_then(|mut f| f.read_exact(&mut first)).is_ok() && first == *b"PK"
}

/// The documents of a folder, the nearest first: if there are too many, the deepest are the ones left out. Hidden things and
/// links are left alone, so it never leads out of the folder. `None` if it was stopped.
pub(super) fn walk(root: &Path, stop: &dyn Fn() -> bool) -> Option<Walked> {
    let mut out = Walked::default();
    let (mut entries, mut documents, mut code) = (0usize, 0usize, 0usize);
    // What the other apps keep for themselves, if the folder is the whole house: just opening it makes the system ask the user.
    let theirs = std::env::home_dir().map(|h| h.join(if cfg!(windows) { "AppData" } else { "Library" }));
    let mut left = VecDeque::from([(root.to_path_buf(), Ground::default(), 0usize)]);
    'folders: while let Some((at, ground, deep)) = left.pop_front() {
        if stop() { return None; }
        let Ok(all) = fs::read_dir(&at) else { out.reach.closed += 1; continue };
        let mut inside = vec![];
        for entry in all.flatten() {
            entries += 1;
            if entries > ENTRIES { out.reach.cut = true; break; }
            inside.push((entry.file_name().to_string_lossy().into_owned(), entry));
        }
        let has = |name: &str| inside.iter().any(|(n, _)| n == name);
        // The mark that caches and environments leave of themselves.
        if deep > 0 && (has("CACHEDIR.TAG") || has("pyvenv.cfg")) { continue; }
        let here = inside.iter().any(|(n, _)| project(n));
        let ground = Ground { project: ground.project || here, ..ground };
        for (name, entry) in &inside {
            if name.starts_with('.') || name.starts_with("~$") { continue; }
            let Ok(what) = entry.file_type() else { continue };
            if what.is_symlink() { continue; }
            let path = entry.path();
            let kind = kind(&path);
            let (stamp, away) = if what.is_dir() {
                match kind.and_then(|_| package(&path)) {
                    Some(stamp) => (stamp, false),
                    None => {
                        if CACHES.contains(&name.as_str()) || (here && MADE.contains(&name.as_str())) || WHOLE.iter().any(|e| name.ends_with(e)) || theirs.as_ref() == Some(&path) { continue; }
                        if deep == DEEP { out.reach.cut = true; } else { left.push_back((path, ground.inside(name), deep + 1)); }
                        continue;
                    }
                }
            } else {
                // Never a pipe nor a device: to read one is to wait for ever.
                if kind.is_none() || !what.is_file() { continue; }
                let Ok(m) = entry.metadata() else { continue };
                let away = away(&m);
                if !away && !keynote(&path) { continue; }
                (stamp(&m), away)
            };
            let code_too = matches!(kind, Some(Kind::Text)) && ground.code(name);
            let count = if code_too { &mut code } else { &mut documents };
            if *count == if code_too { CODE } else { DOCUMENTS } { out.reach.cut = true; if code_too { continue } else { break 'folders } }
            *count += 1;
            out.all.push(Seen { path, stamp, code: code_too, away });
        }
        if entries > ENTRIES { break; }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_texts_of_a_program_go_apart() {
        let root = std::env::temp_dir().join(format!("bruh-walk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for file in ["Cargo.toml", "README.md", "docs/guia.txt", "docs/index.html", "requirements.txt", "tests/datos.csv", "tests/caso.pdf", "src/lista.csv", "vendor/otro/README.md", "vendor/manual.pdf", "target/doc/x.html", "node_modules/a/README.md", "env/pyvenv.cfg", "env/LICENSE.txt", "server.key"] {
            let at = root.join(file);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, "hola").unwrap();
        }
        let names = |walked: &Walked, code: bool| { let mut n: Vec<String> = walked.all.iter().filter(|s| s.code == code).map(|s| s.path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/")).collect(); n.sort(); n };
        let all = walk(&root, &|| false).unwrap();
        assert_eq!(names(&all, false), ["README.md", "docs/guia.txt", "tests/caso.pdf", "vendor/manual.pdf"]);
        assert_eq!(names(&all, true), ["docs/index.html", "requirements.txt", "src/lista.csv", "tests/datos.csv", "vendor/otro/README.md"]);
        assert_eq!(all.reach, Reach::default());
        // Without a program, those same names are of a person.
        fs::remove_file(root.join("Cargo.toml")).unwrap();
        fs::remove_file(root.join("requirements.txt")).unwrap();
        let all = walk(&root, &|| false).unwrap();
        assert!(names(&all, true).is_empty() && names(&all, false).contains(&"target/doc/x.html".to_owned()) && names(&all, false).contains(&"tests/datos.csv".to_owned()));
        assert!(walk(&root, &|| true).is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
