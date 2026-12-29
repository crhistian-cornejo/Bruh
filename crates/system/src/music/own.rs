//! The page of YouTube Music that Bruh keeps for himself, so that a song always has where to play without opening anything else. The
//! app gives it (`keep`), and here it is one more of the players: it goes before the tab of a browser.
use std::{sync::{Arc, OnceLock}, time::{Duration, Instant}};

use super::{Announce, Blocked, Control, Mix, OtherPlayer, Pick, Players, Song, Tab, Watch, Way, WebPlayer};

/// A page of the app. It is asked from the thread of the players, never from the one that draws, and may take a moment.
pub trait Page: Send + Sync {
    /// Whether it has been opened.
    fn on(&self) -> bool;
    /// Runs something in it and gives its address and its answer.
    fn ask(&self, script: &str) -> Option<(String, String)>;
    /// Takes it to an address. False when there is no window to put it in.
    fn go(&self, url: &str) -> bool;
}
static OWN: OnceLock<Arc<dyn Page>> = OnceLock::new();
pub fn keep(page: Arc<dyn Page>) { let _ = OWN.set(page); }

/// The players of this computer, with the page of Bruh.
pub(super) struct Home<P> { pub others: P, pub page: Option<Arc<dyn Page>> }
impl<P: Players> Home<P> {
    fn page(&self) -> Option<&Arc<dyn Page>> { self.page.as_ref().or_else(|| OWN.get()) }
    /// The page, once something was put on in it.
    fn begun(&self) -> Option<&Arc<dyn Page>> { self.page().filter(|p| p.on()) }
    fn mine(&self, app: &str) -> Option<&Arc<dyn Page>> { self.begun().filter(|_| app == WebPlayer::NAME) }
    fn song(page: &dyn Page, command: Control) -> Option<Song> {
        let (url, answer) = page.ask(&format!("{}{}", WebPlayer::order(command), WebPlayer::STATUS))?;
        WebPlayer::song(&Tab { url, answer, ..Tab::default() }, false)
    }
    fn plays(&self) -> bool { self.begun().and_then(|p| Self::song(&**p, Control::Status)).is_some_and(|s| s.playing) }
    /// Opens the address and waits until it is heard: what is told to whoever asked has to be true.
    fn sound(page: &dyn Page, url: &str) -> bool {
        if !page.go(url) { return false }
        let (video, start) = (WebPlayer::video(url), Instant::now());
        while start.elapsed() < WAIT {
            std::thread::sleep(Duration::from_millis(250));
            let Some((at, said)) = page.ask(SOUNDS) else { continue };
            if said == "yes" && (video.is_none() || WebPlayer::video(&at) == video) { return true }
        }
        let _ = page.ask(WebPlayer::QUIET);
        false
    }
}
const WAIT: Duration = Duration::from_secs(20);
/// Whether its video runs. One that is stopped at its first instant is asked to go on, as a press of its button would.
const SOUNDS: &str = "(function(){var v=document.querySelector('video');if(!v||v.readyState<2)return 'no';if(v.paused){v.play();return 'no'}return v.currentTime>0?'yes':'no'})()";

impl<P: Players> Players for Home<P> {
    fn own(&self) -> bool { self.page().is_some() }
    fn begun(&self) -> bool { Home::begun(self).is_some() }
    fn open(&self, app: &str) -> bool { self.mine(app).is_some() || self.others.open(app) }
    fn installed(&self, app: &str) -> bool { self.others.installed(app) }
    fn launch(&self, app: &str) -> bool { self.others.launch(app) }
    fn read(&self, app: &str, command: Control) -> Result<Option<Song>, Blocked> {
        let Some(page) = self.mine(app) else { return self.others.read(app, command) };
        let song = Self::song(&**page, command);
        // Stopped here, the user may have gone on in a tab of their browser.
        if command == Control::Status && !song.as_ref().is_some_and(|s| s.playing) && self.others.sounding().is_some_and(|p| p.browser)
            && let Ok(Some(tab)) = self.others.read(app, command) && tab.playing { return Ok(Some(tab)) }
        Ok(song)
    }
    fn assets(&self, song: &Song) -> (Option<Vec<u8>>, String) { self.others.assets(song) }
    // The page sounds through the same process of the system as Safari, which would be taken for another player.
    fn sounding(&self) -> Option<OtherPlayer> { self.others.sounding().filter(|p| !(p.app == "Safari" && self.plays())) }
    fn elsewhere(&self, tabs: bool) -> Option<OtherPlayer> { if self.plays() { return None } self.others.elsewhere(tabs) }
    fn lists(&self) -> Vec<Mix> { self.others.lists() }
    fn list_cover(&self, id: &str) -> Option<Vec<u8>> { self.others.list_cover(id) }
    fn play(&self, way: &Way) -> bool { match (way, self.page()) { (Way::Web(url), Some(page)) => Self::sound(&**page, url), _ => self.others.play(way) } }
    fn play_at(&self, way: &Way, uri: Option<&str>, at: usize) -> bool {
        match (way, self.page()) {
            (Way::Web(_), Some(page)) => uri.is_some_and(|url| url.starts_with(WebPlayer::HOME) && Self::sound(&**page, url)),
            _ => self.others.play_at(way, uri, at),
        }
    }
    fn wake(&self, app: &str) -> bool { app == WebPlayer::NAME && self.own() || self.others.wake(app) }
    fn quiet(&self, app: &str) -> bool {
        let here = self.mine(app).and_then(|p| p.ask(WebPlayer::QUIET)).is_some_and(|(_, said)| said == "yes");
        self.others.quiet(app) || here
    }
    fn tab(&self) -> bool { self.own() || self.others.tab() }
    fn loud(&self, app: &str, level: i32) { match self.mine(app) { Some(page) => { page.ask(&WebPlayer::order(Control::Volume(level))); } None => self.others.loud(app, level) } }
    fn tracks(&self, id: &str) -> Vec<Pick> { self.others.tracks(id) }
    fn play_song(&self, artist: &str, title: &str) -> bool { self.others.play_song(artist, title) }
    // The lists of the user are in the browser, where they have their session.
    fn web(&self, page: &str) -> Option<String> { self.others.web(page) }
    fn visit(&self, address: &str) -> bool { self.others.visit(address) }
    fn watch(&self, heard: Announce) -> Option<Watch> { self.others.watch(heard) }
}

#[cfg(test)]
mod tests {
    use super::{*, super::Silent};
    use std::sync::Mutex;
    /// A page that plays what it is taken to, unless it is told that nothing sounds.
    #[derive(Default)]
    struct Paper { at: Mutex<String>, playing: Mutex<bool> }
    impl Page for Paper {
        fn on(&self) -> bool { !self.at.lock().unwrap().is_empty() }
        fn ask(&self, script: &str) -> Option<(String, String)> {
            let mut playing = self.playing.lock().unwrap();
            let said = if script == SOUNDS { if *playing { "yes" } else { "no" }.into() }
                else if script == WebPlayer::QUIET { if std::mem::take(&mut *playing) { "yes" } else { "no" }.into() }
                else { format!(r#"{{"title":"Glue","byline":"Bicep • Bicep • 2017","art":"","time":1,"length":269,"barTime":1,"barLength":269,"playing":{playing},"volume":80,"like":"","repeat":"NONE"}}"#) };
            Some((self.at.lock().unwrap().clone(), said))
        }
        fn go(&self, url: &str) -> bool { *self.at.lock().unwrap() = url.into(); *self.playing.lock().unwrap() = true; true }
    }
    #[test]
    fn a_song_plays_with_no_other_player() {
        let home = Home { others: Silent, page: Some(Arc::new(Paper::default())) };
        assert!(home.own() && home.tab() && home.wake(WebPlayer::NAME) && !home.open(WebPlayer::NAME));
        assert!(home.play(&Way::Web(format!("{}watch?v=u7kaOntQTFw", WebPlayer::HOME))));
        let song = home.read(WebPlayer::NAME, Control::Status).unwrap().unwrap();
        assert_eq!((song.title.as_str(), song.playing, song.media_id.as_str()), ("Glue", true, "u7kaOntQTFw"));
        assert!(home.open(WebPlayer::NAME) && home.quiet(WebPlayer::NAME) && !home.quiet(WebPlayer::NAME));
        // Nothing of it reaches the players it does not stand for.
        assert!(!home.open("Spotify") && !home.play(&Way::Spotify("spotify:track:1".into())) && home.read("Music", Control::Status).unwrap().is_none());
    }
}
