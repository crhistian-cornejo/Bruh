//! The songs and videos an answer links to, as players (`Playable.swift`, `PlayCard.swift`): a click opens each one. Covers and
//! names are asked of the services by the Swift app; here nothing calls out, so they wear the plain colours.
use crate::speech::tip::Named as _;
use super::blocks::{Piece, pieces};
use crate::{feel::tap, look::*};
use gpui::{prelude::*, *};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Service { Spotify, Apple, Youtube }
#[derive(Clone, PartialEq, Debug)]
pub struct Playable { pub service: Service, pub id: String, pub link: String }

fn fits(text: &str, least: usize, most: usize, extra: &str) -> bool { (least..=most).contains(&text.len()) && text.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c)) }
pub fn read(url: &str) -> Option<Playable> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let rest = rest.split('#').next()?;
    let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    if host.contains('@') { return None; }
    let path: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let asked = |name: &str| query.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == name).map(|p| p.1);
    let make = |service, kind: &str, key: &str, link: String| Some(Playable { service, id: format!("{service:?}:{kind}:{key}"), link });
    match host.to_lowercase().as_str() {
        "open.spotify.com" => {
            let rest = if path.first().is_some_and(|p| p.starts_with("intl-")) { &path[1..] } else { &path[..] };
            let (&kind, &key) = (rest.first()?, rest.get(1)?);
            if kind == "search" { return make(Service::Spotify, kind, key, format!("https://open.spotify.com/search/{key}")); }
            if !["track", "album", "playlist", "artist", "episode", "show"].contains(&kind) || !fits(key, 22, 22, "") { return None; }
            make(Service::Spotify, kind, key, format!("https://open.spotify.com/{kind}/{key}"))
        }
        "music.apple.com" => {
            if path.len() < 3 || !(path[0].len() == 2 && path[0].chars().all(|c| c.is_ascii_lowercase())) { return None; }
            let last = *path.last()?;
            let digits = |t: &str| (5..=14).contains(&t.len()) && t.chars().all(|c| c.is_ascii_digit());
            if path[1] == "album" { if let Some(track) = asked("i").filter(|t| digits(t) && digits(last)) { return make(Service::Apple, "track", track, format!("https://music.apple.com/{}/album/{last}?i={track}", path[0])); } }
            let kind = match path[1] { "song" => Some("track"), "album" => Some("album"), "artist" => Some("artist"), _ => None };
            if let Some(kind) = kind.filter(|_| digits(last)) { return make(Service::Apple, kind, last, format!("https://music.apple.com/{}/{}/{last}", path[0], path[1])); }
            let listed = path[1] == "playlist" && last.strip_prefix("pl.").is_some_and(|t| fits(t, 8, 60, ".-"));
            if listed { make(Service::Apple, "playlist", last, format!("https://music.apple.com/{}/playlist/{last}", path[0])) } else { None }
        }
        h @ ("youtu.be" | "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com") => {
            let video = if h == "youtu.be" { path.first().copied() } else if path.first() == Some(&"watch") { asked("v") } else if matches!(path.first(), Some(&"shorts" | &"live")) { path.get(1).copied() } else { None }?;
            if !fits(video, 11, 11, "_-") { return None; }
            let start = asked("t").or_else(|| asked("start")).filter(|t| { let n = t.strip_suffix('s').unwrap_or(t); (1..=6).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()) }).map(|t| format!("&t={t}")).unwrap_or_default();
            let base = if h.starts_with("music.") { "https://music.youtube.com/watch?v=" } else { "https://www.youtube.com/watch?v=" };
            make(Service::Youtube, "video", video, format!("{base}{video}{start}"))
        }
        _ => None,
    }
}
/// The ones an answer links to, in order and once each. What is inside code stays as code.
pub fn found(text: &str, limit: usize) -> Vec<Playable> {
    static ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https?://[^\s<>"'\])`*|]+"#).unwrap());
    if !["spotify.com", "music.apple.com", "youtu"].iter().any(|s| text.contains(s)) { return vec![]; }
    let mut all: Vec<Playable> = vec![];
    for piece in pieces(text) {
        let words = match piece { Piece::Text(t) => vec![t], Piece::Table(rows) => rows.into_iter().flatten().collect(), Piece::Code { .. } => vec![] };
        for words in words {
            for m in ADDRESS.find_iter(&words) {
                if let Some(item) = read(m.as_str().trim_end_matches(['.', ',', ';', ':', '!', '?'])) { if !all.iter().any(|p| p.id == item.id) { all.push(item); } }
            }
        }
    }
    all.truncate(limit);
    all
}
/// The answer without the lines that are only the link of something shown below it.
pub fn tidy(text: &str, shown: &[Playable]) -> String {
    if shown.is_empty() { return text.to_owned(); }
    static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*([-*+•]|\d{1,2}[.)])\s+").unwrap());
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[[^\]]*\]\((https?://[^)\s]+)\)$").unwrap());
    let mut fenced = false;
    text.split('\n').filter(|line| {
        if line.trim().starts_with("```") { fenced = !fenced; return true; }
        if fenced { return true; }
        let bare = MARK.replace(line, "");
        let bare = bare.trim_matches([' ', '\t', '*', '_', '<', '>']);
        let inner = LINK.captures(bare).map_or(bare, |c| c.get(1).unwrap().as_str());
        if !inner.starts_with("http") || inner.contains(' ') { return true; }
        read(inner).is_none_or(|item| !shown.iter().any(|s| s.id == item.id))
    }).collect::<Vec<_>>().join("\n").trim().to_owned()
}

fn names(s: Service) -> &'static str { match s { Service::Spotify => "Spotify", Service::Apple => "Apple Music", Service::Youtube => "YouTube" } }
fn play(side: f32, icon: f32, scale: f32, light: f32) -> Div {
    let side = side * scale * (1.0 + 0.07 * light);
    div().flex_none().size(px(side)).flex().items_center().justify_center().rounded_full().bg(white())
        .shadow(vec![shadow(0.28, 4.0 + 4.0 * light, 2.0)])
        .child(glyph("play", icon * scale, black().opacity(0.86)))
}
/// The colours of the cover, always dark enough for white words: the neutral ones, while there is no cover.
fn shade(r: f32, g: f32, b: f32, level: f32) -> Hsla { let hi = r.max(g).max(b); Rgba { r: (r / hi * level).min(1.0), g: (g / hi * level).min(1.0), b: (b / hi * level).min(1.0), a: 1.0 }.into() }

fn card(n: usize, item: &Playable, alone: bool) -> AnyElement {
    let (service, link) = (item.service, item.link.clone());
    let video = service == Service::Youtube;
    let title = if video { t!("Vídeo de YouTube").to_owned() } else { tf!("Abrir en {}", names(service)) };
    let tip = tf!("Abrir en {}", names(service));
    let (open, copy) = (link.clone(), link.clone());
    tap(("play", n), move |p, _, _| {
        let k = p.scale;
        let cover = |w: Option<f32>, h: f32, round: f32| div().when_some(w, |d, w| d.w(px(w))).when(w.is_none(), |d| d.w_full()).flex_none().h(px(h)).flex().items_center().justify_center().rounded(px(round))
            .when(alone && !video, |d| d.shadow(vec![shadow(0.3, 7.0, 3.0)]))
            .bg(linear_gradient(135.0, linear_color_stop(Hsla::from(Rgba { r: 0.32, g: 0.33, b: 0.38, a: 0.55 }), 0.0), linear_color_stop(Hsla::from(Rgba { r: 0.24, g: 0.25, b: 0.29, a: 0.75 }), 1.0)))
            .child(glyph(if video { "play" } else { "music" }, w.unwrap_or(h).min(h) * 0.32, white().opacity(0.75)));
        let words = |size: f32| div().min_w_0().flex().flex_col().gap(px(2.0)).child(div().truncate().text_size(px(size * k)).line_height(px(size + 4.0)).font_weight(FontWeight::SEMIBOLD).text_color(white()).child(title.clone()));
        let place = || div().text_size(px(11.0 * k)).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(white().opacity(0.72)).child(tf!("Abrir en {}", names(service)));
        let face = if video && alone {
            div().flex().flex_col().child(div().relative().w_full().h(px(202.0 * k)).child(cover(None, 202.0 * k, 0.0)).child(div().absolute().inset_0().flex().items_center().justify_center().child(play(40.0, 15.0, k, p.light))))
                .child(div().px(px(13.0)).pt(px(10.0)).child(words(13.5))).child(div().px(px(13.0)).pt(px(6.0)).pb(px(12.0)).child(place()))
        } else if alone {
            div().flex().items_center().gap(px(13.0)).p(px(12.0 * k)).child(cover(Some(84.0 * k), 84.0 * k, 11.0))
                .child(div().flex_1().min_w_0().flex().flex_col().gap(px(7.0)).child(words(14.5)).child(place())).child(play(40.0, 15.0, k, p.light))
        } else {
            div().h(px(54.0 * k)).flex().items_center().gap(px(10.0)).pl(px(7.0)).pr(px(10.0)).child(cover(Some(if video { 68.0 } else { 40.0 } * k), 40.0 * k, 7.0))
                .child(words(12.5).flex_1()).child(play(28.0, 11.0, k, p.light))
        };
        face.w_full().rounded(px(if alone { 18.0 } else { 13.0 })).overflow_hidden().border_1().border_color(white().opacity(0.1 + 0.14 * p.light))
            .bg(linear_gradient(135.0, linear_color_stop(shade(0.24, 0.25, 0.29, 0.36), 0.0), linear_color_stop(shade(0.24, 0.25, 0.29, 0.16), 1.0)))
    }).w_full().max_w(px(360.0)).says(tip.clone(), "")
        .on_click(move |_, _, cx| cx.open_url(&open))
        .on_mouse_down(MouseButton::Right, move |_, _, cx| crate::shortcuts::copy(copy.clone(), cx))
        .into_any_element()
}
pub fn cards(items: &[Playable]) -> AnyElement {
    let alone = items.len() == 1;
    let all = items.iter().enumerate().map(|(n, i)| card(n, i, alone)).collect::<Vec<_>>();
    div().w_full().flex().flex_col().items_start().gap(px(if alone { 0.0 } else { 6.0 })).children(all).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Service, found, read, tidy};
    #[test]
    fn links_of_songs_and_videos() {
        assert_eq!(read("https://youtu.be/dQw4w9WgXcQ?t=42").map(|p| p.link), Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42".into()));
        assert_eq!(read("https://open.spotify.com/intl-es/track/4uLU6hMCjMI75M1A2tKUQC").map(|p| p.service), Some(Service::Spotify));
        assert!(read("https://example.com/watch?v=dQw4w9WgXcQ").is_none() && read("https://youtu.be/corto").is_none());
        let text = "Escucha esto:\n- https://youtu.be/dQw4w9WgXcQ\n```\nhttps://youtu.be/aaaaaaaaaaa\n```";
        let all = found(text, 8);
        assert_eq!(all.len(), 1);
        assert_eq!(tidy(text, &all), "Escucha esto:\n```\nhttps://youtu.be/aaaaaaaaaaa\n```");
    }
}
