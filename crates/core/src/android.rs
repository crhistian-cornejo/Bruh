//! What the panel knows of the emulator of Android without drawing or running anything: the phones made in Android Studio, the ones
//! that are on, and the project that is built for them.
use crate::simulator::{Device, State};
use std::{collections::HashMap, fs, path::{Path, PathBuf}};

/// `name=value`, a line each, as the emulator and Android Studio write them.
pub fn pairs(text: &str) -> HashMap<String, String> { text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_owned(), v.trim().trim_matches('"').to_owned())).collect() }

/// A phone of Android Studio, on or off.
#[derive(Clone, PartialEq, Debug)]
pub struct Phone { pub device: Device, /** The pixels of its screen, upright. */ pub size: (u32, u32) }
/// The names Android gave its versions since they stopped matching.
fn version(target: &str) -> String {
    let api = target.rsplit('-').next().unwrap_or("").split('.').next().unwrap_or("").parse::<u32>().unwrap_or(0);
    match api { 0 => "Android".into(), 29 => "Android 10".into(), 30 => "Android 11".into(), 31 | 32 => "Android 12".into(), a if a >= 33 => format!("Android {}", a - 20), a => format!("Android (API {a})") }
}
/// The folder of the phones: each has a file that says where it is, and in there how it is made.
pub fn phones(folder: &Path) -> Vec<Phone> {
    let mut all: Vec<Phone> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "ini")).filter_map(|file| {
        let id = file.file_stem()?.to_string_lossy().into_owned();
        let at = pairs(&fs::read_to_string(&file).ok()?);
        let place = at.get("path").map(PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(|| folder.join(format!("{id}.avd")));
        let made = pairs(&fs::read_to_string(place.join("config.ini")).ok()?);
        // Watches, cars and televisions are not phones, and their screen says nothing beside one.
        if made.get("tag.id").is_some_and(|t| ["wear", "tv", "automotive", "desktop"].iter().any(|k| t.contains(k))) { return None; }
        let side = |k: &str| made.get(k).and_then(|v| v.parse().ok()).filter(|n| *n > 0);
        let size = (side("hw.lcd.width").unwrap_or(1080), side("hw.lcd.height").unwrap_or(2400));
        let name = made.get("avd.ini.displayname").filter(|n| !n.is_empty() && !n.starts_with('<')).cloned().unwrap_or_else(|| id.replace('_', " "));
        let target = at.get("target").cloned().or_else(|| made.get("image.sysdir.1").and_then(|d| d.split('/').find(|p| p.starts_with("android-")).map(str::to_owned))).unwrap_or_default();
        Some(Phone { device: Device { id, name, system: version(&target), state: State::Off }, size })
    }).collect();
    all.sort_by(|a, b| a.device.name.to_lowercase().cmp(&b.device.name.to_lowercase()));
    all
}
/// How a phone that is on is reached.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Door { pub pid: u32, pub serial: String, pub port: u16, pub key: Option<String>, /** Only who signed its key gets in: Android Studio, for the ones it opens. */ pub shut: bool }
/// What an emulator tells of itself when it starts, in a file with its number. The files of the ones that died stay behind.
pub fn running(folder: &Path, alive: impl Fn(u32) -> bool) -> HashMap<String, Door> {
    fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| {
        let pid = e.file_name().to_string_lossy().strip_prefix("pid_")?.strip_suffix(".ini")?.parse().ok()?;
        if !alive(pid) { return None; }
        let said = pairs(&fs::read_to_string(e.path()).ok()?);
        let key = said.get("grpc.token").filter(|t| !t.is_empty()).cloned();
        Some((said.get("avd.id")?.clone(), Door { pid, serial: format!("emulator-{}", said.get("port.serial")?), port: said.get("grpc.port").and_then(|p| p.parse().ok()).unwrap_or(0), shut: key.is_none() && said.contains_key("grpc.jwks"), key }))
    }).collect()
}

/// The project nearest to the folder that has its own Gradle and an app, up to three levels down: React Native and Flutter keep it in
/// `android`.
pub fn find(folder: &Path) -> Option<PathBuf> {
    let mut level = vec![folder.to_owned()];
    for _ in 0..4 {
        level.sort();
        let settled = |p: &PathBuf| (p.join("settings.gradle").is_file() || p.join("settings.gradle.kts").is_file()) && p.join(if cfg!(windows) { "gradlew.bat" } else { "gradlew" }).is_file();
        if let Some(found) = level.iter().find(|p| settled(p)) { return Some(found.clone()); }
        level = level.iter().flat_map(|p| fs::read_dir(p).into_iter().flatten().flatten()).filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| { let n = e.file_name(); let n = n.to_string_lossy(); !n.starts_with('.') && !["node_modules", "build", "target", "Pods", "vendor", "DerivedData"].contains(&&*n) }).map(|e| e.path()).collect();
    }
    None
}
/// How the project is called: what its settings say, or its folder, and the one above when it is only `android`.
pub fn title(project: &Path) -> String {
    let said = ["settings.gradle.kts", "settings.gradle"].iter().find_map(|f| fs::read_to_string(project.join(f)).ok()).unwrap_or_default();
    said.lines().find_map(|l| { let v = l.trim().strip_prefix("rootProject.name")?.trim_start().strip_prefix('=')?.trim(); Some(v.trim_matches(['"', '\'']).to_owned()) }).filter(|n| !n.is_empty()).unwrap_or_else(|| {
        let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name(project) == "android" { project.parent().map(name).unwrap_or_default() } else { name(project) }
    })
}
/// The errors of Gradle and of the compilers it runs, each one once and without the folder of the project.
pub fn errors(log: &str, project: &Path) -> Vec<String> {
    let root = format!("{}/", project.to_string_lossy());
    let mut all: Vec<String> = Vec::new();
    for line in log.lines().map(str::trim).filter(|l| l.starts_with("e: ") || l.contains(": error: ") || l.starts_with("ERROR:") || l.starts_with("error:")) {
        let short = line.trim_start_matches("e: ").replace("file://", "").replace(&root, "");
        if !all.contains(&short) { all.push(short); }
    }
    if all.is_empty() {
        // Without a compiler to blame, what Gradle itself says went wrong.
        let mut lines = log.lines().skip_while(|l| !l.starts_with("* What went wrong"));
        lines.next();
        all = lines.take_while(|l| !l.starts_with("* ")).map(str::trim).filter(|l| !l.is_empty()).take(8).map(str::to_owned).collect();
    }
    all
}
/// The app put in the phone last, out of what `dumpsys package` says of the ones that did not come with it.
pub fn latest(said: &str) -> Option<String> {
    let (mut now, mut best): (Option<String>, Option<(String, String)>) = (None, None);
    let mut own = false;
    for line in said.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("Package [") { (now, own) = (rest.split(']').next().map(str::to_owned), false); }
        else if line.starts_with("codePath=") || line.starts_with("path: ") { own = line.contains("/data/app/"); }
        else if let (Some(when), Some(name), true) = (line.strip_prefix("lastUpdateTime="), &now, own) { if best.as_ref().is_none_or(|(b, _)| when > b.as_str()) { best = Some((when.to_owned(), name.clone())); } }
    }
    // The apps of the tests travel beside the one they test, and have no face.
    best.map(|(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn place() -> PathBuf { let p = std::env::temp_dir().join(format!("bruh-android-{}", uuid::Uuid::new_v4())); fs::create_dir_all(&p).unwrap(); p }
    #[test]
    fn the_phones_and_the_ones_that_are_on() {
        let root = place();
        for (id, extra) in [("Pixel_9", "avd.ini.displayname=Pixel 9 Pro\nhw.lcd.width=1280\nhw.lcd.height=2856\n"), ("liso", "avd.name=<build>\n"), ("reloj", "tag.id=android-wear\n")] {
            fs::create_dir_all(root.join(format!("{id}.avd"))).unwrap();
            fs::write(root.join(format!("{id}.avd/config.ini")), extra).unwrap();
            fs::write(root.join(format!("{id}.ini")), "path=/no/existe\ntarget=android-36\n").unwrap();
        }
        let all = phones(&root);
        assert_eq!(all.iter().map(|p| (p.device.name.as_str(), p.device.system.as_str(), p.size)).collect::<Vec<_>>(), [("liso", "Android 16", (1080, 2400)), ("Pixel 9 Pro", "Android 16", (1280, 2856))]);
        fs::write(root.join("pid_7.ini"), "avd.id=liso\nport.serial=5580\ngrpc.port=8580\ngrpc.token=abc\n").unwrap();
        fs::write(root.join("pid_8.ini"), "avd.id=Pixel_9\nport.serial=5554\ngrpc.port=8554\ngrpc.jwks=/x\n").unwrap();
        fs::write(root.join("pid_9.ini"), "avd.id=muerto\nport.serial=5556\n").unwrap();
        let on = running(&root, |pid| pid != 9);
        assert_eq!(on.len(), 2);
        assert_eq!((on["liso"].serial.as_str(), on["liso"].port, on["liso"].key.as_deref(), on["liso"].shut), ("emulator-5580", 8580, Some("abc"), false));
        assert!(on["Pixel_9"].shut);
        assert_eq!([version("android-29"), version("android-32"), version("android-36.1"), version("")], ["Android 10", "Android 12", "Android 16", "Android"]);
        fs::remove_dir_all(&root).unwrap();
    }
    #[test]
    fn the_project_its_errors_and_its_app() {
        let root = place();
        let at = root.join("mi-app/android");
        fs::create_dir_all(at.join("app")).unwrap();
        fs::write(at.join("settings.gradle"), "pluginManagement {}\n").unwrap();
        assert!(find(&root).is_none(), "without its own Gradle it cannot be built");
        fs::write(at.join(if cfg!(windows) { "gradlew.bat" } else { "gradlew" }), "").unwrap();
        assert_eq!(find(&root).as_deref(), Some(&*at));
        assert_eq!(title(&at), "mi-app");
        fs::write(at.join("settings.gradle.kts"), "rootProject.name = \"Bruh\"\n").unwrap();
        assert_eq!(title(&at), "Bruh");
        let log = format!("> Task :app\ne: file://{0}/app/A.kt:3:5 Unresolved reference\ne: file://{0}/app/A.kt:3:5 Unresolved reference\n* What went wrong:\nExecution failed\n", at.display());
        assert_eq!(errors(&log, &at), ["app/A.kt:3:5 Unresolved reference"]);
        assert_eq!(errors("nada\n* What went wrong:\nSDK location not found.\n\n* Try:\nx", &at), ["SDK location not found."]);
        let said = "  Package [com.a] (1):\n    codePath=/data/app/x\n    lastUpdateTime=2026-01-02 10:00:00\n  Package [com.sys] (2):\n    codePath=/system/app\n    lastUpdateTime=2027-01-01 00:00:00\n  Package [com.b] (3):\n    codePath=/data/app/y\n    lastUpdateTime=2026-01-03 09:00:00\n";
        assert_eq!(latest(said).as_deref(), Some("com.b"));
        fs::remove_dir_all(&root).unwrap();
    }
}
