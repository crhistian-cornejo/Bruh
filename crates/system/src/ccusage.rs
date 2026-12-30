//! Real token and API-equivalent USD analytics via `ccusage` CLI (`daily --by-agent --json --offline` and `blocks --json --offline`).
//! Results are cached on disk (`ccusage.json`) so the bar popover and dashboard render immediately on frame one and refresh off-thread.
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    process::{Command, Stdio},
};

use chrono::{Datelike, Days, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    process::{Leash, hidden},
    usage::{Client, Spent},
    words::{capital, now},
};

/// One model's token and cost counters inside a single day (and optionally agent).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelEntry {
    pub model: String,
    pub agent: String,
    pub input: u64,
    pub output: u64,
    pub cache_create: u64,
    pub cache_read: u64,
    pub cost: f64,
}
impl ModelEntry {
    pub fn total_tokens(&self) -> u64 {
        self.input.saturating_add(self.output).saturating_add(self.cache_create).saturating_add(self.cache_read)
    }
    pub fn cached(&self) -> u64 {
        self.cache_create.saturating_add(self.cache_read)
    }
}

/// One agent's aggregated usage for a single calendar day.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentDay {
    pub agent: String,
    pub input: u64,
    pub output: u64,
    pub cache_create: u64,
    pub cache_read: u64,
    pub total_tokens: u64,
    pub cost: f64,
    pub models: Vec<ModelEntry>,
}

/// One calendar day (`YYYY-MM-DD`) across all detected agents.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DayRecord {
    pub date: String,
    pub input: u64,
    pub output: u64,
    pub cache_create: u64,
    pub cache_read: u64,
    pub total_tokens: u64,
    pub cost: f64,
    pub agents: Vec<AgentDay>,
    pub models: Vec<ModelEntry>,
}

/// One 5-hour billing block returned by `ccusage blocks --json --offline --recent`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BlockRecord {
    pub id: String,
    pub start: String,
    pub end: String,
    pub active: bool,
    pub gap: bool,
    pub entries: u64,
    pub input: u64,
    pub output: u64,
    pub cache_create: u64,
    pub cache_read: u64,
    pub total_tokens: u64,
    pub cost: f64,
    pub tokens_per_min: f64,
    pub cost_per_hour: f64,
    pub projected_cost: f64,
    pub models: Vec<String>,
}

/// Cached local report produced by `ccusage`. Saved format only grows (`#[serde(default)]`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Report {
    pub version: String,
    pub fetched_at: f64,
    pub range_days: u32,
    pub days: Vec<DayRecord>,
    pub blocks: Vec<BlockRecord>,
    pub available: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchError {
    Missing,
    Failed(String),
}

/// Canonical lowercase key for an agent string reported by `ccusage`.
pub fn canonical_agent(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "claude" | "claude-code" | "claudecode" => "claude".into(),
        "codex" | "chatgpt" | "openai" => "codex".into(),
        "antigravity" | "agy" => "antigravity".into(),
        "gemini" | "gemini-cli" => "gemini".into(),
        "opencode" | "open-code" => "opencode".into(),
        "grok" | "grok-build" => "grok".into(),
        "cursor" => "cursor".into(),
        "devin" => "devin".into(),
        "copilot" | "github-copilot" => "copilot".into(),
        other if !other.is_empty() => other.to_owned(),
        _ => "other".into(),
    }
}

/// Maps a `ccusage` agent identifier onto Bruh's known `Client` enum when one matches.
pub fn client_of(agent: &str) -> Option<Client> {
    match canonical_agent(agent).as_str() {
        "claude" => Some(Client::Claude),
        "codex" => Some(Client::Codex),
        "antigravity" | "gemini" => Some(Client::Antigravity),
        "grok" => Some(Client::Grok),
        "opencode" => Some(Client::Opencode),
        "cursor" => Some(Client::Cursor),
        "devin" => Some(Client::Devin),
        _ => None,
    }
}

/// Canonical `ccusage` agent key for a Bruh `Client`.
pub fn agent_of(client: Client) -> &'static str {
    match client {
        Client::Claude => "claude",
        Client::Codex => "codex",
        Client::Antigravity => "antigravity",
        Client::Grok => "grok",
        Client::Opencode => "opencode",
        Client::Cursor => "cursor",
        Client::Devin => "devin",
    }
}

/// Human-readable brand label for any `ccusage` agent.
pub fn agent_brand(agent: &str) -> String {
    match canonical_agent(agent).as_str() {
        "claude" => "Claude".into(),
        "codex" => "ChatGPT".into(),
        "antigravity" => "Antigravity".into(),
        "gemini" => "Gemini CLI".into(),
        "opencode" => "OpenCode".into(),
        "grok" => "Grok".into(),
        "cursor" => "Cursor".into(),
        "devin" => "Devin".into(),
        "copilot" => "Copilot".into(),
        "cline" => "Cline".into(),
        "amp" => "Amp".into(),
        "goose" => "Goose".into(),
        "pi" => "Pi".into(),
        "kimi" => "Kimi".into(),
        "qwen" => "Qwen".into(),
        "droid" => "Droid".into(),
        "openclaw" => "OpenClaw".into(),
        "other" => t!("Otros").to_owned(),
        other => capital(other),
    }
}

/// Finds the `ccusage` CLI binary without touching real user data during puppet/test scripts.
pub fn binary() -> Option<PathBuf> {
    if std::env::var_os("BRUH_SCRIPT").is_some() {
        return None;
    }
    bruh_core::process::find("ccusage")
}

fn run_ccusage(program: &PathBuf, args: &[&str], timeout_secs: f64) -> Result<Vec<u8>, FetchError> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PATH", bruh_core::process::path())
        .env("NO_COLOR", "1");
    let mut child = hidden(&mut cmd)
        .spawn()
        .map_err(|e| FetchError::Failed(e.to_string()))?;
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let _leash = Leash::new(child, timeout_secs);
    let mut out = Vec::new();
    let mut err = Vec::new();
    if let Some(ref mut s) = stdout {
        let _ = std::io::Read::read_to_end(s, &mut out);
    }
    if let Some(ref mut s) = stderr {
        let _ = std::io::Read::read_to_end(s, &mut err);
    }
    if out.is_empty() {
        let msg = String::from_utf8_lossy(&err).trim().to_owned();
        return Err(FetchError::Failed(if msg.is_empty() {
            t!("ccusage no devolvió datos.").to_owned()
        } else {
            msg
        }));
    }
    Ok(out)
}

/// Reads `ccusage --version` (fast, cached by callers).
pub fn version(program: &PathBuf) -> String {
    run_ccusage(program, &["--version"], 4.0)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).trim().to_owned())
        .unwrap_or_default()
}

/// Runs `ccusage daily --by-agent --json --offline --since YYYY-MM-DD` for `days` calendar days (inclusive of today).
pub fn fetch_daily(days: u32) -> Result<Report, FetchError> {
    let Some(program) = binary() else {
        return Err(FetchError::Missing);
    };
    let span = days.clamp(1, 365);
    let since_date = Local::now()
        .date_naive()
        .checked_sub_days(Days::new(u64::from(span.saturating_sub(1))))
        .unwrap_or_else(|| Local::now().date_naive());
    let since = since_date.format("%Y-%m-%d").to_string();
    let raw = run_ccusage(
        &program,
        &["daily", "--by-agent", "--json", "--offline", "--since", &since],
        20.0,
    )?;
    let value: Value = serde_json::from_slice(&raw)
        .map_err(|e| FetchError::Failed(format!("JSON inválido de ccusage: {e}")))?;
    let mut report = parse_daily(&value, span, now())
        .ok_or_else(|| FetchError::Failed(t!("Formato inesperado en la salida de ccusage.").to_owned()))?;
    report.version = version(&program);
    report.available = true;
    Ok(report)
}

/// Runs `ccusage blocks --json --offline --recent` to obtain active 5-hour billing blocks and burn rate.
pub fn fetch_blocks() -> Result<Vec<BlockRecord>, FetchError> {
    let Some(program) = binary() else {
        return Err(FetchError::Missing);
    };
    let raw = run_ccusage(&program, &["blocks", "--json", "--offline", "--recent"], 15.0)?;
    let value: Value = serde_json::from_slice(&raw)
        .map_err(|e| FetchError::Failed(format!("JSON inválido de ccusage blocks: {e}")))?;
    Ok(parse_blocks(&value))
}

fn u64_of(v: &Value, key: &str) -> u64 {
    v.get(key)
        .and_then(|x| x.as_u64().or_else(|| x.as_f64().map(|f| f.max(0.0).round() as u64)))
        .unwrap_or(0)
}
fn f64_of(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0).max(0.0)
}

fn parse_model_breakdowns(list: &Value, agent: &str) -> Vec<ModelEntry> {
    let Some(arr) = list.as_array() else { return vec![] };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let model = item
            .get("modelName")
            .or_else(|| item.get("model"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if model.is_empty() {
            continue;
        }
        let input = u64_of(item, "inputTokens");
        let output = u64_of(item, "outputTokens");
        let cache_create = u64_of(item, "cacheCreationTokens")
            .saturating_add(u64_of(item, "cacheCreationInputTokens"));
        let cache_read = u64_of(item, "cacheReadTokens")
            .saturating_add(u64_of(item, "cacheReadInputTokens"));
        let cost = f64_of(item, "cost").max(f64_of(item, "costUSD")).max(f64_of(item, "totalCost"));
        out.push(ModelEntry {
            model: model.to_owned(),
            agent: agent.to_owned(),
            input,
            output,
            cache_create,
            cache_read,
            cost,
        });
    }
    out
}

/// Parses `ccusage daily --by-agent --json` into a typed [`Report`].
pub fn parse_daily(root: &Value, range_days: u32, fetched_at: f64) -> Option<Report> {
    let rows = root.get("daily")?.as_array()?;
    let mut days = Vec::with_capacity(rows.len());
    for row in rows {
        let date = row
            .get("period")
            .or_else(|| row.get("date"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if date.len() < 10 {
            continue;
        }
        let date = date[..10].to_owned();
        let input = u64_of(row, "inputTokens");
        let output = u64_of(row, "outputTokens");
        let cache_create = u64_of(row, "cacheCreationTokens")
            .saturating_add(u64_of(row, "cacheCreationInputTokens"));
        let cache_read = u64_of(row, "cacheReadTokens")
            .saturating_add(u64_of(row, "cacheReadInputTokens"));
        let sum_tokens = input.saturating_add(output).saturating_add(cache_create).saturating_add(cache_read);
        let total_tokens = u64_of(row, "totalTokens").max(sum_tokens);
        let cost = f64_of(row, "totalCost").max(f64_of(row, "costUSD"));

        let mut agents = Vec::new();
        let mut models = Vec::new();
        if let Some(agent_arr) = row.get("agents").and_then(Value::as_array) {
            for a in agent_arr {
                let name = canonical_agent(a.get("agent").and_then(Value::as_str).unwrap_or("other"));
                let a_in = u64_of(a, "inputTokens");
                let a_out = u64_of(a, "outputTokens");
                let a_cc = u64_of(a, "cacheCreationTokens")
                    .saturating_add(u64_of(a, "cacheCreationInputTokens"));
                let a_cr = u64_of(a, "cacheReadTokens")
                    .saturating_add(u64_of(a, "cacheReadInputTokens"));
                let a_sum = a_in.saturating_add(a_out).saturating_add(a_cc).saturating_add(a_cr);
                let a_tot = u64_of(a, "totalTokens").max(a_sum);
                let a_cost = f64_of(a, "totalCost").max(f64_of(a, "costUSD"));
                let a_models = parse_model_breakdowns(a.get("modelBreakdowns").unwrap_or(&Value::Null), &name);
                models.extend(a_models.iter().cloned());
                if a_tot > 0 || a_cost > 0.0 {
                    agents.push(AgentDay {
                        agent: name,
                        input: a_in,
                        output: a_out,
                        cache_create: a_cc,
                        cache_read: a_cr,
                        total_tokens: a_tot,
                        cost: a_cost,
                        models: a_models,
                    });
                }
            }
        }
        // Fallback when `--by-agent` wasn't emitted or only top-level `modelBreakdowns` exist.
        if models.is_empty() {
            let fallback_agent = row
                .get("agent")
                .and_then(Value::as_str)
                .filter(|a| *a != "all")
                .map(canonical_agent)
                .unwrap_or_else(|| "claude".into());
            models = parse_model_breakdowns(row.get("modelBreakdowns").unwrap_or(&Value::Null), &fallback_agent);
        }
        days.push(DayRecord {
            date,
            input,
            output,
            cache_create,
            cache_read,
            total_tokens,
            cost,
            agents,
            models,
        });
    }
    days.sort_by(|a, b| a.date.cmp(&b.date));
    Some(Report {
        version: String::new(),
        fetched_at,
        range_days,
        days,
        blocks: vec![],
        available: true,
    })
}

/// Parses `ccusage blocks --json` into typed [`BlockRecord`]s.
pub fn parse_blocks(root: &Value) -> Vec<BlockRecord> {
    let Some(arr) = root.get("blocks").and_then(Value::as_array) else { return vec![] };
    arr.iter()
        .filter_map(|b| {
            let id = b.get("id").and_then(Value::as_str)?.to_owned();
            let gap = b.get("isGap").and_then(Value::as_bool).unwrap_or(false);
            let active = b.get("isActive").and_then(Value::as_bool).unwrap_or(false);
            let tc = b.get("tokenCounts").unwrap_or(&Value::Null);
            let input = u64_of(tc, "inputTokens");
            let output = u64_of(tc, "outputTokens");
            let cache_create = u64_of(tc, "cacheCreationInputTokens").max(u64_of(tc, "cacheCreationTokens"));
            let cache_read = u64_of(tc, "cacheReadInputTokens").max(u64_of(tc, "cacheReadTokens"));
            let sum = input.saturating_add(output).saturating_add(cache_create).saturating_add(cache_read);
            let total_tokens = u64_of(b, "totalTokens").max(sum);
            let burn = b.get("burnRate").unwrap_or(&Value::Null);
            let proj = b.get("projection").unwrap_or(&Value::Null);
            let models = b
                .get("models")
                .and_then(Value::as_array)
                .map(|m| m.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                .unwrap_or_default();
            Some(BlockRecord {
                id,
                start: b.get("startTime").and_then(Value::as_str).unwrap_or("").to_owned(),
                end: b.get("endTime").and_then(Value::as_str).unwrap_or("").to_owned(),
                active,
                gap,
                entries: u64_of(b, "entries"),
                input,
                output,
                cache_create,
                cache_read,
                total_tokens,
                cost: f64_of(b, "costUSD").max(f64_of(b, "totalCost")),
                tokens_per_min: f64_of(burn, "tokensPerMinute"),
                cost_per_hour: f64_of(burn, "costPerHour"),
                projected_cost: f64_of(proj, "totalCost"),
                models,
            })
        })
        .collect()
}

impl Report {
    pub fn has_data(&self) -> bool {
        !self.days.is_empty()
    }

    /// Merges a fresh daily fetch into an existing cached report without discarding older loaded history.
    pub fn merge_daily(&mut self, incoming: Report) {
        if !incoming.version.is_empty() {
            self.version = incoming.version;
        }
        self.fetched_at = incoming.fetched_at.max(self.fetched_at);
        self.available = self.available || incoming.available;
        self.range_days = self.range_days.max(incoming.range_days);

        let cutoff = Local::now()
            .date_naive()
            .checked_sub_days(Days::new(u64::from(incoming.range_days.saturating_sub(1))))
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default();

        // Keep older days outside the freshly queried window, replace everything inside it with the fresh truth.
        let mut by_date: BTreeMap<String, DayRecord> = self
            .days
            .drain(..)
            .filter(|d| d.date < cutoff)
            .map(|d| (d.date.clone(), d))
            .collect();
        for day in incoming.days {
            by_date.insert(day.date.clone(), day);
        }
        // Retain up to 180 days on disk.
        let keep_since = Local::now()
            .date_naive()
            .checked_sub_days(Days::new(180))
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default();
        self.days = by_date
            .into_values()
            .filter(|d| d.date >= keep_since)
            .collect();
    }

    /// Produces per-model `Spent` rows for the bar popover (`Hoy` = 1, `7 días` = 7), merged with live runs.
    pub fn bar_rows(&self, days: u64, live: &HashMap<String, BTreeMap<String, Spent>>, limit: usize) -> Vec<(String, Spent, bool)> {
        let today = Local::now().date_naive();
        let first = today
            .checked_sub_days(Days::new(days.saturating_sub(1)))
            .unwrap_or(today)
            .format("%Y-%m-%d")
            .to_string();

        let mut acc: BTreeMap<String, Spent> = BTreeMap::new();
        for day in self.days.iter().filter(|d| d.date >= first) {
            for m in &day.models {
                let client = client_of(&m.agent).unwrap_or(Client::Claude);
                let key = normalize_model_key(&m.model, client);
                let entry = acc.entry(key).or_insert(Spent { client, ..Spent::default() });
                entry.input += m.input as i64;
                entry.cached += m.cached() as i64;
                entry.output += m.output as i64;
                entry.cost += m.cost;
                if entry.turns == 0 {
                    entry.turns = 1;
                }
            }
        }
        let mut live_names = Vec::new();
        for bill in live.values() {
            for (model, spent) in bill {
                let key = normalize_model_key(model, spent.client);
                live_names.push(key.clone());
                acc.entry(key).or_insert(*spent);
            }
        }
        let mut rows: Vec<(String, Spent, bool)> = acc
            .into_iter()
            .map(|(model, spent)| {
                let is_live = live_names.contains(&model);
                (model, spent, is_live)
            })
            .collect();
        rows.sort_by(|a, b| {
            b.2.cmp(&a.2)
                .then_with(|| b.1.tokens().cmp(&a.1.tokens()))
                .then_with(|| b.1.cost.total_cmp(&a.1.cost))
                .then_with(|| a.0.cmp(&b.0))
        });
        rows.truncate(limit);
        rows
    }

    /// Total estimated USD cost and tokens over the last `days` calendar days (inclusive of today).
    pub fn period_totals(&self, days: u64) -> (u64, f64) {
        let today = Local::now().date_naive();
        let first = today
            .checked_sub_days(Days::new(days.saturating_sub(1)))
            .unwrap_or(today)
            .format("%Y-%m-%d")
            .to_string();
        self.days
            .iter()
            .filter(|d| d.date >= first)
            .fold((0u64, 0.0f64), |(tok, cost), d| (tok.saturating_add(d.total_tokens), cost + d.cost))
    }

    /// Builds a complete dashboard [`Summary`] for `days` (1, 7, 30, 90) and optional single-agent filter.
    pub fn summarize(&self, days: u32, agent_filter: Option<&str>, today: NaiveDate) -> Summary {
        let span = days.max(1);
        let start = today.checked_sub_days(Days::new(u64::from(span - 1))).unwrap_or(today);
        let start_s = start.format("%Y-%m-%d").to_string();
        let end_s = today.format("%Y-%m-%d").to_string();

        // Previous period of identical length for real delta badges.
        let prev_end = start.checked_sub_days(Days::new(1));
        let prev_start = prev_end.and_then(|pe| pe.checked_sub_days(Days::new(u64::from(span - 1))));
        let prev_bounds = prev_start.zip(prev_end).map(|(a, b)| (a.format("%Y-%m-%d").to_string(), b.format("%Y-%m-%d").to_string()));

        let filter = agent_filter.map(canonical_agent);

        let by_date: HashMap<&str, &DayRecord> = self.days.iter().map(|d| (d.date.as_str(), d)).collect();

        // 1. Unfiltered agent breakdown across the window so provider pills always show all active providers.
        let mut agent_acc: HashMap<String, (u64, u64, u64, u64, u64, f64, std::collections::HashSet<String>)> = HashMap::new();
        for d in self.days.iter().filter(|d| d.date >= start_s && d.date <= end_s) {
            for a in &d.agents {
                let key = canonical_agent(&a.agent);
                let e = agent_acc.entry(key).or_default();
                e.0 = e.0.saturating_add(a.input);
                e.1 = e.1.saturating_add(a.output);
                e.2 = e.2.saturating_add(a.cache_create);
                e.3 = e.3.saturating_add(a.cache_read);
                e.4 = e.4.saturating_add(a.total_tokens);
                e.5 += a.cost;
                for m in &a.models {
                    e.6.insert(m.model.clone());
                }
            }
        }
        let unfiltered_tokens: u64 = agent_acc.values().map(|v| v.4).sum();
        let unfiltered_cost: f64 = agent_acc.values().map(|v| v.5).sum();
        let mut agents: Vec<AgentSummary> = agent_acc
            .into_iter()
            .map(|(agent, (input, output, cache_create, cache_read, total_tokens, cost, models))| {
                let cache_denom = input.saturating_add(cache_create).saturating_add(cache_read);
                let cache_hit_rate = if cache_denom > 0 { cache_read as f64 / cache_denom as f64 * 100.0 } else { 0.0 };
                AgentSummary {
                    agent,
                    input,
                    output,
                    cache_create,
                    cache_read,
                    total_tokens,
                    cost,
                    share_tokens: if unfiltered_tokens > 0 { total_tokens as f64 / unfiltered_tokens as f64 } else { 0.0 },
                    share_cost: if unfiltered_cost > 0.0 { cost / unfiltered_cost } else { 0.0 },
                    cache_hit_rate,
                    model_count: models.len(),
                }
            })
            .collect();
        agents.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens).then_with(|| b.cost.total_cmp(&a.cost)));

        // 2. Dense calendar timeline and filtered totals.
        let mut total_input = 0u64;
        let mut total_output = 0u64;
        let mut total_cc = 0u64;
        let mut total_cr = 0u64;
        let mut total_tokens = 0u64;
        let mut total_cost = 0.0f64;
        let mut active_days = 0usize;
        let mut peak_day: Option<(String, u64, f64)> = None;
        let mut timeline = Vec::with_capacity(span as usize);

        for offset in 0..span {
            let date = start.checked_add_days(Days::new(u64::from(offset))).unwrap_or(today);
            let ds = date.format("%Y-%m-%d").to_string();
            let mut d_in = 0u64;
            let mut d_out = 0u64;
            let mut d_cc = 0u64;
            let mut d_cr = 0u64;
            let mut d_tot = 0u64;
            let mut d_cost = 0.0f64;
            let mut splits: Vec<(String, u64, f64)> = Vec::new();

            if let Some(rec) = by_date.get(ds.as_str()) {
                if let Some(ref wanted) = filter {
                    for a in rec.agents.iter().filter(|a| canonical_agent(&a.agent) == *wanted) {
                        d_in = d_in.saturating_add(a.input);
                        d_out = d_out.saturating_add(a.output);
                        d_cc = d_cc.saturating_add(a.cache_create);
                        d_cr = d_cr.saturating_add(a.cache_read);
                        d_tot = d_tot.saturating_add(a.total_tokens);
                        d_cost += a.cost;
                        splits.push((wanted.clone(), a.total_tokens, a.cost));
                    }
                } else {
                    d_in = rec.input;
                    d_out = rec.output;
                    d_cc = rec.cache_create;
                    d_cr = rec.cache_read;
                    d_tot = rec.total_tokens;
                    d_cost = rec.cost;
                    for a in &rec.agents {
                        if a.total_tokens > 0 || a.cost > 0.0 {
                            splits.push((canonical_agent(&a.agent), a.total_tokens, a.cost));
                        }
                    }
                    splits.sort_by(|a, b| b.1.cmp(&a.1));
                }
            }
            if d_tot > 0 || d_cost > 0.0 {
                active_days += 1;
                if peak_day.as_ref().is_none_or(|p| d_tot > p.1) {
                    peak_day = Some((ds.clone(), d_tot, d_cost));
                }
            }
            total_input = total_input.saturating_add(d_in);
            total_output = total_output.saturating_add(d_out);
            total_cc = total_cc.saturating_add(d_cc);
            total_cr = total_cr.saturating_add(d_cr);
            total_tokens = total_tokens.saturating_add(d_tot);
            total_cost += d_cost;

            let label = format!("{:02}/{:02}", date.day(), date.month());
            timeline.push(TimelineDay {
                date: ds,
                label,
                input: d_in,
                output: d_out,
                cache_create: d_cc,
                cache_read: d_cr,
                total_tokens: d_tot,
                total_cost: d_cost,
                by_agent: splits,
            });
        }

        // 3. Previous period totals for real % deltas (only when our report actually covers previous days).
        let (prev_tokens, prev_cost) = if let Some((ps, pe)) = prev_bounds {
            let mut found = false;
            let (mut pt, mut pc) = (0u64, 0.0f64);
            for d in self.days.iter().filter(|d| d.date >= ps && d.date <= pe) {
                found = true;
                if let Some(ref wanted) = filter {
                    for a in d.agents.iter().filter(|a| canonical_agent(&a.agent) == *wanted) {
                        pt = pt.saturating_add(a.total_tokens);
                        pc += a.cost;
                    }
                } else {
                    pt = pt.saturating_add(d.total_tokens);
                    pc += d.cost;
                }
            }
            if found && (pt > 0 || pc > 0.0) { (Some(pt), Some(pc)) } else { (None, None) }
        } else {
            (None, None)
        };

        // 4. Per-model breakdown inside the filtered window.
        let mut model_acc: HashMap<(String, String), (u64, u64, u64, u64, f64)> = HashMap::new();
        for d in self.days.iter().filter(|d| d.date >= start_s && d.date <= end_s) {
            for m in &d.models {
                let agent = canonical_agent(&m.agent);
                if filter.as_deref().is_some_and(|w| w != agent) {
                    continue;
                }
                let e = model_acc.entry((m.model.clone(), agent)).or_default();
                e.0 = e.0.saturating_add(m.input);
                e.1 = e.1.saturating_add(m.output);
                e.2 = e.2.saturating_add(m.cache_create);
                e.3 = e.3.saturating_add(m.cache_read);
                e.4 += m.cost;
            }
        }
        let mut models: Vec<ModelSummary> = model_acc
            .into_iter()
            .map(|((model, agent), (input, output, cache_create, cache_read, cost))| {
                let tot = input.saturating_add(output).saturating_add(cache_create).saturating_add(cache_read);
                let cache_denom = input.saturating_add(cache_create).saturating_add(cache_read);
                let cache_hit_rate = if cache_denom > 0 { cache_read as f64 / cache_denom as f64 * 100.0 } else { 0.0 };
                ModelSummary {
                    model,
                    agent,
                    input,
                    output,
                    cache_create,
                    cache_read,
                    total_tokens: tot,
                    cost,
                    share_tokens: if total_tokens > 0 { tot as f64 / total_tokens as f64 } else { 0.0 },
                    share_cost: if total_cost > 0.0 { cost / total_cost } else { 0.0 },
                    cache_hit_rate,
                }
            })
            .collect();
        models.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens).then_with(|| b.cost.total_cmp(&a.cost)));

        // 5. 12-week (84-day) calendar heatmap aligned Monday..Sunday.
        let weekday_offset = today.weekday().num_days_from_monday() as u64;
        let end_sunday = today.checked_add_days(Days::new(6 - weekday_offset)).unwrap_or(today);
        let heat_start = end_sunday.checked_sub_days(Days::new(12 * 7 - 1)).unwrap_or(today);
        let mut raw_heat: Vec<(String, u64, f64, bool)> = Vec::with_capacity(84);
        let mut max_heat_tok = 0u64;
        for i in 0..84u64 {
            let d = heat_start.checked_add_days(Days::new(i)).unwrap_or(today);
            let future = d > today;
            let ds = d.format("%Y-%m-%d").to_string();
            let (tok, cost) = if future {
                (0, 0.0)
            } else if let Some(rec) = by_date.get(ds.as_str()) {
                if let Some(ref wanted) = filter {
                    rec.agents
                        .iter()
                        .filter(|a| canonical_agent(&a.agent) == *wanted)
                        .fold((0u64, 0.0f64), |(t, c), a| (t.saturating_add(a.total_tokens), c + a.cost))
                } else {
                    (rec.total_tokens, rec.cost)
                }
            } else {
                (0, 0.0)
            };
            max_heat_tok = max_heat_tok.max(tok);
            raw_heat.push((ds, tok, cost, future));
        }
        let heatmap: Vec<HeatmapCell> = raw_heat
            .into_iter()
            .map(|(date, tokens, cost, future)| {
                let intensity = if future || tokens == 0 || max_heat_tok == 0 {
                    0.0
                } else {
                    // Sqrt compression so moderately active days remain visible next to extreme spikes.
                    ((tokens as f64 / max_heat_tok as f64).sqrt() as f32).clamp(0.14, 1.0)
                };
                HeatmapCell { date, tokens, cost, intensity, future }
            })
            .collect();

        let cache_denom = total_input.saturating_add(total_cc).saturating_add(total_cr);
        let cache_hit_rate = if cache_denom > 0 { total_cr as f64 / cache_denom as f64 * 100.0 } else { 0.0 };
        let cost_per_million = if total_tokens > 0 { total_cost / (total_tokens as f64 / 1_000_000.0) } else { 0.0 };
        let avg_divisor = active_days.max(1) as u64;

        let active_block = self.blocks.iter().rev().find(|b| b.active && !b.gap).cloned();
        let recent_blocks = self.blocks.iter().filter(|b| !b.gap).cloned().collect();

        Summary {
            days: span,
            total_tokens,
            input: total_input,
            output: total_output,
            cache_create: total_cc,
            cache_read: total_cr,
            total_cost,
            prev_tokens,
            prev_cost,
            cache_hit_rate,
            cost_per_million,
            avg_daily_tokens: total_tokens / avg_divisor,
            avg_daily_cost: total_cost / avg_divisor as f64,
            active_days,
            peak_day,
            timeline,
            heatmap,
            agents,
            models,
            active_block,
            recent_blocks,
        }
    }
}

fn normalize_model_key(model: &str, client: Client) -> String {
    const LEVELS: [&str; 7] = ["low", "medium", "high", "xhigh", "max", "ultra", "persistent"];
    match model.rsplit_once('-') {
        Some((family, level)) if client == Client::Antigravity && LEVELS.contains(&level) => family.to_owned(),
        _ => model.to_owned(),
    }
}

#[derive(Clone, Debug, Default)]
pub struct TimelineDay {
    pub date: String,
    pub label: String,
    pub input: u64,
    pub output: u64,
    pub cache_create: u64,
    pub cache_read: u64,
    pub total_tokens: u64,
    pub total_cost: f64,
    pub by_agent: Vec<(String, u64, f64)>,
}

#[derive(Clone, Debug, Default)]
pub struct HeatmapCell {
    pub date: String,
    pub tokens: u64,
    pub cost: f64,
    pub intensity: f32,
    pub future: bool,
}

#[derive(Clone, Debug, Default)]
pub struct AgentSummary {
    pub agent: String,
    pub input: u64,
    pub output: u64,
    pub cache_create: u64,
    pub cache_read: u64,
    pub total_tokens: u64,
    pub cost: f64,
    pub share_tokens: f64,
    pub share_cost: f64,
    pub cache_hit_rate: f64,
    pub model_count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct ModelSummary {
    pub model: String,
    pub agent: String,
    pub input: u64,
    pub output: u64,
    pub cache_create: u64,
    pub cache_read: u64,
    pub total_tokens: u64,
    pub cost: f64,
    pub share_tokens: f64,
    pub share_cost: f64,
    pub cache_hit_rate: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub days: u32,
    pub total_tokens: u64,
    pub input: u64,
    pub output: u64,
    pub cache_create: u64,
    pub cache_read: u64,
    pub total_cost: f64,
    pub prev_tokens: Option<u64>,
    pub prev_cost: Option<f64>,
    pub cache_hit_rate: f64,
    pub cost_per_million: f64,
    pub avg_daily_tokens: u64,
    pub avg_daily_cost: f64,
    pub active_days: usize,
    pub peak_day: Option<(String, u64, f64)>,
    pub timeline: Vec<TimelineDay>,
    pub heatmap: Vec<HeatmapCell>,
    pub agents: Vec<AgentSummary>,
    pub models: Vec<ModelSummary>,
    pub active_block: Option<BlockRecord>,
    pub recent_blocks: Vec<BlockRecord>,
}

/// Compact token formatting supporting billions (`B`), millions (`M`) and thousands (`K`/`mil`).
pub fn format_tokens(n: u64) -> String {
    let sep = if bruh_lang::now() == bruh_lang::Lang::Es { ',' } else { '.' };
    if n < 1_000 {
        n.to_string()
    } else if n < 1_000_000 {
        if n < 10_000 {
            format!("{:.1} K", n as f64 / 1e3).replace('.', &sep.to_string())
        } else {
            format!("{} K", n / 1_000)
        }
    } else if n < 1_000_000_000 {
        format!("{:.1} M", n as f64 / 1e6).replace('.', &sep.to_string())
    } else {
        format!("{:.2} B", n as f64 / 1e9).replace('.', &sep.to_string())
    }
}

/// Formats an API-equivalent USD amount concisely (`$0.04`, `$17.38`, `$1,245`, `$12.4K`).
pub fn format_usd(amount: f64) -> String {
    let a = amount.max(0.0);
    if a < 0.01 && a > 0.0 {
        "<$0.01".into()
    } else if a < 100.0 {
        format!("${a:.2}")
    } else if a < 10_000.0 {
        let rounded = a.round() as u64;
        if rounded >= 1_000 {
            format!("${},{:03}", rounded / 1_000, rounded % 1_000)
        } else {
            format!("${a:.1}")
        }
    } else {
        format!("${:.1}K", a / 1_000.0)
    }
}

/// Formats a percentage with one decimal (`94,2 %` in Spanish, `94.2%` otherwise).
pub fn format_pct(pct: f64) -> String {
    let clamped = pct.clamp(0.0, 100.0);
    if bruh_lang::now() == bruh_lang::Lang::Es {
        format!("{:.1} %", clamped).replace('.', ",")
    } else {
        format!("{:.1}%", clamped)
    }
}

/// Human-scale translation of a token count (~0.75 words/token, ~350 words/page ≈ 466 tokens/page).
pub fn format_pages(tokens: u64) -> String {
    let pages = tokens / 466;
    if pages == 0 {
        t!("< 1 página").to_owned()
    } else if pages < 1_000 {
        tf!("≈ {n} páginas", n = pages)
    } else if pages < 1_000_000 {
        tf!("≈ {n} mil páginas", n = pages / 1_000)
    } else {
        let books = pages / 300;
        tf!("≈ {n} mil libros", n = (books / 1_000).max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_daily_by_agent_and_summarizes_accurately() {
        let sample = json!({
            "daily": [
                {
                    "period": "2026-12-28",
                    "agent": "all",
                    "inputTokens": 100_000,
                    "outputTokens": 25_000,
                    "cacheCreationTokens": 50_000,
                    "cacheReadTokens": 825_000,
                    "totalTokens": 1_000_000,
                    "totalCost": 4.5,
                    "agents": [
                        {
                            "agent": "claude",
                            "inputTokens": 80_000,
                            "outputTokens": 20_000,
                            "cacheCreationTokens": 40_000,
                            "cacheReadTokens": 660_000,
                            "totalTokens": 800_000,
                            "totalCost": 3.8,
                            "modelBreakdowns": [
                                {"modelName": "claude-opus-5", "inputTokens": 80_000, "outputTokens": 20_000, "cacheCreationTokens": 40_000, "cacheReadTokens": 660_000, "cost": 3.8}
                            ]
                        },
                        {
                            "agent": "codex",
                            "inputTokens": 20_000,
                            "outputTokens": 5_000,
                            "cacheCreationTokens": 10_000,
                            "cacheReadTokens": 165_000,
                            "totalTokens": 200_000,
                            "totalCost": 0.7,
                            "modelBreakdowns": [
                                {"modelName": "gpt-6.3-astra", "inputTokens": 20_000, "outputTokens": 5_000, "cacheCreationTokens": 10_000, "cacheReadTokens": 165_000, "cost": 0.7}
                            ]
                        }
                    ]
                },
                {
                    "period": "2026-12-29",
                    "agent": "all",
                    "inputTokens": 200_000,
                    "outputTokens": 50_000,
                    "cacheCreationTokens": 100_000,
                    "cacheReadTokens": 1_650_000,
                    "totalTokens": 2_000_000,
                    "totalCost": 9.0,
                    "agents": [
                        {
                            "agent": "claude",
                            "inputTokens": 200_000,
                            "outputTokens": 50_000,
                            "cacheCreationTokens": 100_000,
                            "cacheReadTokens": 1_650_000,
                            "totalTokens": 2_000_000,
                            "totalCost": 9.0,
                            "modelBreakdowns": [
                                {"modelName": "claude-opus-5", "inputTokens": 200_000, "outputTokens": 50_000, "cacheCreationTokens": 100_000, "cacheReadTokens": 1_650_000, "cost": 9.0}
                            ]
                        }
                    ]
                }
            ]
        });

        let report = parse_daily(&sample, 7, 1000.0).unwrap();
        assert_eq!(report.days.len(), 2);
        let today = NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();

        let sum = report.summarize(7, None, today);
        assert_eq!(sum.total_tokens, 3_000_000);
        assert!((sum.total_cost - 13.5).abs() < 1e-6);
        assert_eq!(sum.timeline.len(), 7);
        assert_eq!(sum.heatmap.len(), 84);
        assert_eq!(sum.agents.len(), 2);
        assert_eq!(sum.models.len(), 2);
        assert_eq!(sum.peak_day.as_ref().unwrap().0, "2026-12-29");

        // Filter to codex only.
        let codex = report.summarize(7, Some("codex"), today);
        assert_eq!(codex.total_tokens, 200_000);
        assert_eq!(codex.models.len(), 1);
        // Unfiltered agents stay visible for filter pills.
        assert_eq!(codex.agents.len(), 2);

        // Previous day delta when viewing 1 day (Dec 29 vs Dec 28).
        let one = report.summarize(1, None, today);
        assert_eq!(one.total_tokens, 2_000_000);
        assert_eq!(one.prev_tokens, Some(1_000_000));
    }

    #[test]
    fn parses_blocks_and_formats_values() {
        let blocks = parse_blocks(&json!({
            "blocks": [
                {"id": "gap", "isGap": true, "isActive": false},
                {
                    "id": "2026-12-29T18:00:00.000Z",
                    "startTime": "2026-12-29T18:00:00.000Z",
                    "endTime": "2026-12-29T23:00:00.000Z",
                    "isActive": true,
                    "isGap": false,
                    "entries": 42,
                    "totalTokens": 5_000_000,
                    "costUSD": 12.34,
                    "tokenCounts": {"inputTokens": 50_000, "outputTokens": 20_000, "cacheCreationInputTokens": 30_000, "cacheReadInputTokens": 4_900_000},
                    "burnRate": {"tokensPerMinute": 45_000.0, "costPerHour": 5.5},
                    "projection": {"totalCost": 27.5},
                    "models": ["claude-opus-5"]
                }
            ]
        }));
        assert_eq!(blocks.len(), 2);
        assert!(blocks[1].active);
        assert_eq!(blocks[1].total_tokens, 5_000_000);
        assert!((blocks[1].cost_per_hour - 5.5).abs() < 1e-6);

        assert_eq!(format_usd(0.004), "<$0.01");
        assert_eq!(format_usd(17.38), "$17.38");
        assert_eq!(format_usd(2659.14), "$2,659");
        assert_eq!(format_usd(12_450.0), "$12.4K");
    }
}
