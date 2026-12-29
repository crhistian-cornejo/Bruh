//! What the user had chosen and heard in the Mac app written in Swift, brought here once. Without it the music of this one began
//! from nothing: it did not listen by itself, had no lyrics from the network and an empty history.
use std::path::Path;
use serde_json::Value;
use super::listening::{Play, read, write};
use crate::prefs::Prefs;

/// The same names in both apps.
const KEYS: [&str; 17] = ["musicOn", "showLyrics", "onlineLyrics", "translateLyrics", "readTabs", "playersOnly", "musicDetail", "musicComments", "musicTips", "danceIntensity",
    "keepListening", "danceOffer", "danceOfferAfter", "coverLook", "lyricOffsets", "musicLockTile", "spotifyClient"];
const DONE: &str = "swift.music";

/// `value` reads a choice of the old app and `old` is its folder. What was already chosen here wins.
pub fn bring(prefs: &Prefs, folder: &Path, old: &Path, value: impl Fn(&str) -> Option<Value>) -> bool {
    if prefs.on(DONE, false) || !old.is_dir() { return false }
    for key in KEYS { if prefs.get::<Value>(key).is_none() && let Some(value) = value(key) { prefs.set(key, value) } }
    for name in ["escuchas.json", "guardadas.json"] {
        let (theirs, mut ours): (Vec<Play>, Vec<Play>) = (read(&old.join(name)), read(&folder.join(name)));
        let before = ours.len();
        for play in theirs { if !ours.iter().any(|p| p.key() == play.key() && (p.start - play.start).abs() < 1.0) { ours.push(play) } }
        if ours.len() == before { continue }
        // The history goes from the oldest to the newest, and what was kept the other way round.
        ours.sort_by(|a, b| a.start.total_cmp(&b.start));
        if name.starts_with("guardadas") { ours.reverse() }
        write(&ours, &folder.join(name));
    }
    prefs.set(DONE, true);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn once_and_without_treading_on_anything() {
        let (old, new) = (crate::prefs::place(), crate::prefs::place());
        let play = |title: &str, start: f64| Play { app: "Spotify".into(), title: title.into(), artist: "A".into(), album: String::new(), duration: 200.0, start, seconds: 100.0, bpm: None };
        write(&[play("uno", 10.0), play("dos", 30.0)], &old.join("escuchas.json"));
        write(&[play("dos", 30.0), play("tres", 20.0)], &new.join("escuchas.json"));
        let prefs = Prefs::memory();
        prefs.set("showLyrics", false);
        let theirs = |key: &str| match key { "musicOn" | "showLyrics" => Some(json!(true)), "danceIntensity" => Some(json!(1.01)), _ => None };
        assert!(bring(&prefs, &new, &old, theirs));
        assert!(prefs.on("musicOn", false) && !prefs.on("showLyrics", true) && prefs.number("danceIntensity", 0.0) == 1.01);
        assert_eq!(read(&new.join("escuchas.json")).iter().map(|p| p.title.clone()).collect::<Vec<_>>(), ["uno", "tres", "dos"]);
        // Turned off here later, it stays off.
        prefs.set("musicOn", false);
        assert!(!bring(&prefs, &new, &old, theirs) && !prefs.on("musicOn", true));
        for place in [old, new] { std::fs::remove_dir_all(place).unwrap() }
    }
}
