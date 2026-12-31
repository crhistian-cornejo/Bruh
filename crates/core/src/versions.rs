//! The results of a conversation by what they are, and each one with its versions: the same picture asked for again is one piece
//! that goes from one version to the next, and not one more file in a list. What was written over is still here, as every
//! answer keeps a copy of what it hands over (`Desk::keep_versions`).
use crate::{model::Item, outputs::{edited, produced}};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::{Path, PathBuf}, sync::LazyLock};

/// How a file was when an answer handed it over.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub file: String,
    /// Its copy, in the folder of Bruh. Empty when it was too large to keep one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub copy: String,
    pub size: u64, pub time: f64,
}
impl Kept { fn same(&self, other: &Kept) -> bool { self.size == other.size && (self.time - other.time).abs() < 0.001 } }
/// A version from before that the user brought back: it is one more, and the ones in between stay.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Back { pub id: String, /** The key of the one it is made from, and its number. */ pub of: String, pub number: u32, pub kept: Kept, pub created: f64 }
/// What the user did with the versions of a conversation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes {
    /// The keys of the ones that are something else, and not a version.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub apart: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub back: Vec<Back>,
    /// The folders the results are in, and the ones that were erased (`folders`).
    #[serde(skip_serializing_if = "Vec::is_empty")] pub folders: Vec<crate::folders::Folder>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub gone: Vec<crate::folders::Gone>,
}
impl Notes { pub fn is_empty(&self) -> bool { self.apart.is_empty() && self.back.is_empty() && self.folders.is_empty() && self.gone.is_empty() } }

/// In the order they are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort { Video, Image, Pdf, Audio, /** Also one that this version does not know. Last, as serde asks for. */ #[default] #[serde(other)] Document }
impl Sort {
    pub const ALL: [Sort; 5] = [Sort::Video, Sort::Image, Sort::Pdf, Sort::Document, Sort::Audio];
    pub fn of(path: &Path) -> Sort {
        match path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default().as_str() {
            "mp4" | "mov" | "m4v" | "avi" | "mkv" | "webm" | "mpg" | "mpeg" | "wmv" => Sort::Video,
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "heic" | "heif" | "svg" | "ico" => Sort::Image,
            "mp3" | "m4a" | "wav" | "aac" | "flac" | "aif" | "aiff" | "caf" | "ogg" | "opus" | "wma" | "mid" | "midi" => Sort::Audio,
            "pdf" => Sort::Pdf,
            _ => Sort::Document,
        }
    }
    /// Shown by what is seen in it, and not by its name.
    pub fn seen(self) -> bool { matches!(self, Sort::Video | Sort::Image) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    /// The message it came with and its file: what tells it apart from all others.
    pub key: String,
    /// Where it was left.
    pub file: PathBuf,
    pub copy: Option<PathBuf>,
    /// A later version was written over it, so only its copy is left.
    pub over: bool,
    pub number: u32,
    /// The answer it came with. Empty for one that the user brought back.
    pub item: String,
    /// What was asked for it, or the number of the version it was brought back from.
    pub asked: String, pub from: Option<u32>,
    pub created: f64,
    size: u64, time: f64,
}
impl Version {
    /// Where it can be seen as it was: a picture is kept in memory by its place, and its copy never changes.
    pub fn seen(&self) -> &Path { self.copy.as_deref().unwrap_or(&self.file) }
    /// What is opened, shown in its folder or copied. It reads the disk.
    pub fn place(&self) -> &Path { if !self.over && self.file.exists() { &self.file } else { self.seen() } }
    /// Whether a file is still as this version left it.
    pub(crate) fn is(&self, now: &Kept) -> bool { self.kept().same(now) }
    fn kept(&self) -> Kept { Kept { file: self.file.to_string_lossy().into_owned(), copy: self.copy.as_ref().map(|c| c.to_string_lossy().into_owned()).unwrap_or_default(), size: self.size, time: self.time } }
}
/// One result, with its versions from the first to the last. There is always one.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece { pub sort: Sort, pub versions: Vec<Version>, /** The user took it out of another. */ pub apart: bool }
impl Piece {
    pub fn key(&self) -> &str { &self.versions[0].key }
    pub fn last(&self) -> &Version { &self.versions[self.versions.len() - 1] }
    /// Without the number that is said apart; a document, with its format.
    pub fn name(&self) -> String {
        let file = &self.last().file;
        let whole = |p: &Path| p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let stem = if self.apart { whole(file) } else { Some(Name::of(file).base).filter(|b| !b.is_empty()).unwrap_or_else(|| whole(file)) };
        match file.extension() { Some(end) if !self.sort.seen() => format!("{stem}.{}", end.to_string_lossy()), _ => stem }
    }
    /// Whether its number says something.
    pub fn many(&self) -> bool { self.versions.len() > 1 || self.last().number > 1 }
    fn has(&self, name: &str) -> bool { self.versions.iter().any(|v| v.file.to_string_lossy() == name || v.copy.as_ref().is_some_and(|c| c.to_string_lossy() == name) || v.file.file_name() == Path::new(name).file_name()) }
    /// Where the next one goes: beside the last, with the number that follows.
    pub fn next(&self) -> PathBuf {
        let last = self.last();
        let base = Some(Name::of(&last.file).base).filter(|b| !b.is_empty()).unwrap_or_else(|| "resultado".into());
        let end = last.file.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let mut number = last.number + 1;
        loop {
            let at = last.file.with_file_name(format!("{base}-v{number}{end}"));
            if !at.exists() { return at; }
            number += 1;
        }
    }
    fn put(&mut self, mut one: Version, told: Option<u32>) {
        let before = self.versions.last().map_or(0, |v| v.number);
        one.number = told.filter(|n| *n > before).unwrap_or(before + 1);
        for old in self.versions.iter_mut().filter(|v| v.file == one.file) { old.over = true; }
        self.versions.push(one);
    }
}

/// What the name of a file says: of what it is and which version.
struct Name { base: String, number: Option<u32>, /** Too plain to be told by it alone: `index.html`, `01.png`. */ plain: bool }
impl Name {
    fn of(path: &Path) -> Name {
        type Regex = LazyLock<regex::Regex>;
        static DAY: Regex = LazyLock::new(|| regex::Regex::new(r"^\d{4}-\d{2}-\d{2}(?:[ _T-]+(?:[01]\d|2[0-3])[.:-]?[0-5]\d)?[ _-]+").unwrap());
        static HOUR: Regex = LazyLock::new(|| regex::Regex::new(r"^(?:[01]\d|2[0-3])[0-5]\d[ _-]+").unwrap());
        static DATED: Regex = LazyLock::new(|| regex::Regex::new(r"^\d{4}-\d{2}-\d{2}").unwrap());
        static MARK: Regex = LazyLock::new(|| regex::Regex::new(r"(?i)(^|[-_ .(\[])(?:v|ver|versi[oó]n)[-_ .]?(\d{1,3})($|[-_ .)\]])").unwrap());
        static AGAIN: Regex = LazyLock::new(|| regex::Regex::new(r"[ _-]?\((\d{1,2})\)$").unwrap());
        static BETTER: Regex = LazyLock::new(|| regex::Regex::new(r"(?i)[-_ ](?:editad[oa]|edited|mejorad[oa]|improved|corregid[oa]|fixed)$").unwrap());
        const PLAIN: [&str; 14] = ["index", "readme", "image", "imagen", "img", "video", "output", "out", "render", "cover", "icon", "main", "audio", "untitled"];
        let mut base = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        base = DAY.replace(&base, "").into_owned();
        // Four figures may be a year. In a folder of a day they are the hour, as Bruh asks for.
        if path.parent().and_then(Path::file_name).is_some_and(|f| DATED.is_match(&f.to_string_lossy())) { base = HOUR.replace(&base, "").into_owned(); }
        let mut number = None;
        if let Some(c) = MARK.captures(&base) {
            number = c[2].parse().ok();
            // Between two words one of the marks stays.
            let joint = if c.get(1).is_some_and(|m| m.start() > 0) && !c[3].is_empty() && c.get(3).is_some_and(|m| m.end() < base.len()) { c[1].to_owned() } else { String::new() };
            base = MARK.replace(&base, joint.as_str()).into_owned();
        }
        if let Some(n) = AGAIN.captures(&base).and_then(|c| c[1].parse().ok()) { number = number.or(Some(n)); base = AGAIN.replace(&base, "").into_owned(); }
        while BETTER.is_match(&base) { base = BETTER.replace(&base, "").into_owned(); }
        let base = base.trim_matches(['-', '_', ' ', '.']).to_owned();
        let plain = base.chars().filter(|c| c.is_alphabetic()).count() < 3 || PLAIN.contains(&base.to_lowercase().as_str());
        Name { base, number, plain }
    }
    fn is(&self, other: &Name) -> bool { self.base.to_lowercase() == other.base.to_lowercase() }
}

/// What the user wrote, for a line of the list: without what he quoted.
fn asked(text: &str) -> String {
    let own = text.rsplit_once("</cita>").map_or(text, |t| t.1);
    let line = own.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let mut words: String = line.chars().take(120).collect();
    if line.chars().count() > 120 { words = format!("{}…", words.trim_end()); }
    words
}

/// All the results of a conversation, the ones touched last first.
pub fn pieces(items: &[Item], notes: &Notes) -> Vec<Piece> {
    let mut all: Vec<Piece> = vec![];
    let mut backs = notes.back.iter().peekable();
    // What was asked since the last answer, and the files that went with it.
    let (mut words, mut about) = (String::new(), Vec::<&str>::new());
    for item in items {
        while let Some(b) = backs.next_if(|b| b.created <= item.created) { brought(&mut all, b); }
        if item.mine {
            if !item.auto { if !item.steered { about.clear(); words.clear(); } if words.is_empty() { words = asked(&item.text); } about.extend(item.files.iter().map(String::as_str)); }
            continue;
        }
        // An automation was not asked by those words.
        if let Some(r) = &item.ran { handed(&mut all, item, notes, &r.name, &[]); continue; }
        handed(&mut all, item, notes, &words, &about);
        if !item.part { about.clear(); }
    }
    for b in backs { brought(&mut all, b); }
    // Taken out at the end and not before: what was made of them is told by them.
    if !notes.gone.is_empty() { all.retain_mut(|p| { p.versions.retain(|v| !notes.gone.iter().any(|g| g.key == v.key)); !p.versions.is_empty() }); }
    all.sort_by(|a, b| b.last().created.total_cmp(&a.last().created));
    all
}
/// The files of one answer go each to its piece.
fn handed(all: &mut Vec<Piece>, item: &Item, notes: &Notes, words: &str, about: &[&str]) {
    let old = |p: &str| all.iter().any(|a| a.versions.iter().any(|v| v.file == Path::new(p)));
    let mut files = produced(item);
    for f in edited(item) { if !files.contains(&f) && old(&f) { files.push(f); } }
    let mut files: Vec<(PathBuf, Name)> = files.into_iter().map(|f| { let path = PathBuf::from(f); let name = Name::of(&path); (path, name) }).collect();
    // Two versions that come together go in their order; the rest, as they were handed over.
    let order: Vec<u32> = files.iter().map(|(p, n)| files.iter().filter(|(q, m)| m.is(n) && Sort::of(p) == Sort::of(q)).count().min(2) as u32 / 2 * n.number.unwrap_or(0)).collect();
    let mut order: Vec<(u32, (PathBuf, Name))> = order.into_iter().zip(files.drain(..)).collect();
    order.sort_by_key(|o| o.0);
    // Which one it was asked to change, and whether a single new file may be the answer to that.
    let target = |all: &[Piece]| all.iter().rposition(|p| about.iter().any(|f| p.has(f)));
    let new = |all: &[Piece], path: &Path, name: &Name| home(all, path, name, item).is_none();
    let lone = target(all).filter(|at| order.iter().filter(|(_, (p, n))| Sort::of(p) == all[*at].sort && new(all, p, n)).count() == 1).map(|at| all[at].key().to_owned());
    for (_, (path, name)) in order {
        let said = path.to_string_lossy().into_owned();
        let kept = item.kept.iter().find(|k| k.file == said).cloned().unwrap_or_default();
        let key = format!("{}|{said}", item.id);
        let one = Version { key: key.clone(), copy: Some(PathBuf::from(&kept.copy)).filter(|c| !c.as_os_str().is_empty()), file: path.clone(), over: false, number: 1, item: item.id.clone(), asked: words.to_owned(), from: None, created: item.created, size: kept.size, time: kept.time };
        let sort = Sort::of(&path);
        if notes.apart.contains(&key) { all.push(Piece { sort, versions: vec![Version { number: name.number.unwrap_or(1), ..one }], apart: true }); continue; }
        let at = home(all, &path, &name, item).or_else(|| lone.as_ref().and_then(|k| all.iter().position(|p| p.key() == k && p.sort == sort)));
        let Some(at) = at else { all.push(Piece { sort, versions: vec![], apart: false }); let last = all.len() - 1; all[last].put(one, name.number); continue };
        // The same file again is another version only if it is known to have changed.
        match all[at].versions.iter().rposition(|v| v.file == path && !v.over) {
            Some(v) => {
                let before = all[at].versions[v].kept();
                // Erased, and now it is there again: it was made again.
                if notes.gone.iter().any(|g| g.key == all[at].versions[v].key && g.at < item.created) { all[at].put(one, None); }
                else if !kept.file.is_empty() && before.size + kept.size > 0 && before.time > 0.0 && !before.same(&kept) { all[at].put(one, None); }
                // What it was before is not known: it is what there is now.
                else if before.time == 0.0 && !kept.file.is_empty() { let v = &mut all[at].versions[v]; (v.copy, v.size, v.time) = (one.copy, kept.size, kept.time); }
            }
            None => all[at].put(one, name.number),
        }
    }
}
/// The piece a file is of, by its place or by its name.
fn home(all: &[Piece], path: &Path, name: &Name, item: &Item) -> Option<usize> {
    let open = || all.iter().enumerate().filter(|(_, p)| !p.apart);
    if let Some((at, _)) = open().find(|(_, p)| p.versions.iter().any(|v| v.file == path)) { return Some(at); }
    let sort = Sort::of(path);
    let fits = |p: &Piece| {
        let last = p.last();
        let own = Name::of(&last.file);
        p.sort == sort && own.is(name) && (sort != Sort::Document || last.file.extension() == path.extension())
            && (!name.plain || last.file.parent() == path.parent())
            // Two of one answer with the same name are two things, unless they say which version each one is.
            && (last.item != item.id || own.number.zip(name.number).is_some_and(|(a, b)| a != b))
    };
    let near = open().filter(|(_, p)| fits(p)).max_by(|(_, a), (_, b)| (a.last().file.parent() == path.parent()).cmp(&(b.last().file.parent() == path.parent())).then(a.last().created.total_cmp(&b.last().created)));
    near.map(|n| n.0)
}
fn brought(all: &mut [Piece], b: &Back) {
    let Some(piece) = all.iter_mut().find(|p| p.versions.iter().any(|v| v.key == b.of)) else { return };
    let file = PathBuf::from(&b.kept.file);
    piece.put(Version { key: format!("{}|{}", b.id, b.kept.file), copy: Some(PathBuf::from(&b.kept.copy)).filter(|c| !c.as_os_str().is_empty()), file, over: false, number: 0, item: String::new(), asked: String::new(), from: Some(b.number), created: b.created, size: b.kept.size, time: b.kept.time }, None);
}

/// The largest file a copy is kept of. On the disk of a Mac a copy takes nothing until one of the two changes.
const LARGE: u64 = if cfg!(target_os = "macos") { 1 << 30 } else { 48 << 20 };
/// How a file is now, without its copy.
pub(crate) fn now(file: &Path) -> Option<Kept> {
    let about = std::fs::metadata(file).ok().filter(|m| m.is_file())?;
    let time = about.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64();
    Some(Kept { file: file.to_string_lossy().into_owned(), copy: String::new(), size: about.len(), time })
}
/// The same, with a copy in that folder. `before` are the ones there already are: what did not change is not copied again.
pub(crate) fn keep(file: &Path, folder: &Path, before: &[&Kept], light: bool) -> Option<Kept> {
    let mut kept = now(file)?;
    if let Some(old) = before.iter().rev().find(|k| k.file == kept.file && k.same(&kept) && Path::new(&k.copy).is_file()) { kept.copy = old.copy.clone(); return Some(kept); }
    if kept.size > if light { LARGE } else { 48 << 20 } { return Some(kept); }
    let to = folder.join(crate::model::id()).join(file.file_name()?);
    if std::fs::create_dir_all(to.parent()?).and_then(|_| std::fs::copy(file, &to)).is_ok() { kept.copy = to.to_string_lossy().into_owned(); }
    else { let _ = std::fs::remove_dir_all(to.parent()?); }
    Some(kept)
}
/// The files an answer leaves, for a copy of each.
pub(crate) fn left(item: &Item, items: &[Item]) -> Vec<String> {
    let mut all = produced(item);
    let known: HashSet<&str> = items.iter().flat_map(|i| i.kept.iter().map(|k| k.file.as_str())).collect();
    for f in edited(item) { if known.contains(f.as_str()) && !all.contains(&f) { all.push(f); } }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    fn turn(n: u32, says: &str, with: &[&str], files: &[&str]) -> [Item; 2] {
        let own = Item { created: n as f64 * 10.0, files: with.iter().map(|f| f.to_string()).collect(), ..Item::mine(says) };
        let kept = files.iter().map(|f| Kept { file: f.to_string(), copy: format!("/c/{n}/{}", f.rsplit('/').next().unwrap()), size: 1, time: n as f64 }).collect();
        [own, Item { id: format!("a{n}"), created: n as f64 * 10.0 + 5.0, files: files.iter().map(|f| f.to_string()).collect(), kept, ..Item::note("Listo", false) }]
    }
    fn told(all: &[Piece]) -> Vec<String> { all.iter().map(|p| format!("{:?} {} {}", p.sort, p.name(), p.versions.iter().map(|v| v.number.to_string()).collect::<Vec<_>>().join(","))).collect() }

    #[test]
    fn a_name_says_what_it_is_and_which_version() {
        for (file, base, number) in [("lanzamiento-v2.mp4", "lanzamiento", Some(2)), ("Portada V3.png", "Portada", Some(3)), ("anuncio_v1_claro.mp4", "anuncio_claro", Some(1)), ("foto (2).jpg", "foto", Some(2)),
            ("foto-editada.jpg", "foto", None), ("salidas/2026-12-27/1430-anuncio.mp4", "anuncio", None), ("2026-12-27 1430-anuncio.mp4", "anuncio", None), ("2025-informe.pdf", "2025-informe", None), ("vista-10.png", "vista-10", None), ("versión 4.pdf", "", Some(4)), ("mov8.mp4", "mov8", None)] {
            let n = Name::of(Path::new(file));
            assert_eq!((n.base.as_str(), n.number), (base, number), "{file}");
        }
    }
    #[test]
    fn what_is_asked_again_goes_up_a_version() {
        let mut items = vec![];
        items.extend(turn(1, "Haz el vídeo y la portada", &[], &["/p/lanzamiento.mp4", "/p/portada.png"]));
        items.extend(turn(2, "Más largo", &[], &["/p/lanzamiento-v2.mp4"]));
        // Another day and another folder, and the same picture written over.
        items.extend(turn(3, "De noche", &[], &["/p/salidas/2026-12-29/0910-lanzamiento.mp4", "/p/portada.png"]));
        let all = pieces(&items, &Notes::default());
        assert_eq!(told(&all), ["Video lanzamiento 1,2,3", "Image portada 1,2"]);
        let cover = &all[1].versions;
        assert_eq!((cover[0].over, cover[1].over), (true, false));
        assert_eq!((cover[0].place(), cover[1].asked.as_str(), cover[1].item.as_str()), (Path::new("/c/1/portada.png"), "De noche", "a3"));
        // Shown again as it was, it is the same one.
        let mut again = turn(4, "Enséñamela", &[], &["/p/portada.png"]);
        again[1].kept[0].time = 3.0;
        items.extend(again);
        assert_eq!(told(&pieces(&items, &Notes::default()))[1], "Image portada 1,2");
    }
    #[test]
    fn the_one_it_was_asked_about_gets_the_answer_whatever_its_name() {
        let mut items: Vec<Item> = turn(1, "Una portada", &[], &["/p/portada.png", "/p/fondo.png"]).into();
        items.extend(turn(2, "De noche", &["/c/1/portada.png"], &["/p/luciernagas.png"]));
        let all = pieces(&items, &Notes::default());
        assert_eq!(told(&all), ["Image luciernagas 1,2", "Image fondo 1"]);
        // Several at once are not told apart, and with nothing asked about each is its own.
        items.extend(turn(3, "Dame opciones", &["/p/fondo.png"], &["/p/uno.png", "/p/dos.png"]));
        items.extend(turn(4, "Otra cosa", &[], &["/p/tres.png"]));
        assert_eq!(pieces(&items, &Notes::default()).len(), 5);
    }
    #[test]
    fn what_only_shares_its_name_is_not_a_version() {
        let mut items: Vec<Item> = turn(1, "", &[], &["/p/a/index.html", "/p/b/index.html", "/p/es/portada.png", "/p/en/portada.png", "/p/guia.md", "/p/guia.pdf"]).into();
        items.extend(turn(2, "", &[], &["/p/c/index.html", "/p/en/portada.png"]));
        let all = pieces(&items, &Notes::default());
        assert_eq!(all.len(), 7);
        let cover = all.iter().find(|p| p.versions.len() == 2).unwrap();
        assert_eq!(cover.last().file, Path::new("/p/en/portada.png"));
        // Two that say which one they are, handed over together.
        assert_eq!(told(&pieces(&turn(1, "", &[], &["/p/x-v2.mp4", "/p/x-v1.mp4"]), &Notes::default())), ["Video x 1,2"]);
    }
    #[test]
    fn one_goes_apart_and_one_comes_back() {
        let mut items: Vec<Item> = turn(1, "", &[], &["/p/x.mp4"]).into();
        items.extend(turn(2, "Más corto", &[], &["/p/x-v2.mp4"]));
        let back = Back { id: "b".into(), of: "a1|/p/x.mp4".into(), number: 1, kept: Kept { file: "/p/x-v3.mp4".into(), ..Default::default() }, created: 27.0 };
        let mut notes = Notes { back: vec![back], ..Default::default() };
        items.extend(turn(3, "Con música", &[], &["/p/x-v4.mp4"]));
        let all = pieces(&items, &notes);
        assert_eq!(told(&all), ["Video x 1,2,3,4"]);
        assert_eq!((all[0].versions[2].from, all[0].versions[3].from), (Some(1), None));
        notes.apart.push("a2|/p/x-v2.mp4".into());
        assert_eq!(told(&pieces(&items, &notes)), ["Video x 1,2,4", "Video x-v2 2"]);
    }
    #[test]
    fn a_copy_is_made_once_and_only_of_what_changed() {
        let folder = std::env::temp_dir().join(format!("bruh-versions-{}", crate::model::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("a.png");
        std::fs::write(&file, "uno").unwrap();
        let first = keep(&file, &folder.join("c"), &[], true).unwrap();
        assert_eq!(keep(&file, &folder.join("c"), &[&first], true).unwrap(), first);
        std::fs::write(&file, "otro").unwrap();
        let second = keep(&file, &folder.join("c"), &[&first], true).unwrap();
        assert_ne!(first.copy, second.copy);
        assert_eq!((std::fs::read_to_string(&first.copy).unwrap(), std::fs::read_to_string(&second.copy).unwrap()), ("uno".into(), "otro".into()));
        assert!(keep(&folder.join("no.png"), &folder, &[], true).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
