//! What YouTube Music shows to anybody, without a tab and without an account: which video a song is, and the songs of a public list.
use serde_json::{Value, json};

use super::{Pick, WebPlayer, matches};
use crate::{net::{Ask, Net}, words::{first, rule, single}};

const WAIT: f64 = 8.0;
/// Only songs, as its own page asks for them.
const SONGS: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA==";

fn ask(net: &dyn Net, what: &str, mut body: Value) -> Option<Value> {
    body["context"] = json!({ "client": { "clientName": "WEB_REMIX", "clientVersion": "1.20260101.01.00", "hl": "en" } });
    let ask = Ask::post(format!("https://music.youtube.com/youtubei/v1/{what}?prettyPrint=false"), "application/json", body.to_string().into_bytes(), WAIT);
    net.ask(ask.head("User-Agent", "Mozilla/5.0")).ok().filter(|r| r.status == 200).map(|r| r.json())
}
/// Every row of songs of an answer, wherever its page puts them.
fn rows<'a>(v: &'a Value, all: &mut Vec<&'a Value>) {
    match v {
        Value::Object(o) => for (k, v) in o { if k == "musicResponsiveListItemRenderer" { all.push(v) } else { rows(v, all) } },
        Value::Array(a) => for v in a { rows(v, all) },
        _ => {}
    }
}
fn words(v: &Value) -> String { v["text"]["runs"].as_array().map(|r| r.iter().filter_map(|r| r["text"].as_str()).collect()).unwrap_or_default() }
/// «3:20», in seconds.
fn seconds(text: &str) -> f64 { if rule!(r"^\d+(:\d\d){1,2}$").is_match(text) { text.split(':').fold(0.0, |all, n| all * 60.0 + n.parse::<f64>().unwrap_or(0.0)) } else { 0.0 } }
fn song(row: &Value) -> Option<Pick> {
    let video = row["playlistItemData"]["videoId"].as_str().filter(|v| rule!(r"^[A-Za-z0-9_-]{6,20}$").is_match(v))?;
    let column = |i: usize| words(&row["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]);
    // «Artista • Álbum • 3:20» in a search; only the artist in a list, with the length apart.
    let line = column(1);
    let parts: Vec<String> = line.split('•').map(single).collect();
    let long = words(&row["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]);
    let art = row["thumbnail"]["musicThumbnailRenderer"]["thumbnail"]["thumbnails"].as_array().and_then(|t| t.last()).and_then(|t| t["url"].as_str()).and_then(WebPlayer::large);
    let title = single(&column(0));
    (!title.is_empty() && !parts[0].is_empty()).then(|| Pick {
        video: Some(video.into()), art, seconds: seconds(if long.is_empty() { parts.last().map_or("", |p| p) } else { &long }), ..Pick::new(&parts[0], &title, "")
    })
}
fn songs(v: &Value) -> Vec<Pick> { let mut all = vec![]; rows(v, &mut all); all.into_iter().filter_map(song).collect() }

/// The video of a song. The first answer is not always it, so the title and the artist have to be the same.
pub fn find(net: &dyn Net, pick: &Pick) -> Option<String> {
    if pick.video.is_some() { return pick.video.clone() }
    let found = songs(&ask(net, "search", json!({ "query": first(&format!("{} {}", pick.artist, pick.title), 160), "params": SONGS }))?);
    let named: Vec<_> = found.iter().map(|p| (p.artist.replace(" & ", ", "), p.title.clone())).collect();
    let wanted = Pick { artist: super::lead(&pick.artist), ..pick.clone() };
    matches(&wanted, &named).and_then(|(i, _)| found[i].video.clone())
}
/// The songs of a list by the address it is played with. A private one gives none.
pub fn inside(net: &dyn Net, url: &str) -> Vec<Pick> {
    let Some(id) = list_of(url) else { return vec![] };
    ask(net, "browse", json!({ "browseId": format!("VL{id}") })).map(|v| songs(&v)).unwrap_or_default()
}
pub fn list_of(url: &str) -> Option<String> { url::Url::parse(url).ok()?.query_pairs().find(|(n, _)| n == "list").map(|(_, v)| v.into_owned()).filter(|v| rule!(r"^[A-Za-z0-9_-]{6,80}$").is_match(v)) }
/// Where a video is played, and inside which list.
pub fn address(video: &str, list: Option<&str>) -> String { format!("{}watch?v={video}{}", WebPlayer::HOME, list.map(|l| format!("&list={l}")).unwrap_or_default()) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Done, net::Reply};
    struct Web;
    impl Net for Web {
        fn ask(&self, ask: Ask) -> Done<Reply> {
            let row = |video: &str, title: &str, who: &str, long: Option<&str>| {
                let column = |t: &str| json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": t }] } } });
                json!({ "musicResponsiveListItemRenderer": { "playlistItemData": { "videoId": video }, "flexColumns": [column(title), column(who)],
                    "fixedColumns": long.map(|l| json!([{ "musicResponsiveListItemFixedColumnRenderer": { "text": { "runs": [{ "text": l }] } } }])),
                    "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [{ "url": "https://lh3.googleusercontent.com/x=w60-h60-l90" }] } } } } })
            };
            let body = if ask.url.contains("/search") { json!({ "a": [row("otraotra", "Glue (Live)", "Otra • X • 3:00", None), row("u7kaOntQTFw", "Glue", "Bicep • Bicep • 4:29", None)] }) }
                else { json!({ "deep": { "er": [row("gPCCYMeXin0", "Made You Look", "Meghan Trainor", Some("2:55")), { "musicResponsiveListItemRenderer": {} }] } }) };
            Ok(Reply { status: 200, body: body.to_string().into_bytes() })
        }
    }
    #[test]
    fn songs_and_lists_without_a_tab() {
        assert_eq!(find(&Web, &Pick::new("Bicep", "Glue", "")).as_deref(), Some("u7kaOntQTFw"));
        assert!(find(&Web, &Pick::new("Bicep", "Atlas", "")).is_none());
        let all = inside(&Web, "https://music.youtube.com/watch?list=RDCLAK5uy_n6");
        assert_eq!((all.len(), all[0].label().as_str(), all[0].seconds, all[0].art.as_deref()), (1, "Meghan Trainor · Made You Look", 175.0, Some("https://lh3.googleusercontent.com/x=w600-h600-l90")));
        assert!(inside(&Web, "https://music.youtube.com/watch?v=u7kaOntQTFw").is_empty());
        assert_eq!(address("abc", Some("PL1")), "https://music.youtube.com/watch?v=abc&list=PL1");
    }
    #[test]
    #[ignore = "asks the network"]
    fn for_real() {
        let net = crate::net::Internet;
        println!("{:?}", find(&net, &Pick::new("Martin Garrix", "Animals", "")));
        let all = inside(&net, "https://music.youtube.com/watch?list=RDCLAK5uy_n6hsOgszxNWyecqA8b5w21MH0rcJhduYA");
        println!("{} {:?}", all.len(), all.first());
        assert!(all.len() > 20);
    }
}
