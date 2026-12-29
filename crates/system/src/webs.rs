//! What a page of the internet says of itself: its icon, its title, when it is from and the words that hold what was cited of it.
//! It only asks pages the model has already looked at, never an address that shows up in an answer: one of those could carry out what
//! the conversation knows. What is learnt is kept on disk, so an old conversation does not ask again.
use crate::net::{Ask, Net};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, ops::Range, path::{Path, PathBuf}, sync::LazyLock, time::{Duration, SystemTime}};

/// The head of a page and enough of its words.
const PAGE: usize = 700_000;
const ICON: usize = 400_000;
const WORDS: usize = 24_000;
/// The most files kept, and how long one that did not answer is left alone.
const KEPT: usize = 600;
const AGAIN: Duration = Duration::from_secs(24 * 3600);
/// Nothing of who asks nor of what for.
const AGENT: &str = "Mozilla/5.0 (compatible; Bruh/1)";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page { pub title: String, /** What it says it is about. */ pub about: String, /** «2026-03-05», or nothing. */ pub date: String, pub icons: Vec<String>, pub words: String }

/// Whether it may be asked: https, on its usual port, of a site with a public name. Never this computer nor the network of the house.
pub fn open(address: &str) -> Option<url::Url> {
    let url = url::Url::parse(address).ok().filter(|u| u.scheme() == "https" && u.port().is_none() && u.username().is_empty() && u.password().is_none())?;
    let Some(url::Host::Domain(name)) = url.host() else { return None };
    let name = name.trim_end_matches('.').to_lowercase();
    let end = name.rsplit_once('.')?.1;
    (!["local", "localhost", "internal", "lan", "home", "arpa", "test", "invalid", "onion"].contains(&end)).then_some(url)
}

fn plain(text: &str) -> String {
    static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&(#x?[0-9a-fA-F]{1,6}|[a-zA-Z]{2,8});").expect("pattern"));
    let said = CODE.replace_all(text, |c: &regex::Captures| {
        let name = &c[1];
        if let Some(number) = name.strip_prefix('#') {
            let code = number.strip_prefix(['x', 'X']).map_or_else(|| number.parse().ok(), |h| u32::from_str_radix(h, 16).ok());
            return code.and_then(char::from_u32).map(String::from).unwrap_or_default();
        }
        match name { "amp" => "&", "lt" => "<", "gt" => ">", "quot" => "\"", "apos" => "'", "nbsp" => " ", "mdash" => "—", "ndash" => "–", "hellip" => "…", "rsquo" => "’", "lsquo" => "‘", "rdquo" => "”", "ldquo" => "“", "laquo" => "«", "raquo" => "»",
            "aacute" => "á", "eacute" => "é", "iacute" => "í", "oacute" => "ó", "uacute" => "ú", "ntilde" => "ñ", "euro" => "€", "middot" => "·", "bull" => "•", "copy" => "©", "trade" => "™", "times" => "×", "deg" => "°", "uuml" => "ü", "ouml" => "ö", "auml" => "ä", "ccedil" => "ç", "egrave" => "è", "agrave" => "à", "iexcl" => "¡", "iquest" => "¿", _ => return c[0].to_owned() }.to_owned()
    });
    said.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// The attributes of a tag, in lower case.
fn traits(tag: &str) -> Vec<(String, String)> {
    static ONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?s)([a-zA-Z:\-]+)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#).expect("pattern"));
    ONE.captures_iter(tag).map(|c| (c[1].to_lowercase(), plain(c.get(2).or(c.get(3)).or(c.get(4)).map_or("", |m| m.as_str())))).collect()
}
fn letters(bytes: &[u8]) -> String {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2_048)]).to_lowercase();
    // The old encodings of western pages are close enough to Latin-1, where each byte is its letter.
    if std::str::from_utf8(bytes).is_err() && (head.contains("iso-8859-1") || head.contains("windows-1252")) { return bytes.iter().map(|b| *b as char).collect(); }
    String::from_utf8_lossy(bytes).into_owned()
}

/// What the page says of itself.
pub fn read(bytes: &[u8], from: &url::Url) -> Page {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)<(meta|link)\b((?:"[^"]*"|'[^']*'|[^>"'])*)>"#).expect("pattern"));
    static TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<title[^>]*>(.*?)</title>").expect("pattern"));
    static DAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)"datePublished"\s*:\s*"(\d{4}-\d\d-\d\d)|<time[^>]+datetime\s*=\s*["'](\d{4}-\d\d-\d\d)"#).expect("pattern"));
    let html = letters(bytes);
    let (mut page, mut icons, mut own) = (Page::default(), vec![], String::new());
    for c in TAG.captures_iter(&html) {
        let all = traits(&c[2]);
        let get = |k: &str| all.iter().find(|(n, _)| n == k).map_or("", |(_, v)| v.as_str());
        if c[1].eq_ignore_ascii_case("link") {
            let rel = get("rel").to_lowercase();
            if !rel.split(' ').any(|r| r == "icon" || r.starts_with("apple-touch-icon")) || get("href").is_empty() { continue; }
            // Small ones are blurred on a sharp screen and huge ones cost more: the nearest to 64 points goes first.
            let side = get("sizes").split(['x', 'X', ' ']).next().and_then(|s| s.parse::<i32>().ok());
            let drawn = get("type").contains("svg") || get("href").split('?').next().unwrap_or("").ends_with(".svg");
            let far = if drawn { 8 } else { match side { Some(s) if s >= 48 => s - 48 + 1, Some(s) => 400 - s, None if rel.contains("apple") => 130, None => 380 } };
            if let Ok(at) = from.join(get("href")) { if open(at.as_str()).is_some() { icons.push((far, at.to_string())); } }
            continue;
        }
        let (name, said) = (if get("property").is_empty() { get("name") } else { get("property") }.to_lowercase(), get("content"));
        match name.as_str() {
            "og:title" => page.title = said.into(),
            "og:description" => page.about = said.into(),
            "description" => own = said.into(),
            "article:published_time" | "date" | "dc.date" | "citation_publication_date" if page.date.is_empty() => page.date = said.chars().take(10).collect::<String>().replace('/', "-"),
            _ => {}
        }
    }
    if page.title.is_empty() { page.title = TITLE.captures(&html).map(|c| plain(&c[1])).unwrap_or_default(); }
    if page.about.is_empty() { page.about = own; }
    if page.date.is_empty() { page.date = DAY.captures(&html).and_then(|c| c.get(1).or(c.get(2)).map(|m| m.as_str().to_owned())).unwrap_or_default(); }
    // Many journals and blogs have it in their address: /2015/05/15/.
    static PLACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/(\d{4})/(\d\d)/(\d\d)(?:/|$)").expect("pattern"));
    if page.date.is_empty() { page.date = PLACE.captures(from.path()).map(|c| format!("{}-{}-{}", &c[1], &c[2], &c[3])).unwrap_or_default(); }
    if chrono::NaiveDate::parse_from_str(&page.date, "%Y-%m-%d").is_err() { page.date.clear(); }
    icons.sort_by_key(|i| i.0);
    page.icons = icons.into_iter().map(|i| i.1).take(3).collect();
    page.words = words(&html);
    page.title = page.title.chars().take(300).collect();
    page.about = page.about.chars().take(600).collect();
    page
}
/// What is read of it, a paragraph a line.
fn words(html: &str) -> String {
    static GONE: LazyLock<Vec<Regex>> = LazyLock::new(|| ["script", "style", "noscript", "svg", "head", "nav", "footer", "form", "template"].iter().map(|t| Regex::new(&format!(r"(?is)<{t}\b[^>]*>.*?</{t}\s*>")).expect("pattern")).chain([Regex::new("(?s)<!--.*?-->").expect("pattern")]).collect());
    static BREAK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)</?(p|div|li|ul|ol|h[1-6]|br|tr|td|th|table|section|article|header|blockquote|pre|dd|dt|figcaption)\b[^>]*>").expect("pattern"));
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?s)<[^>]*>").expect("pattern"));
    let bare = GONE.iter().fold(html.to_owned(), |h, r| r.replace_all(&h, " ").into_owned());
    let bare = TAG.replace_all(&BREAK.replace_all(&bare.replace(['\n', '\r'], " "), "\n"), "").into_owned();
    // The numbers of its notes say nothing here: «2015.[23][24]».
    static NOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\d{1,3}\]").expect("pattern"));
    let bare = NOTE.replace_all(&bare, "").into_owned();
    // Menus and buttons are short; what holds a fact is a phrase.
    let mut out = String::new();
    for line in bare.lines().map(plain).filter(|l| l.chars().count() >= 40) {
        if out.len() + line.len() > WORDS { break; }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// The words that say something, without accents of case. A number or a name weighs more: it is the same in every language.
fn weighed(text: &str) -> Vec<(Range<usize>, String, f32)> {
    let mut out = vec![];
    let mut from = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        let inside = c.is_alphanumeric() || (matches!(c, '.' | ',') && from.is_some() && text[i + 1..].starts_with(|n: char| n.is_ascii_digit()) && text[..i].ends_with(|p: char| p.is_ascii_digit()));
        match (inside, from) {
            (true, None) => from = Some(i),
            (false, Some(start)) => {
                let word = &text[start..i];
                let weight = if word.contains(|c: char| c.is_ascii_digit()) { 3.0 } else if word.starts_with(char::is_uppercase) && word.chars().count() > 2 { 1.6 } else if word.chars().count() > 3 { 1.0 } else { 0.0 };
                if weight > 0.0 { out.push((start..i, word.to_lowercase().replace(',', "."), weight)); }
                from = None;
            }
            _ => {}
        }
    }
    out
}
/// The piece of the page that says what the answer says, and where in it. Nothing unless they share enough: a wrong extract is
/// worse than none, and what is shown is always the page's own words.
pub fn passage(page: &str, claim: &str) -> Option<(String, Range<usize>)> {
    let asked = weighed(claim);
    let whole: f32 = { let mut seen = HashSet::new(); asked.iter().filter(|w| seen.insert(&w.1)).map(|w| w.2).sum() };
    if whole < 2.0 { return None; }
    let mut best: Option<(f32, &str, Range<usize>)> = None;
    for line in page.lines() {
        for piece in phrases(line) {
            let said = &line[piece.clone()];
            if said.len() > 700 { continue; }
            let mut seen = HashSet::new();
            let score: f32 = weighed(said).iter().filter_map(|w| asked.iter().find(|a| a.1 == w.1).filter(|a| seen.insert(a.1.clone())).map(|a| a.2)).sum();
            if best.as_ref().is_none_or(|b| score > b.0) { best = Some((score, line, piece)); }
        }
    }
    let (score, line, piece) = best.filter(|b| b.0 >= 2.6 && b.0 / whole >= 0.34)?;
    let _ = score;
    // A very long phrase is cut, and a little of what goes around a short one is kept, to be read in its place: about six lines.
    let cut = |text: &str, most: usize| -> Option<String> { (text.chars().count() > most).then(|| { let cut: String = text.chars().take(most).collect(); format!("{}…", cut.rsplit_once(' ').map_or(cut.as_str(), |c| c.0)) }) };
    let said = &line[piece.clone()];
    if let Some(said) = cut(said, 220) { let all = 0..said.len(); return Some((said, all)); }
    let spare = 240usize.saturating_sub(said.chars().count());
    let lead: String = { let (all, most) = (line[..piece.start].chars().collect::<Vec<_>>(), (spare / 2).min(60)); if all.len() <= most { all.iter().collect() } else if most < 20 { String::new() } else { let cut: String = all[all.len() - most..].iter().collect(); format!("…{}", cut.split_once(' ').map_or(cut.as_str(), |c| c.1)) } };
    let (rest, most) = (&line[piece.end..], spare.saturating_sub(lead.chars().count()).min(90));
    let tail = match cut(rest, most) { Some(_) if most < 20 => String::new(), Some(tail) => tail, None => rest.to_owned() };
    let at = lead.len()..lead.len() + said.len();
    Some((format!("{lead}{said}{tail}"), at))
}
/// Where each phrase of a paragraph is. The dot of «3.5» or of «EE. UU.» ends none.
fn phrases(line: &str) -> Vec<Range<usize>> {
    let (mut out, mut from) = (vec![], 0);
    for (i, c) in line.char_indices() {
        let end = i + c.len_utf8();
        let next = line[end..].trim_start_matches(['"', '»', '”', ')']);
        let ends = matches!(c, '。' | '！' | '？') || matches!(c, '.' | '!' | '?') && next.starts_with(' ') && next.trim_start().starts_with(|n: char| n.is_uppercase() || !n.is_alphanumeric()) && line[from..i].chars().rev().take_while(|c| c.is_alphanumeric()).count() > 2;
        if ends && end - from > 25 { out.push(from..end); from = end + line[end..].len() - line[end..].trim_start().len(); }
    }
    if from < line.len() { out.push(from..line.len()); }
    out
}

/// What was learnt, on disk: a file for each page and one for each site's icon, under names that say nothing.
pub struct Shelf { folder: PathBuf }
impl Shelf {
    pub fn new(home: &Path) -> Shelf { Shelf { folder: home.join("webs") } }
    fn file(&self, kind: &str, name: &str) -> PathBuf {
        let name: String = Sha256::digest(name.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect();
        self.folder.join(format!("{name}.{kind}"))
    }
    /// `None`: it was never asked, or it did not answer and it is time to ask again. Empty: it did not answer a while ago.
    fn kept(&self, kind: &str, name: &str) -> Option<Vec<u8>> {
        let file = self.file(kind, name);
        let bytes = std::fs::read(&file).ok()?;
        let old = || std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|d| d > AGAIN);
        (!bytes.is_empty() || !old()).then_some(bytes)
    }
    fn keep(&self, kind: &str, name: &str, bytes: &[u8]) {
        // Without it, it is only asked again another day.
        if std::fs::create_dir_all(&self.folder).is_ok() { let _ = bruh_core::store::write(&self.file(kind, name), bytes); }
    }
    /// The oldest go when there are too many.
    pub fn tidy(&self) {
        let mut all: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(&self.folder).into_iter().flatten().flatten().filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path()))).collect();
        if all.len() <= KEPT { return; }
        all.sort();
        for (_, file) in &all[..all.len() - KEPT * 3 / 4] { let _ = std::fs::remove_file(file); }
    }
    /// The page, from here or from its site.
    pub fn page(&self, address: &str, net: &dyn Net) -> Option<Page> {
        let url = open(address)?;
        if let Some(kept) = self.kept("json", address) { return serde_json::from_slice(&kept).ok(); }
        let got = net.ask(Ask::get(url.as_str(), 12.0).start(PAGE).head("User-Agent", AGENT).head("Accept", "text/html,*/*;q=0.5")).ok().filter(|r| r.status == 200);
        let page = got.map(|r| read(&r.body, &url));
        self.keep("json", address, &page.as_ref().and_then(|p| serde_json::to_vec(p).ok()).unwrap_or_default());
        page
    }
    /// Where one of the addresses Google gives instead of the page leads. Only Google is asked, and it only knows its own.
    pub fn led(&self, address: &str, net: &dyn Net) -> Option<String> {
        let url = open(address).filter(|_| bruh_core::webs::leads(address))?;
        if let Some(kept) = self.kept("link", address) { return String::from_utf8(kept).ok().filter(|k| !k.is_empty()); }
        let found = net.ask(Ask::get(url.as_str(), 8.0).stay().head("User-Agent", AGENT)).ok().filter(|r| (300..400).contains(&r.status)).map(|r| r.text()).filter(|to| open(to).is_some());
        self.keep("link", address, found.as_deref().unwrap_or_default().as_bytes());
        found
    }
    /// The icon of the site of an address, as it came: `good` says whether it can be drawn, and the next one is tried if not.
    pub fn icon(&self, address: &str, net: &dyn Net, good: &dyn Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
        let url = open(address)?;
        let site = url.host_str()?.to_owned();
        if let Some(kept) = self.kept("icon", &site) { return Some(kept).filter(|k| !k.is_empty()); }
        let named = self.page(address, net).map(|p| p.icons).unwrap_or_default();
        let found = named.into_iter().chain([format!("https://{site}/favicon.ico")]).find_map(|at| {
            open(&at)?;
            net.ask(Ask::get(at, 8.0).most(ICON).head("User-Agent", AGENT)).ok().filter(|r| r.status == 200 && good(&r.body)).map(|r| r.body)
        });
        self.keep("icon", &site, found.as_deref().unwrap_or_default());
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Done, net::Reply};
    use std::sync::Mutex;
    const HTML: &str = r##"<html><head><meta charset="utf-8"><title>Uno &amp; dos</title>
        <link rel="stylesheet" href="/a.css"><link rel="shortcut icon" href="/small.png" sizes="16x16"><link rel="apple-touch-icon" sizes="180x180" href="/touch.png"><link rel="icon" href="https://cdn.example.com/i.svg?v=2" type="image/svg+xml"><link rel="icon" href="https://192.168.1.1/x.png">
        <meta property="og:description" content="De qu&eacute; va &#39;esto&#39; > hoy"><meta content="2026-03-05T10:00:00Z" property="article:published_time"></head>
        <body><nav><p>Un menú muy largo que no es parte de lo que dice esta página de nada</p></nav><script>var a = "<p>no soy texto de la página, soy un guion</p>";</script>
        <p>Es una introducción que no dice nada concreto. El consumo bajó un <b>27,4 %</b> en Madrid durante 2025, según el informe. Después volvió a subir.</p></body></html>"##;
    struct Fake(Mutex<Vec<String>>);
    impl Net for Fake {
        fn ask(&self, ask: Ask) -> Done<Reply> {
            self.0.lock().unwrap().push(ask.url.clone());
            Ok(match ask.url.as_str() {
                "https://example.com/n" => Reply { status: 200, body: HTML.into() },
                "https://example.com/touch.png" => Reply { status: 200, body: b"PNG".to_vec() },
                "https://cdn.example.com/i.svg?v=2" => Reply { status: 200, body: b"roto".to_vec() },
                _ => Reply { status: 404, body: vec![] },
            })
        }
    }
    fn shelf(name: &str) -> Shelf { let home = std::env::temp_dir().join(format!("bruh-webs-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&home); Shelf::new(&home) }

    #[test]
    fn reads_what_a_page_says_of_itself() {
        let page = read(HTML.as_bytes(), &open("https://example.com/n").unwrap());
        assert_eq!((page.title.as_str(), page.about.as_str(), page.date.as_str()), ("Uno & dos", "De qué va 'esto' > hoy", "2026-03-05"));
        assert_eq!(page.icons, ["https://cdn.example.com/i.svg?v=2", "https://example.com/touch.png", "https://example.com/small.png"]);
        assert_eq!(read(b"<p>Uno &middot; dos", &open("https://example.com/2015/05/15/n").unwrap()).date, "2015-05-15");
        assert!(page.words.starts_with("Es una introducción") && !page.words.contains("menú") && !page.words.contains("guion"));
    }
    #[test]
    fn only_public_sites_are_asked() {
        for no in ["http://a.com", "https://localhost/x", "https://127.0.0.1/", "https://[::1]/", "https://nas.local/", "https://router/", "https://a.com:8443/", "https://u:p@a.com/", "https://2130706433/", "file:///etc/passwd", ""] { assert!(open(no).is_none(), "{no}"); }
        assert!(open("https://doc.rust-lang.org/std/").is_some());
        let net = Fake(Mutex::default());
        assert!(shelf("cerrado").icon("https://127.0.0.1/x", &net, &|_| true).is_none() && net.0.lock().unwrap().is_empty());
    }
    #[test]
    fn only_what_google_leads_to_is_followed() {
        struct Leads(Mutex<u8>, &'static str);
        impl Net for Leads { fn ask(&self, ask: Ask) -> Done<Reply> { assert!(ask.stay); *self.0.lock().unwrap() += 1; Ok(Reply { status: 302, body: self.1.into() }) } }
        const LINK: &str = "https://vertexaisearch.cloud.google.com/grounding-api-redirect/AUZ_x==";
        let (net, kept) = (Leads(Mutex::default(), "https://a.com/x"), shelf("pasos"));
        for _ in 0..2 { assert_eq!(kept.led(LINK, &net).as_deref(), Some("https://a.com/x")); }
        assert!(kept.led("https://bit.ly/x", &net).is_none() && *net.0.lock().unwrap() == 1);
        assert!(shelf("pasos-mal").led(LINK, &Leads(Mutex::default(), "https://127.0.0.1/x")).is_none());
    }
    /// The one that cannot be drawn gives way to the next, and nothing is asked twice, not even what was not there.
    #[test]
    fn an_icon_is_asked_once() {
        let (shelf, net) = (shelf("icono"), Fake(Mutex::default()));
        for _ in 0..2 { assert_eq!(shelf.icon("https://example.com/n", &net, &|b| b == b"PNG").as_deref(), Some(&b"PNG"[..])); }
        assert_eq!(shelf.page("https://example.com/n", &net).unwrap().date, "2026-03-05");
        assert_eq!(*net.0.lock().unwrap(), ["https://example.com/n", "https://cdn.example.com/i.svg?v=2", "https://example.com/touch.png"]);
        for _ in 0..2 { assert!(shelf.icon("https://nada.com/", &net, &|_| true).is_none()); }
        assert_eq!(net.0.lock().unwrap().len(), 5);
        let _ = std::fs::remove_dir_all(shelf.folder.parent().unwrap());
    }
    #[test]
    fn the_extract_is_of_the_page_and_says_the_same() {
        let page = read(HTML.as_bytes(), &open("https://example.com/n").unwrap());
        let (said, at) = passage(&page.words, "En 2025 Madrid gastó menos: el consumo cayó un 27,4 %.").unwrap();
        assert_eq!(&said[at], "El consumo bajó un 27,4 % en Madrid durante 2025, según el informe.");
        assert!(page.words.contains(said.trim_matches('…')));
        // However long the phrase is, it fits on its card, and the light stays on it.
        let long = format!("{} Madrid gastó un 27,4 % menos en 2025 {}.", "Antes de todo esto".repeat(6), "y siguió bajando poco a poco cada mes ".repeat(8));
        let (said, at) = passage(&long, "En 2025 Madrid gastó un 27,4 % menos.").unwrap();
        assert!(said.chars().count() <= 245 && said.ends_with('…') && at == (0..said.len()));
        // In another language what they share is the numbers and the names.
        assert!(passage(&page.words, "Consumption fell 27.4% in Madrid in 2025.").is_some());
        assert!(passage(&page.words, "Los gatos duermen dieciséis horas al día en casa.").is_none() && passage("", "Madrid 2025").is_none());
    }
}
