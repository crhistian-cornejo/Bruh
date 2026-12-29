//! The scopes of the review: the whole branch and the whole conversation, against what git and the folder say.
use bruh_core::{model::{Changes, id}, process, review, snapshot::{Album, Net}};
use std::{collections::BTreeSet, fs, path::{Path, PathBuf}};

struct Place(PathBuf);
impl Place {
    fn new(name: &str) -> (Place, PathBuf) {
        let base = std::env::temp_dir().join(format!("bruh-{name}-{}", id()));
        let folder = base.join("a/b/proyecto");
        fs::create_dir_all(&folder).unwrap();
        (Place(base), folder)
    }
}
impl Drop for Place { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
fn git(folder: &Path, args: &[&str]) -> String {
    let mut all = vec!["-c", "user.name=B", "-c", "user.email=b@example.com", "-c", "commit.gpgsign=false", "-c", "core.quotepath=false"];
    all.extend(args);
    let ran = process::run("git", &all, folder, 30).unwrap();
    assert!(ran.ok, "{args:?}: {}", ran.why());
    ran.text()
}
fn put(folder: &Path, name: &str, text: &str) { let at = folder.join(name); fs::create_dir_all(at.parent().unwrap()).unwrap(); fs::write(at, text).unwrap(); }
fn commit(folder: &Path, words: &str) { git(folder, &["add", "-A"]); git(folder, &["commit", "-qm", words]); }
fn names(text: &str) -> BTreeSet<String> { text.lines().map(str::to_owned).collect() }

#[test]
fn the_whole_branch_is_what_git_says_since_the_fork() {
    let (_place, folder) = Place::new("rama");
    git(&folder, &["init", "-q", "-b", "main"]);
    put(&folder, "uno.txt", "1\n2\n3\n");
    put(&folder, "vuelve.txt", "igual\n");
    put(&folder, "se va.txt", "x\n");
    commit(&folder, "base");
    // The branch of the project has nothing to be compared with.
    assert_eq!(review::fork(&folder), None);
    let start = git(&folder, &["rev-parse", "HEAD"]);
    git(&folder, &["switch", "-qc", "tarea"]);
    put(&folder, "uno.txt", "1\ndos\n3\n");
    put(&folder, "vuelve.txt", "otra\n");
    commit(&folder, "primera");
    put(&folder, "src/ñandú [1].txt", "a\nb\n");
    commit(&folder, "segunda");
    fs::remove_file(folder.join("se va.txt")).unwrap();
    put(&folder, "vuelve.txt", "igual\n");
    commit(&folder, "tercera");
    // The base goes on by itself: what it did is not of the branch.
    git(&folder, &["switch", "-q", "main"]);
    put(&folder, "de otros.txt", "z\n");
    commit(&folder, "ajena");
    git(&folder, &["switch", "-q", "tarea"]);
    put(&folder, "uno.txt", "1\ndos\ntres\n");
    put(&folder, "preparado.txt", "p\n");
    git(&folder, &["add", "preparado.txt"]);
    put(&folder, "suelto.txt", "s\nt\n");

    let fork = review::fork(&folder).unwrap();
    assert_eq!((fork.base.as_str(), &fork.commit), ("main", &start));
    let status = git(&folder, &["status", "--porcelain"]);
    let (branch, files) = review::since(&folder, Some(&fork.commit));
    let files = files.unwrap();
    let mut said = names(&git(&folder, &["diff", "--name-only", &fork.commit]));
    said.extend(names(&git(&folder, &["ls-files", "--others", "--exclude-standard"])));
    assert_eq!(files.iter().map(|f| f.path.clone()).collect::<BTreeSet<_>>(), said);
    assert_eq!((branch.as_str(), files.len(), said.len()), ("tarea", 5, 5));
    assert!(!said.contains("vuelve.txt") && !said.contains("de otros.txt"));
    let kind = |name: &str| { let f = files.iter().find(|f| f.path == name).unwrap(); (f.kind.as_str(), f.added, f.removed) };
    assert_eq!((kind("uno.txt"), kind("se va.txt"), kind("suelto.txt")), (("M", 2, 2), ("D", 0, 1), ("A", 2, 0)));

    let texts = review::since_texts(&folder, Some(&fork.commit), &files, 3);
    assert_eq!(texts.len(), 5);
    // Committed and not, in the same patch.
    assert!(texts["uno.txt"].contains("\n+dos\n+tres"));
    assert_eq!(review::since_text(&folder, Some(&fork.commit), &files.iter().find(|f| f.path == "uno.txt").unwrap().clone(), 3).trim_end(), texts["uno.txt"].trim_end());
    // What is not committed is as it was, and nothing was written.
    assert_eq!(review::uncommitted(&folder).1.unwrap().into_iter().map(|f| f.path).collect::<Vec<_>>(), ["preparado.txt", "suelto.txt", "uno.txt"]);
    assert_eq!(git(&folder, &["status", "--porcelain"]), status);
}

#[test]
fn the_base_is_the_one_the_server_says_and_may_not_be_there() {
    let (_place, folder) = Place::new("base");
    git(&folder, &["init", "-q", "-b", "master"]);
    put(&folder, "uno.txt", "1\n");
    commit(&folder, "uno");
    let first = git(&folder, &["rev-parse", "HEAD"]);
    git(&folder, &["switch", "-qc", "tarea"]);
    assert_eq!(review::fork(&folder).unwrap().base, "master");
    git(&folder, &["branch", "main"]);
    assert_eq!(review::fork(&folder).unwrap().base, "main");
    git(&folder, &["update-ref", "refs/remotes/origin/version/2", &first]);
    git(&folder, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/version/2"]);
    assert_eq!(review::fork(&folder), Some(review::Fork { base: "version/2".into(), commit: first.clone() }));
    // It names a branch that was taken away.
    git(&folder, &["update-ref", "-d", "refs/remotes/origin/version/2"]);
    assert_eq!(review::fork(&folder).unwrap().base, "main");
    // On a commit and no branch there is only something to see past the fork.
    git(&folder, &["checkout", "-q", "--detach"]);
    assert_eq!(review::fork(&folder), None);
    put(&folder, "dos.txt", "2\n");
    commit(&folder, "dos");
    assert_eq!(review::fork(&folder).unwrap().commit, first);
    // Nothing in common with the base.
    git(&folder, &["checkout", "-q", "--orphan", "sola"]);
    commit(&folder, "sola");
    assert_eq!(review::fork(&folder), None);
}

#[test]
fn a_conversation_is_the_net_of_its_answers() {
    let (place, folder) = Place::new("neto");
    let home = place.0.join("casa");
    let album = Album::open(&home, &folder).unwrap();
    let turn = |change: &dyn Fn()| {
        let before = album.take().unwrap();
        change();
        let after = album.take().unwrap();
        let files = album.between(&before, &after).unwrap();
        Changes { folder: folder.to_string_lossy().into(), before, after, files, ..Changes::default() }
    };
    for name in ["vuelve.txt", "cambia.txt", "a[1].txt", "a1.txt", "a mano.txt", "deshecho.txt"] { put(&folder, name, "1\n"); }
    let mut turns = vec![
        turn(&|| { put(&folder, "vuelve.txt", "2\n"); put(&folder, "cambia.txt", "2\n"); put(&folder, "pasajero.txt", "x\n"); put(&folder, "a[1].txt", "2\n"); }),
        turn(&|| { put(&folder, "cambia.txt", "3\n"); put(&folder, "a1.txt", "2\n"); put(&folder, "nuevo.txt", "n\n"); }),
    ];
    // The user, between two answers: it is not of the conversation.
    put(&folder, "a mano.txt", "mío\n");
    turns.push(turn(&|| { put(&folder, "vuelve.txt", "1\n"); fs::remove_file(folder.join("pasajero.txt")).unwrap(); put(&folder, "nuevo.txt", "n\nm\n"); }));
    turns.push(turn(&|| put(&folder, "deshecho.txt", "2\n")));
    turns[3].undone = true;

    let net = Net::of(&home, &folder, &turns);
    let files = net.files();
    assert_eq!(files.iter().map(|f| (f.path.as_str(), f.kind.as_str(), f.added, f.removed)).collect::<Vec<_>>(),
        [("a1.txt", "M", 1, 1), ("a[1].txt", "M", 1, 1), ("cambia.txt", "M", 1, 1), ("nuevo.txt", "A", 2, 0)]);
    let texts = net.texts(&files, 3);
    assert_eq!(texts.len(), 4);
    // From the first state to the last one, without the one in the middle.
    assert_eq!(texts["cambia.txt"].trim_end(), "@@ -1 +1 @@\n-1\n+3");
    assert_eq!(net.text("cambia.txt", 3, review::LARGE).trim_end(), "@@ -1 +1 @@\n-1\n+3");
    // A file put back on its own is no longer of its answer.
    turns[1].back = vec!["a1.txt".into()];
    assert!(!Net::of(&home, &folder, &turns).files().iter().any(|f| f.path == "a1.txt"));
    // Without the pictures it is still told what changed, and why there are no lines.
    for t in &mut turns { t.before = "0".repeat(40); }
    let lost = Net::of(&home, &folder, &turns);
    assert!(lost.files().iter().any(|f| f.path == "cambia.txt"));
    assert_eq!(lost.text("cambia.txt", 3, review::LARGE), "Ya no guardo esta copia.");
}
