//! What Windows itself knows of whoever plays: the same that its volume panel shows.
use std::{collections::HashMap, sync::{Arc, atomic::{AtomicBool, Ordering}}, time::Duration};

use windows::{
    Media::{Control::*, MediaPlaybackAutoRepeatMode, MediaPlaybackType},
    Storage::Streams::DataReader,
    Win32::{
        Media::Audio::ISimpleAudioVolume,
        UI::{Shell::{ASSOCF_IS_PROTOCOL, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW, ShellExecuteW}, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{HSTRING, Interface, PWSTR, Result, w},
};

use super::{audio, enter, processes};
use crate::{music::*, words::clock};

type Session = GlobalSystemMediaTransportControlsSession;
type State = GlobalSystemMediaTransportControlsSessionPlaybackStatus;

/// Which of the three players a session belongs to. A page kept as an app carries the address in its name; in a normal tab
/// Windows does not say which site it is, so it is somebody else's music.
fn who(id: &str) -> Option<&'static str> {
    let id = id.to_lowercase();
    if id.contains("spotify") && !id.contains("open.spotify") { Some("Spotify") } else if id.contains("applemusic") { Some("Music") } else if id.contains("music.youtube") { Some(WebPlayer::NAME) } else { None }
}
/// The program of a session in the list of the ones that play music. «Chrome», «MSEdge», «firefox.exe» or the number Firefox gives itself.
fn browser(id: &str) -> Option<&'static (&'static str, &'static str, &'static str, bool)> {
    let id = id.to_lowercase();
    if id == "308046b0af4a39cb" { return PLAYERS.iter().find(|p| p.1 == "firefox.exe") }
    PLAYERS.iter().filter(|p| !p.1.is_empty()).find(|p| id.contains(p.1.trim_end_matches(".exe")))
}
/// Apple Music writes the album after the artist.
fn split(artist: &str, album: &str) -> (String, String) {
    match artist.split_once(" — ") { Some((one, other)) if album.is_empty() || album == other => (one.trim().into(), other.trim().into()), _ => (artist.into(), album.into()) }
}

fn sessions() -> Vec<(String, Session)> {
    enter();
    let read = || -> Result<Vec<_>> { Ok(GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?.GetSessions()?.into_iter().filter_map(|s| Some((s.SourceAppUserModelId().ok()?.to_string(), s))).collect()) };
    read().unwrap_or_default()
}
fn session(app: &str) -> Option<Session> { sessions().into_iter().find(|(id, _)| who(id) == Some(app)).map(|s| s.1) }

/// The programs of a player.
fn exe(app: &str) -> &str { match app { "Spotify" => "spotify.exe", "Music" => "applemusic.exe", other => other } }
fn scheme(app: &str) -> &str { match app { "Spotify" => "spotify", "Music" => "musics", "WhatsApp" => "whatsapp", _ => "https" } }

/// The volume of the app in the mixer of Windows: the player's own is not said to anybody.
fn volumes(app: &str) -> Vec<ISimpleAudioVolume> {
    let list = processes();
    audio::sessions().into_iter().filter(|(id, _, _)| list.iter().any(|p| p.id == *id && p.name == exe(app))).filter_map(|(_, _, s)| s.cast().ok()).collect()
}
fn volume(app: &str) -> Option<i32> { volumes(app).first().and_then(|v| unsafe { v.GetMasterVolume() }.ok()).map(|v| (v * 100.0).round() as i32) }
fn set_volume(app: &str, level: i32) { for v in volumes(app) { unsafe { let _ = v.SetMasterVolume(level.clamp(0, 100) as f32 / 100.0, std::ptr::null()); } } }

fn order(app: &str, s: &Session, command: Control) -> Result<()> {
    let info = s.GetPlaybackInfo()?;
    match command {
        Control::Status | Control::Favorite | Control::Keep => return Ok(()),
        Control::Previous => s.TrySkipPreviousAsync()?.join()?,
        Control::Toggle => s.TryTogglePlayPauseAsync()?.join()?,
        Control::Play => s.TryPlayAsync()?.join()?,
        Control::Pause => s.TryPauseAsync()?.join()?,
        Control::Next => s.TrySkipNextAsync()?.join()?,
        Control::Seek(seconds) => s.TryChangePlaybackPositionAsync((seconds.max(0.0) * 1e7) as i64)?.join()?,
        Control::Volume(level) => { set_volume(app, level); return Ok(()) }
        Control::Louder(step) => { if let Some(now) = volume(app) { set_volume(app, now + step) } return Ok(()) }
        Control::Shuffle => s.TryChangeShuffleActiveAsync(!info.IsShuffleActive().and_then(|v| v.Value()).unwrap_or(false))?.join()?,
        Control::Repeating => s.TryChangeAutoRepeatModeAsync(if repeating(&info) { MediaPlaybackAutoRepeatMode::None } else { MediaPlaybackAutoRepeatMode::List })?.join()?,
    };
    // The answer arrives before the player has changed.
    std::thread::sleep(Duration::from_millis(150));
    Ok(())
}
fn repeating(info: &GlobalSystemMediaTransportControlsSessionPlaybackInfo) -> bool { info.AutoRepeatMode().and_then(|v| v.Value()).is_ok_and(|v| v != MediaPlaybackAutoRepeatMode::None) }

/// What a session says of its song.
fn song(app: &str, id: &str, s: &Session) -> Result<Song> {
    let (words, line, info) = (s.TryGetMediaPropertiesAsync()?.join()?, s.GetTimelineProperties()?, s.GetPlaybackInfo()?);
    let playing = info.PlaybackStatus()? == State::Playing;
    let seconds = |ticks: i64| ticks as f64 / 1e7;
    let (start, end) = (line.StartTime()?.Duration, line.EndTime()?.Duration);
    // The position is the one of when it was said, which may be many seconds ago.
    let old = seconds(windows_ticks() - line.LastUpdatedTime()?.UniversalTime);
    let (duration, position) = (seconds(end - start).max(0.0), seconds(line.Position()?.Duration - start) + if playing && (0.0..86_400.0).contains(&old) { old } else { 0.0 });
    let text = |x: Result<HSTRING>| x.map(|x| x.to_string()).unwrap_or_default();
    let (artist, album) = split(&text(words.Artist()), &text(words.AlbumTitle()));
    let video = words.PlaybackType().and_then(|t| t.Value()).is_ok_and(|t| t == MediaPlaybackType::Video);
    Ok(Song {
        app: app.into(), title: text(words.Title()), artist, album, duration, playing, position: if duration > 0.0 { position.clamp(0.0, duration) } else { position.max(0.0) }, at: clock(),
        media_id: if video && app == "Music" { "other".into() } else { String::new() }, volume: volume(app), shuffle: info.IsShuffleActive().and_then(|v| v.Value()).unwrap_or(false),
        repeating: repeating(&info), browser: if app == WebPlayer::NAME { host(id) } else { String::new() }, ..Song::default()
    })
}
/// A hundred nanoseconds since 1601, as Windows counts.
fn windows_ticks() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_nanos() / 100) as i64) + 116_444_736_000_000_000 }
/// The browser that keeps a page as an app: the one in its name, or the only one that is open.
fn host(id: &str) -> String {
    if let Some(row) = browser(id) { return row.1.into() }
    let list = processes();
    PLAYERS.iter().filter(|p| p.3 && !p.1.is_empty()).find(|p| list.iter().any(|x| x.name == p.1)).map(|p| p.1.into()).unwrap_or_default()
}
fn art(s: &Session) -> Result<Vec<u8>> {
    let stream = s.TryGetMediaPropertiesAsync()?.join()?.Thumbnail()?.OpenReadAsync()?.join()?;
    let size = u32::try_from(stream.Size()?).unwrap_or(0).min(24_000_000);
    let reader = DataReader::CreateDataReader(&stream)?;
    let size = reader.LoadAsync(size)?.join()?;
    let mut data = vec![0; size as usize];
    reader.ReadBytes(&mut data)?;
    Ok(data)
}

#[derive(Default)]
pub struct Real;
impl Players for Real {
    fn open(&self, app: &str) -> bool { session(app).is_some() || (app != WebPlayer::NAME && processes().iter().any(|p| p.name == exe(app))) }
    fn installed(&self, app: &str) -> bool {
        let mut size = 0;
        // The first answer is only how long the name is.
        unsafe { AssocQueryStringW(ASSOCF_IS_PROTOCOL, ASSOCSTR_FRIENDLYAPPNAME, &HSTRING::from(scheme(app)), None, None::<PWSTR>, &mut size).is_ok() && size > 1 }
    }
    fn launch(&self, app: &str) -> bool { if app == WebPlayer::NAME { self.visit(WebPlayer::HOME) } else { self.installed(app) && self.visit(&format!("{}:", scheme(app))) } }
    fn read(&self, app: &str, command: Control) -> std::result::Result<Option<Song>, Blocked> {
        let Some((id, s)) = sessions().into_iter().find(|(id, _)| who(id) == Some(app)) else { return Ok(None) };
        let _ = order(app, &s, command);
        Ok(song(app, &id, &s).ok().filter(|song| !song.title.is_empty()))
    }
    fn assets(&self, song: &Song) -> (Option<Vec<u8>>, String) {
        let Some(s) = session(&song.app) else { return Default::default() };
        // The cover of another song would be worse than none.
        let same = s.TryGetMediaPropertiesAsync().and_then(|w| w.join()).and_then(|w| w.Title()).is_ok_and(|t| t == song.title.as_str());
        (same.then(|| art(&s).ok()).flatten().filter(|data| data.len() > 16), String::new())
    }
    fn sounding(&self) -> Option<OtherPlayer> { OtherPlayer::matching(&audio::sounding(), |_| false) }
    /// Windows says the song of any page or app, so there is no tab to look at.
    fn elsewhere(&self, _: bool) -> Option<OtherPlayer> {
        for (id, s) in sessions() {
            if who(&id).is_some() || !s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|p| p == State::Playing) { continue }
            let (Some(row), Ok(song)) = (browser(&id), song("", &id, &s)) else { continue };
            let filled = |text: String| Some(text).filter(|t| !t.is_empty());
            return Some(OtherPlayer { app: row.2.into(), bundle: row.1.into(), title: filled(song.title), artist: filled(song.artist), browser: row.3 });
        }
        self.sounding()
    }
    fn lists(&self) -> Vec<Mix> { vec![] }
    fn list_cover(&self, _: &str) -> Option<Vec<u8>> { None }
    fn play(&self, way: &Way) -> bool {
        match way { Way::Spotify(uri) => spotify_safe(uri) && self.visit(uri), Way::Web(url) => self.visit(url), Way::Apple(_) | Way::Bar(_) | Way::Shop(_) => false }
    }
    fn play_at(&self, way: &Way, uri: Option<&str>, _: usize) -> bool {
        match (way, uri) {
            // Its own address of a song may say the list it belongs to.
            (Way::Spotify(list), Some(uri)) => spotify_safe(uri) && spotify_safe(list) && self.visit(&format!("{uri}?context={list}")),
            (Way::Web(_), Some(url)) => url.starts_with(WebPlayer::HOME) && self.visit(url),
            _ => false,
        }
    }
    fn quiet(&self, app: &str) -> bool {
        let Some(s) = session(app) else { return false };
        let playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|p| p == State::Playing);
        playing && order(app, &s, Control::Pause).is_ok()
    }
    fn tab(&self) -> bool { session(WebPlayer::NAME).is_some() }
    fn loud(&self, app: &str, level: i32) { set_volume(app, level) }
    fn web(&self, _: &str) -> Option<String> { None }
    fn visit(&self, address: &str) -> bool {
        // Only addresses: with a path this would run a program.
        if !url::Url::parse(address).is_ok_and(|u| u.scheme().len() > 1 && u.scheme() != "file") { return false }
        unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(address), None, None, SW_SHOWNORMAL).0 as isize > 32 }
    }
    /// Nobody announces anything here, so somebody looks every two seconds and says it with the same names as on the Mac.
    fn watch(&self, heard: Announce) -> Option<Watch> {
        let stop = Arc::new(AtomicBool::new(false));
        let end = stop.clone();
        std::thread::spawn(move || {
            let mut last: HashMap<&'static str, HashMap<String, String>> = HashMap::new();
            while !end.load(Ordering::Relaxed) {
                let mut now = HashMap::new();
                for (id, s) in sessions() {
                    let Some(app) = who(&id) else { continue };
                    if let Ok(song) = song(app, &id, &s) && !song.title.is_empty() { now.insert(app, notice(&song)); }
                }
                for (app, info) in &now { if last.get(app) != Some(info) { heard(app, info.clone()) } }
                // The one that closed stopped.
                for (app, info) in &last {
                    if !now.contains_key(app) && info["Player State"] == "Playing" { let mut info = info.clone(); info.insert("Player State".into(), "Stopped".into()); heard(app, info) }
                }
                last = now;
                for _ in 0..20 { if end.load(Ordering::Relaxed) { return } std::thread::sleep(Duration::from_millis(100)) }
            }
        });
        Some(Watch(Box::new(Halt(stop))))
    }
}
struct Halt(Arc<AtomicBool>);
impl Drop for Halt { fn drop(&mut self) { self.0.store(true, Ordering::Relaxed) } }

fn notice(song: &Song) -> HashMap<String, String> {
    [
        ("Name", song.title.clone()), ("Artist", song.artist.clone()), ("Album", song.album.clone()), ("Track ID", song.media_id.clone()),
        ("Duration", ((song.duration * 1000.0) as i64).to_string()), ("Player State", if song.playing { "Playing" } else { "Paused" }.into()),
    ].map(|(k, v)| (k.to_string(), v)).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_the_sessions() {
        assert_eq!((who("Spotify.exe"), who("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), who("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App")), (Some("Spotify"), Some("Spotify"), Some("Music")));
        assert_eq!((who("music.youtube.com-54E21B02_pd8mbgmqs65xy!App"), who("Chrome")), (Some(WebPlayer::NAME), None));
        assert_eq!((browser("Chrome").unwrap().2, browser("MSEdge").unwrap().2, browser("308046B0AF4A39CB").unwrap().2), ("Google Chrome", "Microsoft Edge", "Firefox"));
        assert_eq!(split("Bicep — Isles", ""), ("Bicep".into(), "Isles".into()));
        assert_eq!(split("Bicep", "Isles"), ("Bicep".into(), "Isles".into()));
    }
}
