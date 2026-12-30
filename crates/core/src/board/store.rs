//! The canvases on disk, each one in a folder with its pictures (`Boards` in Swift). Everything goes under the folder of Bruh
//! Native; the ones of the Swift app are never read.
use super::{Area, Board};
use crate::{Done, model::now, store};
use std::{fs, path::{Path, PathBuf}};

/// The scheme the designs use for the pictures of their canvas.
pub const SCHEME: &str = "bruh-canvas";

pub fn base(home: &Path) -> PathBuf { home.join("lienzos") }
pub fn folder(home: &Path, id: &str) -> PathBuf { base(home).join(id) }
fn file(home: &Path, id: &str) -> PathBuf { folder(home, id).join("lienzo.json") }
/// The names of the canvases are ids, nothing else: a folder put by hand is not one.
fn is_id(name: &str) -> bool { name.len() == 36 && name.chars().all(|c| c.is_ascii_hexdigit() || c == '-') }

pub fn load(home: &Path, id: &str) -> Option<Board> { is_id(id).then(|| store::load(&file(home, id))).flatten() }
/// The last one used first.
pub fn all(home: &Path) -> Vec<Board> {
    let mut all: Vec<Board> = fs::read_dir(base(home)).into_iter().flatten().flatten().filter_map(|e| load(home, &e.file_name().to_string_lossy())).collect();
    all.sort_by(|a, b| b.updated.total_cmp(&a.updated));
    all
}
/// What a list needs to know of each canvas.
#[derive(Clone, PartialEq, Debug)]
pub struct Card { pub id: String, pub title: String, pub updated: f64, pub project: Option<String>, pub count: usize, pub area: Area }
pub fn card(b: &Board) -> Option<Card> { (!b.pieces.is_empty()).then(|| Card { id: b.id.clone(), title: b.title(), updated: b.updated, project: b.project.clone(), count: b.pieces.len(), area: b.area() }) }
/// One with nothing in it has no card.
pub fn cards(home: &Path) -> Vec<Card> { all(home).iter().filter_map(card).collect() }
pub fn save(home: &Path, board: &Board) -> Done<()> {
    // One that was never used leaves nothing behind.
    if board.pieces.is_empty() && !file(home, &board.id).exists() { return Ok(()); }
    store::keep(&file(home, &board.id), board)
}
/// A name as it is kept: one line, and not longer than what the lists can show.
pub fn name(said: &str) -> String { said.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect() }
/// Gives a name to one that is not open. When it was used does not change, so it keeps its place in the lists.
pub fn rename(home: &Path, id: &str, said: &str) -> Done<()> {
    let mut board = load(home, id).ok_or(t!("Ese lienzo ya no está"))?;
    board.name = name(said);
    save(home, &board)
}
/// The workshop in front and, once something is on it, the canvas as the last one of that workshop.
pub fn keep_area(home: &Path, board: &Board) {
    let area = board.area();
    let _ = store::write(&base(home).join(".taller"), if area == Area::Media { b"media" } else { b"design" });
    if !board.pieces.is_empty() && is_id(&board.id) { let _ = store::write(&base(home).join(last_of(area)), board.id.as_bytes()); }
}
fn last_of(area: Area) -> &'static str { if area == Area::Media { ".ultimo-medios" } else { ".ultimo-diseno" } }
/// The workshop that was in front. Nothing before the first time.
pub fn area(home: &Path) -> Option<Area> {
    match fs::read_to_string(base(home).join(".taller")).ok()?.trim() { "media" => Some(Area::Media), "design" => Some(Area::Design), _ => None }
}
/// The canvas a workshop opens with: the last one open in it, else the last one used there, else a new one of that project.
pub fn last_in(home: &Path, area: Area, project: Option<&str>) -> Board {
    let kept = fs::read_to_string(base(home).join(last_of(area))).ok().and_then(|id| load(home, id.trim())).filter(|b| b.area() == area);
    kept.or_else(|| all(home).into_iter().find(|b| !b.pieces.is_empty() && b.area() == area)).unwrap_or_else(|| Board { project: project.map(Into::into), area: Some(area), ..Board::default() })
}
/// The canvas that was open the last time (`canvas.last` in Swift).
pub fn remember(home: &Path, id: &str) { if is_id(id) { let _ = store::write(&base(home).join(".ultimo"), id.as_bytes()); } }
/// The last one open, else the last one used, else a new one of that project.
pub fn last(home: &Path, project: Option<&str>) -> Board {
    let kept = fs::read_to_string(base(home).join(".ultimo")).ok().and_then(|id| load(home, id.trim()));
    kept.or_else(|| all(home).into_iter().find(|b| !b.pieces.is_empty())).unwrap_or_else(|| Board { project: project.map(Into::into), ..Board::default() })
}
/// The last canvas of a project, or of the free ones.
pub fn of(home: &Path, project: Option<&str>) -> Option<Board> { all(home).into_iter().find(|b| !b.pieces.is_empty() && b.project.as_deref() == project) }
/// Set apart with its pictures, so it can still be recovered, where the system has no trash at hand.
pub fn set_aside(home: &Path, id: &str) -> Done<()> {
    if !is_id(id) || !folder(home, id).exists() { return Ok(()); }
    let to = base(home).join(".papelera");
    fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    fs::rename(folder(home, id), to.join(format!("{id}-{}", now() as u64))).map_err(|e| e.to_string())
}
/// Copies a picture or a video into the canvas, and says its name there.
pub fn keep(home: &Path, id: &str, from: &Path) -> Done<String> {
    let ext = from.extension().map(|e| e.to_string_lossy().to_lowercase()).filter(|e| e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric())).unwrap_or_else(|| "png".into());
    let name = format!("{}.{ext}", &crate::model::id()[..8]);
    fs::create_dir_all(folder(home, id)).map_err(|e| e.to_string())?;
    fs::copy(from, folder(home, id).join(&name)).map_err(|e| tf!("No se pudo copiar el archivo: {e}", e = e))?;
    Ok(name)
}
/// Keeps a drawing of the canvas, and says its name there. The same drawing is the same file.
pub fn draw(home: &Path, id: &str, svg: &str) -> Done<String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    svg.hash(&mut h);
    let name = format!("arte-{:016x}.svg", h.finish());
    let to = folder(home, id).join(&name);
    if !to.exists() { fs::create_dir_all(folder(home, id)).map_err(|e| e.to_string())?; store::write(&to, svg.as_bytes()).map_err(|e| e.to_string())?; }
    Ok(name)
}
pub fn address(name: &str, id: &str) -> String { format!("{SCHEME}://media/{id}/{name}") }
/// The address a picture or a clip that is still being made is going to have: it goes in the pages before it is there.
pub fn promise(piece: &super::Piece, id: &str) -> String { address(&promised(piece), id) }
fn promised(piece: &super::Piece) -> String { format!("{}.{}", piece.id, if piece.kind == super::Kind::Video { "mp4" } else { "png" }) }
/// Whether that address is of something that has not arrived.
pub fn awaited(home: &Path, address: &str) -> bool {
    find(home, address).is_some_and(|f| !f.exists() && f.extension().is_some_and(|e| e == "png") && f.file_stem().is_some_and(|n| is_id(&n.to_string_lossy())))
}
/// It arrived: its address is the one of its file in every page, and the promised one serves too, for the versions from before.
pub fn arrived(home: &Path, board: &mut Board) {
    let done: Vec<(String, String)> = board.pieces.iter().filter(|p| p.made()).filter_map(|p| Some((promised(p), p.file.clone()?))).collect();
    let text: Vec<bool> = board.pieces.iter().map(|p| p.html.contains(SCHEME)).collect();
    if !text.contains(&true) { return; }
    let id = board.id.clone();
    for (name, file) in done {
        let (old, new) = (address(&name, &id), address(&file, &id));
        for p in board.pieces.iter_mut().filter(|p| p.html.contains(&old)) {
            p.html = p.html.replace(&old, &new);
            let kept = folder(home, &id).join(&name);
            if !kept.exists() { let from = folder(home, &id).join(&file); if fs::hard_link(&from, &kept).is_err() { let _ = fs::copy(&from, &kept); } }
        }
    }
}
/// The file behind an address of the canvas. Only inside its own folder.
pub fn find(home: &Path, address: &str) -> Option<PathBuf> {
    let rest = address.strip_prefix(SCHEME)?.strip_prefix("://media/")?;
    let (id, name) = rest.split_once('/')?;
    (is_id(id) && !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':', '%', '?', '#'])).then(|| folder(home, id).join(name))
}

/// The design with its pictures inside, so it works anywhere.
pub fn whole(home: &Path, html: &str) -> String {
    let mut page = html.to_owned();
    let mut done = std::collections::HashSet::new();
    for found in regex::Regex::new(r"bruh-canvas://media/[A-Za-z0-9./-]+").unwrap().find_iter(html) {
        let address = found.as_str();
        if !done.insert(address) { continue; }
        let Some(file) = find(home, address) else { continue };
        let Ok(data) = fs::read(&file) else { continue };
        let kind = match file.extension().and_then(|e| e.to_str()) { Some("jpg" | "jpeg") => "image/jpeg", Some("gif") => "image/gif", Some("webp") => "image/webp", Some("svg") => "image/svg+xml", Some("mp4") => "video/mp4", Some("mov") => "video/quicktime", _ => "image/png" };
        page = page.replace(address, &format!("data:{kind};base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, data)));
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Kind, Piece};
    #[test]
    fn a_page_gets_the_picture_it_was_waiting_for() {
        let home = std::env::temp_dir().join(format!("bruh-promise-{}", crate::model::id()));
        let mut b = Board::default();
        let mut photo = Piece::new(Kind::Image, "Foto", 0.0, 0.0, 10.0, 10.0);
        let at = promise(&photo, &b.id);
        assert!(awaited(&home, &at) && !awaited(&home, &address("a.png", &b.id)));
        let mut page = Piece::new(Kind::Page, "A", 0.0, 0.0, 10.0, 10.0);
        page.html = format!("<img src=\"{at}\">");
        b.pieces.push(page);
        b.pieces.push(photo.clone());
        arrived(&home, &mut b);
        assert!(b.pieces[0].html.contains(&at));
        fs::create_dir_all(folder(&home, &b.id)).unwrap();
        fs::write(folder(&home, &b.id).join("x.jpg"), b"x").unwrap();
        photo.file = Some("x.jpg".into());
        b.pieces[1] = photo;
        arrived(&home, &mut b);
        assert_eq!(b.pieces[0].html, format!("<img src=\"{}\">", address("x.jpg", &b.id)));
        assert!(!awaited(&home, &at) && find(&home, &at).unwrap().exists());
        fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn it_keeps_only_what_was_used_and_stays_in_its_folder() {
        let home = std::env::temp_dir().join(format!("bruh-board-{}", crate::model::id()));
        let mut b = Board::default();
        save(&home, &b).unwrap();
        assert!(all(&home).is_empty());
        b.pieces.push(Piece::new(Kind::Image, "Gato", 0.0, 0.0, 10.0, 10.0));
        save(&home, &b).unwrap();
        assert_eq!((cards(&home).len(), cards(&home)[0].title.as_str()), (1, "Gato"));
        assert_eq!(load(&home, &b.id), Some(b.clone()));
        // A name of its own, in one line; without it, the one of its first piece again. Its place in the lists stays.
        rename(&home, &b.id, "  Portada\n de  otoño ").unwrap();
        assert_eq!((cards(&home)[0].title.as_str(), cards(&home)[0].updated), ("Portada de otoño", b.updated));
        rename(&home, &b.id, " ").unwrap();
        assert_eq!((cards(&home)[0].title.as_str(), name(&"a".repeat(200)).len()), ("Gato", 80));
        assert!(rename(&home, &crate::model::id(), "x").is_err());
        let ok = address("a.png", &b.id);
        assert_eq!(find(&home, &ok), Some(folder(&home, &b.id).join("a.png")));
        for bad in [address("..", &b.id), address("x/y", &b.id), address("%2e%2e", &b.id), format!("{SCHEME}://media/../a.png"), "file:///etc/passwd".into()] { assert_eq!(find(&home, &bad), None, "{bad}"); }
        assert_eq!(last(&home, None).id, b.id);
        remember(&home, &b.id);
        assert_eq!((last(&home, Some("/x")).id, of(&home, None).map(|c| c.id), of(&home, Some("/x"))), (b.id.clone(), Some(b.id.clone()), None));
        set_aside(&home, &b.id).unwrap();
        assert!(all(&home).is_empty() && base(&home).join(".papelera").exists());
        fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn each_workshop_remembers_its_own_canvas() {
        let home = std::env::temp_dir().join(format!("bruh-area-{}", crate::model::id()));
        assert_eq!(area(&home), None);
        let mut design = Board { area: Some(Area::Design), ..Board::default() };
        design.pieces.push(Piece::new(Kind::Page, "A", 0.0, 0.0, 10.0, 10.0));
        // One from before says nothing: what it holds says it.
        let mut media = Board::default();
        media.pieces.push(Piece::new(Kind::Image, "B", 0.0, 0.0, 10.0, 10.0));
        for b in [&design, &media] { save(&home, b).unwrap(); keep_area(&home, b); }
        assert_eq!(area(&home), Some(Area::Media));
        assert_eq!((last_in(&home, Area::Design, None).id, last_in(&home, Area::Media, None).id), (design.id.clone(), media.id.clone()));
        assert_eq!(cards(&home).iter().filter(|c| c.area == Area::Media).count(), 1);
        set_aside(&home, &media.id).unwrap();
        let fresh = last_in(&home, Area::Media, Some("/x"));
        assert_eq!((fresh.pieces.len(), fresh.area, fresh.project.as_deref()), (0, Some(Area::Media), Some("/x")));
        fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn a_page_takes_its_pictures_with_it() {
        let home = std::env::temp_dir().join(format!("bruh-whole-{}", crate::model::id()));
        let id = crate::model::id();
        fs::create_dir_all(folder(&home, &id)).unwrap();
        fs::write(folder(&home, &id).join("a.png"), b"abc").unwrap();
        let html = format!("<img src=\"{}\"><img src=\"bruh-canvas://media/{id}/falta.png\">", address("a.png", &id));
        let out = whole(&home, &html);
        assert!(out.starts_with("<img src=\"data:image/png;base64,YWJj\">"), "{out}");
        assert!(out.contains("falta.png"));
        let _ = fs::remove_dir_all(&home);
    }
}
