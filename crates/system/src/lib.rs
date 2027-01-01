//! What the computer gives Bruh, without anything drawn: the music it plays, the sounds of the interface, notices, keys, power,
//! the things of every day and when he may look at the screen. The same calls work on the Mac and on Windows.
//!
//! | Module | What it does | Where it starts |
//! |---|---|---|
//! | [`music`] | what plays, its cover and lyrics, orders, lists, history and recommendations | [`music::Music`] |
//! | [`capture`] | the sound of a player or of the whole computer, measured and thrown away | [`capture::ear`] |
//! | [`rhythm`] | beat, tempo, drops and voice in that sound | [`rhythm::Bands`] |
//! | [`chime`] | the sounds of the interface and the timbre of each agent | [`chime::Chimes`] |
//! | [`notify`], [`login`], [`awake`], [`secrets`] | notices, opening with the computer, staying awake and keys | their own functions |
//! | [`logins`] | the passwords of the browser, and which an agent may sign in with | [`logins::Logins`] |
//! | [`courier`] | the words of an automation, to Messages | [`courier::Courier`] |
//! | [`shell`] | the user's own shell on a terminal of its own | [`shell::Shell`] |
//! | `simulator` | the simulator of the user's Xcode, on a Mac | `simulator::Link` |
//! | [`companion`] | when he looks at the window in front and what he says of it | [`companion::Companion`] |
//! | `places` | places and pictures of maps from MapKit, on a Mac | `places::search` |
//! | `here` | where the Mac is, with the user's leave | `here::now` |
//! | [`harness`] | the newest version of each client and putting it in place | [`harness::look`] |
//! | [`usage`] | what is left of each subscription and what was spent | [`usage::Usage`] |
//! | [`perplexity`] | the user's own Perplexity: its sign-in, its credits and its errands | [`perplexity::Account`] |
//! | [`instabox`] | the computer in the cloud of the user: its key, its plan and its commands | [`instabox::Account`] |
//! | [`owner`] | the name and the picture of the account of the user | [`owner::Owner::read`] |
//! | `stir` | when a file is written, said at once, on a Mac | `stir::Eye` |
//! | [`waline`] | Bruh's own line to WhatsApp, without its app | [`waline::open`] |
//! | [`daily`], [`images`] | calendar, timers, notes, messages and free photos | [`daily::Daily`], [`images::fetch`] |
//!
//! Three rules hold everywhere. What waits runs in its own thread, and the objects with a `poll` live in the one that draws. The system,
//! the network and the models are behind traits, so a test never plays, sends nor captures anything. And errors are Spanish sentences, ready to show.
//!
//! ```no_run
//! use std::sync::Arc;
//! use bruh_system::{capture, music::*, net::Internet, prefs::Prefs, secrets, words};
//!
//! let (prefs, net) = (Prefs::at("ajustes.json"), Arc::new(Internet::default()));
//! let mut music = Music::new(Parts {
//!     players: players(), ear: capture::ear(), net: net.clone(), minds: Arc::new(NoMinds), dj: Arc::new(NoDj),
//!     account: SpotifyAccount::new(net, secrets::vault(), prefs.clone()),
//!     prefs, folder: "datos".into(), country: bruh_system::country(), wake: Arc::new(|| {}),
//! });
//! music.listen();
//! music.start();
//! for news in music.poll() { println!("{news:?}") }
//! let rhythm = music.frame();
//! # let _ = (rhythm, words::now());
//! ```
#[macro_use]
extern crate bruh_lang;
#[cfg(not(any(target_os = "macos", windows)))]
compile_error!("bruh_system is made for macOS and Windows.");

pub mod awake;
pub mod waline;
pub mod extra;
pub mod capture;
pub mod ccusage;
pub mod chime;
pub mod companion;
pub mod courier;
pub mod daily;
pub mod film;
pub mod harness;
pub mod images;
pub mod instabox;
pub mod login;
pub mod logins;
pub mod music;
pub mod net;
pub mod social;
pub mod webs;
pub mod tools;
pub mod notify;
pub mod owner;
pub mod perplexity;
#[cfg(target_os = "macos")]
pub mod places;
#[cfg(target_os = "macos")]
pub mod here;
pub mod prefs;
pub mod rhythm;
pub mod secrets;
pub mod shell;
pub mod android;
#[cfg(target_os = "macos")]
pub mod simulator;
pub mod usage;
pub mod whatsapp;
#[cfg(target_os = "macos")]
pub mod stir;
pub mod words;

#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
mod os;
#[cfg(windows)]
#[path = "win/mod.rs"]
mod os;
mod process;
#[cfg(target_os = "macos")]
pub use os::daily::{Contacts, ask_contacts, ask_contacts_then, contacts, contacts_allowed};
#[cfg(target_os = "macos")]
pub use os::notify::ring;

/// What went well, or a sentence in Spanish for the user.
pub type Done<T> = Result<T, String>;

/// How this computer is called in a sentence.
pub const HERE: &str = if cfg!(windows) { mark!("el PC") } else { mark!("el Mac") };

/// The music of the Mac app written in Swift, brought once to `folder`: its choices and what was heard. Nothing of it is touched.
/// A home of a test is not the user's, and there nothing is read.
pub fn inherit_music(prefs: &prefs::Prefs, folder: &std::path::Path) {
    #[cfg(target_os = "macos")]
    if std::env::var_os("BRUH_NATIVE_HOME").is_none() && let Some(home) = std::env::var_os("HOME") {
        music::bring(prefs, folder, &std::path::Path::new(&home).join("Library/Application Support/pe.corx.Bruh"), os::swift);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (prefs, folder);
}

/// The country of this computer in two letters, for the shops of music.
pub fn country() -> String { os::region().unwrap_or_else(|| "US".into()) }
