use std::{collections::{BTreeMap, HashMap}, path::{Path, PathBuf}};

use serde::{Deserialize, Serialize};

use crate::{prefs::{Prefs, keep}, words::{fold, now}};

const DAY: f64 = 86_400.0;
const LIMIT: usize = 3000;

/// A song that was really listened to: at least half of it, or thirty seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Play {
    pub app: String, pub title: String, pub artist: String, pub album: String,
    pub duration: f64,
    /// Seconds since 1970, as the history of the Mac app writes them.
    pub start: f64,
    pub seconds: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm: Option<u32>,
}

impl Play {
    pub fn label(&self) -> String { if self.artist.is_empty() { self.title.clone() } else { format!("{} · {}", self.artist, self.title) } }
    pub fn key(&self) -> String { Self::key_of(&self.artist, &self.title) }
    pub fn key_of(artist: &str, title: &str) -> String { fold(&format!("{artist}\u{1F}{title}")) }
    fn counts(&self) -> bool { self.seconds >= 30.0 || (self.duration > 0.0 && self.seconds >= self.duration / 2.0 && self.seconds >= 10.0) }
}

/// What a player says is playing, from its own announcements: no audio and no permissions.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Heard { pub app: String, pub title: String, pub artist: String, pub album: String, pub duration: f64, pub playing: bool }

impl Heard {
    pub fn key(&self) -> String { [&self.app, &self.title, &self.artist, &self.album].map(String::as_str).join("\u{1F}") }
    /// Only songs count, not podcasts, ads or radio without an artist.
    pub fn read(info: &HashMap<String, String>, app: &str) -> Option<Self> {
        let field = |name: &str| info.get(name).filter(|v| !v.is_empty()).cloned();
        let (title, artist) = (field("Name")?, field("Artist")?);
        if !super::is_song(info.get("Track ID").map(String::as_str).unwrap_or("")) { return None }
        // Spotify gives milliseconds as "Duration"; Music, as "Total Time".
        let millis = field("Duration").or(field("Total Time")).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
        let playing = field("Player State").as_deref() == Some("Playing");
        Some(Self { app: app.into(), title, artist, album: field("Album").unwrap_or_default(), duration: millis / 1000.0, playing })
    }
}

#[derive(Clone, Debug)]
struct Open { heard: Heard, play: Play, since: Option<f64> }

/// Counts the time each song plays and keeps the ones that were heard. Pure, so it is tested without players.
#[derive(Clone, Debug, Default)]
pub struct ListeningLog { pub plays: Vec<Play>, current: Option<Open> }

impl ListeningLog {
    pub fn new(plays: Vec<Play>) -> Self { Self { plays, current: None } }

    /// A player said what plays now. Returns true when a play was added.
    /// While one player plays, another that pauses or stops does not end its song.
    pub fn note(&mut self, heard: Option<Heard>, from: Option<&str>, now: f64) -> bool {
        self.tick(now);
        if let Some(open) = &mut self.current {
            let other = heard.as_ref().map(|h| h.app.as_str()).or(from);
            if open.since.is_some() && other.is_some_and(|o| o != open.heard.app) && !heard.as_ref().is_some_and(|h| h.playing) { return false }
            if let Some(heard) = &heard && open.heard.key() == heard.key() {
                open.since = heard.playing.then_some(now);
                open.heard = heard.clone();
                return false;
            }
        }
        let added = self.close(None);
        self.current = heard.map(|heard| Open {
            play: Play { app: heard.app.clone(), title: heard.title.clone(), artist: heard.artist.clone(), album: heard.album.clone(), duration: heard.duration, start: now, seconds: 0.0, bpm: None },
            since: heard.playing.then_some(now),
            heard,
        });
        added
    }
    /// The tempo Bruh measured while the song played.
    pub fn tempo(&mut self, bpm: Option<u32>) {
        if let (Some(_), Some(open)) = (bpm, &mut self.current) && open.since.is_some() { open.play.bpm = bpm }
    }
    /// Keeps the song that plays, as when Bruh closes.
    pub fn close(&mut self, now: Option<f64>) -> bool {
        if let Some(now) = now { self.tick(now) }
        let Some(play) = self.current.take().map(|o| o.play).filter(Play::counts) else { return false };
        self.plays.push(play);
        if self.plays.len() > LIMIT { self.plays.drain(..self.plays.len() - LIMIT); }
        true
    }
    pub fn forget(&mut self) { *self = Self::default() }

    fn tick(&mut self, now: f64) {
        let Some(open) = &mut self.current else { return };
        let Some(since) = open.since else { return };
        // A computer that slept with the song playing should not count the night.
        let cap = if open.play.duration > 0.0 { open.play.duration + 5.0 } else { 900.0 };
        open.play.seconds = cap.min(open.play.seconds + (now - since).clamp(0.0, 900.0));
        open.since = Some(now);
    }

    /// Songs from the history itself with a tempo near this one, that have not played for a few days.
    pub fn rediscover(&self, near: Option<u32>, besides: Option<&str>, now: f64, count: usize) -> Vec<Pick> {
        let mut lately: Vec<String> = self.plays.iter().filter(|p| now - p.start < 3.0 * DAY).map(Play::key).collect();
        lately.extend(besides.map(Into::into));
        let mut groups: BTreeMap<String, Vec<&Play>> = BTreeMap::new();
        for play in self.plays.iter().filter(|p| !lately.contains(&p.key())) { groups.entry(play.key()).or_default().push(play) }
        let mut rows: Vec<_> = groups.into_values().filter(|rows| {
            let Some(bpm) = near.map(f64::from) else { return true };
            let Some(mean) = mean(rows.iter().filter_map(|p| p.bpm)) else { return false };
            // Half and double time dance just as well.
            [mean, mean * 2.0, mean / 2.0].iter().any(|x| (x - bpm).abs() <= bpm * 0.07)
        }).collect();
        rows.sort_by_key(|rows| std::cmp::Reverse((rows.len(), rows[0].label())));
        rows.into_iter().take(count).map(|rows| {
            let last = rows.iter().map(|p| p.start).fold(f64::MIN, f64::max);
            let days = (((now - last) / DAY) as i64).max(3);
            let tempo = rows.iter().find_map(|p| p.bpm).map(|bpm| tf!(", a unos {bpm} BPM", bpm = bpm)).unwrap_or_default();
            let reason = if rows.len() == 1 { tf!("La oíste {n} vez y no suena desde hace {days} días{tempo}.", n = rows.len(), days = days, tempo = tempo) }
                else { tf!("La oíste {n} veces y no suena desde hace {days} días{tempo}.", n = rows.len(), days = days, tempo = tempo) };
            Pick { artist: rows[0].artist.clone(), title: rows[0].title.clone(), reason, ..Pick::default() }
        }).collect()
    }
    /// The artists that weigh most, to describe someone's taste to the model.
    pub fn taste(&self, now: f64, count: usize) -> Vec<String> {
        Summary::new(&self.plays, now - 60.0 * DAY).artists.into_iter().take(count).map(|e| e.name).collect()
    }
}

fn mean(rows: impl Iterator<Item = u32>) -> Option<f64> {
    let rows: Vec<_> = rows.map(f64::from).collect();
    (!rows.is_empty()).then(|| rows.iter().sum::<f64>() / rows.len() as f64)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry { pub name: String, pub detail: String, pub plays: usize, pub seconds: f64 }

/// What was listened to in a period.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Summary { pub minutes: u32, pub plays: usize, pub songs: usize, pub bpm: Option<u32>, pub artists: Vec<Entry>, pub tracks: Vec<Entry> }

impl Summary {
    pub fn new(all: &[Play], since: f64) -> Self {
        let chosen: Vec<&Play> = all.iter().filter(|p| p.start >= since).collect();
        if chosen.is_empty() { return Self::default() }
        let rank = |key: fn(&Play) -> String, name: fn(&Play) -> String, detail: fn(&Play) -> String| {
            let mut groups: BTreeMap<String, Vec<&Play>> = BTreeMap::new();
            for play in &chosen { groups.entry(key(play)).or_default().push(play) }
            let count = groups.len();
            let mut rows: Vec<_> = groups.into_values()
                .map(|r| Entry { name: name(r[0]), detail: detail(r[0]), plays: r.len(), seconds: r.iter().map(|p| p.seconds).sum() }).collect();
            rows.sort_by(|a, b| b.seconds.total_cmp(&a.seconds).then_with(|| b.name.cmp(&a.name)));
            rows.truncate(5);
            (count, rows)
        };
        let (songs, tracks) = rank(Play::key, |p| p.title.clone(), |p| p.artist.clone());
        let (_, artists) = rank(|p| fold(&p.artist), |p| p.artist.clone(), |_| String::new());
        Self {
            minutes: (chosen.iter().map(|p| p.seconds).sum::<f64>() / 60.0).round() as u32,
            plays: chosen.len(), songs, tracks, artists,
            bpm: mean(chosen.iter().filter_map(|p| p.bpm)).map(|x| x.round() as u32),
        }
    }
}

/// A song to listen to next, with the reason.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Pick {
    pub artist: String, pub title: String, pub reason: String,
    /// From Apple's catalog, when it is there.
    pub art: Option<String>, pub link: Option<String>,
    /// The year it came out, and the address Spotify plays it by, once they are known.
    pub year: String, pub uri: Option<String>,
    /// The day it came out, as `2026-07-24`, how long it is and its video in YouTube Music, when somebody has said them.
    pub released: String, pub seconds: f64, pub video: Option<String>,
}
impl Pick {
    pub fn new(artist: &str, title: &str, reason: &str) -> Self { Self { artist: artist.into(), title: title.into(), reason: reason.into(), ..Self::default() } }
    pub fn label(&self) -> String { format!("{} · {}", self.artist, self.title) }
    /// The same for the same song, whoever names it.
    pub fn id(&self) -> String { Play::key_of(&self.artist, &self.title) }
}

/// Keeps the listening history on this computer, readable only by this user.
pub struct Listening {
    pub log: ListeningLog,
    /// What a player announced last, kept or not.
    pub now: Option<Heard>,
    /// Songs the user asked to keep, newest first.
    pub kept: Vec<Play>,
    file: PathBuf, prefs: Prefs,
    last_bpm: Option<u32>, song_key: Option<String>, song_start: f64,
}

impl Listening {
    pub fn new(file: impl Into<PathBuf>, prefs: Prefs) -> Self {
        let file = file.into();
        let kept = read(&kept_file(&file));
        Self { log: ListeningLog::new(read(&file)), now: None, kept, file, prefs, last_bpm: None, song_key: None, song_start: f64::INFINITY }
    }
    pub fn plays(&self) -> &[Play] { &self.log.plays }
    pub fn keeping(&self) -> bool { self.prefs.on("keepListening", true) }
    pub fn set_keeping(&mut self, on: bool) {
        self.prefs.set("keepListening", on);
        if !on { self.log.note(None, None, now()); }
    }
    /// Keeps a song in Bruh's list. Returns false when it was there already.
    pub fn keep(&mut self, app: &str, title: &str, artist: &str, album: &str, duration: f64) -> bool {
        let play = Play { app: app.into(), title: title.into(), artist: artist.into(), album: album.into(), duration, start: now(), seconds: 0.0, bpm: None };
        if title.is_empty() || self.kept.iter().any(|p| p.key() == play.key()) { return false }
        self.kept.insert(0, play);
        write(&self.kept[..self.kept.len().min(500)], &kept_file(&self.file));
        true
    }
    pub fn unkeep(&mut self, key: &str) {
        self.kept.retain(|p| p.key() != key);
        write(&self.kept, &kept_file(&self.file));
    }
    pub fn note(&mut self, heard: Option<Heard>, from: &str) {
        if heard.is_some() || self.now.as_ref().is_some_and(|n| n.app == from) { self.now = heard.clone() }
        if !self.keeping() { return }
        self.log.tempo(self.last_bpm);
        let key = heard.as_ref().map(Heard::key);
        if self.log.note(heard, Some(from), now()) { self.save() }
        if key != self.song_key { (self.song_key, self.song_start, self.last_bpm) = (key, now(), None) }
    }
    /// The latest tempo measured for the song that plays.
    /// The first seconds still carry the tempo of the song before, so they are left out.
    pub fn measured(&mut self, bpm: Option<u32>) { if bpm.is_some() && self.song_key.is_some() && now() - self.song_start > 20.0 { self.last_bpm = bpm } }
    pub fn close(&mut self) {
        if !self.keeping() { return }
        self.log.tempo(self.last_bpm);
        if self.log.close(Some(now())) { self.save() }
    }
    pub fn forget(&mut self) { self.log.forget(); write(&[], &self.file) }
    fn save(&self) { write(&self.log.plays, &self.file) }
}

fn kept_file(file: &Path) -> PathBuf { file.with_file_name("guardadas.json") }
pub(super) fn read(file: &Path) -> Vec<Play> { std::fs::read(file).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default() }
pub(super) fn write(rows: &[Play], file: &Path) {
    if rows.is_empty() { let _ = std::fs::remove_file(file); } else if let Ok(data) = serde_json::to_vec(rows) { let _ = keep(file, &data); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::place;

    fn heard(title: &str) -> Heard { Heard { app: "Spotify".into(), title: title.into(), artist: "Bicep".into(), duration: 240.0, playing: true, ..Heard::default() } }
    fn info(rows: &[(&str, &str)]) -> HashMap<String, String> { rows.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }

    #[test]
    fn what_players_announce() {
        let spotify = [("Name", "Glue"), ("Artist", "Bicep"), ("Album", "Bicep"), ("Duration", "269000"), ("Player State", "Playing"), ("Track ID", "spotify:track:1")];
        assert_eq!(Heard::read(&info(&spotify), "Spotify"), Some(Heard { app: "Spotify".into(), title: "Glue".into(), artist: "Bicep".into(), album: "Bicep".into(), duration: 269.0, playing: true }));
        let music = Heard::read(&info(&[("Name", "Teardrop"), ("Artist", "Massive Attack"), ("Total Time", "330000"), ("Player State", "Paused")]), "Music").unwrap();
        assert_eq!((music.duration, music.playing), (330.0, false));
        let mut episode = info(&spotify);
        episode.insert("Track ID".into(), "spotify:episode:9".into());
        assert!(Heard::read(&episode, "Spotify").is_none() && Heard::read(&info(&[("Name", "Radio"), ("Artist", "")]), "Music").is_none());
    }

    #[test]
    fn what_counts_as_heard() {
        let t0 = 1_800_000_000.0;
        let mut log = ListeningLog::default();
        log.note(Some(heard("Glue")), None, t0);
        log.tempo(Some(124));
        assert!(log.note(Some(heard("Atlas")), None, t0 + 40.0));
        assert_eq!((log.plays.len(), log.plays[0].seconds, log.plays[0].bpm), (1, 40.0, Some(124)));
        // A pause does not count, and the song still counts after it.
        log.note(Some(Heard { playing: false, ..heard("Atlas") }), None, t0 + 50.0);
        log.note(Some(heard("Atlas")), None, t0 + 150.0);
        assert!(log.note(Some(heard("Apricots")), None, t0 + 170.0));
        assert_eq!((log.plays[1].title.as_str(), log.plays[1].seconds, log.plays[1].bpm), ("Atlas", 30.0, None));
        // A skip is not a listen, and half a short song is enough.
        assert!(!log.note(Some(heard("Saku")), None, t0 + 175.0) && log.plays.len() == 2);
        log.note(Some(Heard { duration: 24.0, ..heard("Intro") }), None, t0 + 180.0);
        assert!(log.note(Some(Heard { duration: 200.0, ..heard("Long") }), None, t0 + 193.0) && log.plays.last().unwrap().title == "Intro");
        // A night of sleep with the song playing counts as the song, not as the night.
        assert!(log.note(None, None, t0 + 9000.0) && log.plays.last().unwrap().seconds == 205.0);
        // Another player that pauses or stops does not end the song that plays.
        log.note(Some(heard("Glue")), None, t0 + 10_000.0);
        assert!(!log.note(Some(Heard { app: "Music".into(), playing: false, ..heard("Teardrop") }), None, t0 + 10_020.0));
        assert!(!log.note(None, Some("Music"), t0 + 10_030.0) && log.note(None, Some("Spotify"), t0 + 10_060.0));
        assert_eq!((log.plays.last().unwrap().title.as_str(), log.plays.last().unwrap().seconds), ("Glue", 60.0));
        assert!(!log.close(Some(t0 + 10_100.0)));

        let summary = Summary::new(&log.plays, t0 - 1.0);
        assert_eq!((summary.plays, summary.songs, summary.bpm, summary.minutes), (5, 4, Some(124), 6));
        assert!(summary.artists[0].name == "Bicep" && summary.tracks[0].name == "Long");
        assert_eq!(Summary::new(&log.plays, t0 + 20_000.0).plays, 0);
    }

    fn play(title: &str, artist: &str, bpm: Option<u32>, days: f64) -> Play {
        Play { app: "Spotify".into(), title: title.into(), artist: artist.into(), album: String::new(), duration: 240.0, start: 1_800_000_000.0 - days * DAY, seconds: 200.0, bpm }
    }
    fn past() -> ListeningLog {
        ListeningLog::new(vec![
            play("Glue", "Bicep", Some(124), 9.0), play("Glue", "Bicep", Some(123), 6.0), play("Latch", "Disclosure", Some(122), 1.0),
            play("Teardrop", "Massive Attack", Some(77), 12.0), play("Ambient", "Nobody", None, 20.0),
        ])
    }

    #[test]
    fn songs_that_come_back() {
        let (past, now) = (past(), 1_800_000_000.0);
        let titles = |near, besides: Option<&str>| past.rediscover(near, besides, now, 3).into_iter().map(|p| p.title).collect::<Vec<_>>();
        assert_eq!(titles(Some(125), None), ["Glue"]);
        assert_eq!(titles(Some(62), None), ["Glue"]);
        assert!(titles(Some(125), Some(&Play::key_of("BICEP", "glue"))).is_empty());
        assert!(titles(None, None).len() == 3 && titles(None, None)[0] == "Glue");
        assert!(past.rediscover(Some(125), None, now, 3)[0].reason.contains("2 veces"));
        assert_eq!(past.taste(now, 8)[0], "Bicep");
    }

    #[test]
    fn on_disk() {
        let place = place();
        let file = place.join("escuchas.json");
        write(&past().plays, &file);
        let prefs = Prefs::memory();
        let mut store = Listening::new(&file, prefs.clone());
        assert!(store.plays() == past().plays && store.keeping());
        store.forget();
        assert!(store.plays().is_empty() && !file.exists());
        assert!(store.keep("Spotify", "Glue", "Bicep", "", 0.0) && !store.keep("Music", "glue", "BICEP", "", 0.0));
        assert_eq!(Listening::new(&file, prefs.clone()).kept[0].title, "Glue");
        store.unkeep(&store.kept[0].key());
        assert!(Listening::new(&file, prefs.clone()).kept.is_empty());
        store.set_keeping(false);
        store.note(Some(heard("Glue")), "Spotify");
        assert!(!Listening::new(&file, prefs).keeping() && store.now.as_ref().unwrap().title == "Glue");
        store.note(None, "Music");
        assert!(store.now.is_some());
        store.note(None, "Spotify");
        assert!(store.now.is_none());
        std::fs::remove_dir_all(place).unwrap();
    }
}
