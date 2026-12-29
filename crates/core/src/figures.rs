//! The figures worked out from a file of the user, kept with what they were made of: the recipe, the data and each time they were
//! worked out. In an answer the model only writes which one goes there, and here it is changed for its numbers: none goes through it.
use crate::{Done, store};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The most times of a figure that are kept. The first stays: it is the one of the conversation.
const VERSIONS: usize = 20;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Version { pub at: f64, /** Of the file, to know whether it is still the same. */ pub hash: String, pub rows: usize, pub used: usize, pub blank: usize, pub spec: Value, pub data: Vec<Vec<String>> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record { pub id: String, /** What it says it is, in few words, and the name of its file. */ pub how: String, pub source: String, pub recipe: Value, pub versions: Vec<Version> }
impl Record {
    pub fn add(&mut self, one: Version) {
        self.versions.push(one);
        if self.versions.len() > VERSIONS { self.versions.remove(1); }
    }
    /// The chart of one of its times, with where it comes from.
    pub fn chart(&self, at: usize) -> Option<Value> {
        let mut spec = self.versions.get(at)?.spec.clone();
        for (key, value) in [("figure", &self.id), ("how", &self.how), ("source", &self.source)] { spec[key] = json!(value); }
        Some(spec)
    }
}
/// Only what this app gives as an id: it becomes the name of a file.
fn place(home: &Path, id: &str) -> Option<PathBuf> { ((4..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| home.join("figuras").join(format!("{id}.json"))) }
pub fn keep(home: &Path, record: &Record) -> Done<()> { store::keep(&place(home, &record.id).ok_or("id")?, record) }
pub fn read(home: &Path, id: &str) -> Option<Record> { store::load(&place(home, id)?) }

/// Each `chart` that names a figure, with its numbers. `finished` is for an answer that has just ended: there what the model wrote
/// beside the name is not believed, and a name nobody gave is taken out. Later only the ones without numbers are looked for.
pub fn filled(home: &Path, text: &str, finished: bool) -> String {
    if !text.contains("\"figure\"") { return text.to_owned(); }
    let (mut out, mut rest) = (String::with_capacity(text.len()), text);
    while let Some(open) = rest.find("```chart") {
        let Some(line) = rest[open..].find('\n').map(|n| open + n + 1) else { break };
        let Some(end) = rest[line..].find("```").map(|n| line + n) else { break };
        out.push_str(&rest[..line]);
        let inside = &rest[line..end];
        match serde_json::from_str::<Value>(inside.trim()) {
            Ok(mut v) if v["figure"].is_string() && (finished || v.get("kind").is_none()) => {
                let id = v["figure"].as_str().unwrap_or("").to_owned();
                match read(home, &id).and_then(|r| r.chart(r.versions.len().checked_sub(1)?)) {
                    Some(spec) => { out.push_str(&spec.to_string()); out.push('\n'); }
                    None => { if let Some(all) = v.as_object_mut() { all.retain(|k, _| !["figure", "how", "source"].contains(&k.as_str())); } out.push_str(&v.to_string()); out.push('\n'); }
                }
            }
            _ => out.push_str(inside),
        }
        out.push_str("```");
        rest = &rest[end + 3..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_numbers_are_of_the_figure_and_not_of_the_model() {
        let home = std::env::temp_dir().join(format!("bruh-core-figures-{}", std::process::id()));
        let one = |n: i32| Version { spec: json!({"kind": "stat", "value": n}), ..Version::default() };
        let mut record = Record { id: "abcd1234".into(), how: "Media".into(), source: "a.csv".into(), versions: vec![one(7)], ..Record::default() };
        keep(&home, &record).unwrap();
        let block = |t: &str| format!("Mira:\n```chart\n{t}\n```\nFin");
        let good = block(&record.chart(0).unwrap().to_string());
        assert_eq!(filled(&home, &block(r#"{"figure":"abcd1234"}"#), true), good);
        assert_eq!(filled(&home, &block(r#"{"kind":"stat","value":999,"figure":"abcd1234"}"#), true), good, "what it wrote beside is not believed");
        assert_eq!(filled(&home, &block(r#"{"figure":"nadie999","kind":"stat","value":1}"#), true), block(r#"{"kind":"stat","value":1}"#));
        assert_eq!(filled(&home, &good, false), good);
        assert_eq!(filled(&home, &block(r#"{"figure":"../../x"}"#), true), block("{}"));
        assert_eq!(filled(&home, "```chart\n{\"figure\":", true), "```chart\n{\"figure\":", "half a block stays as it is");
        for n in 0..30 { record.add(one(n)); }
        assert_eq!((record.versions.len(), &record.versions[0].spec["value"], &record.versions[19].spec["value"]), (20, &json!(7), &json!(29)));
        std::fs::remove_dir_all(home).unwrap();
    }
}
