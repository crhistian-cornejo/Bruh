use crate::words::rule;

/// Sound from an app that is not Spotify or Apple Music: a browser with YouTube Music, SoundCloud or the Spotify web player,
/// or another player. Which app plays comes from the system's sound; the song, from the tab, only when the user allows it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct OtherPlayer {
    pub app: String,
    /// The identifier on the Mac, the name of the program on Windows.
    pub bundle: String,
    pub title: Option<String>, pub artist: Option<String>, pub browser: bool,
}

/// Apps that play music: on the Mac by identifier, whose helpers share the prefix, and on Windows by program.
pub const PLAYERS: [(&str, &str, &str, bool); 14] = [
    ("com.google.Chrome", "chrome.exe", "Google Chrome", true), ("com.apple.Safari", "", "Safari", true), ("company.thebrowser.Browser", "arc.exe", "Arc", true),
    ("com.brave.Browser", "brave.exe", "Brave", true), ("com.microsoft.edgemac", "msedge.exe", "Microsoft Edge", true), ("org.mozilla.firefox", "firefox.exe", "Firefox", true),
    ("com.vivaldi.Vivaldi", "vivaldi.exe", "Vivaldi", true), ("com.operasoftware.Opera", "opera.exe", "Opera", true),
    ("com.tidal.desktop", "tidal.exe", "TIDAL", false), ("com.deezer.deezer-desktop", "deezer.exe", "Deezer", false), ("com.amazon.music", "amazon music.exe", "Amazon Music", false),
    ("com.soundcloud.desktop", "soundcloud.exe", "SoundCloud", false), ("com.qobuz.QobuzDesktop", "qobuz.exe", "Qobuz", false), ("com.plexsquared.Plexamp", "plexamp.exe", "Plexamp", false),
];

pub const MUSIC_SITES: [&str; 9] =
    ["music.youtube.com", "soundcloud.com", "open.spotify.com", "youtube.com/watch", "music.apple.com", "bandcamp.com", "deezer.com", "tidal.com", "music.amazon"];

impl OtherPlayer {
    /// Safari plays through WebKit's own process, so that one counts as Safari while Safari is open.
    pub fn matching(playing: &[String], running: impl Fn(&str) -> bool) -> Option<Self> {
        let new = |row: &(&str, &str, &str, bool)| Self { app: row.2.into(), bundle: if cfg!(windows) { row.1 } else { row.0 }.into(), browser: row.3, ..Self::default() };
        for row in &PLAYERS {
            if playing.iter().any(|p| p == row.0 || p.starts_with(&format!("{}.", row.0)) || (!row.1.is_empty() && p.eq_ignore_ascii_case(row.1))) { return Some(new(row)) }
        }
        (playing.iter().any(|p| p.starts_with("com.apple.WebKit")) && running("com.apple.Safari")).then(|| new(&PLAYERS[1]))
    }
}

/// The song in a tab title, as each site writes it.
pub fn tab_song(raw: &str, url: &str) -> Option<(String, Option<String>)> {
    let mut text = rule!(r"^(\(\d+\)\s*|[▶►]\s*)+").replace(raw, "").trim().to_string();
    for tail in [" - YouTube Music", " - YouTube", " | Listen online for free on SoundCloud", " | Spotify", " | Bandcamp", " on Apple Music", " - Apple Music", " | Deezer", " | TIDAL"] {
        if let Some(rest) = text.strip_suffix(tail) { text = rest.into() }
    }
    let text = text.trim();
    if ["", "YouTube Music", "YouTube", "SoundCloud", "Spotify", "Spotify – Web Player", "Deezer", "TIDAL"].contains(&text) { return None }
    let split = |mark: &str| {
        let mut parts = text.split(mark).map(str::trim).filter(|p| !p.is_empty()).map(String::from);
        Some((parts.next()?, parts.next()?))
    };
    if url.contains("soundcloud.com") {
        let body = text.strip_prefix("Stream ").unwrap_or(text);
        return Some(body.rsplit_once(" by ").map_or((body.into(), None), |(title, artist)| (title.into(), Some(artist.into()))));
    }
    // Spotify and YouTube Music: song • artist. YouTube videos: artist - song (official video).
    if let Some((title, artist)) = split(" • ") { return Some((title, Some(artist))) }
    if url.contains("youtube.com/watch") && !url.contains("music.youtube.com") && let Some((artist, title)) = split(" - ") {
        let title = rule!(r"(?i)\s*[(\[](official|oficial|video|audio|lyric|visualizer|letra)[^)\]]*[)\]]").replace_all(&title, "");
        return Some((title.trim().into(), Some(artist)));
    }
    Some(split(" - ").map_or((text.into(), None), |(title, artist)| (title, Some(artist))))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_sounds() {
        let who = |id: &str, open: bool| OtherPlayer::matching(&[id.into()], |_| open).map(|p| p.app);
        assert_eq!(who("com.google.Chrome.helper.renderer", false).as_deref(), Some("Google Chrome"));
        assert_eq!(who("com.apple.WebKit.GPU", true).as_deref(), Some("Safari"));
        assert_eq!(who("com.apple.WebKit.GPU", false), None);
        assert_eq!(who("MSEDGE.EXE", false).as_deref(), Some("Microsoft Edge"));
        assert!(OtherPlayer::matching(&["com.apple.Music".into(), "com.spotify.client".into()], |_| true).is_none());
    }
    #[test]
    fn the_song_in_a_title() {
        let song = |t, u| tab_song(t, u).map(|(a, b)| (a, b.unwrap_or_default()));
        let pair = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        assert_eq!(song("Glue • Bicep", "https://open.spotify.com/track/1"), pair("Glue", "Bicep"));
        assert_eq!(song("(2) Daft Punk - One More Time (Official Video) - YouTube", "https://www.youtube.com/watch?v=1"), pair("One More Time", "Daft Punk"));
        assert_eq!(song("Stream Atlas by Bicep | Listen online for free on SoundCloud", "https://soundcloud.com/bicep/atlas"), pair("Atlas", "Bicep"));
        assert_eq!(song("YouTube Music", "https://music.youtube.com/"), None);
    }
}
