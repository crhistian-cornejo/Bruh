//! Files of the user: where Bruh may look, finding them, and what never opens by itself because it would run.
use crate::platform::{Found, Platform};
use crate::sight::fold;
use serde_json::{Value, json};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}
const PACKAGES: [&str; 7] = [".app", ".photoslibrary", ".musiclibrary", ".tvlibrary", ".xcodeproj", ".framework", ".bundle"];
const SECRETS: [&str; 11] = ["pem", "key", "p12", "pfx", "keychain", "keychain-db", "kdbx", "env", "ovpn", "mobileprovision", "ppk"];
fn ending(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
fn real(path: &Path) -> PathBuf {
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    // Windows gives the long form, which nothing else understands.
    path.to_str().and_then(|p| p.strip_prefix(r"\\?\")).filter(|p| !p.starts_with("UNC")).map_or(path.clone(), PathBuf::from)
}
/// Personal files, without hidden folders, libraries of apps, keys or the inside of packages.
pub fn visible(path: &Path, home: &Path) -> bool {
    let path = real(path);
    let home = real(home);
    let under = |base: &Path| path.strip_prefix(base).ok().map(Path::to_path_buf);
    let place = if cfg!(windows) {
        if let Some(rest) = under(&home) {
            let first = rest.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase());
            if first.is_none_or(|f| f == "appdata" || f == "ntuser.dat") {
                return false;
            }
            Some(rest)
        } else {
            // Another disk, never the one of the system.
            let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
            let mut parts = path.components();
            match (parts.next(), parts.next()) {
                (Some(Component::Prefix(disk)), Some(Component::RootDir)) if !disk.as_os_str().eq_ignore_ascii_case(&system) => Some(parts.collect()),
                _ => None,
            }
        }
    } else {
        under(&home.join("Library/Mobile Documents"))
            .or_else(|| under(&home.join("Library/CloudStorage")))
            .or_else(|| under(&home).filter(|rest| rest.components().next().is_some_and(|c| c.as_os_str() != "Library")))
            .or_else(|| under(Path::new("/Volumes")))
            .or_else(|| under(Path::new("/Users/Shared")))
    };
    let Some(place) = place else { return false };
    let parts: Vec<String> = place.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    if parts.is_empty() || parts.iter().any(|p| p.starts_with('.') || p == "node_modules" || p == "$recycle.bin" || p == "system volume information")
    {
        return false;
    }
    if parts[..parts.len() - 1].iter().any(|p| PACKAGES.iter().any(|end| p.ends_with(end))) {
        return false;
    }
    !SECRETS.contains(&ending(&path).as_str())
}
/// A file the model named, if it exists and may be used.
pub fn file(raw: &Value) -> Result<PathBuf, String> {
    let text = raw.as_str().unwrap_or("");
    if text.is_empty() {
        return Err("Falta la ruta.".into());
    }
    let clean =
        text.strip_prefix("file://").map(|t| unquote(if cfg!(windows) { t.trim_start_matches('/') } else { t })).unwrap_or_else(|| text.to_owned());
    let path = match clean.strip_prefix("~/").or_else(|| clean.strip_prefix(r"~\")) {
        Some(rest) => home().join(rest),
        None if clean == "~" => home(),
        None => PathBuf::from(&clean),
    };
    // Only to look at one of these, Windows calls that computer and tells it who the user is.
    if cfg!(windows) && remote(&clean) {
        return Err(format!("Bruh no abre esa ubicación: {text}"));
    }
    if !path.is_absolute() || !path.exists() {
        return Err(format!("No existe: {text}"));
    }
    if visible(&path, &home()) { Ok(path) } else { Err(format!("Bruh no abre esa ubicación: {text}")) }
}
/// `\\\\computer\\folder` and the names of devices, however the bars are written. A network folder with a letter of its own is a disk.
fn remote(path: &str) -> bool {
    path.starts_with(['\\', '/']) && path[1..].starts_with(['\\', '/'])
}
fn unquote(text: &str) -> String {
    let (bytes, mut out, mut at) = (text.as_bytes(), Vec::new(), 0);
    while at < bytes.len() {
        match (bytes[at], text.get(at + 1..at + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
/// Opening these would run something.
pub fn runs(path: &Path) -> bool {
    const RUN: [&str; 58] = [
        "app",
        "command",
        "tool",
        "terminal",
        "workflow",
        "action",
        "pkg",
        "mpkg",
        "dmg",
        "scpt",
        "scptd",
        "applescript",
        "jar",
        "webloc",
        "inetloc",
        "fileloc",
        "url",
        "shortcut",
        "prefpane",
        "mobileconfig",
        "sh",
        "zsh",
        "bash",
        "py",
        "rb",
        "pl",
        "js", // Windows.
        "exe",
        "com",
        "bat",
        "cmd",
        "ps1",
        "psm1",
        "psd1",
        "msi",
        "msix",
        "msixbundle",
        "appx",
        "appxbundle",
        "appinstaller",
        "vbs",
        "vbe",
        "jse",
        "wsf",
        "wsh",
        "hta",
        "scr",
        "cpl",
        "msc",
        "reg",
        "lnk",
        "pif",
        "inf",
        "iso",
        "img",
        "vhd",
        "vhdx",
        "chm",
    ];
    let ending = ending(path);
    if RUN.contains(&ending.as_str()) {
        return true;
    }
    let Ok(facts) = std::fs::metadata(path) else { return true };
    if facts.is_dir() {
        return ["bundle", "framework", "plugin", "kext", "appex", "xpc", "qlgenerator", "saver", "component", "vst", "vst3"]
            .contains(&ending.as_str());
    }
    #[cfg(unix)]
    if ending.is_empty() && std::os::unix::fs::PermissionsExt::mode(&facts.permissions()) & 0o111 != 0 {
        return true;
    }
    std::fs::File::open(path).ok().is_some_and(|mut f| {
        let mut head = [0u8; 4];
        use std::io::Read;
        f.read_exact(&mut head).is_ok()
            && (head.starts_with(b"#!")
                || head.starts_with(b"MZ")
                || head == *b"\x7fELF"
                || matches!(u32::from_be_bytes(head), 0xcffa_edfe | 0xcefa_edfe | 0xcafe_babe))
    })
}

/// Names first, then titles and authors, then what is written inside. The newest wins a tie.
pub fn score(text: &str, name: &str, about: &str) -> u8 {
    let (text, name, about) = (fold(text), fold(name), fold(about));
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        0
    } else if name.contains(&words.join(" ")) {
        4
    } else if words.iter().all(|w| name.contains(w)) {
        3
    } else if words.iter().all(|w| name.contains(w) || about.contains(w)) {
        2
    } else {
        1
    }
}
/// Whether a file is of one of the kinds, by its ending. The index of the Mac knows it better; this is for where there is none.
pub fn is_kind(path: &Path, kind: &str) -> bool {
    let list: &[&str] = match kind {
        "audio" => &["mp3", "wav", "aiff", "aif", "m4a", "flac", "ogg", "opus", "wma", "aac", "caf"],
        "video" => &["mp4", "mov", "mkv", "avi", "webm", "wmv", "m4v", "mpg", "mpeg"],
        "image" => &["png", "jpg", "jpeg", "heic", "webp", "gif", "tiff", "tif", "bmp", "svg", "psd", "raw", "avif"],
        "pdf" => &["pdf"],
        "document" => &["pdf", "doc", "docx", "odt", "rtf", "pages", "epub", "ppt", "pptx", "key", "xls", "xlsx", "numbers", "odp", "ods"],
        "text" => &["txt", "md", "csv", "json", "xml", "html", "log", "yaml", "yml", "toml", "rs", "swift", "ts", "js", "py", "c", "h", "cpp"],
        "presentation" => &["ppt", "pptx", "key", "odp"],
        "spreadsheet" => &["xls", "xlsx", "numbers", "ods", "csv"],
        "folder" => return path.is_dir(),
        _ => return true,
    };
    list.contains(&ending(path).as_str())
}
fn seconds(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs() as i64)
}
/// The names in the usual places, for what the index skips.
fn walk(text: &str, kind: &str, days: Option<u32>) -> Vec<Found> {
    let (home, end) = (home(), Instant::now() + Duration::from_secs(4));
    let wanted = fold(text);
    let words: Vec<&str> = wanted.split_whitespace().collect();
    let since = days.map(|d| seconds(SystemTime::now()) - i64::from(d) * 86_400);
    let mut places: Vec<PathBuf> =
        ["Desktop", "Downloads", "Documents", "Music", "Movies", "Videos", "Pictures"].iter().map(|p| home.join(p)).collect();
    places.push(home.join("Library/Mobile Documents/com~apple~CloudDocs"));
    places.extend(["OneDrive", "OneDriveCommercial"].iter().filter_map(|name| std::env::var_os(name).map(PathBuf::from)));
    let (mut found, mut queue) = (Vec::new(), std::collections::VecDeque::from(places));
    while let Some(folder) = queue.pop_front() {
        for item in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if Instant::now() > end || found.len() >= 200 {
                return found;
            }
            let (path, name) = (item.path(), item.file_name().to_string_lossy().into_owned());
            let Ok(facts) = item.metadata() else { continue };
            if name.starts_with('.') || name == "node_modules" {
                continue;
            }
            if facts.is_dir() && !PACKAGES.contains(&format!(".{}", ending(&path)).as_str()) {
                queue.push_back(path.clone());
            }
            let (low, changed) = (fold(&name), facts.modified().map_or(0, seconds));
            if words.iter().all(|w| low.contains(w))
                && since.is_none_or(|s| changed >= s)
                && is_kind(&path, kind)
                && (!facts.is_dir() || kind == "folder" || !words.is_empty())
                && visible(&path, &home)
            {
                found.push(Found { path, changed, bytes: facts.is_file().then_some(facts.len()), ..Found::default() });
            }
        }
    }
    found
}
/// 2026-12-15T09:30:00Z, without a library of dates.
pub fn date(seconds: i64) -> String {
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
}
pub(crate) fn search(os: &dyn Platform, input: &Value) -> Result<String, String> {
    let (text, kind) = (input["query"].as_str().unwrap_or("").trim(), input["kind"].as_str().unwrap_or("any"));
    let days = input["days"].as_i64().map(|d| d.clamp(0, 36_500) as u32);
    let limit = input["limit"].as_i64().unwrap_or(12).clamp(1, 50) as usize;
    if !crate::tools::KINDS.contains(&kind) {
        return Err(format!("Tipo desconocido. Usa: {}", crate::tools::KINDS.join(", ")));
    }
    // What the model writes is only ever a word: nothing of it can close the question to the index.
    let words: Vec<String> =
        text.split_whitespace().take(8).map(|w| w.chars().filter(|c| !"\"\\*'".contains(*c)).collect()).filter(|w: &String| !w.is_empty()).collect();
    if words.is_empty() && kind == "any" && days.is_none() {
        return Err("Escribe qué buscar, un tipo o un número de días.".into());
    }
    let home = home();
    let mut found: Vec<Found> = os.search(&words, kind, days).into_iter().filter(|f| visible(&f.path, &home)).collect();
    if found.is_empty() && (!text.is_empty() || cfg!(windows)) {
        found = walk(text, kind, days);
    }
    let mut rows: Vec<(u8, Found)> = found
        .into_iter()
        .map(|f| {
            let about = [f.title.as_deref(), f.by.as_deref(), f.album.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ");
            (score(text, &f.path.file_name().unwrap_or_default().to_string_lossy(), &about), f)
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse((r.0, r.1.changed)));
    let total = rows.len();
    let files: Vec<Value> = rows
        .into_iter()
        .take(limit)
        .map(|(points, f)| {
            let bytes = f.bytes.or_else(|| std::fs::metadata(&f.path).ok().filter(|m| m.is_file()).map(|m| m.len()));
            let mut row = json!({"path": f.path, "modified": date(f.changed)});
            for (name, value) in
                [("bytes", json!(bytes)), ("title", json!(f.title)), ("by", json!(f.by)), ("seconds", json!(f.seconds.map(|s| s.round() as i64)))]
            {
                if !value.is_null() {
                    row[name] = value;
                }
            }
            if points == 1 {
                row["match"] = json!("contenido");
            }
            row
        })
        .collect();
    Ok(json!({"total": total, "files": files}).to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_path_of_another_computer_is_told_apart() {
        for path in [r"\\casa\x\a.txt", "//casa/x", r"\\?\C:\a", r"\/casa/x"] { assert!(super::remote(path), "{path}"); }
        for path in [r"C:\Users\a.txt", "/Users/ana", "", "/"] { assert!(!super::remote(path), "{path}"); }
    }
}
