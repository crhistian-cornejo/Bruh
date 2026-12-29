use std::{collections::HashMap, sync::Arc};

use super::{Control, Mix, OtherPlayer, Pick, Song, Way};

/// The system did not let Bruh ask that app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blocked;

/// What a player says when it starts, stops or changes of song, with the names Spotify and Apple Music use: `Name`, `Artist`,
/// `Album`, `Player State`, `Track ID` and `Duration` in milliseconds.
pub type Announce = Arc<dyn Fn(&str, HashMap<String, String>) + Send + Sync>;
/// The announcements stop when it is dropped.
pub struct Watch(#[allow(dead_code)] pub(crate) Box<dyn std::any::Any + Send>);

/// Whoever plays: «Spotify», «Music» and «YouTube Music». Everything here may take seconds, so it is called away from the thread
/// that draws, and always from the same one.
pub trait Players: Send + Sync {
    fn open(&self, app: &str) -> bool;
    fn installed(&self, app: &str) -> bool;
    /// Opens the player. False when there is none.
    fn launch(&self, app: &str) -> bool;
    /// What plays, after an order if there is one.
    fn read(&self, app: &str, command: Control) -> Result<Option<Song>, Blocked>;
    /// The cover and the lyrics that the player itself keeps.
    fn assets(&self, song: &Song) -> (Option<Vec<u8>>, String);
    /// The app that sounds now, when it is not one of the three.
    fn sounding(&self) -> Option<OtherPlayer>;
    /// The same with its song. With `tabs`, a browser may be asked for the title of the one that has music.
    fn elsewhere(&self, tabs: bool) -> Option<OtherPlayer>;
    /// The lists of Apple Music.
    fn lists(&self) -> Vec<Mix>;
    fn list_cover(&self, id: &str) -> Option<Vec<u8>>;
    fn play(&self, way: &Way) -> bool;
    /// Plays one song of a list, so that the ones after it follow. `uri` is the song for Spotify, or the video for YouTube Music, and
    /// `at` its place, counted from one. False where that cannot be asked for.
    fn play_at(&self, _way: &Way, _uri: Option<&str>, _at: usize) -> bool { false }
    /// Leaves the player ready to be told what to play, without putting it in front of anything. False when there is none.
    fn wake(&self, app: &str) -> bool { self.installed(app) }
    /// Stops that player only if it sounds, and says whether it did: two never play at once.
    fn quiet(&self, _app: &str) -> bool { false }
    /// Whether YouTube Music is open in a tab, so that nobody has to open one.
    fn tab(&self) -> bool { false }
    /// Whether Bruh has a page of his own to play in, and whether something was put on in it.
    fn own(&self) -> bool { false }
    fn begun(&self) -> bool { false }
    /// The volume, without asking what plays: it follows a finger.
    fn loud(&self, app: &str, level: i32) { let _ = self.read(app, Control::Volume(level)); }
    /// The songs of a list of Apple Music.
    fn tracks(&self, _id: &str) -> Vec<Pick> { vec![] }
    /// Plays a song of the user's own library in Apple Music. False when it is not there.
    fn play_song(&self, _artist: &str, _title: &str) -> bool { false }
    /// Runs something in the tab of YouTube Music and gives its answer.
    fn web(&self, page: &str) -> Option<String>;
    /// Opens an address in its app or in the browser. False when nobody takes it.
    fn visit(&self, address: &str) -> bool;
    fn watch(&self, heard: Announce) -> Option<Watch>;
}

/// The players of this computer.
pub fn players() -> Arc<dyn Players> { Arc::new(super::own::Home { others: crate::os::players::Real, page: None }) }

/// Nobody plays anything.
pub struct Silent;
impl Players for Silent {
    fn open(&self, _: &str) -> bool { false }
    fn installed(&self, _: &str) -> bool { false }
    fn launch(&self, _: &str) -> bool { false }
    fn read(&self, _: &str, _: Control) -> Result<Option<Song>, Blocked> { Ok(None) }
    fn assets(&self, _: &Song) -> (Option<Vec<u8>>, String) { Default::default() }
    fn sounding(&self) -> Option<OtherPlayer> { None }
    fn elsewhere(&self, _: bool) -> Option<OtherPlayer> { None }
    fn lists(&self) -> Vec<Mix> { vec![] }
    fn list_cover(&self, _: &str) -> Option<Vec<u8>> { None }
    fn play(&self, _: &Way) -> bool { false }
    fn web(&self, _: &str) -> Option<String> { None }
    fn visit(&self, _: &str) -> bool { false }
    fn watch(&self, _: Announce) -> Option<Watch> { None }
}
