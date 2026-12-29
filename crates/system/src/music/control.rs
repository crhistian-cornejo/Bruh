/// An order for whoever plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    Status, Previous, Toggle, Play, Pause, Next,
    /// Seconds from the start.
    Seek(f64),
    /// From 0 to 100.
    Volume(i32),
    /// How much more, or less.
    Louder(i32),
    Shuffle, Repeating, Favorite, Keep,
}

impl Control {
    /// Orders that open the player when it is closed.
    pub fn opens(self) -> bool { matches!(self, Self::Previous | Self::Toggle | Self::Play | Self::Next) }

    /// The AppleScript for this order, inside `tell application`. Spotify and Music name some things differently.
    pub fn script(self, app: &str) -> String {
        let spotify = app == "Spotify";
        match self {
            Self::Status => "",
            Self::Previous => "previous track",
            Self::Toggle => "playpause",
            Self::Play => "play",
            Self::Pause => "pause",
            Self::Next => "next track",
            Self::Seek(seconds) => return format!("set player position to {:.1}", seconds.max(0.0)),
            Self::Volume(level) => return format!("set sound volume to {}", level.clamp(0, 100)),
            Self::Louder(step) => return format!("set sound volume to ((sound volume) + ({step}))"),
            Self::Shuffle if spotify => "set shuffling to not shuffling",
            Self::Shuffle => "set shuffle enabled to not shuffle enabled",
            Self::Repeating if spotify => "set repeating to not repeating",
            Self::Repeating => "if song repeat is off then\nset song repeat to all\nelse\nset song repeat to off\nend if",
            // Spotify has no favourites in its dictionary; Music calls them favorited, and loved before.
            Self::Favorite | Self::Keep if spotify => "",
            Self::Favorite => "try\nset favorited of current track to not (favorited of current track)\non error\nset loved of current track to not (loved of current track)\nend try",
            Self::Keep => "try\nset favorited of current track to true\non error\nset loved of current track to true\nend try",
        }.into()
    }

    /// The key of a keyboard for this order: 16 play, 17 next, 18 previous.
    pub fn key(self) -> Option<i64> {
        match self { Self::Toggle | Self::Play | Self::Pause => Some(16), Self::Next => Some(17), Self::Previous => Some(18), _ => None }
    }
}

#[cfg(test)]
mod tests {
    use super::Control::{self, *};
    #[test]
    fn in_the_words_of_each_player() {
        assert_eq!(Seek(83.27).script("Spotify"), "set player position to 83.3");
        assert_eq!(Seek(-4.0).script("Music"), "set player position to 0.0");
        assert_eq!(Volume(140).script("Music"), "set sound volume to 100");
        assert!(Louder(-10).script("Spotify").contains("(-10)"));
        assert!(Shuffle.script("Spotify").contains("shuffling") && Shuffle.script("Music").contains("shuffle enabled"));
        assert!(Repeating.script("Music").contains("song repeat") && Favorite.script("Spotify").is_empty() && Keep.script("Music").contains("favorited"));
        assert!(Toggle.opens() && !Pause.opens() && !Seek(1.0).opens());
        assert_eq!([Toggle, Next, Seek(1.0)].map(Control::key), [Some(16), Some(17), None]);
    }
}
