//! What changed, read for the two columns of the review, the notes made on it and what the project's own git has not
//! committed yet (`Review.swift`, `Repo.swift`). Nothing here writes to the project.
use crate::{Done, cloud, model::Changed, process, snapshot::Album};
use std::{collections::{HashMap, HashSet}, path::Path};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Same, Added, Removed, Gap }
#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub kind: Kind, pub old: Option<u32>, pub new: Option<u32>,
    pub text: String,
    /// What is drawn: tabs as spaces, and endless lines cut.
    pub shown: String,
    /// The piece that changed inside the line, in bytes of `shown`.
    pub mark: Option<(usize, usize)>,
}
/// Old on the left and new on the right. A gap is the same line on both.
#[derive(Clone, PartialEq, Debug)]
pub struct Pair { pub left: Option<Line>, pub right: Option<Line> }
impl Pair {
    pub fn gap(&self) -> bool { self.left.as_ref().is_some_and(|l| l.kind == Kind::Gap) }
}

pub fn shown(text: &str) -> String {
    let text = text.replace('\t', "    ");
    if text.len() > 1500 && text.chars().count() > 1500 { text.chars().take(1500).chain(['…']).collect() } else { text }
}
/// The numbers where each side of a piece starts and the words git puts after them.
fn head(row: &str) -> Option<(u32, u32, &str)> {
    let rest = row.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(" +")?;
    let (new, rest) = rest.split_once(" @@")?;
    let first = |s: &str| s.split(',').next().and_then(|n| n.parse::<u32>().ok());
    Some((first(old)?, first(new)?, rest.strip_prefix(' ').unwrap_or(rest)))
}
pub fn lines(text: &str) -> Vec<Line> {
    let line = |kind, old, new, text: &str| Line { kind, old, new, text: text.to_owned(), shown: shown(text), mark: None };
    let (mut rows, mut old, mut new) = (Vec::<Line>::new(), 0u32, 0u32);
    for row in text.split('\n') {
        let row = row.strip_suffix('\r').unwrap_or(row);
        if let Some((a, b, words)) = head(row) {
            (old, new) = (a, b);
            rows.push(line(Kind::Gap, Some(a), Some(b), words));
            continue;
        }
        let Some(sign) = row.chars().next() else { continue };
        if rows.is_empty() || sign == '\\' { continue; }
        let body = &row[sign.len_utf8()..];
        match sign {
            '+' => { rows.push(line(Kind::Added, None, Some(new), body)); new += 1; }
            '-' => { rows.push(line(Kind::Removed, Some(old), None, body)); old += 1; }
            _ => { rows.push(line(Kind::Same, Some(old), Some(new), body)); old += 1; new += 1; }
        }
    }
    // Each run of removed lines with the added lines that follow it.
    let mut i = 0;
    while i < rows.len() {
        if !matches!(rows[i].kind, Kind::Removed | Kind::Added) { i += 1; continue; }
        let start = i;
        while i < rows.len() && rows[i].kind == Kind::Removed { i += 1; }
        let middle = i;
        while i < rows.len() && rows[i].kind == Kind::Added { i += 1; }
        for (a, b) in (start..middle).zip(middle..i) {
            let (one, two) = marks(&rows[a].shown, &rows[b].shown);
            (rows[a].mark, rows[b].mark) = (one, two);
        }
    }
    rows
}
pub type Mark = Option<(usize, usize)>;
/// What differs between two versions of a line. Nothing when they barely have anything in common.
pub fn marks(a: &str, b: &str) -> (Mark, Mark) {
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if x == y || x.len() >= 2000 || y.len() >= 2000 { return (None, None); }
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let (least, mut head, mut tail) = (x.len().min(y.len()), 0, 0);
    while head < least && x[head] == y[head] { head += 1; }
    while tail < least - head && x[x.len() - 1 - tail] == y[y.len() - 1 - tail] { tail += 1; }
    // Whole words read better than the letters they happen to share.
    while head > 0 && word(x[head - 1]) && (head < x.len() && word(x[head]) || head < y.len() && word(y[head])) { head -= 1; }
    while tail > 0 && word(x[x.len() - tail]) && (tail < x.len() && word(x[x.len() - tail - 1]) || tail < y.len() && word(y[y.len() - tail - 1])) { tail -= 1; }
    let solid = |part: &[char]| part.iter().filter(|c| !c.is_whitespace()).count();
    let shared = solid(&x[..head]) + solid(&x[x.len() - tail..]);
    if shared * 3 < solid(&x).max(solid(&y)) { return (None, None); }
    let bytes = |all: &[char]| {
        let end = all.len().saturating_sub(tail).max(head);
        let width = |part: &[char]| part.iter().map(|c| c.len_utf8()).sum::<usize>();
        let start = width(&all[..head]);
        (end > head).then(|| (start, start + width(&all[head..end])))
    };
    (bytes(&x), bytes(&y))
}
pub fn pairs(rows: Vec<Line>) -> Vec<Pair> {
    let mut all = Vec::new();
    let mut rows = rows.into_iter().peekable();
    while let Some(row) = rows.peek() {
        if !matches!(row.kind, Kind::Removed | Kind::Added) {
            let row = rows.next().unwrap();
            all.push(Pair { left: Some(row.clone()), right: Some(row) });
            continue;
        }
        let (mut gone, mut came) = (Vec::new(), Vec::new());
        while let Some(row) = rows.next_if(|r| r.kind == Kind::Removed) { gone.push(row); }
        while let Some(row) = rows.next_if(|r| r.kind == Kind::Added) { came.push(row); }
        let (mut gone, mut came) = (gone.into_iter(), came.into_iter());
        loop {
            let pair = Pair { left: gone.next(), right: came.next() };
            if pair.left.is_none() && pair.right.is_none() { break; }
            all.push(pair);
        }
    }
    all
}
/// The two columns of a patch, or a line that says why there are none.
pub fn pairs_of(text: &str) -> Vec<Pair> {
    let mut rows = lines(text);
    // Nothing is hidden above the first line.
    if rows.len() > 1 && rows[0].kind == Kind::Gap && rows[0].old.unwrap_or(0) <= 1 && rows[0].new.unwrap_or(0) <= 1 { rows.remove(0); }
    if rows.is_empty() {
        let words = if text.is_empty() { t!("No es de texto o es demasiado grande.") } else { text };
        rows.push(Line { kind: Kind::Gap, old: None, new: None, text: words.into(), shown: words.into(), mark: None });
    }
    pairs(rows)
}
/// How many equal lines there are between the change after a gap and the one before.
pub fn hidden(pairs: &[Pair], at: usize) -> u32 {
    let Some(next) = pairs.get(at).and_then(|p| p.left.as_ref()?.new).filter(|_| pairs.len() > 1) else { return 0 };
    let before = pairs[..at].iter().rev().find_map(|p| p.right.as_ref()?.new).unwrap_or(0);
    next.saturating_sub(before + 1)
}
/// Where a line is cut to fit in `columns` letters of the same width. Code is cut anywhere and text between words.
pub fn wrap(text: &str, columns: usize, words: bool) -> Vec<(usize, usize)> {
    let columns = columns.max(1);
    let wide = |g: &str| if g.is_ascii() { 1 } else { g.width().clamp(1, 2) };
    let (mut all, mut start, mut used) = (Vec::new(), 0, 0);
    // Where the last word of this line ends, to cut there.
    let mut space: Option<(usize, usize)> = None;
    for (at, g) in text.grapheme_indices(true) {
        let size = wide(g);
        if used + size > columns && at > start {
            match space.filter(|s| words && g != " " && s.0 > start) {
                Some((cut, before)) => { all.push((start, cut)); (start, used) = (cut, used - before); }
                None => { all.push((start, at)); (start, used) = (at, 0); }
            }
            space = None;
        }
        used += size;
        if g == " " { space = Some((at + 1, used)); }
    }
    all.push((start, text.len()));
    all
}
/// One answer of git with several files, cut in one patch for each. Asking once is far quicker than once per file.
pub fn split(text: &str) -> HashMap<String, String> {
    let mut found = HashMap::new();
    let all = format!("\n{text}");
    for part in all.split("\ndiff --git ").skip(1) {
        // The lines of the files themselves always start with a sign, so this only looks at the heading.
        let Some(end) = part.find("\n@@") else { continue };
        let path = |mark: &str| {
            let at = part[..end].find(&format!("\n{mark}"))? + 1 + mark.len();
            let row = part[at..end].split('\n').next().unwrap_or("");
            (row != "/dev/null").then(|| row.get(2..).unwrap_or("").trim_matches('\t').to_owned())
        };
        if let Some(name) = path("+++ ").or_else(|| path("--- ")).filter(|n| !n.starts_with('"')) { found.insert(name, part[end + 1..].to_owned()); }
    }
    found
}
/// The part of a patch that shows lines, or nothing when it has none.
pub fn body(data: &[u8], most: usize) -> Option<String> {
    let text = String::from_utf8_lossy(&data[..data.len().min(most)]).into_owned();
    let at = if text.starts_with("@@") { 0 } else { text.find("\n@@")? + 1 };
    Some(text[at..].to_owned())
}
pub const LARGE: usize = 3_000_000;

/// The order of the Finder: without capitals, and the numbers by their value.
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = String::new();
                    while let Some(c) = it.next_if(char::is_ascii_digit) { n.push(c); }
                    let n = n.trim_start_matches('0').to_owned();
                    (n.len(), n)
                };
                match take(&mut a).cmp(&take(&mut b)) { Ordering::Equal => {} other => return other }
            }
            (Some(x), Some(y)) => {
                match x.to_lowercase().cmp(y.to_lowercase()) { Ordering::Equal => { a.next(); b.next(); } other => return other }
            }
            (x, y) => return x.is_some().cmp(&y.is_some()),
        }
    }
}

// MARK: What the project's own git has not committed

const DIFF: [&str; 8] = ["diff", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", "--ignore-submodules=all", "--relative", "--src-prefix=a/"];
fn git(folder: &Path, args: &[&str]) -> Option<Vec<u8>> { seen(folder, args, &cloud::Index::default()) }
fn seen(folder: &Path, args: &[&str], index: &cloud::Index) -> Option<Vec<u8>> {
    let mut all = vec!["--no-optional-locks", "-c", "core.quotepath=false", "-c", "core.fsmonitor=false", "-c", crate::git::CALM, "-c", "core.hooksPath=/dev/null"];
    all.extend(args);
    let mut env = index.env();
    env.extend([("GIT_LITERAL_PATHSPECS", "1"), ("LC_ALL", "C")]);
    process::feed("git", &all, folder, 12, None, &env).ok().filter(|r| r.ok).map(|r| r.out)
}
fn base(folder: &Path) -> &'static str { if git(folder, &["rev-parse", "--verify", "-q", "HEAD"]).is_some() { "HEAD" } else { Album::empty() } }
fn diff<'a>(more: &[&'a str]) -> Vec<&'a str> {
    let mut all = DIFF.to_vec();
    all.push("--dst-prefix=b/");
    all.extend(more);
    all
}
/// The rows of a text file, or nothing when it is not text.
fn fresh(folder: &Path, path: &str) -> Option<Vec<String>> {
    let file = folder.join(path);
    let about = std::fs::symlink_metadata(&file).ok()?;
    if !about.is_file() || about.len() >= 1_500_000 || cloud::away(&file) { return None; }
    let data = std::fs::read(file).ok()?;
    if data[..data.len().min(8000)].contains(&0) { return None; }
    let text = String::from_utf8(data).ok()?;
    let mut rows: Vec<String> = text.split('\n').map(str::to_owned).collect();
    if rows.last().is_some_and(String::is_empty) { rows.pop(); }
    Some(rows)
}
/// A whole file as a patch.
fn added(folder: &Path, path: &str) -> Option<String> {
    let rows = fresh(folder, path)?;
    Some(format!("@@ -0,0 +1,{} @@\n{}", rows.len(), rows.iter().map(|r| format!("+{r}")).collect::<Vec<_>>().join("\n")))
}
/// `--numstat -z` and `--name-status -z` together: each file with its counts and what happened to it.
pub(crate) fn files(numstat: &[u8], status: &[u8]) -> Vec<Changed> {
    let fields = |data: &[u8]| String::from_utf8_lossy(data).split('\0').filter(|f| !f.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    let status = fields(status);
    let kinds: HashMap<&str, &str> = status.chunks_exact(2).map(|c| (c[1].as_str(), c[0].as_str())).collect();
    fields(numstat).iter().filter_map(|row| {
        let mut part = row.splitn(3, '\t');
        let (added, removed) = (part.next()?.parse().unwrap_or(0), part.next()?.parse().unwrap_or(0));
        let path = part.next()?;
        Some(Changed { path: path.to_owned(), added, removed, kind: kinds.get(path).copied().unwrap_or("M").to_owned() })
    }).collect()
}
fn says(folder: &Path, args: &[&str]) -> Option<String> { git(folder, args).map(|o| String::from_utf8_lossy(&o).trim().to_owned()).filter(|o| !o.is_empty()) }
/// Where the branch in use left the one of the project.
#[derive(Clone, PartialEq, Debug)]
pub struct Fork { /// The branch of the project, by its name.
    pub base: String, /// The last commit both have.
    pub commit: String }
/// Nothing on the branch of the project itself, nor when they have no commit alike.
pub fn fork(folder: &Path) -> Option<Fork> {
    if !Album::suits(folder) { return None; }
    let is = |name: &str| git(folder, &["rev-parse", "--verify", "-q", &format!("{name}^{{commit}}")]).is_some();
    let both = |base: &str| [format!("refs/remotes/origin/{base}"), format!("refs/heads/{base}")].into_iter().filter(|r| is(r)).collect::<Vec<_>>();
    // What the server says, unless it names a branch that is no longer there.
    let told = says(folder, &["symbolic-ref", "-q", "refs/remotes/origin/HEAD"]).and_then(|r| r.strip_prefix("refs/remotes/origin/").map(str::to_owned));
    let (base, refs) = told.into_iter().chain(["main".to_owned(), "master".to_owned()]).map(|b| { let refs = both(&b); (b, refs) }).find(|b| !b.1.is_empty())?;
    let branch = says(folder, &["branch", "--show-current"]);
    if branch.as_ref() == Some(&base) { return None; }
    // Of the server's and the one here, git takes the commit nearest to the branch: either may be behind.
    let mut args = vec!["merge-base", "HEAD"];
    args.extend(refs.iter().map(String::as_str));
    let commit = says(folder, &args)?;
    // On no branch and with nothing of its own, it is the project's looked at from a commit.
    if branch.is_none() && says(folder, &["rev-parse", "HEAD"]).as_ref() == Some(&commit) { return None; }
    Some(Fork { base, commit })
}
/// The branch and what is not committed. No files at all when the folder is not under git.
pub fn uncommitted(folder: &Path) -> (String, Option<Vec<Changed>>) { since(folder, None) }
/// The branch and all that is not as in that commit, committed since or not. Without one, what is not committed.
pub fn since(folder: &Path, commit: Option<&str>) -> (String, Option<Vec<Changed>>) {
    if !Album::suits(folder) || git(folder, &["rev-parse", "--is-inside-work-tree"]).is_none() { return (String::new(), None); }
    let base = commit.unwrap_or_else(|| base(folder));
    let index = cloud::Index::of(folder);
    let ask = |more: &[&str]| seen(folder, &diff(more), &index).unwrap_or_default();
    let mut all = files(&ask(&["--numstat", "-z", base]), &ask(&["--name-status", "-z", base]));
    let new = git(folder, &["ls-files", "--others", "--exclude-standard", "-z"]).unwrap_or_default();
    // One that git was told to forget and is still there is already in the list, as gone.
    let known: HashSet<String> = all.iter().map(|f| f.path.clone()).collect();
    all.extend(String::from_utf8_lossy(&new).split('\0').filter(|p| !p.is_empty() && !known.contains(*p)).take(400)
        .map(|p| Changed { path: p.to_owned(), added: fresh(folder, p).map_or(0, |r| r.len() as u64), removed: 0, kind: "A".into() }));
    all.sort_by(|a, b| natural(&a.path, &b.path));
    let branch = git(folder, &["branch", "--show-current"]).map(|b| String::from_utf8_lossy(&b).trim().to_owned()).unwrap_or_default();
    (branch, Some(all))
}
/// The patches of several files at once. A file that is not in the answer has to be asked for on its own.
pub fn uncommitted_texts(folder: &Path, files: &[Changed], context: u32) -> HashMap<String, String> { since_texts(folder, None, files, context) }
/// The same against that commit.
pub fn since_texts(folder: &Path, commit: Option<&str>, files: &[Changed], context: u32) -> HashMap<String, String> {
    let (context, base) = (format!("-U{context}"), commit.unwrap_or_else(|| base(folder)));
    let mut args = diff(&[&context, base, "--"]);
    args.extend(files.iter().map(|f| f.path.as_str()));
    let data = seen(folder, &args, &cloud::Index::of(folder)).unwrap_or_default();
    let all = if data.len() > 24_000_000 { HashMap::new() } else { split(&String::from_utf8_lossy(&data)) };
    let mut found: HashMap<String, String> = all.iter().filter(|p| p.1.len() <= LARGE).map(|(a, b)| (a.clone(), b.clone())).collect();
    // Those git does not know yet are read here: asking it for each one takes seconds when there are many.
    for file in files.iter().filter(|f| f.kind == "A" && !all.contains_key(&f.path)) { found.insert(file.path.clone(), added(folder, &file.path).unwrap_or_default()); }
    found
}
/// A file as it was and as it is, whole: what a picture needs to be compared. A side that is not there is nothing, as in a
/// new file or one that was deleted.
pub type Sides = (Option<Vec<u8>>, Option<Vec<u8>>);
/// A side heavier than this is not read.
pub const HEAVY: u64 = 80_000_000;
/// Both sides, asking only for the ones there should be by what happened to the file.
pub(crate) fn sides(kind: &str, before: impl FnOnce() -> Done<Vec<u8>>, after: impl FnOnce() -> Done<Vec<u8>>) -> Done<Sides> {
    let before = if kind == "A" { None } else { Some(before()?) };
    Ok((before, if kind == "D" { None } else { Some(after()?) }))
}
/// What git keeps under that name (`commit:path`), asking first how much it weighs.
pub(crate) fn kept(name: &str, ask: impl Fn(&[&str]) -> Option<Vec<u8>>) -> Done<Vec<u8>> {
    let gone = || t!("Ya no guardo esta copia.").to_owned();
    let weight = ask(&["cat-file", "-s", name]).and_then(|o| String::from_utf8_lossy(&o).trim().parse::<u64>().ok()).ok_or_else(gone)?;
    if weight > HEAVY { return Err(t!("Pesa demasiado para compararla.").into()); }
    ask(&["cat-file", "blob", name]).ok_or_else(gone)
}
/// A file of the project against that commit, or against what is committed without one.
pub fn since_sides(folder: &Path, commit: Option<&str>, file: &Changed) -> Done<Sides> {
    sides(&file.kind, || kept(&format!("{}:./{}", commit.unwrap_or_else(|| base(folder)), file.path), |args| git(folder, args)), || {
        let at = folder.join(&file.path);
        let about = std::fs::symlink_metadata(&at).ok().filter(|a| a.is_file()).ok_or(t!("Este archivo ya no está."))?;
        if cloud::away(&at) { return Err(t!("Solo está en la nube.").into()); }
        if about.len() > HEAVY { return Err(t!("Pesa demasiado para compararla.").into()); }
        std::fs::read(&at).map_err(|e| e.to_string())
    })
}
pub fn uncommitted_text(folder: &Path, file: &Changed, context: u32) -> String { since_text(folder, None, file, context) }
pub fn since_text(folder: &Path, commit: Option<&str>, file: &Changed, context: u32) -> String {
    let context = format!("-U{context}");
    let data = seen(folder, &diff(&[&context, commit.unwrap_or_else(|| base(folder)), "--", &file.path]), &cloud::Index::of(folder)).unwrap_or_default();
    // A file git does not know yet has no patch of its own.
    body(&data, LARGE).or_else(|| (file.kind == "A").then(|| added(folder, &file.path)).flatten()).unwrap_or_default()
}

// MARK: Asking

#[derive(Clone, PartialEq, Debug)]
pub struct Note { pub id: u64, pub path: String, pub line: u32, pub last: Option<u32>, pub gone: bool, pub code: String, pub text: String }
impl Note {
    pub fn place(&self) -> String { match self.last { Some(last) => tf!("líneas {}–{last}", self.line, last = last), None => tf!("línea {}", self.line) } }
}
fn sample(note: &Note) -> String {
    let head = |text: &str, most: usize| text.chars().take(most).collect::<String>();
    if note.last.is_none() {
        let code = note.code.trim();
        return if code.is_empty() { String::new() } else { format!("   > `{}`\n", head(code, 200)) };
    }
    let rows: Vec<&str> = note.code.split('\n').collect();
    format!("   ```\n{}{}\n   ```\n", rows.iter().take(60).map(|r| format!("   {}", head(r, 300))).collect::<Vec<_>>().join("\n"), if rows.len() > 60 { "\n   …" } else { "" })
}
/// The message that takes the notes to the model, or the comment alone about what changed.
pub fn request(notes: &[Note], comment: &str, files: &[String]) -> String {
    if notes.is_empty() {
        let names = files.iter().take(8).map(|f| format!("`{f}`")).collect::<Vec<_>>().join(", ") + &if files.len() > 8 { format!(" y {} más", files.len() - 8) } else { String::new() };
        return if names.is_empty() { comment.to_owned() } else { format!("Sobre los cambios en {names}:\n\n{comment}") };
    }
    let all: Vec<String> = notes.iter().enumerate()
        .map(|(i, n)| format!("{}. `{}`, {}{}\n{}   {}", i + 1, n.path, n.place(), if n.gone { " de la versión anterior" } else { "" }, sample(n), n.text)).collect();
    format!("Aplica estas notas de mi revisión:\n\n{}{}", all.join("\n\n"), if comment.is_empty() { String::new() } else { format!("\n\nAdemás: {comment}") })
}
/// Names that usually hold keys. They never leave the machine from here.
pub fn secret(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_lowercase();
    name.starts_with(".env") || [".pem", ".key", ".p12", ".pfx", ".keystore", ".mobileprovision", ".env", ".kdbx", ".keychain", ".keychain-db", ".ovpn", ".ppk"].iter().any(|e| name.ends_with(e))
        || ["id_rsa", "id_ed25519", "credentials.json", ".netrc", ".npmrc"].contains(&name.as_str())
}

/// The text with what looks like a key or a password covered, for what leaves the machine, as the output of a command read on
/// the phone. It errs on the side of covering; it cannot know a secret that looks like any other word.
pub fn veiled(text: &str) -> String {
    use regex::{Captures, Regex};
    static SHAPES: std::sync::LazyLock<[(Regex, &str); 5]> = std::sync::LazyLock::new(|| {
        let r = |p: &str| Regex::new(p).expect("a fixed pattern");
        [
            (r(r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(?:-----END [A-Z ]*PRIVATE KEY-----|\z)"), "•••"),
            (r(r"\b(?:sk-[A-Za-z0-9_\-]{16,}|[sr]k_(?:live|test)_[A-Za-z0-9]{16,}|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|xox[abprs]-[A-Za-z0-9\-]{10,}|AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_\-]{30,}|eyJ[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,})"), "•••"),
            (r(r"(?i)\b(bearer|basic)(\s+)[A-Za-z0-9._~+/=\-]{12,}"), "$1$2•••"),
            (r(r#"(?i)\b([a-z][a-z0-9+.\-]*://)[^/\s:@'"]*:[^/\s@'"]+@"#), "$1•••@"),
            (r(r"(?i)(--(?:password|token|secret|api-key|apikey)[ =]|\s-u\s+[^\s:]+:)[^\s]+"), "$1•••"),
        ]
    });
    // A name that says it holds a key, and what it is given.
    static NAMED: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| Regex::new(
        r#"(?i)([A-Za-z0-9_\-]*(?:api[_\-]?key|secret|token|passw(?:or)?d|private[_\-]?key|access[_\-]?key|authorization)[A-Za-z0-9_\-]*["']?[ \t]*[:=][ \t]*)("[^"\n]*"|'[^'\n]*'|[^\s"',;]+)"#).expect("a fixed pattern"));
    let mut out = text.to_owned();
    for (shape, cover) in SHAPES.iter() {
        out = shape.replace_all(&out, *cover).into_owned();
    }
    NAMED.replace_all(&out, |found: &Captures| {
        let value = found[2].trim_matches(['"', '\'']);
        // A count, a flag or an empty value says nothing: «tokens: 1200» stays.
        let plain = value.len() < 6 || value.chars().all(|c| c.is_ascii_digit() || c == '.') || value.starts_with('•') || matches!(value, "Bearer" | "Basic");
        if plain { found[0].to_owned() } else { format!("{}•••", &found[1]) }
    }).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    const PATCH: &str = "@@ -10,3 +10,4 @@ fn x\n uno\n-let a = 1;\n+let a = 2;\n+otra\n dos\n";
    #[test]
    fn keys_are_covered_and_ordinary_words_are_not() {
        let out = veiled("API_KEY=abcdef123456\nexport GH=ghp_abcdefghijklmnopqrstuvwx\nAuthorization: Bearer abc.def.ghijklmnop\npostgres://ana:clave123@db/x\ncurl -u ana:clave123 x\nlogin --password hunter2222\n\"client_secret\": \"s3cr3t-value\"");
        for secret in ["abcdef123456", "ghp_abc", "ghijklmnop", "clave123", "hunter2222", "s3cr3t"] {
            assert!(!out.contains(secret), "{secret} in {out}");
        }
        let plain = "tokens: 1200\nPWD=/Users/ana\n✓ 9 passed · expected 36.29";
        assert_eq!(veiled(plain), plain);
        let key = "-----BEGIN OPENSSH PRIVATE KEY-----\nabc\n-----END OPENSSH PRIVATE KEY-----";
        assert_eq!(veiled(key), "•••");
    }
    #[test]
    fn two_columns_with_their_numbers_and_marks() {
        let all = pairs_of(PATCH);
        assert_eq!(all.len(), 5);
        assert!(all[0].gap() && hidden(&all, 0) == 9);
        let (l, r) = (all[2].left.as_ref().unwrap(), all[2].right.as_ref().unwrap());
        assert_eq!((l.old, r.new, l.mark, r.mark), (Some(11), Some(11), Some((8, 9)), Some((8, 9))));
        assert!(all[3].left.is_none() && all[3].right.as_ref().unwrap().new == Some(12));
        // A first gap with nothing above it is not shown, and no text says why.
        assert!(!pairs_of("@@ -1 +1 @@\n-a\n+b\n")[0].gap());
        assert_eq!(pairs_of("")[0].left.as_ref().unwrap().shown, "No es de texto o es demasiado grande.");
    }
    #[test]
    fn marks_take_whole_words_and_need_something_in_common() {
        assert_eq!(marks("abc", "xyz"), (None, None));
        assert_eq!(marks("año 1", "año 2"), (Some((5, 6)), Some((5, 6))));
        assert_eq!(marks("let total = count + 1", "let totals = count + 1"), (Some((4, 9)), Some((4, 10))));
    }
    #[test]
    fn lines_are_cut_by_letters_or_by_words() {
        let cut = |t: &str, n, w| wrap(t, n, w).into_iter().map(|(a, b)| t[a..b].to_owned()).collect::<Vec<_>>();
        assert_eq!(cut("abcdefg", 3, false), ["abc", "def", "g"]);
        assert_eq!(cut("uno dos tres", 8, true), ["uno dos ", "tres"]);
        assert_eq!(cut("", 8, true), [""]);
        assert_eq!(cut("漢字漢", 4, false), ["漢字", "漢"]);
    }
    #[test]
    fn several_files_in_one_answer_and_their_order() {
        let all = split("diff --git a/x b/x\nindex 1..2\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b\ndiff --git a/g b/g\ndeleted file\n--- a/g\n+++ /dev/null\n@@ -1 +0,0 @@\n-z\n");
        assert_eq!((all.len(), all["x"].as_str(), all["g"].starts_with("@@ -1")), (2, "@@ -1 +1 @@\n-a\n+b", true));
        assert_eq!(natural("a10", "a9"), std::cmp::Ordering::Greater);
        assert_eq!(natural("B", "a"), std::cmp::Ordering::Greater);
    }
    #[test]
    fn the_request_with_its_notes() {
        let note = Note { id: 1, path: "a.rs".into(), line: 3, last: None, gone: false, code: "  let a;".into(), text: "cambia".into() };
        assert_eq!(request(&[note], "y ya", &[]), "Aplica estas notas de mi revisión:\n\n1. `a.rs`, línea 3\n   > `let a;`\n   cambia\n\nAdemás: y ya");
        assert_eq!(request(&[], "mira", &["a".into()]), "Sobre los cambios en `a`:\n\nmira");
        assert!(secret("x/.env.local") && !secret("x/env.rs"));
    }
    #[test]
    fn what_git_has_not_committed() {
        let base = std::env::temp_dir().join(format!("bruh-repaso-{}", crate::model::id()));
        let folder = base.join("a/b/proyecto");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("uno.txt"), "1\n2\n").unwrap();
        assert!(uncommitted(&folder).1.is_none());
        let run = |args: &[&str]| assert!(process::run("git", args, &folder, 30).unwrap().ok);
        run(&["init", "-q"]);
        run(&["-c", "user.email=a@b", "-c", "user.name=a", "add", "."]);
        run(&["-c", "user.email=a@b", "-c", "user.name=a", "commit", "-qm", "uno"]);
        std::fs::write(folder.join("uno.txt"), "1\ndos\n").unwrap();
        std::fs::write(folder.join("nuevo.txt"), "x\ny\n").unwrap();
        let all = uncommitted(&folder).1.unwrap();
        assert_eq!(all.iter().map(|f| (f.path.as_str(), f.added, f.removed, f.kind.as_str())).collect::<Vec<_>>(), [("nuevo.txt", 2, 0, "A"), ("uno.txt", 1, 1, "M")]);
        let texts = uncommitted_texts(&folder, &all, 3);
        assert!(texts["nuevo.txt"].starts_with("@@ -0,0 +1,2 @@") && texts["uno.txt"].contains("\n+dos"));
        assert!(uncommitted_text(&folder, &all[1], 3).starts_with("@@"));
        // Whole, for a picture: the one that is new has nothing before, and one that was deleted nothing after.
        let whole = |file: &Changed| since_sides(&folder, None, file).unwrap();
        assert_eq!(whole(&all[1]), (Some(b"1\n2\n".to_vec()), Some(b"1\ndos\n".to_vec())));
        assert_eq!(whole(&all[0]), (None, Some(b"x\ny\n".to_vec())));
        std::fs::remove_file(folder.join("uno.txt")).unwrap();
        assert_eq!(whole(&uncommitted(&folder).1.unwrap()[1]), (Some(b"1\n2\n".to_vec()), None));
        assert!(since_sides(&folder, None, &all[1]).is_err());
        let _ = std::fs::remove_dir_all(base);
    }
}
