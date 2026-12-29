//! Searching on the sites people name, with the address each one has for it: the same page as writing in its box, without looking for the box.
use crate::sight;
use regex::Regex;
use std::sync::LazyLock;

pub struct Site {
    pub name: &'static str,
    others: &'static [&'static str],
    pub home: &'static str,
    /// `%Q` is what is looked for.
    search: &'static str,
}
const fn site_of(name: &'static str, others: &'static [&'static str], home: &'static str, search: &'static str) -> Site {
    Site { name, others, home, search }
}
pub const SITES: [Site; 28] = [
    site_of("YouTube", &["yutub", "you tube"], "https://www.youtube.com/", "https://www.youtube.com/results?search_query=%Q"),
    site_of("YouTube Music", &["yt music"], "https://music.youtube.com/", "https://music.youtube.com/search?q=%Q"),
    site_of("Google", &["internet", "la web", "web", "buscador"], "https://www.google.com/", "https://www.google.com/search?q=%Q"),
    site_of("Google Maps", &["maps", "mapas"], "https://www.google.com/maps", "https://www.google.com/maps/search/?api=1&query=%Q"),
    site_of("Google Drive", &["drive"], "https://drive.google.com/", "https://drive.google.com/drive/search?q=%Q"),
    site_of("Gmail", &["google mail"], "https://mail.google.com/", "https://mail.google.com/mail/u/0/#search/%Q"),
    site_of("Google Noticias", &["google news", "noticias"], "https://news.google.com/", "https://news.google.com/search?q=%Q"),
    site_of(
        "Google Traductor",
        &["traductor", "google translate"],
        "https://translate.google.com/",
        "https://translate.google.com/?sl=auto&text=%Q&op=translate",
    ),
    site_of("Amazon", &[], "https://www.amazon.com/", "https://www.amazon.com/s?k=%Q"),
    site_of("AliExpress", &["ali express"], "https://www.aliexpress.com/", "https://www.aliexpress.com/w/wholesale-%Q.html"),
    site_of("Mercado Libre", &["mercadolibre"], "https://www.mercadolibre.com/", "https://www.google.com/search?q=site%3Amercadolibre.com%20%Q"),
    site_of("eBay", &[], "https://www.ebay.com/", "https://www.ebay.com/sch/i.html?_nkw=%Q"),
    site_of("Spotify", &["spotify web"], "https://open.spotify.com/", "https://open.spotify.com/search/%Q"),
    site_of("Netflix", &[], "https://www.netflix.com/", "https://www.netflix.com/search?q=%Q"),
    site_of("Twitch", &[], "https://www.twitch.tv/", "https://www.twitch.tv/search?term=%Q"),
    site_of("TikTok", &["tik tok"], "https://www.tiktok.com/", "https://www.tiktok.com/search?q=%Q"),
    site_of("Instagram", &["insta"], "https://www.instagram.com/", "https://www.instagram.com/explore/search/keyword/?q=%Q"),
    site_of("Facebook", &["face"], "https://www.facebook.com/", "https://www.facebook.com/search/top?q=%Q"),
    site_of("X", &["twitter"], "https://x.com/", "https://x.com/search?q=%Q"),
    site_of("Reddit", &[], "https://www.reddit.com/", "https://www.reddit.com/search/?q=%Q"),
    site_of("LinkedIn", &["linked in"], "https://www.linkedin.com/", "https://www.linkedin.com/search/results/all/?keywords=%Q"),
    site_of("Pinterest", &[], "https://www.pinterest.com/", "https://www.pinterest.com/search/pins/?q=%Q"),
    site_of("GitHub", &["git hub"], "https://github.com/", "https://github.com/search?q=%Q&type=repositories"),
    site_of("Stack Overflow", &["stackoverflow"], "https://stackoverflow.com/", "https://stackoverflow.com/search?q=%Q"),
    site_of("npm", &[], "https://www.npmjs.com/", "https://www.npmjs.com/search?q=%Q"),
    site_of("Wikipedia", &["wiki"], "https://es.wikipedia.org/", "https://es.wikipedia.org/w/index.php?search=%Q"),
    site_of("DuckDuckGo", &["duck duck go"], "https://duckduckgo.com/", "https://duckduckgo.com/?q=%Q"),
    site_of("Bing", &[], "https://www.bing.com/", "https://www.bing.com/search?q=%Q"),
];
pub const WHATS: [&str; 6] = ["results", "channel", "video", "playlist", "images", "directions"];

fn plain(text: &str) -> String {
    sight::plain(text).join(" ")
}
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    host.strip_prefix("www.").unwrap_or(host)
}
/// «youtube», «YouTube.com» and «www.youtube.com/algo» are the same site.
pub fn site(name: &str) -> Option<&'static Site> {
    let mut wanted = name.to_lowercase();
    if wanted.contains('.') {
        let place = host(&wanted).to_owned();
        if let Some(exact) = SITES.iter().find(|s| host(s.home) == place) {
            return Some(exact);
        }
        wanted = place.split('.').next().unwrap_or("").to_owned();
    }
    let key = plain(&wanted);
    if key.is_empty() { None } else { SITES.iter().find(|s| plain(s.name) == key || s.others.contains(&key.as_str())) }
}
pub fn quoted(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// The address and how to call it. A site that is not known is looked for in Google, so no address is ever made up.
pub fn address(name: &str, query: &str, what: &str) -> (String, String) {
    let (name, text) = (name.trim(), query.trim());
    let known = if name.is_empty() { SITES.iter().find(|s| s.name == "Google") } else { site(name) };
    let Some(site) = known else {
        let place = if name.contains('.') && !name.contains(' ') { format!("site:{name} ") } else { format!("{name} ") };
        let told = if text.is_empty() { format!("Google, buscando «{name}»") } else { format!("Google, buscando «{text}» en {name}") };
        return (format!("https://www.google.com/search?q={}", quoted((place + text).trim())), told);
    };
    if text.is_empty() {
        return (site.home.into(), site.name.into());
    }
    let q = quoted(text);
    let link = site.search.replace("%Q", &q);
    match (site.name, what) {
        ("YouTube", "channel") => (link + "&sp=EgIQAg%253D%253D", format!("YouTube, canales de «{text}»")),
        ("YouTube", "playlist") => (link + "&sp=EgIQAw%253D%253D", format!("YouTube, listas de «{text}»")),
        ("Google", "images") => (link + "&udm=2", format!("Google, imágenes de «{text}»")),
        ("Google Maps", "directions") => {
            (format!("https://www.google.com/maps/dir/?api=1&destination={q}"), format!("Google Maps, cómo llegar a «{text}»"))
        }
        _ => (link, format!("{}, resultados de «{text}»", site.name)),
    }
}
/// The first channel, video or list in a page of results of YouTube.
pub fn first(what: &str, page: &str) -> Option<String> {
    static CHANNEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""canonicalBaseUrl":"(/(?:@|channel/|c/|user/)[^"\\?#]+)""#).unwrap());
    static VIDEO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""videoRenderer":\{"videoId":"([A-Za-z0-9_-]{11})""#).unwrap());
    static LIST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""playlistId":"(PL[A-Za-z0-9_-]+)""#).unwrap());
    // Announcements have another name, so the first one is a result.
    let (rule, start) = match what {
        "channel" => (&CHANNEL, "https://www.youtube.com"),
        "video" => (&VIDEO, "https://www.youtube.com/watch?v="),
        "playlist" => (&LIST, "https://www.youtube.com/playlist?list="),
        _ => return None,
    };
    rule.captures(page).map(|found| format!("{start}{}", &found[1]))
}
/// A page as text. Both systems bring `curl`, so nothing else travels with Bruh for this.
pub fn fetch(url: &str) -> Option<String> {
    let agent = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/19.0 Safari/605.1.15";
    let mut order = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "/usr/bin/curl" });
    order.args(["-sSfL", "--max-time", "8", "--proto", "=https", "--max-filesize", "8000000", "-A", agent, "--", url]);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut order, 0x0800_0000);
    let out = order.stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}
/// A link that only says where to go: nothing read can be hidden in it.
pub fn bare(link: &str) -> bool {
    link.chars().count() <= 120 && proper(link) && !link.contains(['?', '#']) && !link.split('/').nth(2).unwrap_or("").contains('@')
}
/// Only addresses of the web, with a host.
pub fn proper(link: &str) -> bool {
    let low = link.to_lowercase();
    let Some(rest) = low.strip_prefix("https://").or_else(|| low.strip_prefix("http://")) else { return false };
    !rest.split(['/', '?', '#']).next().unwrap_or("").is_empty()
        && !link.contains(|c: char| c.is_whitespace() || c.is_control() || c == '"' || c == '\\')
}
