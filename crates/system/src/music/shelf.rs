use super::{Open, Players, SpotifyAccount, WebPlayer, open, pasted};
use crate::{net::Net, prefs::Prefs, words::rule};

/// How a list is played.
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    Spotify(String), Apple(String), Web(String), Bar(String),
    /// A record of Apple's catalogue, by its number. Nobody plays it whole: its songs go one after another.
    Shop(i64),
}
impl Way {
    /// A song on its own, that has nothing to open.
    pub fn single(&self) -> bool { match self { Self::Spotify(uri) => uri.starts_with("spotify:track:"), Self::Web(url) => super::tube::list_of(url).is_none(), _ => false } }
}

/// A list to play, from any of the three services.
#[derive(Clone, Debug, PartialEq)]
pub struct Mix { pub app: String, pub name: String, pub detail: String, pub art: Option<String>, pub way: Way }

impl Mix {
    pub fn new(app: &str, name: &str, detail: &str, way: Way) -> Self { Self { app: app.into(), name: name.into(), detail: detail.into(), art: None, way } }
    pub fn id(&self) -> String { format!("{}\u{1F}{}\u{1F}{:?}", self.app, self.name, self.way) }
}

/// What Spotify is told to play goes inside a script, so it has to look like one of its addresses.
pub fn safe(uri: &str) -> bool { rule!(r"^spotify:[A-Za-z0-9:._%-]{3,160}$").is_match(uri) }
pub fn hex(id: &str) -> bool { rule!(r"^[0-9A-Fa-f]{8,20}$").is_match(id) }
pub fn songs(count: Option<u32>) -> String { count.map(|n| if n == 1 { tf!("{n} canción", n = n) } else { tf!("{n} canciones", n = n) }).unwrap_or_default() }

/// The lists of the user and what the services recommend: those of Apple Music from its app, those of Spotify from their account
/// and those of YouTube Music from their tab. It takes seconds. Closed apps are not asked, because that would open them.
pub fn lists(players: &dyn Players, account: &SpotifyAccount, prefs: &Prefs, tabs: bool) -> (Vec<Mix>, Vec<Mix>, String) {
    let (mut mine, mut most, mut problem) = (vec![], vec![], String::new());
    if players.installed("Spotify") {
        // The liked songs need no account: Spotify keeps its name in its own settings.
        if let Some(user) = spotify_user() { mine.push(Mix::new("Spotify", t!("Tus me gusta"), t!("Canciones favoritas"), Way::Spotify(format!("spotify:user:{user}:collection")))) }
        mine.extend(pasted::mixes(prefs));
        if account.connected() {
            match account.lists().and_then(|lists| Ok((lists, account.most()?))) {
                Ok((lists, tracks)) => {
                    mine.extend(lists.into_iter().map(|l| Mix { art: l.art(), ..Mix::new("Spotify", &l.name, &songs(l.total()), Way::Spotify(l.uri.clone())) }));
                    most.extend(tracks.into_iter().map(|t| Mix { art: t.art(), ..Mix::new("Spotify", &t.name, &t.who(), Way::Spotify(t.uri.clone())) }));
                }
                Err(why) => problem = why,
            }
        }
    }
    mine.extend(players.lists());
    let mut home = vec![];
    if tabs && let Some((bar, page)) = players.web(WebPlayer::LISTS).map(|answer| WebPlayer::lists(&answer)) {
        mine.extend(bar.into_iter().map(|r| Mix::new(WebPlayer::NAME, &r.name, &r.detail, Way::Bar(r.name.clone()))));
        home.extend(page.into_iter().filter(|r| !r.name.is_empty()).filter_map(|r| {
            Some(Mix { art: WebPlayer::large(&r.art), ..Mix::new(WebPlayer::NAME, &r.name, &r.detail, Way::Web(WebPlayer::playable(&r.link)?)) })
        }));
    }
    home.extend(most);
    (mine, home, problem)
}

/// The lists of Spotify that need no account: those the user shows in their page and those the app had on screen. It asks the network.
pub fn shown(net: &dyn Net, prefs: &Prefs) -> Vec<Mix> {
    let mut all = spotify_user().map(|user| Open::person(net, &user)).unwrap_or_default();
    add(&mut all, pasted::named(prefs, net, open::lately()));
    all
}
/// Those that were not there yet.
pub fn add(all: &mut Vec<Mix>, more: Vec<Mix>) { for m in more { if !all.iter().any(|a| a.way == m.way) { all.push(m) } } }

/// Whose Spotify this is, from the settings the app keeps on this computer.
fn spotify_user() -> Option<String> {
    let home = std::env::home_dir()?;
    let file = if cfg!(windows) { std::env::var_os("APPDATA").map(std::path::PathBuf::from)?.join("Spotify/prefs") } else { home.join("Library/Application Support/Spotify/prefs") };
    user(&std::fs::read_to_string(file).ok()?)
}
fn user(prefs: &str) -> Option<String> {
    let name = prefs.lines().find_map(|l| l.strip_prefix("autologin.canonical_username="))?.trim_matches(['"', ' ']);
    (!name.is_empty() && !name.contains('"')).then(|| name.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nothing_else_goes_into_a_script() {
        assert!(safe("spotify:playlist:37i9dQZF1DX") && safe("spotify:user:ana.b:collection") && !safe("spotify:x\" & quit") && !safe("https://a"));
        assert!(hex("9F3A00B1C2D4E5F6") && !hex("9F\"") && songs(Some(1)) == "1 canción" && songs(None).is_empty());
        assert_eq!(user("a=1\nautologin.canonical_username=\"ana.b\"\n").as_deref(), Some("ana.b"));
        assert_eq!(user("autologin.canonical_username=\"\""), None);
    }
}
