//! What happens in a repository of GitHub and can start an automation: a check that fails, a pull request or an issue that arrives.
use crate::{Done, pull, text};
use serde_json::{Value, json};
use std::{collections::HashSet, path::Path};

/// Maximum new GitHub events dispatched per poll; anything beyond stays unseen so the next poll picks it up.
pub const BATCH: usize = 3;

/// What is new since the last look. The first look only learns what there already was.
pub fn fresh(all: Vec<Value>, seen: &[String], first: bool) -> (Vec<Value>, Vec<String>) {
    fresh_limited(all, seen, first, None)
}

/// Like `fresh`, but when `limit` is `Some(max)` and `!first`, only the first `max` new events are returned and
/// marked as seen; the rest stay unseen so subsequent polls still dispatch them.
pub fn fresh_limited(all: Vec<Value>, seen: &[String], first: bool, limit: Option<usize>) -> (Vec<Value>, Vec<String>) {
    let known: HashSet<&str> = seen.iter().map(String::as_str).collect();
    let mut new = Vec::new();
    let mut picked: HashSet<String> = HashSet::new();
    let mut deferred: HashSet<String> = HashSet::new();
    if !first {
        for e in &all {
            let id = text(e, "id");
            if known.contains(id) || picked.contains(id) { continue; }
            if limit.is_some_and(|max| new.len() >= max) {
                deferred.insert(id.to_owned());
            } else {
                picked.insert(id.to_owned());
                new.push(e.clone());
            }
        }
    }
    // What was seen before stays noted: GitHub may leave it out of one answer and bring it back in the next.
    // New events deferred past `limit` stay out of `keep` so they are not lost permanently.
    let mut keep = Vec::new();
    let mut now: HashSet<String> = HashSet::new();
    for e in &all {
        let id = text(e, "id");
        if !deferred.contains(id) && now.insert(id.to_owned()) {
            keep.push(id.to_owned());
        }
    }
    for id in seen {
        if now.insert(id.clone()) {
            keep.push(id.clone());
        }
    }
    keep.truncate(400);
    (new, keep)
}
fn list(folder: &Path, args: &[&str]) -> Done<Vec<Value>> {
    serde_json::from_str(&pull::gh(folder, args)?).map_err(|_| t!("GitHub contestó algo que no entiendo.").into())
}
fn look(folder: &Path, kind: &str) -> Done<Vec<Value>> {
    let who = |row: &Value| row["author"]["login"].as_str().unwrap_or("").to_owned();
    Ok(match kind {
        "pull" => list(folder, &["pr", "list", "--limit", "40", "--json", "number,title,url,headRefName,author,isDraft,isCrossRepository"])?.iter().filter(|p| p["isDraft"] != true)
            .map(|p| json!({"id": format!("pull-{}", p["number"]), "kind": kind, "title": p["title"], "url": p["url"], "branch": p["headRefName"], "number": p["number"], "who": who(p), "foreign": p["isCrossRepository"] == true})).collect(),
        "issue" => list(folder, &["issue", "list", "--limit", "40", "--json", "number,title,url,author"])?.iter()
            .map(|p| json!({"id": format!("issue-{}", p["number"]), "kind": kind, "title": p["title"], "url": p["url"], "number": p["number"], "who": who(p)})).collect(),
        // A run tried again keeps its number, so its attempt counts too.
        "check" => list(folder, &["run", "list", "--status", "failure", "--limit", "30", "--json", "databaseId,attempt,displayTitle,workflowName,headBranch,url"])?.iter()
            .map(|r| json!({"id": format!("check-{}-{}", r["databaseId"], r["attempt"]), "kind": kind, "title": format!("{}: {}", text(r, "workflowName"), text(r, "displayTitle")), "url": r["url"], "branch": r["headBranch"], "number": r["databaseId"], "who": ""})).collect(),
        _ => return Err(t!("No conozco ese aviso de GitHub.").into()),
    })
}

pub fn answer(op: &str, ask: &Value) -> Done<Value> {
    if op != "poll" { return Err(t!("No conozco esa operación de avisos.").into()); }
    let seen: Vec<String> = ask["seen"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect();
    let limit = ask["limit"].as_u64().map(|n| n as usize);
    let (new, seen) = fresh_limited(look(Path::new(text(ask, "folder")), text(ask, "kind"))?, &seen, ask["first"] == true, limit);
    Ok(json!({"new": new, "seen": seen}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(id: &str) -> Value { json!({"id": id}) }
    #[test]
    fn tells_each_one_once() {
        let (new, seen) = fresh(vec![event("a"), event("b")], &[], true);
        assert!(new.is_empty() && seen == ["a", "b"]);
        let (new, seen) = fresh(vec![event("c"), event("b")], &seen, false);
        assert_eq!(new, [event("c")]);
        assert_eq!(seen, ["c", "b", "a"]);
        assert!(fresh(vec![event("a")], &seen, false).0.is_empty());
    }
    #[test]
    fn overflow_events_beyond_batch_limit_stay_unseen_for_next_poll() {
        // First look primes all existing events even when there are more than BATCH.
        let (primed_new, seen) = fresh_limited(vec![event("old1"), event("old2"), event("old3"), event("old4")], &[], true, Some(BATCH));
        assert!(primed_new.is_empty());
        assert_eq!(seen, ["old1", "old2", "old3", "old4"]);

        // Five new events arrive at once: only the first 3 are returned and marked as seen.
        let all = vec![event("n1"), event("n2"), event("n3"), event("n4"), event("n5"), event("old1")];
        let (batch1, seen) = fresh_limited(all.clone(), &seen, false, Some(BATCH));
        assert_eq!(batch1, [event("n1"), event("n2"), event("n3")]);
        assert!(seen.contains(&"n1".into()) && seen.contains(&"n2".into()) && seen.contains(&"n3".into()));
        assert!(!seen.contains(&"n4".into()) && !seen.contains(&"n5".into()));

        // Next poll picks up the remaining two without duplicating the first three.
        let (batch2, seen) = fresh_limited(all.clone(), &seen, false, Some(BATCH));
        assert_eq!(batch2, [event("n4"), event("n5")]);
        assert!(seen.contains(&"n4".into()) && seen.contains(&"n5".into()));

        // Third poll sees nothing new.
        let (batch3, _) = fresh_limited(all, &seen, false, Some(BATCH));
        assert!(batch3.is_empty());
    }
}
