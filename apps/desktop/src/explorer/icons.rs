//! The icon of each file and folder by its name: the Material Icon Theme, gathered by `scripts/material-icons.py`.
use serde::Deserialize;
use std::{collections::HashMap, sync::LazyLock};

#[derive(Deserialize)]
struct Names { files: HashMap<String, String>, exts: HashMap<String, String>, folders: HashMap<String, String> }
#[derive(Deserialize)]
struct Theme { #[serde(flatten)] names: Names, /** The ones with another ink on a light ground. */ light: Names, drawings: HashMap<String, String> }
/// Read the first time the files of a project are seen.
static THEME: LazyLock<Theme> = LazyLock::new(|| serde_json::from_str(include_str!("../../assets/material/icons.json")).expect("the icons are made by our own script"));

impl Names {
    /// The whole name, and then what comes after each of its points: `d.ts` before `ts`.
    fn file(&self, name: &str) -> Option<&str> {
        self.files.get(name).or_else(|| name.match_indices('.').find_map(|(at, _)| self.exts.get(&name[at + 1..]))).map(String::as_str)
    }
}
fn file(name: &str, dark: bool) -> &'static str {
    let (name, t) = (name.to_lowercase(), &*THEME);
    // Cargo's own files have no icon in the theme, and its lock would be the one of any other.
    if name == "cargo.lock" { return "rust"; }
    (!dark).then(|| t.light.file(&name)).flatten().or_else(|| t.names.file(&name)).unwrap_or("file")
}
fn folder(name: &str, open: bool, dark: bool) -> String {
    let (name, t) = (name.to_lowercase(), &*THEME);
    let icon = (!dark).then(|| t.light.folders.get(&name)).flatten().or_else(|| t.names.folders.get(&name)).map_or("folder", String::as_str);
    if !open { return icon.to_owned(); }
    match icon.strip_suffix("_light") { Some(icon) => format!("{icon}-open_light"), None => format!("{icon}-open") }
}
/// Where the drawing of a file or a folder is among the pictures of the program.
pub fn path(name: &str, is_folder: bool, open: bool, dark: bool) -> String {
    if is_folder { format!("material/{}.svg", folder(name, open, dark)) } else { format!("material/{}.svg", file(name, dark)) }
}
pub fn asset(path: &str) -> Option<&'static [u8]> {
    let icon = path.strip_prefix("material/")?.strip_suffix(".svg")?;
    THEME.drawings.get(icon).map(|d| d.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_name_goes_first_and_then_the_longest_ending() {
        let of = |name| file(name, true);
        assert_eq!((of("main.rs"), of("App.TSX"), of("Dockerfile"), of("package.json"), of("datos.json")), ("rust", "react_ts", "docker", "nodejs", "json"));
        assert_ne!(of("index.d.ts"), of("index.ts"));
        assert_eq!((of("Cargo.toml"), of("Cargo.lock"), of(".env"), of("sin nombre"), of("ñandú.xyz")), ("toml", "rust", THEME.names.exts["env"].as_str(), "file", "file"));
        assert_eq!((folder("src", false, true), folder("SRC", true, true), folder("lo que sea", true, true)), ("folder-src".into(), "folder-src-open".into(), "folder-open".to_owned()));
    }
    #[test]
    fn every_icon_that_is_named_is_drawn() {
        let t = &*THEME;
        for dark in [true, false] {
            for names in [&t.names, &t.light] {
                for name in names.files.keys() { assert!(asset(&path(name, false, false, dark)).is_some(), "{name}"); }
                for end in names.exts.keys() { assert!(asset(&path(&format!("a.{end}"), false, false, dark)).is_some(), "{end}"); }
                for name in names.folders.keys() { for open in [true, false] { assert!(asset(&path(name, true, open, dark)).is_some(), "{name}"); } }
            }
        }
        for plain in ["file", "folder", "folder-open"] { assert!(asset(&format!("material/{plain}.svg")).is_some()); }
    }
    #[test]
    fn every_drawing_can_be_drawn_and_is_of_one_size() {
        for (name, drawing) in &THEME.drawings {
            let tree = resvg::usvg::Tree::from_str(drawing, &Default::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((tree.size().width(), tree.size().height()), (16.0, 16.0), "{name}");
        }
    }
}
