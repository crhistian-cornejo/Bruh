//! Apple's catalogue, that anybody may ask: who somebody is, their photo, what they have just released and the songs of a record.
use serde_json::Value;

use super::{Pick, Record, Sleeve, SleeveRow, large, open::Near, session, song::from};
use crate::{net::{Ask, Net}, words::{fold, rule}};

/// Somebody of the catalogue: their number and their page.
#[derive(Clone, Debug, PartialEq)]
pub struct Known { pub id: i64, pub name: String, pub link: Option<String> }

/// Whoever has exactly that name. Of several, the one the catalogue puts first, which is the best known.
pub fn who(net: &dyn Net, name: &str, country: &str) -> Option<Known> {
    if name.trim().is_empty() { return None }
    Sleeve::rows(net, "search", &[("term", name), ("entity", "musicArtist"), ("limit", "6"), ("country", country)]).into_iter()
        .find(|r| r.wrapper_type.as_deref() == Some("artist") && r.artist_name.as_deref().is_some_and(|a| fold(a) == fold(name.trim())))
        .and_then(|r| Some(Known { id: r.artist_id?, name: r.artist_name?, link: r.artist_link_url.filter(|l| from(l, &[".apple.com"])) }))
}

/// A long mix, or somebody else's collection, is not a record of theirs.
pub fn own(row: &SleeveRow) -> bool { let name = fold(row.collection_name.as_deref().unwrap_or("")); !["dj mix", "(mixed)", "[mixed]", "karaoke"].iter().any(|w| name.contains(w)) }
/// The records of a set of rows, the newest first. One that is still to come out is left for when it does.
pub fn records(rows: Vec<SleeveRow>, today: &str) -> Vec<Record> {
    let mut rows: Vec<_> = rows.into_iter().filter(|r| own(r) && r.release_date.as_deref().is_some_and(|d| d.get(..10).is_some_and(|d| d <= today))).collect();
    rows.sort_by(|a, b| b.release_date.cmp(&a.release_date));
    let mut seen = std::collections::BTreeSet::new();
    rows.into_iter().filter_map(|r| {
        let full = r.collection_name?;
        let single = full.ends_with(" - Single");
        let name = full.strip_suffix(" - Single").or_else(|| full.strip_suffix(" - EP")).unwrap_or(&full).to_string();
        let released: String = r.release_date.unwrap_or_default().chars().take(10).collect();
        seen.insert(fold(&name)).then(|| Record {
            name, single, year: released.chars().take(4).collect(), released, artist: r.artist_name.unwrap_or_default(), number: r.collection_id,
            art: r.artwork_url100.filter(|a| from(a, &[".mzstatic.com"])).map(|a| large(&a, 600)), link: r.collection_view_url.filter(|l| from(l, &[".apple.com"])), uri: None,
        })
    }).collect()
}
pub fn latest(net: &dyn Net, id: i64, country: &str, today: &str) -> Vec<Record> {
    records(Sleeve::rows(net, "lookup", &[("id", &id.to_string()), ("entity", "album"), ("limit", "40"), ("sort", "recent"), ("country", country)]).into_iter().filter(|r| r.collection_name.is_some()).collect(), today)
}
/// The songs of a record, in their order.
pub fn inside(net: &dyn Net, number: i64, country: &str) -> Vec<Pick> {
    Sleeve::rows(net, "lookup", &[("id", &number.to_string()), ("entity", "song"), ("limit", "100"), ("country", country)]).iter().filter(|r| r.track_name.is_some()).filter_map(|r| session::pick(r, "")).collect()
}

/// What the page of an artist shows: the photo and who is like them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Face { pub photo: Option<String>, pub alike: Vec<Near> }
pub fn face(net: &dyn Net, link: &str) -> Option<Face> {
    if !from(link, &[".apple.com"]) { return None }
    let page = net.ask(Ask::get(link, 8.0).head("User-Agent", "Mozilla/5.0")).ok().filter(|r| r.status == 200)?.text();
    // Its picture for sharing is cut wide; the same address gives it square. The one of a page without a photo is Apple's own logo.
    let photo = rule!(r#"<meta property="og:image" content="([^"]+)""#).captures(&page).map(|c| c[1].to_string()).filter(|a| from(a, &[".mzstatic.com"]) && a.contains("/image/thumb/")).and_then(|a| Some(format!("{}/1000x1000cc.jpg", a.rsplit_once('/')?.0)));
    let alike = page.find("id=\"serialized-server-data\"").and_then(|at| {
        let start = at + page[at..].find('>')? + 1;
        let all: Value = serde_json::from_str(&page[start..start + page[start..].find("</script>")?]).ok()?;
        let all = if all.is_array() { &all[0] } else { &all["data"][0] };
        let part = all["data"]["sections"].as_array()?.iter().find(|s| s["id"].as_str().is_some_and(|i| i.contains("SimilarArtists")))?;
        Some(part["items"].as_array()?.iter().filter_map(|a| {
            let art = a["artwork"]["dictionary"]["url"].as_str().filter(|u| from(u, &[".mzstatic.com"]));
            Some(Near { name: a["title"].as_str()?.into(), photo: art.map(|u| u.replace("{w}x{h}{c}.{f}", "600x600cc.jpg")) })
        }).take(12).collect())
    }).unwrap_or_default();
    Some(Face { photo, alike })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Done, net::Reply};
    struct Page(&'static str);
    impl Net for Page { fn ask(&self, _: Ask) -> Done<Reply> { Ok(Reply { status: 200, body: self.0.into() }) } }
    fn row(name: &str, date: &str) -> SleeveRow { SleeveRow { artist_name: Some("Bicep".into()), collection_name: Some(name.into()), release_date: Some(date.into()), ..SleeveRow::default() } }
    #[test]
    fn only_what_is_out_and_is_theirs() {
        let all = records(vec![row("Isles", "2021-01-22T08:00:00Z"), row("Chroma - Single", "2026-11-02T08:00:00Z"), row("Luego", "2027-03-05T08:00:00Z"), row("Verano (DJ Mix)", "2026-12-01T08:00:00Z"), row("chroma", "2026-01-01T08:00:00Z")], "2026-12-24");
        assert_eq!(all.iter().map(|r| (r.name.as_str(), r.single, r.year.as_str())).collect::<Vec<_>>(), [("Chroma", true, "2026"), ("Isles", false, "2021")]);
    }
    #[test]
    fn a_photo_for_whoever_spotify_does_not_name() {
        let page = Page(r#"<meta property="og:image" content="https://is1-ssl.mzstatic.com/image/thumb/a/b.png/1200x630cw.png"><script type="application/json" id="serialized-server-data">{"data":[{"data":{"sections":[{"id":"x.SimilarArtists-Y","items":[{"title":"FISHER","artwork":{"dictionary":{"url":"https://is1-ssl.mzstatic.com/image/thumb/f.png/{w}x{h}{c}.{f}"}}}]}]}}]}</script>"#);
        let face = face(&page, "https://music.apple.com/us/artist/x/1").unwrap();
        assert_eq!((face.photo.as_deref(), face.alike[0].name.as_str(), face.alike[0].photo.as_deref()), (Some("https://is1-ssl.mzstatic.com/image/thumb/a/b.png/1000x1000cc.jpg"), "FISHER", Some("https://is1-ssl.mzstatic.com/image/thumb/f.png/600x600cc.jpg")));
        assert!(super::face(&page, "https://otra.com/x").is_none() && who(&page, "Bicep", "ES").is_none());
    }
    #[test]
    #[ignore = "asks the network"]
    fn for_real() {
        let net = crate::net::Internet;
        for name in ["Martin Garrix", "Sunday Scaries", "Bad Bunny"] {
            let one = who(&net, name, "PE").unwrap();
            let (all, face) = (latest(&net, one.id, "PE", &chrono::Local::now().format("%Y-%m-%d").to_string()), face(&net, one.link.as_deref().unwrap()).unwrap());
            println!("{name}: {:?}\n  {:?} {}", all.iter().take(6).map(|r| (&r.name, &r.released)).collect::<Vec<_>>(), face.photo, face.alike.len());
            assert!(!all.is_empty() && face.photo.is_some());
        }
    }
}
