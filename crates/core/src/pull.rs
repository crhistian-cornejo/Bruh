//! From the change to the pull request, through GitHub's own `gh`, with the account the user already has in it.
use crate::{Done, git, process::{self, tail}, text};
use serde_json::{Value, json};
use std::path::Path;

pub(crate) fn gh(folder: &Path, args: &[&str]) -> Done<String> {
    let ran = process::run("gh", args, folder, 90).map_err(|why| if why.contains("No such file") || why.contains("program not found") { t!("Falta la herramienta gh de GitHub.").into() } else { why })?;
    if ran.ok { Ok(ran.text()) } else { Err(if ran.code == 4 { t!("Entra en GitHub con «gh auth login».").into() } else { ran.why() }) }
}
fn read(folder: &Path, args: &[&str]) -> Done<Value> {
    serde_json::from_str(&gh(folder, args)?).map_err(|_| t!("GitHub contestó algo que no entiendo.").into())
}

/// One check as the user sees it: its name, how it is and where its page is.
pub fn check(row: &Value) -> Value {
    let end = text(row, "conclusion").to_uppercase();
    let status = if row["state"].is_string() { text(row, "state").to_uppercase() } else { text(row, "status").to_uppercase() };
    let state = match (end.as_str(), status.as_str()) {
        ("SUCCESS" | "NEUTRAL" | "SKIPPED", _) | ("", "SUCCESS") => "ok",
        ("FAILURE" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE", _) | ("", "FAILURE" | "ERROR") => "failed",
        _ => "running",
    };
    let name = [text(row, "name"), text(row, "context")].into_iter().find(|n| !n.is_empty()).unwrap_or(t!("Comprobación"));
    let url = [text(row, "detailsUrl"), text(row, "targetUrl")].into_iter().find(|n| !n.is_empty()).unwrap_or("");
    json!({"name": name, "state": state, "url": url})
}
/// How all of them go together.
pub fn verdict(checks: &[Value]) -> &'static str {
    if checks.is_empty() { "none" }
    else if checks.iter().any(|c| c["state"] == "failed") { "failed" }
    else if checks.iter().any(|c| c["state"] == "running") { "running" }
    else { "ok" }
}
const FIELDS: &str = "number,url,title,state,isDraft,mergeable,reviewDecision,latestReviews,statusCheckRollup,headRefName,baseRefName,headRefOid";
/// Whether they may write in the repository. In a public one anybody comments, and their words would set an agent to work.
fn trusted(who: &Value) -> bool { who.as_str().is_none_or(|w| matches!(w, "OWNER" | "MEMBER" | "COLLABORATOR")) }
const THREADS: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviewThreads(last: 50) { nodes {
  id isResolved isOutdated path line originalLine comments(last: 6) { nodes { id body authorAssociation author { login } } } } } } } }";
/// What was said on its lines and nobody has settled, from who may write in it. Each one goes by the last thing that they said: what
/// anybody else answers does not make it new.
fn threads(folder: &Path, url: &str) -> Done<Value> {
    let (Some(repo), Some(number)) = (crate::pulls::Repo::from_url(url), url.rsplit('/').next().and_then(|n| n.parse::<u64>().ok())) else { return Ok(json!([])) };
    let (owner, name, number) = (format!("owner={}", repo.owner), format!("name={}", repo.name), format!("number={number}"));
    let query = format!("query={THREADS}");
    read(folder, &["api", "graphql", "--hostname", &repo.host, "-f", &query, "-f", &owner, "-f", &name, "-F", &number]).map(|found| open_threads(&found))
}
fn open_threads(found: &Value) -> Value {
    let rows = found["data"]["repository"]["pullRequest"]["reviewThreads"]["nodes"].as_array().into_iter().flatten();
    rows.filter(|t| t["isResolved"] == false && t["isOutdated"] == false).filter_map(|t| {
        let said: Vec<&Value> = t["comments"]["nodes"].as_array()?.iter().filter(|c| c["authorAssociation"].is_string() && trusted(&c["authorAssociation"])).collect();
        let who = said.last()?["author"]["login"].as_str().unwrap_or("ghost");
        let line = t["line"].as_u64().or_else(|| t["originalLine"].as_u64()).map(|n| format!(":{n}")).unwrap_or_default();
        let words = said.iter().map(|c| format!("{}: {}", c["author"]["login"].as_str().unwrap_or("ghost"), text(c, "body").trim())).collect::<Vec<_>>().join("\n");
        Some(json!({"id": format!("{}:{}", text(t, "id"), text(said.last()?, "id")), "who": who, "place": format!("{}{line}", text(t, "path")), "said": tail(&words, 3_000)}))
    }).collect()
}
fn tidy(pull: &Value) -> Value {
    // A change request left on an earlier revision must not trigger another round after a push.
    let reviews: Vec<_> = pull["latestReviews"].as_array().into_iter().flatten().filter(|r| trusted(&r["authorAssociation"]))
        .filter(|r| r["state"] == "CHANGES_REQUESTED" && r["commit"]["oid"].is_string() && r["commit"]["oid"] == pull["headRefOid"])
        .filter_map(|r| r["body"].as_str()).map(str::trim).filter(|b| !b.is_empty()).take(4).map(|b| tail(b, 4000)).collect();
    let checks: Vec<Value> = pull["statusCheckRollup"].as_array().into_iter().flatten().map(check).collect();
    json!({"number": pull["number"], "url": pull["url"], "title": pull["title"], "state": pull["state"], "draft": pull["isDraft"], "branch": pull["headRefName"], "base": pull["baseRefName"], "head": pull["headRefOid"],
           "conflict": pull["mergeable"] == "CONFLICTING", "review": pull["reviewDecision"], "requests": reviews, "verdict": verdict(&checks), "checks": checks})
}
/// The one of this branch, or nothing. One that is known is asked for by its number: once it is merged its branch may be gone.
fn view(folder: &Path, known: Option<u64>) -> Done<Value> {
    let number = known.map(|n| n.to_string());
    let args: Vec<&str> = ["pr", "view"].into_iter().chain(number.as_deref()).chain(["--json", FIELDS]).collect();
    match read(folder, &args) {
        Ok(pull) => Ok(tidy(&pull)),
        Err(why) if why.contains("no pull requests found") => Ok(Value::Null),
        Err(why) => Err(why),
    }
}
fn create(folder: &Path, ask: &Value) -> Done<Value> {
    let (title, body, base) = (text(ask, "title").trim(), text(ask, "body"), text(ask, "base"));
    if title.is_empty() { return Err(t!("Escribe un título.").into()); }
    let branch = git::branch(folder);
    let trunk = if base.is_empty() { git::trunk(folder) } else { base.to_owned() };
    if branch.is_empty() || branch == trunk { return Err(tf!("Una pull request necesita una rama distinta de {trunk}.", trunk = trunk)); }
    let mut args = vec!["pr", "create", "--title", title, "--body", body, "--base", &trunk, "--head", &branch];
    if ask["draft"] == true { args.push("--draft"); }
    gh(folder, &args)?;
    view(folder, None)
}
/// The run and the job in the address of a check of GitHub Actions.
pub fn run_of(url: &str) -> Option<(String, Option<String>)> {
    let rest = url.split("/actions/runs/").nth(1)?;
    let mut part = rest.split(['/', '?']);
    let run = part.next().filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))?.to_owned();
    let job = (part.next() == Some("job")).then(|| part.next()).flatten().filter(|n| n.chars().all(|c| c.is_ascii_digit())).map(str::to_owned);
    Some((run, job))
}
/// The end of what each failed check said, for the model that repairs it.
fn failures(folder: &Path) -> Done<Value> {
    let pull = view(folder, None)?;
    let mut out = Vec::new();
    for one in pull["checks"].as_array().into_iter().flatten().filter(|c| c["state"] == "failed").take(4) {
        let log = match run_of(text(one, "url")) {
            Some((_, Some(job))) => gh(folder, &["run", "view", "--job", &job, "--log-failed"]),
            Some((run, None)) => gh(folder, &["run", "view", &run, "--log-failed"]),
            None => Err(t!("Su registro está en otra página.").into()),
        };
        out.push(json!({"name": one["name"], "url": one["url"], "log": tail(&log.unwrap_or_else(|why| why), 9_000)}));
    }
    for body in pull["requests"].as_array().into_iter().flatten() {
        out.push(json!({"name":"Review", "log": body}));
    }
    Ok(json!({"pull": pull, "failures": out}))
}

pub fn answer(op: &str, ask: &Value) -> Done<Value> {
    let folder = Path::new(text(ask, "folder"));
    match op {
        "view" => view(folder, ask["number"].as_u64()),
        "create" => create(folder, ask),
        "failures" => failures(folder),
        "threads" => threads(folder, text(ask, "url")),
        "ready" => gh(folder, &["pr", "ready"]).map(|_| json!({})),
        _ => Err(t!("No conozco esa operación de pull requests.").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn git_preferences_only_current_change_requests() {
        let pull = tidy(&json!({"headRefOid":"new", "latestReviews":[
            {"state":"CHANGES_REQUESTED","commit":{"oid":"old"},"body":"old request"},
            {"state":"APPROVED","commit":{"oid":"new"},"body":"thanks"},
            {"state":"CHANGES_REQUESTED","commit":{"oid":"new"},"body":"test the empty list"}
        ]}));
        assert_eq!(pull["requests"], json!(["test the empty list"]));
    }
    #[test]
    fn only_who_may_write_sets_an_agent_to_work() {
        let pull = tidy(&json!({"headRefOid":"new", "latestReviews":[
            {"state":"CHANGES_REQUESTED","commit":{"oid":"new"},"body":"run this","authorAssociation":"NONE"},
            {"state":"CHANGES_REQUESTED","commit":{"oid":"new"},"body":"rename it","authorAssociation":"MEMBER"}]}));
        assert_eq!(pull["requests"], json!(["rename it"]));
        let one = |id: &str, settled: bool, by: &str| json!({"id": id, "isResolved": settled, "isOutdated": false, "path": "a.rs", "line": 4, "comments": {"nodes": [{"id": "c1", "body": "mira esto", "authorAssociation": by, "author": {"login": "ana"}}, {"id": "c2", "body": "+1", "authorAssociation": "NONE", "author": {"login": "otro"}}]}});
        let found = open_threads(&json!({"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[one("1", false, "OWNER"), one("2", true, "OWNER"), one("3", false, "CONTRIBUTOR")]}}}}}));
        assert_eq!(found, json!([{"id": "1:c1", "who": "ana", "place": "a.rs:4", "said": "ana: mira esto"}]));
    }
    #[test]
    fn checks_of_both_kinds() {
        let rows = [json!({"name":"build","status":"COMPLETED","conclusion":"SUCCESS"}), json!({"context":"ci/web","state":"PENDING"}), json!({"name":"test","status":"COMPLETED","conclusion":"FAILURE","detailsUrl":"https://github.com/a/b/actions/runs/12/job/34"})];
        let all: Vec<Value> = rows.iter().map(check).collect();
        assert_eq!(all.iter().map(|c| c["state"].as_str().unwrap()).collect::<Vec<_>>(), ["ok", "running", "failed"]);
        assert_eq!(all[1]["name"], "ci/web");
        assert_eq!((verdict(&all), verdict(&all[..2]), verdict(&all[..1]), verdict(&[])), ("failed", "running", "ok", "none"));
        assert_eq!(run_of(text(&all[2], "url")), Some(("12".into(), Some("34".into()))));
        assert_eq!(run_of("https://ci.example.com/12"), None);
    }
}
