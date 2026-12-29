//! Lists the user brings by pasting their link. Spotify gives the name and the cover of any public one to whoever asks, without
//! an account, a key or an app of its panel.
use serde::{Deserialize, Serialize};
use super::{Mix, Way, spotify_safe};
use crate::{Done, net::{Ask, Net}, prefs::Prefs, words::rule};

const KEY: &str = "musicLists";
const SEEN: &str = "musicListsSeen";
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pasted { pub uri: String, pub name: String, #[serde(default)] pub art: Option<String> }
#[derive(Deserialize)]
struct Card { title: String, #[serde(default)] thumbnail_url: Option<String> }

/// `spotify:playlist:…` out of a link of the web, or of one already so.
pub fn uri(text: &str) -> Option<String> {
    let found = rule!(r"(?:^|open\.spotify\.com/(?:intl-[a-z]+/)?|spotify:)(playlist|album|artist|track)[/:]([A-Za-z0-9]{10,40})").captures(text.trim())?;
    Some(format!("spotify:{}:{}", &found[1], &found[2])).filter(|uri| spotify_safe(uri))
}
pub fn all(prefs: &Prefs) -> Vec<Pasted> { prefs.get(KEY).unwrap_or_default() }
pub fn mixes(prefs: &Prefs) -> Vec<Mix> { all(prefs).into_iter().map(|p| Mix { art: p.art, ..Mix::new("Spotify", &p.name, "", Way::Spotify(p.uri)) }).collect() }
pub fn drop(prefs: &Prefs, uri: &str) { let mut rows = all(prefs); rows.retain(|p| p.uri != uri); prefs.set(KEY, rows) }
/// Its name and its cover, for whoever asks. `None` when it is private or is no more.
fn card(net: &dyn Net, uri: String) -> Done<Option<Pasted>> {
    let link = format!("https://open.spotify.com/{}", uri["spotify:".len()..].replace(':', "/"));
    let reply = net.ask(Ask::get(format!("https://open.spotify.com/oembed?url={link}"), 10.0))?;
    let card: Option<Card> = (reply.status == 200).then(|| serde_json::from_slice(&reply.body).ok()).flatten();
    Ok(card.map(|c| Pasted { uri, name: c.title, art: c.thumbnail_url.filter(|a| a.starts_with("https://")) }))
}
/// Lists of which only the address is known. The name of each is asked once and kept.
pub fn named(prefs: &Prefs, net: &dyn Net, uris: Vec<String>) -> Vec<Mix> {
    let mut known: Vec<Pasted> = prefs.get(SEEN).unwrap_or_default();
    known.retain(|p| uris.contains(&p.uri));
    for uri in &uris { if !known.iter().any(|p| p.uri == *uri) && let Ok(Some(one)) = card(net, uri.clone()) { known.push(one) } }
    prefs.set(SEEN, &known);
    uris.iter().filter_map(|u| known.iter().find(|p| p.uri == *u)).map(|p| Mix { art: p.art.clone(), ..Mix::new("Spotify", &p.name, t!("En tu Spotify"), Way::Spotify(p.uri.clone())) }).collect()
}
/// Slow: it asks the network.
pub fn add(prefs: &Prefs, net: &dyn Net, text: &str) -> Done<()> {
    let uri = uri(text).ok_or(t!("Pega el enlace de una playlist de Spotify."))?;
    let one = card(net, uri)?.ok_or(t!("Esa playlist es privada o ya no existe."))?;
    let mut rows = all(prefs);
    rows.retain(|p| p.uri != one.uri);
    rows.insert(0, one);
    prefs.set(KEY, rows);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_link_of_a_list() {
        let id = "37i9dQZF1DXcBWIGoYBM5M";
        for text in [format!("https://open.spotify.com/playlist/{id}?si=abc"), format!("https://open.spotify.com/intl-es/playlist/{id}"), format!(" spotify:playlist:{id} ")] {
            assert_eq!(uri(&text), Some(format!("spotify:playlist:{id}")), "{text}");
        }
        assert!(uri("https://example.com/playlist").is_none() && uri("hola").is_none() && uri("spotify:playlist:x\" & quit").is_none());
    }
}
