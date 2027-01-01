//! What a project is written in: how much of each language there is, by the size of its files, as GitHub tells it. What was taken from
//! others, what is made by a tool and what is not code, such as notes and data, do not count.
use crate::files;
use std::{collections::HashMap, path::Path};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share { pub name: &'static str, /** The colour each one is known by. */ pub color: u32, /** How its files end, or their name when they have no ending. */ pub end: &'static str, /** From 0 to 1, of all the code. */ pub part: f32 }

/// The code of others, or what a tool wrote, though git keeps it.
const PASSED: [&str; 7] = ["node_modules", "vendor", "third_party", "Pods", "Carthage", "dist", "__generated__"];
const MADE: [&str; 5] = [".min.js", ".min.css", ".bundle.js", ".g.dart", ".d.ts"];
/// The names and colours of Linguist, which everyone knows from GitHub.
const KNOWN: [(&str, u32, &[&str]); 52] = [
    ("Rust", 0xdea584, &["rs"]), ("Swift", 0xf05138, &["swift"]), ("Kotlin", 0xa97bff, &["kt", "kts"]), ("Java", 0xb07219, &["java"]),
    ("TypeScript", 0x3178c6, &["ts", "tsx", "mts", "cts"]), ("JavaScript", 0xf1e05a, &["js", "jsx", "mjs", "cjs"]), ("Python", 0x3572a5, &["py", "pyi", "pyw"]),
    ("HTML", 0xe34c26, &["html", "htm"]), ("CSS", 0x663399, &["css"]), ("SCSS", 0xc6538c, &["scss"]), ("Sass", 0xa53b70, &["sass"]), ("Less", 0x1d365d, &["less"]),
    ("Astro", 0xff5a03, &["astro"]), ("Vue", 0x41b883, &["vue"]), ("Svelte", 0xff3e00, &["svelte"]), ("MDX", 0xfcb32c, &["mdx"]),
    ("C", 0x555555, &["c", "h"]), ("C++", 0xf34b7d, &["cpp", "cc", "cxx", "hpp", "hh", "hxx"]), ("C#", 0x178600, &["cs"]), ("F#", 0xb845fc, &["fs", "fsx"]),
    ("Objective-C", 0x438eff, &["m"]), ("Objective-C++", 0x6866fb, &["mm"]), ("Go", 0x00add8, &["go"]), ("Ruby", 0x701516, &["rb", "rake", "gemspec"]),
    ("PHP", 0x4f5d95, &["php"]), ("Dart", 0x00b4ab, &["dart"]), ("Scala", 0xc22d40, &["scala", "sc"]), ("Groovy", 0x4298b8, &["groovy", "gradle"]),
    ("Elixir", 0x6e4a7e, &["ex", "exs"]), ("Erlang", 0xb83998, &["erl", "hrl"]), ("Haskell", 0x5e5086, &["hs"]), ("OCaml", 0xef7a08, &["ml", "mli"]), ("Clojure", 0xdb5855, &["clj", "cljs", "cljc"]),
    ("Lua", 0x000080, &["lua"]), ("R", 0x198ce7, &["r"]), ("Julia", 0xa270ba, &["jl"]), ("Perl", 0x0298c3, &["pl", "pm"]), ("Zig", 0xec915c, &["zig"]), ("Nim", 0xffc200, &["nim"]),
    ("Solidity", 0xaa6746, &["sol"]), ("GDScript", 0x355570, &["gd"]), ("GLSL", 0x5686a5, &["glsl", "vert", "frag"]), ("HLSL", 0xaace60, &["hlsl"]), ("Metal", 0x8f14e9, &["metal"]), ("WGSL", 0x1a5e9a, &["wgsl"]),
    ("Assembly", 0x6e4c13, &["asm", "s"]), ("Shell", 0x89e051, &["sh", "bash", "zsh", "fish"]), ("PowerShell", 0x012456, &["ps1", "psm1"]), ("Batchfile", 0xc1f12e, &["bat", "cmd"]),
    ("Nix", 0x7e7eff, &["nix"]), ("HCL", 0x844fba, &["tf", "hcl"]), ("TeX", 0x3d6117, &["tex"]),
];
/// The ones that are known by their whole name.
const NAMED: [(&str, u32, &[&str]); 3] = [("Dockerfile", 0x384d54, &["dockerfile"]), ("Makefile", 0x427819, &["makefile", "gnumakefile"]), ("CMake", 0xda3434, &["cmakelists.txt"])];

/// Every language there is, with nothing of any.
pub fn known() -> impl Iterator<Item = Share> { KNOWN.iter().chain(&NAMED).map(|l| Share { name: l.0, color: l.1, end: l.2[0], part: 0.0 }) }
fn language(path: &str) -> Option<(&'static str, u32, &'static str)> {
    let low = path.to_lowercase();
    let (over, name) = low.rsplit_once('/').unwrap_or(("", &low));
    if over.split('/').any(|f| PASSED.iter().any(|p| p.eq_ignore_ascii_case(f))) || MADE.iter().any(|end| name.ends_with(end)) { return None; }
    let found = |all: &'static [(&'static str, u32, &'static [&'static str])], what: &str| all.iter().find(|l| l.2.contains(&what)).map(|l| (l.0, l.1, l.2[0]));
    found(&NAMED, name).or_else(|| found(&KNOWN, name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty())?.1))
}
/// The most used first. Nothing when there is no code. It looks at every file of the project, without reading them: for another thread.
pub fn of(folder: &Path) -> Vec<Share> {
    let mut sizes: HashMap<(&'static str, u32, &'static str), u64> = HashMap::new();
    for path in files::all(folder) {
        let Some(one) = language(&path) else { continue };
        // A link is counted where it leads, if that is in the project.
        let Ok(what) = folder.join(&path).symlink_metadata() else { continue };
        if what.is_file() { *sizes.entry(one).or_default() += what.len(); }
    }
    let all: u64 = sizes.values().sum();
    let mut shares: Vec<Share> = sizes.into_iter().filter(|s| s.1 > 0).map(|((name, color, end), size)| Share { name, color, end, part: (size as f64 / all as f64) as f32 }).collect();
    shares.sort_by(|a, b| b.part.total_cmp(&a.part).then_with(|| a.name.cmp(b.name)));
    shares
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_counts_is_the_code_of_the_project() {
        let home = std::env::temp_dir().join(format!("bruh-lenguas-{}", crate::model::id()));
        let put = |path: &str, size: usize| { let file = home.join(path); std::fs::create_dir_all(file.parent().unwrap()).unwrap(); std::fs::write(file, "x".repeat(size)).unwrap(); };
        put("src/main.rs", 600); put("src/LIB.RS", 100); put("web/app.tsx", 200); put("web/otro.ts", 50); put("Dockerfile", 50);
        // None of these is code that somebody wrote here.
        for path in ["vendor/de/otros.c", "web/node_modules/a/b.js", "web/a.min.js", "README.md", "datos.json", ".rs", "vacio.py"] { put(path, if path == "vacio.py" { 0 } else { 9_000 }); }
        let seen = |all: Vec<Share>| all.iter().map(|s| (s.name, (s.part * 100.0).round() as u32)).collect::<Vec<_>>();
        let right = [("Rust", 70), ("TypeScript", 25), ("Dockerfile", 5)];
        assert_eq!(seen(of(&home)), right, "without git");
        put("hecho/grande.go", 9_000); put(".gitignore", 0); std::fs::write(home.join(".gitignore"), "hecho/\n").unwrap();
        crate::git::say(&home, &["init", "-q"]).unwrap();
        assert_eq!(seen(of(&home)), right, "what git ignores does not count");
        std::fs::remove_dir_all(&home).unwrap();
        assert!(of(&home).is_empty());
    }
    #[test]
    fn each_ending_is_of_one_language() {
        let mut seen = std::collections::HashSet::new();
        for end in KNOWN.iter().flat_map(|l| l.2) { assert!(seen.insert(end) && *end == end.to_lowercase(), "{end}"); }
    }
}
