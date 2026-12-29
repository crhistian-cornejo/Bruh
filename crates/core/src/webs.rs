//! The pages of the internet a client looked at while it worked: what a search gave it and what it opened. Plain logic.
use crate::model::Step;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

/// A page that was looked at. The title is the one the search gave; of a page opened by its address there is none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Web { pub title: String, pub url: String, /** Only the answer names it: its client searched and did not tell what it found. */ #[serde(skip)] pub named: bool, /** The address the answer has for it, when it is one that only leads there. */ #[serde(skip)] pub link: String }
impl Web {
    pub fn new(title: &str, url: &str) -> Web { Web { title: title.trim().into(), url: url.into(), ..Web::default() } }
    /// Where its icon is asked. An address that only an answer names could carry out what the conversation knows, in its path or
    /// before its domain: of those only the front of the domain somebody registered is asked, which says nothing.
    pub fn face(&self) -> String { if self.named { format!("https://{}/", domain(&self.url)) } else { self.url.clone() } }
}
/// The part of a site that somebody registered: «rust-lang.org» of «doc.rust-lang.org».
fn domain(url: &str) -> String {
    let site = host(url).split(':').next().unwrap_or("").to_lowercase();
    let parts: Vec<&str> = site.split('.').collect();
    let shared = |p: &[&str]| p.len() > 2 && p[p.len() - 1].len() == 2 && ["co", "com", "org", "net", "gov", "gob", "edu", "ac", "or", "ne", "go"].contains(&p[p.len() - 2]);
    parts[parts.len().saturating_sub(if shared(&parts) { 3 } else { 2 })..].join(".")
}

/// What a client is told so its sources can be shown beside what they support.
pub(crate) const HINT: &str = "Cuando respondas con lo que encontraste en la web, cita cada dato justo después del punto de su frase, con un enlace Markdown cuyo texto sea solo el nombre corto del sitio: «Sale en marzo. [Reuters](https://…)». Una o dos citas por frase, solo de páginas que hayas consultado en este turno, y nunca una lista de fuentes al final: Bruh ya la enseña.";

/// The most pages kept of one search, so a conversation does not grow with what nobody will look at.
const MOST: usize = 20;

/// The pages in what a search answered, as each client tells it: Claude «Links: [{"title":…,"url":…},…]», once for each search it
/// made; OpenCode a heading that is a link for each page, or a line with its title and another with its address.
pub fn searched(said: &str) -> Vec<Web> {
    let mut all: Vec<Web> = vec![];
    for (at, _) in said.match_indices("Links: [") {
        // Titles hold brackets of their own, so it is read as what it is and not up to the next one.
        let Some(Ok(found)) = serde_json::Deserializer::from_str(&said[at + "Links: ".len()..]).into_iter::<Vec<Web>>().next() else { continue };
        all.extend(found);
    }
    if all.is_empty() {
        let mut title = "";
        for line in said.lines().map(str::trim) {
            if let Some(rest) = line.strip_prefix("## [").and_then(|r| r.strip_suffix(')')) { if let Some((t, u)) = rest.rsplit_once("](") { all.push(Web::new(t, u)); } }
            else if let Some(t) = line.strip_prefix("Title: ") { title = t; }
            else if let Some(u) = line.strip_prefix("URL: ") { all.push(Web::new(std::mem::take(&mut title), u.trim())); }
        }
    }
    once(all, MOST)
}
/// The pages in a list of values: addresses alone, or things with one and perhaps a title.
pub(crate) fn listed(all: &Value) -> Vec<Web> {
    once(all.as_array().into_iter().flatten().filter_map(|v| Some(Web::new(v["title"].as_str().unwrap_or(""), v.as_str().or(v["url"].as_str())?))), MOST)
}
/// Writes in a step that ended the pages it looked at. One that failed or was refused looked at none.
pub(crate) fn learn(step: &mut Step, said: &str) {
    if step.failed { step.webs.clear(); return; }
    match step.tool.as_str() {
        "webfetch" => step.webs = once([Web::new("", &step.detail)], 1),
        "websearch" if step.webs.is_empty() => step.webs = searched(said),
        _ => {}
    }
}
fn once(all: impl IntoIterator<Item = Web>, most: usize) -> Vec<Web> {
    let mut seen = HashSet::new();
    all.into_iter().filter(|w| is_web(&w.url) && seen.insert(key(&w.url))).take(most).collect()
}
fn is_web(url: &str) -> bool { (url.starts_with("https://") || url.starts_with("http://")) && !host(url).is_empty() }

/// Every page these steps looked at, each once, in the order they came.
pub fn consulted(steps: &[Step]) -> Vec<Web> {
    let mut all: Vec<Web> = steps.iter().flat_map(|s| s.webs.iter().cloned()).collect();
    // One opened after being found keeps the title it was found with.
    for i in 0..all.len() {
        if all[i].title.is_empty() { if let Some(t) = all.iter().find(|w| !w.title.is_empty() && key(&w.url) == key(&all[i].url)).map(|w| w.title.clone()) { all[i].title = t; } }
    }
    once(all, 200)
}

/// The pages behind an answer: the ones looked at and, when a search did not tell what it found, the ones the answer links to.
pub fn behind(steps: &[Step], text: &str) -> Vec<Web> {
    let mut all = consulted(steps);
    if !steps.iter().any(|s| s.tool == "websearch" && !s.running && !s.failed && s.webs.is_empty() && s.output.is_empty()) { return all; }
    all.extend(linked(text).map(|url| Web { url: url.into(), named: true, ..Web::default() }));
    once(all, 200)
}
/// Whether an address is one of those Google gives for what its search found: it says nothing until it is followed.
pub fn leads(url: &str) -> bool { url.starts_with("https://vertexaisearch.cloud.google.com/grounding-api-redirect/") }
/// The addresses of its links that are already whole.
fn linked(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("](http").filter_map(|(at, _)| {
        let rest = &text[at + 2..];
        // Its own brackets are part of it.
        let mut deep = 0;
        let end = rest.char_indices().find(|(_, c)| match c { '(' => { deep += 1; false } ')' if deep == 0 => true, ')' => { deep -= 1; false } c => c.is_whitespace() })?;
        (end.1 == ')').then(|| &rest[..end.0])
    })
}

/// The site of an address, without «www.».
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |r| r.1);
    let rest = rest.split(['/', '?', '#']).next().unwrap_or("");
    let rest = rest.rsplit('@').next().unwrap_or("");
    rest.strip_prefix("www.").unwrap_or(rest)
}
/// The same page written in two ways is one: without the scheme, «www.», the place inside it, the last bar or what only counts visits.
pub fn key(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |r| r.1).split('#').next().unwrap_or("");
    let (page, asked) = rest.split_once('?').unwrap_or((rest, ""));
    let site = host(url).to_lowercase();
    let path = page.find('/').map_or("", |i| &page[i..]).trim_end_matches('/');
    let asked: Vec<&str> = asked.split('&').filter(|p| !p.is_empty() && !p.starts_with("utm_")).collect();
    if asked.is_empty() { format!("{site}{path}") } else { format!("{site}{path}?{}", asked.join("&")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAID: &str = "Web search results for query: \"rust 2026\"\n\nLinks: [{\"title\":\"Rust [2026] — goals\",\"url\":\"https://blog.rust-lang.org/goals/\"},{\"title\":\"Again\",\"url\":\"http://www.blog.rust-lang.org/goals?utm_source=x#top\"},{\"title\":\"No\",\"url\":\"javascript:alert(1)\"}]\n\nRust plans…\n\nLinks: [{\"title\":\"LWN\",\"url\":\"https://lwn.net/Articles/1/\"}]\n\nREMINDER: You MUST include the sources above.";
    #[test]
    fn reads_what_a_search_gave() {
        let all = searched(SAID);
        assert_eq!(all.iter().map(|w| (w.title.as_str(), w.url.as_str())).collect::<Vec<_>>(), [("Rust [2026] — goals", "https://blog.rust-lang.org/goals/"), ("LWN", "https://lwn.net/Articles/1/")]);
        assert!(searched("Links: [] nothing").is_empty() && searched("Links: [{\"title\":").is_empty() && searched("").is_empty());
    }
    #[test]
    fn each_page_once_with_its_title() {
        let step = |title: &str, url: &str| Step { webs: vec![Web::new(title, url)], ..Step::default() };
        let all = consulted(&[step("", "https://a.com/x/"), step("La A", "https://www.a.com/x"), step("B", "https://b.com")]);
        assert_eq!(all, [Web::new("La A", "https://a.com/x/"), Web::new("B", "https://b.com")]);
    }
    #[test]
    fn a_page_by_any_of_its_names() {
        assert_eq!(key("https://www.A.com/x/?utm_source=q&id=2#p"), key("http://a.com/x?id=2"));
        assert_ne!(key("https://a.com/x?id=1"), key("https://a.com/x?id=2"));
        assert_eq!((host("https://www.a.com:443/x"), host("https://u@b.com?q")), ("a.com:443", "b.com"));
    }
    #[test]
    fn reads_what_the_others_found() {
        let two = [Web::new("Rust [1.0] | Blog", "https://a.com/x_(y)"), Web::new("B", "https://b.com")];
        assert_eq!(searched("## [Rust [1.0] | Blog](https://a.com/x_(y))\n\nDice [algo](https://no.com)\n\n## [B](https://b.com)\n## [Mal](ftp://c.com)"), two);
        assert_eq!(searched("Title: Rust [1.0] | Blog\nURL: https://a.com/x_(y)\nText: hola\n\nTitle: B\nURL: https://b.com"), two);
        assert_eq!(listed(&serde_json::json!(["https://a.com", {"type": "url", "url": "https://b.com"}, {"url": "x"}, 3])), [Web::new("", "https://a.com"), Web::new("", "https://b.com")]);
        let mut step = Step { tool: "webfetch".into(), detail: "https://a.com".into(), failed: true, webs: two.to_vec(), ..Step::default() };
        learn(&mut step, "");
        assert!(step.webs.is_empty());
        step.failed = false;
        learn(&mut step, "");
        assert_eq!(step.webs, [Web::new("", "https://a.com")]);
    }
    /// Only of a search that does not tell what it found, only whole links, and nothing they carry is asked.
    #[test]
    fn what_only_the_answer_names() {
        let step = |output: &str| Step { tool: "websearch".into(), output: output.into(), ..Step::default() };
        let text = "Uno. [A](https://dato-secreto.docs.a.com/x_(y)?q=clave) Dos. [B](https://b.co.uk/1) Tres. [C](https://c.co";
        assert!(behind(&[step("No encontró nada")], text).is_empty() && behind(&[], text).is_empty());
        let all = behind(&[step("")], text);
        assert_eq!(all.iter().map(|w| (w.url.as_str(), w.named, w.face())).collect::<Vec<_>>(), [("https://dato-secreto.docs.a.com/x_(y)?q=clave", true, "https://a.com/".to_owned()), ("https://b.co.uk/1", true, "https://b.co.uk/".to_owned())]);
        // Once opened, it is one of those looked at.
        let read = Step { tool: "webfetch".into(), webs: vec![Web::new("", "https://b.co.uk/1")], ..Step::default() };
        assert!(!behind(&[step(""), read], text)[0].named);
    }
    /// What was kept before there were pages is still read.
    #[test]
    fn an_old_step_has_none() { assert!(serde_json::from_str::<Step>(r#"{"id":"1","title":"Buscó en internet"}"#).unwrap().webs.is_empty()); }
}
