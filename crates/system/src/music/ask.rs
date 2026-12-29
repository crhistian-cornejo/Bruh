use super::{Heard, OtherPlayer, Pick, Song, Summary};
use crate::words::{question, rule};

/// Questions about the music that Bruh answers himself, from what the players say and the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicAsk { Playing, Keep, Recommend, Today }

pub fn duration(minutes: u32) -> String { if minutes < 60 { format!("{minutes} min") } else { format!("{} h {:02}", minutes / 60, minutes % 60) } }

impl MusicAsk {
    pub fn parse(text: &str) -> Option<Self> {
        let line = question(text);
        match line.as_str() {
            "que suena" | "que esta sonando" | "que cancion es esta" | "que cancion suena" | "que cancion es" | "que estoy escuchando" | "como se llama esta cancion"
            | "que es lo que suena" | "quien canta esto" | "que suena ahora" => Some(Self::Playing),
            "guarda esta cancion" | "guardame esta cancion" | "me gusta esta cancion" | "me encanta esta cancion" | "guarda la cancion" | "marca esta cancion como favorita"
            | "anade esta cancion a favoritas" | "guarda esto" => Some(Self::Keep),
            "que escucho" | "que escucho ahora" | "que puedo escuchar" | "que musica escucho" => Some(Self::Recommend),
            "que he escuchado hoy" | "que escuche hoy" | "cuanto he escuchado hoy" | "cuanta musica he escuchado hoy" | "resumen de musica" | "mi resumen musical" | "resumen musical" => Some(Self::Today),
            _ => rule!(r"^(recomiendame|sugiereme|recomienda me|que me recomiendas)( (algo de|una|unas|alguna|algunas|tres|mas))? (musica|cancion|canciones|temas)( parecida| parecidas| parecido| similar| similares)?$")
                .is_match(&line).then_some(Self::Recommend),
        }
    }

    /// The sentence for what plays, from the player that was asked or the one that announced it.
    pub fn now_playing(song: Option<&Song>, heard: Option<&Heard>, elsewhere: Option<&OtherPlayer>) -> String {
        let name = |app: &str| if app == "Music" { "Apple Music".to_string() } else { app.to_string() };
        let state = |playing: bool| if playing { t!("Suena") } else { t!("Está en pausa") };
        if let Some(song) = song.filter(|s| !s.title.is_empty()) {
            let (state, app) = (state(song.playing), name(&song.app));
            return if song.artist.is_empty() { tf!("{state} «{title}», en {app}.", state = state, title = song.title, app = app) }
                else { tf!("{state} «{title}» de {artist}, en {app}.", state = state, title = song.title, artist = song.artist, app = app) };
        }
        if let Some(heard) = heard { return tf!("{state} «{title}» de {artist}, en {app}.", state = state(heard.playing), title = heard.title, artist = heard.artist, app = name(&heard.app)) }
        let Some(other) = elsewhere else { return t!("No suena nada en Spotify, Apple Music ni YouTube Music.").into() };
        match &other.title {
            Some(title) => match &other.artist {
                Some(artist) => tf!("{state} «{title}» de {artist}, en {app}.", state = state(true), title = title, artist = artist, app = other.app),
                None => tf!("{state} «{title}», en {app}.", state = state(true), title = title, app = other.app),
            },
            None => tf!("Suena algo en {}, pero no sé qué es.", other.app),
        }
    }
    pub fn today(summary: &Summary) -> String {
        if summary.plays == 0 { return t!("Hoy aún no has escuchado nada en Spotify, Apple Music ni YouTube Music.").into() }
        let time = duration(summary.minutes);
        let mut text = if summary.songs == 1 { tf!("Hoy llevas {time} de música, {n} canción", time = time, n = summary.songs) }
            else { tf!("Hoy llevas {time} de música, {n} canciones", time = time, n = summary.songs) };
        if let Some(top) = summary.artists.first() { text += &tf!(", sobre todo de {name}", name = top.name) }
        if let Some(bpm) = summary.bpm { text += &tf!(", a unos {bpm} BPM de media", bpm = bpm) }
        text + if bruh_lang::now() == bruh_lang::Lang::Zh { "。" } else { "." }
    }
    pub fn picks(picks: &[Pick]) -> String {
        if picks.is_empty() { return t!("No se me ocurre nada ahora. Pon algo y vuelve a pedírmelo.").into() }
        t!("Prueba con:\n").to_string() + &picks.iter().map(|p| tf!("• «{title}» de {artist}. {reason}", title = p.title, artist = p.artist, reason = p.reason)).collect::<Vec<_>>().join("\n")
    }
}

/// A scene for an image of the song that plays, for Flow. Only the title, the artist, the album and the tempo: never the lyrics.
pub fn scene(song: &Song, bpm: Option<u32>) -> String {
    let mood = match bpm.unwrap_or(0) {
        1..90 => "calmado, nocturno y envolvente",
        90..120 => "cálido, con groove y luz de atardecer",
        120..140 => "eléctrico, bailable y lleno de neón",
        140.. => "intenso, frenético y explosivo",
        _ => "evocador y cinematográfico",
    };
    let album = if song.album.is_empty() || song.album == song.title { String::new() } else { format!(", del álbum «{}»", song.album) };
    format!("Una ilustración que capte la sensación de la canción «{}» de {}{album}: ambiente {mood}. Composición cuadrada como una portada, sin texto ni letras, sin caras reconocibles.", song.title, song.artist)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn questions() {
        let ask = MusicAsk::parse;
        assert_eq!([ask("Bruh, ¿qué suena?"), ask("guarda esta canción"), ask("¿Qué he escuchado hoy?")], [Some(MusicAsk::Playing), Some(MusicAsk::Keep), Some(MusicAsk::Today)]);
        assert_eq!([ask("recomiéndame música parecida"), ask("recomiéndame tres canciones"), ask("recomiéndame un libro"), ask("qué suena en el bar de abajo")], [Some(MusicAsk::Recommend), Some(MusicAsk::Recommend), None, None]);
        let song = Song { app: "Spotify".into(), title: "Glue".into(), artist: "Bicep".into(), album: "Bicep".into(), duration: 269.0, playing: true, ..Song::default() };
        assert_eq!(MusicAsk::now_playing(Some(&song), None, None), "Suena «Glue» de Bicep, en Spotify.");
        let heard = Heard { app: "Music".into(), title: "Teardrop".into(), artist: "Massive Attack".into(), ..Heard::default() };
        assert_eq!(MusicAsk::now_playing(None, Some(&heard), None), "Está en pausa «Teardrop» de Massive Attack, en Apple Music.");
        let other = OtherPlayer { app: "Arc".into(), ..OtherPlayer::default() };
        assert_eq!(MusicAsk::now_playing(None, None, Some(&other)), "Suena algo en Arc, pero no sé qué es.");
        assert!(MusicAsk::now_playing(None, None, None).starts_with("No suena nada"));
        assert!(MusicAsk::today(&Summary::default()).starts_with("Hoy aún no") && MusicAsk::picks(&[]).starts_with("No se me ocurre"));
        let scene = scene(&song, Some(124));
        assert!(scene.contains("«Glue» de Bicep") && scene.contains("neón") && scene.contains("sin texto"));
        assert_eq!((duration(48), duration(65)), ("48 min".into(), "1 h 05".into()));
    }
}
