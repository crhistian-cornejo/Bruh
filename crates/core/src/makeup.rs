//! What fills the head of the model, as its own client counts it. Claude and Grok say it by kind, Codex and OpenCode by how it
//! was read, and the rest give only the total. What nobody counted is not made up: there are no parts then.
use crate::model::{Chat, Client, Head};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Fill { System, Apps, Skills, Memory, Agents, Messages, Cached, Fresh, Answer, Thinking,
    /// One that a newer Bruh wrote.
    #[default] Other }
const NAMES: [(Fill, &str); 10] = [(Fill::System, "system"), (Fill::Apps, "apps"), (Fill::Skills, "skills"), (Fill::Memory, "memory"), (Fill::Agents, "agents"), (Fill::Messages, "messages"),
    (Fill::Cached, "cached"), (Fill::Fresh, "fresh"), (Fill::Answer, "answer"), (Fill::Thinking, "thinking")];
impl Fill {
    pub fn key(self) -> &'static str { NAMES.iter().find(|n| n.0 == self).map_or("other", |n| n.1) }
}
impl Serialize for Fill { fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> { to.serialize_str(self.key()) } }
impl<'a> Deserialize<'a> for Fill {
    fn deserialize<D: serde::Deserializer<'a>>(from: D) -> Result<Fill, D::Error> { let word = String::deserialize(from)?; Ok(NAMES.iter().find(|n| n.1 == word).map_or(Fill::Other, |n| n.0)) }
}

/// Names that begin with this are Bruh's, and are said in the language of the window. The rest are of the client.
pub const OWN: char = '@';
/// How many of a kind are told one by one.
const TOLD: usize = 5;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Part { pub kind: Fill, pub tokens: u64,
    /// What it is made of, the biggest first.
    pub of: Vec<(String, u64)> }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Makeup {
    pub client: Client, pub parts: Vec<Part>,
    /// Where it sums up by itself, when it says so and nobody chose another.
    pub limit: u64,
    /// Tools it knows of and has not loaded, which take nothing.
    pub idle: usize,
}

/// The biggest ones by name, and the others together, so that they add up to the whole.
fn told(mut all: Vec<(String, u64)>, whole: u64) -> Vec<(String, u64)> {
    all.retain(|a| a.1 > 0);
    all.sort_by_key(|a| std::cmp::Reverse(a.1));
    if all.len() > TOLD + 1 { all.truncate(TOLD); }
    let rest = whole.saturating_sub(all.iter().map(|a| a.1).sum());
    if rest > 0 && !all.is_empty() { all.push(("@rest".into(), rest)); }
    all
}
fn list(v: &Value) -> impl Iterator<Item = &Value> { v.as_array().into_iter().flatten() }

impl Makeup {
    /// From Claude's `get_context_usage`. `own` is whether its own limit is the one that counts.
    pub fn claude(v: &Value, own: bool) -> Option<Makeup> {
        let of = |id: &str| list(&v["categories"]).find(|c| c["id"] == id).and_then(|c| c["tokens"].as_u64()).unwrap_or(0);
        let n = |v: &Value| v["tokens"].as_u64().unwrap_or(0);
        let named = |v: &Value, key: &str| list(v).map(|m| (m[key].as_str().unwrap_or("").to_owned(), n(m))).collect::<Vec<_>>();
        let (words, tools, loaded, orders) = (of("system_prompt"), of("system_tools"), of("mcp_tools"), of("mcp_instructions"));
        if words + tools == 0 { return None; }
        let mut servers: Vec<(String, u64)> = vec![];
        for tool in list(&v["mcpTools"]).filter(|t| t["isLoaded"] == true) {
            let name = tool["serverName"].as_str().unwrap_or("");
            match servers.iter_mut().find(|s| s.0 == name) { Some(s) => s.1 += n(tool), None => servers.push((name.to_owned(), n(tool))) }
        }
        servers.push(("@orders".into(), orders));
        let part = |kind, tokens, all| Part { kind, tokens, of: told(all, tokens) };
        // It may be about to sum up earlier than what it says of its window: that is what it does then.
        let limit = v["autoCompactThreshold"].as_u64().map_or(0, |limit| {
            let spare = v["maxTokens"].as_u64().unwrap_or(limit).saturating_sub(limit);
            v["autoWindowAhead"].as_u64().map_or(limit, |ahead| limit.min(ahead.saturating_sub(spare)))
        });
        Some(Makeup { client: Client::Claude, limit: if own { limit } else { 0 }, idle: list(&v["mcpTools"]).filter(|t| t["isLoaded"] == false).count(), parts: vec![
            part(Fill::System, words + tools, vec![("@words".into(), words), ("@tools".into(), tools)]),
            part(Fill::Apps, loaded + orders, servers),
            part(Fill::Skills, of("skills"), named(&v["skills"]["skillFrontmatter"], "name")),
            part(Fill::Memory, of("memory_files"), named(&v["memoryFiles"], "path")),
            part(Fill::Agents, of("custom_agents"), named(&v["agents"], "agentType")),
            part(Fill::Messages, of("messages"), vec![]),
        ] })
    }
    /// From Grok's `session/info`. Its skills and rules travel inside of the messages, so they are taken out of them.
    pub fn grok(v: &Value) -> Option<Makeup> {
        let n = |k: &str| v[k].as_u64().unwrap_or(0);
        let (words, tools) = (n("systemPromptTokens"), n("toolDefinitionsTokens"));
        if words + tools == 0 { return None; }
        let (mut skills, mut memory) = (vec![], vec![]);
        for c in list(&v["usageCategories"]) {
            let (name, tokens) = (c["label"].as_str().unwrap_or(""), c["tokens"].as_u64().unwrap_or(0));
            if name.contains('.') { memory.push((name.to_owned(), tokens)); } else { skills.push((name.to_owned(), tokens)); }
        }
        let part = |kind, all: Vec<(String, u64)>| { let tokens = all.iter().map(|a| a.1).sum(); Part { kind, tokens, of: told(all, tokens) } };
        let inside: u64 = skills.iter().chain(&memory).map(|a| a.1).sum();
        Some(Makeup { client: Client::Grok, limit: n("total") * n("autoCompactThresholdPercent") / 100, idle: 0, parts: vec![
            part(Fill::System, vec![("@words".into(), words), ("@tools".into(), tools)]), part(Fill::Skills, skills), part(Fill::Memory, memory),
            Part { kind: Fill::Messages, tokens: n("messageTokens").saturating_sub(inside), of: vec![] },
        ] })
    }
    /// How the last step was read, for who does not say what of.
    pub fn read(client: Client, [cached, fresh, answer, thinking]: [u64; 4]) -> Makeup {
        let parts = [(Fill::Cached, cached), (Fill::Fresh, fresh), (Fill::Answer, answer), (Fill::Thinking, thinking)];
        Makeup { client, limit: 0, idle: 0, parts: parts.map(|(kind, tokens)| Part { kind, tokens, of: vec![] }).into() }
    }
    /// What does not go away by summing up.
    pub fn fixed(&self) -> u64 { self.parts.iter().filter(|p| p.kind != Fill::Messages).map(|p| p.tokens).sum() }
    /// The parts for what is held now. The conversation goes on after it was counted, and all that grows is the messages.
    pub fn at(&self, used: u64) -> Vec<Part> {
        let mut all: Vec<Part> = self.parts.iter().filter(|p| p.kind != Fill::Messages).cloned().collect();
        let Some(said) = self.parts.iter().find(|p| p.kind == Fill::Messages) else { return if self.fixed() == used { all.retain(|p| p.tokens > 0); all } else { vec![] } };
        if self.fixed() > used { return vec![]; }
        all.push(Part { tokens: used - self.fixed(), ..said.clone() });
        all.retain(|p| p.tokens > 0);
        all
    }
}

/// What is in the head of this conversation now, or nothing when its client only gives the total.
pub fn of(chat: &Chat) -> Vec<Part> {
    let head: Head = chat.context.unwrap_or_default();
    chat.makeup.as_ref().map(|m| m.at(head.clamped_used())).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn usage() -> Value {
        json!({"totalTokens": 214926, "maxTokens": 1000000, "autoCompactThreshold": 967000, "autoWindowAhead": 400000,
            "categories": [{"id": "system_prompt", "tokens": 2978}, {"id": "system_tools", "tokens": 10697}, {"id": "mcp_tools", "tokens": 14430}, {"id": "mcp_instructions", "tokens": 7639},
                {"id": "mcp_tools_deferred", "tokens": 900000}, {"id": "skills", "tokens": 9948}, {"id": "memory_files", "tokens": 1686}, {"id": "messages", "tokens": 167321}, {"id": "free_space", "tokens": 5}],
            "mcpTools": [{"serverName": "bruh", "tokens": 9000, "isLoaded": true}, {"serverName": "bruh", "tokens": 5000, "isLoaded": true}, {"serverName": "Canva", "tokens": 430, "isLoaded": true}, {"serverName": "Canva", "tokens": 800, "isLoaded": false}],
            "memoryFiles": [{"path": "/a/CLAUDE.md", "tokens": 1350}, {"path": "/b/CLAUDE.md", "tokens": 336}],
            "skills": {"skillFrontmatter": (0..9).map(|i| json!({"name": format!("s{i}"), "tokens": 100 + i})).collect::<Vec<_>>()}})
    }
    #[test]
    fn claude_says_what_of_and_the_rest_are_messages() {
        let m = Makeup::claude(&usage(), true).unwrap();
        // What waits without loading takes nothing, and it sums up where it does and not where it says.
        assert_eq!((m.limit, m.idle, m.fixed()), (367_000, 1, 47_378));
        let at = |used: u64| m.at(used);
        assert_eq!(at(214_699).iter().map(|p| p.tokens).sum::<u64>(), 214_699);
        assert_eq!(at(214_699).last().map(|p| (p.kind, p.tokens)), Some((Fill::Messages, 167_321)));
        assert_eq!(at(230_000).last().map(|p| p.tokens), Some(230_000 - 47_378));
        assert!(at(4_000).is_empty(), "less than what never leaves is another count");
        assert_eq!(m.parts[1].of, [("bruh".into(), 14_000), ("@orders".into(), 7_639), ("Canva".into(), 430)]);
        let skills = &m.parts[2].of;
        assert_eq!((skills.len(), skills.last().map(|s| s.0.as_str()), skills.iter().map(|s| s.1).sum::<u64>()), (6, Some("@rest"), 9_948));
        assert_eq!(Makeup::claude(&usage(), false).unwrap().limit, 0);
        assert!(Makeup::claude(&json!({}), true).is_none());
    }
    #[test]
    fn grok_carries_its_rules_inside_the_messages() {
        let m = Makeup::grok(&json!({"used": 20000, "total": 256000, "systemPromptTokens": 3000, "toolDefinitionsTokens": 9000, "messageTokens": 6000, "autoCompactThresholdPercent": 80,
            "usageCategories": [{"label": "Skills", "tokens": 1500}, {"label": "AGENTS.md", "tokens": 500}]})).unwrap();
        assert_eq!((m.limit, m.fixed()), (204_800, 14_000));
        assert_eq!(m.at(20_000).iter().map(|p| (p.kind, p.tokens)).collect::<Vec<_>>(), [(Fill::System, 12_000), (Fill::Skills, 1_500), (Fill::Memory, 500), (Fill::Messages, 6_000)]);
    }
    #[test]
    fn who_only_counts_the_reading_says_that() {
        let m = Makeup::read(Client::Codex, [90, 10, 5, 0]);
        assert_eq!(m.at(105).iter().map(|p| p.kind).collect::<Vec<_>>(), [Fill::Cached, Fill::Fresh, Fill::Answer]);
        assert!(m.at(200).is_empty());
    }
    #[test]
    fn a_kind_of_a_newer_bruh_is_still_read() {
        let part: Part = serde_json::from_value(json!({"kind": "dreams", "tokens": 3})).unwrap();
        assert_eq!((part.kind, part.tokens), (Fill::Other, 3));
        let m = Makeup::claude(&usage(), true).unwrap();
        assert_eq!(serde_json::from_value::<Makeup>(serde_json::to_value(&m).unwrap()).unwrap(), m);
    }
}
