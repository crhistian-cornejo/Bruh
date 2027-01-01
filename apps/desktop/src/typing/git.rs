//! The branch of a folder and what it has not committed, read off the interface thread, at most every few seconds
//! (`GitHead` in `ProjectPill.swift`).
use bruh_core::git::{next::Stand, server};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Head {
    pub branch: String,
    /// It has something committed, so a worktree can come out of it.
    pub born: bool,
    pub files: usize, pub added: usize, pub removed: usize,
    /// The last commit, by its short name and by its title.
    pub tip: String, pub title: String,
    /// The commits the server does not have yet, and the ones it has that are not here, as far as git was last told.
    pub up: usize, pub down: usize,
    /// It has a server to compare with.
    pub tracked: bool,
    /// The main branch, what this one has over it and what it lacks of it.
    pub trunk: String, pub ahead: usize, pub over: usize,
    /// It is in the server; there is one; it is GitHub.
    pub upstream: bool, pub remote: bool, pub github: bool,
    /// What git was left doing half way.
    pub paused: Option<&'static str>,
    /// Where else in the project it can work.
    pub places: Places,
}
impl Head {
    pub fn stand(&self, pull: bool) -> Stand {
        Stand { branch: self.branch.clone(), trunk: self.trunk.clone(), files: self.files, up: self.up, down: self.down, upstream: self.upstream, remote: self.remote, github: self.github, ahead: self.ahead, over: self.over, paused: self.paused, pull }
    }
}
/// The branches of a project, the last one used first; those that are only on the server, and its other worktrees with their branch.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Places { pub branch: String, pub branches: Vec<String>, pub remote: Vec<String>, pub trees: Vec<Tree> }
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Tree { pub root: String, pub branch: String }
pub fn places(project: &Path) -> Places { bruh_core::git::places(project).ok().and_then(|p| serde_json::from_value(p).ok()).unwrap_or_default() }

/// «3 files changed, 14 insertions(+), 2 deletions(-)».
pub fn shortstat(text: &str) -> (usize, usize) {
    let number = |word: &str| text.split(',').find(|p| p.contains(word)).and_then(|p| p.split_whitespace().next()?.parse().ok()).unwrap_or(0);
    (number("insertion"), number("deletion"))
}
pub fn read(folder: &Path) -> Head {
    let (branch, paused) = (bruh_core::git::branch(folder), server::paused(folder));
    if branch.is_empty() && paused.is_none() { return Head::default(); }
    let index = bruh_core::cloud::Index::of(folder);
    // A folder the user opens may carry its own hooks and watchers: neither is run.
    let run = |args: &[&str]| {
        let mut all = vec!["--no-optional-locks", "-c", "core.fsmonitor=false", "-c", bruh_core::git::CALM, "-c", if cfg!(windows) { "core.hooksPath=NUL" } else { "core.hooksPath=/dev/null" }];
        all.extend_from_slice(args);
        bruh_core::process::feed("git", &all, folder, 4, None, &index.env()).map(|r| r.text()).unwrap_or_default()
    };
    let status = run(&["status", "--porcelain=v2", "--branch", "--untracked-files=normal"]);
    let files = status.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).count();
    let last = run(&["log", "-1", "--no-show-signature", "--format=%h%x00%s"]);
    let (tip, title) = last.trim().split_once('\0').map(|(tip, title)| (tip.to_owned(), title.to_owned())).unwrap_or_default();
    let born = !tip.is_empty();
    let (added, removed) = if files > 0 { shortstat(&run(&["diff", "--shortstat", "HEAD"])) } else { (0, 0) };
    // A branch that never went up is compared with everything the server has.
    let (tracked, up, down) = match apart(&status) {
        Some((up, down)) => (true, up, down),
        None if born && !run(&["for-each-ref", "--count=1", "refs/remotes"]).trim().is_empty() => (true, run(&["rev-list", "--count", "HEAD", "--not", "--remotes"]).trim().parse().unwrap_or(0), 0),
        None => (false, 0, 0),
    };
    let upstream = status.lines().any(|l| l.starts_with("# branch.upstream "));
    let server = run(&["config", "--get-regexp", r"^remote\..*\.url$"]);
    let (remote, trunk) = (!server.trim().is_empty(), bruh_core::git::trunk(folder));
    // One question for the two sides of it: «2<tab>5».
    let sides = (born && branch != trunk).then(|| server::main_ref(folder)).flatten().map(|main| run(&["rev-list", "--left-right", "--count", &format!("{main}...HEAD")])).unwrap_or_default();
    let (over, ahead) = sides.trim().split_once('\t').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).unwrap_or_default();
    Head { branch, born, files, added, removed, tip, title, up, down, tracked, trunk, ahead, over, upstream, remote, github: server.contains("github"), paused, ..Head::default() }
}
/// «# branch.ab +2 -1»: how many it is ahead of its server and behind it.
fn apart(status: &str) -> Option<(usize, usize)> {
    let (up, down) = status.lines().find_map(|l| l.strip_prefix("# branch.ab +"))?.split_once(" -")?;
    Some((up.trim().parse().ok()?, down.trim().parse().ok()?))
}

/// What happened to a branch between one look and the next.
#[derive(Clone, Debug, PartialEq)]
pub enum News { Commit(String), Up(usize), Down }
pub fn news(was: &Head, now: &Head) -> Option<News> {
    if was.branch != now.branch || was.tip.is_empty() || now.tip.is_empty() { return None; }
    if was.tip == now.tip { return (was.tracked && now.up < was.up).then(|| News::Up(was.up - now.up)); }
    // Its files left what is not committed, or it has more to send: the commit was made here.
    if now.up > was.up || now.files < was.files { return Some(News::Commit(now.title.clone())); }
    (now.tracked && (now.down < was.down || was.up == 0 && now.up == 0 && now.down == 0)).then_some(News::Down)
}
/// The path as it is read: the home folder is «~».
pub fn shortened(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) { Ok(rest) => PathBuf::from("~").join(rest).display().to_string(), Err(_) => path.display().to_string() }
}

#[cfg(test)]
mod tests {
    use super::{Head, News, apart, news, read, shortened, shortstat};
    use std::path::Path;
    #[test]
    fn the_numbers_of_what_changed() {
        assert_eq!(shortstat(" 3 files changed, 14 insertions(+), 2 deletions(-)"), (14, 2));
        assert_eq!(shortstat(" 1 file changed, 1 deletion(-)"), (0, 1));
        assert!(shortened(Path::new("/Users/x/p/a"), Path::new("/Users/x")).starts_with('~'));
    }
    #[test]
    fn what_happened_is_told_by_two_looks() {
        assert_eq!(apart("# branch.oid 1\n# branch.ab +2 -1\n1 .M"), Some((2, 1)));
        assert_eq!(apart("# branch.oid 1\n"), None);
        let was = Head { branch: "main".into(), tip: "a".into(), files: 3, tracked: true, ..Head::default() };
        let of = |tip: &str, files, up, down| Head { tip: tip.into(), title: "Arregla".into(), files, up, down, ..was.clone() };
        assert_eq!(news(&was, &of("b", 0, 1, 0)), Some(News::Commit("Arregla".into())));
        // It went up before it was looked at again.
        assert_eq!(news(&was, &of("b", 0, 0, 0)), Some(News::Commit("Arregla".into())));
        assert_eq!(news(&of("b", 0, 2, 0), &of("b", 0, 0, 0)), Some(News::Up(2)));
        assert_eq!(news(&of("a", 0, 0, 2), &of("c", 0, 0, 0)), Some(News::Down));
        assert_eq!(news(&was, &of("c", 3, 0, 0)), Some(News::Down));
        // Another branch, files that change and a step back are no news.
        assert_eq!(news(&was, &Head { branch: "otra".into(), ..of("b", 0, 1, 0) }), None);
        assert_eq!(news(&was, &of("a", 5, 0, 0)), None);
        assert_eq!(news(&of("b", 0, 0, 0), &of("a", 0, 0, 1)), None);
    }
    #[test]
    fn a_commit_a_push_and_a_pull_are_seen_in_a_real_project() {
        let home = std::env::temp_dir().join(format!("bruh-cabeza-{}", bruh_core::model::id()));
        let git = |at: &Path, args: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=Prueba", "-c", "user.email=prueba@localhost.invalid", "-c", "commit.gpgsign=false"]).args(args).current_dir(at).output().unwrap().status.success(), "{args:?}");
        let (server, one, two) = (home.join("server"), home.join("one"), home.join("two"));
        std::fs::create_dir_all(&server).unwrap();
        git(&server, &["init", "-q", "--bare", "-b", "main"]);
        git(&home, &["clone", "-q", "server", "one"]);
        git(&one, &["switch", "-q", "-c", "main"]);
        std::fs::write(one.join("a"), "1\n").unwrap();
        git(&one, &["add", "."]); git(&one, &["commit", "-qm", "Primero"]); git(&one, &["push", "-qu", "origin", "main"]);
        git(&home, &["clone", "-q", "server", "two"]);
        std::fs::write(one.join("a"), "1\n2\n").unwrap();
        let dirty = read(&one);
        assert_eq!((dirty.files, dirty.added, dirty.up, dirty.title.as_str()), (1, 1, 0, "Primero"));
        git(&one, &["commit", "-qam", "Segundo"]);
        let made = read(&one);
        assert_eq!((made.trunk.as_str(), made.upstream, made.remote, made.github, made.stand(false).next()), ("main", true, true, false, Some(bruh_core::git::next::Act::Push)));
        assert_eq!((news(&dirty, &made), made.files, made.up), (Some(News::Commit("Segundo".into())), 0, 1));
        git(&one, &["push", "-q"]);
        assert_eq!(news(&made, &read(&one)), Some(News::Up(1)));
        let old = read(&two);
        git(&two, &["fetch", "-q"]);
        let told = read(&two);
        assert_eq!((told.down, news(&old, &told)), (1, None));
        git(&two, &["pull", "-q"]);
        assert_eq!(news(&told, &read(&two)), Some(News::Down));
        // A branch of its own that never went up.
        git(&two, &["switch", "-qc", "otra"]);
        std::fs::write(two.join("b"), "1\n").unwrap();
        git(&two, &["add", "."]); git(&two, &["commit", "-qm", "Tercero"]);
        let own = read(&two);
        assert_eq!((own.up, own.tracked, own.upstream, own.ahead, own.over), (1, true, false, 1, 0));
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn reading_leaves_the_index_of_the_project_alone() {
        let folder = std::env::temp_dir().join(format!("bruh-cabeza-{}", bruh_core::model::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["uno.txt", "dos.txt"] { std::fs::write(folder.join(name), "1\n").unwrap(); }
        for args in [&["init", "-q"][..], &["add", "-A"], &["-c", "user.name=B", "-c", "user.email=b@example.com", "commit", "-qm", "x"]] { assert!(bruh_core::process::run("git", args, &folder, 30).unwrap().ok); }
        // A new date with the same content is what git would write down, with the lock a switch of branch needs.
        std::fs::File::options().write(true).open(folder.join("uno.txt")).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600)).unwrap();
        std::fs::write(folder.join("dos.txt"), "1\n2\n").unwrap();
        let index = || std::fs::read(folder.join(".git/index")).unwrap();
        let before = index();
        let head = read(&folder);
        assert_eq!((head.files, head.added, head.removed), (1, 1, 0));
        assert!(index() == before);
        let _ = std::fs::remove_dir_all(folder);
    }
}
