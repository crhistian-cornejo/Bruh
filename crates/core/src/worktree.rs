//! Copies of a project where a task works apart, each with a branch of its own. They are worktrees of the project's git, so
//! they share its history and take little room, and nothing the user has open changes until the work is brought back.
use crate::{Done, builds, cloud, git::{self, raw, say}, process, text};
use serde_json::{Value, json};
use std::{fs, path::{Path, PathBuf}};

/// Its place: a folder without spaces and out of any synced one, since a build writes thousands of files.
fn home(ask: &Value) -> PathBuf {
    match text(ask, "home") {
        "" => process::home().join(".bruh").join("copias"),
        home => process::plain(Path::new(home)),
    }
}
/// Two projects with the same name do not share a folder.
pub(crate) fn mark(path: &Path) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in path.to_string_lossy().bytes() { hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3); }
    format!("{:06x}", hash & 0xff_ffff)
}
/// All there is in a folder as a tree of git, new files included, without touching its index.
pub(crate) fn tree(folder: &Path) -> Done<String> { photo(folder, false) }
/// `here`: without what is only in the cloud, which stays as it was committed: reading it could wait forever. Only to begin a
/// copy. What decides whether a copy can go has to see every file.
fn photo(folder: &Path, here: bool) -> Done<String> {
    let index = std::env::temp_dir().join(format!("bruh-indice-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let env = [("GIT_INDEX_FILE", index.to_string_lossy().into_owned())];
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let work = || -> Done<String> {
        let run = |args: &[&str], input: Option<&[u8]>| { let ran = process::feed("git", args, folder, 120, input, &env)?; if ran.ok { Ok(ran) } else { Err(ran.why()) } };
        // What git knows already has not to be read again, which in a big project takes seconds each time.
        if !known(folder, &index) || run(&["read-tree", "--reset", "HEAD"], None).is_err() {
            let _ = fs::remove_file(&index);
            run(&["read-tree", "HEAD"], None)?;
        }
        let away = if here { cloud::among(folder, &run(&cloud::LIST, None)?.out) } else { vec![] };
        if away.is_empty() { run(&["add", "-A"], None)?; } else { run(&cloud::BUT, Some(&cloud::but(away.iter().map(|a| &a.1))))?; }
        Ok(run(&["write-tree"], None)?.text())
    };
    let done = work();
    let _ = fs::remove_file(&index);
    done
}
/// Puts there the index of a folder, with the date of each file as git last saw it. Not when the user told git to look away from
/// some of them: a change in one of those has to be seen too.
fn known(folder: &Path, to: &Path) -> bool {
    let copied = || -> Option<()> {
        let real = folder.join(say(folder, &["rev-parse", "--git-path", "index"]).ok()?);
        let seen = fs::metadata(&real).ok()?.modified().ok()?;
        fs::copy(&real, to).ok()?;
        // By the date of its index git knows which files may have changed just after it looked.
        fs::File::options().write(true).open(to).ok()?.set_modified(seen).ok()
    };
    // A letter in small is a file git takes as unchanged, and S one it does not expect to find.
    copied().is_some() && raw(folder, &["ls-files", "-v", "-z"]).is_ok_and(|r| r.ok && !r.out.split(|b| *b == 0).any(|l| l.first().is_some_and(|t| t.is_ascii_lowercase() || *t == b'S')))
}
static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Brings the difference between two trees into a folder, only if all of it fits, and says which files it was.
fn carry(from: &Path, a: &str, b: &str, into: &Path) -> Done<Vec<String>> {
    let patch = raw(from, &["diff", "--binary", "--full-index", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", a, b])?;
    if !patch.ok { return Err(patch.why()); }
    if patch.out.is_empty() { return Ok(vec![]); }
    let names = say(from, &["diff", "--name-only", "--no-renames", a, b])?;
    // `git apply` fails whole or works whole: a file that does not fit leaves all as it was.
    let ran = process::feed("git", &["apply", "--whitespace=nowarn", "-"], into, 120, Some(&patch.out), &[])?;
    if ran.ok { Ok(names.lines().map(str::to_owned).collect()) } else { Err(ran.why()) }
}

/// Several models that are compared begin at once with the same words: the names are given one by one.
static NAMES: std::sync::Mutex<()> = std::sync::Mutex::new(());
// Ownership survives a prefix change. Keep the marker in git's private metadata, never in the checkout.
fn marker(path: &Path) -> Done<PathBuf> {
    Ok(PathBuf::from(say(path, &["rev-parse", "--absolute-git-dir"])?).join("bruh-branch"))
}
fn owned(path: &Path, branch: &str) -> bool {
    branch.starts_with("bruh/") || marker(path).ok().and_then(|p| fs::read_to_string(p).ok()).as_deref() == Some(branch)
}
fn create(ask: &Value) -> Done<Value> {
    let folder = Path::new(text(ask, "folder"));
    let root = git::root(folder)?;
    if say(&root, &["rev-parse", "-q", "--verify", "HEAD"]).is_err() { return Err(t!("El proyecto todavía no tiene ninguna confirmación en git.").into()); }
    let prefix = ask["prefix"].as_str().filter(|p| git::Options::valid_prefix(p)).unwrap_or("bruh");
    let name = git::brief(text(ask, "name"));
    let place = home(ask).join(format!("{}-{}", git::slug(&root.file_name().unwrap_or_default().to_string_lossy()), mark(&root)));
    fs::create_dir_all(&place).map_err(|e| tf!("No pude crear la carpeta de copias: {e}", e = e))?;
    let base = if text(ask, "base").is_empty() { "HEAD".to_owned() } else { text(ask, "base").to_owned() };
    let mut made = None;
    // Its files are not written by git when they can be the same ones the project has on the disk.
    let clones = builds::clones(&root);
    // Behind its server and with nothing of its own, the folder would give work that is old already.
    let newest = (ask["fresh"] == true && base == "HEAD").then(|| git::server::newest(&root)).flatten();
    let begin = newest.as_deref().unwrap_or(&base);
    let turn = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    for n in 1..200 {
        let name = if n == 1 { name.clone() } else { format!("{name}-{n}") };
        let (path, branch) = (place.join(&name), format!("{prefix}/{name}"));
        if path.exists() || say(&root, &["rev-parse", "-q", "--verify", &format!("refs/heads/{branch}")]).is_ok() { continue; }
        match say(&root, &["-c", "core.hooksPath=/dev/null", "worktree", "add", "-q", if clones { "--no-checkout" } else { "--checkout" }, "-b", &branch, &path.to_string_lossy(), begin]) {
            // Another program took it in between.
            Err(why) if why.contains("already exists") => continue,
            done => done?,
        };
        made = Some((path, branch));
        break;
    }
    drop(turn);
    let Some((path, branch)) = made else { return Err(t!("No encontré un nombre libre para la copia.").into()) };
    let finish = || -> Done<(usize, String)> {
        if prefix != "bruh" { fs::write(marker(&path)?, &branch).map_err(|e| e.to_string())?; }
        if clones { builds::check_out(&root, &path)?; }
        // What it takes from other repositories comes empty in a worktree. Without them it can still be worked in.
        if path.join(".gitmodules").is_file() { let _ = process::run("git", &["submodule", "update", "-q", "--init", "--recursive"], &path, 180); }
        let mut carried = 0;
        if ask["carry"] == true && base == "HEAD" && newest.is_none() {
            let files = carry(&root, "HEAD", &photo(&root, true)?, &path)?;
            builds::again(&root, &path, &files);
            carried = files.len();
        }
        // Never into the code of somebody else's branch: those files hold the user's keys.
        if base == "HEAD" { include(&root, &path); }
        Ok((carried, tree(&path)?))
    };
    match finish() {
        // The folder the user works in may be inside the project.
        Ok((carried, from)) => {
            let inside = folder.canonicalize().ok().and_then(|f| f.strip_prefix(root.canonicalize().ok()?).ok().map(Path::to_path_buf)).unwrap_or_default();
            Ok(json!({"project": folder, "root": path, "path": path.join(inside), "branch": branch, "from": from, "start": say(&path, &["rev-parse", "HEAD"])?, "carried": carried}))
        }
        Err(why) => {
            let _ = say(&root, &["worktree", "remove", "--force", &path.to_string_lossy()]);
            let _ = say(&root, &["branch", "-D", &branch]);
            Err(why)
        }
    }
}
/// A worktree that is already there, to work in it: what it has over the project counts from where the two part.
fn adopt(ask: &Value) -> Done<Value> {
    let (folder, path) = (Path::new(text(ask, "folder")), Path::new(text(ask, "root")));
    let root = git::root(folder)?;
    if !path.join(".git").exists() { return Err(t!("Ese worktree ya no está.").into()); }
    let start = say(path, &["merge-base", "HEAD", &say(&root, &["rev-parse", "HEAD"])?]).or_else(|_| say(path, &["rev-parse", "HEAD"]))?;
    let from = say(path, &["rev-parse", &format!("{start}^{{tree}}")])?;
    let inside = folder.canonicalize().ok().and_then(|f| f.strip_prefix(root.canonicalize().ok()?).ok().map(Path::to_path_buf)).filter(|i| path.join(i).is_dir()).unwrap_or_default();
    // The ones Bruh made are in its own place, and only those are ever its own to take away.
    let real = |p: &Path| process::plain(&p.canonicalize().unwrap_or(p.to_path_buf()));
    let mine = real(path).starts_with(real(&home(ask))) && owned(path, &git::branch(path));
    Ok(json!({"project": folder, "root": path, "path": path.join(inside), "branch": git::branch(path), "from": from, "start": start, "borrowed": !mine}))
}
/// Gives the branch of a copy the name its task has now. Only one that Bruh made and that nobody else has seen: with a place in the
/// server it stays as it is there. Its folder stays too, as the sessions of the clients go by it.
pub fn rename(ask: &Value, name: &str) -> Option<String> {
    let (path, old) = (Path::new(text(ask, "root")), text(ask, "branch"));
    let (prefix, leaf) = old.rsplit_once('/')?;
    let next = git::brief(name);
    // «-2» is of one that found its name taken.
    if leaf == next || leaf.strip_prefix(&next).is_some_and(|n| n.strip_prefix('-').is_some_and(|n| n.parse::<u32>().is_ok())) { return None; }
    if ask["borrowed"] == true || !owned(path, old) || git::branch(path) != old { return None; }
    if say(path, &["rev-parse", "-q", "--verify", &format!("refs/remotes/origin/{old}")]).is_ok() || say(path, &["config", &format!("branch.{old}.remote")]).is_ok() { return None; }
    let _turn = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    let new = (1..200).map(|n| if n == 1 { format!("{prefix}/{next}") } else { format!("{prefix}/{next}-{n}") }).find(|b| say(path, &["rev-parse", "-q", "--verify", &format!("refs/heads/{b}")]).is_err())?;
    say(path, &["branch", "-m", old, &new]).ok()?;
    if !new.starts_with("bruh/") { let _ = fs::write(marker(path).ok()?, &new); }
    Some(new)
}
/// Whether nothing was done in a copy since it was made.
pub fn untouched(ask: &Value) -> bool {
    let (path, start) = (Path::new(text(ask, "root")), text(ask, "start"));
    git::server::paused(path).is_none() && !start.is_empty() && say(path, &["rev-parse", "HEAD"]).is_ok_and(|h| h == start) && tree(path).is_ok_and(|t| t == text(ask, "from"))
}
/// Files git ignores that a copy needs to run, such as `.env`: the ones `.worktreeinclude` names.
fn include(root: &Path, path: &Path) {
    let list = root.join(".worktreeinclude");
    if !list.is_file() { return; }
    let Ok(ran) = raw(root, &["ls-files", "-z", "--others", "--ignored", &format!("--exclude-from={}", list.display())]) else { return };
    for name in String::from_utf8_lossy(&ran.out).split('\0').filter(|n| !n.is_empty()).take(2_000) {
        let (from, to) = (root.join(name), path.join(name));
        if from.is_file() && !to.exists() && raw(root, &["check-ignore", "-q", name]).is_ok_and(|r| r.ok) {
            if let Some(folder) = to.parent() { let _ = fs::create_dir_all(folder); }
            let _ = fs::copy(from, to);
        }
    }
}

/// Where the work of a copy begins: the commit, and the tree with what it was given at its birth. It moves when its branch is put up to
/// date with the main one, here or in a terminal: what came from there is not work of the copy.
fn begins(ask: &Value) -> (String, String) {
    let (path, start, from) = (Path::new(text(ask, "root")), text(ask, "start"), text(ask, "from"));
    let still = || (start.to_owned(), from.to_owned());
    let moved = || -> Option<(String, String)> {
        if start.is_empty() || from.is_empty() { return None; }
        let homes = homes(&target_root(ask).ok()?);
        // Of all the places the project is at, the one the copy has the most of.
        let last = homes.iter().filter_map(|h| say(path, &["merge-base", "HEAD", h]).ok()).max_by_key(|m| git::count(path, &format!("{start}..{m}")))?;
        if last == start || !raw(path, &["merge-base", "--is-ancestor", start, &last]).ok()?.ok { return None; }
        let tree = |of: &str| say(path, &["rev-parse", &format!("{of}^{{tree}}")]).ok();
        let (old, new) = (tree(start)?, tree(&last)?);
        if old == from { return Some((last, new)); }
        // What it was given goes on top of the new one. If it does not fit there, it is told as work of the copy.
        let index = std::env::temp_dir().join(format!("bruh-indice-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let name = index.to_string_lossy().into_owned();
        let env = [("GIT_INDEX_FILE", name.as_str())];
        let put = || -> Option<String> {
            let patch = raw(path, &["diff", "--binary", "--full-index", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", &old, from]).ok()?;
            let run = |args: &[&str], input: Option<&[u8]>| process::feed("git", args, path, 120, input, &env).ok().filter(|r| r.ok);
            run(&["read-tree", &new], None)?;
            run(&["apply", "--cached", "--whitespace=nowarn", "-"], Some(&patch.out))?;
            run(&["write-tree"], None).map(|r| r.text())
        };
        let given = put();
        let _ = fs::remove_file(&index);
        Some((last, given.unwrap_or(new)))
    };
    moved().unwrap_or_else(still)
}
/// What a copy has that the project does not.
fn state(ask: &Value) -> Done<Value> {
    let path = Path::new(text(ask, "root"));
    if !path.join(".git").exists() { return Ok(json!({"there": false})); }
    let from = &begins(ask).1;
    let now = tree(path)?;
    let rows = say(path, &["diff", "--numstat", "--no-renames", from, &now]).unwrap_or_default();
    let (mut added, mut removed, mut files) = (0u64, 0u64, 0u64);
    for row in rows.lines() {
        let mut part = row.split('\t');
        added += part.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        removed += part.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        files += 1;
    }
    Ok(json!({"there": true, "branch": git::branch(path), "files": files, "added": added, "removed": removed, "tree": now, "dirty": git::dirty(path)?.len()}))
}
/// What the copy committed, by its first lines: its branch goes away once it is brought, and this is what is left of it.
fn told(path: &Path, start: &str) -> Vec<String> {
    if start.is_empty() { return vec![]; }
    say(path, &["log", "--reverse", "--max-count=30", "--format=%s", &format!("{start}..HEAD")]).unwrap_or_default().lines().map(str::to_owned).collect()
}
/// Where `bring` applies changes and `joined` checks ancestry: `into` (e.g. a parent worktree) or the main `project`.
fn target_root(ask: &Value) -> Done<PathBuf> {
    let into = text(ask, "into");
    git::root(Path::new(if into.is_empty() { text(ask, "project") } else { into }))
}
/// Puts in the project (or `into` target worktree) what the copy changed. All of it or nothing.
fn bring(ask: &Value) -> Done<Value> {
    let (path, target) = (Path::new(text(ask, "root")), target_root(ask)?);
    if let Some(what) = git::server::paused(path) { return Err(tf!("Hay un {what} a medias en esta carpeta. Termínalo o cancélalo antes.", what = what)); }
    let now = tree(path)?;
    let (start, from) = begins(ask);
    let from = from.as_str();
    if joined(ask) { return Ok(json!({"files": 0, "from": now, "joined": true})); }
    match carry(path, from, &now, &target) {
        Ok(files) => Ok(json!({"files": files.len(), "from": now, "commits": told(path, &start)})),
        Err(why) => {
            let names: Vec<String> = why.lines().filter_map(|l| l.strip_prefix("error: patch failed: ")).filter_map(|l| l.rsplit_once(':').map(|p| p.0.to_owned())).chain(
                why.lines().filter_map(|l| l.strip_prefix("error: ")?.strip_suffix(": already exists in working directory").map(str::to_owned))).take(3).collect();
            Err(if names.is_empty() { tf!("No pude traer los cambios: {why}", why = why) }
                else { tf!("El proyecto cambió en las mismas líneas de {}. No traje nada, para no perder ninguno de los dos.", names.join(", ")) })
        }
    }
}
/// Checks whether a copy can be removed without losing uncommitted or unpushed work, without modifying anything.
pub fn can_remove(ask: &Value) -> Done<()> {
    let path = Path::new(text(ask, "root"));
    if path.join(".git").exists() && ask["force"] != true {
        // It may look clean and keep changes inside of what was left half way.
        if let Some(what) = git::server::paused(path) { return Err(tf!("La copia tiene un {what} a medias.", what = what)); }
        let now = tree(path)?;
        // Without `from` it was looked at with `holds`.
        if !text(ask, "from").is_empty() && now != text(ask, "from") { return Err(t!("La copia tiene cambios que no están en el proyecto.").into()); }
        let start = text(ask, "start");
        if ask["brought"] != true && !start.is_empty() && git::count(path, &format!("{start}..HEAD")) > 0 && say(path, &["branch", "-r", "--contains", "HEAD"]).unwrap_or_default().is_empty() {
            return Err(t!("La copia tiene confirmaciones que no se han subido.").into());
        }
    }
    Ok(())
}
/// Takes a copy away: its folder and its branch. With work that exists nowhere else it refuses, unless the user said it may go.
/// `brought` says that all it had is in the project now, also what it had committed.
fn remove(ask: &Value) -> Done<Value> {
    let path = Path::new(text(ask, "root"));
    let project = git::root(Path::new(text(ask, "project")))?;
    let branch = text(ask, "branch");
    // A program that waits there for the next message would hold the folder, and Windows does not erase one in use.
    #[cfg(windows)]
    crate::clients::empty(path);
    #[cfg(not(windows))]
    crate::clients::clear(|f| f.starts_with(path));
    let mine = owned(path, branch);
    if path.join(".git").exists() {
        can_remove(ask)?;
        say(&project, &["worktree", "remove", "--force", &path.to_string_lossy()])?;
    } else { let _ = say(&project, &["worktree", "prune"]); }
    // Only the branches Bruh made. A branch that is on the server stays there.
    if mine { let _ = say(&project, &["branch", "-D", branch]); }
    Ok(json!({}))
}

/// Whether a copy is exactly at that commit, with nothing else done in it.
pub fn holds(path: &Path, commit: &str) -> bool { say(path, &["rev-parse", "HEAD"]).is_ok_and(|h| h == commit) && git::dirty(path).is_ok_and(|d| d.is_empty()) }

/// The commits that say where the project is: its folder and its main branch, here and in the server. A copy joined to any of
/// them is over.
fn homes(target: &Path) -> Vec<String> {
    let trunk = git::trunk(target);
    ["HEAD".to_owned(), format!("refs/heads/{trunk}"), format!("refs/remotes/origin/{trunk}")].iter().filter_map(|r| say(target, &["rev-parse", "-q", "--verify", &format!("{r}^{{commit}}")]).ok()).collect()
}
/// It changes when something gets into the project, so that nobody looks at every copy each time.
pub fn moved(project: &Path) -> Option<String> { git::root(project).ok().map(|r| homes(&r).join(" ")) }
/// Whether all that changed from `start` to `head` is the same in that commit: joined as one commit, or one by one, it has others.
fn holds_work(path: &Path, start: &str, head: &str, there: &str) -> bool {
    const MOST: usize = 2_000;
    let Ok(names) = raw(path, &["diff", "--name-only", "--no-renames", "-z", start, head]) else { return false };
    let names = String::from_utf8_lossy(&names.out).into_owned();
    let files: Vec<&str> = names.split('\0').filter(|n| !n.is_empty()).collect();
    if files.is_empty() || files.len() > MOST { return false; }
    let mut args = vec!["--literal-pathspecs", "diff", "--quiet", "--no-ext-diff", head, there, "--"];
    args.extend(files);
    raw(path, &args).is_ok_and(|r| r.ok)
}
/// The worktrees of a project that are on a branch, without its own folder, the ones that are gone and the ones somebody locked.
pub(crate) fn others(root: &Path) -> Vec<(PathBuf, String)> {
    // The first one is the folder of the project.
    say(root, &["worktree", "list", "--porcelain"]).unwrap_or_default().split("\n\n").skip(1).filter_map(|part| {
        if part.lines().any(|l| l == "bare" || l.starts_with("locked") || l.starts_with("prunable")) { return None; }
        let of = |key: &str| part.lines().find_map(|l| l.strip_prefix(key));
        Some((PathBuf::from(of("worktree ")?), of("branch refs/heads/")?.to_owned()))
    }).collect()
}
#[derive(Debug, PartialEq)]
pub(crate) enum End { /** It has work of its own, or has not begun. */ Open, /** All of it is in the main branch, but somebody may still be there. */ Recent, Over }
/// Whether a worktree that no conversation made, from a terminal or from an agent, is over: all it committed is in the main branch,
/// what is loose in it is there too, and nothing else would be lost with it. Of these nobody says when they are done, so they are
/// left alone until git has been `still` in them for that many seconds.
pub(crate) fn ended(root: &Path, path: &Path, branch: &str, still: u64) -> End {
    let check = || -> Option<End> {
        let head = say(path, &["rev-parse", "HEAD"]).ok()?;
        if branch == git::trunk(root) || git::branch(path) != branch { return None; }
        let trunk = homes(root).into_iter().skip(1).find(|c| raw(root, &["merge-base", "--is-ancestor", &head, c]).is_ok_and(|r| r.ok))?;
        // Without the story of its branch there is no telling one that is over from one that is beginning.
        if deeds(path).is_empty() || !worked(path) || git::server::paused(path).is_some() { return None; }
        if !git::dirty(path).ok()?.is_empty() && !holds_work(path, &head, &tree(path).ok()?, &trunk) { return None; }
        if !builds::remade(path) { return None; }
        let own = PathBuf::from(say(path, &["rev-parse", "--absolute-git-dir"]).ok()?);
        let last = ["index", "HEAD", "logs/HEAD"].iter().filter_map(|f| fs::metadata(own.join(f)).ok()?.modified().ok()).max()?;
        let quiet = last.elapsed().is_ok_and(|t| t.as_secs() >= still) && !builds::compiling(path);
        Some(if quiet { End::Over } else { End::Recent })
    };
    check().unwrap_or(End::Open)
}
/// Takes away one that `ended`, with its branch, which is whole in the main one.
pub(crate) fn sweep(root: &Path, path: &Path, branch: &str) -> Done<()> {
    #[cfg(windows)]
    crate::clients::empty(path);
    #[cfg(not(windows))]
    crate::clients::clear(|f| f.starts_with(path));
    say(root, &["worktree", "remove", "--force", &path.to_string_lossy()])?;
    say(root, &["branch", "-D", branch]).map(|_| ())
}
/// What was done to the branch of a copy, by what git wrote down.
fn deeds(path: &Path) -> String { say(path, &["reflog", "show", "--format=%gs", &format!("refs/heads/{}", git::branch(path)), "--"]).unwrap_or_default() }
/// Whether anything was committed in it. A branch that was only put up to date with the main one is all in it, and has not begun yet.
fn worked(path: &Path) -> bool {
    let said = deeds(path);
    said.is_empty() || said.lines().any(|l| ["commit", "cherry-pick", "revert", "am"].iter().any(|w| l.starts_with(w)))
}
/// Whether what a copy committed is already in the project (its folder or its main branch, here or in the server), and nothing was
/// done in it since. Merged by hand or by another program, it is over just the same. One that did nothing yet is not: it is only
/// beginning. One that goes to another copy is only over once it is there.
pub fn joined(ask: &Value) -> bool {
    let (path, start, from) = (Path::new(text(ask, "root")), text(ask, "start"), text(ask, "from"));
    let check = || -> Done<bool> {
        if start.is_empty() || from.is_empty() || !path.join(".git").exists() || git::count(path, &format!("{start}..HEAD")) == 0 || git::server::paused(path).is_some() || !worked(path) { return Ok(false); }
        let (target, head) = (target_root(ask)?, say(path, &["rev-parse", "HEAD"])?);
        let homes = if text(ask, "into").is_empty() { homes(&target) } else { vec![say(&target, &["rev-parse", "HEAD"])?] };
        let there = |c: &String| raw(&target, &["merge-base", "--is-ancestor", &head, c]).is_ok_and(|r| r.ok) || holds_work(path, start, &head, c);
        if !homes.iter().any(there) { return Ok(false); }
        // What is loose in it may only be what it was given at its birth.
        let now = tree(path)?;
        let list = |a: &str, b: &str| -> Done<Vec<String>> { Ok(say(path, &["diff", "--name-only", "--no-renames", a, b])?.lines().map(str::to_owned).collect()) };
        let own = list(from, &now)?;
        Ok(list("HEAD", &now)?.iter().all(|f| !own.contains(f)))
    };
    check().unwrap_or(false)
}
/// Whether a copy whose pull request was merged has nothing else: it is where it was merged from, or already in the main branch.
pub fn spent(ask: &Value, head: &str) -> bool {
    let path = Path::new(text(ask, "root"));
    let within = || say(path, &["rev-parse", "HEAD"]).is_ok_and(|now| homes(path).iter().skip(1).any(|c| raw(path, &["merge-base", "--is-ancestor", &now, c]).is_ok_and(|r| r.ok)));
    !head.is_empty() && git::server::paused(path).is_none() && (holds(path, head) || git::dirty(path).is_ok_and(|d| d.is_empty()) && within())
}

pub fn answer(op: &str, ask: &Value) -> Done<Value> {
    match op {
        "create" => create(ask),
        "adopt" => adopt(ask),
        "state" => state(ask),
        "bring" => bring(ask),
        "remove" => remove(ask),
        "can" => Ok(json!(git::root(Path::new(text(ask, "folder"))).is_ok_and(|r| say(&r, &["rev-parse", "-q", "--verify", "HEAD"]).is_ok()))),
        _ => Err(t!("No conozco esa operación de copias.").into()),
    }
}
