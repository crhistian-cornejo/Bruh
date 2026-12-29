//! How much an edit changed. Each client tells it its own way: the text before and after, a patch, or the count itself.
use crate::{model::Step, text};
use serde_json::Value;

/// Past this many different lines they are not matched one by one: what is left is taken as all of it changed.
const MOST: usize = 2_000;

/// The lines that came and the ones that went, by the shortest way from one text to the other (Myers). With how long that way
/// is, both are known: what one has more than the other is the rest.
pub fn between(old: &[&str], new: &[&str]) -> (usize, usize) {
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (old, new) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);
    let (n, m) = (old.len(), new.len());
    if n == 0 || m == 0 { return (m, n); }
    let most = (n + m).min(MOST);
    // How far along the old text the best way of each diagonal gets.
    let mut far = vec![0usize; 2 * most + 3];
    for d in 0..=most {
        for k in (most + 1 - d..=most + 1 + d).step_by(2) {
            let down = k == most + 1 - d || k != most + 1 + d && far[k - 1] < far[k + 1];
            let mut x = if down { far[k + 1] } else { far[k - 1] + 1 };
            // A diagonal may leave the texts behind: nothing is there to compare.
            let Some(mut y) = (x + most + 1).checked_sub(k) else { continue };
            while x < n && y < m && old[x] == new[y] { (x, y) = (x + 1, y + 1); }
            far[k] = x;
            if x >= n && y >= m { return ((d + m - n.min(d + m)) / 2, (d + n - m.min(d + n)) / 2); }
        }
    }
    (m, n)
}
fn texts(old: &str, new: &str) -> (usize, usize) { between(&old.lines().collect::<Vec<_>>(), &new.lines().collect::<Vec<_>>()) }
fn sum(all: impl Iterator<Item = (usize, usize)>) -> (usize, usize) { all.fold((0, 0), |a, c| (a.0 + c.0, a.1 + c.1)) }
fn marked<'a>(lines: impl Iterator<Item = &'a str>) -> (usize, usize) { sum(lines.map(|l| (l.starts_with('+') as usize, l.starts_with('-') as usize))) }
fn keep(step: &mut Step, (added, removed): (usize, usize)) { (step.added, step.removed) = (added as u32, removed as u32); }

/// The text of each file before and after, as the ones that work by ACP give it when they end. A new file has no before.
pub(super) fn acp(step: &mut Step, content: &Value) {
    keep(step, sum(content.as_array().into_iter().flatten().filter(|c| c["type"] == "diff").map(|c| texts(text(c, "oldText"), text(c, "newText")))));
}
/// What Claude Code tells of a tool beside its answer. A file it creates has no patch, only what it wrote.
pub(super) fn claude(step: &mut Step, told: &Value) {
    let Some(patch) = told["structuredPatch"].as_array() else { return };
    keep(step, if text(told, "type") == "create" { (text(told, "content").lines().count(), 0) } else { marked(patch.iter().flat_map(|h| h["lines"].as_array().into_iter().flatten()).filter_map(Value::as_str)) });
}
/// One file of a change of Codex: whole when it comes or goes, and a patch when it changes.
pub(super) fn codex(step: &mut Step, change: &Value) {
    let diff = text(change, "diff");
    keep(step, match text(&change["kind"], "type") {
        "add" => (diff.lines().count(), 0),
        "delete" => (0, diff.lines().count()),
        // Before the first piece go the names of the files, with the same marks.
        _ => marked(diff.lines().skip_while(|l| !l.starts_with("@@"))),
    });
}
/// The files a script of OpenCode touched, already counted.
pub(super) fn opencode(step: &mut Step, files: &Value) {
    let n = |f: &Value, k: &str| f[k].as_u64().unwrap_or(0) as usize;
    keep(step, sum(files.as_array().into_iter().flatten().map(|f| (n(f, "additions"), n(f, "deletions")))));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn told(count: impl FnOnce(&mut Step)) -> (u32, u32) { let mut s = Step::default(); count(&mut s); (s.added, s.removed) }

    #[test]
    fn counts_only_the_lines_that_changed() {
        assert_eq!((texts("a\nb\nc", "a\nx\ny\nc"), texts("a", "a"), texts("", "a\nb"), texts("a\nb", "")), ((2, 1), (0, 0), (2, 0), (0, 2)));
        assert_eq!((texts("a\nb", "b\na"), texts("a\nb\nc\na\nb\nb\na", "c\nb\na\nb\na\nc")), ((1, 1), (2, 3)));
        // Two changes far apart in a long file are not all of what is between them.
        let old: Vec<String> = (0..3_000).map(|n| n.to_string()).collect();
        let mut new = old.clone();
        (new[10], new[2_900]) = ("x".into(), "y".into());
        new.insert(1_500, "z".into());
        assert_eq!(texts(&old.join("\n"), &new.join("\n")), (3, 2));
        // One with nothing in common is all of it, however long.
        let other: Vec<String> = (0..2_500).map(|n| format!("o{n}")).collect();
        assert_eq!(texts(&old.join("\n"), &other.join("\n")), (2_500, 3_000));
    }
    #[test]
    fn agrees_with_the_longest_common_text() {
        let long = |a: &[&str], b: &[&str]| { let mut row = vec![0; b.len() + 1]; for x in a { let mut corner = 0; for (j, y) in b.iter().enumerate() { let up = row[j + 1]; row[j + 1] = if x == y { corner + 1 } else { up.max(row[j]) }; corner = up; } } row[b.len()] };
        let mut seed = 7u32;
        let mut next = |most: u32| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345); (seed >> 16) % most };
        for _ in 0..2_000 {
            let mut some = || { let n = next(12); (0..n).map(|_| ["a", "b", "c"][next(3) as usize]).collect::<Vec<_>>() };
            let (a, b) = (some(), some());
            let same = long(&a, &b);
            assert_eq!(between(&a, &b), (b.len() - same, a.len() - same), "{a:?} {b:?}");
        }
    }
    #[test]
    fn each_client_tells_it_its_own_way() {
        // Antigravity and Grok, as they answered on 28 December 2026.
        assert_eq!(told(|s| acp(s, &json!([{"type": "diff", "path": "/x/a.txt", "newText": "uno\nDOS\ndos y medio\ntres\n", "oldText": "uno\ndos\ntres\n"}]))), (2, 1));
        assert_eq!(told(|s| acp(s, &json!([{"type": "diff", "path": "/x/b.txt", "newText": "x\ny\nz\n"}]))), (3, 0));
        assert_eq!(told(|s| claude(s, &json!({"type": "create", "content": "x\ny\nz\n", "structuredPatch": []}))), (3, 0));
        assert_eq!(told(|s| claude(s, &json!({"type": "update", "content": "x\nw\n", "structuredPatch": [{"lines": [" x", "-y", "-z", "+w"]}]}))), (1, 2));
        assert_eq!(told(|s| claude(s, &json!({"type": "text"}))), (0, 0));
        assert_eq!(told(|s| codex(s, &json!({"path": "a", "kind": {"type": "add"}, "diff": "x\ny\n"}))), (2, 0));
        assert_eq!(told(|s| codex(s, &json!({"path": "a", "kind": {"type": "update"}, "diff": "--- a\n+++ a\n@@ -1,2 +1,2 @@\n x\n--- y\n+z\n"}))), (1, 1));
        assert_eq!(told(|s| opencode(s, &json!([{"file": "a", "additions": 2, "deletions": 1}, {"file": "b", "status": "modified"}]))), (2, 1));
    }
}
