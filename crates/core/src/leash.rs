//! What Bruh puts to work is noted down while it lives. When he leaves he ends it all, but a crash or a forced quit gives him no
//! time, and a model in the middle of a task goes on by itself: changing files that nobody watches, beside the one that is
//! started again. The next time he opens, what is left of that is ended.
use crate::{model::now, store};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Held { owner: u32, at: f64 }

fn folder(home: &Path) -> PathBuf { home.join("en-marcha") }
/// It has just started, at the head of its own group.
pub(crate) fn hold(home: &Path, id: u32) {
    if !home.as_os_str().is_empty() { let _ = store::keep(&folder(home).join(format!("{id}.json")), &Held { owner: std::process::id(), at: now() }); }
}
pub(crate) fn release(home: &Path, id: u32) { if !home.as_os_str().is_empty() { let _ = std::fs::remove_file(folder(home).join(format!("{id}.json"))); } }

/// Ends what a Bruh that is no longer here left behind, and says how many. The ones of another that is open are his.
pub(crate) fn sweep(home: &Path) -> usize {
    let mut ended = 0;
    for path in std::fs::read_dir(folder(home)).into_iter().flatten().flatten().map(|e| e.path()) {
        let Some(id) = path.file_stem().and_then(|n| n.to_str()).and_then(|n| n.parse::<u32>().ok()).filter(|id| *id > 1) else { continue };
        let held: Held = store::load(&path).unwrap_or_default();
        if held.owner != std::process::id() && alive(held.owner) { continue; }
        // The system gives the numbers again: it is only the same one if it began when it was noted.
        if alive(id) && began(id).is_some_and(|at| (at - held.at).abs() < 5.0) { crate::hand::end(id); ended += 1; }
        let _ = std::fs::remove_file(path);
    }
    ended
}
#[cfg(unix)]
fn alive(id: u32) -> bool { id > 1 && unsafe { libc::kill(id as i32, 0) == 0 } }
#[cfg(unix)]
fn began(id: u32) -> Option<f64> {
    let said = crate::process::order("/bin/ps").args(["-o", "etime=", "-p", &id.to_string()]).output().ok()?;
    Some(now() - seconds(String::from_utf8_lossy(&said.stdout).trim())?)
}
/// `[[days-]hours:]minutes:seconds`.
#[cfg(unix)]
fn seconds(text: &str) -> Option<f64> {
    let (days, clock) = text.split_once('-').unwrap_or(("0", text));
    let parts: Vec<f64> = clock.split(':').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    (parts.len() >= 2).then(|| days.parse::<f64>().ok().map(|d| d * 86_400.0 + parts.iter().fold(0.0, |all, n| all * 60.0 + n)))?
}
/// Windows has no cheap way to know when it began without another library, and ending the wrong one is worse than leaving it.
#[cfg(not(unix))]
fn alive(_: u32) -> bool { false }
#[cfg(not(unix))]
fn began(_: u32) -> Option<f64> { None }

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::process::CommandExt;

    #[test]
    fn only_what_nobody_watches_is_ended() {
        let home = std::env::temp_dir().join(format!("bruh-leash-{}", crate::model::id()));
        let sleep = || std::process::Command::new("/bin/sleep").arg("60").process_group(0).spawn().unwrap();
        // The owner of the first has gone; the second is of one that is still open, and the third only has the number of an old one.
        let mut gone = std::process::Command::new("/usr/bin/true").spawn().unwrap();
        let dead = gone.id();
        gone.wait().unwrap();
        let (mut lost, mut watched, mut other) = (sleep(), sleep(), sleep());
        let note = |id: u32, owner: u32, at: f64| store::keep(&folder(&home).join(format!("{id}.json")), &Held { owner, at }).unwrap();
        note(lost.id(), dead, now());
        note(watched.id(), std::os::unix::process::parent_id(), now());
        note(other.id(), dead, now() - 9_000.0);
        assert_eq!(sweep(&home), 1);
        assert!(!lost.wait().unwrap().success());
        assert!(watched.try_wait().unwrap().is_none() && other.try_wait().unwrap().is_none());
        assert_eq!(std::fs::read_dir(folder(&home)).unwrap().count(), 1, "the one that is watched stays noted");
        for one in [&mut watched, &mut other] { one.kill().unwrap(); one.wait().unwrap(); }
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn how_long_ago() { assert_eq!((seconds("00:07"), seconds("01:02:03"), seconds("2-00:00:01"), seconds("")), (Some(7.0), Some(3723.0), Some(172_801.0), None)); }
}
