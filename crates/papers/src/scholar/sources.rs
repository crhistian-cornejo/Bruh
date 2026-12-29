//! Who is asked and how its answer is read. Each one is a URL and a parser; the parsers are tried with answers kept in tests.
use super::{Ask, Author, FreeCopy, Work, WorkKind, keywords};
use serde_json::Value;
use std::time::Duration;

/// Each one has this long, so a slow one does not hold the rest. Crossref often takes more for the same without an address
/// to write to, which is not given.
const WAIT: Duration = Duration::from_secs(8);
const SLOWEST: Duration = Duration::from_secs(12);
/// An answer longer than this is not one.
const MOST: u64 = 12_000_000;
pub(crate) const AGENT: &str = "Bruh/0.0.1";
pub(crate) const SEMANTIC: &str = "Semantic Scholar";

const OPENALEX_FIELDS: &str = "doi,title,authorships,publication_year,publication_date,type,biblio,primary_location,best_oa_location,is_retracted,cited_by_count,abstract_inverted_index";
const SEMANTIC_FIELDS: &str = "title,authors,year,venue,publicationDate,externalIds,openAccessPdf,citationCount,abstract,publicationTypes,journal,url";

pub(crate) struct Source { pub name: &'static str, url: fn(&Ask) -> String, pub read: fn(&str) -> Option<Vec<Work>> }
/// From the most trusted record to the least: where two disagree, the first one is believed.
pub(crate) const ALL: [Source; 6] = [
    Source { name: "Crossref", url: crossref_url, read: crossref },
    Source { name: "Europe PMC", url: europe_url, read: europe },
    Source { name: "OpenAlex", url: openalex_url, read: openalex },
    Source { name: "DOAJ", url: doaj_url, read: doaj },
    Source { name: SEMANTIC, url: semantic_url, read: semantic },
    Source { name: "arXiv", url: arxiv_url, read: arxiv },
];

#[derive(Debug, PartialEq)]
pub(crate) enum Fail { Slow, Lost, Busy, Strange, /** It says that there is no such thing. */ Missing }
impl Fail {
    pub fn said(&self) -> String {
        match self {
            Fail::Slow => t!("Se acabó el tiempo."),
            Fail::Lost => t!("No hay conexión."),
            Fail::Busy => t!("Demasiadas peticiones: prueba más tarde."),
            Fail::Strange | Fail::Missing => t!("No se pudo leer su respuesta."),
        }.into()
    }
}

pub(crate) fn ask(source: &Source, ask: &Ask) -> Result<Vec<Work>, Fail> {
    let body = get(&(source.url)(ask), if source.name == "Crossref" { SLOWEST } else { WAIT })?;
    let mut works = (source.read)(&body).ok_or(Fail::Strange)?;
    works.retain(|w| !w.title.is_empty());
    Ok(works)
}
pub(crate) fn get(url: &str, wait: Duration) -> Result<String, Fail> { fetch(url, None, wait) }
/// A question that goes in the body, as the ones that are asked with a query of their own.
pub(crate) fn post(url: &str, body: &Value, wait: Duration) -> Result<String, Fail> { fetch(url, Some(body), wait) }
fn fetch(url: &str, body: Option<&Value>, wait: Duration) -> Result<String, Fail> {
    let agent: ureq::Agent = super::fetch::config(wait).max_redirects(3).build().into();
    // No error is ever shown as it comes: the address may carry a key.
    let lost = |e: ureq::Error| match e { ureq::Error::Timeout(_) => Fail::Slow, _ => Fail::Lost };
    let mut answer = match body {
        // UniProt compresses twice what is asked compressed, and says it once.
        None if url.starts_with("https://rest.uniprot.org/") => agent.get(url).header("accept-encoding", "identity").call(),
        None => agent.get(url).call(), Some(body) => agent.post(url).header("content-type", "application/json").send(body.to_string()) }.map_err(lost)?;
    match answer.status().as_u16() { 200 | 204 => {} 400 | 404 => return Err(Fail::Missing), 429 => return Err(Fail::Busy), _ => return Err(Fail::Strange) }
    answer.body_mut().with_config().limit(MOST).read_to_string().map_err(lost)
}

/// The ids of what OpenAlex relates to a DOI, or none when the work of that DOI is not the one in `front`.
pub(crate) fn relations(doi: &str, front: &str) -> Result<Option<Vec<String>>, Fail> {
    let path = doi.split('/').map(escape).collect::<Vec<_>>().join("/");
    Ok(kin(&get(&format!("https://api.openalex.org/works/doi:{path}?select=id,title,related_works"), WAIT)?, front))
}
pub(crate) fn kin(body: &str, front: &str) -> Option<Vec<String>> {
    let one: Value = serde_json::from_str(body).ok()?;
    let called = super::bare(&title(s(&one, "title")));
    if called.is_empty() || !front.contains(&called) { return None; }
    // Only what is an id goes in the next address.
    Some(list(&one["related_works"]).iter().filter_map(|w| w.as_str()?.rsplit('/').next()).filter(|id| id.len() > 1 && id.starts_with('W') && id[1..].bytes().all(|b| b.is_ascii_digit())).take(20).map(str::to_owned).collect())
}
pub(crate) fn by_id(ids: &[String], only_free: bool, years: Option<(i32, i32)>) -> Result<Vec<Work>, Fail> {
    let mut url = format!("https://api.openalex.org/works?filter=openalex:{}", ids.join("|"));
    if let Some((from, to)) = years { url += &format!(",from_publication_date:{from}-01-01,to_publication_date:{to}-12-31"); }
    if only_free { url += ",is_oa:true"; }
    openalex(&get(&format!("{url}&per_page={}&select={OPENALEX_FIELDS}", ids.len()), WAIT)?).ok_or(Fail::Strange)
}
/// What Semantic Scholar recommends to who reads that one.
pub(crate) fn recommended(doi: &str, arxiv: &str) -> Result<Vec<Work>, Fail> {
    let id = if doi.is_empty() { format!("ARXIV:{}", escape(arxiv)) } else { format!("DOI:{}", doi.split('/').map(escape).collect::<Vec<_>>().join("/")) };
    advised(&get(&format!("https://api.semanticscholar.org/recommendations/v1/papers/forpaper/{id}?limit=20&fields={SEMANTIC_FIELDS}"), WAIT)?).ok_or(Fail::Strange)
}
pub(crate) fn advised(body: &str) -> Option<Vec<Work>> {
    let mut all: Value = serde_json::from_str(body).ok()?;
    let mut works = semantic(&serde_json::json!({"data": all.get_mut("recommendedPapers")?.take()}).to_string())?;
    works.retain(|w| !w.title.is_empty());
    Some(works)
}

/// For a value of a query or a piece of a path.
pub(crate) fn escape(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// Without the signs a search engine would read as orders.
fn plain(query: &str) -> String {
    query.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '\'' { c } else { ' ' }).collect::<String>().split_whitespace().filter(|w| !["AND", "OR", "NOT", "ANDNOT"].contains(w)).collect::<Vec<_>>().join(" ")
}

fn crossref_url(a: &Ask) -> String {
    let mut url = format!("https://api.crossref.org/works?query={}&rows={}&select=DOI,title,subtitle,author,editor,issued,container-title,volume,issue,page,article-number,publisher,type,URL,abstract,is-referenced-by-count,link,license,updated-by,group-title", escape(a.query), a.rows.min(20));
    if let Some((from, to)) = a.years { url += &format!("&filter=from-pub-date:{from},until-pub-date:{to}"); }
    url
}
fn europe_url(a: &Ask) -> String {
    let mut query = format!("({})", plain(a.query));
    if let Some((from, to)) = a.years { query += &format!(" AND PUB_YEAR:[{from} TO {to}]"); }
    if a.only_free { query += " AND OPEN_ACCESS:y"; }
    format!("https://www.ebi.ac.uk/europepmc/webservices/rest/search?query={}&format=json&resultType=core&pageSize={}", escape(&query), a.rows)
}
fn openalex_url(a: &Ask) -> String {
    let mut url = format!("https://api.openalex.org/works?search={}&per_page={}&select={OPENALEX_FIELDS}", escape(&plain(a.query)), a.rows);
    let mut filter = vec![];
    if let Some((from, to)) = a.years { filter.push(format!("from_publication_date:{from}-01-01,to_publication_date:{to}-12-31")); }
    if a.only_free { filter.push("is_oa:true".into()); }
    if !filter.is_empty() { url += &format!("&filter={}", filter.join(",")); }
    if let Some(key) = a.key { url += &format!("&api_key={}", escape(key)); }
    url
}
fn doaj_url(a: &Ask) -> String {
    let mut query = plain(a.query);
    if let Some((from, to)) = a.years { query += &format!(" AND bibjson.year:[{from} TO {to}]"); }
    format!("https://doaj.org/api/search/articles/{}?pageSize={}", escape(&query), a.rows)
}
fn semantic_url(a: &Ask) -> String {
    let mut url = format!("https://api.semanticscholar.org/graph/v1/paper/search?query={}&limit={}&fields={SEMANTIC_FIELDS}", escape(&plain(a.query)), a.rows);
    if let Some((from, to)) = a.years { url += &format!("&year={from}-{to}"); }
    if a.only_free { url += "&openAccessPdf"; }
    url
}
fn arxiv_url(a: &Ask) -> String {
    let mut query = keywords(a.query).iter().take(8).map(|w| format!("all:{w}")).collect::<Vec<_>>().join(" AND ");
    if let Some((from, to)) = a.years { query += &format!(" AND submittedDate:[{from}01010000 TO {to}12312359]"); }
    format!("https://export.arxiv.org/api/query?search_query={}&max_results={}&sortBy=relevance", escape(&query), a.rows)
}

// Reading.

/// Plain words out of what may carry tags and entities.
pub(crate) fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        // A «<» that is not a tag, as in «p < 0.05», stays.
        if c == '<' && rest[1..].starts_with(|n: char| n.is_ascii_alphabetic() || n == '/' || n == '!') && let Some(end) = rest.find('>') {
            let tag = rest[1..end].trim_start_matches('/').split([' ', '/']).next().unwrap_or("").to_ascii_lowercase();
            // Tags inside a word, such as H<sub>2</sub>O, leave no gap.
            if !["i", "b", "em", "sub", "sup", "scp", "italic", "bold", "span", "mml:math", "mml:mi", "mml:mn", "mml:mo", "mml:mrow", "mml:msub", "mml:msup"].contains(&tag.as_str()) { out.push(' '); }
            rest = &rest[end + 1..];
            continue;
        }
        if c == '&' && let Some(end) = rest.find(';').filter(|n| *n <= 8) {
            let name = &rest[1..end];
            let found = match name { "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), "nbsp" => Some(' '),
                _ => name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")).and_then(|n| u32::from_str_radix(n, 16).ok()).or_else(|| name.strip_prefix('#').and_then(|n| n.parse().ok())).and_then(char::from_u32) };
            if let Some(found) = found { out.push(found); rest = &rest[end + 1..]; continue; }
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn title(text: &str) -> String {
    let t = clean(text);
    if t.ends_with('.') && !t.ends_with("..") && !t.ends_with("etc.") && !t.ends_with(".).") { t[..t.len() - 1].trim_end().into() } else { t }
}
/// Long enough to know what it is about.
fn summary(text: &str) -> String {
    let all = clean(text);
    let all = ["Abstract ", "ABSTRACT ", "Summary ", "Resumen ", "RESUMEN "].iter().find_map(|head| all.strip_prefix(head)).unwrap_or(&all);
    if all.chars().count() > 1500 { format!("{}…", all.chars().take(1499).collect::<String>()) } else { all.into() }
}
pub(crate) fn doi(text: &str) -> String {
    let t = text.trim();
    let t = t.find("10.").map_or("", |at| &t[at..]);
    if t.contains('/') { t.to_string() } else { String::new() }
}
/// The id without its version: `2101.00001`, `hep-th/9901001`.
pub(crate) fn arxiv_id(text: &str) -> String {
    let t = text.trim().rsplit("/abs/").next().unwrap_or("").trim_start_matches("arXiv:");
    let t = match t.rfind('v') { Some(at) if at > 0 && t[at + 1..].chars().all(|c| c.is_ascii_digit()) && at + 1 < t.len() => &t[..at], _ => t };
    t.to_string()
}
/// Where nothing legal comes from, whoever says it.
const PIRATES: [&str; 6] = ["sci-hub", "scihub", "libgen", "library.lol", "annas-archive", "z-lib"];
pub(crate) fn copy(url: &str, version: &str, licence: &str) -> Option<FreeCopy> {
    let url = url.trim();
    // Only https is ever fetched, and almost every site that says http answers there too.
    let url = url.strip_prefix("http://").map_or_else(|| url.to_string(), |rest| format!("https://{rest}"));
    let host = url.strip_prefix("https://")?.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    if PIRATES.iter().any(|p| host.contains(p)) { return None; }
    Some(FreeCopy { url, version: version.into(), licence: licence.into() })
}
/// A creative commons address or name, as short as it is said.
fn licence(text: &str) -> String {
    let t = text.to_ascii_lowercase();
    if let Some(at) = t.find("creativecommons.org/licenses/") { return format!("cc-{}", t[at + 29..].split('/').next().unwrap_or("")); }
    if t.contains("creativecommons.org/publicdomain/zero") { return "cc0".into(); }
    if t.starts_with("cc") { t.replace(' ', "-") } else { String::new() }
}
const PARTICLES: [&str; 17] = ["van", "von", "der", "den", "de", "del", "da", "das", "dos", "di", "du", "la", "le", "las", "los", "ter", "y"];
const GROUPS: [&str; 34] = ["organization", "organisation", "organización", "university", "universidad", "université", "institute", "instituto", "ministry", "ministerio", "association", "asociación", "consortium", "consorcio", "group", "grupo", "collaboration", "committee", "comité", "society", "sociedad", "team", "network", "foundation", "fundación", "agency", "agencia", "center", "centre", "centro", "council", "consejo", "unesco", "department"];
/// A whole name in one string. A list of given and family names is only guessed: the last word, with the particles before it.
pub(crate) fn name(full: &str) -> Author {
    let full = clean(full);
    if let Some((family, given)) = full.split_once(',') && !family.is_empty() && !given.trim().is_empty() { return Author { family: family.trim().into(), given: given.trim().into() }; }
    let words: Vec<&str> = full.split_whitespace().collect();
    let group = words.iter().any(|w| GROUPS.contains(&w.to_lowercase().as_str()));
    if words.len() < 2 || group { return Author { family: full, given: String::new() }; }
    let mut at = words.len() - 1;
    while at > 1 && PARTICLES.contains(&words[at - 1].to_lowercase().as_str()) { at -= 1; }
    Author { family: words[at..].join(" "), given: words[..at].join(" ") }
}

fn s<'a>(v: &'a Value, key: &str) -> &'a str { v[key].as_str().unwrap_or("") }
fn list<'a>(v: &'a Value) -> &'a [Value] { v.as_array().map_or(&[], Vec::as_slice) }
/// Some write numbers as text.
fn number(v: &Value) -> Option<i64> { v.as_i64().or_else(|| v.as_str()?.trim().parse().ok()) }
fn date(text: &str) -> (Option<i32>, Option<u8>, Option<u8>) {
    let mut p = text.split(['-', 'T']).map(|n| n.parse::<i32>().ok());
    let year = p.next().flatten().filter(|y| *y > 1000);
    let month = year.and(p.next().flatten()).filter(|m| (1..=12).contains(m)).map(|m| m as u8);
    let day = month.and(p.next().flatten()).filter(|d| (1..=31).contains(d)).map(|d| d as u8);
    (year, month, day)
}
fn span(first: &str, last: &str) -> String {
    let (a, b) = (first.trim(), last.trim());
    if a.is_empty() || b.is_empty() || a == b { a.into() } else { format!("{a}-{b}") }
}

pub(crate) fn crossref(body: &str) -> Option<Vec<Work>> {
    let all: Value = serde_json::from_str(body).ok()?;
    let items = all["message"]["items"].as_array()?;
    let people = |v: &Value| list(v).iter().filter_map(|p| {
        if !s(p, "family").is_empty() { Some(Author { family: clean(s(p, "family")), given: clean(s(p, "given")) }) }
        // An organisation comes as `name`.
        else { Some(s(p, "name")).filter(|n| !n.is_empty()).map(|n| Author { family: clean(n), given: String::new() }) }
    }).collect::<Vec<_>>();
    let first = |v: &Value| clean(v[0].as_str().unwrap_or(""));
    Some(items.iter().map(|r| {
        let mut name = title(&first(&r["title"]));
        let sub = title(&first(&r["subtitle"]));
        if !sub.is_empty() && !name.to_lowercase().contains(&sub.to_lowercase()) { name = format!("{}: {sub}", name.trim_end_matches(':')); }
        let parts = &r["issued"]["date-parts"][0];
        let kind = match s(r, "type") {
            "journal-article" => WorkKind::Article, "posted-content" => WorkKind::Preprint, "book" | "monograph" | "edited-book" | "reference-book" => WorkKind::Book,
            "book-chapter" | "book-section" | "book-part" | "reference-entry" => WorkKind::Chapter, "dissertation" => WorkKind::Thesis, "proceedings-article" => WorkKind::Conference, "report" => WorkKind::Report, _ => WorkKind::Other };
        let retracted = list(&r["updated-by"]).iter().any(|u| ["retraction", "withdrawal", "removal"].contains(&s(u, "type"))) || name.starts_with("RETRACTED:") || name.starts_with("WITHDRAWN:");
        let name = name.trim_start_matches("RETRACTED:").trim_start_matches("WITHDRAWN:").trim().to_string();
        let open = list(&r["license"]).iter().map(|l| (licence(s(l, "URL")), s(l, "content-version"))).find(|l| !l.0.is_empty());
        // Crossref does not say what is free: only an open licence does, and only its PDF is taken.
        let free = open.and_then(|(open, version)| list(&r["link"]).iter().find(|l| s(l, "content-type") == "application/pdf").and_then(|l| copy(s(l, "URL"), if version == "am" { "acceptedVersion" } else { "publishedVersion" }, &open)));
        Work {
            title: name, authors: people(&r["author"]), editors: people(&r["editor"]),
            year: number(&parts[0]).map(|n| n as i32), month: number(&parts[1]).map(|n| n as u8), day: number(&parts[2]).map(|n| n as u8),
            venue: if s(r, "type") == "posted-content" && first(&r["container-title"]).is_empty() { clean(s(r, "group-title")) } else { first(&r["container-title"]) },
            volume: s(r, "volume").into(), issue: s(r, "issue").into(), pages: s(r, "page").into(), article: s(r, "article-number").into(),
            publisher: clean(s(r, "publisher")), kind, doi: doi(s(r, "DOI")), url: s(r, "URL").into(), summary: summary(s(r, "abstract")),
            cited: r["is-referenced-by-count"].as_u64(), free, retracted, sources: vec!["Crossref".into()], ..Work::default()
        }
    }).collect())
}

pub(crate) fn europe(body: &str) -> Option<Vec<Work>> {
    let all: Value = serde_json::from_str(body).ok()?;
    let items = all["resultList"]["result"].as_array()?;
    Some(items.iter().map(|r| {
        let authors = list(&r["authorList"]["author"]).iter().filter_map(|p| {
            if !s(p, "lastName").is_empty() { let given = if s(p, "firstName").is_empty() { s(p, "initials") } else { s(p, "firstName") }; Some(Author { family: clean(s(p, "lastName")), given: clean(given) }) }
            else { Some(s(p, "collectiveName")).filter(|n| !n.is_empty()).map(|n| Author { family: title(n), given: String::new() }) }
        }).collect();
        let journal = &r["journalInfo"];
        let types: Vec<&str> = list(&r["pubTypeList"]["pubType"]).iter().filter_map(Value::as_str).collect();
        let preprint = s(r, "source") == "PPR";
        let is = |what: &str| types.iter().any(|t| t.eq_ignore_ascii_case(what));
        let retracted = is("Retracted Publication") || is("retracted-article") || list(&r["commentCorrectionList"]["commentCorrection"]).iter().any(|c| s(c, "type").eq_ignore_ascii_case("Retraction in"));
        let version = if preprint { "submittedVersion" } else if s(r, "authMan") == "Y" { "acceptedVersion" } else { "publishedVersion" };
        // OA is open access and F free to read; S needs a subscription.
        let mut free: Vec<FreeCopy> = list(&r["fullTextUrlList"]["fullTextUrl"]).iter().filter(|u| s(u, "documentStyle") == "pdf" && ["OA", "F"].contains(&s(u, "availabilityCode")))
            .filter_map(|u| copy(s(u, "url"), version, &licence(s(r, "license")))).collect();
        let (mut year, mut month, mut day) = date(s(r, "firstPublicationDate"));
        // The year of the issue is the one that is cited, not the day it was put online.
        if let Some(issue) = number(&journal["yearOfPublication"]).or_else(|| number(&r["pubYear"])).map(|n| n as i32) && year != Some(issue) { (year, month, day) = (Some(issue), number(&journal["monthOfPublication"]).map(|m| m as u8), None); }
        let pmc = s(r, "pmcid");
        let url = if pmc.is_empty() { format!("https://europepmc.org/article/{}/{}", s(r, "source"), s(r, "id")) } else { format!("https://europepmc.org/articles/{pmc}") };
        let publisher = &r["bookOrReportDetails"]["publisher"];
        let kind = if preprint { WorkKind::Preprint } else if s(r, "source") == "ETH" || is("Thesis") { WorkKind::Thesis } else if journal.is_object() { WorkKind::Article } else if r["bookOrReportDetails"].is_object() { WorkKind::Book } else { WorkKind::Other };
        Work {
            title: title(s(r, "title")), authors, year, month, day,
            venue: if preprint { clean(publisher.as_str().unwrap_or("")) } else { clean(s(&journal["journal"], "title")) },
            volume: s(journal, "volume").into(), issue: s(journal, "issue").into(), pages: s(r, "pageInfo").into(),
            publisher: clean(publisher.as_str().unwrap_or("")), kind, doi: doi(s(r, "doi")), url, summary: summary(s(r, "abstractText")),
            cited: r["citedByCount"].as_u64(), free: (!free.is_empty()).then(|| free.remove(0)), others: free, retracted, sources: vec!["Europe PMC".into()], ..Work::default()
        }
    }).collect())
}

pub(crate) fn openalex(body: &str) -> Option<Vec<Work>> {
    let all: Value = serde_json::from_str(body).ok()?;
    let items = all["results"].as_array()?;
    Some(items.iter().map(|r| {
        let at = &r["primary_location"];
        let source = &at["source"];
        let kind = match s(r, "type") {
            "article" | "review" | "letter" | "editorial" => if s(source, "type") == "conference" { WorkKind::Conference } else { WorkKind::Article },
            "conference-paper" | "proceedings-article" => WorkKind::Conference, "preprint" => WorkKind::Preprint, "book" => WorkKind::Book, "book-chapter" => WorkKind::Chapter, "dissertation" => WorkKind::Thesis, "report" => WorkKind::Report, _ => WorkKind::Other };
        // The summary comes as where each word goes.
        let mut words: Vec<(u64, &str)> = r["abstract_inverted_index"].as_object().map_or(vec![], |o| o.iter().flat_map(|(w, at)| list(at).iter().filter_map(move |n| Some((n.as_u64()?, w.as_str())))).collect());
        words.sort_unstable();
        let best = &r["best_oa_location"];
        let link = if s(best, "pdf_url").is_empty() { s(best, "landing_page_url") } else { s(best, "pdf_url") };
        let (mut year, month, day) = date(s(r, "publication_date"));
        year = year.or_else(|| number(&r["publication_year"]).map(|n| n as i32));
        let id = doi(s(r, "doi"));
        let biblio = &r["biblio"];
        Work {
            title: title(s(r, "title")), authors: list(&r["authorships"]).iter().map(|a| name(s(&a["author"], "display_name"))).filter(|a| !a.family.is_empty()).collect(),
            year, month, day, venue: clean(s(source, "display_name")), volume: s(biblio, "volume").into(), issue: s(biblio, "issue").into(), pages: span(s(biblio, "first_page"), s(biblio, "last_page")),
            publisher: clean(s(source, "host_organization_name")), kind,
            arxiv: id.to_ascii_lowercase().strip_prefix("10.48550/arxiv.").map(arxiv_id).unwrap_or_default(),
            url: s(at, "landing_page_url").into(), doi: id, summary: summary(&words.iter().map(|w| w.1).collect::<Vec<_>>().join(" ")),
            cited: r["cited_by_count"].as_u64(), free: copy(link, s(best, "version"), &licence(s(best, "license"))),
            retracted: r["is_retracted"].as_bool() == Some(true), sources: vec!["OpenAlex".into()], ..Work::default()
        }
    }).collect())
}

pub(crate) fn doaj(body: &str) -> Option<Vec<Work>> {
    let all: Value = serde_json::from_str(body).ok()?;
    let items = all["results"].as_array()?;
    Some(items.iter().map(|r| {
        let r = &r["bibjson"];
        let id = |kind: &str| list(&r["identifier"]).iter().find(|i| s(i, "type") == kind).map_or("", |i| s(i, "id"));
        let journal = &r["journal"];
        let link = list(&r["link"]).iter().find(|l| s(l, "type") == "fulltext").map_or("", |l| s(l, "url"));
        let doi = doi(id("doi"));
        Work {
            title: title(s(r, "title")), authors: list(&r["author"]).iter().map(|a| name(s(a, "name"))).filter(|a| !a.family.is_empty()).collect(),
            year: number(&r["year"]).map(|n| n as i32), month: number(&r["month"]).map(|n| n as u8).filter(|m| (1..=12).contains(m)),
            venue: clean(s(journal, "title")), volume: s(journal, "volume").into(), issue: s(journal, "number").into(), pages: span(s(r, "start_page"), s(r, "end_page")),
            publisher: clean(s(journal, "publisher")), kind: WorkKind::Article, url: if doi.is_empty() { link.into() } else { format!("https://doi.org/{doi}") }, doi,
            summary: summary(s(r, "abstract")),
            // Everything in DOAJ is open access.
            free: copy(link, "publishedVersion", ""), sources: vec!["DOAJ".into()], ..Work::default()
        }
    }).collect())
}

pub(crate) fn semantic(body: &str) -> Option<Vec<Work>> {
    let all: Value = serde_json::from_str(body).ok()?;
    // With nothing to give it leaves `data` out.
    if all.get("total").is_none() && all.get("data").is_none() { return None; }
    Some(list(&all["data"]).iter().map(|r| {
        let types: Vec<&str> = list(&r["publicationTypes"]).iter().filter_map(Value::as_str).collect();
        let arxiv = arxiv_id(s(&r["externalIds"], "ArXiv"));
        let venue = clean(s(r, "venue"));
        let kind = if types.contains(&"Conference") { WorkKind::Conference } else if types.contains(&"BookSection") { WorkKind::Chapter } else if types.contains(&"Book") { WorkKind::Book }
            else if venue.eq_ignore_ascii_case("arxiv.org") { WorkKind::Preprint } else if types.contains(&"JournalArticle") || types.contains(&"Review") { WorkKind::Article } else { WorkKind::Other };
        let (mut year, month, day) = date(s(r, "publicationDate"));
        if let Some(said) = number(&r["year"]).map(|n| n as i32) && year != Some(said) { year = Some(said); }
        let journal = &r["journal"];
        Work {
            title: title(s(r, "title")), authors: list(&r["authors"]).iter().map(|a| name(s(a, "name"))).filter(|a| !a.family.is_empty()).collect(),
            year, month, day, venue: if venue.eq_ignore_ascii_case("arxiv.org") { "arXiv".into() } else { venue }, volume: s(journal, "volume").trim().into(),
            pages: s(journal, "pages").split_whitespace().collect(), kind, doi: doi(s(&r["externalIds"], "DOI")), arxiv,
            url: s(r, "url").into(), summary: summary(s(r, "abstract")), cited: r["citationCount"].as_u64(),
            free: copy(s(&r["openAccessPdf"], "url"), "", &licence(s(&r["openAccessPdf"], "license"))), sources: vec![SEMANTIC.into()], ..Work::default()
        }
    }).collect())
}

/// Atom, the only one that is not JSON.
pub(crate) fn arxiv(body: &str) -> Option<Vec<Work>> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(body);
    let (mut out, mut work, mut text, mut feed) = (vec![], None::<Work>, String::new(), false);
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) => { text.clear(); match e.name().as_ref() { "feed" => feed = true, "entry" => work = Some(Work { kind: WorkKind::Preprint, venue: "arXiv".into(), sources: vec!["arXiv".into()], ..Work::default() }), _ => {} } }
            Event::Text(t) => text.push_str(&t),
            Event::GeneralRef(r) => { text.push('&'); text.push_str(&r); text.push(';'); }
            Event::End(e) => match (e.name().as_ref(), work.as_mut()) {
                ("id", Some(w)) => { w.arxiv = arxiv_id(&text); w.url = format!("https://arxiv.org/abs/{}", w.arxiv); w.free = copy(&format!("https://arxiv.org/pdf/{}", w.arxiv), "submittedVersion", ""); }
                ("title", Some(w)) => w.title = title(&text),
                ("summary", Some(w)) => w.summary = summary(&text),
                ("published", Some(w)) => (w.year, w.month, w.day) = date(text.trim()),
                ("name", Some(w)) => w.authors.push(name(&text)),
                ("arxiv:doi", Some(w)) => w.doi = doi(&text),
                ("entry", Some(_)) => {
                    let mut w = work.take()?;
                    // An error also comes as an entry, without an id of a paper.
                    if !w.url.contains("/api/errors") && !w.arxiv.contains("errors") { if w.doi.is_empty() { w.doi = format!("10.48550/arXiv.{}", w.arxiv); } out.push(w); }
                }
                _ => {}
            },
            // A self-closing link carries nothing we do not make from the id.
            Event::Eof => break,
            _ => {}
        }
    }
    feed.then_some(out)
}
