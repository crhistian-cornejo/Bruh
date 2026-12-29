//! Workspaces: the folders of projects, against the chats that have none. Here it is decided, without calling a model, when a chat
//! with no folder is really about one: because the user names it, or because the agent ended up looking in it.
use crate::{intent::fold, model::{Kind, Step}, process};
use regex::Regex;
use std::{path::{Path, PathBuf}, sync::LazyLock};

macro_rules! rule {
    ($name:ident, $pattern:expr) => { static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern).expect("written here")); };
}
/// What makes a folder one of code. The endings are of the ones Xcode and Visual Studio name after the project.
const SIGNS: [&str; 14] = [".git", "package.json", "Cargo.toml", "pyproject.toml", "requirements.txt", "go.mod", "Package.swift", "pom.xml", "build.gradle", "build.gradle.kts", "Gemfile", "composer.json", "CMakeLists.txt", "pubspec.yaml"];
const ENDS: [&str; 4] = ["xcodeproj", "xcworkspace", "sln", "csproj"];
/// The folders every computer has: they hold projects and are never one.
const SHARED: [&str; 11] = ["Documents", "Desktop", "Downloads", "Library", "Movies", "Music", "Pictures", "Public", "Applications", "AppData", "OneDrive"];

fn signed(at: &Path) -> bool {
    SIGNS.iter().any(|s| at.join(s).exists())
        || std::fs::read_dir(at).is_ok_and(|all| all.flatten().take(200).any(|e| Path::new(&e.file_name()).extension().and_then(|x| x.to_str()).is_some_and(|x| ENDS.contains(&x))))
}
/// Whether that folder can be a workspace at all. `own` are the ones where Bruh keeps its things.
pub fn fits(at: &Path, own: &[PathBuf]) -> bool {
    let home = process::home();
    if at.parent().is_none() || home.starts_with(at) || own.iter().any(|o| at.starts_with(o)) { return false; }
    if at.parent() == Some(&home) && at.file_name().is_some_and(|n| SHARED.iter().any(|s| n == *s)) { return false; }
    // What is cloned only to be read ends there.
    if cfg!(target_os = "macos") && (at.starts_with("/tmp") || at.starts_with("/private/tmp")) { return false; }
    !at.components().any(|c| c.as_os_str().to_str().is_some_and(|c| c == "node_modules" || c.starts_with('.') && c.len() > 1))
}
/// The project a path is in: the repository around it or, without one, the nearest folder with the file of a project.
pub fn root(path: &Path, own: &[PathBuf]) -> Option<PathBuf> {
    let home = process::home();
    let at = if path.is_dir() { path } else { path.parent()? };
    let up: Vec<&Path> = at.ancestors().take_while(|p| *p != home && p.parent().is_some()).collect();
    let found = up.iter().find(|p| p.join(".git").exists()).or_else(|| up.iter().find(|p| signed(p)))?;
    fits(found, own).then(|| found.to_path_buf())
}

/// What a message asks about where to work.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish { /// A folder that is there.
    There(PathBuf), /// A new one, with the name the user gave it, if he gave one.
    New(Option<String>) }

rule!(CUE, r"\b(carpetas?|directorio|proyectos?|repos?|repositorios?|codigo|workspaces?|folder|directory|projects?|repository|codebase|code|trabaj\w*|busca\w*|busque\w*|mira\w*|revis\w*|abre|abrir|usa|usar|entra|esta en|arregl\w*|corri[gj]\w*|cambi\w*|agreg\w*|anad\w*|implement\w*|analiz\w*|work|look|search|find|open|use|fix|check|review)\b");
rule!(NOT, r"\b(no|sin|not|don'?t) (lo |la |me )?(uses|usar|toques|tocar|mires|mirar|entres|entrar|abras|abrir|busques|buscar|trabajes|use|touch|open|look)\b");
rule!(AS_SPACE, r"\b(como|as) (un |una |a |mi |my )?(nuevo |new )?(workspace|proyecto|project)\b");
rule!(NAMED, r#"\b(carpeta|directorio|proyecto|repo|repositorio|workspace|folder|project|repository)( de| del| llamad[oa]| que se llama| called| named)?\s*["'«“`]*$"#);
rule!(NAMED_AFTER, r#"^["'»”`]*\s+(repo|project|folder|workspace|repository)\b"#);
rule!(IN, r#"\b(en|in)\s+["'«“`]*$"#);
rule!(MY_CODE, r"\b(mi|el|su|my|the) (codigo|code|repo|repositorio|proyecto|project)\b");
rule!(MAKE, r"\b(cre[ae]\w*|gener\w*|haz\w*|hag\w*|mont\w*|guard\w*|arm[ae]\w*|prepar\w*|empieza|inicia|make|create|generate|build|save|start|set up)\b");
rule!(NEW, r"\b(como|as) (un |una |a )?((nuevo |new )?workspace|(nuevo |new )?(proyecto|project)( nuevo| aparte)?\s*($|[.,;:!?)\n]|llamad|que se llam|called|named|para que|y ))|\b(un|a) ((nuevo|new) )?workspace\b|\bworkspace nuevo\b");
rule!(CALLED, r#"(?i)\b(?:llamad[oa]|que se llam[ea]|called|named)\s+(?:["'«“`]([^"'»”`\n]{1,60})["'»”`]|([\p{L}\p{N}][\p{L}\p{N}._-]*))"#);
rule!(APART, r"\b(worktree|copia aparte|copia nueva)\b");
rule!(IN_PLACE, r"\b(sin|no|without) (un |crear |crees |uses )?(a |un )?(worktree|copia)|\bmisma carpeta\b|\brama (actual|en la que)\b|\bcurrent branch\b");

/// Longer than this it is something pasted, and what it names is not where he wants to work.
const PASTED: usize = 1_500;

/// What the user asks for with these words. `known` are the projects Bruh knows.
pub fn wish(words: &str, known: &[String], own: &[PathBuf]) -> Option<Wish> {
    if words.chars().count() > PASTED { return None; }
    let s = fold(words);
    if NOT.is_match(&s) { return None; }
    if CUE.is_match(&s) {
        // Told to be one, a folder without code is one too.
        let any = AS_SPACE.is_match(&s);
        let there = paths(words).into_iter().filter(|p| p.is_dir()).find_map(|p| if fits(&p, own) && (any || signed(&p)) { Some(p) } else { root(&p, own) });
        if let Some(there) = there { return Some(Wish::There(there)); }
    }
    // A new one may be given a name another already has: it is still a new one.
    if !(MAKE.is_match(&s) && NEW.is_match(&s) && crate::intent::edits(words, false)) {
        return CUE.is_match(&s).then(|| called(&s, known)).flatten().filter(|p| p.is_dir() && fits(p, own)).map(Wish::There);
    }
    Some(Wish::New(CALLED.captures(words).and_then(|c| c.get(1).or(c.get(2))).map(|n| n.as_str().trim().to_owned())))
}
/// Whether it is said where to work: in a worktree of its own or in the folder as it is.
pub fn apart(words: &str) -> Option<bool> {
    let s = fold(words);
    if IN_PLACE.is_match(&s) { Some(false) } else if APART.is_match(&s) { Some(true) } else { None }
}
/// The project the message calls by its name. Two with the same name are nobody's: it would be a guess.
fn called(s: &str, known: &[String]) -> Option<PathBuf> {
    let mut best: Vec<(usize, &String)> = vec![];
    for path in known {
        let name = fold(&Path::new(path).file_name()?.to_string_lossy());
        if name.chars().count() < 2 { continue; }
        let named = s.match_indices(&name).any(|(at, _)| {
            let (before, after) = (&s[..at], &s[at + name.len()..]);
            let mut next = after.chars();
            let goes_on = match next.next() { Some('.' | '/') => next.next().is_some_and(char::is_alphanumeric), Some(c) => c.is_alphanumeric() || c == '-' || c == '_', None => false };
            if goes_on || before.chars().next_back().is_some_and(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '/' | '.')) { return false; }
            NAMED.is_match(before) || NAMED_AFTER.is_match(after) || IN.is_match(before) && MY_CODE.is_match(s)
        });
        if named { best.push((name.len(), path)); }
    }
    let most = best.iter().map(|b| b.0).max()?;
    best.retain(|b| b.0 == most);
    match best[..] { [(_, one)] => Some(one.into()), _ => None }
}
/// The paths written in a text that are there. One with spaces is the longest that is.
fn paths(text: &str) -> Vec<PathBuf> {
    let mut all = vec![];
    for line in text.lines() {
        let mut from = 0;
        while let Some(at) = next(line, from) {
            let (path, end) = longest(&line[at..]).unwrap_or((PathBuf::new(), 1));
            if !path.as_os_str().is_empty() { all.push(path); }
            from = at + end;
            while !line.is_char_boundary(from) { from += 1; }
        }
    }
    all
}
/// Where the next path begins: `/`, `~/` or `C:\`, and not in the middle of a word nor of an address.
fn next(line: &str, from: usize) -> Option<usize> {
    line[from..].char_indices().map(|(i, _)| i + from).find(|&i| {
        let rest = &line.as_bytes()[i..];
        let begins = rest.starts_with(b"/") && rest.len() > 1 || rest.starts_with(b"~/") || cfg!(windows) && rest.len() > 2 && rest[0].is_ascii_alphabetic() && rest[1] == b':' && matches!(rest[2], b'\\' | b'/');
        begins && line[..i].chars().next_back().is_none_or(|c| c.is_whitespace() || "\"'«“`([=:".contains(c))
    })
}
fn longest(text: &str) -> Option<(PathBuf, usize)> {
    let stop = text.find(['"', '»', '”', '`', '\n']).unwrap_or(text.len());
    let mut ends: Vec<usize> = text[..stop].char_indices().filter(|(i, c)| c.is_whitespace() && !text[..*i].ends_with('\\')).map(|(i, _)| i).take(12).chain([stop]).collect();
    // The whole line only when it is short enough to be tried whole.
    ends.dedup();
    ends.into_iter().rev().find_map(|end| {
        let bare = text[..end].trim_end().trim_end_matches([',', '.', ';', ':', ')', ']', '\'', '?', '!', '>', '|', '&']);
        let clean = if cfg!(windows) { bare.to_owned() } else { bare.replace("\\ ", " ") };
        let path = match clean.strip_prefix("~/") { Some(rest) => process::home().join(rest), None => PathBuf::from(&clean) };
        (path.parent().is_some() && path.exists()).then_some((path, end))
    })
}

/// Tools that go to a place of the disk. The rest name files of anyone in their words.
const LOOKS: [&str; 13] = ["read", "view_file", "read_file", "ls", "list_dir", "list_directory", "list_files", "edit", "multiedit", "write", "write_file", "write_to_file", "edit_file"];
/// The project where the agent of a chat with no folder ended up working, by its steps. One look is not enough: a document may be
/// kept in a repository.
pub fn wandered(steps: &[Step], own: &[PathBuf]) -> Option<PathBuf> {
    let mut seen: Vec<(PathBuf, usize)> = vec![];
    for step in steps.iter().filter(|s| !s.failed && !matches!(s.kind, Kind::Thinking | Kind::Note)) {
        let found: Vec<PathBuf> = if step.kind == Kind::Command || LOOKS.contains(&step.tool.as_str()) { paths(&step.detail) } else { continue };
        let mut roots: Vec<PathBuf> = found.iter().filter_map(|p| root(p, own)).collect();
        roots.sort();
        roots.dedup();
        for root in roots { match seen.iter_mut().find(|s| s.0 == root) { Some(s) => s.1 += 1, None => seen.push((root, 1)) } }
    }
    // Of two looked at the same, the first.
    seen.into_iter().rev().max_by_key(|s| s.1).filter(|s| s.1 > 1).map(|s| s.0)
}

rule!(TO_MAKE, r"(?i)^(?:(?:por favor|please|quiero que|necesito que|me)\s+)*(?:cr[eé]a\w*|gen[eé]ra\w*|haz\w*|hag\w*|monta\w*|prepara\w*|guarda\w*|make|create|generate|build)(?:\s+|$)(?:(?:un|una|unos|unas|el|la|a|an|the)\s+)?");
rule!(AS_ONE, r"(?i)\s+(?:como|as|en|in)\s+(?:un |una |a )?(?:nuevo |new )?(?:workspace|proyecto|project)\b.*$");
/// A name for the folder of what he asks for: his words without the order.
pub fn name_for(words: &str) -> String {
    let first = words.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
    let line = crate::desk::title(&AS_ONE.replace(first.trim(), ""));
    let short = TO_MAKE.replace(&line, "").into_owned();
    let clean: String = short.chars().map(|c| if c.is_control() || "/\\:<>\"|?*¿¡!".contains(c) { ' ' } else { c }).collect();
    let mut name = String::new();
    for word in clean.split_whitespace() { if !name.is_empty() && name.chars().count() + word.chars().count() > 32 { break; } if !name.is_empty() { name.push(' '); } name.push_str(word); }
    let name = name.trim_matches(|c: char| !c.is_alphanumeric()).to_owned();
    if name.is_empty() || crate::intent::fold(&name) == "workspace" { t!("Proyecto nuevo").into() } else { name }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Disk(PathBuf);
    impl Disk {
        fn new(name: &str) -> Disk {
            let at = process::plain(&std::env::temp_dir().canonicalize().unwrap()).join(format!("bruh-spaces-{name}-{}", crate::model::id()));
            for d in ["dev/cometa/src", "dev/cometa/.git", "dev/New project 3", "dev/notas", "dev/web/packages/app", "dev/web/.git", "trabajo/x", "dev/cometa/node_modules/lib"] { std::fs::create_dir_all(at.join(d)).unwrap(); }
            for f in ["dev/New project 3/package.json", "dev/web/packages/app/package.json", "dev/cometa/src/main.rs", "dev/notas/plan.md", "dev/cometa/node_modules/lib/package.json"] { std::fs::write(at.join(f), "{}").unwrap(); }
            Disk(at)
        }
        fn at(&self, path: &str) -> PathBuf { self.0.join(path) }
        fn own(&self) -> Vec<PathBuf> { vec![self.at("trabajo")] }
        fn known(&self) -> Vec<String> { ["cometa", "New project 3", "notas", "web"].iter().map(|n| self.at("dev").join(n).to_string_lossy().into_owned()).collect() }
        fn wish(&self, words: &str) -> Option<Wish> { wish(&words.replace("DEV", &self.at("dev").to_string_lossy()), &self.known(), &self.own()) }
    }
    impl Drop for Disk { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

    #[test]
    fn a_folder_named_by_its_path_is_where_to_work() {
        let d = Disk::new("rutas");
        let there = |p: &str| Some(Wish::There(d.at(p)));
        assert_eq!(d.wish("búscame en DEV/cometa, ahí está mi código"), there("dev/cometa"));
        assert_eq!(d.wish("busca en DEV/New project 3 el botón"), there("dev/New project 3"));
        assert_eq!(d.wish("revisa «DEV/New project 3»."), there("dev/New project 3"));
        assert_eq!(d.wish("mira la carpeta DEV/cometa/src"), there("dev/cometa"), "de una carpeta de dentro se toma el proyecto");
        assert_eq!(d.wish("trabaja en DEV/web/packages/app"), there("dev/web/packages/app"), "si nombra un paquete, es ese");
        assert_eq!(d.wish("usa DEV/notas como workspace"), there("dev/notas"));
        for no in ["busca en DEV/notas el plan", "resume DEV/notas/plan.md", "explica DEV/cometa/src/main.rs", "no toques DEV/cometa", "busca en DEV", "busca en DEV/nada", "DEV/cometa"] { assert_eq!(d.wish(no), None, "{no}"); }
        assert_eq!(d.wish(&format!("mira DEV/cometa\n{}", "error en la línea\n".repeat(100))), None, "lo pegado no decide");
    }
    #[test]
    fn a_project_named_by_its_name_is_found_among_the_known() {
        let d = Disk::new("nombres");
        let there = |p: &str| Some(Wish::There(d.at(p)));
        assert_eq!(d.wish("busca en la carpeta cometa el menú"), there("dev/cometa"));
        assert_eq!(d.wish("Arregla el proyecto «New project 3»"), there("dev/New project 3"));
        assert_eq!(d.wish("fix the cometa repo"), there("dev/cometa"));
        assert_eq!(d.wish("busca en Cometa, ahí está mi código"), there("dev/cometa"));
        for no in ["¿cuándo pasa el cometa Halley?", "busca en la web mi código postal", "busca en cometa.com el proyecto", "háblame del proyecto cometario", "escribe unas notas"] { assert_eq!(d.wish(no), None, "{no}"); }
        let mut twice = d.known(); twice.push(d.at("otro/cometa").to_string_lossy().into());
        assert_eq!(wish("busca en la carpeta cometa", &twice, &d.own()), None, "con dos iguales no se adivina");
    }
    #[test]
    fn a_new_one_only_when_he_says_so() {
        let d = Disk::new("nuevos");
        assert_eq!(d.wish("Crea una landing para mi café como workspace"), Some(Wish::New(None)));
        assert_eq!(d.wish("genéralo como un proyecto nuevo llamado «Café Sol»"), Some(Wish::New(Some("Café Sol".into()))));
        assert_eq!(d.wish("create it as a new workspace called sunny"), Some(Wish::New(Some("sunny".into()))));
        for no in ["Crea un PDF con el resumen", "haz una presentación sobre un proyecto nuevo de energía", "genera un informe como el de ayer", "¿qué es un proyecto?", "¿qué es un workspace?", "¿cómo se crea un workspace en Notion?"] { assert_eq!(d.wish(no), None, "{no}"); }
        assert_eq!(name_for("Crea una landing para mi café como workspace"), "landing para mi café");
        assert_eq!(d.wish("guárdalo como workspace llamado cometa"), Some(Wish::New(Some("cometa".into()))), "con el nombre de otro, sigue siendo nuevo");
        assert_eq!(name_for("créalo como workspace"), t!("Proyecto nuevo"));
        assert_eq!((apart("en un worktree"), apart("sin worktree"), apart("en la rama actual"), apart("arregla el menú")), (Some(true), Some(false), Some(false), None));
    }
    #[test]
    fn where_the_agent_ended_up_looking() {
        let d = Disk::new("pasos");
        let step = |tool: &str, detail: &str| Step { tool: tool.into(), kind: if tool == "bash" { Kind::Command } else { Kind::Tool }, detail: detail.replace("DEV", &d.at("dev").to_string_lossy()), ..Step::default() };
        let of = |all: &[Step]| wandered(all, &d.own());
        assert_eq!(of(&[step("bash", "ls DEV/cometa"), step("read", "DEV/cometa/src/main.rs")]), Some(d.at("dev/cometa")));
        assert_eq!(of(&[step("bash", "cd DEV/cometa && cat DEV/cometa/src/main.rs")]), None, "un solo paso no basta");
        assert_eq!(of(&[step("read", "DEV/notas/plan.md"), step("read", "DEV/notas/plan.md")]), None, "unos documentos no son un proyecto");
        assert_eq!(of(&[step("websearch", "DEV/cometa"), step("websearch", "DEV/cometa")]), None);
        assert_eq!(root(&d.at("dev/cometa/node_modules/lib/package.json"), &d.own()), Some(d.at("dev/cometa")));
        assert_eq!(root(&d.at("trabajo/x"), &d.own()), None);
        assert!(!fits(&process::home(), &[]) && !fits(&process::home().join("Documents"), &[]) && !fits(Path::new("/"), &[]));
    }
}
