//! Local context for a single press of the microphone. Never put source lines or absolute paths in speech hints.
use crate::room::Room;
use bruh_core::files::Index;
use bruh_voice::technical::Kind;
use gpui::App;
use regex::Regex;
use std::{collections::{HashMap, HashSet}, io::Read, path::{Path, PathBuf}, sync::{Arc, LazyLock}};

pub struct Project {
    root: PathBuf,
    index: Option<Arc<Index>>,
    near: Vec<PathBuf>,
    mentioned: HashSet<String>,
}

#[derive(Default)]
pub struct Vocabulary {
    pub names: Vec<(String, Kind)>,
    pub sources: HashMap<String, String>,
    root: PathBuf,
    read: HashSet<String>,
}

impl Project {
    pub fn here(room: &Room, cx: &App) -> Option<Self> {
        let root = super::super::folder_of(room)?;
        let mut near: Vec<_> = room.files.iter().map(PathBuf::from).chain(room.parts.outputs.files()).take(20).collect();
        let index = crate::names::vocabulary(&root, cx).map(|(index, changed)| { near.extend(changed); index });
        let mut mentioned = HashSet::new();
        let mut remember = |text: &str| {
            mentioned.extend(text.split(|c: char| !c.is_alphanumeric() && !"_.".contains(c) && c != '-')
                .take(600).filter(|w| w.contains('.') && w.len() <= 96).map(|w| w.trim_end_matches('.').to_owned()));
        };
        remember(&room.fields.text.read(cx).value());
        if let Some(chat) = room.front() { for item in chat.items.iter().rev().take(4) { remember(&item.text); } }
        Some(Self { root, index, near, mentioned })
    }

    pub fn read(self) -> Vocabulary {
        let mut result = Vocabulary::default();
        let Ok(root) = self.root.canonicalize() else { return result };
        let index = self.index.unwrap_or_else(|| Arc::new(Index::of(&root)));
        let near: Vec<_> = self.near.iter().filter_map(|p| p.strip_prefix(&self.root).ok()).collect();
        let mut paths: Vec<_> = index.paths().filter(|s| !s.split('/').any(|part| part.starts_with('.')))
            .filter_map(|s| {
                let path = Path::new(s);
                let leaf = path.file_name()?.to_str()?;
                if leaf.len() > 96 || bruh_code::language(path).is_none() && leaf != "Cargo.toml" { return None; }
                let rank = near.iter().position(|p| *p == path).unwrap_or_else(|| if self.mentioned.contains(leaf) { 40 } else { 41 });
                Some((rank, path.components().count(), s, leaf))
            }).collect();
        paths.sort_unstable();
        let mut seen = HashSet::new();
        for &(rank, _, path, name) in &paths {
            if seen.insert(name) {
                result.names.push((name.to_owned(), Kind::File));
                if rank < 40 || index.find(name).len() == 1 { result.sources.insert(name.to_owned(), path.to_owned()); }
                if result.names.len() == 384 { break; }
            }
        }
        // Bound both I/O and the size of the recogniser's vocabulary, even for a monorepo.
        result.root = root;
        for (_, _, path, _) in paths.into_iter().filter(|(_, _, path, _)| source(path)).take(10) {
            result.read.insert(path.to_owned());
            if let Some(text) = contents(&result.root, path) { result.declarations(path, &text); }
        }
        result
    }
}

fn source(path: &str) -> bool {
    matches!(path.rsplit('.').next(), Some("rs" | "py" | "ts" | "tsx" | "js" | "jsx" | "swift" | "go" | "kt")) || path.ends_with("Cargo.toml")
}

pub(super) fn contents(root: &Path, path: &str) -> Option<String> {
    let file = root.join(path).canonicalize().ok()?;
    if !file.starts_with(root) || !file.is_file() { return None; }
    let mut bytes = Vec::new();
    std::fs::File::open(file).ok()?.take(64 * 1024).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

impl Vocabulary {
    /// Outside a project, use just the names of files already present in this chat.
    pub fn chat(room: &Room) -> Self {
        let mut v = Self::default();
        for path in room.files.iter().map(PathBuf::from).chain(room.parts.outputs.files()).take(32) {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if !name.starts_with('.') && name.len() <= 96 && bruh_code::language(&path).is_some() {
                v.names.push((name.to_owned(), Kind::File));
            }
        }
        v
    }

    pub(super) fn named(&mut self, name: &str) -> Option<(PathBuf, String)> {
        let path = self.sources.get(name)?;
        (source(path) && self.read.insert(path.clone())).then(|| (self.root.clone(), path.clone()))
    }

    pub fn hints(&self) -> Vec<String> {
        let names = |files| self.names.iter().filter(move |(_, k)| (*k == Kind::File) == files).map(|(name, _)| name.clone());
        names(true).take(12).chain(names(false)).chain(names(true).skip(12)).take(50).collect()
    }

    pub(super) fn declarations(&mut self, path: &str, text: &str) {
        static FUNCTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(
            r"^(?:(?:pub(?:\(\w+\))?|private|public|static|export|default|async|unsafe|const|open|override|mutating)\s+)*(?:fn|def|func|function|fun)\s+([[:alpha:]_]\w*)\s*(?:<[^>]+>)?\s*\(([^)]*)"
        ).unwrap());
        let mut left = 24;
        let mut package = false;
        for (i, line) in text.lines().take(1500).enumerate() {
            if left == 0 { break; }
            let line = line.trim();
            let mut add = |name: &str, kind: Kind| {
                if left == 0 || !(2..=50).contains(&name.len()) || matches!(name, "self" | "cls") || !name.chars().all(|c| c.is_alphanumeric() || "_-".contains(c)) { return; }
                let id = (name.to_owned(), kind);
                if !self.names.contains(&id) {
                    self.sources.insert(name.to_owned(), format!("{path}:{}", i + 1));
                    self.names.push(id);
                    left -= 1;
                }
            };
            if path.ends_with("Cargo.toml") {
                if line.starts_with('[') { package = line == "[package]"; }
                if package && let Some((key, value)) = line.split_once('=') && key.trim() == "name" {
                    add(value.trim().trim_matches(['"', '\'']), Kind::Symbol);
                }
            } else if let Some(sig) = FUNCTION.captures(line) {
                add(&sig[1], Kind::Symbol);
                for arg in sig[2].split(',') {
                    let arg = arg.split([':', '=']).next().unwrap_or("").trim();
                    let name = if path.ends_with(".go") { arg.split_whitespace().next() } else { arg.split_whitespace().last() };
                    if let Some(n) = name { add(n.trim_end_matches('?'), Kind::Parameter); }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_and_declaration_lines_leave_the_reader() {
        let mut v = Vocabulary::default();
        v.declarations("src/meter.rs", "// fn ignored()\npub fn add_at(&self, rate: f64, ending: f64) { let private = 5; }");
        v.declarations("Cargo.toml", "[package]\nname = \"bruh_voice\"\n[other]\nname = \"unrelated\"");
        v.declarations("input.ts", "export async function readFile(path: string, limit?: number) {}");
        assert_eq!(v.hints(), ["add_at", "rate", "ending", "bruh_voice", "readFile", "path", "limit"]);
        assert_eq!(v.sources["rate"], "src/meter.rs:2");
    }
}
