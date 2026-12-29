//! The Intelligence Index of Artificial Analysis and the cost of one of its tasks, read from their own pages: they carry the data
//! of their charts, so no key is needed. Kept for a day. From `ModelScore.swift`.
use bruh_core::model::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// A model at one effort: its index, what one task of the index costs in dollars, and the colour of its maker.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Point {
    pub slug: String, pub name: String, pub index: f64, pub cost: Option<f64>, pub color: String, pub maker: String,
    /// The model all its efforts share, and this one's; nil when the page names none.
    pub release: String, pub effort: Option<String>, /// The slug of its maker.
    pub house: Option<String>,
}
impl Point {
    /// Its name without the effort: «GPT-6.2 Sol».
    pub fn short(&self) -> String { match self.name.rfind('(') { Some(at) if self.name.ends_with(')') => self.name[..at].trim_end().into(), _ => self.name.clone() } }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved { pub points: Vec<Point>, pub read: HashMap<String, f64>, pub houses: HashMap<String, Vec<String>> }

/// What is known of the models. It lives in the window; the pages are read on other threads.
#[derive(Default)]
pub struct Scores { points: Vec<Point>, efforts: HashMap<String, Vec<Point>>, houses: HashMap<String, Vec<String>>, read: HashMap<String, f64>, asking: HashSet<String> }

/// The maker of the models of a client.
pub fn house(client: Client) -> Option<&'static str> { match client { Client::Claude => Some("anthropic"), Client::Codex => Some("openai"), Client::Antigravity => Some("google"), Client::Grok => Some("xai"), _ => None } }

impl Scores {
    pub fn load(saved: Saved) -> Scores {
        let mut efforts: HashMap<String, Vec<Point>> = HashMap::new();
        // The usual point of a model is also the one of an effort, so it is written twice. Read back, each was taken for both and
        // they doubled every time: a file got to sixty thousand points of a hundred models. Of each only one is taken.
        for p in saved.points.iter().filter(|p| !p.release.is_empty() && p.effort.is_some()) {
            let own = efforts.entry(p.release.clone()).or_default();
            match own.iter_mut().find(|o| o.slug == p.slug) { Some(o) => if o.cost.is_none() && p.cost.is_some() { *o = p.clone() }, None => own.push(p.clone()) }
        }
        let mut seen = HashSet::new();
        let points = saved.points.into_iter().filter(|p| p.release.is_empty() || p.slug == p.release || p.effort.is_none()).filter(|p| seen.insert(p.slug.clone())).collect();
        Scores { points, efforts, houses: saved.houses, read: saved.read, asking: HashSet::new() }
    }
    pub fn saved(&self) -> Saved { Saved { points: self.points.iter().chain(self.efforts.values().flatten()).cloned().collect(), read: self.read.clone(), houses: self.houses.clone() } }
    /// Whether that page has to be asked for now; it is marked as asked.
    pub fn wants(&mut self, page: &str, now: f64) -> bool {
        if self.asking.contains(page) || self.read.get(page).is_some_and(|at| now - at <= 86_400.0) { return false; }
        self.asking.insert(page.into());
        true
    }
    /// What a page said. Answers the other pages worth asking for now.
    pub fn took(&mut self, page: &str, found: Vec<Point>, now: f64) -> Vec<String> {
        self.asking.remove(page);
        if found.is_empty() { return vec![]; }
        self.read.insert(page.into(), now);
        if let Some(house) = page.strip_prefix("providers/") {
            // Only the list of its models: this page has no costs. Each one's page has them.
            let mut all: Vec<String> = found.iter().filter(|p| !p.release.is_empty() && p.house.as_deref() == Some(house)).map(|p| p.release.clone()).collect();
            all.sort();
            all.dedup();
            self.houses.insert(house.into(), all);
            return self.releases(house);
        }
        if page.is_empty() { self.points = usual(found); } else {
            let mut own: Vec<Point> = found.into_iter().filter(|p| p.release == page && p.effort.is_some()).collect();
            own.sort_by(|a, b| a.index.total_cmp(&b.index));
            self.efforts.insert(page.into(), own);
        }
        vec![]
    }
    pub fn failed(&mut self, page: &str) { self.asking.remove(page); }
    /// The models of a maker. Its page also names rivals to compare with: those are left out.
    pub fn releases(&self, house: &str) -> Vec<String> {
        let mut makers: HashMap<&str, &str> = HashMap::new();
        for p in self.points.iter().chain(self.efforts.values().flatten()) { if let (false, Some(h)) = (p.release.is_empty(), &p.house) { makers.insert(&p.release, h); } }
        let mut all: Vec<String> = self.houses.get(house).into_iter().flatten().filter(|r| !makers.contains_key(r.as_str())).cloned().chain(makers.iter().filter(|(_, h)| **h == house).map(|(r, _)| r.to_string())).collect();
        all.sort();
        all.dedup();
        all
    }
    /// The models of a maker, each with its efforts that have a cost, from the cheapest.
    pub fn lines(&self, house: &str, keeping: &str) -> Vec<Vec<Point>> {
        newest(&self.releases(house), keeping).into_iter().filter_map(|release| {
            let mut list: Vec<Point> = self.efforts.get(&release).cloned().unwrap_or_else(|| self.points.iter().filter(|p| p.release == release).cloned().collect()).into_iter().filter(|p| p.cost.unwrap_or(0.0) > 0.0).collect();
            list.sort_by(|a, b| a.cost.unwrap_or(0.0).total_cmp(&b.cost.unwrap_or(0.0)));
            (!list.is_empty()).then_some(list)
        }).collect()
    }
    /// The model of Artificial Analysis that a model of Bruh is.
    pub fn release(&self, model: &str) -> Option<String> {
        let mut table: HashMap<&str, f64> = HashMap::new();
        for p in &self.points { let key = if p.release.is_empty() { &p.slug } else { &p.release }; let v = table.entry(key).or_insert(p.index); *v = v.max(p.index); }
        for release in self.houses.values().flatten().chain(self.efforts.keys()) { table.entry(release).or_insert(0.0); }
        slug(model, &table)
    }
    /// A model at an effort: the point of that effort when its page was read, else its usual one.
    pub fn point(&self, model: &str, effort: &str) -> Option<&Point> {
        let release = self.release(model)?;
        let near = match effort { "ultra" | "persistent" => "max", "minimal" => "low", _ => "" };
        for wanted in [effort, near].into_iter().filter(|w| !w.is_empty()) {
            if let Some(p) = self.efforts.get(&release).and_then(|l| l.iter().find(|p| p.effort.as_deref() == Some(wanted))) { return Some(p); }
        }
        let own = self.efforts.get(&release);
        self.points.iter().find(|p| p.release == release || p.slug == release).or_else(|| own.and_then(|l| l.iter().find(|p| p.slug == release))).or_else(|| own.and_then(|l| l.iter().max_by(|a, b| a.index.total_cmp(&b.index))))
    }
}
/// One point for each model: the one its page names after it, or its best.
pub fn usual(found: Vec<Point>) -> Vec<Point> {
    let mut by: HashMap<String, Vec<Point>> = HashMap::new();
    for p in found { by.entry(if p.release.is_empty() { p.slug.clone() } else { p.release.clone() }).or_default().push(p); }
    let mut all: Vec<Point> = by.into_values().filter_map(|l| l.iter().find(|p| p.slug == p.release).or_else(|| l.iter().max_by(|a, b| a.index.total_cmp(&b.index))).cloned()).collect();
    all.sort_by(|a, b| a.slug.cmp(&b.slug));
    all
}
/// «claude-opus-5-5» gives way to «claude-opus-5-6»: the same words with a later number.
pub fn newest(releases: &[String], keeping: &str) -> Vec<String> {
    let parts = |slug: &str| { let all: Vec<&str> = slug.split('-').collect(); (all.iter().filter(|p| p.parse::<u64>().is_err()).copied().collect::<Vec<_>>().join("-"), all.iter().filter_map(|p| p.parse().ok()).collect::<Vec<u64>>()) };
    let mut best: HashMap<String, (Vec<u64>, &String)> = HashMap::new();
    for r in releases { let (words, numbers) = parts(r); if best.get(&words).is_none_or(|(n, _)| *n < numbers) { best.insert(words, (numbers, r)); } }
    releases.iter().filter(|r| *r == keeping || best.get(&parts(r).0).is_some_and(|(_, b)| b == r)).cloned().collect()
}
/// The slug of the page for a model: the same words, with dots as dashes; or the longest slug it starts with.
pub fn slug(model: &str, table: &HashMap<&str, f64>) -> Option<String> {
    let key = model.to_lowercase().replace(['.', '_', ' '], "-");
    if table.contains_key(key.as_str()) { return Some(key); }
    if let Some(longest) = table.keys().filter(|k| key.starts_with(&format!("{k}-"))).max_by_key(|k| k.len()) { return Some(longest.to_string()); }
    // A short name, as Claude's «opus»: the newest model whose slug has those words.
    table.keys().filter(|k| format!("-{k}-").contains(&format!("-{key}-"))).max().map(|k| k.to_string())
}
/// Every model of a page: each object with an id, a slug and an index. Creators and other entries have no release.
pub fn parse(html: &str) -> Vec<Point> {
    let text = html.replace("\\\\\\\"", "\u{1}").replace("\\\"", "\"");
    let bytes = text.as_bytes();
    let (key, mut found, mut at) = ("{\"id\":\"", HashMap::<String, Point>::new(), 0);
    while let Some(start) = text.get(at..).and_then(|t| t.find(key)).map(|i| i + at) {
        at = start + key.len();
        // The id is 36 characters, and the slug comes right after it.
        if !bytes.get(at + 36..).is_some_and(|b| b.starts_with(b"\",\"slug\":\"")) { continue; }
        let (mut depth, mut quoted, mut i) = (0i32, false, start);
        while i < bytes.len() {
            let c = bytes[i];
            if quoted { if c == b'\\' { i += 1 } else if c == b'"' { quoted = false } }
            else if c == b'"' { quoted = true }
            else if c == b'{' { depth += 1 }
            else if c == b'}' { depth -= 1; if depth == 0 { break } }
            i += 1;
        }
        if i >= bytes.len() { break; }
        let Ok(item) = serde_json::from_str::<Value>(&text[start..=i].replace('\u{1}', "\\\"")) else { continue };
        let (Some(slug), Some(index), true) = (item["slug"].as_str(), item["intelligenceIndex"].as_f64(), item["release"].is_object()) else { continue };
        at = i;
        let (price, maker) = (&item["intelligenceIndexCostPerTask"], &item["creator"]);
        let word = |v: &Value| v.as_str().unwrap_or("").to_owned();
        let point = Point {
            slug: slug.into(), name: item["shortName"].as_str().or(item["name"].as_str()).unwrap_or(slug).into(), index,
            cost: price["total"].as_f64().or(price["cost"]["total"].as_f64()), color: word(&maker["color"]), maker: word(&maker["name"]),
            release: word(&item["release"]["slug"]), effort: item["effort"]["slug"].as_str().map(str::to_owned), house: maker["slug"].as_str().map(str::to_owned),
        };
        if found.get(slug).is_some_and(|kept| kept.cost.is_some() && point.cost.is_none()) { continue; }
        found.insert(slug.into(), point);
    }
    let mut all: Vec<Point> = found.into_values().collect();
    all.sort_by(|a, b| a.slug.cmp(&b.slug));
    all
}

#[cfg(test)]
mod tests {
    use super::{Point, Saved, Scores, newest, parse, slug};
    fn page(slug: &str, release: &str, effort: &str, index: f64, cost: f64) -> String {
        format!(r##"{{\"id\":\"{:0>36}\",\"slug\":\"{slug}\",\"shortName\":\"X ({effort})\",\"intelligenceIndex\":{index},\"release\":{{\"slug\":\"{release}\"}},\"effort\":{{\"slug\":\"{effort}\"}},\"intelligenceIndexCostPerTask\":{{\"total\":{cost}}},\"creator\":{{\"slug\":\"openai\",\"name\":\"OpenAI\",\"color\":\"#111111\"}}}}"##, index)
    }
    #[test]
    fn reads_the_models_of_a_page() {
        let html = format!("<script>[{},{}]</script>", page("gpt-6-2-sol", "gpt-6-2-sol", "high", 57.4, 0.8), r#"{\"id\":\"short\"}"#);
        let all = parse(&html);
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].index, all[0].cost, all[0].effort.as_deref(), all[0].short().as_str()), (57.4, Some(0.8), Some("high"), "X"));
    }
    #[test]
    fn the_point_of_an_effort_or_the_usual_one() {
        let p = |effort: &str, index: f64| Point { slug: format!("m-{effort}"), release: "gpt-6-2-sol".into(), effort: Some(effort.into()), index, cost: Some(index / 100.0), house: Some("openai".into()), ..Point::default() };
        let usual = Point { slug: "gpt-6-2-sol".into(), release: "gpt-6-2-sol".into(), index: 50.0, house: Some("openai".into()), ..Point::default() };
        let s = Scores::load(Saved { points: vec![usual, p("low", 30.0), p("max", 60.0)], ..Saved::default() });
        assert_eq!(s.point("gpt-6.2-sol", "max").map(|p| p.index), Some(60.0));
        assert_eq!(s.point("gpt-6.2-sol", "ultra").map(|p| p.index), Some(60.0));
        assert_eq!(s.point("gpt-6.2-sol", "").map(|p| p.index), Some(50.0));
        assert_eq!(s.point("gpt-5", "max"), None);
        assert_eq!(s.lines("openai", "")[0].iter().map(|p| p.index).collect::<Vec<_>>(), [30.0, 60.0]);
    }
    #[test]
    fn saving_and_reading_does_not_grow() {
        let p = |slug: &str, cost: Option<f64>| Point { slug: slug.into(), release: "gpt-6-2-sol".into(), effort: Some("high".into()), index: 50.0, cost, ..Point::default() };
        let mut s = Scores::load(Saved { points: vec![p("gpt-6-2-sol", None), p("gpt-6-2-sol", Some(1.0)), p("gpt-6-2-sol-low", Some(0.5)), p("gpt-6-2-sol", None)], ..Saved::default() });
        assert_eq!(s.efforts["gpt-6-2-sol"].iter().map(|p| p.cost).collect::<Vec<_>>(), [Some(1.0), Some(0.5)]);
        for _ in 0..5 { s = Scores::load(s.saved()); }
        assert_eq!((s.points.len(), s.efforts["gpt-6-2-sol"].len()), (1, 2));
    }
    #[test]
    fn slugs_and_the_newest_of_each() {
        let table = [("claude-opus-5-5", 1.0), ("claude-opus-5-6", 2.0), ("gpt-6-2", 3.0)].into();
        assert_eq!((slug("claude-opus-5.6", &table), slug("opus", &table), slug("gpt-6.2-sol", &table), slug("nada", &table)), (Some("claude-opus-5-6".into()), Some("claude-opus-5-6".into()), Some("gpt-6-2".into()), None));
        let all: Vec<String> = ["claude-opus-5-5", "claude-opus-5-6", "claude-haiku-5"].map(String::from).to_vec();
        assert_eq!(newest(&all, ""), ["claude-opus-5-6", "claude-haiku-5"]);
        assert_eq!(newest(&all, "claude-opus-5-5").len(), 3);
    }
}
