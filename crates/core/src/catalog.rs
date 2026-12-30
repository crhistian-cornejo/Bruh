//! The models each client offers, how hard each can think and their names for people (`Catalog` in `Models.swift`).
use crate::model::{Client, Engine};
use serde_json::Value;
use std::{collections::{BTreeMap, HashSet}, path::PathBuf, sync::Mutex};

pub const LEVELS: [&str; 7] = ["low", "medium", "high", "xhigh", "max", "ultra", "persistent"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelOption {
    pub id: String, pub name: String, pub levels: Vec<String>,
    /// The id of each effort, for the clients that name them apart.
    pub variants: BTreeMap<String, String>,
    pub preferred: String,
}
impl ModelOption {
    fn new(id: &str, name: String, levels: &[&str]) -> ModelOption { ModelOption { id: id.into(), name, levels: levels.iter().map(|l| l.to_string()).collect(), ..ModelOption::default() } }
    /// Nothing chosen: the client uses its own.
    pub fn automatic() -> ModelOption { ModelOption { name: t!("Automático").into(), ..ModelOption::default() } }
}

/// What each client has said it offers, as it said it. Kept between launches.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Lists {
    /// `models_cache.json` of Codex.
    pub codex: String,
    pub grok: String, pub opencode: String, pub antigravity: String, pub devin: String,
    /// The modes and models of the plan of Perplexity, as `perplexity::listed` writes them. Empty while nobody is signed in.
    pub perplexity: String,
    /// What Claude calls the latest model of each short name.
    pub claude: BTreeMap<String, String>,
}

const CLAUDE: [(&str, &str); 4] = [("fable", "Fable 5.2"), ("opus", "Opus 5.6"), ("sonnet", "Sonnet 5.6"), ("haiku", "Haiku 5.5")];
/// The GPT generations offered. With none of them, all the ones Codex lists.
const GENERATIONS: [&str; 2] = ["gpt-6.3", "gpt-6.2"];

/// The names Claude gives in its `initialize`, for the short ones.
pub fn learn_claude(lists: &mut Lists, models: &[Value]) -> bool {
    let names: BTreeMap<String, String> = models.iter().filter_map(|m| {
        let (id, name) = (m["value"].as_str()?, m["displayName"].as_str()?);
        (CLAUDE.iter().any(|c| c.0 == id) && name.to_lowercase().starts_with(id)).then(|| (id.to_owned(), name.to_owned()))
    }).collect();
    let news = !names.is_empty() && names != lists.claude;
    if news { lists.claude = names; }
    news
}

fn claude(lists: &Lists) -> Vec<ModelOption> {
    CLAUDE.iter().map(|(id, latest)| ModelOption::new(id, format!("Claude {}", lists.claude.get(*id).map_or(*latest, String::as_str)), &LEVELS[..5])).collect()
}
fn codex(json: &str) -> Vec<ModelOption> {
    let all: Value = serde_json::from_str(json).unwrap_or_default();
    let listed: Vec<ModelOption> = all["models"].as_array().into_iter().flatten().filter(|m| m["visibility"] == "list").filter_map(|m| {
        let id = m["slug"].as_str()?;
        let name = m["display_name"].as_str().unwrap_or(id);
        // «GPT-6.3-Astra» is «GPT-6.3 Astra».
        let name = match name.rsplit_once('-') { Some((head, last)) if last.len() > 1 && last.starts_with(|c: char| c.is_ascii_uppercase()) && last[1..].chars().all(|c| c.is_ascii_lowercase()) => format!("{head} {last}"), _ => name.into() };
        let levels = m["supported_reasoning_levels"].as_array().into_iter().flatten().filter_map(|l| l["effort"].as_str().map(str::to_owned)).collect();
        Some(ModelOption { id: id.into(), name, levels, preferred: m["default_reasoning_level"].as_str().unwrap_or("").into(), ..ModelOption::default() })
    }).collect();
    let kept: Vec<ModelOption> = listed.iter().filter(|m| GENERATIONS.iter().any(|g| m.id == *g || m.id.starts_with(&format!("{g}-")))).cloned().collect();
    if kept.is_empty() { listed } else { kept }
}
fn devin(json: &str) -> Vec<ModelOption> {
    let all: Value = serde_json::from_str(json).unwrap_or_default();
    all["families"].as_array().into_iter().flatten().filter_map(|family| {
        let label = family["family_label"].as_str()?;
        let variants = family["variants"].as_array()?;
        let first = variants.first()?["model_uid"].as_str()?;
        let mut levels = BTreeMap::new();
        for item in variants {
            let (Some(uid), Some(name)) = (item["model_uid"].as_str(), item["label"].as_str()) else { continue };
            let suffix = name.strip_prefix(label).unwrap_or("").to_lowercase();
            if ["fast", "priority", "1m", "lightning"].iter().any(|w| suffix.contains(w)) { continue; }
            if let Some(level) = suffix.split_whitespace().next().filter(|l| LEVELS.contains(l)) {
                levels.entry(level.to_owned()).or_insert_with(|| uid.to_owned());
            }
        }
        let preferred = levels.iter().find(|(_, uid)| *uid == first).map(|(l, _)| l.clone()).unwrap_or_default();
        Some(ModelOption { id: first.into(), name: label.into(), levels: LEVELS.iter().filter(|l| levels.contains_key(**l)).map(|l| l.to_string()).collect(), variants: levels, preferred })
    }).collect()
}
/// The free models of OpenCode Zen, from rows such as «opencode/deepseek-v4.1-flash-free».
fn opencode(text: &str) -> Vec<ModelOption> {
    let mut seen = HashSet::new();
    let mut all: Vec<ModelOption> = text.split_whitespace().filter(|w| w.starts_with("opencode/") && (w.ends_with("-free") || *w == "opencode/big-pickle") && seen.insert(*w))
        .map(|id| ModelOption::new(id, display(id, Client::Opencode, &Lists::default()), if id.contains("deepseek") { &["low", "high", "max"] } else { &[] })).collect();
    all.sort_by_key(|m| if m.id.contains("deepseek") { 0 } else if m.id.contains("mimo") { 1 } else { 2 });
    all
}
/// The modes, which choose the model by themselves, and then the models by name.
fn perplexity(json: &str) -> Vec<ModelOption> {
    let all: Value = serde_json::from_str(json).unwrap_or_default();
    // Its modes choose the model by themselves and only say how hard to try: they are one row, and its efforts.
    let variants: BTreeMap<String, String> = MODES.into_iter().filter(|(_, mode)| all["modes"].as_array().is_some_and(|a| a.iter().any(|m| m == mode))).map(|(l, m)| (l.into(), m.into())).collect();
    let own = variants.get("medium").or_else(|| variants.values().next()).cloned();
    let modes = own.map(|id| ModelOption {
        id, name: t!("Automático").into(), levels: LEVELS.into_iter().filter(|l| variants.contains_key(*l)).map(str::to_owned).collect(),
        preferred: if variants.contains_key("medium") { "medium".into() } else { String::new() }, variants,
    });
    let models = all["models"].as_array().into_iter().flatten().filter_map(|m| {
        let has = |l: &str| m["efforts"].as_array().is_some_and(|e| e.iter().any(|e| e == l));
        Some(ModelOption::new(m["id"].as_str()?, m["label"].as_str().or(m["id"].as_str())?.into(), &LEVELS.into_iter().filter(|l| has(l)).collect::<Vec<_>>()))
    });
    modes.into_iter().chain(models).collect()
}
/// The modes of Perplexity under the effort each one is.
const MODES: [(&str, &str); 4] = [("low", "light"), ("medium", "standard"), ("high", "high"), ("ultra", "ultra")];
fn effort_of_mode(model: &str) -> Option<&'static str> { MODES.iter().find(|m| m.1 == model).map(|m| m.0) }
/// The effort of an engine; a mode chosen when each was a row of its own says it by its name.
pub fn effort(engine: &Engine) -> String {
    if engine.client == Client::Perplexity && engine.effort.is_empty() { if let Some(level) = effort_of_mode(&engine.model) { return level.into(); } }
    engine.effort.clone()
}
/// What the program of Perplexity is asked for: a mode goes by its own name and takes no effort beside it.
pub fn sent(engine: &Engine) -> Engine {
    if engine.client != Client::Perplexity || effort_of_mode(&engine.model).is_none() { return engine.clone(); }
    let mode = MODES.iter().find(|m| m.0 == engine.effort).map_or(engine.model.as_str(), |m| m.1);
    Engine::new(engine.client, mode, "")
}
fn grok(text: &str) -> Vec<ModelOption> {
    let mut seen = HashSet::new();
    text.split(|c: char| c.is_whitespace() || ",()*".contains(c)).filter(|w| w.starts_with("grok-") && seen.insert(*w)).map(|id| ModelOption::new(id, id.into(), &LEVELS[..3])).collect()
}
/// «gemini-4-neon-high» is the model and its effort.
pub fn split(id: &str) -> (&str, Option<&str>) {
    match id.rsplit_once('-') { Some((family, level)) if LEVELS.contains(&level) => (family, Some(level)), _ => (id, None) }
}
/// A model of Anthropic that Antigravity lends beside its own, by its id («claude-opus-5-5-high») or by its name
/// («Claude Opus 5.5»). It answers through Antigravity and counts against the limit Antigravity keeps for other houses.
pub fn lent(client: Client, model: &str) -> bool { client == Client::Antigravity && model.get(..6).is_some_and(|m| m.eq_ignore_ascii_case("claude")) }
/// The ones of Antigravity that share a task out among others by themselves. They have no effort to choose, and answer as any other.
pub fn orchestrator(client: Client, model: &str) -> bool { client == Client::Antigravity && model.contains("orchestrator") }
/// Rows of `agy models`: the id, a tab and a name such as «Gemini 4 Neon (High)».
fn antigravity(text: &str) -> Vec<ModelOption> {
    let mut all: Vec<ModelOption> = vec![];
    for row in text.lines() {
        let Some((id, name)) = row.split_once('\t') else { continue };
        let (id, name) = (id.trim(), name.trim());
        if id.contains(' ') || id.is_empty() { continue; }
        let (family, level) = split(id);
        let Some(level) = level else { all.push(ModelOption::new(id, name.into(), &[])); continue };
        if let Some(one) = all.iter_mut().find(|m| m.variants.values().any(|v| split(v).0 == family)) {
            one.variants.insert(level.into(), id.into());
            one.levels = LEVELS.iter().filter(|l| one.variants.contains_key(**l)).map(|l| l.to_string()).collect();
        } else {
            let name = name.strip_suffix(')').and_then(|n| n.rsplit_once('(')).map_or(name, |(n, _)| n.trim_end());
            all.push(ModelOption { id: id.into(), name: name.into(), levels: vec![level.into()], variants: BTreeMap::from([(level.into(), id.into())]), preferred: level.into() });
        }
    }
    all
}

/// What was read last of the two long lists, near a million letters each: they are asked for several times in each drawing.
type Once = Mutex<Option<(String, Vec<ModelOption>)>>;
static CODEX: Once = Mutex::new(None);
static DEVIN: Once = Mutex::new(None);
fn read_once(once: &Once, text: &str, read: fn(&str) -> Vec<ModelOption>) -> Vec<ModelOption> {
    if text.is_empty() { return vec![]; }
    let mut last = once.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, all)) = last.as_ref().filter(|l| l.0 == text) { return all.clone(); }
    let all = read(text);
    *last = Some((text.to_owned(), all.clone()));
    all
}
/// Looks up the exact Devin variant UID for a model and effort from the cached Devin model list.
pub fn devin_variant(model: &str, effort: &str) -> Option<String> {
    let last = DEVIN.lock().unwrap_or_else(|e| e.into_inner());
    let (_, all) = last.as_ref()?;
    all.iter().find(|m| m.id == model || m.variants.values().any(|v| v == model)).and_then(|m| m.variants.get(effort).cloned())
}
/// Resolves the concrete model UID for an engine when a client encodes effort in the model UID.
pub fn resolved(engine: &Engine, lists: &Lists) -> String {
    if engine.client == Client::Devin && !engine.model.is_empty() && !engine.effort.is_empty() {
        if let Some(uid) = option(engine, lists).and_then(|m| m.variants.get(&engine.effort).cloned()) { return uid; }
    }
    engine.model.clone()
}
/// Splits a Devin family label into its non-numeric family stem and numeric version tuple so older generations can be pruned.
fn devin_version(name: &str) -> (String, Vec<u64>) {
    let (mut words, mut nums) = (Vec::new(), Vec::new());
    for raw in name.split(|c: char| c.is_whitespace() || c == '-').filter(|w| !w.is_empty()) {
        let low = raw.to_lowercase();
        let rest = low.strip_prefix(['v', 'k']).filter(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit() || c == '.'));
        if let Some(digits) = rest {
            words.push(low[..1].to_owned());
            nums.extend(digits.split('.').filter_map(|n| n.parse::<u64>().ok()));
        } else if low.chars().all(|c| c.is_ascii_digit() || c == '.') {
            nums.extend(low.split('.').filter_map(|n| n.parse::<u64>().ok()));
        } else {
            words.push(low);
        }
    }
    (words.join(" "), nums)
}
/// Every model of a client, without «Automático».
pub fn models(client: Client, lists: &Lists) -> Vec<ModelOption> {
    match client {
        Client::Claude => claude(lists), Client::Codex => read_once(&CODEX, &lists.codex, codex), Client::Devin => read_once(&DEVIN, &lists.devin, devin), Client::Cursor => vec![],
        Client::Grok => grok(&lists.grok), Client::Antigravity => antigravity(&lists.antigravity), Client::Opencode => opencode(&lists.opencode), Client::Perplexity => perplexity(&lists.perplexity),
    }
}
/// Numbers inside a name compare as numbers: «v10» is after «v4.1».
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |s: &str| { let mut all: Vec<(u64, String)> = vec![]; for c in s.chars() { match (c.to_digit(10), all.last_mut()) { (Some(d), Some(last)) if last.1.is_empty() => last.0 = last.0 * 10 + d as u64, (Some(d), _) => all.push((d as u64, String::new())), (None, Some(last)) if !last.1.is_empty() => last.1.push(c), (None, _) => all.push((0, c.into())) } } all };
    parts(a).cmp(&parts(b))
}
/// The ones in the chat's menu: the Gemini with efforts, its orchestrators and what Antigravity lends from Anthropic, DeepSeek and MiMo Flash,
/// and the newest Grok.
pub fn offered(client: Client, lists: &Lists) -> Vec<ModelOption> {
    let all = models(client, lists);
    match client {
        Client::Antigravity => all.into_iter().filter(|m| orchestrator(client, &m.id) || (m.id.starts_with("gemini-") || lent(client, &m.id)) && !m.levels.is_empty()).collect(),
        Client::Opencode => ["deepseek", "mimo"].iter().filter_map(|family| all.iter().filter(|m| m.id.contains(family)).max_by(|a, b| natural(&a.id, &b.id)).cloned()).collect(),
        Client::Grok => {
            let version = |id: &str| id.split('-').nth(1).unwrap_or("").to_owned();
            match all.iter().map(|m| version(&m.id)).max_by(|a, b| natural(a, b)) { Some(top) => all.into_iter().filter(|m| version(&m.id) == top).collect(), None => all }
        }
        Client::Devin => {
            // Skip Fusion (thousands of pairwise combinations) and keep the newest version of each family line.
            let clean: Vec<ModelOption> = all.into_iter().filter(|m| !m.name.eq_ignore_ascii_case("fusion")).collect();
            let mut best: BTreeMap<String, Vec<u64>> = BTreeMap::new();
            for m in &clean {
                let (stem, ver) = devin_version(&m.name);
                if best.get(&stem).is_none_or(|b| *b < ver) { best.insert(stem, ver); }
            }
            let mut kept_stems = HashSet::new();
            clean.into_iter().filter(|m| {
                let (stem, ver) = devin_version(&m.name);
                best.get(&stem).is_some_and(|b| *b == ver) && kept_stems.insert(stem)
            }).collect()
        }
        _ => all,
    }
}
/// Antigravity and Devin name one model by any of its efforts, and Perplexity its modes.
pub fn same(a: &str, b: &str, client: Client) -> bool { a == b || client == Client::Perplexity && effort_of_mode(a).is_some() && effort_of_mode(b).is_some() || matches!(client, Client::Antigravity | Client::Devin) && split(a).0 == split(b).0 }
/// The row of an engine's model, by any of its names.
pub fn option(engine: &Engine, lists: &Lists) -> Option<ModelOption> {
    if engine.model.is_empty() { return Some(ModelOption::automatic()); }
    let all = models(engine.client, lists);
    all.iter().find(|m| same(&m.id, &engine.model, engine.client) || m.variants.values().any(|v| v == &engine.model)).cloned()
        // Conversations of before name Claude's models whole: «claude-opus-5-6».
        .or_else(|| (engine.client == Client::Claude).then(|| all.into_iter().find(|m| engine.model.starts_with(&format!("claude-{}", m.id)))).flatten())
}
/// The efforts of a chosen model.
pub fn levels(engine: &Engine, lists: &Lists) -> Vec<String> {
    let found = option(engine, lists).map(|m| m.levels).unwrap_or_default();
    // Without Codex's list, the efforts every one of its models takes.
    if found.is_empty() && engine.client == Client::Codex && !engine.model.is_empty() { return LEVELS[..4].iter().map(|l| l.to_string()).collect(); }
    found
}
/// The effort a model answers with if it is chosen now: the one there was when it has it, else high, else its own.
pub fn keep(levels: &[String], preferred: &str, effort: &str) -> String {
    let has = |l: &str| levels.iter().any(|x| x == l);
    if has(effort) { effort.into() } else if has("high") { "high".into() } else if has(preferred) { preferred.into() } else { levels.first().cloned().unwrap_or_default() }
}

fn capital(word: &str) -> String { let mut c = word.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
/// «claude-opus-5-6» is «Claude Opus 5.6».
fn anthropic(name: &str) -> String {
    let parts: Vec<&str> = name.split('-').collect();
    if parts.len() >= 4 && parts[2].parse::<u32>().is_ok() && parts[3].parse::<u32>().is_ok() && parts[3].len() <= 2 { format!("Claude {} {}.{}", capital(parts[1]), parts[2], parts[3]) }
    else { name.split('-').map(capital).collect::<Vec<_>>().join(" ") }
}
/// The name of a model for people.
pub fn display(key: &str, client: Client, lists: &Lists) -> String {
    let low = key.to_lowercase();
    if key.is_empty() { return tf!("{} · Automático", client.brand()); }
    if let Some((id, latest)) = CLAUDE.iter().find(|c| c.0 == low) { return format!("Claude {}", lists.claude.get(*id).map_or(*latest, String::as_str)); }
    match client {
        Client::Antigravity if lent(client, key) => anthropic(split(key).0),
        // «gemini-pro-orchestrator» runs on Carbon, as its own list says.
        Client::Antigravity if orchestrator(client, key) => tf!("Orquestador {}", if low.contains("neon") { "Neon" } else { "Carbon" }),
        Client::Antigravity => split(key).0.split('-').map(capital).collect::<Vec<_>>().join(" "),
        // «grok-4.7-build-fast» is «Grok 4.7 Build Fast».
        Client::Grok => key.split('-').map(|w| if w.starts_with(|c: char| c.is_ascii_digit()) { w.into() } else { capital(w) }).collect::<Vec<_>>().join(" "),
        // «opencode/deepseek-v4.1-flash-free» is «DeepSeek V4.1 Flash».
        Client::Opencode => key.rsplit('/').next().unwrap_or(key).replace("-free", "").split('-').map(|w| match w.to_lowercase().as_str() {
            "deepseek" => "DeepSeek".into(), "mimo" => "MiMo".into(), "minimax" => "MiniMax".into(), "glm" => "GLM".into(),
            _ if w.starts_with('v') && w[1..].starts_with(|c: char| c.is_ascii_digit()) => format!("V{}", &w[1..]),
            _ => capital(w),
        }).collect::<Vec<_>>().join(" "),
        Client::Claude => anthropic(key.split('[').next().unwrap_or(key)),
        // «gpt-6.3-astra» is «GPT-6.3 Astra».
        Client::Codex => { let parts: Vec<&str> = key.split('-').collect(); if parts.len() > 1 && parts[0].eq_ignore_ascii_case("gpt") { std::iter::once(format!("GPT-{}", parts[1])).chain(parts[2..].iter().map(|w| capital(w))).collect::<Vec<_>>().join(" ") } else { key.into() } }
        Client::Devin => models(client, lists).into_iter().find(|m| m.id == key || m.variants.values().any(|v| v == key)).map_or_else(|| crate::model::nice(split(key).0), |m| m.name),
        Client::Cursor | Client::Perplexity => models(client, lists).into_iter().find(|m| same(&m.id, key, client)).map_or_else(|| key.into(), |m| m.name),
    }
}
/// The name without the family it is already under.
pub fn short(key: &str, client: Client, lists: &Lists) -> String {
    if key.is_empty() { return "Auto".into(); }
    // Among the models of Gemini, the one of Anthropic keeps the name of its house.
    if lent(client, key) { return display(key, client, lists); }
    display(key, client, lists).replace("Claude ", "").replace("Gemini · ", "")
}
pub fn label(level: &str) -> &str {
    match level { "" => "Auto", "low" => t!("Bajo"), "medium" => t!("Medio"), "high" => t!("Alto"), "xhigh" => t!("Muy alto"), "max" => t!("Máximo"), "ultra" => t!("Ultra"), "persistent" => t!("Persistente"), other => other }
}
/// What each one is for, told in a word or two.
pub fn about(key: &str) -> &'static str {
    let family = split(key).0;
    match family {
        "gpt-6.3-astra" => t!("El más capaz"), "gpt-6.2-sol" => t!("Rápido, para código"), "gpt-6.2-astra" => t!("La anterior"),
        m if m == "fable" || m.starts_with("claude-fable") => t!("Lo más difícil"), m if m == "opus" || m.starts_with("claude-opus") => t!("Trabajo complejo"),
        m if m.contains("orchestrator") => t!("Reparte la tarea entre varios"),
        m if m == "sonnet" || m.starts_with("claude-sonnet") => t!("Día a día"), m if m == "haiku" || m.starts_with("claude-haiku") => t!("El más rápido"),
        _ => "",
    }
}
/// The folder of Codex, where it keeps what it knows of its models.
pub fn codex_home() -> PathBuf { if let Some(at) = crate::people::folder(crate::model::Client::Codex) { return at; } std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| crate::process::home().join(".codex")) }

#[cfg(test)]
mod tests {
    use super::*;
    fn lists() -> Lists {
        Lists {
            codex: r#"{"models":[{"slug":"gpt-6.3-astra","display_name":"GPT-6.3-Astra","visibility":"list","supported_reasoning_levels":[{"effort":"low"},{"effort":"ultra"}]},{"slug":"gpt-5","visibility":"list"},{"slug":"x","visibility":"hide"}]}"#.into(),
            grok: "Available models:\n  * grok-4.7 (default)\n  - grok-4.7-build-fast\n  - grok-4.5\n".into(),
            opencode: "opencode/big-pickle\nopencode/deepseek-v4.1-flash-free\nopencode/deepseek-v3-flash-free\nopencode/mimo-v2-flash-free\nopencode/gpt-6\nanthropic/x".into(),
            antigravity: "gemini-4-neon-low\tGemini 4 Neon (Low)\ngemini-4-neon-high\tGemini 4 Neon (High)\nclaude-x\tClaude X\nFetching models...".into(),
            devin: r#"{"families":[{"family_label":"SWE 2","variants":[{"model_uid":"swe-2-m","label":"SWE 2 Medium"},{"model_uid":"swe-2-h","label":"SWE 2 High"},{"model_uid":"swe-2-f","label":"SWE 2 High Fast"}]}]}"#.into(),
            claude: BTreeMap::new(),
            perplexity: crate::connectors::perplexity::listed(&["light".into(), "standard".into(), "ultra".into()], &[("m1".into(), "Modelo Uno".into(), vec!["none".into(), "high".into(), "low".into()])]),
        }
    }
    fn ids(all: &[ModelOption]) -> Vec<&str> { all.iter().map(|m| m.id.as_str()).collect() }
    #[test]
    fn what_each_client_offers() {
        let l = lists();
        assert_eq!(ids(&offered(Client::Claude, &l)), ["fable", "opus", "sonnet", "haiku"]);
        assert_eq!((ids(&offered(Client::Codex, &l)), offered(Client::Codex, &l)[0].name.as_str()), (vec!["gpt-6.3-astra"], "GPT-6.3 Astra"));
        assert_eq!(ids(&offered(Client::Grok, &l)), ["grok-4.7", "grok-4.7-build-fast"]);
        assert_eq!(ids(&offered(Client::Opencode, &l)), ["opencode/deepseek-v4.1-flash-free", "opencode/mimo-v2-flash-free"]);
        let gemini = offered(Client::Antigravity, &l);
        assert_eq!((ids(&gemini), gemini[0].name.as_str(), gemini[0].levels.clone()), (vec!["gemini-4-neon-low"], "Gemini 4 Neon", vec!["low".to_string(), "high".into()]));
        let own = models(Client::Perplexity, &l);
        assert_eq!((ids(&own), own[1].levels.join(" ").as_str(), display("m1", Client::Perplexity, &l).as_str()), (vec!["standard", "m1"], "low high", "Modelo Uno"));
        // The modes are the efforts of one row, and those chosen by their name before are still it.
        assert_eq!((own[0].levels.join(" ").as_str(), own[0].preferred.as_str()), ("low medium ultra", "medium"));
        let old = Engine::new(Client::Perplexity, "ultra", "");
        assert_eq!((option(&old, &l).unwrap().id.as_str(), effort(&old).as_str(), sent(&old)), ("standard", "ultra", old.clone()));
        assert_eq!(sent(&Engine::new(Client::Perplexity, "standard", "low")), Engine::new(Client::Perplexity, "light", ""));
        assert_eq!(sent(&Engine::new(Client::Perplexity, "m1", "low")), Engine::new(Client::Perplexity, "m1", "low"));
        let swe = models(Client::Devin, &l);
        assert_eq!((swe[0].levels.clone(), swe[0].preferred.as_str(), swe[0].variants["high"].as_str()), (vec!["medium".to_string(), "high".into()], "medium", "swe-2-h"));
        assert!(offered(Client::Cursor, &l).is_empty() && offered(Client::Codex, &Lists::default()).is_empty());
    }
    #[test]
    fn devin_prunes_old_generations_and_matches_variants() {
        let l = Lists {
            devin: r#"{"families":[
                {"family_label":"Adaptive","variants":[{"model_uid":"adaptive","label":"Adaptive"}]},
                {"family_label":"SWE-2.1","variants":[{"model_uid":"swe-2-1-medium","label":"SWE-2.1 Medium"},{"model_uid":"swe-2-1-high","label":"SWE-2.1 High"},{"model_uid":"swe-2-1-high-lightning","label":"SWE-2.1 Ultrafast High"}]},
                {"family_label":"SWE-2","variants":[{"model_uid":"swe-2-high","label":"SWE-2 High"}]},
                {"family_label":"GLM-5.2","variants":[{"model_uid":"glm-5-2","label":"GLM-5.2 High"},{"model_uid":"glm-5-2-1m","label":"GLM-5.2 High 1M"}]},
                {"family_label":"Fusion","variants":[{"model_uid":"fusion-a-b","label":"Fusion (A + B)"}]}
            ]}"#.into(),
            ..Lists::default()
        };
        assert_eq!(ids(&offered(Client::Devin, &l)), ["adaptive", "swe-2-1-medium", "glm-5-2"]);
        assert_eq!(resolved(&Engine::new(Client::Devin, "swe-2-1-medium", "high"), &l), "swe-2-1-high");
        assert_eq!(resolved(&Engine::new(Client::Devin, "glm-5-2", "high"), &l), "glm-5-2");
        assert!(same("swe-2-1-medium", "swe-2-1-high", Client::Devin));
        assert_eq!(display("swe-2-1-high", Client::Devin, &l), "SWE-2.1");
        assert_eq!(display("swe-2-1-high", Client::Devin, &Lists::default()), "SWE 2.1");
        assert_eq!(levels(&Engine::new(Client::Devin, "swe-2-1-high", "high"), &l), ["medium", "high"]);
    }
    /// Antigravity also lends the models of Anthropic: they are offered beside the Gemini ones, with their own name.
    #[test]
    fn what_antigravity_lends_from_anthropic() {
        let l = Lists { antigravity: "Fetching available models...\ngemini-4-neon-high\tGemini Neon (High)\ngemini-pro-orchestrator\tOrchestrator (Carbon)\nclaude-opus-5-5-low\tClaude Opus 5.5 (Low)\nclaude-opus-5-5-medium\tClaude Opus 5.5 (Medium)\nclaude-opus-5-5-high\tClaude Opus 5.5 (High)\nclaude-sonnet-5-5-low\tClaude Sonnet 5.5 (Low)\nclaude-x\tClaude X".into(), ..Lists::default() };
        let all = offered(Client::Antigravity, &l);
        assert_eq!(ids(&all), ["gemini-4-neon-high", "gemini-pro-orchestrator", "claude-opus-5-5-low", "claude-sonnet-5-5-low"]);
        assert_eq!((display("gemini-pro-orchestrator", Client::Antigravity, &l), short("gemini-pro-orchestrator-neon", Client::Antigravity, &l), levels(&Engine::new(Client::Antigravity, "gemini-pro-orchestrator", "high"), &l)), ("Orquestador Carbon".to_string(), "Orquestador Neon".to_string(), vec![]));
        let all: Vec<ModelOption> = all.into_iter().filter(|m| !orchestrator(Client::Antigravity, &m.id)).collect();
        assert_eq!((all[1].name.as_str(), all[1].levels.clone(), all[1].variants["high"].as_str()), ("Claude Opus 5.5", vec!["low".to_string(), "medium".into(), "high".into()], "claude-opus-5-5-high"));
        for key in ["claude-opus-5-5-low", "claude-opus-5-5-high", "claude-opus-5-5"] {
            assert_eq!((display(key, Client::Antigravity, &l), short(key, Client::Antigravity, &l)), ("Claude Opus 5.5".to_string(), "Claude Opus 5.5".to_string()), "{key}");
        }
        assert_eq!((short("gemini-4-neon-high", Client::Antigravity, &l), short("opus", Client::Claude, &l), about("claude-sonnet-5-5-low")), ("Gemini 4 Neon".to_string(), "Opus 5.6".to_string(), "Día a día"));
        assert!(same("claude-opus-5-5-low", "claude-opus-5-5-high", Client::Antigravity) && !same("claude-opus-5-5-low", "claude-sonnet-5-5-low", Client::Antigravity));
        assert_eq!(levels(&Engine::new(Client::Antigravity, "claude-opus-5-5-high", "high"), &l), ["low", "medium", "high"]);
        // By the id or by the name, and only when Antigravity is who answers.
        assert!(lent(Client::Antigravity, "claude-opus-5-5-high") && lent(Client::Antigravity, "Claude Opus 5.5 High"));
        assert!(!lent(Client::Antigravity, "gemini-4-neon-high") && !lent(Client::Claude, "claude-opus-5-6") && !lent(Client::Antigravity, "") && !lent(Client::Antigravity, "clau"));
    }
    #[test]
    fn names_and_efforts() {
        let l = lists();
        for (key, client, name) in [("opus", Client::Claude, "Claude Opus 5.6"), ("claude-opus-5-6[1m]", Client::Claude, "Claude Opus 5.6"), ("gemini-4-neon-high", Client::Antigravity, "Gemini 4 Neon"),
            ("grok-4.7-build-fast", Client::Grok, "Grok 4.7 Build Fast"), ("opencode/deepseek-v4.1-flash-free", Client::Opencode, "DeepSeek V4.1 Flash"), ("gpt-6.2-sol", Client::Codex, "GPT-6.2 Sol"), ("", Client::Antigravity, "Gemini · Automático")] {
            assert_eq!(display(key, client, &l), name);
        }
        assert!(same("gemini-4-neon-low", "gemini-4-neon-high", Client::Antigravity) && !same("a-low", "a-high", Client::Codex));
        assert_eq!(levels(&Engine::new(Client::Claude, "claude-opus-5-6", ""), &l).len(), 5);
        assert_eq!(levels(&Engine::new(Client::Codex, "gpt-9", ""), &l).len(), 4);
        let five: Vec<String> = LEVELS[..5].iter().map(|s| s.to_string()).collect();
        assert_eq!((keep(&five, "", "max"), keep(&five, "", "ultra"), keep(&five[..2], "medium", ""), keep(&[], "", "max")), ("max".into(), "high".into(), "medium".into(), "".into()));
    }
    #[test]
    fn claude_tells_its_names() {
        let mut l = Lists::default();
        assert!(learn_claude(&mut l, &[serde_json::json!({"value": "opus", "displayName": "Opus 5.9"}), serde_json::json!({"value": "sonnet", "displayName": "Default"})]));
        assert_eq!(display("opus", Client::Claude, &l), "Claude Opus 5.9");
    }
    /// The list is long and asked for in each drawing: it is read once, and again when it is another.
    #[test]
    fn a_long_list_is_read_once() {
        let list = |name: &str| Lists { codex: format!(r#"{{"models":[{{"slug":"gpt-6.3-x","display_name":"{name}","visibility":"list"}}]}}"#), ..Lists::default() };
        let name = |l: &Lists| models(Client::Codex, l)[0].name.clone();
        let (one, other) = (list("Uno"), list("Otro"));
        assert_eq!((name(&one), name(&one), name(&other), name(&one)), ("Uno".into(), "Uno".into(), "Otro".into(), "Uno".into()));
    }
}
