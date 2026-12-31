//! The webs of a project that are ready to be started: which they are, with what they are made and the command that serves them.
//! It only reads: nothing of the project is run to know it.
use serde_json::Value;
use std::{path::{Path, PathBuf}, sync::LazyLock};
use regex::Regex;

/// What makes a package a web, the first that matches: the ones that are built over another go before it.
const MADE: [(&str, &str); 16] = [
    ("astro", "Astro"), ("next", "Next.js"), ("nuxt", "Nuxt"), ("@angular/core", "Angular"), ("@sveltejs/kit", "SvelteKit"), ("@react-router/dev", "React Router"), ("@remix-run/dev", "Remix"),
    ("gatsby", "Gatsby"), ("@docusaurus/core", "Docusaurus"), ("vitepress", "VitePress"), ("@11ty/eleventy", "Eleventy"), ("react-scripts", "React"), ("@vue/cli-service", "Vue"), ("vite", "Vite"), ("parcel", "Parcel"), ("webpack-dev-server", "Webpack"),
];
/// Vite says little: what is written with it says more.
const WITH_VITE: [(&str, &str); 4] = [("react", "React"), ("vue", "Vue"), ("svelte", "Svelte"), ("solid-js", "Solid")];
/// The scripts that serve it while it is worked on, in the order they are looked for.
const SCRIPTS: [&str; 4] = ["dev", "develop", "start", "serve"];
/// What is downloaded or built, and what only tries other things.
const SKIPPED: [&str; 12] = ["node_modules", "target", "dist", "build", "out", "vendor", "coverage", "fixtures", "tests", "test", "examples", "templates"];
/// Where a page with no package is kept. Any other `index.html` may be a report or a sample.
const PLAIN: [&str; 6] = ["web", "www", "site", "landing", "website", "docs"];
/// How deep they are looked for, in how many folders and how many are told.
const DEEP: usize = 3;
const FOLDERS: usize = 400;
const MOST: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub name: String, /** With what it is made: «Astro», «Next.js». */ pub made: &'static str,
    /// From the project to it. Empty when it is the project.
    pub place: PathBuf,
    /// What serves it, from the folder of the project.
    pub command: String,
    /// It has to bring its packages first, which takes a while.
    pub fresh: bool,
}

/// The webs of a project, the nearest to its root first.
pub fn find(root: &Path) -> Vec<Site> {
    let (mut all, mut next, mut seen) = (vec![], vec![PathBuf::new()], 0);
    for _ in 0..=DEEP {
        let mut below = vec![];
        for place in std::mem::take(&mut next) {
            seen += 1;
            if seen > FOLDERS || all.len() >= MOST { return all; }
            if let Some(site) = read(root, &place) { all.push(site); continue; }
            let mut inside: Vec<PathBuf> = std::fs::read_dir(root.join(&place)).into_iter().flatten().flatten()
                // A link may lead back up, or out of the project.
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .filter_map(|e| e.file_name().into_string().ok()).filter(|n| !n.starts_with('.') && !SKIPPED.contains(&n.as_str())).map(|n| place.join(n)).collect();
            inside.sort();
            below.extend(inside);
        }
        next = below;
    }
    all
}
fn read(root: &Path, place: &Path) -> Option<Site> {
    let at = root.join(place);
    let folder = at.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let Ok(package) = std::fs::read(at.join("package.json")) else {
        let kept = place.as_os_str().is_empty() || PLAIN.contains(&folder.as_str());
        let python = if cfg!(windows) { "python" } else { "python3" };
        return (kept && at.join("index.html").is_file()).then(|| Site { name: folder, made: "HTML", command: inside(place, &format!("{python} -u -m http.server 8000 --bind localhost")), place: place.into(), fresh: false });
    };
    let package: Value = serde_json::from_slice(&package).ok()?;
    let has = |name: &str| ["dependencies", "devDependencies"].iter().any(|k| package[*k].get(name).is_some());
    // The page of an app of the desktop is seen in its own window.
    if has("electron") { return None; }
    let made = MADE.iter().find(|(name, _)| has(name)).map(|(name, made)| if *name == "vite" { WITH_VITE.iter().find(|(n, _)| has(n)).map_or(*made, |w| w.1) } else { made })?;
    // A library has Vite too, and its `dev` only builds it again.
    let script = SCRIPTS.iter().find(|s| package["scripts"][**s].as_str().is_some_and(|does| !["tsc", "tsup", "build", "rollup"].iter().any(|b| does.split(|c: char| !c.is_alphanumeric()).any(|w| w == *b))))?;
    let up = || at.ancestors().take_while(|p| p.starts_with(root));
    let here = |names: &[&str]| up().any(|p| names.iter().any(|n| p.join(n).exists()));
    let tool = if here(&["pnpm-lock.yaml"]) { "pnpm" } else if here(&["yarn.lock"]) { "yarn" } else if here(&["bun.lock", "bun.lockb"]) { "bun" } else { "npm" };
    let fresh = !here(&["node_modules", ".pnp.cjs"]);
    let serve = format!("{tool} run {script}");
    let command = inside(place, &if fresh { format!("{tool} install && {serve}") } else { serve });
    // «@casa/web» is «web»: the scope says nothing here.
    let name = package["name"].as_str().map(|n| n.rsplit('/').next().unwrap_or(n).trim()).filter(|n| !n.is_empty()).map_or(folder, |n| n.chars().filter(|c| !c.is_control()).take(48).collect());
    Some(Site { name, made, place: place.into(), command, fresh })
}
/// The same command, run from the folder of the web.
fn inside(place: &Path, command: &str) -> String {
    let place = place.to_string_lossy();
    if place.is_empty() { return command.into(); }
    // A folder may be called anything, and its name goes to a shell.
    let quoted = if cfg!(windows) { format!("\"{place}\"") } else { format!("'{}'", place.replace('\'', r"'\''")) };
    format!("cd {quoted} && {command}")
}

/// Where a server says it is, of what it wrote: the line of its local address before any other one it names.
pub fn address(said: &str) -> Option<String> {
    static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https?://(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1?\])(?::\d+)?(?:/[\w./~-]*)?").expect("written here"));
    let of = |line: &str| URL.find(line).and_then(|m| crate::door::address(m.as_str()));
    said.lines().filter(|l| l.to_lowercase().contains("local:") || l.contains("Local ")).find_map(of).or_else(|| said.lines().find_map(of))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Place(PathBuf);
    impl Place {
        fn new(name: &str, files: &[(&str, &str)]) -> Place {
            let at = std::env::temp_dir().join(format!("bruh-sites-{name}-{}", std::process::id()));
            for (file, text) in files { let to = at.join(file); std::fs::create_dir_all(to.parent().unwrap()).unwrap(); std::fs::write(to, text).unwrap(); }
            Place(at)
        }
    }
    impl Drop for Place { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

    #[test]
    fn the_webs_of_a_project_are_found_with_what_serves_them() {
        let p = Place::new("varias", &[
            ("package.json", r#"{"scripts": {"dev": "turbo dev"}, "devDependencies": {"turbo": "2"}}"#), ("pnpm-lock.yaml", ""), ("node_modules/astro/package.json", r#"{"scripts": {"dev": "astro dev"}, "dependencies": {"astro": "1"}}"#),
            ("apps/landing/package.json", r#"{"name": "@casa/landing", "scripts": {"dev": "astro dev", "build": "astro build"}, "dependencies": {"astro": "7"}}"#),
            ("apps/panel/package.json", r#"{"scripts": {"dev": "vite"}, "dependencies": {"react": "19"}, "devDependencies": {"vite": "8"}}"#),
            ("apps/escritorio/package.json", r#"{"scripts": {"dev": "vite"}, "devDependencies": {"vite": "8", "electron": "40"}}"#),
            ("packages/ui/package.json", r#"{"scripts": {"dev": "vite build --watch"}, "devDependencies": {"vite": "8"}}"#),
            ("packages/api/package.json", r#"{"scripts": {"dev": "node server.js"}}"#),
        ]);
        let all = find(&p.0);
        assert_eq!(all.iter().map(|s| (s.name.as_str(), s.made)).collect::<Vec<_>>(), [("landing", "Astro"), ("panel", "React")]);
        #[cfg(unix)]
        assert_eq!(all[0].command, "cd 'apps/landing' && pnpm run dev");
        assert!(!all[0].fresh);
    }
    #[test]
    fn one_alone_brings_its_packages_first() {
        let p = Place::new("sola", &[("package.json", r#"{"name": "tienda", "scripts": {"start": "ng serve"}, "dependencies": {"@angular/core": "21"}}"#)]);
        assert_eq!(find(&p.0), [Site { name: "tienda".into(), made: "Angular", place: PathBuf::new(), command: "npm install && npm run start".into(), fresh: true }]);
    }
    #[test]
    fn a_page_with_no_package_is_served_and_a_report_is_not() {
        let p = Place::new("lisa", &[("landing/index.html", "<h1>"), ("informes/index.html", "<h1>")]);
        let all = find(&p.0);
        assert_eq!(all.iter().map(|s| (s.name.as_str(), s.made)).collect::<Vec<_>>(), [("landing", "HTML")]);
        assert!(all[0].command.contains("--bind localhost"));
    }
    #[cfg(unix)]
    #[test]
    fn the_name_of_a_folder_never_runs() { assert_eq!(inside(Path::new("a'; rm -rf $HOME"), "x"), r"cd 'a'\''; rm -rf $HOME' && x"); }
    #[test]
    fn where_it_serves_is_always_said_as_localhost() {
        for (said, at) in [
            ("┃ Local    http://127.0.0.1:4173/\n┃ Network  use --host", "http://localhost:4173/"),
            ("  ➜  Local:   http://localhost:5174/\n", "http://localhost:5174/"),
            ("proxy http://localhost:8787\n - Local:        http://localhost:3000\n", "http://localhost:3000"),
            ("Serving HTTP on ::1 port 8000 (http://[::1]:8000/) ...", "http://localhost:8000/"),
            ("listening on http://0.0.0.0:8080", "http://localhost:8080"),
        ] { assert_eq!(address(said).as_deref(), Some(at), "{said}"); }
        for none in ["", "ready", "Network: http://192.168.1.4:3000", "https://astro.build"] { assert_eq!(address(none), None, "{none}"); }
    }
}
