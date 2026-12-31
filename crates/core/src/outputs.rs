//! What a conversation produced, to look at beside it (`Outputs.swift`, `Sheet.swift`). Which of it is the same thing made again
//! is told in `versions`.
use crate::model::{Changed, Changes, Item, Kind, Step};
use std::{io::Read, path::{Path, PathBuf}};

/// Files that are a result by themselves, and not one more piece of the code.
const PAPERS: &[&str] = &["md", "markdown", "txt", "rtf", "pdf", "html", "htm", "csv", "tsv", "doc", "docx", "odt", "xls", "xlsx", "ods", "ppt", "pptx", "odp", "key", "pages", "numbers", "epub", "svg", "ics", "mid", "midi"];
const SHOWN: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "heic", "heif", "svg", "ico",
    "mp3", "m4a", "wav", "aac", "flac", "aif", "aiff", "caf", "ogg", "opus", "wma", "mp4", "mov", "m4v", "avi", "mkv", "webm", "mpg", "mpeg", "wmv"];

fn end(path: &Path) -> String { path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
/// A picture, a sound or a video: the conversation shows it itself.
pub fn in_chat(path: &Path) -> bool { SHOWN.contains(&end(path).as_str()) }
pub fn is_result(path: &Path) -> bool {
    path.file_name().is_some_and(|n| !n.to_string_lossy().starts_with('.')) && (PAPERS.contains(&end(path).as_str()) || in_chat(path))
}

/// How long after a file was born, or before, its step may be heard of.
const LAG: f64 = 1.0;
/// Whether a text names that file, or that folder. What it says of the folders before the name has to agree: two
/// conversations may both have a `01.png`.
fn names(text: &str, path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return false };
    text.match_indices(name).any(|(at, _)| {
        let mut after = text[at + name.len()..].chars();
        let goes_on = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
        if match after.next() { Some('.') => after.next().is_some_and(goes_on), Some(c) => goes_on(c), None => false } { return false; }
        let before = &text[..at];
        match before.chars().next_back() {
            Some('/' | '\\') => within(&before[..before.len() - 1], path),
            Some(c) => !goes_on(c) && c != '.',
            None => true,
        }
    })
}
/// Whether the folders a text ends with are the ones that hold the file, as far as they can be told.
fn within(text: &str, path: &Path) -> bool {
    let start = text.rfind(|c: char| c.is_whitespace() || "\"'`()[]{}<>=,;|:".contains(c)).map_or(0, |i| i + text[i..].chars().next().map_or(1, char::len_utf8));
    let mut real = path.parent().into_iter().flat_map(Path::components).rev().filter_map(|c| match c { std::path::Component::Normal(n) => n.to_str(), _ => None });
    let mut told = text[start..].split(['/', '\\']).rev().peekable();
    while let Some(one) = told.next() {
        // From a variable, a pattern or the way up on, nothing more can be told.
        if matches!(one, "" | "." | ".." | "~") || one.contains(['$', '*', '%', '?']) { return true; }
        let Some(folder) = real.next() else { return true };
        // The first one may be the end of a name with spaces.
        if folder != one { return told.peek().is_none() && folder.strip_suffix(one).is_some_and(|rest| rest.ends_with(' ')); }
    }
    true
}
fn told(step: &Step, path: &Path) -> bool { names(&step.detail, path) || names(&step.title, path) }
/// A step that puts something in that folder. Only going into it says nothing of what it does there.
fn into(step: &Step, folder: &Path) -> bool {
    step.detail.split(['&', ';', '\n']).any(|part| !part.trim_start().starts_with("cd ") && names(part, folder))
}
/// Whether a file that was not in the folder before the turn came out of it. It has to be born while one of its steps could
/// make it and be named by it: a list of the folder also names what others made, but only once it was there.
fn made(path: &Path, root: &Path, born: f64, steps: &[Step], said: &str, since: f64) -> bool {
    let acts = || steps.iter().filter(|s| s.makes());
    // Older than the turn: it was brought from another place, and who brought it names it, there or here.
    if born < since - LAG { return path.file_name().is_some_and(|n| acts().any(|s| told(s, Path::new(n)))); }
    let during = |s: &Step| s.began > 0.0 && s.began - LAG <= born && (s.ended == 0.0 || born <= s.ended + LAG);
    acts().any(|s| s.began > 0.0 && (s.began - LAG <= born && told(s, path) || s.began <= born && names(&s.output, path)))
        || acts().any(during) && (names(said, path) || steps.iter().any(|s| told(s, path)))
        || path.parent().filter(|p| *p != root).is_some_and(|p| acts().any(|s| during(s) && into(s, p)))
}
/// Which of the new files are of the turn with those steps, when others were working in the same folder. It reads the disk.
pub(crate) fn own(root: &Path, files: &[Changed], steps: &[Step], said: &str, since: f64) -> Vec<String> {
    files.iter().filter(|f| f.kind == "A").filter(|f| {
        let path = root.join(&f.path);
        is_result(&path) && std::fs::metadata(&path).and_then(|m| m.created().or_else(|_| m.modified())).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .is_some_and(|t| made(&path, root, t.as_secs_f64(), steps, said, since))
    }).map(|f| f.path.clone()).collect()
}

/// The programs that only look at the files they are given.
const LOOKS: &[&str] = &["cat", "bat", "nl", "head", "tail", "less", "more", "wc", "ls", "stat", "file", "find", "fd", "rg", "grep", "egrep", "diff", "cmp", "tree", "open", "qlmanage", "echo"];
/// The same, of what is said to git.
const GIT_LOOKS: &[&str] = &["diff", "show", "log", "status", "blame", "grep", "ls-files"];
/// Whether a command names that file in a part of it that may write: `cat a.rs` only looks, and `cat > a.rs` does not.
fn command_writes(command: &str, path: &Path) -> bool {
    // Codex gives it inside of the shell that runs it.
    let inner = command.split_once("sh -lc ").or_else(|| command.split_once("sh -c ")).map_or(command, |c| c.1.trim_start_matches(['"', '\'']));
    let quiet = inner.replace("2>&1", "").replace("2>/dev/null", "").replace(">/dev/null", "").replace("> /dev/null", "");
    quiet.split(['&', ';', '|', '\n']).filter(|part| names(part, path)).any(|part| {
        if part.contains('>') { return true; }
        let mut words = part.split_whitespace();
        let program = words.next().map_or("", |w| w.rsplit('/').next().unwrap_or(w));
        match program {
            "cd" => false,
            "sed" => words.any(|w| w.starts_with("-i") || w == "--in-place"),
            "git" => !words.any(|w| GIT_LOOKS.contains(&w)),
            _ => !LOOKS.contains(&program),
        }
    })
}
/// Whether that step changed that file, as far as it says.
fn wrote(step: &Step, path: &Path) -> bool {
    if step.failed && step.kind == Kind::Edit { return false; }
    // While the turn is at hand, its code says the whole path of each file.
    if let Some(code) = step.code.as_ref().filter(|c| c.changes()) && std::iter::once(&**code).chain(&code.also).any(|c| names(&c.path, path)) { return true; }
    match step.kind {
        // What is kept of an edit may be its lines, and they name files that it did not touch.
        Kind::Edit => names(&step.title, path) && (step.detail.contains('\n') || !step.detail.starts_with('/') || names(&step.detail, path)),
        Kind::Command => command_writes(&step.detail, path),
        _ => false,
    }
}
/// What changed in the folder, with only what the turn of an agent touched. Two pictures of a folder also tell what others did
/// there meanwhile, in Bruh or out of it: one that reads the mail in the folder of a project would sign the code of whoever
/// was writing it. Nothing when none of it is its own.
pub(crate) fn own_only(mut c: Changes, steps: &[Step], said: &str) -> Option<Changes> {
    let shared = c.mixed || c.made.is_some();
    let folder = PathBuf::from(&c.folder);
    let made = c.made.take();
    c.files.retain(|f| {
        let path = folder.join(&f.path);
        steps.iter().any(|s| wrote(s, &path)) || made.as_ref().is_some_and(|m| m.contains(&f.path)) || is_result(&path) && (!shared || names(said, &path))
    });
    // The two pictures still hold the work of the others: taking them back would take it too.
    (c.made, c.mixed, c.own) = (made, shared, true);
    (!c.files.is_empty()).then_some(c)
}
/// The answers of an agent saved before `Changes::own` was kept, left with what is theirs.
pub(crate) fn settle(items: &mut [Item]) {
    for n in 0..items.len() {
        if !items[n].changes.as_ref().is_some_and(|c| !c.own && !c.undone && c.back.is_empty()) { continue; }
        // Cut by something added, what it did before is in a message apart.
        let since = items[n].created - items[n].seconds - LAG;
        let turn = || items[..n].iter().filter(|i| i.part && i.created >= since).chain([&items[n]]);
        let steps: Vec<Step> = turn().flat_map(|i| i.steps.iter().chain(i.helpers.iter().flat_map(|h| &h.steps))).cloned().collect();
        let said = turn().map(|i| i.text.as_str()).collect::<Vec<_>>().join("\n");
        items[n].changes = items[n].changes.take().and_then(|c| own_only(c, &steps, &said));
    }
}

const FILMS: &[&str] = &["mp4", "mov", "m4v", "avi", "mkv", "webm", "mpg", "mpeg", "wmv"];
/// How many of the pictures and sounds that nobody handed over go with an answer.
const LOOSE: usize = 40;
fn film(path: &str) -> bool { FILMS.contains(&end(Path::new(path)).as_str()) }
/// One picture of a sequence, by the name renderers give it: `0001.png`, `f1924.png`, `frame-00012.webp`.
fn frame(path: &str) -> bool {
    let path = Path::new(path);
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()).map(str::to_lowercase) else { return false };
    let word = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    in_chat(path) && stem.len() - word.len() >= 3 && matches!(word.trim_end_matches(['-', '_', ' ', '.']), "" | "f" | "fr" | "frame" | "frames" | "fotograma" | "element")
}
/// A film is seen finished, not in pieces. When nobody handed one over, the last one it made speaks for all that went into it:
/// the clips, the frames and the sounds. When it was handed over, its frames stay out. Every file is still in its folder and
/// among the changes. Rendering leaves thousands of them, and each one shown would be a picture in memory.
fn finished(handed: &[String], made: &mut Vec<String>) {
    let seen = |f: &String| in_chat(Path::new(f));
    if !handed.iter().any(seen) && made.iter().any(|f| film(f)) {
        let when = |f: &str| std::fs::metadata(f).and_then(|m| m.modified()).ok();
        let last = made.iter().filter(|f| film(f)).max_by_key(|f| when(f)).cloned();
        made.retain(|f| !seen(f) || Some(f) == last.as_ref());
    }
    let mut left = LOOSE;
    made.retain(|f| !seen(f) || { let fits = left > 0; left -= fits as usize; fits });
}

/// The files to show with an answer: the ones it hands over and the documents it made in the project. The code it wrote
/// is among its changes, and so is what others made there meanwhile.
pub fn produced(item: &Item) -> Vec<String> {
    if item.mine { return vec![]; }
    let mut all: Vec<String> = item.files.clone();
    if let Some(c) = item.changes.as_ref().filter(|c| !c.undone) {
        // An answer from before it was kept whose they are goes by what it names itself.
        let ours = |f: &Changed, p: &Path| match &c.made { Some(made) => made.contains(&f.path), None => !c.mixed || names(&item.text, p) || item.steps.iter().any(|s| s.makes() && told(s, p)) };
        let mut made: Vec<String> = c.files.iter().filter(|f| f.kind == "A" && !c.back.contains(&f.path)).map(|f| (f, Path::new(&c.folder).join(&f.path)))
            .filter(|(f, p)| is_result(p) && ours(f, p)).map(|(_, p)| p.to_string_lossy().into_owned()).collect();
        finished(&item.files, &mut made);
        all.extend(made);
    }
    if item.files.iter().any(|f| film(f)) { all.retain(|f| !frame(f)); }
    let mut seen = std::collections::HashSet::new();
    all.retain(|f| seen.insert(f.clone()));
    all
}

/// The results that were there and it wrote over. Only what it names, when others were working in the same folder.
pub(crate) fn edited(item: &Item) -> Vec<String> {
    let Some(c) = item.changes.as_ref().filter(|c| !item.mine && !c.undone) else { return vec![] };
    let shared = c.mixed || c.made.is_some();
    c.files.iter().filter(|f| f.kind == "M" && !c.back.contains(&f.path)).map(|f| Path::new(&c.folder).join(&f.path))
        .filter(|p| is_result(p) && (!shared || names(&item.text, p) || item.steps.iter().any(|s| s.makes() && told(s, p)))).map(|p| p.to_string_lossy().into_owned()).collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Output { File(PathBuf), Changes(String) }
/// The newest first, and each file once.
pub fn all(items: &[Item]) -> Vec<Output> {
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    let mut add = |o: Output| if seen.insert(o.clone()) { out.push(o) };
    for item in items.iter().rev().filter(|i| !i.mine) {
        for f in produced(item) { add(Output::File(f.into())); }
        if item.changes.as_ref().is_some_and(|c| c.files.iter().any(|f| f.kind == "D" || !in_chat(Path::new(&f.path)))) { add(Output::Changes(item.id.clone())); }
    }
    out
}

/// The most rows of a sheet that are drawn.
pub const ROWS: usize = 2000;
pub fn is_sheet(path: &Path) -> bool { ["csv", "tsv"].contains(&end(path).as_str()) }
/// Rows of values, cut by the mark the first line has most of. `true`: the file goes on.
pub fn sheet(raw: &str) -> (Vec<Vec<String>>, bool) {
    let text = raw.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.trim_matches('\u{feff}');
    let first = text.split('\n').next().unwrap_or("");
    let mark = [',', ';', '\t'].into_iter().rev().max_by_key(|m| first.matches(*m).count()).unwrap_or(',');
    let (mut rows, mut row, mut cell, mut inside, mut closed) = (vec![], Vec::<String>::new(), String::new(), false, false);
    for c in text.chars() {
        if inside { if c == '"' { inside = false; closed = true; } else { cell.push(c); } }
        // Two quotes together are one that belongs to the text.
        else if c == '"' && closed { cell.push(c); inside = true; closed = false; }
        else if c == '"' && cell.is_empty() { inside = true; }
        else if c == mark { row.push(std::mem::take(&mut cell)); closed = false; }
        else if c == '\n' {
            row.push(std::mem::take(&mut cell)); closed = false;
            if row.len() > 1 || !row[0].is_empty() { rows.push(std::mem::take(&mut row)); } else { row.clear(); }
            if rows.len() == ROWS { return (rows, true); }
        } else { cell.push(c); }
    }
    row.push(cell);
    if row.len() > 1 || !row[0].is_empty() { rows.push(row); }
    (rows, false)
}
/// Reads the first rows of a file, off the thread of the window.
pub fn read_sheet(path: &Path) -> (Vec<Vec<String>>, bool) {
    const MOST: u64 = 2_000_000;
    let mut data = vec![];
    let Ok(file) = std::fs::File::open(path) else { return (vec![], false) };
    if file.take(MOST).read_to_end(&mut data).is_err() { return (vec![], false); }
    let cut = data.len() as u64 == MOST;
    let text = match String::from_utf8(data) {
        Ok(text) => text,
        // Excel still writes sheets that are not UTF-8. A cut in the middle of a letter does not make it one of those.
        Err(e) if !cut => e.into_bytes().into_iter().map(latin).collect(),
        Err(e) => String::from_utf8_lossy(&e.into_bytes()).into_owned(),
    };
    let (rows, more) = sheet(&text);
    (rows, more || cut)
}
/// A letter of Windows-1252.
fn latin(byte: u8) -> char {
    const HIGH: [char; 32] = ['€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ'];
    if (0x80..0xa0).contains(&byte) { HIGH[byte as usize - 0x80] } else { byte as char }
}
/// As wide as its longest value, within reason.
pub fn widths(rows: &[Vec<String>]) -> Vec<f32> {
    (0..rows.iter().map(Vec::len).max().unwrap_or(0))
        .map(|i| (rows.iter().take(300).map(|r| r.get(i).map_or(0, |c| c.chars().count())).max().unwrap_or(0) as f32 * 7.6 + 26.0).clamp(44.0, 260.0))
        .collect()
}
/// A figure goes to the right of its column.
pub fn number(text: &str) -> bool { text.chars().any(char::is_numeric) && text.chars().all(|c| c.is_numeric() || ".,-+%$€ ".contains(c)) }

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(files: &[(&str, &str)]) -> Item {
        let files = files.iter().map(|(path, kind)| Changed { path: (*path).into(), kind: (*kind).into(), ..Default::default() }).collect();
        Item { changes: Some(Changes { folder: "/p".into(), files, ..Default::default() }), ..Item::note("", false) }
    }
    #[test]
    fn pictures_are_results_and_not_changes() {
        let item = answer(&[("a.png", "A"), ("img/b.jpg", "A")]);
        assert_eq!(all(std::slice::from_ref(&item)), ["a.png", "img/b.jpg"].map(|f| Output::File(Path::new("/p").join(f))));
    }
    #[test]
    fn documents_are_listed_newest_first_and_code_stays_in_its_changes() {
        let first = answer(&[("informe.md", "A"), ("main.rs", "M")]);
        let second = answer(&[("cifras.csv", "A"), ("foto.png", "A"), (".env", "A"), ("lib.rs", "A")]);
        let found = all(&[first.clone(), Item::mine("y ahora"), second.clone()]);
        assert_eq!(found, vec![Output::File(Path::new("/p").join("cifras.csv")), Output::File(Path::new("/p").join("foto.png")), Output::Changes(second.id.clone()), Output::File(Path::new("/p").join("informe.md")), Output::Changes(first.id.clone())]);
    }
    fn step(kind: Kind, tool: &str, detail: &str, output: &str, began: f64, ended: f64) -> Step { Step { kind, tool: tool.into(), detail: detail.into(), output: output.into(), began, ended, ..Step::default() } }
    #[test]
    fn a_name_counts_only_with_its_own_folders() {
        let at = Path::new("/Users/yo/Mis cosas/web/tomas/01.png");
        for yes in ["ffmpeg -i a.mov tomas/01.png", "01.png", "«01.png».", "--out=web/tomas/01.png", "$DIR/01.png", "../tomas/01.png", "/Users/yo/Mis cosas/web/tomas/01.png", "(./01.png)", "file:///Users/yo/Mis%20cosas/web/tomas/01.png"] { assert!(names(yes, at), "{yes}"); }
        for no in ["otras/01.png", "/tmp/tomas/01.png", "101.png", "01.png.bak", "01.pngx", "a-01.png", "nada"] { assert!(!names(no, at), "{no}"); }
    }
    #[test]
    fn a_new_file_is_of_the_turn_that_made_it() {
        let root = Path::new("/p");
        let is = |path: &str, born: f64, steps: &[Step], said: &str| made(&root.join(path), root, born, steps, said, 100.0);
        let shell = |detail: &str, output: &str, began: f64, ended: f64| step(Kind::Command, "bash", detail, output, began, ended);
        assert!(is("a.png", 111.0, &[shell("sips x --out a.png", "", 110.0, 112.0)], ""));
        assert!(is("a.png", 111.0, &[shell("python3 haz.py", "guardado en a.png", 110.0, 112.0)], ""));
        // A script that says nothing, and then it looks at what came out or tells it.
        let quiet = shell("python3 haz.py", "", 110.0, 112.0);
        assert!(!is("a.png", 111.0, std::slice::from_ref(&quiet), ""));
        assert!(is("a.png", 111.0, std::slice::from_ref(&quiet), "Listo: `a.png`"));
        assert!(is("a.png", 111.0, &[quiet.clone(), step(Kind::Tool, "read", "/p/a.png", "", 113.0, 114.0)], ""));
        assert!(is("tomas/a.png", 111.0, &[shell("python3 haz.py --out tomas", "", 110.0, 112.0)], ""));
        // What another made is seen in a list, looked at or told, and it is still of the other.
        assert!(!is("b.png", 105.0, &[shell("git status", "?? b.png", 110.0, 112.0), step(Kind::Tool, "read", "/p/b.png", "", 113.0, 114.0)], "b.png es de otra conversación"));
        assert!(!is("tomas/b.png", 111.0, &[shell("cd tomas && cargo test", "", 110.0, 200.0)], ""));
        assert!(!is("tomas/01.png", 111.0, &[shell("magick x otras/01.png", "", 110.0, 112.0)], ""));
        // Brought from another place, it keeps the day it was born.
        assert!(is("c.png", 5.0, &[shell("mv ~/Downloads/c.png .", "", 110.0, 112.0)], "") && !is("c.png", 5.0, &[quiet], ""));
    }
    #[test]
    fn with_others_at_work_only_its_own_is_handed_over() {
        let mut item = answer(&[("mia.png", "A"), ("suya.wav", "A"), ("suyo.md", "A")]);
        let paths = |item: &Item| produced(item);
        item.changes.as_mut().unwrap().made = Some(vec!["mia.png".into()]);
        assert_eq!(paths(&item), [Path::new("/p").join("mia.png").to_string_lossy()]);
        assert_eq!(all(std::slice::from_ref(&item)), vec![Output::File(Path::new("/p").join("mia.png")), Output::Changes(item.id.clone())], "every change is still there");
        item.files = vec!["/p/suya.wav".into()];
        assert_eq!(paths(&item).len(), 2, "what it hands over is always shown");
        // An answer saved before: by what it says.
        (item.files, item.text) = (vec![], "Aquí está `mia.png`.".into());
        let c = item.changes.as_mut().unwrap();
        (c.made, c.mixed) = (None, true);
        assert_eq!(paths(&item).len(), 1);
        item.changes.as_mut().unwrap().mixed = false;
        assert_eq!(paths(&item).len(), 3);
    }
    #[test]
    fn an_agent_signs_only_the_code_it_touched() {
        let changes = || answer(&[("src/a.rs", "M"), ("src/b.rs", "M"), ("gastos.csv", "A")]).changes.unwrap();
        let edit = |title: &str, detail: &str| Step { title: title.into(), ..step(Kind::Edit, "edit", detail, "", 1.0, 2.0) };
        let shell = |detail: &str| step(Kind::Command, "bash", detail, "", 1.0, 2.0);
        let left = |c: Changes, steps: &[Step], said: &str| own_only(c, steps, said).map(|c| c.files.into_iter().map(|f| f.path).collect::<Vec<_>>()).unwrap_or_default();
        // One that reads the mail while a conversation writes code there.
        let shared = || Changes { made: Some(vec![]), ..changes() };
        let mail = [step(Kind::Tool, "use_connector", "gmail", "", 1.0, 2.0), shell("~/.local/bin/ask guide"), edit("Editó gastos.html", "/tmp/gastos.html")];
        assert_eq!(own_only(shared(), &mail, "Gastaste S/ 54.50"), None);
        // Nobody of Bruh was there, but the user was, with another editor. What it made is still handed over.
        assert_eq!(left(changes(), &mail, ""), ["gastos.csv"]);
        // Looking at a file is not changing it.
        for look in ["cat src/a.rs", "sed -n 1,40p src/a.rs 2>&1 | head", "cd src && rg -n hola a.rs", "git diff -- src/a.rs", "/bin/zsh -lc \"sed -n '1,9p' src/a.rs\""] { assert!(left(shared(), &[shell(look)], "").is_empty(), "{look}"); }
        for write in ["sed -i '' s/a/b/ src/a.rs", "cat > src/a.rs <<E\nx\nE", "python3 - <<E\nopen('src/a.rs','w')\nE", "git checkout src/a.rs", "rustfmt src/a.rs"] { assert_eq!(left(shared(), &[shell(write)], ""), ["src/a.rs"], "{write}"); }
        assert_eq!(left(shared(), &[edit("Editó a.rs", "- mod x;\n+ // b.rs")], ""), ["src/a.rs"]);
        assert!(left(shared(), &[edit("Editó a.rs", "/otro/sitio/a.rs")], "").is_empty());
        // With others there it is never taken back whole; alone, it can be.
        let one = [edit("Editó a.rs", "")];
        assert!(own_only(shared(), &one, "").unwrap().mixed && !own_only(changes(), &one, "").unwrap().mixed);
    }
    #[test]
    fn what_was_saved_before_is_left_with_what_is_its_own() {
        let edit = Step { title: "Editó a.rs".into(), ..step(Kind::Edit, "edit", "", "", 1.0, 2.0) };
        let at = |created: f64, item: Item| Item { created, seconds: 50.0, ..item };
        let part = Item { part: true, steps: vec![edit.clone()], ..Item::note("", false) };
        let mut items = vec![at(100.0, answer(&[("a.rs", "M")])), at(200.0, part), at(210.0, answer(&[("a.rs", "M"), ("b.rs", "M")]))];
        settle(&mut items);
        assert_eq!(items[0].changes, None);
        assert_eq!(items[2].changes.as_ref().unwrap().files.len(), 1, "its first half edited it");
        // What was already sorted out is not looked at again: the code it was sorted with is no longer kept.
        let was = Changes { own: true, ..answer(&[("c.rs", "M")]).changes.unwrap() };
        let mut again = vec![Item { changes: Some(was.clone()), ..Item::note("", false) }];
        settle(&mut again);
        assert_eq!(again[0].changes, Some(was));
    }
    #[test]
    fn a_film_is_shown_finished_and_not_in_pieces() {
        let folder = std::env::temp_dir().join(format!("bruh-film-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let at = |f: &str| folder.join(f).to_string_lossy().into_owned();
        // The last one rendered is the finished one, wherever it comes in the list.
        for (n, f) in ["escena.mp4", "zona.mp4", "final.mp4"].iter().enumerate() {
            std::fs::File::create(folder.join(f)).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000 + n as u64)).unwrap();
        }
        let frames: Vec<String> = (0..26_000).map(|n| format!("out/element-{n:05}.webp")).collect();
        let mut files: Vec<(&str, &str)> = frames.iter().map(|f| (f.as_str(), "A")).collect();
        files.extend([("final.mp4", "A"), ("escena.mp4", "A"), ("guion.md", "A"), ("voz.wav", "A"), ("zona.mp4", "A")]);
        let mut item = answer(&files);
        item.changes.as_mut().unwrap().folder = folder.to_string_lossy().into_owned();
        assert_eq!(produced(&item), [at("final.mp4"), at("guion.md")]);
        // Two handed over on purpose are both seen, with the picture beside them. Not the frames they were checked with.
        item.files = ["/v/antes.mp4", "/v/f1924.png", "/v/despues.mp4", "/v/portada.jpg", "/v/0001.png"].map(String::from).to_vec();
        let shown = produced(&item);
        assert_eq!(shown[..3], ["/v/antes.mp4", "/v/despues.mp4", "/v/portada.jpg"]);
        assert!(shown.len() < 50 && !shown.iter().any(|f| frame(f)));
        // With no film, pictures are what was asked for, up to a point.
        assert_eq!(produced(&answer(&files[..500])).len(), LOOSE);
        assert!(!frame("/v/01.png") && !frame("/v/Opus-V2.jpg") && !frame("/v/v3-101.png") && !frame("/v/frame.rs"));
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn what_was_undone_is_not_handed_over() {
        let mut item = answer(&[("informe.md", "A")]);
        item.changes.as_mut().unwrap().undone = true;
        assert!(produced(&item).is_empty());
    }
    #[test]
    fn a_sheet_is_cut_by_its_own_mark() {
        let (rows, more) = sheet("\u{feff}a;b;c\r\n1;\"dos; y medio\";\"di \"\"eso\"\"\"\r\n\r\n3,5;;\r\n");
        assert_eq!(rows, vec![vec!["a", "b", "c"], vec!["1", "dos; y medio", "di \"eso\""], vec!["3,5", "", ""]]);
        assert!(!more && number("-1.250,5 €") && !number("v2") && !number("—"));
        assert_eq!(sheet("x\ty\n1\t2").0[1], vec!["1", "2"]);
        assert!((widths(&rows)[0] - 48.8).abs() < 0.01 && widths(&[vec!["a".into()]])[0] == 44.0);
        assert!(sheet(&"a,b\n".repeat(ROWS + 5)).1);
    }
}
