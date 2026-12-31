//! What the server has and the folder does not: looking at it without asking anybody anything, bringing it down, and putting a branch
//! up to date with the main one. Whatever cannot be done whole is undone, and says why.
use super::{branch, count, raw, root, say, trunk};
use crate::{Done, process::{self, Ran}};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Mutex, time::{Duration, Instant}};

/// How often the server is looked at while somebody is looking at the folder, and the most it waits after failing.
const EVERY: Duration = Duration::from_secs(60);
const LATEST: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Copy)]
struct Look { at: Instant, fails: u32, on: bool }
impl Look { fn due(&self) -> bool { !self.on && self.at.elapsed() >= wait(self.fails) } }
/// Which project each folder is of: asking git each time would cost more than what it saves.
static WHOSE: Mutex<Option<HashMap<PathBuf, PathBuf>>> = Mutex::new(None);
fn early(folder: &Path) -> bool {
    let key = WHOSE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|w| w.get(folder).cloned());
    key.is_some_and(|k| LOOKS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|l| l.get(&k)).is_some_and(|l| !l.due()))
}
static LOOKS: Mutex<Option<HashMap<PathBuf, Look>>> = Mutex::new(None);

/// How long to wait for the next look: the more it failed, the longer.
fn wait(fails: u32) -> Duration { if fails == 0 { EVERY } else { (EVERY * 2u32.saturating_pow(fails.min(8) - 1)).min(LATEST) } }

/// Every worktree of a project shares what is known of the server.
fn shared(root: &Path) -> Option<PathBuf> {
    let dir = root.join(say(root, &["rev-parse", "--git-common-dir"]).ok()?);
    Some(dir.canonicalize().unwrap_or(dir))
}
/// The remote its branch goes to, or the usual one.
fn remote(root: &Path) -> Option<String> {
    let named = say(root, &["config", &format!("branch.{}.remote", branch(root))]).ok().filter(|r| !r.is_empty() && r != ".");
    named.or_else(|| say(root, &["remote", "get-url", "origin"]).ok().map(|_| "origin".into()))
}
/// Runs a git that talks to the server and never opens a window nor waits for an answer: this one nobody pressed.
fn quiet(root: &Path, args: &[&str], limit: u64) -> Done<Ran> {
    let ssh = std::env::var("GIT_SSH_COMMAND").ok().or_else(|| say(root, &["config", "core.sshCommand"]).ok()).filter(|c| !c.is_empty()).unwrap_or_else(|| "ssh".into());
    let ssh = format!("{ssh} -o BatchMode=yes -o ConnectTimeout=8");
    let env = [("GIT_TERMINAL_PROMPT", "0"), ("GIT_ASKPASS", ""), ("SSH_ASKPASS", ""), ("GCM_INTERACTIVE", "never"), ("GIT_SSH_COMMAND", ssh.as_str())];
    process::feed("git", args, root, limit, None, &env)
}
/// Asks the server what it has, unless it was asked a moment ago. It moves no branch and no file: only what is known of the others.
/// Says whether it asked and it answered.
pub fn look(folder: &Path, limit: u64) -> bool {
    if early(folder) { return false; }
    let Ok(root) = root(folder) else { return false };
    let Some(key) = shared(&root) else { return false };
    WHOSE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(folder.to_owned(), key.clone());
    let from = remote(&root);
    {
        let mut all = LOOKS.lock().unwrap_or_else(|e| e.into_inner());
        let all = all.get_or_insert_default();
        let old = all.get(&key).copied();
        if old.is_some_and(|l| !l.due()) { return false; }
        all.insert(key.clone(), Look { at: Instant::now(), fails: old.map_or(0, |l| l.fails), on: from.is_some() });
    }
    // With no server there is nothing to look at, and it is not asked again for a while.
    let Some(from) = from else { return false };
    // `FETCH_HEAD` belongs to whoever is working there.
    let ok = quiet(&root, &["fetch", "-q", "--no-tags", "--no-write-fetch-head", "--no-recurse-submodules", "--", &from], limit).is_ok_and(|r| r.ok);
    let mut all = LOOKS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = all.get_or_insert_default().get_mut(&key) { *l = Look { at: Instant::now(), fails: if ok { 0 } else { l.fails + 1 }, on: false }; }
    ok
}

/// What git was left doing half way. A folder that looks clean may keep the changes of the user inside one of these.
pub fn paused(folder: &Path) -> Option<&'static str> {
    let dir = folder.join(say(folder, &["rev-parse", "--absolute-git-dir"]).ok()?);
    [("rebase-merge", "rebase"), ("rebase-apply", "rebase"), ("MERGE_HEAD", "merge"), ("CHERRY_PICK_HEAD", "cherry-pick"), ("REVERT_HEAD", "revert"), ("sequencer", "cherry-pick"), ("BISECT_LOG", "bisect")]
        .into_iter().find(|(file, _)| dir.join(file).exists()).map(|(_, what)| what)
}
/// Goes back to how it was before that.
pub(super) fn abort(folder: &Path) -> Done<()> {
    let root = root(folder)?;
    match paused(&root) {
        None => Ok(()),
        Some("bisect") => say(&root, &["bisect", "reset"]).map(|_| ()),
        Some(what) => say(&root, &[what, "--abort"]).map(|_| ()),
    }
}

/// Files with changes git knows, which a union would have to go through. New ones do not get in its way.
fn loose(root: &Path) -> Done<bool> { raw(root, &["diff", "--quiet", "--no-ext-diff", "HEAD"]).map(|r| !r.ok) }
fn ready(folder: &Path) -> Done<(PathBuf, String)> {
    let root = root(folder)?;
    if let Some(what) = paused(&root) { return Err(tf!("Hay un {what} a medias en esta carpeta. Termínalo o cancélalo antes.", what = what)); }
    let branch = branch(&root);
    if branch.is_empty() { return Err(t!("No estás en ninguna rama.").into()); }
    Ok((root, branch))
}
fn upstream(root: &Path) -> Option<String> { say(root, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]).ok().filter(|u| !u.is_empty()) }
fn head(root: &Path) -> Done<String> { say(root, &["rev-parse", "HEAD"]) }

/// What went wrong, in the words of whoever has to do something about it.
pub(super) fn told(why: &str) -> String {
    let files = || why.lines().filter_map(|l| l.strip_prefix('\t')).map(str::trim).filter(|l| !l.is_empty()).take(3).collect::<Vec<_>>().join(", ");
    let has = |all: &[&str]| all.iter().any(|w| why.contains(w));
    if has(&["would be overwritten by"]) { tf!("Tienes cambios sin confirmar en {}. Confírmalos antes.", files()) }
    else if has(&["Not possible to fast-forward", "have diverged", "divergent branches"]) { t!("Tu rama y la del servidor tienen commits distintos. Usa «Sincronizar».").into() }
    else if has(&["[rejected]", "non-fast-forward", "fetch first"]) { t!("El servidor tiene commits que aquí no están. Bájalos y vuelve a subir.").into() }
    else if has(&["protected branch", "GH006", "GH013"]) { t!("Esa rama está protegida en el servidor. Sube los cambios en otra y abre una pull request.").into() }
    else if has(&["Permission denied", "Authentication failed", "could not read Username", "Repository not found", "access rights"]) { t!("El servidor no te dejó entrar. Revisa tu clave SSH o tu sesión de GitHub.").into() }
    else if has(&["Could not resolve host", "Connection timed out", "Network is unreachable", "Operation timed out"]) { t!("No pude llegar al servidor. Revisa la conexión.").into() }
    else if has(&["index.lock"]) { t!("Otro git está trabajando en esta carpeta. Espera un momento.").into() }
    else if let Some(at) = why.split_once("already used by worktree at '").or_else(|| why.split_once("already checked out at '")).and_then(|(_, r)| r.split_once('\'')).map(|r| r.0) { tf!("Esa rama ya está abierta en otro worktree: {}", at) }
    else { why.to_owned() }
}
/// The files two branches changed in the same place. Read before going back, as nothing of it is left after.
fn clashes(root: &Path) -> Vec<String> { say(root, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default().lines().map(str::to_owned).collect() }
/// Runs a union that may stop half way. If it does, the folder goes back to how it was, and the files that clash are told.
fn whole(root: &Path, args: &[&str]) -> Done<()> {
    let ran = process::run("git", args, root, 600)?;
    if ran.ok { return Ok(()); }
    let files = clashes(root);
    abort(root)?;
    Err(if files.is_empty() { told(&ran.why()) } else { format!("{} {}. {}", t!("Chocan los cambios de"), files.iter().take(4).cloned().collect::<Vec<_>>().join(", "), t!("Dejé la rama como estaba.")) })
}
/// Whether that is what stopped it: a model can settle it.
pub fn clashed(why: &str) -> bool { [bruh_lang::Lang::Es, bruh_lang::Lang::En, bruh_lang::Lang::Zh].into_iter().any(|l| why.starts_with(bruh_lang::in_lang(l, "Chocan los cambios de"))) }

/// Brings down what the server has of this branch. Only forward: with commits on both sides it moves nothing.
pub(super) fn pull(folder: &Path) -> Done<usize> {
    let (root, _) = ready(folder)?;
    if upstream(&root).is_none() { return Err(t!("Esta rama todavía no está en el servidor.").into()); }
    let was = head(&root)?;
    // Never cut half way: it would leave the files of two versions.
    let ran = process::run("git", &["pull", "-q", "--ff-only", "--no-rebase"], &root, 1800)?;
    if !ran.ok { return Err(told(&ran.why())); }
    Ok(count(&root, &format!("{was}..HEAD")) as usize)
}
/// With commits here and there: the ones of here, which nobody has seen, go after the ones of the server.
pub(super) fn sync(folder: &Path) -> Done<usize> {
    let (root, _) = ready(folder)?;
    let Some(up) = upstream(&root) else { return Err(t!("Esta rama todavía no está en el servidor.").into()) };
    if loose(&root)? { return Err(t!("Confirma tus cambios antes de sincronizar.").into()); }
    let from = remote(&root).ok_or(t!("El proyecto no tiene un repositorio remoto."))?;
    let ran = process::run("git", &["fetch", "-q", "--no-tags", "--", &from], &root, 600)?;
    if !ran.ok { return Err(told(&ran.why())); }
    let down = count(&root, &format!("HEAD..{up}")) as usize;
    if down > 0 { whole(&root, &["-c", "rebase.autoStash=false", "rebase", "-q", &up])?; }
    Ok(down)
}
/// The main branch as it is in the server, or here when there is no server.
pub fn main_ref(root: &Path) -> Option<String> {
    let trunk = trunk(root);
    [format!("refs/remotes/origin/{trunk}"), format!("refs/heads/{trunk}")].into_iter().find(|r| say(root, &["rev-parse", "-q", "--verify", r]).is_ok())
}
/// Whether somebody else may have the commits of this branch: then they are not written again.
fn seen(root: &Path) -> bool { upstream(root).is_some() || say(root, &["rev-parse", "-q", "--verify", &format!("refs/remotes/origin/{}", branch(root))]).is_ok() }
/// Puts in this branch what the main one has that it does not. One nobody has seen is written again on top of it (a rebase), and its
/// history stays in one line. One that is in the server is joined with it (a merge), so that nothing has to be forced there.
pub(super) fn update(folder: &Path) -> Done<(usize, bool)> {
    let (root, name) = ready(folder)?;
    if name == trunk(&root) { return pull(folder).map(|n| (n, false)); }
    if loose(&root)? { return Err(t!("Confirma tus cambios antes de actualizar la rama.").into()); }
    // Pressed by the user: it is asked now. Without a connection, with what is known.
    if let Some(from) = remote(&root) { let _ = quiet(&root, &["fetch", "-q", "--no-tags", "--no-write-fetch-head", "--", &from], 60); }
    let Some(main) = main_ref(&root) else { return Err(t!("No encuentro la rama principal.").into()) };
    let over = count(&root, &format!("HEAD..{main}")) as usize;
    if over == 0 { return Ok((0, false)); }
    let again = !seen(&root);
    if again { whole(&root, &["-c", "rebase.autoStash=false", "rebase", "-q", &main])?; } else { whole(&root, &["merge", "-q", "--no-edit", "--no-autostash", &main])?; }
    Ok((over, again))
}
/// The commit a new worktree begins at when the folder is behind its server and has nothing of its own: the newest one.
pub(crate) fn newest(root: &Path) -> Option<String> {
    look(root, 8);
    let up = upstream(root)?;
    let clean = super::dirty(root).is_ok_and(|d| d.is_empty()) && paused(root).is_none();
    let behind = clean && count(root, &format!("{up}..HEAD")) == 0 && count(root, &format!("HEAD..{up}")) > 0;
    behind.then(|| say(root, &["rev-parse", &format!("{up}^{{commit}}")]).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    struct Bench(PathBuf);
    impl Drop for Bench { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    fn git(at: &Path, args: &[&str]) { say(at, args).unwrap_or_else(|why| panic!("git {args:?}: {why}")); }
    fn commit(at: &Path, file: &str, words: &str) { fs::write(at.join(file), words).unwrap(); git(at, &["add", "."]); git(at, &["commit", "-qm", file]); }
    /// A server and two people that work with it.
    fn bench() -> (Bench, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("bruh-servidor-{}", crate::model::id()));
        let (server, one, two) = (base.join("server"), base.join("one"), base.join("two"));
        fs::create_dir_all(&server).unwrap();
        git(&server, &["init", "-q", "--bare", "-b", "main"]);
        for at in [&one, &two] {
            git(&base, &["clone", "-q", "server", at.file_name().unwrap().to_str().unwrap()]);
            for (k, v) in [("user.name", "Prueba"), ("user.email", "prueba@localhost.invalid"), ("commit.gpgsign", "false"), ("core.autocrlf", "false")] { git(at, &["config", k, v]); }
            if at == &one { git(at, &["switch", "-qc", "main"]); commit(at, "a", "1\n"); git(at, &["push", "-qu", "origin", "main"]); git(at, &["remote", "set-head", "origin", "main"]); }
        }
        (Bench(base), one, two)
    }
    #[test]
    fn it_waits_longer_each_time_it_fails() {
        assert_eq!((wait(0), wait(1), wait(2)), (EVERY, EVERY, EVERY * 2));
        assert_eq!((wait(30), wait(u32::MAX)), (LATEST, LATEST));
    }
    #[test]
    fn what_the_server_has_comes_down_forward_or_not_at_all() {
        let (_b, one, two) = bench();
        commit(&two, "b", "2\n"); git(&two, &["push", "-q"]);
        assert!(look(&one, 20));
        assert!(!look(&one, 20), "se acaba de mirar");
        assert_eq!(count(&one, "HEAD..@{u}"), 1);
        assert_eq!(pull(&one), Ok(1));
        // Commits on both sides.
        commit(&two, "c", "3\n"); git(&two, &["push", "-q"]);
        commit(&one, "d", "4\n");
        let was = head(&one).unwrap();
        assert!(pull(&one).is_err() && head(&one).unwrap() == was);
        assert_eq!(sync(&one), Ok(1));
        assert_eq!((count(&one, "@{u}..HEAD"), count(&one, "HEAD..@{u}")), (1, 0));
        assert!(say(&one, &["log", "--merges", "--format=%h"]).unwrap().is_empty(), "en una sola línea");
    }
    #[test]
    fn a_clash_leaves_all_as_it_was_and_says_where() {
        let (_b, one, two) = bench();
        commit(&two, "a", "dos\n"); git(&two, &["push", "-q"]);
        commit(&one, "a", "uno\n");
        let was = head(&one).unwrap();
        let why = sync(&one).unwrap_err();
        assert!(clashed(&why) && why.contains('a'), "{why}");
        assert_eq!((head(&one).unwrap(), paused(&one), fs::read_to_string(one.join("a")).unwrap()), (was, None, "uno\n".to_owned()));
        assert!(!clashed("No pude llegar al servidor."));
        // With changes of the user it is not even tried.
        fs::write(one.join("a"), "suelto\n").unwrap();
        assert!(!clashed(&sync(&one).unwrap_err()) && fs::read_to_string(one.join("a")).unwrap() == "suelto\n");
    }
    #[test]
    fn a_branch_nobody_saw_is_written_again_and_one_in_the_server_is_joined() {
        let (_b, one, two) = bench();
        git(&one, &["switch", "-qc", "mia"]); commit(&one, "mio", "x\n");
        commit(&two, "b", "2\n"); git(&two, &["push", "-q"]);
        assert_eq!(update(&one), Ok((1, true)));
        assert!(say(&one, &["log", "--merges", "--format=%h"]).unwrap().is_empty() && one.join("b").exists() && one.join("mio").exists());
        assert_eq!(update(&one), Ok((0, false)));
        git(&one, &["push", "-qu", "origin", "mia"]);
        commit(&two, "c", "3\n"); git(&two, &["push", "-q"]);
        let was = head(&one).unwrap();
        assert_eq!(update(&one), Ok((1, false)));
        assert!(raw(&one, &["merge-base", "--is-ancestor", &was, "HEAD"]).unwrap().ok, "lo que ya vieron sigue ahí");
        git(&one, &["push", "-q"]);
    }
    #[test]
    fn what_was_left_half_way_is_seen_and_can_be_undone() {
        let (_b, one, _) = bench();
        git(&one, &["switch", "-qc", "otra"]); commit(&one, "a", "otra\n");
        git(&one, &["switch", "-q", "main"]); commit(&one, "a", "main\n");
        assert!(!raw(&one, &["merge", "otra"]).unwrap().ok);
        assert_eq!(paused(&one), Some("merge"));
        assert!(pull(&one).unwrap_err().contains("merge"));
        abort(&one).unwrap();
        assert_eq!((paused(&one), fs::read_to_string(one.join("a")).unwrap().as_str()), (None, "main\n"));
        assert!(!raw(&one, &["rebase", "otra"]).unwrap().ok);
        assert_eq!(paused(&one), Some("rebase"));
        abort(&one).unwrap();
        assert_eq!(paused(&one), None);
    }
    #[test]
    fn a_worktree_begins_at_the_newest_only_when_nothing_is_lost() {
        let (_b, one, two) = bench();
        commit(&two, "b", "2\n"); git(&two, &["push", "-q"]);
        let new = newest(&one).expect("va por detrás y está limpia");
        assert_eq!(new, head(&two).unwrap());
        fs::write(one.join("a"), "suelto\n").unwrap();
        assert_eq!(newest(&one), None);
        git(&one, &["checkout", "-q", "--", "a"]);
        commit(&one, "mio", "x\n");
        assert_eq!(newest(&one), None);
    }
    #[test]
    fn what_git_says_is_told_in_plain_words() {
        assert!(told("error: Your local changes to the following files would be overwritten by checkout:\n\tsrc/a.rs\n\tb\nAborting").contains("src/a.rs, b"));
        assert!(told(" ! [rejected]  main -> main (fetch first)").contains("Bájalos"));
        assert!(told("fatal: 'x' is already used by worktree at '/tmp/w'").contains("/tmp/w"));
        assert_eq!(told("algo raro"), "algo raro");
    }
}
