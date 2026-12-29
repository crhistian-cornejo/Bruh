use std::collections::HashMap;

use crate::{prefs::Prefs, words::{first, length, shuffle}};

/// How many ways of dancing there are.
pub const STYLES: usize = 24;

/// The styles in a bag, so all of them come out before one is repeated.
#[derive(Clone, Default)]
pub struct DanceSet { bag: Vec<usize>, pub style: usize }

impl DanceSet {
    pub fn advance(&mut self) {
        if self.bag.is_empty() {
            self.bag = (0..STYLES).collect();
            shuffle(&mut self.bag);
            if self.bag.last() == Some(&self.style) { self.bag.swap(0, STYLES - 1) }
        }
        self.style = self.bag.pop().unwrap_or(0);
    }
}

/// Decides when the session open in Ableton leads the dance.
#[derive(Clone)]
pub struct Studio { heard_at: f64 }
impl Default for Studio { fn default() -> Self { Self { heard_at: f64::NEG_INFINITY } } }
impl Studio {
    pub const NAME: &str = "Ableton Live";
    /// A song playing in Spotify or Music goes first. Short silences in the session do not let go.
    pub fn leads(&mut self, level: f32, song: bool, at: f64) -> bool {
        if level > 0.005 { self.heard_at = at }
        !song && at - self.heard_at < 2.0
    }
}

/// Offers to dance when a song starts and the dance is off. It only reads what the players announce: no audio, no permissions.
#[derive(Clone)]
pub struct DanceOffer { pub store: Prefs }

impl DanceOffer {
    pub fn wanted(&self) -> bool { self.store.on("danceOffer", true) }
    pub fn want(&self, on: bool) { self.store.set("danceOffer", on) }
    /// The title of the song that plays, or nothing when it is paused or is something else, like a podcast or an ad.
    pub fn song(info: &HashMap<String, String>) -> Option<String> {
        let field = |name: &str| info.get(name).filter(|v| !v.is_empty());
        if field("Player State")? != "Playing" { return None }
        let name = field("Name")?;
        field("Artist")?;
        crate::music::is_song(info.get("Track ID").map(String::as_str).unwrap_or("")).then(|| name.clone())
    }
    pub fn text(song: &str) -> String {
        tf!("Suena «{}», pero tengo el baile apagado.", if length(song) > 40 { first(song, 39) + "…" } else { song.into() })
    }
    pub fn due(&self, now: f64) -> bool { self.wanted() && now >= self.store.number("danceOfferAfter", 0.0) }
    /// Once a day at most. Whoever closes it is left alone for a week.
    pub fn rest(&self, refused: bool, now: f64) { self.store.set("danceOfferAfter", now + 86_400.0 * if refused { 7.0 } else { 1.0 }) }
    pub fn clear(&self) { self.store.forget("danceOfferAfter") }
}
