//! The folders of projects, as `Library.swift` finds them. What is found is the list of the desk, which `#`, the + menu, Ajustes
//! and the phone read.
use crate::room::Room;
use gpui::*;
use std::{cmp::Ordering, collections::HashSet, path::{Path, PathBuf}};

#[derive(Default)]
pub struct State { scanning: Option<Task<()>>, looked: Option<std::time::Instant>,
    /// Chosen on the page: the conversation on screen leaves for a new one once the window is at hand.
    entered: Option<Option<String>> }

const USUAL: [&str; 5] = ["Developer", "Dev", "Projects", "Proyectos", "Code"];
/// A folder to look into: not hidden, not a link and not one of the Mac's packages.
fn folder(path: &Path) -> bool {
    let named = path.file_name().is_some_and(|n| !n.to_string_lossy().starts_with('.'));
    let package = cfg!(target_os = "macos") && path.extension().and_then(|e| e.to_str()).is_some_and(|e| ["app", "bundle", "framework", "xcodeproj", "xcworkspace", "playground", "rtfd", "photoslibrary", "band", "logicx"].contains(&e));
    named && !package && path.symlink_metadata().is_ok_and(|m| m.is_dir())
}
fn inside(base: &Path) -> Vec<PathBuf> { std::fs::read_dir(base).map(|all| all.flatten().map(|e| e.path()).filter(|p| folder(p)).collect()).unwrap_or_default() }
/// The folders of the cloud that are one of projects: by their name, or because something in them has a repository.
fn found(base: &Path) -> Vec<PathBuf> {
    inside(base).into_iter().filter(|place| {
        place.file_name().is_some_and(|n| USUAL.iter().any(|u| n == *u))
            || std::fs::read_dir(place).is_ok_and(|all| all.flatten().take(200).any(|e| e.path().join(".git").exists()))
    }).collect()
}
fn roots(home: &Path, clouds: &[PathBuf]) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = clouds.iter().flat_map(|c| found(c)).collect();
    all.extend(USUAL.iter().map(|u| home.join(u)));
    // Where Visual Studio leaves them.
    if cfg!(windows) { all.push(home.join("source").join("repos")); }
    all
}
pub fn scan(home: &Path, clouds: &[PathBuf], root: Option<&Path>) -> Vec<String> {
    let bases = match root { Some(root) => vec![root.to_path_buf()], None => roots(home, clouds) };
    let mut seen = HashSet::new();
    let mut all: Vec<PathBuf> = bases.iter().flat_map(|b| inside(b)).filter(|p| seen.insert(p.clone())).collect();
    all.sort_by(|a, b| natural(&name(a), &name(b)));
    all.into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
}
fn name(path: &Path) -> String { path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }
/// Names in the order the Finder gives them: without minding capitals or accents, and numbers by their value.
fn natural(a: &str, b: &str) -> Ordering {
    fn parts(text: &str) -> Vec<(u8, u128, char)> {
        let (mut out, mut digits) = (vec![], String::new());
        // A number goes before a letter.
        for c in text.to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', c => c }).chain(['\0']) {
            if c.is_ascii_digit() { digits.push(c); continue; }
            if !digits.is_empty() { out.push((1, digits.parse().unwrap_or(u128::MAX), ' ')); digits.clear(); }
            if c != '\0' { out.push((if c.is_alphabetic() { 2 } else { 0 }, 0, c)); }
        }
        out
    }
    parts(a).cmp(&parts(b))
}

/// Home and the folders of the cloud. The script that looks at the window only reads the ones it is given.
fn places() -> Option<(PathBuf, Vec<PathBuf>)> {
    let scripted = std::env::var_os("BRUH_SCRIPT").is_some();
    let home = if scripted { PathBuf::from(std::env::var_os("BRUH_PROJECTS_HOME")?) } else { bruh_core::process::home() };
    let clouds = if cfg!(windows) { std::env::var_os("OneDrive").filter(|_| !scripted).map(PathBuf::from).into_iter().collect() }
        else { vec![home.join("Library/Mobile Documents/com~apple~CloudDocs")] };
    Some((home, clouds))
}
/// Where a new project goes: where they are looked for, so it stays in the list.
pub fn for_new(room: &Room) -> Option<PathBuf> {
    let (home, _) = places()?;
    Some(root(room).unwrap_or_else(|| USUAL.iter().map(|u| home.join(u)).find(|p| p.is_dir()).unwrap_or_else(|| home.join(USUAL[0]))))
}
pub fn root(room: &Room) -> Option<PathBuf> { Some(room.body.prefs.text("projectRoot")).filter(|r| !r.is_empty()).map(PathBuf::from) }
pub fn set_root(room: &mut Room, root: Option<PathBuf>, cx: &mut Context<Room>) {
    room.body.prefs.set("projectRoot", root.map(|r| r.to_string_lossy().into_owned()).unwrap_or_default());
    look(room, true, cx);
    cx.notify();
}
/// Looks again, away from the window. `moved`: where to look changed, so a project that is no longer there is left.
pub fn look(room: &mut Room, moved: bool, cx: &mut Context<Room>) {
    let Some((home, clouds)) = places() else { return };
    let state = &mut room.parts.life.projects;
    if !moved && state.looked.is_some_and(|at| at.elapsed().as_secs() < 5) { return; }
    state.looked = Some(std::time::Instant::now());
    // What is asked for as a workspace is made there, also from the phone.
    let nest = for_new(room).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    if room.desk.read(|s| s.prefs.nest != nest) { room.desk.prefer(|p| p.nest = nest); }
    let root = root(room);
    let work = cx.background_executor().spawn(async move { scan(&home, &clouds, root.as_deref()) });
    room.parts.life.projects.scanning = Some(cx.spawn(async move |this, cx| {
        let all = work.await;
        let _ = this.update(cx, |room, cx| keep(room, all, moved, cx));
    }));
}
fn keep(room: &mut Room, mut all: Vec<String>, moved: bool, cx: &mut Context<Room>) {
    let (now, active) = room.desk.read(|s| (s.prefs.projects.clone(), s.prefs.project.clone()));
    let left = moved && active.as_ref().is_some_and(|a| !all.contains(a));
    // The first time, the workspaces are the folders his conversations are in.
    let before: Vec<String> = room.desk.read(|s| if s.prefs.spaces.is_empty() { s.talks().filter(|c| c.automation.is_none()).filter_map(|c| c.project.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect() } else { vec![] });
    if !before.is_empty() { room.desk.prefer(|p| p.spaces = before); }
    // The ones he chose stay wherever they are.
    for kept in room.desk.read(|s| s.prefs.spaces.clone()) { if !all.contains(&kept) && Path::new(&kept).is_dir() { all.push(kept); } }
    // The one in use stays even when it lives elsewhere.
    if let Some(active) = active.filter(|a| !left && !all.contains(a) && Path::new(a).is_dir()) { all.push(active); }
    if left { enter(room, None); }
    if all != now { room.desk.prefer(|p| p.projects = all); }
    cx.notify();
}
/// Another project for what comes next.
pub fn enter(room: &mut Room, path: Option<String>) {
    room.parts.life.projects.entered = Some(path.clone());
    room.desk.prefer(|p| p.project = path);
}
/// What was chosen takes effect: a conversation that began stays where it was, and a new one opens, as `Brain.enter` does.
pub fn changed(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(path) = room.parts.life.projects.entered.take() else { return };
    if room.front().is_some_and(|c| !c.items.is_empty() && c.project != path) { room.show(None, window, cx); }
    room.new.project = path;
    cx.notify();
}

#[cfg(test)]
mod tests {
    use super::{name, scan};
    use std::path::Path;
    fn names(all: Vec<String>) -> Vec<String> { all.iter().map(|p| name(Path::new(p))).collect() }
    #[test]
    fn they_are_found_as_the_mac_does() {
        let home = std::env::temp_dir().join(format!("bruh-proyectos-{}", bruh_core::model::id()));
        let cloud = home.join("nube");
        for path in ["Developer/cometa", "Developer/Atlas 10", "Developer/atlas 9", "Developer/.oculto", "nube/Trabajo/web/.git", "nube/Trabajo/notas", "nube/Fotos/verano", "Otra/uno"] {
            std::fs::create_dir_all(home.join(path)).unwrap();
        }
        std::fs::write(home.join("Developer/archivo.txt"), "").unwrap();
        assert_eq!(names(scan(&home, &[cloud.clone()], None)), ["atlas 9", "Atlas 10", "cometa", "notas", "web"]);
        assert_eq!(names(scan(&home, &[cloud], Some(&home.join("Otra")))), ["uno"]);
        let _ = std::fs::remove_dir_all(home);
    }
}
