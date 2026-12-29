use super::{Control, WebPlayer, picks::large};
use crate::{net::{Ask, Net}, words::{address, clock, fold}};

/// What a player says is on.
#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub playing: bool,
    pub position: f64,
    /// When the position was read, in `words::clock`.
    pub at: f64,
    pub art_url: String,
    pub media_id: String,
    pub volume: Option<i32>,
    pub shuffle: bool,
    pub repeating: bool,
    /// Spotify does not say it to a script.
    pub favorite: Option<bool>,
    /// The browser and the address of a song in a tab.
    pub browser: String,
    pub link: String,
    /// Only its title is known: the browser does not let Bruh ask the page.
    pub limited: bool,
}

impl Default for Song {
    fn default() -> Self {
        Self {
            app: String::new(), title: String::new(), artist: String::new(), album: String::new(), duration: 0.0, playing: false, position: 0.0, at: clock(),
            art_url: String::new(), media_id: String::new(), volume: None, shuffle: false, repeating: false, favorite: None, browser: String::new(), link: String::new(), limited: false,
        }
    }
}

impl Song {
    /// Podcasts, videos and radio do not dance nor have lyrics.
    pub fn is_music_track(&self) -> bool {
        if !self.playing { return false }
        match self.app.as_str() {
            "Spotify" => {
                if self.media_id.starts_with("spotify:") { return super::is_song(&self.media_id) }
                if self.media_id.starts_with("https://open.spotify.com/") { return self.media_id.contains("/track/") }
            }
            "Music" => if !self.media_id.is_empty() { return self.media_id == "song" },
            app => if app != WebPlayer::NAME { return false },
        }
        !self.artist.is_empty() && self.duration > 0.0
    }
    pub fn key(&self) -> String {
        [&self.app, &self.media_id, &self.title, &self.artist, &self.album, &(self.duration.round() as i64).to_string()].map(String::as_str).join("\u{1F}")
    }
    /// Where it is now, worked out from the last answer.
    pub fn time(&self) -> f64 { self.position + if self.playing { clock() - self.at } else { 0.0 } }

    /// The question to Spotify or Apple Music, after an order if there is one.
    pub fn query(app: &str, command: Control) -> String {
        let spotify = app == "Spotify";
        let modes = if spotify { "try\nset shuf to shuffling\nend try\ntry\nset rep to repeating\nend try" }
            else { "try\nset shuf to shuffle enabled\nend try\ntry\nset rep to (song repeat is not off)\nend try" };
        let favourite = if spotify { "" } else { "try\nset fav to favorited of songRef\non error\ntry\nset fav to loved of songRef\nend try\nend try" };
        let artwork = if spotify { "set coverURL to artwork url of songRef" } else { "" };
        let identify = if spotify { "set itemType to id of songRef" }
            else { "if (media kind of songRef) is song then\nset itemType to \"song\"\nelse\nset itemType to \"other\"\nend if" };
        let order = command.script(app);
        format!(r#"with timeout of 3 seconds
  tell application "{app}"
    {order}
    set isPlaying to player state is playing
    set vol to -1
    set shuf to false
    set rep to false
    set fav to "none"
    try
      set vol to sound volume
    end try
    {modes}
    try
      set songRef to current track
      set itemType to ""
      try
        {identify}
      end try
      set coverURL to ""
      try
        {artwork}
      end try
      set albumName to ""
      set artistName to ""
      set trackLength to 0
      set secondsElapsed to 0
      try
        set albumName to album of songRef
      end try
      try
        set artistName to artist of songRef
      end try
      try
        set trackLength to duration of songRef
        set secondsElapsed to player position
      end try
      {favourite}
      return {{isPlaying, name of songRef, artistName, albumName, trackLength, secondsElapsed, coverURL, itemType, vol, shuf, rep, fav}}
    on error
      return {{false, ""}}
    end try
  end tell
end timeout"#)
    }
    /// The cover and the lyrics Apple Music keeps with the song.
    pub const ASSETS: &str = r#"with timeout of 4 seconds
  tell application "Music"
    set tr to current track
    set rawArt to missing value
    set lyricText to ""
    try
      set rawArt to raw data of artwork 1 of tr
    on error
      try
        set rawArt to data of artwork 1 of tr
      end try
    end try
    try
      set lyricText to lyrics of tr
    end try
    return {name of tr,artist of tr,rawArt,lyricText}
  end tell
end timeout"#;
}

fn host(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    (url.scheme() == "https").then(|| url.host_str().map(str::to_lowercase)).flatten()
}
pub(super) fn from(address: &str, ends: &[&str]) -> bool { host(address).is_some_and(|h| ends.iter().any(|e| h.ends_with(e))) }

/// The picture of a cover and, when it is known, its page in Apple's store. Only from the services themselves.
pub fn cover_of(net: &dyn Net, song: &Song, country: &str) -> Option<(Vec<u8>, Option<String>)> {
    let take = |url: &str| net.ask(Ask::get(url, 6.0).most(24_000_000)).ok().filter(|r| r.status == 200).map(|r| r.body);
    if song.app == "Spotify" {
        return from(&song.art_url, &[".scdn.co", ".spotifycdn.com"]).then(|| take(&song.art_url)).flatten().map(|image| (image, None));
    }
    if song.app == WebPlayer::NAME { return take(&WebPlayer::large(&song.art_url)?).map(|image| (image, None)) }
    if song.duration <= 0.0 || song.artist.is_empty() { return None }
    let url = address("https://itunes.apple.com/search", &[("term", &format!("{} {}", song.artist, song.title)), ("entity", "song"), ("country", country), ("limit", "18")]);
    let found = net.ask(Ask::get(url, 6.0)).ok()?.json();
    let text = |row: &serde_json::Value, key: &str| row[key].as_str().unwrap_or("").to_string();
    let rows: Vec<_> = found["results"].as_array()?.iter().filter(|row| {
        text(row, "trackName").to_lowercase() == song.title.to_lowercase() && text(row, "artistName").to_lowercase() == song.artist.to_lowercase()
            && (row["trackTimeMillis"].as_f64().unwrap_or(-10_000.0) / 1000.0 - song.duration).abs() <= 3.0
    }).collect();
    let row = rows.iter().find(|row| fold(&text(row, "collectionName")) == fold(&song.album)).or(rows.first())?;
    let (art, store) = (text(row, "artworkUrl100"), text(row, "trackViewUrl"));
    if !from(&art, &[".mzstatic.com"]) || !from(&store, &[".apple.com"]) { return None }
    take(&large(&art, 600)).map(|image| (image, Some(store)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_a_song() {
        let mut song = Song { app: "Spotify".into(), title: "Test".into(), artist: "Band".into(), duration: 120.0, playing: true, media_id: "spotify:track:123".into(), ..Song::default() };
        assert!(song.is_music_track());
        song.playing = false;
        assert!(!song.is_music_track());
        song.playing = true;
        song.media_id = "spotify:episode:456".into();
        assert!(!song.is_music_track());
        song.app = "Music".into();
        song.media_id = "song".into();
        assert!(song.is_music_track());
        song.media_id = "other".into();
        assert!(!song.is_music_track());
        let query = Song::query("Music", Control::Next);
        assert!(query.contains("next track") && query.contains("favorited of songRef") && !Song::query("Spotify", Control::Status).contains("favorited"));
    }
    #[test]
    fn covers_only_from_their_service() {
        assert!(from("https://i.scdn.co/image/a", &[".scdn.co"]) && !from("https://scdn.co.malo.com/a", &[".scdn.co"]) && !from("http://i.scdn.co/a", &[".scdn.co"]));
    }
}
