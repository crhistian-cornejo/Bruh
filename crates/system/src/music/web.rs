use serde::Deserialize;

use super::{Control, Song, song::from, tab_song};
use crate::words::{rule, single};

/// YouTube Music in the browser the user already has, with their own session. Bruh asks the tab what plays and presses its buttons.
/// The browser only lets the page be asked when «Permitir JavaScript de eventos de Apple» is on; without it there is the title and the keys of the Mac.
pub struct WebPlayer;

/// What a tab answered. `refused` when the browser does not let the page be asked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tab { pub bundle: String, pub title: String, pub url: String, pub answer: String, pub refused: bool }

/// A list of the bar on the left or of the start page.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Row { pub name: String, pub detail: String, pub art: String, pub link: String }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct State { title: String, byline: String, art: String, like: String, repeat: String, time: f64, length: f64, bar_time: f64, bar_length: f64, playing: bool, volume: i32 }

impl WebPlayer {
    pub const NAME: &str = "YouTube Music";
    pub const HOME: &str = "https://music.youtube.com/";

    /// What the page says of itself, only from what it shows: the browser runs this apart from the page's own scripts.
    pub const STATUS: &str = "(function(){var q=function(s){return document.querySelector(s)},b=q('ytmusic-player-bar'),v=q('video'),p=q('#progress-bar'),
n=function(x){x=parseFloat(x);return isFinite(x)?x:0},t=q('ytmusic-player-bar .title'),y=q('ytmusic-player-bar .byline'),
i=q('ytmusic-player-bar img.image')||q('ytmusic-player-bar img'),l=q('ytmusic-player-bar ytmusic-like-button-renderer');
return JSON.stringify({title:t?t.textContent.trim():'',byline:y?y.textContent.trim():'',art:i?i.src:'',
time:v?v.currentTime:0,length:v&&isFinite(v.duration)?v.duration:0,barTime:p?n(p.getAttribute('aria-valuenow')):0,barLength:p?n(p.getAttribute('aria-valuemax')):0,
playing:!!v&&!v.paused&&!v.ended,volume:v?Math.round(v.volume*100):-1,like:l?l.getAttribute('like-status')||'':'',repeat:b?b.getAttribute('repeat-mode')||'NONE':'NONE'})})()";

    /// The lists of the bar on the left, and what the start page recommends.
    pub const LISTS: &str = r#"(function(){var a=[],b=[],seen={},text=function(e,s){var x=e.querySelector(s);return x?x.textContent.trim().replace(/\s+/g,' '):''};
document.querySelectorAll('ytmusic-guide-section-renderer').forEach(function(s,k){if(k>0)s.querySelectorAll('ytmusic-guide-entry-renderer').forEach(function(e){
var t=text(e,'.title');if(t&&!seen[t]){seen[t]=1;a.push({name:t,detail:text(e,'.subtitle'),art:'',link:''})}})});
document.querySelectorAll('ytmusic-two-row-item-renderer').forEach(function(e){var l=e.querySelector('a[href*="list="],a[href*="watch?v="]'),i=e.querySelector('img');
if(l&&b.length<20)b.push({name:text(e,'.title'),detail:text(e,'.subtitle'),art:i?i.src:'',link:l.getAttribute('href')})});
return JSON.stringify({mine:a.slice(0,60),home:b})})()"#;

    /// The press of a button of the page, or an order to its video.
    pub fn order(command: Control) -> String {
        let press = |selector: &str| format!("var e=document.querySelector('{selector}');if(e)e.click();");
        let like = "ytmusic-player-bar ytmusic-like-button-renderer";
        let heart = format!("{like} #button-shape-like button, {like} .like button, {like} .like");
        let video = |order: String| format!("var v=document.querySelector('video');if(v){order}");
        match command {
            Control::Status => String::new(),
            Control::Previous => press("ytmusic-player-bar .previous-button"),
            Control::Next => press("ytmusic-player-bar .next-button"),
            Control::Toggle => video("{if(v.paused)v.play();else v.pause();}".into()),
            Control::Play => video("v.play();".into()),
            Control::Pause => video("v.pause();".into()),
            Control::Seek(seconds) => video(format!("v.currentTime={:.1};", seconds.max(0.0))),
            Control::Volume(level) => video(format!("v.volume={:.2};", level.clamp(0, 100) as f64 / 100.0)),
            Control::Louder(step) => video(format!("v.volume=Math.min(1,Math.max(0,v.volume+({:.2})));", step as f64 / 100.0)),
            Control::Shuffle => press("ytmusic-player-bar .shuffle"),
            Control::Repeating => press("ytmusic-player-bar .repeat"),
            Control::Favorite => press(&heart),
            Control::Keep => format!("var l=document.querySelector('{like}');if(l&&l.getAttribute('like-status')!='LIKE'){{{}}}", press(&heart)),
        }
    }
    pub fn escaped(text: &str) -> String { text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ") }
    /// The script that finds the tab and runs something in it. Safari has its own words.
    pub fn script(bundle: &str, page: &str) -> String {
        let safari = bundle == "com.apple.Safari";
        let page = Self::escaped(page);
        let run = if safari { format!("do JavaScript \"{page}\" in t") } else { format!("execute t javascript \"{page}\"") };
        let title = if safari { "name" } else { "title" };
        format!(r#"with timeout of 4 seconds
  tell application id "{bundle}"
    repeat with w in windows
      try
        set addresses to URL of tabs of w
        repeat with i from 1 to count of addresses
          if (item i of addresses as text) starts with "https://music.youtube.com" then
            set t to tab i of w
            set refused to false
            set answer to ""
            try
              set answer to ({run}) as text
            on error
              set refused to true
            end try
            return {{{title} of t, URL of t, answer, refused}}
          end if
        end repeat
      end try
    end repeat
  end tell
end timeout
return {{"", "", "", false}}"#)
    }

    /// The song in the tab. When the page could not be asked there is only what the tab is called, and whether that browser sounds.
    pub fn song(tab: &Tab, sounding: bool) -> Option<Song> {
        if tab.refused {
            let (title, artist) = tab_song(&tab.title, &tab.url)?;
            return Some(Song {
                app: Self::NAME.into(), title, artist: artist.unwrap_or_default(), playing: sounding, art_url: Self::thumbnail(&tab.url).unwrap_or_default(),
                browser: tab.bundle.clone(), link: tab.url.clone(), limited: true, ..Song::default()
            });
        }
        let state: State = serde_json::from_str(&tab.answer).ok()?;
        if state.title.is_empty() { return None }
        let (artist, album) = Self::byline(&state.byline);
        // Two songs may share one video element, so the bar is believed when they disagree.
        let agrees = state.bar_length <= 0.0 || (state.length - state.bar_length).abs() < 3.0;
        Some(Song {
            app: Self::NAME.into(), title: state.title, artist, album, duration: if agrees { state.length } else { state.bar_length }, playing: state.playing,
            position: if agrees { state.time } else { state.bar_time }, art_url: Self::large(&state.art).or_else(|| Self::thumbnail(&tab.url)).unwrap_or_default(),
            media_id: Self::video(&tab.url).unwrap_or_default(), volume: (state.volume >= 0).then_some(state.volume), repeating: state.repeat != "NONE",
            favorite: (!state.like.is_empty()).then(|| state.like == "LIKE"), browser: tab.bundle.clone(), link: tab.url.clone(), ..Song::default()
        })
    }
    /// «Artista • Álbum • Año» in a song, «Artista • 3 M vistas • 20 k me gusta» in a video.
    pub fn byline(text: &str) -> (String, String) {
        let parts: Vec<String> = text.split('•').map(single).filter(|p| !p.is_empty()).collect();
        let year = parts.get(2).is_some_and(|p| p.len() == 4 && p.parse::<u32>().is_ok());
        (parts.first().cloned().unwrap_or_default(), if year { parts[1].clone() } else { String::new() })
    }
    pub fn video(url: &str) -> Option<String> {
        let url = url::Url::parse(url).ok()?;
        url.query_pairs().find(|(name, _)| name == "v").map(|(_, v)| v.into_owned()).filter(|v| rule!(r"^[A-Za-z0-9_-]{6,20}$").is_match(v))
    }
    pub fn thumbnail(url: &str) -> Option<String> { Self::video(url).map(|v| format!("https://i.ytimg.com/vi/{v}/hqdefault.jpg")) }
    /// The page asks for a tiny cover; the same address gives a large one.
    pub fn large(art: &str) -> Option<String> {
        if from(art, &[".googleusercontent.com", ".ggpht.com"]) { return Some(rule!(r"=w\d+-h\d+").replace_all(art, "=w600-h600").into_owned()) }
        from(art, &[".ytimg.com"]).then(|| art.into())
    }
    /// A link of the page, as one that plays. Nothing outside YouTube Music is opened.
    pub fn playable(link: &str) -> Option<String> {
        let url = url::Url::parse(Self::HOME).unwrap().join(link).ok()?;
        if url.host_str() != Some("music.youtube.com") { return None }
        let items: Vec<String> = url.query_pairs().filter(|(name, value)| (name == "v" || name == "list") && rule!(r"^[A-Za-z0-9_-]{6,80}$").is_match(value))
            .map(|(name, value)| format!("{name}={value}")).collect();
        (!items.is_empty()).then(|| format!("{}watch?{}", Self::HOME, items.join("&")))
    }
    /// What the tab says of its lists: the ones of the user and the ones of the start page.
    pub fn lists(answer: &str) -> (Vec<Row>, Vec<Row>) {
        #[derive(Deserialize, Default)]
        struct Lists { mine: Vec<Row>, home: Vec<Row> }
        let lists: Lists = serde_json::from_str(answer).unwrap_or_default();
        (lists.mine, lists.home)
    }
    /// Stops the page if it plays, and says whether it did.
    pub const QUIET: &str = "(function(){var v=document.querySelector('video');if(!v||v.paused)return 'no';v.pause();return 'yes'})()";
    /// Takes the tab to an address without asking the page, which the browser may not allow. «no» when there is no tab.
    pub fn steer(bundle: &str, url: &str) -> String {
        format!(r#"with timeout of 4 seconds
  tell application id "{bundle}"
    repeat with w in windows
      try
        set addresses to URL of tabs of w
        repeat with i from 1 to count of addresses
          if (item i of addresses as text) starts with "https://music.youtube.com" then
            set URL of tab i of w to "{}"
            return "ok"
          end if
        end repeat
      end try
    end repeat
  end tell
end timeout
return "no""#, Self::escaped(url))
    }
    /// The words that take the tab to an address.
    pub fn go(url: &str) -> String { format!("location.href={};'ok'", serde_json::Value::from(url)) }
    /// Plays a list of the bar, that has a name and no address: its own play button, or the one of its page.
    pub fn play_list(name: &str) -> String {
        format!(r"(function(){{var n={},e=Array.prototype.find.call(document.querySelectorAll('ytmusic-guide-entry-renderer'),function(x){{var t=x.querySelector('.title');return t&&t.textContent.trim().replace(/\s+/g,' ')===n}});
if(!e)return 'no';var p=e.querySelector('ytmusic-play-button-renderer');if(p){{p.click();return 'ok'}}
(e.querySelector('a,tp-yt-paper-item')||e).click();var k=0,i=setInterval(function(){{var b=document.querySelector('ytmusic-responsive-header-renderer ytmusic-play-button-renderer');
if(b||++k>24){{clearInterval(i);if(b)b.click()}}}},250);return 'ok'}})()", serde_json::Value::from(name))
    }
    /// Where a search of a suggestion is looked at.
    pub fn search(text: &str) -> String { crate::words::address("https://music.youtube.com/search", &[("q", &text.replace(" · ", " "))]) }
}

#[cfg(test)]
mod tests {
    use super::*;
    const STATE: &str = r#"{"title":"Glue","byline":"Bicep • Bicep • 2017","art":"https://lh3.googleusercontent.com/abc=w60-h60-l90-rj","time":12.5,"length":269.2,"barTime":12,"barLength":269,"playing":true,"volume":80,"like":"LIKE","repeat":"NONE"}"#;
    fn read(answer: &str) -> Option<Song> {
        WebPlayer::song(&Tab { bundle: "com.google.Chrome".into(), url: "https://music.youtube.com/watch?v=u7kaOntQTFw&list=RDAMVM1".into(), answer: answer.into(), ..Tab::default() }, false)
    }
    #[test]
    fn what_the_page_says() {
        let song = read(STATE).unwrap();
        assert_eq!((song.title.as_str(), song.artist.as_str(), song.album.as_str(), song.position, song.volume, song.favorite, song.repeating), ("Glue", "Bicep", "Bicep", 12.5, Some(80), Some(true), false));
        assert!(song.is_music_track() && song.art_url == "https://lh3.googleusercontent.com/abc=w600-h600-l90-rj" && song.media_id == "u7kaOntQTFw");
        // When the video and the bar disagree, the bar is right.
        let joined = read(&STATE.replace("269.2", "900")).unwrap();
        assert_eq!((joined.duration, joined.position), (269.0, 12.0));
        assert!(read("").is_none() && read(&STATE.replace("Glue", "")).is_none());
        assert_eq!((WebPlayer::byline("Bicep • 3 M vistas • 20 k me gusta"), WebPlayer::byline("")), (("Bicep".into(), String::new()), Default::default()));
    }
    #[test]
    fn only_its_own_addresses() {
        for art in ["https://example.com/a.jpg", "http://lh3.googleusercontent.com/a", "https://evilgoogleusercontent.com/a"] { assert!(WebPlayer::large(art).is_none()) }
        assert_eq!(WebPlayer::playable("playlist?list=RDCLAK5uy_abc").as_deref(), Some("https://music.youtube.com/watch?list=RDCLAK5uy_abc"));
        for link in ["https://example.com/watch?v=u7kaOntQTFw", "watch?v=a'b", "browse/x"] { assert!(WebPlayer::playable(link).is_none(), "{link}") }
        assert!(WebPlayer::search("Bicep · Glue & más").contains("q=Bicep%20Glue%20%26"));
    }
    /// What goes into a script cannot get out of its quotes.
    #[test]
    fn scripts() {
        assert_eq!(WebPlayer::escaped(r#"a"b\c"#), r#"a\"b\\c"#);
        assert!(WebPlayer::script("com.apple.Safari", "1").contains("do JavaScript") && WebPlayer::script("com.google.Chrome", "1").contains("execute t javascript"));
        assert!(WebPlayer::order(Control::Seek(-3.0)).contains("currentTime=0.0") && WebPlayer::order(Control::Volume(140)).contains("volume=1.00") && WebPlayer::order(Control::Status).is_empty());
        assert!(WebPlayer::play_list("a\"b").contains(r#"n="a\"b""#));
    }
}
