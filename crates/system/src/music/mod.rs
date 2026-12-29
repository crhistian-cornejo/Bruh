//! Everything about the music that is not drawn: what plays, the orders, the lyrics, the history, what to listen to next and the dance.
mod ask;
mod control;
mod cover;
mod inherit;
mod liked;
mod listening;
mod lyrics;
mod open;
mod other;
mod own;
pub mod pasted;
mod picks;
mod playable;
mod player;
mod room;
mod session;
mod shelf;
mod shop;
mod song;
mod spotify;
mod stand;
mod tube;
mod wardrobe;
mod web;

pub use ask::{MusicAsk, duration, scene};
pub use control::Control;
pub use inherit::bring;
pub use liked::liked;
pub use cover::{Pair, Tone, tones};
pub use listening::{Entry, Heard, Listening, ListeningLog, Pick, Play, Summary};
pub use lyrics::{Cue, LyricCache, LyricOffsets, LyricRecord, Lyrics, Outcome};
pub use open::{Listing, Near, Open, Page as ArtistPage};
pub use own::{Page as OwnPage, keep as keep_page};
pub use other::{MUSIC_SITES, OtherPlayer, PLAYERS, tab_song};
pub use picks::{Idea, checked, find as find_song, large, matches, picks, wishes};
pub use playable::{Found, Playable, Service, Sleeve, SleeveRow, finder};
pub use player::{Announce, Blocked, Players, Silent, Watch, players};
pub use room::{ByteLru, Choice, Choices, CoverCache, Minds, Music, NoMinds, News, Parts, Queue, Refusal, Sheet, View, wait_between};
pub use shelf::{Mix, Way, hex as apple_list, lists, safe as spotify_safe, songs};
pub use session::{ALIKE, Artist, Dj, ERA, NoDj, RADIO, Record, Session, Step, lead};
pub use song::{Song, cover_of};
pub use spotify::SpotifyAccount;
pub use web::{Row as WebRow, Tab, WebPlayer};

/// Podcasts, ads and episodes are not songs. An address that is not Spotify's says nothing against it.
pub(crate) fn is_song(id: &str) -> bool { !id.starts_with("spotify:") || id.starts_with("spotify:track:") || id.starts_with("spotify:local:") }
