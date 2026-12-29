use std::{collections::{BTreeMap, BTreeSet}, path::PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{Play, Song};
use crate::{net::{Ask, Net}, prefs::{Prefs, keep}, words::{address, fold, length, rule, single}};

/// A piece of the lyrics short enough for one line on his chest, with when each word is sung.
#[derive(Clone, Debug, PartialEq)]
pub struct Cue { pub time: f64, pub text: String, pub starts: Vec<f64>, pub end: f64, pub exact: bool, pub position: f64 }

fn seconds(found: &regex::Captures) -> f64 { found[1].parse::<f64>().unwrap_or(0.0) * 60.0 + found[2].replace(',', ".").parse::<f64>().unwrap_or(0.0) }
fn stamp() -> &'static regex::Regex { rule!(r"\[(\d+):(\d+(?:[.,]\d+)?)\]") }
fn token() -> &'static regex::Regex { rule!(r"<(\d+):(\d+(?:[.,]\d+)?)>") }

impl Cue {
    /// Pages are made once, instead of cutting strings on each frame.
    pub fn parse(lrc: &str) -> Vec<Self> {
        let shift = rule!(r"(?i)\[offset:\s*([+-]?\d+)\]").captures(lrc).and_then(|x| x[1].parse::<f64>().ok()).unwrap_or(0.0) / 1000.0;
        let mut lines = vec![];
        for row in lrc.lines() {
            let marks: Vec<_> = stamp().captures_iter(row).collect();
            let (Some(first), Some(last)) = (marks.first(), marks.last()) else { continue };
            let content = row[last.get(0).unwrap().end()..].trim();
            for mark in &marks { lines.push((seconds(mark) - shift, content, seconds(first))) }
        }
        lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut result = vec![];
        for (i, &(start, body, base)) in lines.iter().enumerate() {
            let stop = lines.get(i + 1).map_or(start + 7.0, |next| next.0);
            if stop <= start { continue }
            let tags: Vec<_> = token().captures_iter(body).collect();
            let mut units: Vec<(String, f64)> = vec![];
            for (j, tag) in tags.iter().enumerate() {
                let to = tags.get(j + 1).map_or(body.len(), |next| next.get(0).unwrap().start());
                let word = body[tag.get(0).unwrap().end()..to].trim();
                if !word.is_empty() { units.push((word.into(), start + seconds(tag) - base)) }
            }
            let timed = !units.is_empty() && tags[0].get(0).unwrap().start() == 0 && units.iter().all(|u| u.1 >= start - 0.03 && u.1 < stop)
                && units.windows(2).all(|p| p[0].1 < p[1].1);
            if !timed {
                let text = token().replace_all(body, "").into_owned();
                let words: Vec<&str> = text.split_whitespace().collect();
                let weight = |w: &str| (length(w).min(9) + 3) as f64;
                let scale = (stop - start).min(words.len() as f64 * 0.67) / words.iter().map(|w| weight(w)).sum::<f64>().max(1.0);
                let mut t = start;
                units = words.iter().map(|w| { let at = t; t += weight(w) * scale; (w.to_string(), at) }).collect();
            }
            if units.is_empty() { result.push(Self { time: start, text: String::new(), starts: vec![], end: stop, exact: false, position: 0.0 }); continue }
            let mut a = 0;
            while a < units.len() {
                let (mut b, mut count) = (a + 1, length(&units[a].0));
                while b < units.len() && count + 1 + length(&units[b].0) <= 21 && b - a < 6 { count += 1 + length(&units[b].0); b += 1 }
                if b == units.len() - 1 && b - a > 2 { b -= 1 }
                let page = &units[a..b];
                let end = if b < units.len() { units[b].1 } else { stop.min(units[b - 1].1 + 4.5) };
                let text = page.iter().map(|u| u.0.as_str()).collect::<Vec<_>>().join(" ");
                result.push(Self { time: units[a].1, text, starts: page.iter().map(|u| u.1).collect(), end, exact: timed, position: 0.0 });
                a = b;
            }
        }
        result
    }

    pub fn current(list: &[Self], position: f64) -> Option<Self> {
        let i = list.partition_point(|cue| cue.time <= position);
        let cue = list.get(i.checked_sub(1)?)?;
        (!cue.text.is_empty() && position < cue.end).then(|| Self { position, ..cue.clone() })
    }

    /// The word that is sung and how far it has filled.
    pub fn highlight(&self) -> (usize, f32) {
        let Some(i) = self.starts.iter().rposition(|t| *t <= self.position) else { return (0, 1.0) };
        let next = self.starts.get(i + 1).copied().unwrap_or(self.end);
        (i, ((self.position - self.starts[i]) / ((next - self.starts[i]) * 0.76).clamp(0.025, 0.22)).min(1.0) as f32)
    }

    /// The lines around the one that is sung, for a karaoke view, and which of them it is.
    pub fn window(list: &[Self], position: f64, before: usize, after: usize) -> (Vec<Self>, Option<usize>) {
        let shown: Vec<&Self> = list.iter().filter(|cue| !cue.text.is_empty()).collect();
        let index = shown.iter().rposition(|cue| cue.time <= position);
        let singing = index.filter(|i| position < shown[*i].end);
        // The next one, when nobody sings.
        let next = index.map_or(0, |i| i + 1);
        let from = singing.unwrap_or(next).saturating_sub(before);
        let to = shown.len().min(next + after);
        if from >= to { return (vec![], None) }
        (shown[from..to].iter().map(|cue| (*cue).clone()).collect(), singing.map(|i| i - from))
    }

    /// The whole lines of an LRC file, with their times, before they are cut into pages.
    pub fn lines(lrc: &str) -> Vec<(f64, String)> {
        let mut rows = vec![];
        for row in lrc.lines() {
            let marks: Vec<_> = stamp().captures_iter(row).collect();
            let Some(last) = marks.last() else { continue };
            let text = single(&token().replace_all(&row[last.get(0).unwrap().end()..], ""));
            if text.is_empty() { continue }
            rows.extend(marks.iter().map(|mark| (seconds(mark), text.clone())));
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows
    }
    /// Whole lines as cues, each until the next one starts.
    pub fn verses(lines: &[(f64, String)]) -> Vec<Self> {
        lines.iter().enumerate().map(|(i, line)| Self {
            time: line.0, text: line.1.clone(), starts: vec![], end: lines.get(i + 1).map_or(line.0 + 7.0, |next| next.0), exact: false, position: 0.0,
        }).collect()
    }
    /// The text of lyrics without times, as lines, or empty when it is an LRC file.
    pub fn plain(text: &str) -> String {
        if !Self::parse(text).is_empty() { return String::new() }
        text.lines().map(str::trim).collect::<Vec<_>>().join("\n").trim().into()
    }
    /// What he sings in the demonstration of the settings.
    pub fn preview() -> &'static [Self] {
        static SONG: std::sync::LazyLock<Vec<Cue>> = std::sync::LazyLock::new(|| Cue::parse(
            "[00:01.90]<00:01.90>La <00:02.14>noche <00:02.78>se <00:03.04>enciende\n[00:03.90]<00:03.90>y <00:04.11>el <00:04.36>bajo <00:04.96>nos <00:05.21>mueve\n[00:06.00]"));
        &SONG
    }
}

/// The lyrics of a song, ready to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lyrics {
    pub cues: Vec<Cue>,
    /// Whole lines for the panel's karaoke; the chest shows shorter pages.
    pub verses: Vec<Cue>,
    /// The whole lines of the synced lyrics, for the translation.
    pub lines: Vec<(f64, String)>,
    /// Lyrics without times, shown whole when there are no synced ones.
    pub plain: String,
    pub status: String,
}

impl Lyrics {
    pub fn new(synced: &str, plain: &str) -> Self {
        let cues = Cue::parse(synced);
        let lines = Cue::lines(synced);
        let plain = if cues.is_empty() { plain.to_string() } else { String::new() };
        let status = if !cues.is_empty() { if cues.iter().any(|c| c.exact) { t!("Por palabra") } else { t!("Por línea") } }
            else if plain.is_empty() { t!("Sin letra para esta canción") } else { t!("Letra sin tiempos") };
        Self { verses: Cue::verses(&lines), cues, lines, plain, status: status.into() }
    }
    /// What can be translated.
    pub fn words(&self) -> Vec<String> {
        let all: Vec<String> = if self.lines.is_empty() { self.plain.lines().map(Into::into).collect() } else { self.lines.iter().map(|l| l.1.clone()).collect() };
        let mut seen = BTreeSet::new();
        all.into_iter().filter(|l| !l.is_empty() && seen.insert(l.clone())).collect()
    }
}

/// What came out of translating, whoever did it.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome { Done(BTreeMap<String, String>), Same, /** The language that has to be downloaded. */ Missing(String), Unsupported }

impl Outcome {
    pub fn status(&self) -> String {
        match self {
            Self::Done(_) => String::new(),
            Self::Same => t!("Ya está en tu idioma").into(),
            Self::Missing(name) if cfg!(windows) => tf!("Falta el {name} para traducir.", name = name),
            Self::Missing(name) => tf!("Descarga el {name} en Ajustes del Sistema › General › Idioma y región › Idiomas de traducción.", name = name),
            Self::Unsupported => tf!("No se puede traducir esta letra en {}", bruh_lang::tr(crate::HERE)),
        }
    }
}

/// A row of LRCLIB.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricRecord {
    pub artist_name: String, pub track_name: String, pub album_name: Option<String>, pub duration: Option<f64>,
    pub synced_lyrics: Option<String>, pub plain_lyrics: Option<String>,
}

impl LyricRecord {
    /// Spotify can report just the lead credit. Look for
    /// independent agreement across credit variants of the same release.
    pub fn choose(rows: &[Self], song: &Song) -> Option<Self> {
        let key = |s: &str| single(&fold(s));
        let (artist, album) = (key(&song.artist), key(&song.album));
        if !(song.is_music_track() || !song.playing) || artist.is_empty() || song.duration <= 0.0 { return None }
        let mut groups: Vec<(String, Vec<&Self>)> = vec![];
        for row in rows {
            if row.duration.is_none_or(|d| (d - song.duration).abs() > 1.6) || key(&row.track_name) != key(&song.title) { continue }
            if !album.is_empty() && key(row.album_name.as_deref().unwrap_or("")) != album { continue }
            let Some(sync) = row.synced_lyrics.as_ref().filter(|s| !s.is_empty()) else { continue };
            let credit = key(&row.artist_name);
            let variant = !album.is_empty()
                && [", ", " & ", " and ", " feat. ", " ft. ", " x ", " ve ", " und ", " e ", " et ", " и "].iter().any(|mark| credit.starts_with(&format!("{artist}{mark}")));
            if credit != artist && !variant { continue }
            let signature: String = key(sync).chars().filter(|c| c.is_alphanumeric()).collect();
            match groups.iter_mut().find(|g| g.0 == signature) { Some(group) => group.1.push(row), None => groups.push((signature, vec![row])) }
        }
        let exact = |group: &[&Self]| group.iter().any(|r| key(&r.artist_name) == artist);
        let rank = |group: &[&Self]| usize::from(exact(group)) * 2 + group.iter().map(|r| key(&r.artist_name)).collect::<BTreeSet<_>>().len().min(6);
        groups.sort_by_key(|g| std::cmp::Reverse(rank(&g.1)));
        let best = &groups.first()?.1;
        if groups.get(1).is_some_and(|next| rank(&next.1) >= rank(best)) || !(exact(best) || rank(best) >= 3) { return None }
        best.iter().find(|r| key(&r.artist_name) == artist).or(best.first()).map(|r| (*r).clone())
    }
    pub fn fetch(net: &dyn Net, song: &Song) -> Option<Self> {
        if song.duration <= 0.0 || song.artist.is_empty() { return None }
        let url = address("https://lrclib.net/api/search", &[("track_name", &song.title), ("artist_name", &song.artist)]);
        let reply = net.ask(Ask::get(url, 8.0).head("User-Agent", "Bruh").most(2_000_000)).ok().filter(|r| r.status == 200)?;
        Self::choose(&serde_json::from_slice::<Vec<Self>>(&reply.body).ok()?, song)
    }
}

/// LRCLIB answers kept on this computer, so a song is looked up once.
#[derive(Clone)]
pub struct LyricCache { pub folder: PathBuf }

impl LyricCache {
    fn file(&self, song: &Song) -> PathBuf {
        let name = Sha256::digest(format!("{}\u{1F}{}", Play::key_of(&song.artist, &song.title), song.duration.round() as i64));
        self.folder.join(name[..12].iter().map(|b| format!("{b:02x}")).collect::<String>() + ".json")
    }
    /// The synced lyrics and the plain ones.
    pub fn read(&self, song: &Song) -> Option<(String, String)> {
        let row: BTreeMap<String, String> = serde_json::from_slice(&std::fs::read(self.file(song)).ok()?).ok()?;
        Some((row.get("synced")?.clone(), row.get("plain")?.clone()))
    }
    pub fn write(&self, synced: &str, plain: &str, song: &Song) {
        if synced.is_empty() && plain.is_empty() { return }
        if let Ok(data) = serde_json::to_vec(&serde_json::json!({"synced": synced, "plain": plain})) { let _ = keep(&self.file(song), &data); }
    }
}

/// The lyric delay chosen for each song, so it is set once.
#[derive(Clone)]
pub struct LyricOffsets { pub store: Prefs }

impl LyricOffsets {
    fn all(&self) -> BTreeMap<String, f64> { self.store.get("lyricOffsets").unwrap_or_default() }
    pub fn value(&self, artist: &str, title: &str) -> f64 { self.all().get(&Play::key_of(artist, title)).copied().unwrap_or(0.0) }
    pub fn set(&self, value: f64, artist: &str, title: &str) {
        let (mut rows, key) = (self.all(), Play::key_of(artist, title));
        if value.abs() < 0.05 { rows.remove(&key); } else { rows.insert(key.clone(), (value * 10.0).round() / 10.0); }
        while rows.len() > 400 { let Some(any) = rows.keys().find(|k| **k != key).cloned() else { break }; rows.remove(&any); }
        self.store.set("lyricOffsets", rows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const LRC: &str = "[00:01.00]<00:01.00>Hola <00:01.50>mundo\n[00:04.00]Segunda línea\n[00:08.00]Tercera\n[00:12.00]Cuarta\n[00:16.00]Quinta";

    #[test]
    fn in_time() {
        let phrases = Cue::parse("[00:01.20][00:07.00]Uno\n[00:04.20]Dos\n[00:06.00]");
        let at = |t| Cue::current(&phrases, t).map(|c| c.text);
        assert_eq!([at(0.0), at(1.3), at(5.0), at(6.5), at(8.0)], [None, Some("Uno".into()), Some("Dos".into()), None, Some("Uno".into())]);
        let karaoke = Cue::parse("[offset:100]\n[00:03.10]<00:03.10>Con <00:03.50>el <00:04.20>bajo\n[00:06.00]");
        let word = |t| Cue::current(&karaoke, t).map(|c| c.highlight().0);
        assert!(karaoke[0].exact);
        assert_eq!([word(3.02), word(3.7), word(5.0), word(6.0)], [Some(0), Some(1), Some(2), None]);
        assert!(Cue::parse("sin tiempos").is_empty());
        let normal = Cue::parse("[01:24.69]Prueba de voz\n[01:30.03]Primera segunda tercera cuarta quinta sexta");
        assert!(Cue::current(&normal, 89.0).unwrap().text == "Prueba de voz" && normal.len() > 2);
        assert_eq!(Cue::preview()[0].text, "La noche se enciende");
    }
    #[test]
    fn karaoke_window() {
        let cues = Cue::parse(LRC);
        let (lines, current) = Cue::window(&cues, 8.5, 1, 3);
        assert_eq!((lines[current.unwrap()].text.as_str(), lines[0].text.as_str(), lines.len()), ("Tercera", "Segunda línea", 4));
        let (lines, current) = Cue::window(&cues, 0.0, 1, 3);
        assert_eq!((current, lines[0].text.as_str()), (None, "Hola mundo"));
        assert!(Cue::window(&[], 3.0, 1, 3).0.is_empty());
        let whole = Cue::lines(LRC);
        assert_eq!(whole.iter().map(|l| l.1.as_str()).collect::<Vec<_>>(), ["Hola mundo", "Segunda línea", "Tercera", "Cuarta", "Quinta"]);
        let verses = Cue::verses(&whole);
        assert_eq!((verses.len(), verses[1].end, verses[4].end), (5, 8.0, 23.0));
        let (lines, current) = Cue::window(&verses, 5.0, 1, 3);
        assert_eq!(lines[current.unwrap()].text, "Segunda línea");
        assert_eq!((Cue::plain(LRC), Cue::plain("  Uno\nDos  \n\n")), (String::new(), "Uno\nDos".into()));
        assert_eq!((Lyrics::new(LRC, "x").status, Lyrics::new("", "x").status, Lyrics::new("", "").status), ("Por palabra".into(), "Letra sin tiempos".into(), "Sin letra para esta canción".into()));
    }
    #[test]
    fn credits_that_agree() {
        let song = Song { app: "Spotify".into(), title: "Uno".into(), artist: "A".into(), album: "Dos".into(), duration: 287.0, playing: true, position: 89.0, ..Song::default() };
        let rows: Vec<_> = ["A", "A, B", "A und B", "A & B", "A et B"].iter().enumerate().map(|(i, name)| LyricRecord {
            artist_name: name.to_string(), track_name: "Uno".into(), album_name: Some("Dos".into()), duration: Some(287.0),
            synced_lyrics: Some(if i == 0 { "[00:02]Uno" } else { "[00:02]Dos" }.into()), plain_lyrics: None,
        }).collect();
        assert_eq!(LyricRecord::choose(&rows, &song).unwrap().synced_lyrics.unwrap(), "[00:02]Dos");
    }
    #[test]
    fn kept_for_each_song() {
        let offsets = LyricOffsets { store: Prefs::memory() };
        offsets.set(0.34, "Bicep", "Glue");
        assert_eq!((offsets.value("BICEP", "glue"), offsets.value("Bicep", "Atlas")), (0.3, 0.0));
        offsets.set(0.0, "Bicep", "Glue");
        assert_eq!(offsets.value("Bicep", "Glue"), 0.0);
        let place = crate::prefs::place();
        let cache = LyricCache { folder: place.join("letras") };
        let song = Song { app: "Spotify".into(), title: "Glue".into(), artist: "Bicep".into(), duration: 269.0, ..Song::default() };
        assert!(cache.read(&song).is_none());
        cache.write(LRC, "", &song);
        assert_eq!(cache.read(&song).unwrap().0, LRC);
        assert!(cache.read(&Song { duration: 300.0, ..song }).is_none());
        std::fs::remove_dir_all(place).unwrap();
    }
}
