//! «Pon mi segunda canción favorita»: the liked songs of Spotify, played from that number on (`Desk.spotify`, «liked»).
//! They are played by the account's name, which Spotify keeps in its settings on this Mac. It stays on the Mac.
use crate::Done;

/// `autologin.canonical_username="name"` in Spotify's settings.
fn user(prefs: &str) -> Option<&str> {
    let name = prefs.lines().find_map(|l| l.strip_prefix("autologin.canonical_username="))?.trim_matches(['"', ' ']);
    (!name.is_empty() && !name.contains('"')).then_some(name)
}

/// Says what plays. It takes seconds: never on the thread that draws.
pub fn liked(position: usize) -> Done<String> {
    let position = position.clamp(1, 200);
    if cfg!(windows) { return Err(t!("En Windows no se le puede pedir a Spotify una favorita por su número.").into()) }
    let file = std::env::home_dir().map(|h| h.join("Library/Application Support/Spotify/prefs"));
    if let Some(user) = file.and_then(|f| std::fs::read_to_string(f).ok()).as_deref().and_then(user) {
        let body = "on run argv\ntell application \"Spotify\"\nset shuffling to false\nplay track \"spotify:user:\" & (item 2 of argv) & \":collection\"\ndelay 1.2\nrepeat (item 1 of argv as integer) - 1 times\nnext track\ndelay 0.3\nend repeat\nif player state is stopped then return \"\"\nreturn name of current track & \", de \" & artist of current track\nend tell\nend run";
        let (good, said) = crate::process::run("/usr/bin/osascript", &["-e", body, &position.to_string(), user], 90.0);
        let said = said.trim();
        if good && !said.is_empty() { return Ok(tf!("Suena tu canción favorita número {position}: {said}.", position = position, said = said)) }
    }
    super::players().visit("spotify:collection:tracks");
    Err(tf!("Abrí tus canciones favoritas, pero Spotify no dejó pulsar la número {position}.", position = position))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_name_of_the_account() {
        assert_eq!(super::user("a=1\nautologin.canonical_username=\"ana\"\nb=2"), Some("ana"));
        assert_eq!((super::user("x=1"), super::user("autologin.canonical_username=\"\"")), (None, None));
    }
}
