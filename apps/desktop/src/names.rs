//! What an answer names in code (`frost.rs`, `cards/`, `stage.rs:418`) and is really in the project: from here it opens. The words
//! ask while they are painted, so the project is listed away from the window and kept; what is not found stays plain code.
use crate::{outputs, room::Room};
use bruh_core::files::{self, Index};
use gpui::*;
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Arc, time::{Duration, Instant}};

/// What a name turned out to be. Several files may share one: then the user says which.
#[derive(Clone, Debug, PartialEq)]
pub enum Found { One(PathBuf), Many(Vec<PathBuf>) }

/// How long a list is good for while the conversation goes on changing. In a quiet window nothing is read again.
const FRESH: Duration = Duration::from_secs(12);
/// How many of the same name are offered.
const MOST: usize = 12;

#[derive(Default)]
struct Shelf {
    folder: Option<PathBuf>, index: Arc<Index>, read: Option<Instant>, reading: bool,
    /// The files this conversation changed: among several of one name, theirs is the one meant.
    changed: Vec<PathBuf>,
    /// What was already asked, until the list changes. Whole paths are looked for on the disk, away from the window.
    asked: HashMap<String, Option<Found>>,
}
impl Global for Shelf {}

/// The project of the conversation in front, listed again when it gets old.
pub fn follow(room: &mut Room, cx: &mut Context<Room>) {
    let folder = room.front().map_or_else(|| room.new.folder(), |c| c.copy.as_ref().map(|c| c.path.clone()).or_else(|| c.project.clone())).map(PathBuf::from);
    let changed: Vec<PathBuf> = room.front().map(|c| c.items.iter().rev().filter_map(|i| i.changes.as_ref()).flat_map(|c| c.files.iter().map(|f| Path::new(&c.folder).join(&f.path))).take(200).collect()).unwrap_or_default();
    let s = cx.default_global::<Shelf>();
    if s.changed != changed { s.changed = changed; s.asked.clear(); }
    if s.folder != folder { *s = Shelf { folder: folder.clone(), changed: std::mem::take(&mut s.changed), ..Shelf::default() }; }
    let Some(folder) = folder.filter(|_| !s.reading && s.read.is_none_or(|at| at.elapsed() > FRESH)) else { return };
    s.reading = true;
    cx.spawn(async move |_, cx| {
        let place = folder.clone();
        let index = cx.background_executor().spawn(async move { Index::of(&place) }).await;
        cx.update(|cx| {
            let s = cx.default_global::<Shelf>();
            if s.folder.as_ref() != Some(&folder) { return; }
            (s.reading, s.read) = (false, Some(Instant::now()));
            if *s.index != index { s.index = Arc::new(index); s.asked.clear(); cx.refresh_windows(); }
        });
    }).detach();
}

/// Reuse the same snapshot as inline file links. Never offer a previous project's names.
pub fn vocabulary(folder: &Path, cx: &App) -> Option<(Arc<Index>, Vec<PathBuf>)> {
    let shelf = cx.try_global::<Shelf>().filter(|s| s.folder.as_deref() == Some(folder) && s.read.is_some())?;
    Some((shelf.index.clone(), shelf.changed.iter().take(16).cloned().collect()))
}

/// Where what is written in code is, if it is anywhere.
pub fn find(code: &str, cx: &mut App) -> Option<Found> {
    if !files::looks(code) { return None; }
    let s = cx.default_global::<Shelf>();
    if let Some(known) = s.asked.get(code) { return known.clone(); }
    let name = files::bare(code);
    if name.starts_with('/') || name.starts_with("~/") || name.as_bytes().get(1) == Some(&b':') {
        // A whole path may be on a slow disk: it is plain until it is known to be there.
        s.asked.insert(code.to_owned(), None);
        let (code, path) = (code.to_owned(), match name.strip_prefix("~/") { Some(rest) => bruh_core::process::home().join(rest), None => PathBuf::from(name) });
        cx.spawn(async move |cx| {
            let place = path.clone();
            if !cx.background_executor().spawn(async move { place.exists() }).await { return; }
            cx.update(|cx| { cx.default_global::<Shelf>().asked.insert(code, Some(Found::One(path))); cx.refresh_windows(); });
        }).detach();
        return None;
    }
    let found = s.folder.as_ref().and_then(|folder| {
        let mut all: Vec<PathBuf> = s.index.find(name).into_iter().map(|p| folder.join(p)).collect();
        if all.len() > 1 { let mine: Vec<PathBuf> = s.changed.iter().filter(|c| all.contains(c)).take(1).cloned().collect(); if !mine.is_empty() { all = mine; } }
        // Made a moment ago, it may not be in the list yet.
        if all.is_empty() { all.extend(s.changed.iter().find(|c| c.ends_with(name.trim_start_matches("./"))).cloned()); }
        all.truncate(MOST);
        match all.len() { 0 => None, 1 => all.pop().map(Found::One), _ => Some(Found::Many(all)) }
    });
    s.asked.insert(code.to_owned(), found.clone());
    found
}

/// Opens it beside the chat, at its line when it says one. `asked` is where the other button was pressed.
pub fn go(code: &str, found: &Found, at: Point<Pixels>, asked: bool, window: &mut Window, cx: &mut App) {
    let line = files::line(code);
    match found {
        Found::One(path) if asked => outputs::link_menu(path.to_string_lossy().into_owned(), Some(path.clone()), at, window, cx),
        Found::One(path) => open(path, line, window, cx),
        Found::Many(all) => {
            let base = cx.default_global::<Shelf>().folder.clone().unwrap_or_default();
            outputs::choose_file(all.iter().map(|p| (p.strip_prefix(&base).unwrap_or(p).to_string_lossy().into_owned(), p.clone())).collect(), line, at, window, cx)
        }
    }
}
pub(crate) fn open(path: &Path, line: Option<usize>, window: &mut Window, cx: &mut App) {
    let target = outputs::find::Target { line, ..Default::default() };
    if path.is_dir() || !outputs::beside_at(path, target, window, cx) { crate::cards::go(&path.to_string_lossy(), None, window, cx) }
}
/// What the tip says over it.
pub fn says(found: &Found) -> String {
    match found {
        Found::One(path) if path.extension().is_none() && !path.file_name().is_some_and(|n| n.to_string_lossy().contains('.')) => {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if cfg!(target_os = "windows") { tf!("Mostrar {} en el Explorador", name) } else { tf!("Mostrar {} en Finder", name) }
        }
        Found::One(path) => tf!("Abrir {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        Found::Many(all) => tf!("Elegir entre {n} archivos", n = all.len()),
    }
}
