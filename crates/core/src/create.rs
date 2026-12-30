//! A new project: an empty folder under git, or a repository brought from GitHub or any other server.
use crate::{Done, process, pull};
use serde_json::Value;
use std::{collections::HashMap, path::{Path, PathBuf}, sync::atomic::{AtomicBool, AtomicU32, Ordering}, sync::Arc};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Repo {
    /// With its owner: `ana/cometa`.
    pub name: String,
    pub about: String,
    pub private: bool,
    /// It is of the account itself, not of an organization or of someone who shares it.
    pub mine: bool,
    pub stars: u64,
    pub language: String,
    /// When something was last pushed to it, in seconds. 0 when it is not known.
    pub pushed: f64,
}
impl Repo {
    /// Its owner and its own name.
    pub fn parts(&self) -> (&str, &str) { self.name.split_once('/').unwrap_or(("", &self.name)) }
}

/// The repositories of the account that `gh` has, the ones pushed last first.
pub fn repos() -> Done<Vec<Repo>> {
    read(&pull::gh(&process::home(), &["api", "user/repos?per_page=100&sort=pushed"]).map_err(|why| match why {
        why if why.contains("error connecting") || why.contains("dial tcp") => t!("No hay conexión con GitHub.").into(),
        // The session it had is no longer good.
        why if why.contains("HTTP 401") => t!("Entra en GitHub con «gh auth login».").into(),
        why => why,
    })?)
}
/// What GitHub says of them. Only the name is needed: the rest may be missing.
fn read(said: &str) -> Done<Vec<Repo>> {
    let all: Vec<Value> = serde_json::from_str(said).map_err(|_| t!("GitHub contestó algo que no entiendo.").to_owned())?;
    Ok(all.iter().filter_map(|r| Some(Repo {
        name: r["full_name"].as_str()?.into(),
        about: r["description"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" "),
        private: r["private"] == true,
        // Nobody else can manage what is of a person, so this tells whose it is without asking who the account is.
        mine: r["owner"]["type"] == "User" && r["permissions"]["admin"] == true,
        stars: r["stargazers_count"].as_u64().unwrap_or(0),
        language: r["language"].as_str().unwrap_or("").into(),
        pushed: r["pushed_at"].as_str().and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok()).map_or(0.0, |d| d.timestamp() as f64),
    })).collect())
}

/// The ones that have what is written, by their places in the list: first by their name, then by what they say they are. An address
/// of GitHub finds its own.
pub fn matching(all: &[Repo], typed: &str) -> Vec<usize> {
    let typed = slug(typed).unwrap_or_else(|| typed.trim().to_lowercase());
    let named = |r: &Repo| r.name.to_lowercase().contains(&typed);
    let mut found: Vec<usize> = (0..all.len()).filter(|&i| named(&all[i])).collect();
    // An address names one: what others say of themselves has nothing to do with it.
    if !typed.is_empty() && !typed.contains('/') { found.extend((0..all.len()).filter(|&i| !named(&all[i]) && all[i].about.to_lowercase().contains(&typed))); }
    found
}

/// `owner/repo`, in small letters, of a whole address of GitHub. They are the same whatever their capitals.
pub fn slug(url: &str) -> Option<String> {
    let url = url.trim();
    let path = ["https://github.com/", "http://github.com/", "git@github.com:", "ssh://git@github.com/", "ssh://git@ssh.github.com:443/"].iter().find_map(|start| url.strip_prefix(start))
        // With the account in it, as some programs leave it.
        .or_else(|| url.strip_prefix("https://").and_then(|r| r.split_once('@')).and_then(|(_, r)| r.strip_prefix("github.com/")))?;
    // The address of a page inside it names it too.
    let mut parts = path.split(['/', '?', '#']);
    let (owner, repo) = (parts.next()?, parts.next()?);
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    (fine(owner) && fine(repo)).then(|| format!("{owner}/{repo}").to_lowercase())
}
fn fine(s: &str) -> bool { !s.is_empty() && !s.starts_with(['-', '.']) && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) }

/// Where `origin` points in the settings of a repository.
fn origin(config: &str) -> Option<&str> {
    let mut inside = false;
    config.lines().map(str::trim).find_map(|line| {
        if line.starts_with('[') { inside = line == "[remote \"origin\"]"; return None; }
        if !inside { return None; }
        line.split_once('=').filter(|(key, _)| key.trim().eq_ignore_ascii_case("url")).map(|(_, url)| url.trim())
    })
}
/// Which repositories of GitHub are already in these folders, and where: by the address each one was cloned from, never by its name.
pub fn cloned(folders: &[String]) -> HashMap<String, String> {
    let mut found = HashMap::new();
    // A worktree has a file there and not a folder: the project is where it came from.
    for folder in folders { if let Some(slug) = std::fs::read_to_string(Path::new(folder).join(".git").join("config")).ok().as_deref().and_then(origin).and_then(slug) { found.entry(slug).or_insert_with(|| folder.clone()); } }
    found
}

/// A name that can be a folder on the Mac and on Windows.
pub fn named(name: &str) -> bool {
    !name.is_empty() && !name.starts_with(['.', '-']) && !name.ends_with(['.', ' ']) && !name.starts_with(' ')
        && !name.chars().any(|c| c.is_control() || "/\\:<>\"|?*".contains(c))
}

/// The address to clone and the name of its folder, from `owner/repo` or a whole address. Only `https`, `ssh` and `git@`: git
/// has other transports that run programs, and a pasted line must not reach them. What is of GitHub goes the way that was chosen,
/// however it was written: the address of the browser is always the one of the web.
pub fn source(text: &str, ssh: bool) -> Option<(String, String)> {
    let text = text.trim().trim_end_matches('/');
    if text.starts_with('-') || text.chars().any(|c| c.is_whitespace() || c.is_control()) || text.contains("::") { return None; }
    let whole = text.starts_with("https://") || text.starts_with("ssh://") || text.strip_prefix("git@").is_some_and(|r| r.contains(':'));
    let of_github = if whole { slug(text).and_then(|slug| {
        // As it was written: the folder takes its name with its capitals.
        let at = text.to_lowercase().find(&slug)?;
        text.get(at..at + slug.len())
    }) } else { Some(text) };
    let url = match of_github {
        None => text.to_owned(),
        Some(short) => {
            let (owner, repo) = short.split_once('/')?;
            let repo = repo.strip_suffix(".git").unwrap_or(repo);
            if !fine(owner) || !fine(repo) { return None; }
            if ssh { format!("git@github.com:{owner}/{repo}.git") } else { format!("https://github.com/{owner}/{repo}.git") }
        }
    };
    let last = url.rsplit(['/', ':']).next()?;
    let name = last.strip_suffix(".git").unwrap_or(last).to_owned();
    named(&name).then_some((url, name))
}

/// Where it goes, only if nothing is there yet.
fn free(parent: &Path, name: &str) -> Done<PathBuf> {
    if !named(name) { return Err(t!("Ese nombre no sirve para una carpeta.").into()); }
    let at = parent.join(name);
    if at.symlink_metadata().is_ok() { return Err(tf!("Ya hay una carpeta «{name}».", name = name)); }
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    Ok(at)
}

pub fn blank(parent: &Path, name: &str) -> Done<PathBuf> {
    let at = free(parent, name)?;
    std::fs::create_dir(&at).map_err(|e| e.to_string())?;
    let ran = process::run("git", &["init", "-q", "-b", "main"], &at, 60)?;
    if !ran.ok { return Err(ran.why()); }
    // A first commit, so there is a branch to work from. Without a name in git it stays without one.
    let none = if cfg!(windows) { "core.hooksPath=NUL" } else { "core.hooksPath=/dev/null" };
    let _ = process::run("git", &["-c", "commit.gpgsign=false", "-c", none, "commit", "-q", "--allow-empty", "-m", "Inicio"], &at, 60);
    Ok(at)
}

/// How a clone goes, to look at it and to stop it from another thread.
#[derive(Clone, Debug, Default)]
pub struct Going { part: Arc<AtomicU32>, stop: Arc<AtomicBool> }
impl Going {
    /// From 0 to 1. It never goes back.
    pub fn part(&self) -> f32 { self.part.load(Ordering::Relaxed) as f32 / 1000.0 }
    pub fn at(&self, part: f32) { self.part.fetch_max((part.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed); }
    pub fn stop(&self) { self.stop.store(true, Ordering::Relaxed); }
    /// The same one, and not another that goes at the same time.
    pub fn is(&self, other: &Going) -> bool { Arc::ptr_eq(&self.part, &other.part) }
    pub fn stopped(&self) -> bool { self.stop.load(Ordering::Relaxed) }
}
/// How far a line of git says it is. What it brings is nearly all of the wait, and the rest is done here.
fn far(line: &str) -> Option<f32> {
    let (what, rest) = line.trim().split_once(':')?;
    let (from, long) = match what { "Receiving objects" => (0.0, 0.85), "Resolving deltas" => (0.85, 0.1), "Updating files" => (0.95, 0.05), _ => return None };
    Some(from + long * rest.split_once('%')?.0.trim().parse::<f32>().ok()? / 100.0)
}
/// Why git could not, in words that say what to do. What is not known goes as git says it, without how far it was.
fn why(said: &str) -> String {
    let has = |words: &[&str]| words.iter().any(|w| said.contains(w));
    if has(&["Permission denied (publickey", "Host key verification failed", "sign_and_send_pubkey"]) { return t!("GitHub no aceptó tu clave SSH. Prueba con HTTPS.").into(); }
    if has(&["Could not resolve host", "Network is unreachable", "Operation timed out", "Connection timed out", "Failed to connect", "Couldn't connect"]) { return t!("No hay conexión con el servidor.").into(); }
    if has(&["Repository not found", "repository not found"]) { return t!("No existe o tu cuenta no puede verlo.").into(); }
    if has(&["could not read Username", "Authentication failed"]) { return t!("El servidor pide una cuenta que no tengo.").into(); }
    if has(&["No space left on device"]) { return t!("No queda espacio en el disco.").into(); }
    let lines: Vec<&str> = said.split(['\n', '\r']).map(str::trim).filter(|l| !l.is_empty() && !l.contains("% (") && !l.starts_with("Cloning into")).collect();
    let bad: Vec<&str> = lines.iter().copied().filter(|l| l.starts_with("fatal:") || l.starts_with("error:")).map(|l| l[6..].trim()).collect();
    process::tail(&if bad.is_empty() { lines } else { bad }.join(" "), 300)
}

pub fn clone(url: &str, parent: &Path, name: &str, going: &Going) -> Done<PathBuf> {
    let at = free(parent, name)?;
    let to = at.to_string_lossy().into_owned();
    let mut args = vec![];
    // Private ones over HTTPS go with the account of `gh`, also when its git speaks SSH.
    if url.starts_with("https://github.com/") { args.extend(["-c", "credential.https://github.com.helper=!gh auth git-credential"]); }
    args.extend(["clone", "--progress", "--", url, &to]);
    // Nobody is there to type a passphrase or to accept a server: it fails and says so.
    let quiet: &[(&str, &str)] = if std::env::var_os("GIT_SSH_COMMAND").is_none() { &[("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")] } else { &[] };
    let (told, mut line) = (going.clone(), Vec::new());
    let hear = move |piece: &[u8]| for byte in piece {
        // It writes over the same line, and a piece may end in the middle of one.
        if matches!(byte, b'\r' | b'\n') { if let Some(part) = far(&String::from_utf8_lossy(&line)) { told.at(part); } line.clear(); } else { line.push(*byte); }
    };
    match process::overheard("git", &args, parent, 1800, None, quiet, &|| going.stopped(), hear) {
        Ok(ran) if ran.ok => Ok(at),
        Ok(ran) => Err(why(&ran.err)),
        // Stopped half way it takes away what it had made. On Windows it is ended before it can: nothing was here a moment ago.
        Err(why) => { let _ = std::fs::remove_dir_all(&at); Err(why) }
    }
}

#[cfg(test)]
mod tests {
    use super::{Going, Repo, blank, clone, cloned, far, matching, named, origin, read, slug, source, why};
    #[test]
    fn only_addresses_that_cannot_run_anything() {
        assert_eq!(source("ana/bruh", true), Some(("git@github.com:ana/bruh.git".into(), "bruh".into())));
        assert_eq!(source(" ana/bruh.git/ ", false), Some(("https://github.com/ana/bruh.git".into(), "bruh".into())));
        assert_eq!(source("git@gitlab.com:a/b/c.git", false).map(|s| s.1), Some("c".into()));
        assert_eq!(source("https://gitlab.com/a/web", true).map(|s| s.0), Some("https://gitlab.com/a/web".into()));
        for bad in ["", "solo", "-u/x", "ext::sh -c x", "ext::x/y", "file:///etc", "/tmp/repo", "a/..", "https://x/..", "a b/c", "a/b/c"] { assert_eq!(source(bad, true), None, "{bad}"); }
        assert!(named("mi web") && !named("../x") && !named(".git") && !named("a:b") && !named(""));
    }
    #[test]
    fn what_is_of_github_goes_the_way_that_was_chosen() {
        let ssh = Some(("git@github.com:Ana/Web.git".to_owned(), "Web".to_owned()));
        for written in ["https://github.com/Ana/Web", "https://github.com/Ana/Web/tree/main/src", "https://github.com/Ana/Web.git", "git@github.com:Ana/Web.git", "Ana/Web"] { assert_eq!(source(written, true), ssh, "{written}"); }
        assert_eq!(source("git@github.com:Ana/Web.git", false).map(|s| s.0), Some("https://github.com/Ana/Web.git".into()));
    }
    #[test]
    fn what_github_says_is_read_and_what_is_missing_does_not_matter() {
        let all = read(r#"[
            {"full_name": "ana/cometa", "description": "Un  reproductor\nde música", "private": false, "stargazers_count": 1280, "language": "Rust", "pushed_at": "2026-12-29T10:00:00Z", "owner": {"type": "User"}, "permissions": {"admin": true}},
            {"full_name": "estudio/atlas", "description": null, "private": true, "stargazers_count": 0, "language": null, "pushed_at": null, "owner": {"type": "Organization"}, "permissions": {"admin": true}},
            {"full_name": "luis/notas"}, {"id": 3}]"#).unwrap();
        assert_eq!(all[0], Repo { name: "ana/cometa".into(), about: "Un reproductor de música".into(), private: false, mine: true, stars: 1280, language: "Rust".into(), pushed: 1_798_538_400.0 });
        assert_eq!(all[1], Repo { name: "estudio/atlas".into(), private: true, ..Repo::default() });
        assert_eq!((all.len(), all[2].parts(), all[2].mine), (3, ("luis", "notas"), false));
        assert!(read("{}").is_err() && read("no es json").is_err() && read("[]").unwrap().is_empty());
    }
    #[test]
    fn it_finds_by_the_name_first_and_then_by_what_it_is() {
        let repo = |name: &str, about: &str| Repo { name: name.into(), about: about.into(), ..Repo::default() };
        let all = [repo("ana/portafolio", "La web de Cometa"), repo("ana/Cometa", "Música"), repo("estudio/atlas", "")];
        assert_eq!(matching(&all, "  "), [0, 1, 2]);
        assert_eq!(matching(&all, "COMETA"), [1, 0]);
        assert_eq!(matching(&all, "estudio/"), [2]);
        assert_eq!(matching(&all, "https://github.com/ana/cometa.git"), [1]);
        assert!(matching(&all, "nada").is_empty());
    }
    #[test]
    fn one_that_is_here_is_known_by_where_it_came_from() {
        assert_eq!(slug("git@github.com:Ana/Bruh.git").as_deref(), Some("ana/bruh"));
        for same in ["https://github.com/ana/bruh", "ssh://git@github.com/ana/bruh.git", "https://x-token@github.com/ana/bruh.git", "https://github.com/ana/bruh/pulls?q=1"] { assert_eq!(slug(same).as_deref(), Some("ana/bruh"), "{same}"); }
        for other in ["https://gitlab.com/ana/bruh", "https://github.com/ana", "ana/bruh", "https://github.com.example.com/a/b", ""] { assert_eq!(slug(other), None, "{other}"); }
        let config = "[core]\n\tbare = false\n[remote \"fuente\"]\n\turl = git@github.com:otro/bruh.git\n[remote \"origin\"]\n\tfetch = +refs/*\n\turl = git@github.com:ana/bruh.git\n[branch \"main\"]\n\tremote = origin\n";
        assert_eq!(origin(config), Some("git@github.com:ana/bruh.git"));
        assert_eq!(origin("[core]\n"), None);
        let base = std::env::temp_dir().join(format!("bruh-clonados-{}", crate::model::id()));
        // Its folder has another name, and one with the name but from nowhere does not count.
        for (folder, config) in [("renombrado", config), ("bruh", "[core]\n")] { std::fs::create_dir_all(base.join(folder).join(".git")).unwrap(); std::fs::write(base.join(folder).join(".git/config"), config).unwrap(); }
        let folders: Vec<String> = ["bruh", "renombrado", "nada"].iter().map(|f| base.join(f).to_string_lossy().into_owned()).collect();
        let found = cloned(&folders);
        assert_eq!((found.len(), found.get("ana/bruh")), (1, Some(&folders[1])));
        let _ = std::fs::remove_dir_all(base);
    }
    #[test]
    fn it_says_how_far_it_is_and_what_went_wrong() {
        assert_eq!(far("Receiving objects: 100% (12/12), 1.2 MiB | 3 MiB/s"), Some(0.85));
        assert_eq!(far("Receiving objects:  50% (6/12)"), Some(0.425));
        assert!(far("Resolving deltas:  50% (1/2)").is_some_and(|p| (p - 0.9).abs() < 1e-5));
        assert_eq!((far("remote: Counting objects:  50% (1/2)"), far("Cloning into 'x'..."), far("")), (None, None, None));
        let going = Going::default();
        going.at(0.6); going.at(0.2);
        assert_eq!(going.part(), 0.6);
        assert!(why("git@github.com: Permission denied (publickey).\r\nfatal: Could not read from remote repository.").contains("HTTPS"));
        assert_eq!(why("Cloning into 'x'...\nReceiving objects:  10% (1/10)\rfatal: algo raro\n"), "algo raro");
    }
    #[test]
    fn a_blank_one_is_made_and_can_be_cloned() {
        let base = std::env::temp_dir().join(format!("bruh-crear-{}", crate::model::id()));
        let at = blank(&base, "cometa").unwrap();
        assert!(at.join(".git").exists());
        assert!(blank(&base, "cometa").is_err(), "it never writes over one that is there");
        let from = at.to_string_lossy();
        let copy = clone(&from, &base, "copia", &Going::default()).unwrap();
        assert!(copy.join(".git").exists());
        assert!(clone("/no/existe", &base, "nada", &Going::default()).is_err() && !base.join("nada").exists());
        // One that was stopped leaves nothing behind, and what was there before it stays.
        let stopped = Going::default();
        stopped.stop();
        assert!(clone(&from, &base, "parado", &stopped).is_err() && !base.join("parado").exists());
        assert!(clone(&from, &base, "copia", &stopped).is_err() && copy.join(".git").exists());
        let _ = std::fs::remove_dir_all(base);
    }
}
