//! Reads the sources: every text marked with `t!`, `tf!` or `mark!` has its English and its Chinese, with the same places.
use std::{collections::HashMap, path::Path};

/// The text of a Rust literal, from after its first quote.
fn literal(code: &str) -> String {
    let mut out = String::new();
    let mut chars = code.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'), Some('t') => out.push('\t'), Some('r') => out.push('\r'), Some('0') => out.push('\0'),
                Some('u') => { let hex: String = chars.by_ref().skip(1).take_while(|c| *c != '}').collect(); out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)) }
                // A line that goes on: the break and the margin of the next one are not part of the text.
                Some('\n') => while chars.peek().is_some_and(|c| c.is_whitespace()) { chars.next(); },
                Some(other) => out.push(other),
                None => break,
            },
            c => out.push(c),
        }
    }
    out
}
fn marked(folder: &Path, found: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        // Hidden ones too: a worktree in there is another branch, with words of its own.
        if path.is_dir() { if !name.starts_with('.') && !["target", "vendor", "lang", "node_modules", "build"].contains(&name.as_str()) { marked(&path, found) } continue; }
        if !name.ends_with(".rs") { continue; }
        let code = std::fs::read_to_string(&path).unwrap();
        for open in ["t!(", "tf!(", "mark!("] {
            for (at, _) in code.match_indices(open) {
                // Not the end of another name, such as `assert!` or `format!`.
                if code[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') { continue; }
                if let Some(rest) = code[at + open.len()..].trim_start().strip_prefix('"') { found.push((literal(rest), path.display().to_string())); }
            }
        }
    }
}
fn places(text: &str) -> Vec<String> {
    let text = text.replace("{{", "").replace("}}", "");
    let mut out: Vec<String> = text.split('{').skip(1).filter_map(|part| part.split_once('}').map(|p| p.0.to_string())).collect();
    out.sort();
    out
}

#[test]
fn every_text_has_its_words() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap();
    let mut found = vec![];
    marked(root, &mut found);
    // Where the window lives has to be among them: a folder that moves must not leave this test with nothing to read.
    assert!(found.iter().any(|(_, file)| file.contains("desktop")), "the texts of the window were not found");
    let mut words: HashMap<String, [String; 2]> = HashMap::new();
    let mut wrong = vec![];
    for file in std::fs::read_dir(root.join("crates/lang/words")).unwrap().flatten() {
        let rows: HashMap<String, [String; 2]> = serde_json::from_slice(&std::fs::read(file.path()).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", file.path().display()));
        for (es, both) in rows {
            if words.get(&es).is_some_and(|old| *old != both) { wrong.push(format!("two ways to say {es:?}")); }
            words.insert(es, both);
        }
    }
    for (es, file) in &found {
        match words.get(es) {
            None => wrong.push(format!("{file}: no words for {es:?}")),
            Some(both) => for said in both {
                // A positional place may be numbered to move it; what counts is how many and which names.
                if said.is_empty() && !es.is_empty() { wrong.push(format!("empty words for {es:?}")); }
                let (a, b) = (places(es), places(said));
                let numbered = b.iter().all(|p| p.parse::<usize>().is_ok()) && a.iter().all(String::is_empty);
                if a.len() != b.len() || (a != b && !numbered) { wrong.push(format!("{file}: other places in {said:?} than in {es:?}")); }
            }
        }
    }
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
