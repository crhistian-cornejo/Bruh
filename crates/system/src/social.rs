//! Fetches and caches public metadata and images for X, Instagram and Facebook posts without cookies or auth.
use crate::net::{Ask, Net};
use crate::webs::open;
use bruh_core::social::{Network, Post};
use regex::Regex;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{path::{Path, PathBuf}, sync::LazyLock, time::{Duration, SystemTime}};

const HTML_LIMIT: usize = 500_000;
const JSON_LIMIT: usize = 350_000;
const MEDIA_LIMIT: usize = 3_000_000;
const KEPT: usize = 400;
const RETRY_EMPTY: Duration = Duration::from_secs(3600);
const BOT_UA: &str = "Mozilla/5.0 (compatible; Bruh/1)";
const META_UA: &str = "facebookexternalhit/1.1 (+http://www.facebook.com/externalhit_uatext.php)";
const BROWSER_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";

/// Disk cache under `<home>/social/` for resolved post metadata and thumbnails/avatars.
pub struct Shelf {
    folder: PathBuf,
}

impl Shelf {
    pub fn new(home: &Path) -> Shelf {
        Shelf { folder: home.join("social") }
    }

    fn file(&self, kind: &str, key: &str) -> PathBuf {
        let name: String = Sha256::digest(key.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect();
        self.folder.join(format!("{name}.{kind}"))
    }

    fn kept(&self, kind: &str, key: &str) -> Option<Vec<u8>> {
        let file = self.file(kind, key);
        let bytes = std::fs::read(&file).ok()?;
        let old = || {
            std::fs::metadata(&file)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| SystemTime::now().duration_since(t).ok())
                .is_some_and(|d| d > RETRY_EMPTY)
        };
        (!bytes.is_empty() || !old()).then_some(bytes)
    }

    fn keep(&self, kind: &str, key: &str, bytes: &[u8]) {
        if std::fs::create_dir_all(&self.folder).is_ok() {
            let _ = bruh_core::store::write(&self.file(kind, key), bytes);
        }
    }

    pub fn tidy(&self) {
        let mut all: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
            .collect();
        if all.len() <= KEPT {
            return;
        }
        all.sort();
        for (_, file) in &all[..all.len() - KEPT * 3 / 4] {
            let _ = std::fs::remove_file(file);
        }
    }

    /// Resolves metadata for a social post, using the disk cache when available.
    pub fn fetch(&self, seed: &Post, net: &dyn Net) -> Post {
        let key = seed.key();
        if let Some(bytes) = self.kept("json", &key) {
            if let Ok(mut cached) = serde_json::from_slice::<Post>(&bytes) {
                cached.loading = false;
                if cached.ready {
                    return cached;
                }
            }
        }
        let mut resolved = match seed.network {
            Network::X => fetch_x(seed, net),
            Network::Instagram => fetch_instagram(seed, net),
            Network::Facebook => fetch_facebook(seed, net),
        };
        resolved.loading = false;
        if resolved.ready {
            if let Ok(bytes) = serde_json::to_vec(&resolved) {
                self.keep("json", &key, &bytes);
            }
        } else {
            // Cache negative results briefly so scrolling or reopening doesn't hammer blocked URLs.
            self.keep("json", &key, &[]);
        }
        resolved
    }

    /// Downloads and caches an avatar or preview media image over public HTTPS.
    pub fn image(&self, url: &str, net: &dyn Net) -> Option<Vec<u8>> {
        let parsed = open(url)?;
        if let Some(kept) = self.kept("img", parsed.as_str()) {
            return (!kept.is_empty()).then_some(kept);
        }
        let got = net
            .ask(Ask::get(parsed.as_str(), 10.0).most(MEDIA_LIMIT).head("User-Agent", BROWSER_UA))
            .ok()
            .filter(|r| r.status == 200 && !r.body.is_empty())
            .map(|r| r.body);
        self.keep("img", parsed.as_str(), got.as_deref().unwrap_or_default());
        got
    }
}

// MARK: X (Twitter)

fn fetch_x(seed: &Post, net: &dyn Net) -> Post {
    let Some(id) = seed.tweet_id() else {
        return seed.clone();
    };
    // 1. Primary: fxtwitter public API (rich metadata: avatar, verified badge, full text, media, timestamp).
    if let Some(post) = fetch_fxtwitter(seed, id, net) {
        return post;
    }
    // 2. Fallback: vxtwitter public API.
    if let Some(post) = fetch_vxtwitter(seed, id, net) {
        return post;
    }
    // 3. Fallback: official Twitter oEmbed endpoint.
    if let Some(post) = fetch_x_oembed(seed, net) {
        return post;
    }
    seed.clone()
}

fn fetch_fxtwitter(seed: &Post, id: &str, net: &dyn Net) -> Option<Post> {
    let api = format!("https://api.fxtwitter.com/status/{id}");
    let reply = net.ask(Ask::get(api, 10.0).most(JSON_LIMIT).head("User-Agent", BOT_UA).head("Accept", "application/json")).ok()?;
    if reply.status != 200 {
        return None;
    }
    let root = reply.json();
    let tweet = root.get("tweet")?;
    let author = tweet.get("author");
    let name = str_at(author, "name");
    let handle = str_at(author, "screen_name").if_empty(|| seed.handle.clone());
    let verified = author
        .and_then(|a| a.get("verification"))
        .and_then(|v| v.get("verified"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let avatar = str_at(author, "avatar_url").filter_https();
    let media = tweet
        .get("media")
        .and_then(|m| {
            m.get("photos")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(|p| p.get("url"))
                .and_then(Value::as_str)
                .or_else(|| {
                    m.get("videos")
                        .and_then(Value::as_array)
                        .and_then(|a| a.first())
                        .and_then(|v| v.get("thumbnail_url"))
                        .and_then(Value::as_str)
                })
                .or_else(|| {
                    m.get("all")
                        .and_then(Value::as_array)
                        .and_then(|a| a.first())
                        .and_then(|x| x.get("thumbnail_url").or_else(|| x.get("url")))
                        .and_then(Value::as_str)
                })
        })
        .unwrap_or("")
        .to_owned()
        .filter_https();
    let text = clean_post_text(tweet.get("text").and_then(Value::as_str).unwrap_or(""));
    let date = tweet
        .get("created_timestamp")
        .and_then(Value::as_i64)
        .and_then(epoch_to_iso)
        .or_else(|| tweet.get("created_at").and_then(Value::as_str).and_then(twitter_date_to_iso))
        .unwrap_or_default();
    if name.is_empty() && text.is_empty() {
        return None;
    }
    Some(Post {
        network: Network::X,
        url: seed.url.clone(),
        author: name,
        handle,
        verified,
        date,
        text,
        avatar,
        media,
        loading: false,
        ready: true,
    })
}

fn fetch_vxtwitter(seed: &Post, id: &str, net: &dyn Net) -> Option<Post> {
    let who = if seed.handle.is_empty() { "i" } else { &seed.handle };
    let api = format!("https://api.vxtwitter.com/{who}/status/{id}");
    let reply = net.ask(Ask::get(api, 10.0).most(JSON_LIMIT).head("User-Agent", BOT_UA).head("Accept", "application/json")).ok()?;
    if reply.status != 200 {
        return None;
    }
    let root = reply.json();
    let name = root.get("user_name").and_then(Value::as_str).unwrap_or("").trim().to_owned();
    let handle = root.get("user_screen_name").and_then(Value::as_str).unwrap_or("").trim().to_owned().if_empty(|| seed.handle.clone());
    let avatar = root.get("user_profile_image_url").and_then(Value::as_str).unwrap_or("").to_owned().filter_https();
    let text = clean_post_text(root.get("text").and_then(Value::as_str).unwrap_or(""));
    let date = root
        .get("date_epoch")
        .and_then(Value::as_i64)
        .and_then(epoch_to_iso)
        .or_else(|| root.get("date").and_then(Value::as_str).and_then(twitter_date_to_iso))
        .unwrap_or_default();
    let media = root
        .get("media_extended")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|m| m.get("thumbnail_url").or_else(|| m.get("url")))
        .and_then(Value::as_str)
        .or_else(|| root.get("mediaURLs").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_str))
        .unwrap_or("")
        .to_owned()
        .filter_https();
    if name.is_empty() && text.is_empty() {
        return None;
    }
    Some(Post {
        network: Network::X,
        url: seed.url.clone(),
        author: name,
        handle,
        verified: false,
        date,
        text,
        avatar,
        media,
        loading: false,
        ready: true,
    })
}

fn fetch_x_oembed(seed: &Post, net: &dyn Net) -> Option<Post> {
    let encoded: String = url::form_urlencoded::byte_serialize(seed.url.as_bytes()).collect();
    let api = format!("https://publish.twitter.com/oembed?omit_script=true&url={encoded}");
    let reply = net.ask(Ask::get(api, 10.0).most(JSON_LIMIT).head("User-Agent", BOT_UA).head("Accept", "application/json")).ok()?;
    if reply.status != 200 {
        return None;
    }
    let root = reply.json();
    let author = root.get("author_name").and_then(Value::as_str).unwrap_or("").trim().to_owned();
    let handle = root
        .get("author_url")
        .and_then(Value::as_str)
        .and_then(|u| u.trim_end_matches('/').rsplit('/').next())
        .unwrap_or("")
        .to_owned()
        .if_empty(|| seed.handle.clone());
    let html = root.get("html").and_then(Value::as_str).unwrap_or("");
    let text = extract_oembed_paragraph(html);
    if author.is_empty() && text.is_empty() {
        return None;
    }
    Some(Post {
        network: Network::X,
        url: seed.url.clone(),
        author,
        handle,
        verified: false,
        date: String::new(),
        text,
        avatar: String::new(),
        media: String::new(),
        loading: false,
        ready: true,
    })
}

// MARK: Instagram

fn fetch_instagram(seed: &Post, net: &dyn Net) -> Post {
    if let Some(url) = open(&seed.url) {
        // 1. Open Graph with Meta crawler User-Agent (returns og:title, og:description, og:image on public posts).
        if let Ok(reply) = net.ask(Ask::get(url.as_str(), 10.0).start(HTML_LIMIT).head("User-Agent", META_UA).head("Accept", "text/html,*/*;q=0.5")) {
            if reply.status == 200 {
                if let Some(post) = parse_instagram_og(seed, &String::from_utf8_lossy(&reply.body)) {
                    return post;
                }
            }
        }
        // 2. Fallback: public embed/captioned endpoint.
        let embed_url = format!("{}embed/captioned/", seed.url.trim_end_matches('/').to_owned() + "/");
        if let Some(embed) = open(&embed_url) {
            if let Ok(reply) = net.ask(Ask::get(embed.as_str(), 10.0).start(HTML_LIMIT).head("User-Agent", BROWSER_UA).head("Accept", "text/html,*/*;q=0.5")) {
                if reply.status == 200 {
                    if let Some(post) = parse_instagram_embed(seed, &String::from_utf8_lossy(&reply.body)) {
                        return post;
                    }
                }
            }
        }
    }
    seed.clone()
}

fn parse_instagram_og(seed: &Post, html: &str) -> Option<Post> {
    let og = read_og(html);
    let title = og.title.trim();
    let desc = og.description.trim();
    if (title.is_empty() || title.eq_ignore_ascii_case("Instagram")) && desc.is_empty() {
        return None;
    }
    let mut author = String::new();
    let mut handle = seed.handle.clone();
    let mut text = String::new();
    let mut date = String::new();

    // Pattern A: `Name on Instagram: "caption..."` or `Name en Instagram: "caption..."`
    if let Some((who, caption)) = title.split_once(" on Instagram:").or_else(|| title.split_once(" en Instagram:")) {
        author = who.trim().to_owned();
        text = unquote(caption);
    } else if let Some((who, _)) = title.split_once(" (@") {
        author = who.trim().to_owned();
        if let Some(h) = title.split_once("(@").and_then(|(_, r)| r.split_once(')')).map(|(h, _)| h) {
            handle = h.trim().to_owned();
        }
    } else if !title.eq_ignore_ascii_case("Instagram") {
        author = title.trim_end_matches(" • Instagram").trim_end_matches(" | Instagram").trim().to_owned();
    }

    // Pattern B in og:description: `12K likes, 45 comments - handle on December 25, 2026: "caption..."`
    static IG_DESC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?s)(?:^|\s-\s)([A-Za-z0-9._]{2,30})\s+(?:on|el)\s+([^:]+):\s*(.+)$"#).expect("ig desc regex"));
    if let Some(c) = IG_DESC.captures(desc) {
        if handle.is_empty() {
            handle = c[1].trim().to_owned();
        }
        if date.is_empty() {
            date = english_date_to_iso(c[2].trim()).unwrap_or_default();
        }
        let caption = unquote(&c[3]);
        if caption.len() > text.len() {
            text = caption;
        }
    } else if text.is_empty() && !desc.is_empty() && !is_login_wall(desc) {
        text = unquote(desc);
    }

    if author.is_empty() && handle.is_empty() && text.is_empty() {
        return None;
    }
    Some(Post {
        network: Network::Instagram,
        url: seed.url.clone(),
        author: author.if_empty(|| handle.clone()),
        handle,
        verified: false,
        date,
        text: clean_post_text(&text),
        avatar: String::new(),
        media: og.image.filter_https(),
        loading: false,
        ready: true,
    })
}

fn parse_instagram_embed(seed: &Post, html: &str) -> Option<Post> {
    static USER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)class="[^"]*UsernameText[^"]*"[^>]*>(.*?)</"#).expect("ig user"));
    static CAPTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)class="[^"]*CaptionUsername[^"]*"[^>]*>.*?</[^>]+>(.*?)</div>"#).expect("ig caption"));
    static MEDIA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)<img[^>]+class="[^"]*EmbeddedMediaImage[^"]*"[^>]+src="([^"]+)""#).expect("ig media"));
    static AVATAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)<a[^>]+class="[^"]*Avatar[^"]*"[^>]*>.*?<img[^>]+src="([^"]+)""#).expect("ig avatar"));

    let handle = USER.captures(html).map(|c| strip_html(&c[1])).unwrap_or_default().if_empty(|| seed.handle.clone());
    let text = CAPTION.captures(html).map(|c| clean_post_text(&strip_html(&c[1]))).unwrap_or_default();
    let media = MEDIA.captures(html).map(|c| unescape(&c[1]).filter_https()).unwrap_or_default();
    let avatar = AVATAR.captures(html).map(|c| unescape(&c[1]).filter_https()).unwrap_or_default();
    if handle.is_empty() && text.is_empty() && media.is_empty() {
        return None;
    }
    Some(Post {
        network: Network::Instagram,
        url: seed.url.clone(),
        author: handle.clone(),
        handle,
        verified: html.contains("VerifiedSprite") || html.contains("verified_badge"),
        date: String::new(),
        text,
        avatar,
        media,
        loading: false,
        ready: true,
    })
}

// MARK: Facebook

fn fetch_facebook(seed: &Post, net: &dyn Net) -> Post {
    let Some(url) = open(&seed.url) else {
        return seed.clone();
    };
    let Ok(reply) = net.ask(Ask::get(url.as_str(), 10.0).start(HTML_LIMIT).head("User-Agent", META_UA).head("Accept", "text/html,*/*;q=0.5")) else {
        return seed.clone();
    };
    if reply.status != 200 {
        return seed.clone();
    }
    let html = String::from_utf8_lossy(&reply.body);
    parse_facebook_og(seed, &html).unwrap_or_else(|| seed.clone())
}

fn parse_facebook_og(seed: &Post, html: &str) -> Option<Post> {
    let og = read_og(html);
    let raw_title = og.title.trim();
    let raw_desc = og.description.trim();
    if is_login_wall(raw_title) || (is_login_wall(raw_desc) && raw_title.eq_ignore_ascii_case("Facebook")) {
        return None;
    }
    let title = raw_title
        .trim_end_matches(" | Facebook")
        .trim_end_matches(" - Facebook")
        .trim();
    let desc = if is_login_wall(raw_desc) { "" } else { raw_desc };
    if (title.is_empty() || title.eq_ignore_ascii_case("Facebook")) && desc.is_empty() {
        return None;
    }
    // Many public Facebook OG titles have `Author - Post excerpt...` or `Author | Post...`
    let (author, text) = if !desc.is_empty() {
        let author = title
            .split_once(" - ")
            .map(|(a, _)| a.trim())
            .filter(|a| !a.is_empty() && a.chars().count() <= 60)
            .unwrap_or(if title.eq_ignore_ascii_case("Facebook") { "" } else { title })
            .to_owned();
        (author, desc.to_owned())
    } else if let Some((a, rest)) = title.split_once(" - ") {
        (a.trim().to_owned(), rest.trim().to_owned())
    } else {
        (title.to_owned(), String::new())
    };
    Some(Post {
        network: Network::Facebook,
        url: seed.url.clone(),
        author: author.if_empty(|| seed.handle.clone()),
        handle: seed.handle.clone(),
        verified: false,
        date: String::new(),
        text: clean_post_text(&text),
        avatar: String::new(),
        media: og.image.filter_https(),
        loading: false,
        ready: true,
    })
}

// MARK: Helpers

#[derive(Default)]
struct Og {
    title: String,
    description: String,
    image: String,
}

fn read_og(html: &str) -> Og {
    static META: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)<meta\b((?:"[^"]*"|'[^']*'|[^>"'])*)>"#).expect("meta regex"));
    static ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?s)([a-zA-Z:\-]+)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#).expect("attr regex"));
    static TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<title[^>]*>(.*?)</title>").expect("title regex"));

    let mut og = Og::default();
    let mut fallback_desc = String::new();
    for m in META.captures_iter(html) {
        let mut key = String::new();
        let mut val = String::new();
        for a in ATTR.captures_iter(&m[1]) {
            let name = a[1].to_lowercase();
            let raw = a.get(2).or(a.get(3)).or(a.get(4)).map_or("", |x| x.as_str());
            if name == "property" || name == "name" {
                key = raw.to_lowercase();
            } else if name == "content" {
                val = unescape(raw);
            }
        }
        match key.as_str() {
            "og:title" if og.title.is_empty() => og.title = val,
            "og:description" if og.description.is_empty() => og.description = val,
            "og:image" if og.image.is_empty() => og.image = val,
            "twitter:title" if og.title.is_empty() => og.title = val,
            "twitter:description" if og.description.is_empty() => og.description = val,
            "twitter:image" if og.image.is_empty() => og.image = val,
            "description" if fallback_desc.is_empty() => fallback_desc = val,
            _ => {}
        }
    }
    if og.title.is_empty() {
        if let Some(c) = TITLE.captures(html) {
            og.title = unescape(&c[1]);
        }
    }
    if og.description.is_empty() {
        og.description = fallback_desc;
    }
    og
}

fn unescape(text: &str) -> String {
    static ENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&(#x?[0-9a-fA-F]{1,6}|[a-zA-Z]{2,8});").expect("ent regex"));
    ENT.replace_all(text, |c: &regex::Captures| {
        let name = &c[1];
        if let Some(num) = name.strip_prefix('#') {
            let code = num.strip_prefix(['x', 'X']).map_or_else(|| num.parse().ok(), |h| u32::from_str_radix(h, 16).ok());
            return code.and_then(char::from_u32).map(String::from).unwrap_or_default();
        }
        match name {
            "amp" => "&",
            "lt" => "<",
            "gt" => ">",
            "quot" => "\"",
            "apos" => "'",
            "nbsp" => " ",
            "mdash" => "—",
            "ndash" => "–",
            "hellip" => "…",
            "rsquo" => "’",
            "lsquo" => "‘",
            "rdquo" => "”",
            "ldquo" => "“",
            "middot" => "·",
            "bull" => "•",
            _ => return c[0].to_owned(),
        }
        .to_owned()
    })
    .into_owned()
}

fn strip_html(html: &str) -> String {
    static BR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<br\s*/?>").expect("br"));
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<[^>]*>").expect("tag"));
    let with_nl = BR.replace_all(html, "\n");
    let plain = TAG.replace_all(&with_nl, "");
    unescape(&plain).trim().to_owned()
}

fn extract_oembed_paragraph(html: &str) -> String {
    static P: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<p[^>]*>(.*?)</p>").expect("oembed p"));
    P.captures(html).map(|c| clean_post_text(&strip_html(&c[1]))).unwrap_or_default()
}

fn clean_post_text(text: &str) -> String {
    static TCO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*https://t\.co/[A-Za-z0-9]+$").expect("tco"));
    let text = unescape(text).replace("\r\n", "\n");
    let text = TCO.replace(&text, "");
    text.trim().to_owned()
}

fn unquote(text: &str) -> String {
    text.trim()
        .trim_matches(['"', '“', '”', '«', '»', '\''])
        .trim()
        .to_owned()
}

fn is_login_wall(text: &str) -> bool {
    let low = text.to_lowercase();
    low.contains("log in or sign up to view")
        || low.contains("log in to facebook")
        || low.contains("inicia sesión en facebook")
        || low.contains("iniciar sesión")
        || low.contains("login • instagram")
        || low == "log in"
        || low == "sign up"
}

fn epoch_to_iso(secs: i64) -> Option<String> {
    chrono::DateTime::from_timestamp(secs, 0).map(|dt| dt.format("%Y-%m-%d").to_string())
}

fn twitter_date_to_iso(raw: &str) -> Option<String> {
    // Example: "Tue Mar 21 20:50:14 +0000 2006"
    chrono::DateTime::parse_from_str(raw, "%a %b %d %H:%M:%S %z %Y")
        .ok()
        .map(|dt| dt.format("%Y-%m-%d").to_string())
}

fn english_date_to_iso(raw: &str) -> Option<String> {
    // Example: "December 25, 2026" or "Dec 25, 2026"
    let clean = raw.trim().trim_end_matches(',');
    chrono::NaiveDate::parse_from_str(clean, "%B %d, %Y")
        .or_else(|_| chrono::NaiveDate::parse_from_str(clean, "%b %d, %Y"))
        .ok()
        .map(|d| d.format("%Y-%m-%d").to_string())
}

fn str_at(v: Option<&Value>, key: &str) -> String {
    v.and_then(|o| o.get(key)).and_then(Value::as_str).unwrap_or("").trim().to_owned()
}

trait StrExt {
    fn if_empty(self, fallback: impl FnOnce() -> String) -> String;
    fn filter_https(self) -> String;
}

impl StrExt for String {
    fn if_empty(self, fallback: impl FnOnce() -> String) -> String {
        if self.is_empty() { fallback() } else { self }
    }
    fn filter_https(self) -> String {
        if open(&self).is_some() { self } else { String::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Done, net::Reply};
    use std::sync::Mutex;

    struct Fake(Mutex<Vec<String>>, Box<dyn Fn(&str) -> Reply + Send + Sync>);
    impl Net for Fake {
        fn ask(&self, ask: Ask) -> Done<Reply> {
            self.0.lock().unwrap().push(ask.url.clone());
            Ok((self.1)(&ask.url))
        }
    }

    fn shelf(name: &str) -> Shelf {
        let home = std::env::temp_dir().join(format!("bruh-social-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        Shelf::new(&home)
    }

    #[test]
    fn resolves_x_post_via_fxtwitter_and_caches_it() {
        let body = r#"{
            "code": 200,
            "tweet": {
                "text": "Reset lands before 1pm PST today. Hope you have a fabulous day.",
                "created_timestamp": 1798156800,
                "author": {
                    "name": "Tibo",
                    "screen_name": "thsottiaux",
                    "avatar_url": "https://pbs.twimg.com/profile_images/1/avatar.jpg",
                    "verification": { "verified": true, "type": "individual" }
                },
                "media": { "photos": [{ "url": "https://pbs.twimg.com/media/abc.jpg" }] }
            }
        }"#;
        let net = Fake(
            Mutex::default(),
            Box::new(move |url| {
                if url.contains("api.fxtwitter.com/status/2004261909033562246") {
                    Reply { status: 200, body: body.as_bytes().to_vec() }
                } else {
                    Reply { status: 404, body: vec![] }
                }
            }),
        );
        let s = shelf("x-fx");
        let seed = bruh_core::social::parse_url("https://x.com/thsottiaux/status/2004261909033562246").unwrap();
        let got = s.fetch(&seed, &net);
        assert!(got.ready);
        assert_eq!(got.author, "Tibo");
        assert_eq!(got.handle, "thsottiaux");
        assert!(got.verified);
        assert_eq!(got.date, "2026-12-25");
        assert_eq!(got.text, "Reset lands before 1pm PST today. Hope you have a fabulous day.");
        assert_eq!(got.avatar, "https://pbs.twimg.com/profile_images/1/avatar.jpg");
        assert_eq!(got.media, "https://pbs.twimg.com/media/abc.jpg");

        // Second fetch hits disk cache without another network call.
        let cached = s.fetch(&seed, &net);
        assert_eq!(cached, got);
        assert_eq!(net.0.lock().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(s.folder.parent().unwrap());
    }

    #[test]
    fn falls_back_to_oembed_when_fx_and_vx_fail() {
        let oembed = r#"{"author_name":"jack","author_url":"https://x.com/jack","html":"<blockquote class=\"twitter-tweet\"><p lang=\"en\">just setting up my twttr</p></blockquote>"}"#;
        let net = Fake(
            Mutex::default(),
            Box::new(move |url| {
                if url.starts_with("https://publish.twitter.com/oembed") {
                    Reply { status: 200, body: oembed.as_bytes().to_vec() }
                } else {
                    Reply { status: 503, body: vec![] }
                }
            }),
        );
        let s = shelf("x-oembed");
        let seed = bruh_core::social::parse_url("https://x.com/jack/status/20").unwrap();
        let got = s.fetch(&seed, &net);
        assert!(got.ready);
        assert_eq!(got.author, "jack");
        assert_eq!(got.text, "just setting up my twttr");
        let _ = std::fs::remove_dir_all(s.folder.parent().unwrap());
    }

    #[test]
    fn parses_instagram_og_and_handles_private_fallback() {
        let html = r#"<html><head>
            <meta property="og:title" content="OpenAI on Instagram: &quot;Building the future&quot;" />
            <meta property="og:description" content="42K likes, 310 comments - openai on December 25, 2026: &quot;Building the future together.&quot;" />
            <meta property="og:image" content="https://scontent.cdninstagram.com/v/photo.jpg" />
        </head></html>"#;
        let seed = bruh_core::social::parse_url("https://www.instagram.com/p/C8v1J2xS1aB/").unwrap();
        let parsed = parse_instagram_og(&seed, html).unwrap();
        assert!(parsed.ready);
        assert_eq!(parsed.author, "OpenAI");
        assert_eq!(parsed.handle, "openai");
        assert_eq!(parsed.date, "2026-12-25");
        assert_eq!(parsed.text, "Building the future together.");
        assert_eq!(parsed.media, "https://scontent.cdninstagram.com/v/photo.jpg");

        let blocked = r#"<html><head><title>Instagram</title><meta property="og:title" content="Instagram" /></head></html>"#;
        assert!(parse_instagram_og(&seed, blocked).is_none());
    }

    #[test]
    fn parses_facebook_og_and_ignores_login_wall() {
        let html = r#"<html><head>
            <meta property="og:title" content="Mark Zuckerberg - New release today | Facebook" />
            <meta property="og:description" content="Excited to share our latest update with everyone." />
            <meta property="og:image" content="https://scontent.xx.fbcdn.net/photo.jpg" />
        </head></html>"#;
        let seed = bruh_core::social::parse_url("https://www.facebook.com/zuck/posts/10115794132245541").unwrap();
        let parsed = parse_facebook_og(&seed, html).unwrap();
        assert!(parsed.ready);
        assert_eq!(parsed.author, "Mark Zuckerberg");
        assert_eq!(parsed.text, "Excited to share our latest update with everyone.");
        assert_eq!(parsed.media, "https://scontent.xx.fbcdn.net/photo.jpg");

        let wall = r#"<html><head><meta property="og:title" content="Log in or sign up to view" /></head></html>"#;
        assert!(parse_facebook_og(&seed, wall).is_none());
    }
}
