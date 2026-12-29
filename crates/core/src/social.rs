//! Social post links (X, Instagram, Facebook) attached to a user message: URL detection, normalization, prompt formatting and short dates.
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// Which social network a post belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Network {
    #[default]
    X,
    Instagram,
    Facebook,
}

impl Network {
    pub fn name(self) -> &'static str {
        match self {
            Network::X => "X",
            Network::Instagram => "Instagram",
            Network::Facebook => "Facebook",
        }
    }
}

/// A social post attached above a user message.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Post {
    pub network: Network,
    pub url: String,
    /// Display name of the author (e.g. "Tibo").
    pub author: String,
    /// Handle without leading `@` (e.g. "thsottiaux").
    pub handle: String,
    /// Whether the author carries a verified check badge.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub verified: bool,
    /// ISO date (`YYYY-MM-DD`) when known.
    pub date: String,
    /// Main text or caption of the post.
    pub text: String,
    /// Remote avatar image URL (https).
    pub avatar: String,
    /// Remote preview photo or video thumbnail URL (https).
    pub media: String,
    /// True while metadata is still being fetched (never persisted as true).
    #[serde(skip)]
    pub loading: bool,
    /// True when metadata fetch retrieved real post content.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ready: bool,
}

impl Post {
    /// Stable deduplication key across equivalent URLs (e.g. twitter.com vs x.com, query tracking params).
    pub fn key(&self) -> String {
        canonical_key(&self.url).unwrap_or_else(|| self.url.to_lowercase())
    }
    /// Short display label when author is not yet known.
    pub fn display_author(&self) -> String {
        if !self.author.is_empty() {
            return self.author.clone();
        }
        if !self.handle.is_empty() {
            return format!("@{}", self.handle);
        }
        self.network.name().to_owned()
    }
    /// Short human-readable host + path for fallback cards.
    pub fn short_url(&self) -> String {
        let bare = self
            .url
            .strip_prefix("https://")
            .or_else(|| self.url.strip_prefix("http://"))
            .unwrap_or(&self.url);
        let bare = bare.strip_prefix("www.").unwrap_or(bare).trim_end_matches('/');
        if bare.chars().count() > 54 {
            format!("{}…", bare.chars().take(53).collect::<String>())
        } else {
            bare.to_owned()
        }
    }
    /// Numeric tweet ID if this is an X / Twitter status post.
    pub fn tweet_id(&self) -> Option<&str> {
        if self.network != Network::X {
            return None;
        }
        tweet_id_from_url(&self.url)
    }
}

/// Extracts all recognized X, Instagram and Facebook post URLs from `text`, removing them cleanly
/// and returning `(posts, remaining_text)`. Preserves order and deduplicates equivalent URLs.
pub fn extract(text: &str) -> (Vec<Post>, String) {
    static URL_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"https?://[^\s<>"'\)\]]+"#).expect("url regex"));
    let mut posts: Vec<Post> = Vec::new();
    let mut keep = String::with_capacity(text.len());
    let mut last = 0usize;

    for m in URL_RE.find_iter(text) {
        let raw = m.as_str();
        let trimmed = raw.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}']);
        let end = m.start() + trimmed.len();
        if let Some(post) = parse_url(trimmed) {
            keep.push_str(&text[last..m.start()]);
            let key = post.key();
            if !posts.iter().any(|p| p.key() == key) {
                posts.push(post);
            }
            last = end;
        }
    }
    if posts.is_empty() {
        return (posts, text.to_owned());
    }
    keep.push_str(&text[last..]);

    // Collapse extra spaces on each line left behind where URLs were removed, and trim empty outer lines.
    let mut lines: Vec<String> = Vec::new();
    for line in keep.lines() {
        let collapsed = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.is_empty() {
            if !lines.is_empty() && !lines.last().is_some_and(String::is_empty) {
                lines.push(String::new());
            }
        } else {
            lines.push(collapsed);
        }
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    (posts, lines.join("\n"))
}

/// Parses a single URL if it points to a supported X, Instagram, or Facebook post/reel/video.
pub fn parse_url(raw: &str) -> Option<Post> {
    let raw = raw.trim();
    let rest = raw.strip_prefix("https://").or_else(|| raw.strip_prefix("http://"))?;
    let (host_port, tail) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host_port.split(':').next().unwrap_or("").to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let (path_only, query) = tail.split_once('?').unwrap_or((tail, ""));
    let path_only = path_only.split('#').next().unwrap_or(path_only).trim_matches('/');
    let query = query.split('#').next().unwrap_or(query);
    let segs: Vec<&str> = path_only.split('/').filter(|s| !s.is_empty()).collect();

    // 1. X / Twitter
    if matches!(
        host,
        "x.com" | "twitter.com" | "mobile.twitter.com" | "mobile.x.com" | "fxtwitter.com" | "vxtwitter.com" | "fixupx.com" | "fixvx.com"
    ) {
        // /{user}/status/{id} or /i/status/{id} or /i/web/status/{id}
        let status_idx = segs.iter().position(|&s| s.eq_ignore_ascii_case("status") || s.eq_ignore_ascii_case("statuses"))?;
        let id = *segs.get(status_idx + 1)?;
        if id.len() < 2 || !id.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let handle = if status_idx == 1 && !matches!(segs[0].to_lowercase().as_str(), "i" | "web" | "home") {
            segs[0].to_owned()
        } else {
            String::new()
        };
        let url = if handle.is_empty() {
            format!("https://x.com/i/status/{id}")
        } else {
            format!("https://x.com/{handle}/status/{id}")
        };
        return Some(Post { network: Network::X, url, handle, ..Post::default() });
    }

    // 2. Instagram
    if matches!(host, "instagram.com" | "m.instagram.com" | "instagr.am" | "ddinstagram.com") {
        // /p/{code}, /reel/{code}, /reels/{code}, /tv/{code}, or /{user}/p/{code}, /{user}/reel/{code}
        let (handle, kind, code) = match segs.as_slice() {
            [k, code, ..] if matches!(*k, "p" | "reel" | "reels" | "tv") => (String::new(), *k, *code),
            [user, k, code, ..] if matches!(*k, "p" | "reel" | "reels" | "tv") && !matches!(*user, "explore" | "accounts" | "stories" | "direct") => {
                ((*user).to_owned(), *k, *code)
            }
            _ => return None,
        };
        if code.len() < 4 || !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return None;
        }
        let norm_kind = if kind == "reels" { "reel" } else { kind };
        let url = format!("https://www.instagram.com/{norm_kind}/{code}/");
        return Some(Post { network: Network::Instagram, url, handle, ..Post::default() });
    }

    // 3. Facebook
    if matches!(host, "facebook.com" | "m.facebook.com" | "mbasic.facebook.com" | "web.facebook.com" | "fb.watch") {
        if host == "fb.watch" {
            let code = *segs.first()?;
            if code.len() < 3 {
                return None;
            }
            return Some(Post {
                network: Network::Facebook,
                url: format!("https://fb.watch/{code}/"),
                ..Post::default()
            });
        }
        let first = *segs.first()?;
        let is_post = match first {
            "share" => matches!(segs.get(1).copied(), Some("p" | "r" | "v" | "s")) && segs.get(2).is_some(),
            "reel" | "reels" => segs.get(1).is_some(),
            "permalink.php" | "story.php" | "photo.php" | "photo" => {
                query.contains("story_fbid=") || query.contains("fbid=") || query.contains("v=")
            }
            "watch" => query.contains("v=") || segs.get(1).is_some(),
            _ => {
                segs.get(1).is_some_and(|s| matches!(*s, "posts" | "videos" | "photos" | "reel" | "reels" | "permalink"))
                    && segs.get(2).is_some()
                    || (first == "groups" && segs.get(2).is_some_and(|s| matches!(*s, "posts" | "permalink")) && segs.get(3).is_some())
            }
        };
        if !is_post {
            return None;
        }
        let handle = if !matches!(
            first,
            "share" | "reel" | "reels" | "permalink.php" | "story.php" | "photo.php" | "photo" | "watch" | "groups" | "profile.php" | "p"
        ) {
            first.to_owned()
        } else {
            String::new()
        };
        let kept_query: Vec<&str> = query
            .split('&')
            .filter(|p| {
                let k = p.split('=').next().unwrap_or("");
                matches!(k, "story_fbid" | "id" | "fbid" | "v" | "set")
            })
            .collect();
        let url = if kept_query.is_empty() {
            format!("https://www.facebook.com/{path_only}")
        } else {
            format!("https://www.facebook.com/{path_only}?{}", kept_query.join("&"))
        };
        return Some(Post { network: Network::Facebook, url, handle, ..Post::default() });
    }

    None
}

pub fn tweet_id_from_url(url: &str) -> Option<&str> {
    let path = url.split('?').next().unwrap_or(url).split('#').next().unwrap_or(url);
    let mut parts = path.split('/').filter(|s| !s.is_empty());
    while let Some(seg) = parts.next() {
        if seg.eq_ignore_ascii_case("status") || seg.eq_ignore_ascii_case("statuses") {
            let id = parts.next()?;
            if id.len() >= 2 && id.bytes().all(|b| b.is_ascii_digit()) {
                return Some(id);
            }
        }
    }
    None
}

fn canonical_key(url: &str) -> Option<String> {
    let p = parse_url(url)?;
    if let Some(id) = p.tweet_id() {
        return Some(format!("x:{id}"));
    }
    Some(p.url.to_lowercase())
}

/// Formats an ISO date (`YYYY-MM-DD`) into a short label matching the reference style (`Dec 25`, `25 dic`, `12月25日`).
/// Adds the year when it differs from the current calendar year.
pub fn short_date(iso: &str) -> String {
    let head: String = iso.trim().chars().take(10).collect();
    let Ok(date) = chrono::NaiveDate::parse_from_str(&head, "%Y-%m-%d") else {
        return String::new();
    };
    use chrono::Datelike;
    let this_year = chrono::Local::now().year();
    let same_year = date.year() == this_year;
    let m = date.month().saturating_sub(1) as usize;
    let day = date.day();
    let year = date.year();
    match bruh_lang::now() {
        bruh_lang::Lang::En => {
            const EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            if same_year {
                format!("{} {day}", EN[m])
            } else {
                format!("{} {day}, {year}", EN[m])
            }
        }
        bruh_lang::Lang::Zh => {
            if same_year {
                format!("{}月{day}日", date.month())
            } else {
                format!("{year}年{}月{day}日", date.month())
            }
        }
        bruh_lang::Lang::Es => {
            const ES: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];
            if same_year {
                format!("{day} {}", ES[m])
            } else {
                format!("{day} {} {year}", ES[m])
            }
        }
    }
}

/// Formats attached social posts into clean context for the AI model.
pub fn prompt_block(posts: &[Post]) -> String {
    if posts.is_empty() {
        return String::new();
    }
    let mut out = Vec::with_capacity(posts.len());
    for post in posts {
        let mut lines = Vec::new();
        lines.push(format!("Publicación adjunta de {} ({}):", post.network.name(), post.url));
        let who = match (post.author.is_empty(), post.handle.is_empty()) {
            (false, false) => format!("{} (@{})", post.author, post.handle),
            (false, true) => post.author.clone(),
            (true, false) => format!("@{}", post.handle),
            (true, true) => String::new(),
        };
        let meta = match (who.is_empty(), post.date.is_empty()) {
            (false, false) => format!("{who} · {}", post.date),
            (false, true) => who,
            (true, false) => post.date.clone(),
            (true, true) => String::new(),
        };
        if !meta.is_empty() {
            lines.push(format!("Autor: {meta}"));
        }
        if !post.text.is_empty() {
            lines.push(format!("Texto:\n{}", post.text));
        }
        if !post.media.is_empty() {
            lines.push(format!("Imagen adjunta en el post: {}", post.media));
        }
        out.push(lines.join("\n"));
    }
    out.join("\n\n")
}

/// Generates a short conversation title when the user sends a social post without extra text.
pub fn short_title(posts: &[Post]) -> String {
    let Some(first) = posts.first() else {
        return String::new();
    };
    if !first.text.is_empty() {
        return crate::desk::title(&first.text);
    }
    if !first.handle.is_empty() {
        return tf!("Post de @{}", first.handle);
    }
    tf!("Post de {}", first.network.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_x_instagram_and_facebook_posts() {
        let x = parse_url("https://x.com/thsottiaux/status/2004261909033562246?s=20&t=abc").unwrap();
        assert_eq!(x.network, Network::X);
        assert_eq!(x.handle, "thsottiaux");
        assert_eq!(x.url, "https://x.com/thsottiaux/status/2004261909033562246");
        assert_eq!(x.tweet_id(), Some("2004261909033562246"));

        let tw = parse_url("https://mobile.twitter.com/jack/status/20").unwrap();
        assert_eq!(tw.network, Network::X);
        assert_eq!(tw.url, "https://x.com/jack/status/20");

        let ig = parse_url("https://www.instagram.com/p/C8v1J2xS1aB/?igsh=MzRlODBiNWFlZA==").unwrap();
        assert_eq!(ig.network, Network::Instagram);
        assert_eq!(ig.url, "https://www.instagram.com/p/C8v1J2xS1aB/");

        let ig_reel = parse_url("https://instagram.com/anadev/reel/AbCdEf12345/").unwrap();
        assert_eq!(ig_reel.network, Network::Instagram);
        assert_eq!(ig_reel.handle, "anadev");
        assert_eq!(ig_reel.url, "https://www.instagram.com/reel/AbCdEf12345/");

        let fb = parse_url("https://www.facebook.com/zuck/posts/10115794132245541?fbclid=xyz").unwrap();
        assert_eq!(fb.network, Network::Facebook);
        assert_eq!(fb.handle, "zuck");
        assert_eq!(fb.url, "https://www.facebook.com/zuck/posts/10115794132245541");

        let fb_share = parse_url("https://www.facebook.com/share/p/1AbCdEfG/").unwrap();
        assert_eq!(fb_share.network, Network::Facebook);

        let fb_watch = parse_url("https://fb.watch/abc12345/?mibextid=x").unwrap();
        assert_eq!(fb_watch.network, Network::Facebook);
        assert_eq!(fb_watch.url, "https://fb.watch/abc12345/");

        // Non-post profile or unrelated links should not match.
        assert!(parse_url("https://x.com/thsottiaux").is_none());
        assert!(parse_url("https://www.instagram.com/instagram/").is_none());
        assert!(parse_url("https://www.facebook.com/meta").is_none());
        assert!(parse_url("https://github.com/rust-lang/rust").is_none());
    }

    #[test]
    fn extracts_urls_and_preserves_surrounding_prompt() {
        let (posts, rest) = extract("https://x.com/thsottiaux/status/2004261909033562246?s=20");
        assert_eq!(posts.len(), 1);
        assert!(rest.is_empty());

        let (posts, rest) = extract("Resume esto porfa https://x.com/jack/status/20 y dime qué opinas");
        assert_eq!(posts.len(), 1);
        assert_eq!(rest, "Resume esto porfa y dime qué opinas");

        // Deduplicates twitter.com and x.com for the same tweet ID.
        let (posts, rest) = extract("https://twitter.com/jack/status/20\nhttps://x.com/jack/status/20");
        assert_eq!(posts.len(), 1);
        assert!(rest.is_empty());

        // Keeps non-social URLs untouched.
        let (posts, rest) = extract("Mira https://doc.rust-lang.org/std/");
        assert!(posts.is_empty());
        assert_eq!(rest, "Mira https://doc.rust-lang.org/std/");
    }

    #[test]
    fn formats_prompt_block_for_model() {
        let post = Post {
            network: Network::X,
            url: "https://x.com/thsottiaux/status/2004261909033562246".into(),
            author: "Tibo".into(),
            handle: "thsottiaux".into(),
            verified: true,
            date: "2026-12-25".into(),
            text: "Reset lands before 1pm PST today. Hope you have a fabulous day.".into(),
            ready: true,
            ..Post::default()
        };
        let block = prompt_block(&[post]);
        assert!(block.contains("Tibo (@thsottiaux) · 2026-12-25"));
        assert!(block.contains("Reset lands before 1pm PST today."));
        assert!(block.contains("https://x.com/thsottiaux/status/2004261909033562246"));
    }
}
