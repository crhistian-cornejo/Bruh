//! Makes a phone of Android with the tools that Google gives for it, so nobody has to open Android Studio: brings the system when it is
//! not here, which is what takes long, and leaves the phone ready to start at once the next times.
use super::{Kit, java, order, phones};
use std::{io::{Read, Write}, path::PathBuf, process::{Command, Stdio}, sync::{Arc, atomic::{AtomicU32, Ordering}}};

const CHIP: &str = if cfg!(target_arch = "aarch64") { "arm64-v8a" } else { "x86_64" };

fn tool(kit: &Kit, name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) { format!("{name}.bat") } else { name.to_owned() };
    let base = kit.root.join("cmdline-tools");
    let mut all: Vec<PathBuf> = std::fs::read_dir(&base).into_iter().flatten().flatten().map(|e| e.path()).collect();
    // `latest` first, and then the newest of the numbered ones.
    all.sort_by_key(|p| (p.file_name().is_some_and(|n| n == "latest"), p.clone()));
    all.into_iter().rev().map(|p| p.join("bin").join(&file)).find(|p| p.is_file())
}
/// Whether phones can be made here: Android Studio does not always bring these tools.
pub fn able(kit: &Kit) -> bool { tool(kit, "sdkmanager").is_some() && tool(kit, "avdmanager").is_some() }
fn command(kit: &Kit, name: &str) -> Result<Command, String> {
    let mut c = order(&tool(kit, name).ok_or("Faltan las herramientas de línea de comandos de Android: en Android Studio, SDK Manager › SDK Tools › Android SDK Command-line Tools.")?, kit);
    if let Some(java) = java() { c.env("JAVA_HOME", java); }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    Ok(c)
}
/// The number of a version, to compare: 37.0 comes after 36.1.
fn version(package: &str) -> Option<(u32, u32)> {
    let mut parts = package.split(';');
    if parts.next()? != "system-images" { return None; }
    let (number, kind, chip) = (parts.next()?.strip_prefix("android-")?, parts.next()?, parts.next()?.trim());
    if kind != "google_apis_playstore" || chip != CHIP { return None; }
    let (a, b) = number.split_once('.').unwrap_or((number, "0"));
    Some((a.parse().ok()?, b.parse().ok()?))
}
fn newest(all: impl Iterator<Item = String>) -> Option<String> { all.filter_map(|p| Some((version(&p)?, p))).max().map(|(_, p)| p) }
/// The newest system for phones that is already here.
pub fn system(kit: &Kit) -> Option<String> {
    let inside = |p: PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>();
    let base = kit.root.join("system-images");
    newest(inside(base.clone()).into_iter().filter(|v| base.join(v).join("google_apis_playstore").join(CHIP).join("source.properties").is_file()).map(|v| format!("system-images;{v};google_apis_playstore;{CHIP}")))
}
/// How much of the way a line of its progress says: `[=====     ] 45% Downloading…`.
fn part(line: &str) -> Option<f32> { line.split(']').nth(1)?.trim().split('%').next()?.trim().parse::<f32>().ok().map(|n| (n / 100.0).clamp(0.0, 1.0)) }

/// Makes the phone and gives its name. `tell` hears how much of the system has come. Whoever asks for it accepts Google's licence for its
/// system, and has been told so. `child` holds the number of what runs, to stop it.
pub fn make(kit: &Kit, tell: impl Fn(f32), child: &AtomicU32) -> Result<String, String> {
    let package = match system(kit) {
        Some(p) => p,
        None => {
            let list = command(kit, "sdkmanager")?.arg("--list").stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(|e| e.to_string())?;
            let list = String::from_utf8_lossy(&list.stdout).into_owned();
            let package = newest(list.lines().filter_map(|l| l.split('|').next()).map(|p| p.trim().to_owned())).ok_or("No pude consultar los sistemas de Android. Revisa la conexión.")?;
            bring(kit, &package, &tell, child)?;
            package
        }
    };
    let folder = phones();
    let (major, _) = version(&package).unwrap_or((0, 0));
    let taken = |n: &str| folder.join(format!("{n}.ini")).exists();
    let name = (1..).map(|n| if n == 1 { "Pixel_9".to_owned() } else { format!("Pixel_9_{n}") }).find(|n| !taken(n)).unwrap_or_default();
    let mut run = command(kit, "avdmanager")?.args(["create", "avd", "-n", &name, "-k", &package, "-d", "pixel_9"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    // It asks whether to make the hardware by hand.
    if let Some(mut i) = run.stdin.take() { let _ = i.write_all(b"no\n"); }
    let done = run.wait_with_output().map_err(|e| e.to_string())?;
    if !done.status.success() { return Err(String::from_utf8_lossy(&done.stderr).trim().to_owned()); }
    // The keys of the computer reach it, it has memory for an app of today, and it wakes up where it was left.
    let file = folder.join(format!("{name}.avd/config.ini"));
    let mine = [("hw.keyboard", "yes"), ("hw.ramSize", "3072"), ("hw.gpu.enabled", "yes"), ("hw.gpu.mode", "auto"), ("fastboot.forceColdBoot", "no"), ("fastboot.forceFastBoot", "yes"), ("showDeviceFrame", "no")];
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    let mut lines: Vec<String> = old.lines().filter(|l| !mine.iter().any(|(k, _)| l.split('=').next().is_some_and(|n| n.trim() == *k))).map(str::to_owned).collect();
    lines.extend(mine.iter().map(|(k, v)| format!("{k}={v}")));
    lines.push(format!("avd.ini.displayname={}", name.replace('_', " ")));
    std::fs::write(&file, lines.join("\n") + "\n").map_err(|e| e.to_string())?;
    let _ = major;
    Ok(name)
}
fn bring(kit: &Kit, package: &str, tell: &impl Fn(f32), child: &AtomicU32) -> Result<(), String> {
    let mut run = command(kit, "sdkmanager")?.arg(package).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    child.store(run.id(), Ordering::SeqCst);
    if let Some(mut i) = run.stdin.take() { let _ = i.write_all(b"y\ny\ny\n"); }
    // It draws its progress over the same line.
    let (mut line, mut last, mut all) = (Vec::new(), -1.0f32, String::new());
    if let Some(mut out) = run.stdout.take() {
        let mut some = [0u8; 4096];
        while let Ok(n) = out.read(&mut some) {
            if n == 0 { break; }
            for &b in &some[..n] {
                if b != b'\r' && b != b'\n' { line.push(b); continue; }
                let said = String::from_utf8_lossy(&line).into_owned();
                match part(&said) { Some(p) => if p - last >= 0.01 { last = p; tell(p); }, None => if !said.trim().is_empty() { all = said; } }
                line.clear();
            }
        }
    }
    let fine = run.wait().is_ok_and(|s| s.success());
    let stopped = child.swap(0, Ordering::SeqCst) == 0;
    // What it says when it goes wrong is not always told by how it ends.
    if fine && system(kit).is_some() { Ok(()) } else if stopped { Err(String::new()) } else { Err(if all.trim().is_empty() { "No se pudo descargar el sistema de Android.".into() } else { all }) }
}
pub type Child = Arc<AtomicU32>;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_newest_system_for_a_phone() {
        let all = ["system-images;android-36.1;google_apis_playstore;", "system-images;android-37.0;google_apis_playstore;", "system-images;android-37.2;android-wear-signed;", "system-images;android-9;google_apis_playstore;"].map(|p| format!("{p}{CHIP}"));
        assert_eq!(newest(all.iter().cloned()).as_deref(), Some(all[1].as_str()));
        assert_eq!(newest(["platforms;android-37.0".to_owned(), "system-images;android-37.0-ext20;google_apis_playstore;otro".into()].into_iter()), None);
        assert_eq!((part("[=====     ] 45% Downloading x86.zip"), part("Loading package information...")), (Some(0.45), None));
    }
}
