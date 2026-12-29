//! A new project: an empty folder under git, or a repository brought from GitHub or any other server.
use crate::{Done, process, pull};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Repo { pub name: String, pub about: String, pub private: bool }

/// The repositories of the account that `gh` has, the ones pushed last first.
pub fn repos() -> Done<Vec<Repo>> {
    let said = pull::gh(&process::home(), &["api", "user/repos?per_page=100&sort=pushed"])?;
    let all: Vec<Value> = serde_json::from_str(&said).map_err(|_| t!("GitHub contestó algo que no entiendo.").to_owned())?;
    Ok(all.iter().filter_map(|r| Some(Repo { name: r["full_name"].as_str()?.into(), about: r["description"].as_str().unwrap_or("").into(), private: r["private"] == true })).collect())
}

/// A name that can be a folder on the Mac and on Windows.
pub fn named(name: &str) -> bool {
    !name.is_empty() && !name.starts_with(['.', '-']) && !name.ends_with(['.', ' ']) && !name.starts_with(' ')
        && !name.chars().any(|c| c.is_control() || "/\\:<>\"|?*".contains(c))
}

/// The address to clone and the name of its folder, from `owner/repo` or a whole address. Only `https`, `ssh` and `git@`: git
/// has other transports that run programs, and a pasted line must not reach them.
pub fn source(text: &str, ssh: bool) -> Option<(String, String)> {
    let text = text.trim().trim_end_matches('/');
    if text.starts_with('-') || text.chars().any(|c| c.is_whitespace() || c.is_control()) || text.contains("::") { return None; }
    let whole = text.starts_with("https://") || text.starts_with("ssh://") || text.strip_prefix("git@").is_some_and(|r| r.contains(':'));
    let url = if whole { text.to_owned() } else {
        let (owner, repo) = text.split_once('/')?;
        let fine = |s: &str| !s.is_empty() && !s.starts_with(['-', '.']) && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
        let repo = repo.strip_suffix(".git").unwrap_or(repo);
        if !fine(owner) || !fine(repo) { return None; }
        if ssh { format!("git@github.com:{owner}/{repo}.git") } else { format!("https://github.com/{owner}/{repo}.git") }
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

pub fn clone(url: &str, parent: &Path, name: &str) -> Done<PathBuf> {
    let at = free(parent, name)?;
    let to = at.to_string_lossy().into_owned();
    let mut args = vec![];
    // Private ones over HTTPS go with the account of `gh`, also when its git speaks SSH.
    if url.starts_with("https://github.com/") { args.extend(["-c", "credential.https://github.com.helper=!gh auth git-credential"]); }
    args.extend(["clone", "-q", "--", url, &to]);
    // Nobody is there to type a passphrase or to accept a server: it fails and says so.
    let quiet: &[(&str, &str)] = if std::env::var_os("GIT_SSH_COMMAND").is_none() { &[("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")] } else { &[] };
    let ran = process::feed("git", &args, parent, 1800, None, quiet)?;
    if ran.ok { Ok(at) } else { Err(ran.why()) }
}

#[cfg(test)]
mod tests {
    use super::{blank, clone, named, source};
    #[test]
    fn only_addresses_that_cannot_run_anything() {
        assert_eq!(source("ana/bruh", true), Some(("git@github.com:ana/bruh.git".into(), "bruh".into())));
        assert_eq!(source(" ana/bruh.git/ ", false), Some(("https://github.com/ana/bruh.git".into(), "bruh".into())));
        assert_eq!(source("git@gitlab.com:a/b/c.git", false).map(|s| s.1), Some("c".into()));
        assert_eq!(source("https://github.com/a/web", true).map(|s| s.0), Some("https://github.com/a/web".into()));
        for bad in ["", "solo", "-u/x", "ext::sh -c x", "ext::x/y", "file:///etc", "/tmp/repo", "a/..", "https://x/..", "a b/c"] { assert_eq!(source(bad, true), None, "{bad}"); }
        assert!(named("mi web") && !named("../x") && !named(".git") && !named("a:b") && !named(""));
    }
    #[test]
    fn a_blank_one_is_made_and_can_be_cloned() {
        let base = std::env::temp_dir().join(format!("bruh-crear-{}", crate::model::id()));
        let at = blank(&base, "cometa").unwrap();
        assert!(at.join(".git").exists());
        assert!(blank(&base, "cometa").is_err(), "it never writes over one that is there");
        let copy = clone(&at.to_string_lossy(), &base, "copia").unwrap();
        assert!(copy.join(".git").exists());
        assert!(clone("/no/existe", &base, "nada").is_err() && !base.join("nada").exists());
        let _ = std::fs::remove_dir_all(base);
    }
}
