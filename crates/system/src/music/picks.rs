use std::collections::BTreeSet;

use super::{ListeningLog, Minds, Pick, Play, Song, song::from};
use crate::{net::{Ask, Net}, rhythm::MomentDirector, words::{address, fold, length, now, shuffle}};

/// A song as a model writes it, before it is known whether it exists.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Idea { #[serde(rename = "artista")] pub artist: String, #[serde(rename = "cancion")] pub title: String, #[serde(rename = "motivo")] pub reason: String }

/// What the model is told of who recommends.
pub const RECOMMEND: &str = "Eres Bruh y recomiendas música a tu amigo. Propón canciones reales y conocidas que encajen con lo que suena \
y con su gusto: mismo ambiente, energía o tempo parecido. Que no sean las que ya escuchó ni del artista que suena. \
Si no estás seguro de que una canción exista, no la propongas.";

/// The question for the model: what plays and the taste of the user. It is only given to a model of this computer.
pub fn wishes(song: Option<&Song>, bpm: Option<u32>, log: &ListeningLog) -> Option<String> {
    let taste = log.taste(now(), 8);
    if song.is_none() && taste.is_empty() { return None }
    let recent: Vec<_> = log.plays[log.plays.len().saturating_sub(12)..].iter().map(Play::label).collect();
    let mut brief = vec![];
    if let Some(song) = song {
        let album = if song.album.is_empty() { String::new() } else { format!(" ({})", song.album) };
        brief.push(format!("Suena ahora: {} · {}{album}.", song.artist, song.title));
    }
    if let Some(bpm) = bpm { brief.push(format!("Tempo medido: unos {bpm} BPM.")) }
    if !taste.is_empty() { brief.push(format!("Sus artistas más escuchados: {}.", taste.join(", "))) }
    if !recent.is_empty() { brief.push(format!("Escuchó hace poco: {}.", recent.join("; "))) }
    let tongue = match bruh_lang::now() {
        bruh_lang::Lang::Es => String::new(),
        other => format!(" Escribe las razones en {}.", other.in_prompt()),
    };
    Some(brief.join("\n") + "\nPropón seis canciones." + &tongue)
}

/// Songs to listen to next. A model of this computer writes the ideas from what plays and what was heard, each one is checked
/// against Apple's catalog, and the history fills the gaps. Nothing is played. With `fallback`, Bruh's own short list covers an empty history.
pub fn picks(net: &dyn Net, minds: &dyn Minds, playing: Option<&Song>, bpm: Option<u32>, log: &ListeningLog, count: usize, fallback: bool, country: &str) -> Vec<Pick> {
    let song = playing.filter(|s| s.is_music_track() || !s.playing);
    let current = song.map(|s| Play::key_of(&s.artist, &s.title));
    let mut artists: BTreeSet<String> = song.map(|s| fold(&s.artist)).into_iter().collect();
    // Songs heard this month are not news.
    let known: BTreeSet<String> = log.plays.iter().filter(|p| p.start >= now() - 30.0 * 86_400.0).map(Play::key).collect();
    let written = wishes(song, bpm, log).map(|prompt| minds.ideas(RECOMMEND, &prompt)).unwrap_or_default();
    let mut found: Vec<Pick> = vec![];
    for pick in checked(net, written, country) {
        let key = Play::key_of(&pick.artist, &pick.title);
        if found.len() < count && Some(&key) != current.as_ref() && !known.contains(&key) && artists.insert(fold(&pick.artist)) { found.push(pick) }
    }
    for pick in log.rediscover(bpm, current.as_deref(), now(), 3) { if found.len() < count && artists.insert(fold(&pick.artist)) { found.push(pick) } }
    if fallback && found.is_empty() {
        let tempo = bpm.unwrap_or(120);
        let mut pool = MomentDirector::pool(tempo).to_vec();
        shuffle(&mut pool);
        found = pool.iter().take(count).filter_map(|label| label.split_once(" · "))
            .map(|(artist, title)| Pick::new(artist, title, &tf!("De la lista de Bruh para unos {tempo} BPM.", tempo = tempo))).collect();
    }
    found
}

/// Keeps the ideas that exist in Apple's catalog, with their names as the catalog writes them.
/// Only the idea is sent, never what was listened to.
pub fn checked(net: &dyn Net, ideas: Vec<Idea>, country: &str) -> Vec<Pick> {
    let ideas: Vec<Pick> = ideas.iter().filter_map(|idea| {
        let (artist, title, reason) = (idea.artist.trim(), idea.title.trim(), idea.reason.trim());
        ((1..=60).contains(&length(artist)) && (1..=80).contains(&length(title)))
            .then(|| Pick::new(artist, title, if (4..=90).contains(&length(reason)) { reason } else { t!("Encaja con lo que suena.") }))
    }).collect();
    std::thread::scope(|scope| {
        let asked: Vec<_> = ideas.iter().map(|idea| scope.spawn(move || find(net, idea, country))).collect();
        asked.into_iter().filter_map(|one| one.join().ok().flatten()).collect()
    })
}

/// Apple's public search, the same one the covers come from.
pub fn find(net: &dyn Net, idea: &Pick, country: &str) -> Option<Pick> {
    let url = address("https://itunes.apple.com/search", &[("term", &format!("{} {}", idea.artist, idea.title)), ("entity", "song"), ("country", country), ("limit", "10")]);
    let found = net.ask(Ask::get(url, 6.0)).ok()?.json();
    let rows = found["results"].as_array()?;
    let text = |row: &serde_json::Value, key: &str| row[key].as_str().unwrap_or("").to_string();
    let named: Vec<_> = rows.iter().map(|row| (text(row, "artistName"), text(row, "trackName"))).collect();
    let (i, mut pick) = matches(idea, &named)?;
    pick.art = Some(text(&rows[i], "artworkUrl100")).filter(|a| from(a, &[".mzstatic.com"])).map(|a| large(&a, 300));
    pick.year = text(&rows[i], "releaseDate").chars().take(4).collect();
    pick.released = text(&rows[i], "releaseDate").chars().take(10).collect();
    pick.seconds = rows[i]["trackTimeMillis"].as_f64().unwrap_or(0.0) / 1000.0;
    pick.link = Some(text(&rows[i], "trackViewUrl")).filter(|a| from(a, &[".apple.com"]));
    Some(pick)
}

/// The catalog gives a small cover; the size is part of its address.
pub fn large(art: &str, side: u32) -> String { art.replace("100x100bb", &format!("{side}x{side}bb")) }

/// The catalog adds versions and features to titles, so those are left out before comparing.
pub fn matches(idea: &Pick, rows: &[(String, String)]) -> Option<(usize, Pick)> {
    let (artist, title) = (fold(idea.artist.trim()), bare(&idea.title));
    if artist.is_empty() || title.is_empty() { return None }
    let i = rows.iter().position(|row| {
        let theirs = fold(row.0.trim());
        theirs.strip_prefix(&artist).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', ','])) && bare(&row.1) == title
    })?;
    Some((i, Pick::new(&idea.artist, &rows[i].1, &idea.reason)))
}
fn bare(title: &str) -> String {
    let mut text = fold(title);
    for mark in [" (", " [", " - ", " feat. ", " ft. ", " featuring "] { if let Some(cut) = text.find(mark) { text.truncate(cut) } }
    text.trim().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Done, music::NoMinds, net::{Offline, Reply}};

    #[test]
    fn only_songs_that_exist() {
        let one = |idea: (&str, &str), row: (&str, &str)| matches(&Pick::new(idea.0, idea.1, ""), &[(row.0.into(), row.1.into())]).map(|(_, p)| p.title);
        assert_eq!(one(("bicep", "Glue"), ("Bicep", "Glue (Original Mix)")).as_deref(), Some("Glue (Original Mix)"));
        assert_eq!(one(("bicep", "Glue"), ("Bicep", "Glue Factory")), None);
        assert_eq!(one(("bicep", "Glue"), ("Bicepz", "Glue")), None);
        assert!(one(("Fred again..", "Delilah (pull me out of this)"), ("Fred again.. & Brian Eno", "Delilah")).is_some());
        assert_eq!(one(("Daft Punk", "Canción inventada"), ("Daft Punk", "Voyager")), None);
    }
    struct Shop;
    impl Net for Shop {
        fn ask(&self, ask: Ask) -> Done<Reply> {
            assert!(ask.url.starts_with("https://itunes.apple.com/search?term="));
            let glue = ask.url.contains("Glue");
            let body = if glue { r#"{"results":[{"artistName":"Bicep","trackName":"Glue","artworkUrl100":"https://is1.mzstatic.com/a/100x100bb.jpg","trackViewUrl":"https://music.apple.com/x"}]}"# } else { r#"{"results":[]}"# };
            Ok(Reply { status: 200, body: body.into() })
        }
    }
    struct Writer;
    impl Minds for Writer {
        fn ideas(&self, _: &str, prompt: &str) -> Vec<Idea> {
            assert!(prompt.contains("Suena ahora: Disclosure · Latch"));
            [("Nadie", "Inventada"), ("Bicep", "Glue")].map(|(a, b)| Idea { artist: a.into(), title: b.into(), reason: "Mismo tempo".into() }).into()
        }
    }
    #[test]
    fn asked_for_and_checked() {
        let song = Song { app: "Spotify".into(), title: "Latch".into(), artist: "Disclosure".into(), duration: 240.0, playing: true, ..Song::default() };
        let found = picks(&Shop, &Writer, Some(&song), Some(122), &ListeningLog::default(), 3, false, "ES");
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].label().as_str(), found[0].art.as_deref()), ("Bicep · Glue", Some("https://is1.mzstatic.com/a/300x300bb.jpg")));
        assert_eq!(picks(&Offline, &NoMinds, None, Some(140), &ListeningLog::default(), 3, true, "ES").len(), 3);
        assert!(picks(&Offline, &NoMinds, None, None, &ListeningLog::default(), 3, false, "ES").is_empty());
    }
}
