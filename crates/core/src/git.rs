//! The project's own git. Reading it changes nothing; committing and pushing happen only when the user presses the button.
use crate::{Done, cloud, process::{self, Ran}, text};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub mod next;
pub mod server;
pub mod words;

/// Where the code of a pull request is left: it may be of anybody.
pub(crate) const PULLS: &str = "refs/bruh/pull/";
const COAUTHOR: &str = "Co-authored-by: Bruh <bruh@localhost.invalid>";
const THREAD: &str = "bruh://thread/";

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub coauthor: bool,
    pub fix: bool,
    pub link: bool,
    pub prefix: String,
    /// The server is looked at now and then, and a new worktree begins with what it has.
    pub fresh: bool,
}

impl Default for Options {
    fn default() -> Self { Self { coauthor: false, fix: false, link: false, prefix: "bruh".into(), fresh: true } }
}

impl Options {
    pub fn valid_prefix(name: &str) -> bool {
        !name.is_empty() && name.len() <= 80 && !name.starts_with('-') && name.split('/').all(|part|
            !part.is_empty() && part.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')))
    }
    pub(crate) fn commit(&self, message: &str) -> String {
        if self.coauthor && !message.trim().is_empty() && !message.lines().any(|line| line.trim().eq_ignore_ascii_case(COAUTHOR)) {
            format!("{}\n\n{COAUTHOR}", message.trim_end())
        } else { message.into() }
    }
    pub(crate) fn body(&self, chat: &str, body: &str) -> String {
        let url = format!("{THREAD}{chat}");
        if self.link && thread(&url).is_some() && !body.contains(&url) {
            format!("{}\n\n[{url}]({url})", body.trim_end()).trim_start_matches('\n').to_owned()
        } else { body.into() }
    }
    pub(crate) fn hint(&self, chat: &str) -> Option<String> {
        let mut hints = Vec::new();
        if self.coauthor { hints.push(format!("Si el usuario pide un commit, añade al final del mensaje la línea «{COAUTHOR}».")); }
        if self.link && uuid::Uuid::parse_str(chat).is_ok() { hints.push(format!("Si el usuario pide abrir una pull request, incluye en la descripción [{THREAD}{chat}]({THREAD}{chat}).")); }
        (!hints.is_empty()).then(|| hints.join(" "))
    }
}

/// Only a local thread ID can be opened, never a command, path or arbitrary URL.
pub fn thread(url: &str) -> Option<&str> {
    let id = url.strip_prefix(THREAD)?;
    (uuid::Uuid::parse_str(id).ok()?.to_string() == id).then_some(id)
}

/// Bruh looks at a project on its own, after each answer. While git looks it would also write down the dates it found, and for that it
/// takes the lock of the index: a switch of branch or a commit at that moment, here or in a terminal, failed.
/// `git diff` of the files takes it all the same, and also needs `CALM`.
const ALWAYS: [&str; 5] = ["--no-optional-locks", "-c", "core.quotepath=false", "-c", "core.fsmonitor=false"];
/// After `-c`. What a diff counts or shows is the same. Its lists of names are not: they also have the files with a new date alone.
pub const CALM: &str = "diff.autoRefreshIndex=false";
pub(crate) fn raw(folder: &Path, args: &[&str]) -> Done<Ran> {
    let mut all = ALWAYS.to_vec();
    all.extend(args);
    process::run("git", &all, folder, 120)
}
/// The answer of git, or why it did not work.
pub(crate) fn say(folder: &Path, args: &[&str]) -> Done<String> {
    let ran = raw(folder, args)?;
    if ran.ok { Ok(ran.text()) } else { Err(ran.why()) }
}
pub(crate) fn root(folder: &Path) -> Done<PathBuf> {
    say(folder, &["rev-parse", "--show-toplevel"]).map(PathBuf::from).map_err(|_| t!("Esta carpeta no está en git.").into())
}
pub fn branch(folder: &Path) -> String {
    say(folder, &["branch", "--show-current"]).unwrap_or_default()
}
/// The branch everything goes back to: what the server says, or the usual names.
pub fn trunk(folder: &Path) -> String {
    if let Ok(head) = say(folder, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]) {
        if let Some((_, name)) = head.split_once('/') { return name.to_owned(); }
    }
    ["main", "master", "trunk", "develop"]
        .into_iter()
        .find(|name| say(folder, &["rev-parse", "-q", "--verify", &format!("refs/heads/{name}")]).is_ok()
            || say(folder, &["rev-parse", "-q", "--verify", &format!("refs/remotes/origin/{name}")]).is_ok())
        .unwrap_or("main")
        .to_owned()
}
/// Paths that differ from the last commit, also the new ones.
pub fn dirty(folder: &Path) -> Done<Vec<String>> { changed(folder, &cloud::Index::default()) }
fn changed(folder: &Path, index: &cloud::Index) -> Done<Vec<String>> {
    let mut all = ALWAYS.to_vec();
    all.extend(["status", "--porcelain=v1", "-z", "--untracked-files=all", "--no-renames"]);
    let ran = process::feed("git", &all, folder, 120, None, &index.env())?;
    if !ran.ok { return Err(ran.why()); }
    Ok(String::from_utf8_lossy(&ran.out).split('\0').filter(|row| row.len() > 3).map(|row| row[3..].to_owned()).collect())
}
pub(crate) fn count(folder: &Path, range: &str) -> u64 {
    say(folder, &["rev-list", "--count", range]).ok().and_then(|n| n.parse().ok()).unwrap_or(0)
}
/// Letters and numbers with hyphens, to name a branch or a folder.
pub fn slug(name: &str) -> String {
    let out = letters(name, 38);
    if out.is_empty() { "tarea".into() } else { out }
}
fn letters(name: &str, most: usize) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        let c = match c { 'á' | 'à' | 'ä' | 'â' => 'a', 'é' | 'è' | 'ë' | 'ê' => 'e', 'í' | 'ì' | 'ï' | 'î' => 'i', 'ó' | 'ò' | 'ö' | 'ô' => 'o', 'ú' | 'ù' | 'ü' | 'û' => 'u', 'ñ' => 'n', c => c };
        if c.is_ascii_alphanumeric() { out.push(c) } else if !out.is_empty() && !out.ends_with('-') { out.push('-') }
        if out.len() >= most { break; }
    }
    out.trim_matches('-').to_owned()
}

/// Words that say nothing in the name of a branch: how one asks for things, and what joins the rest.
const ASIDE: [&str; 95] = ["quiero", "quisiera", "necesito", "puedes", "podrias", "hola", "oye", "favor", "haz", "hazme", "dame", "ayudame", "bruh", "lo", "siguiente", "me", "te", "le", "les", "nos", "eso", "esto", "esta", "este", "estos", "estas", "ese", "esa", "como", "cuando", "donde", "si", "ya", "muy", "mas", "es", "son", "ser", "sea", "hay", "tambien", "ahora", "luego", "entonces", "pues", "ok", "sobre", "desde", "hasta", "sin", "entre", "cada", "todo", "toda", "todos", "todas", "tu", "sus", "mis", "sirve", "please", "want", "need", "can", "you", "could", "would", "it", "this", "that", "these", "those", "i", "we", "be", "are", "was", "at", "by", "from", "as", "so", "when", "how", "all", "some", "hi", "hello", "hey", "let", "lets", "us", "me", "also", "just"];
/// The name of a branch: the two or three words that say what it is for, and no more than what is read at a glance.
pub fn brief(name: &str) -> String {
    const WORDS: usize = 3;
    const LONG: usize = 28;
    let whole = letters(name, usize::MAX);
    let all: Vec<&str> = whole.split('-').filter(|w| !w.is_empty()).collect();
    let says: Vec<&str> = all.iter().copied().filter(|w| !ASIDE.contains(w) && !crate::titles::LOOSE.contains(w)).collect();
    let mut out = String::new();
    for word in if says.is_empty() { all } else { says }.into_iter().take(WORDS) {
        if !out.is_empty() && out.len() + 1 + word.len() > LONG { break; }
        if !out.is_empty() { out.push('-'); }
        out.push_str(word);
    }
    out.truncate(38);
    if out.is_empty() { "tarea".into() } else { out }
}

fn state(folder: &Path) -> Done<Value> {
    let root = root(folder)?;
    let (branch, trunk) = (branch(&root), trunk(&root));
    // Only to show it: what is in the cloud is not waited for.
    let files = changed(&root, &cloud::Index::of(&root))?;
    let up = say(&root, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]).ok();
    let base = ["origin/".to_owned() + &trunk, trunk.clone()].into_iter().find(|name| say(&root, &["rev-parse", "-q", "--verify", name]).is_ok());
    Ok(json!({
        "root": root, "branch": branch, "trunk": trunk, "dirty": files.len(), "files": files.into_iter().take(200).collect::<Vec<_>>(),
        "remote": say(&root, &["remote", "get-url", "origin"]).ok(), "upstream": up,
        // Without a branch on the server, everything that is not in the main one is still to go up.
        "unpushed": up.as_ref().map(|up| count(&root, &format!("{up}..HEAD"))).unwrap_or_else(|| base.as_ref().map(|b| count(&root, &format!("{b}..HEAD"))).unwrap_or(0)),
        "ahead": base.as_ref().filter(|_| branch != trunk).map(|b| count(&root, &format!("{b}..HEAD"))).unwrap_or(0),
    }))
}

fn commit(folder: &Path, message: &str, onto: &str) -> Done<Value> {
    let root = root(folder)?;
    if message.trim().is_empty() { return Err(t!("Escribe qué cambia.").into()); }
    if dirty(&root)?.is_empty() { return Err(t!("No hay cambios que confirmar.").into()); }
    if !onto.is_empty() { fresh(&root, onto)?; }
    // Here the content is needed. If it does not come down, the reason is told and nothing is left out in silence.
    if let Err(why) = say(&root, &["add", "-A"]) {
        let away = raw(&root, &cloud::LIST).map(|r| cloud::among(&root, &r.out).len()).unwrap_or(0);
        return Err(if away > 0 { tf!("Hay {away} archivos que solo están en la nube. Descárgalos y vuelve a confirmar.", away = away) } else { why });
    }
    let ran = process::feed("git", &["commit", "-F", "-"], &root, 600, Some(message.trim().as_bytes()), &[])?;
    if !ran.ok { return Err(ran.why()); }
    Ok(json!({"commit": say(&root, &["rev-parse", "--short", "HEAD"])?, "branch": branch(&root)}))
}
/// A new branch with what there is now, also what is not committed.
fn fresh(root: &Path, name: &str) -> Done<String> {
    let base = if name.contains('/') { name.to_owned() } else { "bruh/".to_owned() + &brief(name) };
    for n in 1..100 {
        let name = if n == 1 { base.clone() } else { format!("{base}-{n}") };
        if say(root, &["rev-parse", "-q", "--verify", &format!("refs/heads/{name}")]).is_err() {
            say(root, &["switch", "-c", &name])?;
            return Ok(name);
        }
    }
    Err(t!("No encontré un nombre libre para la rama.").into())
}
/// Takes the folder to another branch, with what it has not committed. Git refuses when that would step on something.
fn switch(folder: &Path, name: &str, remote: bool) -> Done<Value> {
    let root = root(folder)?;
    if name.is_empty() || name.starts_with('-') { return Err(t!("Esa rama ya no está.").into()); }
    if let Some(what) = server::paused(&root) { return Err(tf!("Hay un {what} a medias en esta carpeta. Termínalo o cancélalo antes.", what = what)); }
    let mut args = vec!["-c", if cfg!(windows) { "core.hooksPath=NUL" } else { "core.hooksPath=/dev/null" }, "switch", "-q"];
    // One that is here already with that name is the one that follows it.
    let own = remote.then(|| name.split_once('/').map(|n| n.1)).flatten().filter(|n| say(&root, &["rev-parse", "-q", "--verify", &format!("refs/heads/{n}")]).is_ok());
    if remote && own.is_none() { args.push("--track"); }
    // A name that is gone is not looked for in the servers.
    if !remote { args.push("--no-guess"); }
    args.push(own.unwrap_or(name));
    let ran = raw(&root, &args)?;
    if ran.ok { return Ok(json!({"branch": branch(&root)})); }
    let why = ran.why();
    // The files it names come one a line, after a tab.
    let files: Vec<&str> = why.lines().filter_map(|l| l.strip_prefix('\t')).map(str::trim).take(3).collect();
    Err(if files.is_empty() { let said = server::told(&why); if said == why { tf!("No pude cambiar de rama: {why}", why = why) } else { said } }
        else { tf!("No cambié de rama: tienes cambios sin confirmar en {}, y esa rama los pisaría.", files.join(", ")) })
}
/// Every branch, the last one used first, and every worktree but the folder itself.
pub fn places(folder: &Path) -> Done<Value> {
    let root = root(folder)?;
    let rows = say(&root, &["for-each-ref", "--sort=-committerdate", "--format=%(refname)%09%(symref)", "refs/heads", "refs/remotes"])?;
    let (mut here, mut far) = (vec![], vec![]);
    for row in rows.lines() {
        let (name, to) = row.split_once('\t').unwrap_or((row, ""));
        if !to.is_empty() { continue; }
        if let Some(name) = name.strip_prefix("refs/heads/") { here.push(name.to_owned()) }
        else if let Some(name) = name.strip_prefix("refs/remotes/") { far.push(name.to_owned()) }
    }
    far.retain(|f| f.split_once('/').is_some_and(|(_, name)| !here.iter().any(|h| h == name)));
    let own = crate::process::plain(&root.canonicalize().unwrap_or(root.clone()));
    let mut trees = vec![];
    for part in say(&root, &["worktree", "list", "--porcelain"])?.split("\n\n") {
        let of = |key: &str| part.lines().find_map(|l| l.strip_prefix(key)).map(str::trim);
        let Some(path) = of("worktree ") else { continue };
        if part.lines().any(|l| l == "bare" || l.starts_with("prunable")) { continue; }
        // One that is gone cannot be worked in.
        let Ok(real) = Path::new(path).canonicalize() else { continue };
        if crate::process::plain(&real) == own { continue; }
        let branch = of("branch refs/heads/").map(str::to_owned).unwrap_or_else(|| of("HEAD ").unwrap_or("").chars().take(7).collect());
        trees.push(json!({"root": path, "branch": branch}));
    }
    Ok(json!({"branch": branch(&root), "branches": here, "remote": far, "trees": trees}))
}
fn push(folder: &Path) -> Done<Value> {
    let root = root(folder)?;
    let branch = branch(&root);
    if branch.is_empty() { return Err(t!("No estás en ninguna rama.").into()); }
    if say(&root, &["remote", "get-url", "origin"]).is_err() { return Err(t!("El proyecto no tiene un repositorio remoto.").into()); }
    // Never forced: when the server has something else, it says so.
    let ran = process::run("git", &["push", "-u", "origin", &branch], &root, 600)?;
    if ran.ok { Ok(json!({"branch": branch})) } else { Err(server::told(&ran.why())) }
}

pub fn answer(op: &str, ask: &Value) -> Done<Value> {
    let folder = Path::new(text(ask, "folder"));
    match op {
        "state" => state(folder),
        "commit" => commit(folder, text(ask, "message"), text(ask, "branch")),
        "push" => push(folder),
        "pull" => server::pull(folder).map(|n| json!({"commits": n})),
        "sync" => server::sync(folder).map(|n| json!({"commits": n})),
        "update" => server::update(folder).map(|(n, again)| json!({"commits": n, "again": again})),
        "abort" => server::abort(folder).map(|()| json!({})),
        "switch" => switch(folder, text(ask, "branch"), ask["remote"] == true),
        "places" => places(folder),
        "branch" => fresh(&root(folder)?, text(ask, "name")).map(|name| json!({"branch": name})),
        // Brings a branch or a pull request of the server, to start a copy from it.
        "fetch" => {
            let root = root(folder)?;
            let (from, to) = match ask["number"].as_u64() {
                Some(n) => (format!("refs/pull/{n}/head"), format!("{PULLS}{n}")),
                None => (format!("refs/heads/{}", text(ask, "branch")), format!("refs/remotes/origin/{}", text(ask, "branch"))),
            };
            say(&root, &["check-ref-format", &from]).map_err(|_| t!("Ese nombre de rama no sirve."))?;
            say(&root, &["fetch", "-q", "--no-tags", "origin", &format!("+{from}:{to}")])?;
            Ok(json!({"base": to}))
        }
        // What a model needs to write the message: the summary and the first part of the patch.
        "patch" => {
            let root = root(folder)?;
            let against = if text(ask, "against").is_empty() { "HEAD" } else { text(ask, "against") };
            let stat = say(&root, &["-c", CALM, "diff", "--stat=120", "--no-ext-diff", against])?;
            let patch = say(&root, &["-c", CALM, "diff", "--no-color", "--no-ext-diff", "--no-textconv", "-U2", against])?;
            let new = say(&root, &["ls-files", "--others", "--exclude-standard"])?;
            Ok(json!({"stat": stat, "patch": patch.chars().take(ask["most"].as_u64().unwrap_or(24_000) as usize).collect::<String>(), "new": new.lines().take(60).collect::<Vec<_>>()}))
        }
        _ => Err(t!("No conozco esa operación de git.").into()),
    }
}

#[cfg(test)]
mod git_preferences {
    use super::*;

    #[test]
    fn compatible_and_opt_in() {
        let mut opts: Options = serde_json::from_str("{}").unwrap();
        let id = crate::model::id();
        assert_eq!(opts.prefix, "bruh");
        assert!(!opts.fix);
        assert_eq!(opts.commit("one"), "one");
        assert_eq!(opts.body(&id, "two"), "two");
        opts.coauthor = true;
        opts.link = true;
        let message = opts.commit("one");
        assert_eq!(message, format!("one\n\n{COAUTHOR}"));
        assert_eq!(opts.commit(&message), message);
        assert_eq!(opts.commit(""), "");
        let url = format!("{THREAD}{id}");
        assert_eq!(thread(&url), Some(id.as_str()));
        assert_eq!(thread(&format!("{url}?execute=true")), None);
        assert_eq!(opts.body(&id, "two"), format!("two\n\n[{url}]({url})"));
        assert_eq!(opts.body(&id, &url), url);
    }

    #[test]
    fn a_branch_is_named_in_two_or_three_words() {
        assert_eq!(brief("Arreglar el inicio de sesión"), "arreglar-inicio-sesion");
        assert_eq!(brief("Quiero lo siguiente: que el chat borre sus copias al unir la rama"), "chat-borre-copias");
        assert_eq!(brief("Fix the login of the shop, please"), "fix-login-shop");
        assert_eq!(brief("Grupos"), "grupos");
        // With nothing that says something, what there is; and with no letters of ours, a word that works.
        assert_eq!((brief("quiero que me lo"), brief("修复登录"), brief("")), ("quiero-que-me".into(), "tarea".into(), "tarea".into()));
        assert_eq!(brief("internacionalizacion desinstitucionalizacion ya"), "internacionalizacion");
        assert!(brief(&"a".repeat(90)).len() <= 38);
    }
    #[test]
    fn safe_branch_components() {
        for name in ["bruh", "equipo/qa_1", "pruebas-2"] { assert!(Options::valid_prefix(name)); }
        for name in ["", "-f", "refs//x", "abc.lock", "/a", "a/", "a b", "../a", "a@{b"] { assert!(!Options::valid_prefix(name)); }
    }
}

#[cfg(test)]
mod looking {
    use super::*;
    use std::{fs, time::{Duration, SystemTime}};

    /// Git keeps in the index the date of each file. When one is new and the content is not, `git status` and `git diff` write it down,
    /// and for that they take the lock that a switch of branch needs.
    #[test]
    fn leaves_the_index_alone() {
        let base = std::env::temp_dir().join(format!("bruh-mirar-{}", crate::model::id()));
        let folder = base.join("a/b/proyecto");
        fs::create_dir_all(&folder).unwrap();
        for name in ["uno.txt", "dos.txt"] { fs::write(folder.join(name), "1\n").unwrap(); }
        for args in [&["init", "-q"][..], &["add", "-A"], &["-c", "user.name=B", "-c", "user.email=b@example.com", "commit", "-qm", "x"]] { say(&folder, args).unwrap(); }
        let index = || fs::read(folder.join(".git/index")).unwrap();
        fs::File::options().write(true).open(folder.join("uno.txt")).unwrap().set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
        fs::write(folder.join("dos.txt"), "1\n2\n").unwrap();
        let before = index();
        for op in ["state", "patch", "places"] {
            answer(op, &json!({"folder": folder})).unwrap();
            assert!(index() == before, "{op} wrote the index");
        }
        assert!(dirty(&folder).unwrap() == ["dos.txt"] && index() == before);
        // The one with a new date alone is not a change.
        let all = crate::review::uncommitted(&folder).1.unwrap();
        assert_eq!(all.iter().map(|f| (f.path.as_str(), f.added, f.removed)).collect::<Vec<_>>(), [("dos.txt", 1, 0)]);
        assert_eq!(crate::review::uncommitted_texts(&folder, &all, 3).len(), 1);
        assert!(index() == before, "the panel of changes wrote the index");
        // By itself git does write it: without this, the rest would prove nothing.
        process::run("git", &["status"], &folder, 120).unwrap();
        assert!(index() != before);
        let _ = fs::remove_dir_all(base);
    }
}
