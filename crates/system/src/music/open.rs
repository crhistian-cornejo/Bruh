//! What Spotify shows to anybody in the pages of its web: who sings, their picture, their songs, who is like them and the lists a
//! person made public. Without an account, a key or an app of its panel, so there is nothing for the user to set up.
use super::{Mix, Pick, Record, Sleeve, Song, Way, matches, spotify_safe};
use crate::{net::{Ask, Net}, words::{address, fold, rule}};
use base64::Engine as _;
use serde_json::Value;
use std::{collections::HashMap, sync::{Arc, Mutex}};

const WAIT: f64 = 9.0;
/// Someone like whoever plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Near { pub name: String, pub photo: Option<String> }
/// The page of an artist.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page { pub uri: String, pub releases: Vec<Record>, pub name: String, pub photo: Option<String>, pub listeners: Option<u64>, pub songs: Vec<Pick>, pub alike: Vec<Near>, pub lists: Vec<Mix> }
/// What is known of a song by its page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track { pub artist: String, pub id: String, pub year: String }

/// Remembers what it read while the app is open: a page is asked for once.
#[derive(Default)]
pub struct Open { ids: Mutex<HashMap<String, Option<String>>>, pages: Mutex<HashMap<String, Arc<Page>>>, songs: Mutex<HashMap<String, Arc<Listing>>> }

fn text(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }
fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], Vec::as_slice) }
/// The largest of the sizes there are. One that does not say its size is the only one.
fn picture(sources: &Value) -> Option<String> {
    let best = list(sources).iter().max_by_key(|s| s["width"].as_u64().or_else(|| s["maxWidth"].as_u64()).unwrap_or(0))?;
    Sleeve::picture(best["url"].as_str()?)
}
fn id_of(uri: &str) -> Option<String> { rule!(r"^spotify:[a-z]+:([A-Za-z0-9]{10,40})$").captures(uri).map(|c| c[1].to_string()) }
fn mix(v: &Value) -> Option<Mix> {
    let (uri, name) = (text(&v["uri"]), text(&v["name"]));
    (spotify_safe(&uri) && !name.is_empty()).then(|| Mix { art: picture(&v["images"]["items"][0]["sources"]), ..Mix::new("Spotify", &name, "", Way::Spotify(uri)) })
}
/// What the page was drawn from: it goes in the page itself, in base 64.
fn state(net: &dyn Net, kind: &str, id: &str) -> Option<Value> {
    let page = net.ask(Ask::get(format!("https://open.spotify.com/{kind}/{}", crate::words::quoted(id)), WAIT).head("User-Agent", "Mozilla/5.0")).ok().filter(|r| r.status == 200)?.text();
    let from = page.find("id=\"initialState\"")?;
    let from = from + page[from..].find('>')? + 1;
    let coded = &page[from..from + page[from..].find('<')?];
    let all: Value = serde_json::from_slice(&base64::engine::general_purpose::STANDARD.decode(coded.trim()).ok()?).ok()?;
    all["entities"]["items"].as_object()?.values().next().cloned()
}
/// A list or a record opened: its songs, with the address each one is played by.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listing { pub name: String, pub detail: String, pub art: Option<String>, pub songs: Vec<Pick> }
fn inside(net: &dyn Net, uri: &str) -> Option<Listing> {
    let place = uri.strip_prefix("spotify:")?.replace(':', "/");
    let page = net.ask(Ask::get(format!("https://open.spotify.com/embed/{place}"), WAIT).head("User-Agent", "Mozilla/5.0")).ok().filter(|r| r.status == 200)?.text();
    let from = page.find("id=\"__NEXT_DATA__\"")?;
    let from = from + page[from..].find('>')? + 1;
    let all: Value = serde_json::from_str(&page[from..from + page[from..].find("</script>")?]).ok()?;
    let one = &all["props"]["pageProps"]["state"]["data"]["entity"];
    let art = picture(&one["visualIdentity"]["image"]).or_else(|| picture(&one["coverArt"]["sources"]));
    // Those of a record have its cover; those of a list, each one its own, that is not said here.
    let shared = art.clone().filter(|_| uri.starts_with("spotify:album:"));
    let songs = list(&one["trackList"]).iter().filter_map(|t| Some(Pick {
        uri: Some(text(&t["uri"])).filter(|u| track(u)), seconds: t["duration"].as_f64().unwrap_or(0.0) / 1000.0, art: shared.clone(), ..Pick::new(&t["subtitle"].as_str()?.replace('\u{a0}', " "), t["title"].as_str()?, "")
    })).filter(|p| p.uri.is_some()).collect();
    Some(Listing { name: text(&one["name"]), detail: text(&one["subtitle"]).replace('\u{a0}', " "), art, songs })
}
/// The covers of the first songs of a list, by the address of each.
fn covers(v: &Value) -> HashMap<String, String> {
    list(&v["content"]["items"]).iter().filter_map(|i| { let t = &i["itemV3"]["data"]; Some((text(&t["uri"]), picture(&t["visualIdentityTrait"]["squareCoverImage"]["image"]["data"]["sources"])?)) }).collect()
}
fn track(uri: &str) -> bool { uri.starts_with("spotify:track:") && spotify_safe(uri) }

fn read_page(v: &Value) -> Page {
    let name = text(&v["profile"]["name"]);
    let songs = list(&v["discography"]["topTracks"]["items"]).iter().filter_map(|t| {
        let t = &t["track"];
        let who = list(&t["artists"]["items"]).iter().map(|a| text(&a["profile"]["name"])).collect::<Vec<_>>().join(", ");
        Some(Pick { art: picture(&t["albumOfTrack"]["coverArt"]["sources"]), uri: Some(text(&t["uri"])).filter(|u| track(u)), ..Pick::new(&who, t["name"].as_str()?, t["albumOfTrack"]["name"].as_str().unwrap_or("")) })
    }).collect();
    let near = &v["relatedContent"];
    let record = |r: &Value| {
        let (uri, name) = (text(&r["uri"]), text(&r["name"]));
        let year = r["date"]["year"].as_u64().map(|y| y.to_string()).unwrap_or_default();
        (spotify_safe(&uri) && !name.is_empty()).then(|| Record { artist: self::text(&v["profile"]["name"]), name, single: r["type"].as_str() == Some("SINGLE"), released: year.clone(), year, art: picture(&r["coverArt"]["sources"]), uri: Some(uri), ..Record::default() })
    };
    let all = &v["discography"];
    let mut releases: Vec<Record> = record(&all["latest"]).into_iter()
        .chain(["singles", "albums"].iter().flat_map(|k| list(&all[*k]["items"])).filter_map(|r| record(&r["releases"]["items"][0])))
        .chain(list(&all["popularReleasesAlbums"]["items"]).iter().filter_map(record)).collect();
    let mut seen = std::collections::BTreeSet::new();
    releases.retain(|r| seen.insert(r.uri.clone()));
    Page {
        uri: text(&v["uri"]), releases,
        photo: picture(&v["visuals"]["avatarImage"]["sources"]), listeners: v["stats"]["monthlyListeners"].as_u64().filter(|n| *n > 0), songs,
        alike: list(&near["relatedArtists"]["items"]).iter().map(|a| Near { name: text(&a["profile"]["name"]), photo: picture(&a["visuals"]["avatarImage"]["sources"]) }).filter(|a| !a.name.is_empty()).collect(),
        // «This Is …» goes first: it is theirs from end to end.
        lists: { let mut all: Vec<Mix> = list(&near["featuringV2"]["items"]).iter().chain(list(&v["profile"]["playlistsV2"]["items"])).filter_map(|p| mix(&p["data"])).collect(); all.sort_by_key(|m| !fold(&m.name).contains(&fold(&name))); all },
        name,
    }
}

impl Open {
    fn learn(&self, name: &str, id: &str) { if !name.is_empty() { self.ids.lock().unwrap().insert(fold(name), Some(id.into())); } }
    /// Slow, as all of them: they ask the network.
    pub fn track(&self, net: &dyn Net, uri: &str) -> Option<Track> {
        if !track(uri) { return None }
        let v = state(net, "track", &id_of(uri)?)?;
        let who = &v["firstArtist"]["items"][0];
        let found = Track { artist: text(&who["profile"]["name"]), id: id_of(who["uri"].as_str()?)?, year: v["albumOfTrack"]["date"]["year"].as_u64().map(|y| y.to_string()).unwrap_or_default() };
        self.learn(&found.artist, &found.id);
        Some(found)
    }
    /// The address of an artist. The pages read so far know many; the rest is asked to Wikidata, only with the name.
    fn id(&self, net: &dyn Net, name: &str) -> Option<String> {
        let key = fold(name.trim());
        if key.is_empty() { return None }
        if let Some(known) = self.ids.lock().unwrap().get(&key) { return known.clone() }
        let plain: String = name.trim().chars().filter(|c| !c.is_control() && !['"', '\\'].contains(c)).take(80).collect();
        let ask = format!("SELECT ?s WHERE {{ VALUES ?n {{ {} }} ?i rdfs:label|skos:altLabel ?n; wdt:P1902 ?s }} LIMIT 4", ["en", "es", "mul", "pt", "fr", "de"].map(|l| format!("\"{plain}\"@{l}")).join(" "));
        let reply = net.ask(Ask::get(address("https://query.wikidata.org/sparql", &[("format", "json"), ("query", &ask)]), WAIT).head("User-Agent", "MusicPlayer/1.0")).ok().filter(|r| r.status == 200)?;
        let mut ids: Vec<String> = list(&reply.json()["results"]["bindings"]).iter().map(|b| text(&b["s"]["value"])).filter(|id| rule!(r"^[A-Za-z0-9]{10,40}$").is_match(id)).collect();
        ids.dedup();
        // Of several with that name, the one that is listened to the most.
        let best = ids.into_iter().filter_map(|id| Some((self.read(net, &id).filter(|p| fold(&p.name) == key)?.listeners.unwrap_or(0), id))).max().map(|b| b.1);
        self.ids.lock().unwrap().insert(key, best.clone());
        best
    }
    fn read(&self, net: &dyn Net, id: &str) -> Option<Arc<Page>> {
        if let Some(kept) = self.pages.lock().unwrap().get(id) { return Some(kept.clone()) }
        let v = state(net, "artist", id)?;
        let page = Arc::new(read_page(&v));
        self.learn(&page.name, id);
        for a in list(&v["relatedContent"]["relatedArtists"]["items"]) { if let Some(id) = a["uri"].as_str().and_then(id_of) { self.learn(a["profile"]["name"].as_str().unwrap_or(""), &id) } }
        self.pages.lock().unwrap().insert(id.into(), page.clone());
        Some(page)
    }
    pub fn artist(&self, net: &dyn Net, name: &str) -> Option<Arc<Page>> { self.read(net, &self.id(net, name)?) }
    /// Whoever sings what plays. Spotify says which song it is, so nobody has to be looked for by the name.
    pub fn of(&self, net: &dyn Net, song: &Song, name: &str) -> Option<Arc<Page>> {
        let known = self.ids.lock().unwrap().contains_key(&fold(name));
        if !known && let Some(t) = self.track(net, &song.media_id) && fold(&t.artist) == fold(name) { return self.read(net, &t.id) }
        self.artist(net, name)
    }
    /// The address Spotify plays a song by: among the most heard of whoever sings it, or in the lists that are only of theirs.
    pub fn find(&self, net: &dyn Net, pick: &Pick) -> Option<String> {
        if let Some(uri) = &pick.uri { return Some(uri.clone()) }
        let lead = pick.artist.split([',', '&']).next().unwrap_or("").trim();
        // Whoever else sings it counts too: somebody small is often with somebody known.
        let more = pick.artist.split([',', '&']).skip(1).map(str::trim).filter(|n| !n.is_empty()).take(2);
        let Some(page) = self.artist(net, &pick.artist).or_else(|| (lead != pick.artist).then(|| self.artist(net, lead)).flatten()) else {
            return more.filter_map(|name| self.artist(net, name)).find_map(|page| self.among(net, &page, pick));
        };
        self.among(net, &page, pick)
    }
    fn among(&self, net: &dyn Net, page: &Page, pick: &Pick) -> Option<String> {
        let wanted = Pick { artist: page.name.clone(), ..pick.clone() };
        let among = |songs: &[Pick]| { let rows: Vec<_> = songs.iter().map(|s| (s.artist.replace('\u{a0}', " "), s.title.clone())).collect(); matches(&wanted, &rows).and_then(|(i, _)| songs[i].uri.clone()) };
        if let Some(uri) = among(&page.songs) { return Some(uri) }
        // Its own single first, that is where the new ones are.
        let named = page.releases.iter().filter(|r| matches(&Pick::new("x", &pick.title, ""), &[("x".into(), r.name.clone())]).is_some()).filter_map(|r| r.uri.clone());
        let theirs = page.lists.iter().filter(|m| fold(&m.name).contains(&fold(&page.name))).filter_map(|m| if let Way::Spotify(uri) = &m.way { Some(uri.clone()) } else { None }).take(2);
        named.take(2).chain(theirs).find_map(|uri| among(&self.inside(net, &uri)?.songs))
    }
    fn inside(&self, net: &dyn Net, uri: &str) -> Option<Arc<Listing>> {
        if let Some(kept) = self.songs.lock().unwrap().get(uri) { return Some(kept.clone()) }
        let all = Arc::new(inside(net, uri)?);
        self.songs.lock().unwrap().insert(uri.into(), all.clone());
        Some(all)
    }
    /// A list or a record as it is shown: also with the covers of its songs. A private one gives nothing.
    pub fn listing(&self, net: &dyn Net, uri: &str) -> Option<Listing> {
        if !spotify_safe(uri) { return None }
        let mut all = (*self.inside(net, uri)?).clone();
        if uri.starts_with("spotify:playlist:") && let Some(v) = state(net, "playlist", &id_of(uri)?) {
            let covers = covers(&v);
            for s in &mut all.songs { if s.art.is_none() { s.art = s.uri.as_ref().and_then(|u| covers.get(u).cloned()) } }
        }
        Some(all).filter(|a| !a.songs.is_empty())
    }
    /// The most heard of those who are like that artist, one after the other: a radio when nobody can think of one.
    pub fn radio(&self, net: &dyn Net, page: &Page, most: usize) -> Vec<Pick> {
        let near: Vec<Arc<Page>> = std::thread::scope(|s| {
            let asked: Vec<_> = page.alike.iter().take(6).map(|a| s.spawn(|| self.artist(net, &a.name))).collect();
            asked.into_iter().filter_map(|t| t.join().ok().flatten()).collect()
        });
        let why = tf!("Del mundo de {name}", name = page.name);
        (0..5).flat_map(|i| near.iter().filter_map(move |p| p.songs.get(i).cloned())).map(|s| Pick { reason: why.clone(), ..s }).take(most).collect()
    }
    /// The lists that person shows in their page.
    pub fn person(net: &dyn Net, user: &str) -> Vec<Mix> { state(net, "user", user).map(|v| list(&v["publicPlaylistsV2"]["items"]).iter().filter_map(|p| mix(&p["data"])).collect()).unwrap_or_default() }
}

/// The lists the app of Spotify had on screen lately, out of the copy it keeps of its start. Only addresses of lists are taken from it.
pub fn lately() -> Vec<String> {
    let Some(root) = std::env::home_dir().filter(|_| cfg!(target_os = "macos")).map(|h| h.join("Library/Caches/com.spotify.client")) else { return vec![] };
    let mut found = vec![];
    let mut places = vec![(root, 0)];
    while let Some((place, deep)) = places.pop() {
        for one in std::fs::read_dir(place).into_iter().flatten().flatten() {
            let (path, name) = (one.path(), one.file_name().to_string_lossy().into_owned());
            if path.is_dir() { if deep < 5 && (!name.ends_with(".leveldb") || name.starts_with("https_xpui")) { places.push((path, deep + 1)) } }
            else if name.ends_with(".log") && path.parent().is_some_and(|p| p.extension().is_some_and(|e| e == "leveldb")) && one.metadata().is_ok_and(|m| m.len() < 40_000_000) { found.push(path) }
        }
    }
    let mut seen = vec![];
    for file in found { for uri in addresses(&std::fs::read(file).unwrap_or_default()) { if !seen.contains(&uri) { seen.push(uri) } } }
    seen.truncate(12);
    seen
}
/// The last written goes first.
fn addresses(bytes: &[u8]) -> Vec<String> {
    const MARK: &[u8] = b"spotify:playlist:";
    let mut all = vec![];
    for at in (0..bytes.len().saturating_sub(MARK.len() + 21)).rev() {
        if !bytes[at..].starts_with(MARK) { continue }
        let id = &bytes[at + MARK.len()..at + MARK.len() + 22];
        if id.iter().all(u8::is_ascii_alphanumeric) { let uri = format!("spotify:playlist:{}", String::from_utf8_lossy(id)); if !all.contains(&uri) { all.push(uri) } }
    }
    all
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::{Done, net::Reply};
    const BICEP: &str = "73A3bLnfnz5BoQjb4gNCga";
    /// Three pages of Spotify and Wikidata, as short as they can be.
    pub struct Web;
    impl Net for Web {
        fn ask(&self, ask: Ask) -> Done<Reply> {
            let page = |v: Value| format!("<html><script id=\"initialState\" type=\"text/plain\">{}</script>", base64::engine::general_purpose::STANDARD.encode(serde_json::json!({ "entities": { "items": { "x": v } } }).to_string()));
            let image = |n: &str| serde_json::json!([{ "url": format!("https://i.scdn.co/image/{n}s"), "width": 64 }, { "url": format!("https://i.scdn.co/image/{n}"), "width": 640 }]);
            let body = if ask.url.contains("wikidata") { if ask.url.contains("Bicep") { format!(r#"{{"results":{{"bindings":[{{"s":{{"value":"{BICEP}"}}}}]}}}}"#) } else { r#"{"results":{"bindings":[]}}"#.into() } }
            else if ask.url.ends_with(&format!("/artist/{BICEP}")) { page(serde_json::json!({
                "profile": { "name": "BICEP" }, "stats": { "monthlyListeners": 3295578 }, "visuals": { "avatarImage": { "sources": image("cara") } },
                "discography": { "topTracks": { "items": [{ "track": { "name": "Glue", "uri": "spotify:track:2aJDlirz6v2a4HREki98cP", "artists": { "items": [{ "profile": { "name": "BICEP" } }] }, "albumOfTrack": { "name": "Bicep", "coverArt": { "sources": image("disco") } } } }] } },
                "relatedContent": { "relatedArtists": { "items": [{ "profile": { "name": "Four Tet" }, "uri": "spotify:artist:7Eu1txygG6nJttLHbZdQOh", "visuals": { "avatarImage": { "sources": image("four") } } }] },
                    "featuringV2": { "items": [{ "data": { "name": "Levitate", "uri": "spotify:playlist:37i9dQZF1DWVY5eNJoKHd2" } }, { "data": { "name": "This Is BICEP", "uri": "spotify:playlist:37i9dQZF1DZ06evO4aOULK" } }] } } })) }
            else if ask.url.contains("/artist/7Eu1") { page(serde_json::json!({ "profile": { "name": "Four Tet" }, "discography": { "topTracks": { "items": [{ "track": { "name": "Baby", "uri": "spotify:track:1111111111111111111111", "artists": { "items": [{ "profile": { "name": "Four Tet" } }] } } }] } } })) }
            else if ask.url.contains("/track/") { page(serde_json::json!({ "firstArtist": { "items": [{ "profile": { "name": "BICEP" }, "uri": format!("spotify:artist:{BICEP}") }] }, "albumOfTrack": { "date": { "year": 2017 } } })) }
            else if ask.url.contains("/user/") { page(serde_json::json!({ "publicPlaylistsV2": { "items": [{ "data": { "name": "Verano", "uri": "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M", "images": { "items": [{ "sources": [{ "url": "https://i.scdn.co/image/v", "width": null }] }] } } }, { "data": {} }] } })) }
            else if ask.url.contains("/embed/playlist/37i9dQZF1DZ06evO4aOULK") { r#"<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"trackList":[{"uri":"spotify:track:2222222222222222222222","title":"Atlas","subtitle":"BICEP","duration":298000},{"uri":"https://malo","title":"X","subtitle":"BICEP"}]}}}}}}</script>"#.into() }
            else { return Ok(Reply { status: 404, body: vec![] }) };
            Ok(Reply { status: 200, body: body.into_bytes() })
        }
    }
    #[test]
    fn an_artist_without_an_account() {
        let open = Open::default();
        let page = open.artist(&Web, "Bicep").unwrap();
        assert_eq!((page.photo.as_deref(), page.listeners, page.songs[0].title.as_str(), page.alike[0].name.as_str(), page.lists[0].name.as_str()), (Some("https://i.scdn.co/image/cara"), Some(3295578), "Glue", "Four Tet", "This Is BICEP"));
        assert!(open.artist(&Web, "Nadie").is_none() && open.artist(&Web, " ").is_none());
        let song = Song { media_id: "spotify:track:2aJDlirz6v2a4HREki98cP".into(), ..Song::default() };
        assert_eq!(Open::default().of(&Web, &song, "Bicep").unwrap().name, "BICEP");
        assert_eq!(Open::default().track(&Web, &song.media_id).unwrap().year, "2017");
        let radio = open.radio(&Web, &page, 12);
        assert_eq!((radio.len(), radio[0].label().as_str()), (1, "Four Tet · Baby"));
    }
    #[test]
    fn the_address_of_a_song() {
        let open = Open::default();
        let of = |a: &str, t: &str| open.find(&Web, &Pick::new(a, t, ""));
        assert_eq!(of("Bicep", "Glue (Original Mix)").as_deref(), Some("spotify:track:2aJDlirz6v2a4HREki98cP"));
        // Out of the list that is only theirs, and whoever is alike is known without asking.
        assert_eq!(of("Bicep & Otra", "Atlas").as_deref(), Some("spotify:track:2222222222222222222222"));
        assert_eq!(of("Four Tet", "Baby").as_deref(), Some("spotify:track:1111111111111111111111"));
        assert!(of("Bicep", "X").is_none() && of("Bicep", "Inventada").is_none());
    }
    #[test]
    fn a_list_opened_without_an_account() {
        let all = Open::default().listing(&Web, "spotify:playlist:37i9dQZF1DZ06evO4aOULK").unwrap();
        assert_eq!((all.songs.len(), all.songs[0].title.as_str(), all.songs[0].seconds), (1, "Atlas", 298.0));
        assert!(Open::default().listing(&Web, "spotify:user:ana.b:collection").is_none() && Open::default().listing(&Web, "malo\"").is_none());
    }
    #[test]
    #[ignore = "asks the network"]
    fn for_real() {
        let (net, open) = (crate::net::Internet, Open::default());
        let all = open.listing(&net, "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M").unwrap();
        println!("{} · {} · {} · {:?}", all.name, all.detail, all.songs.len(), all.songs[0]);
        let page = open.artist(&net, "Martin Garrix").unwrap();
        println!("{} {:?}", page.uri, page.releases.iter().map(|r| (&r.name, &r.year)).collect::<Vec<_>>());
        println!("{:?}", open.find(&net, &Pick::new("Martin Garrix", "Not Giving Up On Us", "")));
        assert!(all.songs.iter().filter(|s| s.art.is_some()).count() > 20);
    }
    #[test]
    fn the_lists_of_a_person_and_of_the_app() {
        let mine = Open::person(&Web, "ana.b");
        assert_eq!((mine.len(), mine[0].name.as_str(), mine[0].art.as_deref()), (1, "Verano", Some("https://i.scdn.co/image/v")));
        let kept = b"..spotify:playlist:37i9dQZF1DXcBWIGoYBM5M\x00spotify:playlist:corta spotify:playlist:37i9dQZF1DZ06evO4aOULK..spotify:playlist:37i9dQZF1DXcBWIGoYBM5M";
        assert_eq!(addresses(kept), ["spotify:playlist:37i9dQZF1DXcBWIGoYBM5M", "spotify:playlist:37i9dQZF1DZ06evO4aOULK"]);
    }
}
