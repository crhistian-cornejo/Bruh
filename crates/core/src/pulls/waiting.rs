//! The few open pull requests and issues of a project that fit in a widget: first what waits for the user, then the last moved.
use super::{Repo, Trouble, nodes, number, question, repo_of};
use crate::review;
use serde_json::Value;
use std::{collections::HashSet, path::Path};

/// How many of each.
pub const MOST: usize = 5;
/// The longest title, in characters: a widget has one or two lines for it.
const TITLE: usize = 160;

/// One of them. Its body is never asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Topic { pub number: u64, pub title: String, /// The user is asked to review it, or it is assigned to them.
    pub asked: bool }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Waiting { pub repo: Repo, pub pulls: Vec<Topic>, pub issues: Vec<Topic> }

/// One question for all. The searches bring what waits for the user, however long ago it moved.
const QUERY: &str = "query($owner: String!, $name: String!, $review: String!, $pulls: String!, $issues: String!) {
  repository(owner: $owner, name: $name) {
    nameWithOwner
    pullRequests(states: OPEN, first: 5, orderBy: {field: UPDATED_AT, direction: DESC}) { nodes { ...OfPull } }
    issues(states: OPEN, first: 5, orderBy: {field: UPDATED_AT, direction: DESC}) { nodes { ...OfIssue } }
  }
  review: search(query: $review, type: ISSUE, first: 5) { nodes { ...OfPull } }
  pulls: search(query: $pulls, type: ISSUE, first: 5) { nodes { ...OfPull } }
  issues: search(query: $issues, type: ISSUE, first: 5) { nodes { ...OfIssue } }
}
fragment OfPull on PullRequest { number title state }
fragment OfIssue on Issue { number title state }";

/// A title written by anyone: in one line, with no characters that only give orders, and with what looks like a key covered.
fn plain(title: &str) -> String {
    // The marks that turn the direction of the text would also turn what the widget writes beside it.
    let shown: String = title.chars().map(|c| if c.is_control() { ' ' } else { c }).filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect();
    review::veiled(&shown.split_whitespace().collect::<Vec<_>>().join(" ")).chars().take(TITLE).collect()
}
fn pick<'a>(asked: impl Iterator<Item = &'a Value>, latest: impl Iterator<Item = &'a Value>) -> Vec<Topic> {
    let mut seen = HashSet::new();
    asked.map(|v| (v, true)).chain(latest.map(|v| (v, false)))
        // The search takes a while to know that one was closed.
        .filter(|(v, _)| v["state"] == "OPEN" && number(&v["number"]) > 0 && seen.insert(number(&v["number"])))
        .take(MOST).map(|(v, asked)| Topic { number: number(&v["number"]), title: plain(v["title"].as_str().unwrap_or("")), asked }).collect()
}
fn parse(answer: &Value, repo: &Repo) -> Result<Waiting, Trouble> {
    let data = &answer["data"];
    let here = &data["repository"];
    if !here["nameWithOwner"].as_str().is_some_and(|name| name.eq_ignore_ascii_case(&repo.slug())) { return Err(Trouble::NoRepo); }
    Ok(Waiting {
        repo: repo.clone(),
        pulls: pick(nodes(&data["review"]).chain(nodes(&data["pulls"])), nodes(&here["pullRequests"])),
        issues: pick(nodes(&data["issues"]), nodes(&here["issues"])),
    })
}
/// Those of the repository of this folder, the same one its page shows. Only of github.com: the widget opens them there.
pub fn waiting(folder: &Path) -> Result<Waiting, Trouble> {
    let repo = repo_of(folder)?;
    if repo.host != "github.com" { return Err(Trouble::NoRepo); }
    let search = |what: &str| format!("repo:{} is:open {what} sort:updated-desc", repo.slug());
    let more = [("review", search("is:pr review-requested:@me")), ("pulls", search("is:pr assignee:@me")), ("issues", search("is:issue assignee:@me"))];
    parse(&question(folder, &repo, QUERY, &more)?, &repo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn repo() -> Repo { Repo { host: "github.com".into(), owner: "acme".into(), name: "tienda".into() } }
    fn one(n: u64) -> Value { json!({"number": n, "title": format!("Número {n}"), "state": "OPEN"}) }
    fn all(numbers: &[u64]) -> Value { json!({"nodes": numbers.iter().map(|n| one(*n)).collect::<Vec<_>>()}) }
    fn told(topics: &[Topic]) -> Vec<(u64, bool)> { topics.iter().map(|t| (t.number, t.asked)).collect() }

    #[test]
    fn what_waits_for_the_user_goes_first_and_nothing_twice() {
        let answer = json!({"data": {
            "repository": {"nameWithOwner": "Acme/Tienda", "pullRequests": all(&[9, 8, 7, 6, 5]), "issues": all(&[20, 19])},
            "review": all(&[3, 8]), "pulls": all(&[3, 2]), "issues": all(&[11, 19]),
        }});
        let found = parse(&answer, &repo()).unwrap();
        assert_eq!(told(&found.pulls), [(3, true), (8, true), (2, true), (9, false), (7, false)]);
        assert_eq!(told(&found.issues), [(11, true), (19, true), (20, false)]);
        assert_eq!(found.repo.slug(), "acme/tienda");
    }
    #[test]
    fn only_open_ones_of_this_repository_pass() {
        let closed = json!({"nodes": [{"number": 4, "title": "Vieja", "state": "CLOSED"}, {"number": 5, "title": "Unida", "state": "MERGED"}, null, {}]});
        let answer = |name: Value| json!({"data": {"repository": {"nameWithOwner": name, "pullRequests": closed, "issues": all(&[])}, "review": closed, "pulls": null, "issues": {"nodes": []}}});
        assert_eq!(parse(&answer(json!("acme/tienda")), &repo()), Ok(Waiting { repo: repo(), ..Waiting::default() }));
        assert_eq!(parse(&answer(json!("acme/otra")), &repo()), Err(Trouble::NoRepo));
        assert_eq!(parse(&json!({"data": {"repository": null}}), &repo()), Err(Trouble::NoRepo));
    }
    #[test]
    fn a_title_is_one_short_line_without_keys() {
        assert_eq!(plain(" Arregla\n el\u{202e} pago\u{7} "), "Arregla el pago");
        assert_eq!(plain(&"ñ".repeat(500)).chars().count(), TITLE);
        let key = format!("ghp_{}", "a1B2".repeat(9));
        assert!(!plain(&format!("Quita {key} del código")).contains(&key));
    }
    #[test]
    fn a_folder_that_is_not_there_asks_nothing() {
        assert_eq!(waiting(Path::new("/no/existe/esta/carpeta")), Err(Trouble::NoRepo));
    }
}
