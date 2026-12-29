//! What the simulator of the panel knows without drawing anything: its devices and the app that is made for it
//! (`Sources/Simulator/{SimulatorBuild,SimulatorLink}.swift`).
use regex::Regex;
use serde_json::Value;
use std::{fs, path::{Path, PathBuf}};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum State { #[default] Off, Starting, On, Stopping }
impl State {
    /// The number that the service of Xcode gives it.
    pub fn code(code: i64) -> State { match code { 2 => State::Starting, 3 => State::On, 4 => State::Stopping, _ => State::Off } }
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Device { pub id: String, pub name: String, pub system: String, pub state: State }
impl Device { pub fn tablet(&self) -> bool { self.name.starts_with("iPad") } }

/// Numbers inside a name count as numbers: «iPhone 17» goes after «iPhone 9».
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |t: &str| -> Vec<(u64, String)> {
        let mut all: Vec<(u64, String)> = Vec::new();
        let mut digits = false;
        for c in t.chars().flat_map(char::to_lowercase) {
            if c.is_ascii_digit() {
                if !digits { all.push((0, String::new())); digits = true; }
                if let Some(last) = all.last_mut() { last.0 = last.0.saturating_mul(10).saturating_add(c as u64 - '0' as u64); }
            } else { all.push((0, c.to_string())); digits = false; }
        }
        all
    };
    parts(a).cmp(&parts(b))
}
/// The phones first, and in each family the newest at the top.
pub fn sorted(mut all: Vec<Device>) -> Vec<Device> {
    all.sort_by(|a, b| a.tablet().cmp(&b.tablet()).then_with(|| natural(&b.name, &a.name)).then_with(|| natural(&b.system, &a.system)));
    all
}
/// The one of the last time, one that is already on, or the newest Pro.
pub fn pick<'a>(all: &'a [Device], kept: Option<&str>) -> Option<&'a Device> {
    all.iter().find(|d| Some(d.id.as_str()) == kept).or_else(|| all.iter().find(|d| d.state == State::On)).or_else(|| all.iter().find(|d| !d.tablet() && d.name.ends_with("Pro"))).or_else(|| all.first())
}
/// How the device is told that it is held: 1 upright, 2 upside down, 3 on its left side and 4 on its right.
pub fn way(degrees: i32) -> u32 { match degrees.rem_euclid(360) { 90 => 3, 180 => 2, 270 => 4, _ => 1 } }

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Project { pub file: PathBuf }
impl Project {
    pub fn name(&self) -> String { self.file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }
    pub fn kind(&self) -> &'static str { if self.file.extension().is_some_and(|e| e == "xcworkspace") { "-workspace" } else { "-project" } }
}
/// The nearest to the folder, up to three levels down: apps made with React Native or Flutter keep it in `ios`. A workspace goes before
/// the project beside it, because it also has its libraries.
pub fn find(folder: &Path) -> Option<Project> {
    let mut level = vec![folder.to_owned()];
    for _ in 0..4 {
        let (mut next, mut found) = (Vec::new(), Vec::new());
        for place in &level {
            for item in fs::read_dir(place).into_iter().flatten().flatten() {
                let (path, name) = (item.path(), item.file_name().to_string_lossy().into_owned());
                if name.starts_with('.') { continue; }
                let end = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                if end == "xcworkspace" || end == "xcodeproj" { found.push(path); }
                else if end.is_empty() && item.file_type().is_ok_and(|t| t.is_dir()) && !["Pods", "Carthage", "DerivedData", "node_modules", "build", "vendor", "checkouts"].contains(&name.as_str()) { next.push(path); }
            }
        }
        found.sort_by_key(|p| (p.extension().is_none_or(|e| e != "xcworkspace"), p.clone()));
        if let Some(file) = found.into_iter().next() { return Some(Project { file }); }
        next.sort();
        level = next;
    }
    None
}
/// The schemes that `xcodebuild -list -json` says. What it warns about goes before and after, with braces of its own.
pub fn schemes(said: &str) -> Vec<String> {
    let lines: Vec<&str> = said.lines().collect();
    let (Some(start), Some(end)) = (lines.iter().position(|l| *l == "{"), lines.iter().rposition(|l| *l == "}")) else { return Vec::new() };
    if start >= end { return Vec::new(); }
    let all: Value = serde_json::from_str(&lines[start..=end].join("\n")).unwrap_or(Value::Null);
    let of = if all["workspace"].is_object() { &all["workspace"] } else { &all["project"] };
    of["schemes"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(str::to_owned)).collect()
}
/// The one chosen before, the one with the name of the project, or the first that is not of tests or a library.
pub fn pick_scheme(schemes: &[String], project: &Project, kept: Option<&str>) -> Option<String> {
    let name = project.name();
    schemes.iter().find(|s| Some(s.as_str()) == kept).or_else(|| schemes.iter().find(|s| **s == name))
        .or_else(|| schemes.iter().find(|s| !["Tests", "UITests", "Package", "Pods-"].iter().any(|t| s.contains(t)))).or_else(|| schemes.first()).cloned()
}
pub fn list_args(project: &Project) -> Vec<String> { ["-list", "-json", project.kind(), &project.file.to_string_lossy()].map(str::to_owned).to_vec() }
/// For any simulator, not for the one in the panel: like this it does not look for the device, which takes longer and fails when Xcode has
/// something left to install.
pub fn make_args(project: &Project, scheme: &str, place: &Path) -> Vec<String> {
    [project.kind(), &project.file.to_string_lossy(), "-scheme", scheme, "-configuration", "Debug", "-destination", "generic/platform=iOS Simulator", "-derivedDataPath", &place.to_string_lossy(), "-quiet", "ARCHS=arm64", "build"].map(str::to_owned).to_vec()
}
/// The app that came out: the one of the scheme, or the last one made.
pub fn product(place: &Path, scheme: &str) -> Option<PathBuf> {
    let folder = place.join("Build/Products/Debug-iphonesimulator");
    let apps: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "app")).collect();
    apps.iter().find(|a| a.file_stem().is_some_and(|n| n == scheme)).cloned().or_else(|| apps.iter().max_by_key(|a| fs::metadata(a).and_then(|m| m.modified()).ok()).cloned())
}
/// Only the errors, each one once and without the folder of the project; not what Xcode says about itself. The ones with a line go first.
pub fn errors(log: &str, folder: &Path) -> Vec<String> {
    let (Ok(wrong), Ok(placed)) = (Regex::new("(^|: )(fatal )?error: "), Regex::new(r":\d+: (fatal )?error: ")) else { return Vec::new() };
    let roots: Vec<String> = [Some(folder.to_owned()), fs::canonicalize(folder).ok()].into_iter().flatten().map(|p| format!("{}/", p.to_string_lossy())).collect();
    let mut all: Vec<String> = Vec::new();
    for line in log.lines().filter(|l| wrong.is_match(l)) {
        let short = roots.iter().fold(line.to_owned(), |l, r| l.replace(r, "")).trim().to_owned();
        if !all.contains(&short) { all.push(short); }
    }
    all.sort_by_key(|l| !placed.is_match(l));
    all
}
/// The last lines of what a tool wrote.
pub fn last(said: &str) -> Vec<String> {
    let all: Vec<String> = said.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
    all[all.len().saturating_sub(4)..].to_vec()
}

/// An app to put in the simulator.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct App { pub file: PathBuf, pub id: String, pub name: String }
/// From what its `Info.plist` says.
pub fn app(file: &Path, info: &Value) -> Result<App, String> {
    let called = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let Some(id) = info["CFBundleIdentifier"].as_str().filter(|_| file.extension().is_some_and(|e| e == "app")) else { return Err(tf!("«{called}» no es una app de iOS.", called = called)) };
    if !info["CFBundleSupportedPlatforms"].as_array().is_some_and(|a| a.iter().any(|p| p == "iPhoneSimulator")) {
        return Err(tf!("«{called}» se compiló para un iPhone de verdad. Hace falta la versión para el simulador.", called = called));
    }
    let name = info["CFBundleDisplayName"].as_str().or_else(|| info["CFBundleName"].as_str()).map(str::to_owned)
        .unwrap_or_else(|| file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    Ok(App { file: file.to_owned(), id: id.to_owned(), name })
}

/// What to make when Xcode has no phone: the newest Pro that its newest iOS knows, out of what `simctl list -j` says. Its name, its kind and
/// its system.
pub fn newest(said: &serde_json::Value) -> Option<(String, String, String)> {
    let number = |v: &str| v.split('.').map(|n| n.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    let system = said["runtimes"].as_array()?.iter().filter(|r| r["isAvailable"] == true && r["identifier"].as_str().is_some_and(|i| i.contains("SimRuntime.iOS"))).max_by_key(|r| number(r["version"].as_str().unwrap_or("")))?;
    let kinds: Vec<(&str, &str)> = system["supportedDeviceTypes"].as_array()?.iter().filter_map(|t| Some((t["name"].as_str()?, t["identifier"].as_str()?))).filter(|(n, _)| n.starts_with("iPhone")).collect();
    let of = |name: &str| name.strip_prefix("iPhone ")?.strip_suffix(" Pro")?.parse::<u32>().ok();
    let (name, kind) = kinds.iter().filter(|(n, _)| of(n).is_some()).max_by_key(|(n, _)| of(n)).or(kinds.last())?;
    Some(((*name).into(), (*kind).into(), system["identifier"].as_str()?.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn device(name: &str, system: &str, state: State) -> Device { Device { id: format!("{name}{system}"), name: name.into(), system: system.into(), state } }
    #[test]
    fn phones_first_and_the_newest_at_the_top() {
        let all = sorted(vec![device("iPad Air", "iOS 18.0", State::Off), device("iPhone 9", "iOS 18.0", State::Off), device("iPhone 17 Pro", "iOS 18.0", State::Off), device("iPhone 17 Pro", "iOS 27.2", State::Off)]);
        let seen: Vec<_> = all.iter().map(|d| format!("{} {}", d.name, d.system)).collect();
        assert_eq!(seen, ["iPhone 17 Pro iOS 27.2", "iPhone 17 Pro iOS 18.0", "iPhone 9 iOS 18.0", "iPad Air iOS 18.0"]);
        assert_eq!(pick(&all, None).unwrap().system, "iOS 27.2");
        assert_eq!(pick(&all, Some("iPad AiriOS 18.0")).unwrap().name, "iPad Air");
        let mut on = all.clone();
        on[2].state = State::On;
        assert_eq!(pick(&on, None).unwrap().name, "iPhone 9");
        assert_eq!([way(0), way(90), way(-90), way(180), way(450)], [1, 3, 4, 2, 3]);
    }
    #[test]
    fn the_project_the_scheme_and_the_errors() {
        let root = std::env::temp_dir().join(format!("bruh-sim-{}", uuid::Uuid::new_v4()));
        for one in ["node_modules/x.xcodeproj", "ios/App.xcodeproj", "ios/App.xcworkspace", "a/b/c/d/e.xcodeproj"] { fs::create_dir_all(root.join(one)).unwrap(); }
        let found = find(&root).unwrap();
        assert_eq!((found.name().as_str(), found.kind()), ("App", "-workspace"));
        let said = "warning {x}\n{\n  \"workspace\" : {\n    \"name\" : \"App\",\n    \"schemes\" : [\n      \"AppTests\",\n      \"Otra\"\n    ]\n  }\n}\n";
        assert_eq!(schemes(said), ["AppTests", "Otra"]);
        assert_eq!(pick_scheme(&schemes(said), &found, None).as_deref(), Some("Otra"));
        assert_eq!(pick_scheme(&schemes(said), &found, Some("AppTests")).as_deref(), Some("AppTests"));
        let log = format!("note: nada\nerror: sin firma\n{0}/ios/A.swift:3:5: error: falta algo\n{0}/ios/A.swift:3:5: error: falta algo\n", root.display());
        assert_eq!(errors(&log, &root), ["ios/A.swift:3:5: error: falta algo", "error: sin firma"]);
        let made = root.join("derived");
        fs::create_dir_all(made.join("Build/Products/Debug-iphonesimulator/Otra.app")).unwrap();
        assert!(product(&made, "Otra").is_some_and(|p| p.ends_with("Otra.app")) && product(&root, "Otra").is_none());
        fs::remove_dir_all(&root).unwrap();
    }
    #[test]
    fn only_apps_for_the_simulator() {
        let at = Path::new("/x/Demo.app");
        assert_eq!(app(at, &json!({"CFBundleIdentifier": "a.b", "CFBundleSupportedPlatforms": ["iPhoneSimulator"], "CFBundleName": "Demo"})).unwrap().name, "Demo");
        assert!(app(at, &json!({"CFBundleIdentifier": "a.b", "CFBundleSupportedPlatforms": ["iPhoneOS"]})).unwrap_err().contains("iPhone de verdad"));
        assert!(app(at, &Value::Null).unwrap_err().contains("no es una app"));
        assert_eq!(last("a\n\nb\nc\nd\ne\n"), ["b", "c", "d", "e"]);
    }
    #[test]
    fn the_phone_that_is_made() {
        let kinds = |all: &[&str]| all.iter().map(|n| serde_json::json!({"name": n, "identifier": n.replace(' ', "-")})).collect::<Vec<_>>();
        let said = serde_json::json!({"runtimes": [{"identifier": "x.SimRuntime.iOS-26-4", "version": "26.4", "isAvailable": true, "supportedDeviceTypes": kinds(&["iPhone 17 Pro"])}, {"identifier": "x.SimRuntime.iOS-27-2", "version": "27.2", "isAvailable": true, "supportedDeviceTypes": kinds(&["iPhone 18 Pro Max", "iPhone 17 Pro", "iPhone 18 Pro", "iPad mini"])}, {"identifier": "x.SimRuntime.watchOS-30", "version": "30.0", "isAvailable": true}]});
        assert_eq!(super::newest(&said), Some(("iPhone 18 Pro".into(), "iPhone-18-Pro".into(), "x.SimRuntime.iOS-27-2".into())));
        assert_eq!(super::newest(&serde_json::json!({"runtimes": []})), None);
    }
}
