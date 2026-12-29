//! The copies of a project, on a real repository made for the test.
use bruh_core::answer;
use serde_json::{Value, json};
use std::{fs, path::{Path, PathBuf}, process::Command};

struct Place(PathBuf);
impl Place {
    fn new(name: &str) -> Place {
        let place = std::env::temp_dir().join(format!("bruh-core-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&place);
        let project = place.join("Mi Proyecto");
        fs::create_dir_all(project.join("app")).unwrap();
        fs::write(project.join("app/uno.txt"), "a\nb\nc\n").unwrap();
        fs::write(project.join(".gitignore"), ".env\nbuild/\n").unwrap();
        fs::write(project.join(".worktreeinclude"), ".env\n").unwrap();
        fs::write(project.join(".env"), "CLAVE=1\n").unwrap();
        let place = Place(bruh_core::process::plain(&place.canonicalize().unwrap()));
        for args in [&["init", "-q", "-b", "main"][..], &["config", "user.email", "bruh@example.com"], &["config", "user.name", "Bruh"], &["config", "commit.gpgsign", "false"], &["config", "core.autocrlf", "false"], &["add", "-A"], &["commit", "-qm", "inicio"]] { place.git(&place.project(), args); }
        place
    }
    fn project(&self) -> PathBuf { self.0.join("Mi Proyecto") }
    fn git(&self, folder: &Path, args: &[&str]) -> String {
        let out = Command::new("git").args(args).current_dir(folder).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }
    fn copy(&self, name: &str, carry: bool) -> Value {
        ok(json!({"op": "worktree.create", "folder": self.project(), "home": self.0.join("copias"), "name": name, "carry": carry}))
    }
}
impl Drop for Place { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
fn ok(ask: Value) -> Value { let r = answer(&ask); assert!(r["ok"] == true, "{r}"); r["value"].clone() }
fn no(ask: Value) -> String { let r = answer(&ask); assert!(r["ok"] == false, "{r}"); r["error"].as_str().unwrap().to_owned() }
fn with(copy: &Value, op: &str) -> Value { let mut ask = copy.clone(); ask["op"] = json!(op); ask }

#[test]
fn works_apart_and_comes_back() {
    let place = Place::new("vuelve");
    let copy = place.copy("Arreglar el inicio de sesión", false);
    let path = PathBuf::from(copy["path"].as_str().unwrap());
    assert_eq!(copy["branch"], "bruh/arreglar-el-inicio-de-sesion");
    assert_eq!(fs::read_to_string(path.join(".env")).unwrap(), "CLAVE=1\n", "lo que nombra .worktreeinclude va con la copia");
    fs::write(path.join("app/uno.txt"), "a\nB\nc\n").unwrap();
    fs::write(path.join("app/nuevo.bin"), [0u8, 1, 2, 255]).unwrap();
    assert_eq!(fs::read_to_string(place.project().join("app/uno.txt")).unwrap(), "a\nb\nc\n");
    let state = ok(with(&copy, "worktree.state"));
    assert_eq!((state["files"].as_u64(), state["added"].as_u64(), state["removed"].as_u64()), (Some(2), Some(1), Some(1)));
    assert!(no(with(&copy, "worktree.remove")).contains("cambios"));
    // Another change of the user's, in another file, is not in the way.
    fs::write(place.project().join("mio.txt"), "mío\n").unwrap();
    assert_eq!(ok(with(&copy, "worktree.bring"))["files"], 2);
    assert_eq!(fs::read_to_string(place.project().join("app/uno.txt")).unwrap(), "a\nB\nc\n");
    assert_eq!(fs::read(place.project().join("app/nuevo.bin")).unwrap(), [0, 1, 2, 255]);
    assert_eq!(fs::read_to_string(place.project().join("mio.txt")).unwrap(), "mío\n");
    let mut gone = with(&copy, "worktree.remove");
    gone["force"] = json!(true);
    ok(gone);
    assert!(!path.exists() && place.git(&place.project(), &["branch", "--list", "bruh/*"]).is_empty());
}
#[test]
fn a_clash_changes_nothing() {
    let place = Place::new("choque");
    let copy = place.copy("choque", false);
    let path = PathBuf::from(copy["path"].as_str().unwrap());
    fs::write(path.join("app/uno.txt"), "a\nsuyo\nc\n").unwrap();
    fs::write(path.join("otro.txt"), "otro\n").unwrap();
    fs::write(place.project().join("app/uno.txt"), "a\nmío\nc\n").unwrap();
    assert!(no(with(&copy, "worktree.bring")).contains("app/uno.txt"));
    assert_eq!(fs::read_to_string(place.project().join("app/uno.txt")).unwrap(), "a\nmío\nc\n");
    assert!(!place.project().join("otro.txt").exists());
}
#[test]
fn takes_along_what_was_not_committed() {
    let place = Place::new("lleva");
    fs::write(place.project().join("app/uno.txt"), "a\nb\nc\nd\n").unwrap();
    fs::write(place.project().join("suelto.txt"), "suelto\n").unwrap();
    let before = place.git(&place.project(), &["status", "--porcelain"]);
    let (copy, other) = (place.copy("lleva", true), place.copy("lleva", false));
    assert_eq!((copy["carried"].as_u64(), other["carried"].as_u64()), (Some(2), Some(0)));
    assert_eq!(other["branch"], "bruh/lleva-2");
    let path = PathBuf::from(copy["path"].as_str().unwrap());
    assert_eq!(fs::read_to_string(path.join("suelto.txt")).unwrap(), "suelto\n");
    assert_eq!(place.git(&place.project(), &["status", "--porcelain"]), before, "el proyecto no se toca");
    // What came along is not counted as work of the copy, nor brought back twice.
    assert_eq!(ok(with(&copy, "worktree.state"))["files"], 0);
    fs::write(path.join("suelto.txt"), "suelto\ny más\n").unwrap();
    assert_eq!(ok(with(&copy, "worktree.bring"))["files"], 1);
    assert_eq!(fs::read_to_string(place.project().join("suelto.txt")).unwrap(), "suelto\ny más\n");
    ok(with(&other, "worktree.remove"));
}
#[test]
fn a_folder_inside_and_one_without_git() {
    let place = Place::new("dentro");
    let copy = ok(json!({"op": "worktree.create", "folder": place.project().join("app"), "home": place.0.join("copias"), "name": "x"}));
    assert!(Path::new(copy["path"].as_str().unwrap()).ends_with("x/app"));
    assert!(no(json!({"op": "worktree.create", "folder": place.0.join("copias").parent().unwrap(), "name": "x"})).contains("git"));
    assert_eq!(ok(json!({"op": "worktree.can", "folder": place.project()})), true);
}
#[test]
fn commits_and_pushes() {
    let place = Place::new("sube");
    let server = place.0.join("servidor.git");
    place.git(&place.0, &["init", "-q", "--bare", "servidor.git"]);
    place.git(&place.project(), &["remote", "add", "origin", server.to_str().unwrap()]);
    place.git(&place.project(), &["push", "-q", "-u", "origin", "main"]);
    fs::write(place.project().join("app/uno.txt"), "z\n").unwrap();
    let ask = |op: &str| json!({"op": op, "folder": place.project()});
    assert_eq!(ok(ask("git.state"))["dirty"], 1);
    assert!(ok(ask("git.patch"))["patch"].as_str().unwrap().contains("+z"));
    let mut commit = ask("git.commit");
    commit["message"] = json!("Cambia uno\n\nCon «comillas» y $símbolos");
    commit["branch"] = json!("cambia uno");
    assert_eq!(ok(commit.clone())["branch"], "bruh/cambia-uno");
    assert!(no(commit).contains("No hay cambios"));
    let state = ok(ask("git.state"));
    assert_eq!((state["ahead"].as_u64(), state["unpushed"].as_u64(), state["trunk"].as_str()), (Some(1), Some(1), Some("main")));
    ok(ask("git.push"));
    assert_eq!(ok(ask("git.state"))["unpushed"], 0);
    assert!(place.git(&server, &["log", "-1", "--format=%B", "bruh/cambia-uno"]).contains("«comillas» y $símbolos"));
}

#[test]
fn several_at_once_with_the_same_words() {
    let place = Place::new("varias");
    let mut names: Vec<String> = std::thread::scope(|s| (0..4).map(|_| s.spawn(|| place.copy("Compara esto", false)["branch"].as_str().unwrap().to_owned())).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect());
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 4, "cada modelo tiene su copia");
}
#[test]
fn a_merged_copy_leaves_nothing_behind() {
    let place = Place::new("unida");
    let mut copy = place.copy("Unida", false);
    let root = PathBuf::from(copy["root"].as_str().unwrap());
    fs::write(root.join("nuevo.txt"), "x\n").unwrap();
    place.git(&root, &["add", "-A"]);
    place.git(&root, &["commit", "-qm", "Añade nuevo"]);
    let head = place.git(&root, &["rev-parse", "HEAD"]);
    assert!(bruh_core::worktree::holds(&root, &head) && !bruh_core::worktree::holds(&root, "otra"));
    fs::write(root.join("suelto.txt"), "y\n").unwrap();
    assert!(!bruh_core::worktree::holds(&root, &head), "lo que está sin guardar no se pierde");
    copy["op"] = json!("worktree.bring");
    let done = ok(copy.clone());
    assert_eq!((done["files"].as_u64(), &done["commits"]), (Some(2), &json!(["Añade nuevo"])));
    (copy["op"], copy["from"]) = (json!("worktree.remove"), done["from"].clone());
    // Commits that are nowhere else still hold it, until they are known to be in the project.
    assert!(no(copy.clone()).contains("confirmaciones"));
    copy["brought"] = json!(true);
    ok(copy.clone());
    assert!(!root.exists() && place.git(&place.project(), &["branch", "--list", copy["branch"].as_str().unwrap()]).is_empty() && place.project().join("nuevo.txt").exists());
}
#[test]
fn one_merged_by_hand_is_known() {
    let place = Place::new("a-mano");
    fs::write(place.project().join("app/uno.txt"), "a\nb\nc\nmedias\n").unwrap();
    let copy = place.copy("A mano", true);
    let (root, branch) = (PathBuf::from(copy["root"].as_str().unwrap()), copy["branch"].as_str().unwrap().to_owned());
    let joined = || bruh_core::worktree::joined(&copy);
    assert!(!joined(), "una copia recién nacida no está unida");
    fs::write(root.join("nuevo.txt"), "x\n").unwrap();
    place.git(&root, &["add", "nuevo.txt"]);
    place.git(&root, &["commit", "-qm", "Añade nuevo"]);
    assert!(!joined());
    place.git(&place.project(), &["merge", "-q", "--no-edit", &branch]);
    assert!(joined(), "lo suelto es lo que ya traía");
    fs::write(root.join("otro.txt"), "y\n").unwrap();
    assert!(!joined(), "hay trabajo nuevo");
}

/// On a Mac its files are the ones of the project until one of the two changes, with their dates: a compiler finds nothing new.
#[test]
fn a_copy_is_the_same_files() {
    let place = Place::new("clon");
    let project = place.project();
    fs::write(project.join("listo.sh"), "#!/bin/sh\n").unwrap();
    fs::write(project.join("otro.txt"), "confirmado\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        fs::set_permissions(project.join("listo.sh"), fs::Permissions::from_mode(0o755)).unwrap();
        symlink("app/uno.txt", project.join("enlace")).unwrap();
    }
    place.git(&project, &["add", "-A"]);
    place.git(&project, &["commit", "-qm", "más"]);
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
    for file in ["app/uno.txt", "otro.txt"] { fs::File::options().write(true).open(project.join(file)).unwrap().set_modified(old).unwrap(); }
    // One that is not as it was committed, one that is gone and one git does not know.
    fs::write(project.join("otro.txt"), "a medias\n").unwrap();
    fs::File::options().write(true).open(project.join("otro.txt")).unwrap().set_modified(old).unwrap();
    fs::remove_file(project.join(".worktreeinclude")).unwrap();
    fs::write(project.join("suelto.txt"), "suelto\n").unwrap();
    let clean = PathBuf::from(place.copy("limpia", false)["root"].as_str().unwrap());
    assert_eq!(place.git(&clean, &["status", "--porcelain"]), "", "queda como la deja git");
    assert_eq!(fs::read_to_string(clean.join("otro.txt")).unwrap(), "confirmado\n", "lo que está a medias no se cuela");
    assert!(clean.join(".worktreeinclude").exists() && !clean.join("suelto.txt").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::read_link(clean.join("enlace")).unwrap(), Path::new("app/uno.txt"));
        assert_eq!(fs::metadata(clean.join("listo.sh")).unwrap().permissions().mode() & 0o111, 0o111);
    }
    let same = |copy: &Path, file: &str| fs::metadata(copy.join(file)).unwrap().modified().unwrap() == fs::metadata(project.join(file)).unwrap().modified().unwrap();
    if cfg!(target_os = "macos") { assert!(same(&clean, "app/uno.txt") && !same(&clean, "otro.txt")); }
    // With what was not committed, that comes with its date too, and changing the copy does not reach the project.
    let carried = PathBuf::from(place.copy("cargada", true)["root"].as_str().unwrap());
    assert_eq!((fs::read_to_string(carried.join("otro.txt")).unwrap().as_str(), carried.join("suelto.txt").exists(), carried.join(".worktreeinclude").exists()), ("a medias\n", true, false));
    if cfg!(target_os = "macos") { assert!(same(&carried, "otro.txt")); }
    fs::write(carried.join("app/uno.txt"), "suyo\n").unwrap();
    assert_eq!(fs::read_to_string(project.join("app/uno.txt")).unwrap(), "a\nb\nc\n");
    // From another branch, only what is the same in both.
    place.git(&project, &["branch", "vieja", "HEAD~1"]);
    let old = ok(json!({"op": "worktree.create", "folder": project, "home": place.0.join("copias"), "name": "vieja", "base": "vieja"}));
    let old = PathBuf::from(old["root"].as_str().unwrap());
    assert_eq!((place.git(&old, &["status", "--porcelain"]), old.join("otro.txt").exists(), old.join(".worktreeinclude").exists()), (String::new(), false, true));
}

/// What git was told not to look at is work too, and so is what changes without changing its size.
#[test]
fn every_change_is_seen() {
    let place = Place::new("mira");
    let copy = place.copy("mira", false);
    let root = PathBuf::from(copy["root"].as_str().unwrap());
    let files = || ok(with(&copy, "worktree.state"))["files"].as_u64().unwrap();
    assert_eq!(files(), 0);
    let before = place.git(&root, &["ls-files", "-s"]);
    for n in 0..20 { fs::write(root.join("app/uno.txt"), format!("a\nb\n{}\n", if n % 2 == 0 { "x" } else { "c" })).unwrap(); assert_eq!(files(), 1 - n % 2, "vuelta {n}"); }
    assert_eq!(place.git(&root, &["ls-files", "-s"]), before, "su índice no se toca");
    // Staged and then put back in the folder: what counts is the folder.
    fs::write(root.join("app/uno.txt"), "otra\n").unwrap();
    place.git(&root, &["add", "app/uno.txt"]);
    fs::write(root.join("app/uno.txt"), "a\nb\nc\n").unwrap();
    assert_eq!(files(), 0);
    place.git(&root, &["reset", "-q"]);
    for hide in ["--assume-unchanged", "--skip-worktree"] {
        place.git(&root, &["update-index", hide, "app/uno.txt"]);
        fs::write(root.join("app/uno.txt"), "escondido\n").unwrap();
        assert_eq!(files(), 1, "{hide}");
        assert!(no(with(&copy, "worktree.remove")).contains("cambios"));
        fs::write(root.join("app/uno.txt"), "a\nb\nc\n").unwrap();
        place.git(&root, &["update-index", &hide.replace("--", "--no-"), "app/uno.txt"]);
    }
}

#[test]
fn git_preferences_custom_prefix_survives_adoption_and_cleanup() {
    let place = Place::new("prefix");
    let home = place.0.join("copias");
    let project = place.project();
    let copy = ok(json!({"op":"worktree.create", "folder":project, "home":home, "name":"Subir audio", "prefix":"equipo/qa"}));
    assert_eq!(copy["branch"], "equipo/qa/subir-audio");
    let adopted = ok(json!({"op":"worktree.adopt", "folder":project, "home":home, "root":copy["root"]}));
    assert_eq!(adopted["borrowed"], false);
    ok(with(&copy, "worktree.remove"));
    assert!(place.git(&project, &["branch", "--list", "equipo/qa/*"]).is_empty());
    assert_eq!(place.git(&project, &["branch", "--show-current"]), "main");
}
