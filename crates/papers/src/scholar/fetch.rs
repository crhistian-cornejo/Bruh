//! Keeping a free copy on the disk. The address comes from others, so it is only followed to public https places, what comes
//! has to be a PDF, and nothing already there is ever written over.
use super::{FreeCopy, Work, sources::{AGENT, clean}};
use crate::Done;
use std::{io::{Read, Write}, net::{IpAddr, Ipv4Addr}, path::{Path, PathBuf}, time::{Duration, Instant}};
use ureq::{config::{Config, ConfigBuilder}, http::Uri, typestate::AgentScope, unversioned::{resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver}, transport::{DefaultConnector, NextTimeout}}};

const LONG: Duration = Duration::from_secs(60);
const HEAVY: u64 = 80_000_000;
const HOPS: usize = 6;
/// The most that is read of a page to find where its PDF is.
const PAGE: u64 = 2_000_000;

pub(crate) fn config(wait: Duration) -> ConfigBuilder<AgentScope> {
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder().timeout_global(Some(wait)).http_status_as_error(false).https_only(true).user_agent(AGENT).tls_config(tls)
}

/// Whether an address is somewhere out on the internet, and not this computer or its network.
pub(crate) fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !(v.is_loopback() || v.is_private() || v.is_link_local() || v.is_broadcast() || v.is_multicast() || v.is_documentation() || a == 0 || a >= 240
                || (a == 100 && (64..128).contains(&b)) || (a == 192 && b == 0 && c == 0) || (a == 198 && (b == 18 || b == 19)))
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            let inside = |hi: u16, lo: u16| public(IpAddr::V4(Ipv4Addr::from((u32::from(hi) << 16) | u32::from(lo))));
            // The ways of writing an IPv4 address as an IPv6 one are judged by the address inside.
            if let Some(v4) = v.to_ipv4_mapped() { return public(IpAddr::V4(v4)); }
            if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] { return inside(s[6], s[7]); }
            if s[0] == 0x2002 { return inside(s[1], s[2]); }
            // Only what is given out on the internet (2000::/3), without the range kept for examples.
            (s[0] & 0xe000) == 0x2000 && !(s[0] == 0x2001 && s[1] == 0x0db8)
        }
    }
}

/// An address that may be asked for: https, to a public place. Names are judged again once turned into numbers.
pub(crate) fn allowed(url: &str) -> Option<Uri> {
    let uri: Uri = url.parse().ok()?;
    if uri.scheme_str() != Some("https") || uri.authority()?.as_str().contains('@') { return None; }
    let host = uri.host()?.trim_start_matches('[').trim_end_matches(']').trim_end_matches('.').to_ascii_lowercase();
    if let Ok(ip) = host.parse::<IpAddr>() { return public(ip).then_some(uri); }
    let last = host.rsplit('.').next()?;
    // A name of one word, or a last part made of numbers (`127.1`), is not a site of the internet.
    let local = !host.contains('.') || ["localhost", "local", "internal", "lan", "home", "arpa"].contains(&last) || last.chars().all(|c| c.is_ascii_digit()) || last.starts_with("0x");
    (!local).then_some(uri)
}

/// Turns names into numbers and refuses the ones that lead inside: it is what the connection then uses, so a name cannot
/// change its mind between the check and the call.
#[derive(Debug)]
struct Outside(DefaultResolver);
impl Resolver for Outside {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.0.resolve(uri, config, timeout)?;
        if found.iter().any(|a| !public(a.ip())) { return Err(ureq::Error::HostNotFound); }
        Ok(found)
    }
}

/// Where a redirect or a link of a page leads.
pub(crate) fn join(base: &Uri, to: &str) -> String {
    let to = to.trim();
    if to.contains("://") { return to.into(); }
    if let Some(rest) = to.strip_prefix("//") { return format!("https://{rest}"); }
    let root = format!("https://{}", base.authority().map_or("", |a| a.as_str()));
    if to.starts_with('/') { return root + to; }
    if to.starts_with('?') { return format!("{root}{}{to}", base.path()); }
    let folder = base.path().rfind('/').map_or("/", |at| &base.path()[..=at]);
    format!("{root}{folder}{to}")
}

/// The PDF a page of an open journal says is its own, in the tag made for that.
pub(crate) fn announced(page: &str) -> Option<String> {
    let low = page.to_ascii_lowercase();
    let at = low.find("citation_pdf_url")?;
    let from = low[..at].rfind('<')?;
    let tag = &page[from..from + page[from..].find('>')?];
    let value = &tag[tag.to_ascii_lowercase().find("content=")? + 8..];
    let quote = value.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let url = &value[1..1 + value[1..].find(quote)?];
    (!url.is_empty()).then(|| clean(url))
}

enum Fail { Refused, NotPdf, Heavy, Lost, Disk(String) }

/// What an address answers, following where it sends.
fn get(agent: &ureq::Agent, url: &str, until: Instant) -> Result<(Uri, ureq::Body), Fail> {
    let mut url = url.to_string();
    for _ in 0..HOPS {
        let uri = allowed(&url).ok_or(Fail::Refused)?;
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() { return Err(Fail::Lost); }
        let answer = agent.get(&url).config().timeout_global(Some(left)).build().header("Accept", "application/pdf,text/html;q=0.8,*/*;q=0.5").call().map_err(|e| match e { ureq::Error::HostNotFound => Fail::Refused, _ => Fail::Lost })?;
        match answer.status().as_u16() {
            200 => return Ok((uri, answer.into_body())),
            301 | 302 | 303 | 307 | 308 => url = join(&uri, answer.headers().get("location").and_then(|v| v.to_str().ok()).ok_or(Fail::Lost)?),
            _ => return Err(Fail::NotPdf),
        }
    }
    Err(Fail::Lost)
}

/// Writes what arrives, only if it starts as a PDF does and is not too heavy.
pub(crate) fn pour(from: &mut dyn Read, into: &Path, most: u64) -> Result<(), String> {
    let mut start = [0u8; 4];
    from.read_exact(&mut start).map_err(|_| "pdf")?;
    if &start != b"%PDF" { return Err("pdf".into()); }
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(into).map_err(|e| format!("disk {e}"))?;
    file.write_all(&start).map_err(|e| format!("disk {e}"))?;
    let (mut block, mut total) = (vec![0; 1 << 16], 4u64);
    loop {
        let n = match from.read(&mut block) { Ok(0) => break, Ok(n) => n, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue, Err(_) => return Err("lost".into()) };
        total += n as u64;
        if total > most { return Err("heavy".into()); }
        file.write_all(&block[..n]).map_err(|e| format!("disk {e}"))?;
    }
    file.flush().map_err(|e| format!("disk {e}"))
}

/// Who is told how much has come, and how much there is when the server says it.
type Tell<'a> = &'a mut dyn FnMut(u64, Option<u64>);
struct Counted<'a, R> { from: R, had: u64, all: Option<u64>, tell: Tell<'a> }
impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let n = self.from.read(into)?;
        self.had += n as u64;
        (self.tell)(self.had, self.all);
        Ok(n)
    }
}

fn attempt(agent: &ureq::Agent, url: &str, temp: &Path, until: Instant, tell: Tell) -> Result<(), Fail> {
    let mut url = url.to_string();
    // Once for the address, and once more for the PDF its page announces.
    for turn in 0..2 {
        let (at, mut body) = get(agent, &url, until)?;
        let all = body.content_length();
        let mut reader = body.as_reader();
        let mut start = vec![];
        (&mut reader).take(1024).read_to_end(&mut start).map_err(|_| Fail::Lost)?;
        if start.starts_with(b"%PDF") {
            let done = pour(&mut Counted { from: start.as_slice().chain(reader), had: 0, all, tell }, temp, HEAVY);
            if done.is_err() { let _ = std::fs::remove_file(temp); }
            return done.map_err(|why| match why.as_str() { "heavy" => Fail::Heavy, "lost" => Fail::Lost, "pdf" => Fail::NotPdf, why => Fail::Disk(why.trim_start_matches("disk ").into()) });
        }
        if turn == 1 { break; }
        reader.take(PAGE).read_to_end(&mut start).map_err(|_| Fail::Lost)?;
        url = join(&at, &announced(&String::from_utf8_lossy(&start)).ok_or(Fail::NotPdf)?);
    }
    Err(Fail::NotPdf)
}

/// Names Windows keeps for itself, with any ending.
fn reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || (stem.len() >= 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "¹", "²", "³"].contains(&&stem[3..]))
}
/// A text that is a name of a file on the Mac and on Windows, at most `letters` long and `bytes` heavy.
fn safe(text: &str, letters: usize, bytes: usize) -> String {
    let text: String = text.chars().map(|c| match c { ':' => ' ', '/' | '\\' | '|' => '-', '<' | '>' | '"' | '?' | '*' => ' ', c if c.is_control() => ' ', '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => ' ', c => c }).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    for (n, c) in text.trim_start_matches(['.', ' ']).chars().enumerate() {
        if n == letters || out.len() + c.len_utf8() > bytes { break; }
        out.push(c);
    }
    out.trim_end_matches(['.', ' ', '-', ',']).to_string()
}
/// «Autor (año) - Título.pdf».
pub fn file_name(work: &Work) -> String {
    let author = safe(&work.authors.first().map(|a| a.family.clone()).unwrap_or_default(), 40, 80);
    let year = work.year.map_or_else(|| if bruh_lang::now() == bruh_lang::Lang::Es { "s. f.".into() } else { "n.d.".into() }, |y| y.to_string());
    let head = if author.is_empty() { format!("({year})") } else { format!("{author} ({year})") };
    let title = safe(&work.title, 110usize.saturating_sub(head.chars().count()), 180usize.saturating_sub(head.len()));
    let name = if title.is_empty() { head } else { format!("{head} - {title}") };
    format!("{}{name}.pdf", if reserved(&name) { "_" } else { "" })
}

/// Puts the finished file under its name without ever writing over another. The same one already there is the one given.
pub(crate) fn settle(temp: &Path, folder: &Path, name: &str) -> std::io::Result<PathBuf> {
    let stem = name.strip_suffix(".pdf").unwrap_or(name);
    for n in 1..100 {
        let to = folder.join(if n == 1 { name.to_string() } else { format!("{stem} ({n}).pdf") });
        if to.symlink_metadata().is_ok() {
            if to.is_file() && to.metadata()?.len() == temp.metadata()?.len() && std::fs::read(&to)? == std::fs::read(temp)? { std::fs::remove_file(temp)?; return Ok(to); }
            continue;
        }
        // A second name for the same file fails if it is taken; where the disk has no such thing, it is moved.
        match std::fs::hard_link(temp, &to) {
            Ok(()) => { std::fs::remove_file(temp)?; return Ok(to); }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => { std::fs::rename(temp, &to)?; return Ok(to); }
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// Where a copy is asked for, in order. PubMed Central shows its pages to people only, and has an open store meant for programs with
/// the works whose licence lets them be passed on: that one goes first.
pub(crate) fn ways(urls: &[&str]) -> Vec<String> {
    let central = urls.iter().filter_map(|u| { let at = u.find("PMC")?; let n: String = u[at + 3..].chars().take_while(char::is_ascii_digit).collect(); (!n.is_empty()).then(|| format!("https://pmc-oa-opendata.s3.amazonaws.com/PMC{n}.1/PMC{n}.1.pdf")) });
    let mut all: Vec<String> = vec![];
    for url in central.chain(urls.iter().map(|u| u.to_string())) { if !all.contains(&url) { all.push(url); } }
    all.truncate(5);
    all
}

/// Keeps the free copy of a work in `folder`. It may take a minute: never on the thread that draws.
pub fn download(work: &Work, folder: &Path) -> Done<PathBuf> { download_telling(work, folder, &mut |_, _| ()) }
/// The same, telling how much of the PDF has come as it comes.
pub fn download_telling(work: &Work, folder: &Path, tell: Tell) -> Done<PathBuf> {
    let given: Vec<&FreeCopy> = work.free.iter().chain(&work.others).collect();
    let copies = ways(&given.iter().map(|c| c.url.as_str()).collect::<Vec<_>>());
    let Some(first) = given.first() else { return Err(t!("No hay una copia gratuita que descargar.").into()) };
    let disk = |e: String| tf!("No se pudo guardar el archivo: {error}", error = e);
    std::fs::create_dir_all(folder).map_err(|e| disk(e.to_string()))?;
    // Without a proxy: through one, the address it connects to could not be looked at.
    let agent = ureq::Agent::with_parts(config(LONG).max_redirects(0).proxy(None).build(), DefaultConnector::default(), Outside(DefaultResolver::default()));
    static TURN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let temp = folder.join(format!(".bruh-{}-{}.part", std::process::id(), TURN.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let until = Instant::now() + LONG;
    let mut worst = None;
    for copy in &copies {
        match attempt(&agent, copy, &temp, until, tell) {
            Ok(()) => return settle(&temp, folder, &file_name(work)).map_err(|e| { let _ = std::fs::remove_file(&temp); disk(e.to_string()) }),
            Err(Fail::Disk(why)) => return Err(disk(why)),
            Err(why) => { worst.get_or_insert(why); }
        }
    }
    let url = &first.url;
    Err(match worst {
        Some(Fail::Refused) => tf!("Dirección no permitida: solo enlaces https a sitios públicos. Enlace: {url}", url = url),
        Some(Fail::Heavy) => tf!("El PDF pesa más de 80 MB. Queda el enlace: {url}", url = url),
        Some(Fail::NotPdf) => tf!("No se pudo descargar: la página no entrega el PDF. Queda el enlace: {url}", url = url),
        _ => tf!("No se pudo descargar. Queda el enlace: {url}", url = url),
    })
}
