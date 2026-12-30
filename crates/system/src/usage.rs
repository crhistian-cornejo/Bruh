//! What is left of each subscription, as its own client reports it, and what Bruh has spent.
use std::{collections::{BTreeMap, HashMap}, io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Command, Stdio}};

use chrono::{DateTime, Datelike, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{prefs::{Prefs, keep}, process::{Leash, hidden}, words::{capital, now, rule}};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Client { #[serde(rename = "ChatGPT")] Codex, #[default] Claude, Devin, Cursor, Grok, Antigravity, #[serde(rename = "OpenCode")] Opencode }
impl Client {
    /// The ones that report their limits without spending a message.
    pub const REPORTING: [Self; 3] = [Self::Claude, Self::Codex, Self::Antigravity];
    pub fn brand(self) -> &'static str {
        match self { Self::Codex => "ChatGPT", Self::Claude => "Claude", Self::Devin => "Devin", Self::Cursor => "Cursor", Self::Grok => "Grok", Self::Antigravity => "Gemini", Self::Opencode => "OpenCode" }
    }
}

/// One of the limits of a subscription.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quota {
    pub name: String,
    /// From 0 to 100.
    pub used: f64,
    pub resets: Option<f64>,
    /// Applies to one model and not to the whole plan.
    pub scoped: bool,
}
impl Quota {
    /// A limit that has renewed since it was read says nothing.
    pub fn current(&self) -> bool { self.current_at(now()) }
    pub fn current_at(&self, at: f64) -> bool { self.resets.is_none_or(|r| r > at) }
    /// Whether this limit spans a week (or several days) rather than a short 5-hour window.
    pub fn is_weekly(&self) -> bool { self.name.starts_with("Semana") || self.name.contains("días") }
    pub fn is_short(&self) -> bool { !self.is_weekly() }
    pub fn remaining(&self, at: f64) -> f64 { if self.current_at(at) { (100.0 - self.used).clamp(0.0, 100.0) } else { 100.0 } }
}

/// Extra capacity beyond the main plan limits: credits, reset passes or an unused sibling model pool.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reserve {
    /// Canonical Spanish label, translated on display via [`reserve_title`].
    pub label: String,
    /// Short detail such as `"$12"`, `"2"`, `"100 % libre"`, `"activo"` or `"ilimitados"`.
    pub detail: String,
    /// True for explicit extra credits or reset passes; false for a sibling model pool.
    pub extra: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub name: String,
    pub quotas: Vec<Quota>,
    pub read: f64,
    /// When the weekly quota of this plan was last read, so we keep it cached while iterating 5-hour windows.
    pub week_read: f64,
    /// Extra credits, reset passes or unused sibling pools reported by this provider.
    pub reserves: Vec<Reserve>,
}
impl Default for Plan { fn default() -> Self { Self { name: String::new(), quotas: vec![], read: now(), week_read: 0.0, reserves: vec![] } } }
impl Plan {
    fn whole(&self) -> impl Iterator<Item = &Quota> { self.quotas.iter().filter(|q| q.current() && !q.scoped) }
    /// The limit that stops everything soonest.
    pub fn tightest(&self) -> Option<&Quota> { self.whole().max_by(|a, b| a.used.total_cmp(&b.used)) }
    pub fn blocked(&self) -> Option<&Quota> { self.whole().filter(|q| q.used >= 100.0).max_by(|a, b| a.resets.unwrap_or(f64::MAX).total_cmp(&b.resets.unwrap_or(f64::MAX))) }
    /// Whether this plan already holds a valid, non-expired weekly quota.
    pub fn has_weekly(&self, at: f64) -> bool { self.quotas.iter().any(|q| !q.scoped && q.is_weekly() && q.current_at(at)) }
    /// Whether a 5-hour (short) quota passed its reset timestamp since it was read.
    pub fn short_reset_passed(&self, at: f64) -> bool {
        self.quotas.iter().any(|q| !q.scoped && q.is_short() && q.resets.is_some_and(|r| r <= at && (self.read < r || q.used > 0.0)))
    }
    /// Earliest upcoming renewal among whole-plan quotas.
    pub fn next_reset(&self, at: f64) -> Option<f64> {
        self.quotas.iter().filter(|q| !q.scoped).filter_map(|q| q.resets.filter(|&r| r > at)).reduce(f64::min)
    }
    /// Remaining headroom (0..100) across whole-plan quotas at `at`; expired quotas count as 0% used.
    pub fn available_percent(&self, at: f64) -> Option<f64> {
        let mut any = false;
        let mut max_used = 0.0_f64;
        for q in self.quotas.iter().filter(|q| !q.scoped) {
            any = true;
            if q.current_at(at) { max_used = max_used.max(q.used); }
        }
        any.then(|| (100.0 - max_used).clamp(0.0, 100.0))
    }
    fn some(mut self) -> Option<Self> {
        if self.quotas.is_empty() { return None }
        if self.week_read == 0.0 && self.quotas.iter().any(|q| !q.scoped && q.is_weekly()) { self.week_read = self.read; }
        Some(self)
    }
}

/// How urgently a client's limits should be fetched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefreshNeed {
    /// Both weekly and 5-hour limits are still fresh.
    Fresh,
    /// Weekly is cached and current; only the 5-hour window needs an update.
    Short,
    /// A 5-hour window just passed its reset time and should be confirmed.
    Reset,
    /// No cached plan yet, or the weekly quota is missing or expired.
    Initial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertKind { Limit, Reset, Reserve }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alert {
    pub kind: AlertKind,
    pub client: Client,
    pub text: String,
}

/// What Bruh has asked of one model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spent {
    pub client: Client, pub turns: i64, pub input: i64, pub cached: i64, pub output: i64,
    /// What the same would cost through the API, when the client says so.
    pub cost: f64,
}
impl std::ops::AddAssign for Spent {
    fn add_assign(&mut self, b: Self) { self.turns += b.turns; self.input += b.input; self.cached += b.cached; self.output += b.output; self.cost += b.cost }
}
pub type Bill = BTreeMap<String, Spent>;
fn add(bill: &mut Bill, model: String, spent: Spent) { bill.entry(model).and_modify(|s| *s += spent).or_insert(spent); }

impl Spent {
    pub fn tokens(&self) -> i64 { self.input + self.cached + self.output }
    /// The usage at the end of a Claude answer, helpers included.
    pub fn claude(event: &Value, main: Option<&str>) -> Bill {
        let mut found = Bill::new();
        let empty = Map::new();
        let rows = event["model_usage_since_last_result"].as_object().or(event["modelUsage"].as_object()).unwrap_or(&empty);
        for (name, value) in rows {
            let n = |key: &str| value[key].as_f64().unwrap_or(0.0) as i64;
            let spent = Self { input: n("inputTokens"), cached: n("cacheReadInputTokens") + n("cacheCreationInputTokens"), output: n("outputTokens"), cost: value["costUSD"].as_f64().unwrap_or(0.0), ..Self::default() };
            add(&mut found, rule!(r"\[.*\]$").replace(name, "").into_owned(), spent);
        }
        let lead = main.filter(|m| found.contains_key(*m)).map(String::from).or_else(|| found.iter().max_by_key(|f| f.1.output).map(|f| f.0.clone()));
        if let Some(lead) = lead.and_then(|l| found.get_mut(&l)) { lead.turns = 1 }
        found
    }
}

/// The levels of effort that some models carry in their name.
const LEVELS: [&str; 7] = ["low", "medium", "high", "xhigh", "max", "ultra", "persistent"];
/// The same model has one name, whatever the run called it: Gemini gives each effort a name of its own.
fn family(model: &str, spent: &Spent) -> String {
    match model.rsplit_once('-') { Some((family, level)) if spent.client == Client::Antigravity && LEVELS.contains(&level) => family.into(), _ => model.into() }
}

#[derive(Default)]
pub struct Usage {
    pub plans: HashMap<Client, Plan>,
    pub problems: HashMap<Client, String>,
    /// By day and by model.
    pub days: BTreeMap<String, Bill>,
    /// What the runs under way have used so far. It joins the day when each one ends.
    pub live: HashMap<String, Bill>,
    /// Real multi-agent token and USD analytics from `ccusage`, cached in `ccusage.json`.
    pub cc: crate::ccusage::Report,
    file: Option<PathBuf>,
    plans_file: Option<PathBuf>,
    cc_file: Option<PathBuf>,
    /// Last reset timestamp announced per `(client, quota name)`, to avoid duplicate alerts across clock + fetch.
    reset_announced: HashMap<(Client, String), f64>,
    /// Reserves already announced per client, so static credits do not repeat on every poll.
    reserve_announced: HashMap<Client, Vec<Reserve>>,
    /// Reset timestamp of the window for which we already suggested a reserve in another provider.
    fallback_announced: HashMap<Client, f64>,
}

/// The day of `seconds`, where the computer is.
pub fn day(seconds: f64) -> String { local(seconds).format("%Y-%m-%d").to_string() }
fn local(seconds: f64) -> DateTime<Local> { DateTime::from_timestamp(seconds as i64, 0).unwrap_or_default().with_timezone(&Local) }

impl Usage {
    // What Bruh spends

    pub fn keep(&mut self, file: impl Into<PathBuf>) {
        let file = file.into();
        if let Some(days) = std::fs::read(&file).ok().and_then(|d| serde_json::from_slice(&d).ok()) { self.days = days }
        let plans_file = file.with_file_name("limites.json");
        if let Some(plans) = std::fs::read(&plans_file).ok().and_then(|d| serde_json::from_slice::<HashMap<Client, Plan>>(&d).ok()) {
            for (client, plan) in &plans {
                if !plan.reserves.is_empty() { self.reserve_announced.insert(*client, plan.reserves.clone()); }
            }
            self.plans = plans;
        }
        let cc_file = file.with_file_name("ccusage.json");
        if let Some(cc) = std::fs::read(&cc_file).ok().and_then(|d| serde_json::from_slice::<crate::ccusage::Report>(&d).ok()) {
            self.cc = cc;
        }
        self.file = Some(file);
        self.plans_file = Some(plans_file);
        self.cc_file = Some(cc_file);
    }
    pub fn save_cc(&self) {
        if let (Some(file), Ok(data)) = (&self.cc_file, serde_json::to_vec(&self.cc)) { let _ = keep(file, &data); }
    }
    /// Rows for the bar popover: prefers real `ccusage` multi-agent data when available, falling back to local `uso.json`.
    pub fn bar_rows(&self, days: u64, limit: usize) -> Vec<(String, Spent, bool)> {
        if self.cc.has_data() {
            let mut rows = self.cc.bar_rows(days, &self.live, limit);
            if !rows.is_empty() {
                // ccusage does not know every client: what only Bruh counted is not lost.
                let known: Vec<Client> = rows.iter().map(|r| r.1.client).collect();
                rows.extend(self.rows(days, limit).into_iter().filter(|r| !known.contains(&r.1.client)));
                rows.truncate(limit);
                return rows;
            }
        }
        self.rows(days, limit)
    }
    fn save_plans(&self) {
        if let (Some(file), Ok(data)) = (&self.plans_file, serde_json::to_vec(&self.plans)) { let _ = keep(file, &data); }
    }
    pub fn note(&mut self, used: Bill) {
        if used.is_empty() { return }
        let today = self.days.entry(day(now())).or_default();
        for (model, spent) in used { add(today, model, spent) }
        let oldest = day(now() - 35.0 * 86_400.0);
        self.days.retain(|day, _| *day >= oldest);
        if let (Some(file), Ok(data)) = (&self.file, serde_json::to_vec(&self.days)) { let _ = keep(file, &data); }
    }
    pub fn working(&mut self, run: &str, used: Bill) { self.live.insert(run.into(), used); }
    pub fn ended(&mut self, run: &str) { self.live.remove(run); }
    /// The models to show: the ones at work now first, then the most used.
    pub fn rows(&self, days: u64, limit: usize) -> Vec<(String, Spent, bool)> {
        let now: Vec<_> = self.live.values().flatten().map(|(m, s)| family(m, s)).collect();
        let mut all: Vec<_> = self.total(days).into_iter().map(|(model, spent)| { let live = now.contains(&model); (model, spent, live) }).collect();
        all.sort_by_key(|row| !row.2);
        all.truncate(limit);
        all
    }
    pub fn total(&self, days: u64) -> Vec<(String, Spent)> {
        let first = Local::now().date_naive().checked_sub_days(chrono::Days::new(days.saturating_sub(1))).unwrap_or_default().format("%Y-%m-%d").to_string();
        let mut sum = Bill::new();
        for (model, spent) in self.days.iter().filter(|d| *d.0 >= first).flat_map(|d| d.1).chain(self.live.values().flatten()) { add(&mut sum, family(model, spent), *spent) }
        let mut all: Vec<_> = sum.into_iter().collect();
        all.sort_by(|a, b| (b.1.tokens(), b.1.turns).cmp(&(a.1.tokens(), a.1.turns)).then_with(|| a.0.cmp(&b.0)));
        all
    }

    // Limits

    /// When the week of the Claude plan renews. The credit of Duet does it at the same time.
    pub fn week(&self) -> Option<f64> { self.plans.get(&Client::Claude)?.quotas.iter().find(|q| q.name == "Semana" && q.current())?.resets }
    /// Whether it is time to read the limits of a client again.
    pub fn stale(&self, client: Client, age: f64) -> bool { self.plans.get(&client).is_none_or(|p| now() - p.read >= age) }
    /// Classifies how urgently a client needs refreshing: weekly once, then 5-hour windows as they age or reset.
    pub fn need(&self, client: Client, at: f64, short_age: f64, week_age: f64) -> RefreshNeed {
        let Some(plan) = self.plans.get(&client) else { return RefreshNeed::Initial };
        if !plan.has_weekly(at) || (plan.week_read > 0.0 && at - plan.week_read >= week_age) { return RefreshNeed::Initial }
        if plan.short_reset_passed(at) { return RefreshNeed::Reset }
        if at - plan.read >= short_age { return RefreshNeed::Short }
        RefreshNeed::Fresh
    }
    /// Seconds until the next useful wake: right after the earliest upcoming reset, or on the 5-hour polling cadence.
    pub fn next_wake(&self, at: f64, short_interval: f64, idle_interval: f64) -> f64 {
        let active = self.plans.values().any(|p| p.quotas.iter().any(|q| !q.scoped && q.is_short() && q.current_at(at) && q.used > 0.0));
        let base = if active { short_interval } else { idle_interval };
        let soonest = self.plans.values().filter_map(|p| p.next_reset(at)).reduce(f64::min);
        soonest.map_or(base, |r| (r - at + 15.0).min(base)).clamp(15.0, idle_interval)
    }
    /// Other reporting providers that still have meaningful capacity available (at least 25% free).
    pub fn reserves_elsewhere(&self, blocked: Client, at: f64) -> Vec<(Client, f64)> {
        let mut out: Vec<(Client, f64)> = Client::REPORTING.into_iter().filter(|&c| c != blocked)
            .filter_map(|c| self.plans.get(&c)?.available_percent(at).filter(|&left| left >= 25.0).map(|left| (c, left)))
            .collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        out
    }
    /// Updates only what an answer mentioned, without opening another process.
    pub fn merge(&mut self, news: Plan, client: Client) -> Vec<String> {
        self.merge_alerts(news, client, false).into_iter().map(|a| a.text).collect()
    }
    pub fn merge_alerts(&mut self, news: Plan, client: Client, extras: bool) -> Vec<Alert> {
        self.merge_alerts_at(news, client, extras, now())
    }
    pub fn merge_alerts_at(&mut self, news: Plan, client: Client, extras: bool, at: f64) -> Vec<Alert> {
        let Some(mut plan) = self.plans.get(&client).cloned() else { return self.take_alerts_at(Some(news), client, extras, at) };
        let had_weekly = news.quotas.iter().any(|q| !q.scoped && q.is_weekly());
        for quota in news.quotas {
            if let Some(old) = plan.quotas.iter_mut().find(|q| q.name == quota.name) { *old = quota } else { plan.quotas.push(quota) }
        }
        if !news.reserves.is_empty() { plan.reserves = news.reserves; }
        if !news.name.is_empty() { plan.name = news.name; }
        plan.read = at;
        if had_weekly { plan.week_read = at; }
        self.take_alerts_at(Some(plan), client, extras, at)
    }
    /// Keeps what a client said, and gives back what the user should hear. Only a limit seen crossing the line is news.
    pub fn take(&mut self, plan: Option<Plan>, client: Client) -> Vec<String> {
        self.take_alerts(plan, client, false).into_iter().map(|a| a.text).collect()
    }
    /// Keeps what a client said and returns structured alerts. When `extras` is true, also reports quota resets and available reserves.
    pub fn take_alerts(&mut self, plan: Option<Plan>, client: Client, extras: bool) -> Vec<Alert> {
        self.take_alerts_at(plan, client, extras, now())
    }
    pub fn take_alerts_at(&mut self, plan: Option<Plan>, client: Client, extras: bool, at: f64) -> Vec<Alert> {
        let Some(mut plan) = plan else { self.problems.insert(client, t!("No pude leer su límite. Revisa la sesión.").into()); return vec![] };
        self.problems.remove(&client);
        let before = self.plans.get(&client).cloned();
        // Preserve already-known current weekly quotas when a partial fetch only brings 5-hour windows.
        if let Some(old) = &before {
            if plan.name.is_empty() { plan.name = old.name.clone(); }
            let incoming_weekly = plan.quotas.iter().any(|q| !q.scoped && q.is_weekly());
            if !incoming_weekly {
                for q in old.quotas.iter().filter(|q| q.is_weekly() && q.current_at(at)) {
                    if !plan.quotas.iter().any(|n| n.name == q.name) { plan.quotas.push(q.clone()); }
                }
                plan.week_read = old.week_read;
            } else {
                plan.week_read = at;
            }
        } else if plan.quotas.iter().any(|q| !q.scoped && q.is_weekly()) {
            plan.week_read = at;
        }
        plan.read = at;
        self.plans.insert(client, plan.clone());
        self.save_plans();

        let brand = client.brand();
        let mut alerts = vec![];
        let mut tight_or_blocked = false;
        let mut tight_window: Option<f64> = None;

        for quota in plan.quotas.iter().filter(|q| q.current_at(at)) {
            let Some(old) = before.as_ref().and_then(|b| b.quotas.iter().find(|q| q.name == quota.name)) else { continue };
            let name = quota_title(&quota.name).to_lowercase();
            let shifted = old.resets.is_some_and(|then| (then - quota.resets.unwrap_or(then)).abs() >= 600.0);
            if !shifted {
                if old.used < 100.0 && quota.used >= 100.0 {
                    tight_or_blocked = true;
                    tight_window = quota.resets;
                    alerts.push(Alert { kind: AlertKind::Limit, client, text: tf!("{brand} agotó su límite de {name}{renews}.", brand = brand, name = name, renews = wording(quota.resets.unwrap_or(0.0), at).map(|r| tf!(". Se renueva {r}", r = r)).unwrap_or_default()) });
                } else if old.used < 80.0 && quota.used >= 80.0 {
                    tight_or_blocked = true;
                    tight_window = quota.resets;
                    alerts.push(Alert { kind: AlertKind::Limit, client, text: tf!("Ojo: llevas el {n} % del límite de {name} de {brand}.", n = quota.used as i64, name = name, brand = brand) });
                }
            }
            if extras && !quota.scoped && old.used >= 15.0 {
                let rolled = old.resets.is_some_and(|then| (at >= then || quota.resets.is_some_and(|next| next > then + 600.0)) && (quota.used <= 15.0 || old.used - quota.used >= 25.0 || (old.used >= 100.0 && quota.used < 100.0)));
                let dropped = old.used >= 80.0 && quota.used <= 15.0;
                if rolled || dropped {
                    let key = (client, quota.name.clone());
                    let stamp = old.resets.unwrap_or(at);
                    let seen = self.reset_announced.get(&key).is_some_and(|&prev| (prev - stamp).abs() < 600.0);
                    if !seen {
                        self.reset_announced.insert(key, stamp);
                        let text = if old.used >= 100.0 {
                            tf!("{brand} ya renovó su límite de {name}", brand = brand, name = name)
                        } else {
                            tf!("{brand} renovó su límite de {name}", brand = brand, name = name)
                        };
                        alerts.push(Alert { kind: AlertKind::Reset, client, text });
                    }
                }
            }
        }

        if extras {
            // 1. Newly available extra credits / reset passes reported by the provider itself.
            let extra_reserves: Vec<Reserve> = plan.reserves.iter().filter(|r| r.extra).cloned().collect();
            let prev_reserves = self.reserve_announced.get(&client).cloned().unwrap_or_default();
            let newly_extra: Vec<&Reserve> = extra_reserves.iter().filter(|r| !prev_reserves.contains(r)).collect();
            let tight_now = plan.quotas.iter().any(|q| !q.scoped && q.current_at(at) && q.used >= 75.0);
            if !newly_extra.is_empty() && (before.is_some() || tight_now) {
                let summary = newly_extra.iter().map(|r| reserve_title(r)).collect::<Vec<_>>().join(", ");
                alerts.push(Alert { kind: AlertKind::Reserve, client, text: tf!("{brand} tiene reserva disponible: {detail}.", brand = brand, detail = summary) });
            }
            if !plan.reserves.is_empty() { self.reserve_announced.insert(client, plan.reserves.clone()); }

            // 2. When a provider gets tight or hits 100%, tell which other providers (or sibling pools) have reserve available.
            let blocked_now = plan.quotas.iter().find(|q| !q.scoped && q.current_at(at) && q.used >= 100.0);
            if tight_or_blocked || blocked_now.is_some() {
                let stamp = tight_window.or_else(|| blocked_now.and_then(|q| q.resets)).unwrap_or(at);
                let already = self.fallback_announced.get(&client).is_some_and(|&prev| (prev - stamp).abs() < 600.0);
                if !already {
                    let mut options: Vec<String> = self.reserves_elsewhere(client, at).into_iter()
                        .map(|(other, left)| format!("{} ({} %)", other.brand(), left.round() as i64)).collect();
                    for sibling in plan.reserves.iter().filter(|r| !r.extra) {
                        options.push(format!("{} · {}", brand, reserve_title(sibling)));
                    }
                    if let Some(where_) = join_spanish(&options) {
                        self.fallback_announced.insert(client, stamp);
                        alerts.push(Alert { kind: AlertKind::Reserve, client, text: tf!("Tienes reserva disponible en {where_}.", where_ = where_) });
                    }
                }
            }
        }
        alerts
    }
    /// Detects resets that just happened according to known renewal timestamps, even before the next CLI poll finishes.
    pub fn check_resets(&mut self, at: f64) -> Vec<Alert> {
        let mut alerts = vec![];
        for (&client, plan) in &self.plans {
            for quota in plan.quotas.iter().filter(|q| !q.scoped && q.used >= 15.0) {
                let Some(reset) = quota.resets else { continue };
                // Only recent resets that happened after we last read the quota (within the last hour).
                if reset > at || at - reset > 3600.0 || plan.read >= reset { continue }
                let key = (client, quota.name.clone());
                if self.reset_announced.get(&key).is_some_and(|&prev| (prev - reset).abs() < 600.0) { continue }
                self.reset_announced.insert(key, reset);
                let (brand, name) = (client.brand(), quota_title(&quota.name).to_lowercase());
                let text = if quota.used >= 100.0 {
                    tf!("{brand} ya renovó su límite de {name}", brand = brand, name = name)
                } else {
                    tf!("{brand} renovó su límite de {name}", brand = brand, name = name)
                };
                alerts.push(Alert { kind: AlertKind::Reset, client, text });
            }
        }
        alerts
    }
}

const DAYS: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];
/// «a las 18:00», «mañana a las 9:00», «el lunes, 13:00» or «el 8 ene, 13:00».
pub fn renewal(date: Option<f64>) -> Option<String> { wording(date?, now()) }
fn wording(date: f64, now: f64) -> Option<String> {
    if date <= now { return None }
    let (when, today) = (local(date), local(now).date_naive());
    let time = when.format("%H:%M");
    Some(if when.date_naive() == today { tf!("a las {time}", time = time) }
        else if Some(when.date_naive()) == today.succ_opt() { tf!("mañana a las {time}", time = time) }
        else if date - now < 6.0 * 86_400.0 { tf!("el {day}, {time}", day = bruh_lang::weekday(when.weekday().num_days_from_monday() as usize), time = time) }
        else { tf!("el {date}, {time}", date = bruh_lang::day_month(when.day(), when.month0() + 1), time = time) })
}

/// A limit as it is kept («Semana · Opus»), in the language of now. The kept name stays in Spanish: it is saved and compared.
pub fn quota_title(name: &str) -> String {
    let part = |part: &str| -> String { match part {
        "5 horas" => t!("5 horas").into(),
        "Semana" => t!("Semana").into(),
        "Límite" => t!("Límite").into(),
        "Otros" => t!("Otros").into(),
        _ => match part.split_once(' ') {
            Some((n, "días")) => tf!("{n} días", n = n),
            Some((n, "horas")) => tf!("{n} horas", n = n),
            _ => part.to_string(),
        },
    } };
    name.split(" · ").map(part).collect::<Vec<_>>().join(" · ")
}

/// Translates a stored reserve label and detail into the current language.
pub fn reserve_title(reserve: &Reserve) -> String {
    let label = match reserve.label.as_str() {
        "Pases de reinicio" => t!("Pases de reinicio").to_string(),
        "Créditos extra" => t!("Créditos extra").to_string(),
        "Uso extra" => t!("Uso extra").to_string(),
        "Créditos promocionales" => t!("Créditos promocionales").to_string(),
        "Otros modelos" => t!("Otros modelos").to_string(),
        other => other.to_string(),
    };
    if reserve.detail.is_empty() { return label; }
    let detail = match reserve.detail.as_str() {
        "ilimitados" => t!("ilimitados").to_string(),
        "activo" => t!("activo").to_string(),
        "disponibles" => t!("disponibles").to_string(),
        other => match other.strip_suffix(" % libre") {
            Some(n) => tf!("{n} % libre", n = n),
            None => other.to_string(),
        },
    };
    format!("{label} ({detail})")
}

fn join_spanish(items: &[String]) -> Option<String> {
    match items {
        [] => None,
        [one] => Some(one.clone()),
        [init @ .., last] => Some(tf!("{head} y {tail}", head = init.join(", "), tail = last)),
    }
}

// What each client says

fn date(value: &Value) -> Option<f64> { DateTime::parse_from_rfc3339(value.as_str()?).ok().map(|d| d.timestamp() as f64) }

pub fn claude(body: &Value) -> Option<Plan> {
    let limits = body["rate_limits"].as_object()?;
    let mut plan = Plan { name: capital(body["subscription_type"].as_str().unwrap_or("")), ..Plan::default() };
    for item in limits.get("limits").and_then(Value::as_array).into_iter().flatten() {
        let Some(used) = item["percent"].as_f64() else { continue };
        let period = if item["group"] == "session" { "5 horas" } else { "Semana" };
        let model = item["scope"]["model"]["display_name"].as_str().map(|m| format!(" · {m}")).unwrap_or_default();
        plan.quotas.push(Quota { name: format!("{period}{model}"), used, resets: date(&item["resets_at"]), scoped: item["scope"].is_object() });
    }
    if plan.quotas.is_empty() {
        for (key, name) in [("five_hour", "5 horas"), ("seven_day", "Semana")] {
            if let Some(item) = limits.get(key) && let Some(used) = item["utilization"].as_f64() { plan.quotas.push(Quota { name: name.into(), used, resets: date(&item["resets_at"]), scoped: false }) }
        }
    }
    if let Some(extra) = limits.get("extra_usage").and_then(Value::as_object)
        && extra.get("is_enabled").and_then(Value::as_bool) == Some(true)
        && extra.get("spend_limit_reached").and_then(Value::as_bool) != Some(true) {
        let detail = extra.get("utilization").and_then(Value::as_f64)
            .map(|u| format!("{} % libre", (100.0 - u).clamp(0.0, 100.0).round() as i64))
            .unwrap_or_else(|| "activo".into());
        plan.reserves.push(Reserve { label: "Uso extra".into(), detail, extra: true });
    } else if let Some(spend) = limits.get("spend").and_then(Value::as_object)
        && spend.get("enabled").and_then(Value::as_bool) == Some(true) {
        plan.reserves.push(Reserve { label: "Uso extra".into(), detail: "activo".into(), extra: true });
    }
    if let Some(promo) = limits.get("promo_credits")
        && (promo.is_object() || promo.as_f64().is_some_and(|n| n > 0.0)) {
        plan.reserves.push(Reserve { label: "Créditos promocionales".into(), detail: "disponibles".into(), extra: true });
    }
    plan.some()
}
pub fn codex(result: &Value) -> Option<Plan> {
    let main = &result["rateLimits"];
    // The map is read in the order of its keys.
    let groups: Vec<&Value> = match result["rateLimitsByLimitId"].as_object() { Some(map) => map.iter().collect::<BTreeMap<_, _>>().into_values().collect(), None => Some(main).filter(|m| m.is_object()).into_iter().collect() };
    let first = if main.is_object() { main } else { groups.first()? };
    let mut plan = Plan { name: capital(first["planType"].as_str().unwrap_or("")), ..Plan::default() };
    for group in groups {
        let own = group["limitId"].as_str() == main["limitId"].as_str();
        for key in ["primary", "secondary"] {
            let item = &group[key];
            let Some(used) = item["usedPercent"].as_f64() else { continue };
            let minutes = item["windowDurationMins"].as_i64().unwrap_or(0);
            let period = match minutes { 10_080 => "Semana".into(), 2880.. => format!("{} días", minutes / 1440), 60.. => format!("{} horas", minutes / 60), _ => "Límite".into() };
            let name = if own { period } else { format!("{period} · {}", group["limitName"].as_str().or(group["limitId"].as_str()).unwrap_or("otro")) };
            plan.quotas.push(Quota { name, used, resets: item["resetsAt"].as_f64(), scoped: !own });
        }
    }
    if let Some(count) = result["rateLimitResetCredits"]["availableCount"].as_u64().filter(|&n| n > 0) {
        plan.reserves.push(Reserve { label: "Pases de reinicio".into(), detail: count.to_string(), extra: true });
    }
    if let Some(credits) = first["credits"].as_object() {
        if credits.get("unlimited").and_then(Value::as_bool) == Some(true) {
            plan.reserves.push(Reserve { label: "Créditos extra".into(), detail: "ilimitados".into(), extra: true });
        } else if credits.get("hasCredits").and_then(Value::as_bool) == Some(true) {
            let bal = credits.get("balance").and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse::<f64>().ok())).unwrap_or(0.0);
            let detail = if bal > 0.0 { format!("${}", bal.round() as i64) } else { "disponibles".into() };
            plan.reserves.push(Reserve { label: "Créditos extra".into(), detail, extra: true });
        }
    }
    plan.some()
}
/// `agy usage --json`. It counts what is left. The group of other brands is named, and only once it has been used.
pub fn antigravity(body: &Value) -> Option<Plan> {
    let mut plan = Plan::default();
    let mut other_left: Option<f64> = None;
    for group in body["command"]["data"]["groups"].as_array().into_iter().flatten() {
        let own = group["name"].as_str().unwrap_or("").starts_with("Gemini");
        let mut buckets: Vec<_> = group["buckets"].as_array().into_iter().flatten().collect();
        buckets.sort_by_key(|b| b["window"] != "5h");
        for item in buckets {
            let Some(left) = item["remaining_fraction"].as_f64() else { continue };
            if !own { other_left = Some(other_left.map_or(left, |m| m.min(left))); }
            let used = ((1.0 - left) * 100.0).clamp(0.0, 100.0);
            if !own && used <= 0.0 { continue }
            let period = match item["window"].as_str() { Some("5h") => "5 horas", Some("weekly") => "Semana", _ => "Límite" };
            plan.quotas.push(Quota { name: format!("{period}{}", if own { "" } else { " · Otros" }), used, resets: date(&item["reset_time"]), scoped: !own });
        }
    }
    if let Some(left) = other_left.filter(|&l| l >= 0.25) {
        plan.reserves.push(Reserve { label: "Otros modelos".into(), detail: format!("{} % libre", (left * 100.0).round() as i64), extra: false });
    }
    plan.some()
}
/// The limits that come with each Claude answer.
pub fn windows(event: &Value) -> Option<Plan> {
    let all = &event["rate_limit_info"]["unifiedWindows"];
    let quotas = [("five_hour", "5 horas"), ("seven_day", "Semana")].into_iter().filter_map(|(key, name)| {
        Some(Quota { name: name.into(), used: (all[key]["utilization"].as_f64()? * 100.0).round(), resets: all[key]["resetsAt"].as_f64(), scoped: false })
    }).collect();
    Plan { quotas, ..Plan::default() }.some()
}

/// Asks the client itself, whose program is at `program`. No model runs, so it costs nothing. It takes seconds.
/// `path` is where its own programs are, and `learn` gets the models Claude says it has.
pub fn fetch(client: Client, program: &Path, path: &str, learn: impl Fn(&[Value])) -> Option<Plan> {
    if !Client::REPORTING.contains(&client) { return None }
    struct Place(PathBuf);
    impl Drop for Place { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    // An empty folder: nothing of a project is read.
    let place = Place(std::env::temp_dir().join(uuid::Uuid::new_v4().to_string()));
    std::fs::create_dir(&place.0).ok()?;
    let arguments: &[&str] = match client {
        Client::Antigravity => &["usage", "--json"],
        Client::Codex => &["app-server", "--listen", "stdio://"],
        _ => &["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--tools", "", "--strict-mcp-config", "--setting-sources", "", "--disable-slash-commands"],
    };
    let mut command = Command::new(program);
    command.args(arguments).current_dir(&place.0).env_clear().stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).env("PATH", path).env("NO_COLOR", "1");
    for name in ["HOME", "USER", "USERPROFILE", "USERNAME", "APPDATA", "LOCALAPPDATA", "SystemRoot", "SystemDrive", "ComSpec", "TEMP", "TMP", "PATHEXT"] { if let Some(value) = std::env::var_os(name) { command.env(name, value); } }
    // The quota is of the account that answers now.
    match client { Client::Claude => bruh_core::people::wear(bruh_core::model::Client::Claude, &mut command), Client::Codex => bruh_core::people::wear(bruh_core::model::Client::Codex, &mut command), _ => {} }
    let mut child = hidden(&mut command).spawn().ok()?;
    let (mut input, output) = (child.stdin.take(), child.stdout.take()?);
    let _leash = Leash::new(child, 25.0);
    if client == Client::Antigravity {
        drop(input.take());
        return serde_json::from_reader(output).ok().and_then(|v| antigravity(&v));
    }
    let mut send = |object: Value| { if let Some(input) = &mut input { let _ = input.write_all(format!("{object}\n").as_bytes()).and_then(|_| input.flush()); } };
    if client == Client::Codex { send(json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "bruh", "version": "6.0"}, "capabilities": {"experimentalApi": true}}})) } else {
        send(json!({"type": "control_request", "request_id": "start", "request": {"subtype": "initialize"}}));
        // Without that word it reads every conversation ever kept to tell habits nobody shows: half a minute of the processor.
        send(json!({"type": "control_request", "request_id": "usage", "request": {"subtype": "get_usage", "skip_behaviors": true}}));
    }
    for row in BufReader::new(output).lines() {
        let Ok(event) = serde_json::from_str::<Value>(&row.ok()?) else { continue };
        if client == Client::Codex {
            if event["id"] == 1 { send(json!({"method": "initialized"})); send(json!({"id": 2, "method": "account/rateLimits/read"})) }
            if event["id"] == 2 { return codex(&event["result"]) }
        } else if event["type"] == "control_response" {
            let reply = &event["response"];
            if reply["request_id"] == "start" { learn(reply["response"]["models"].as_array().map_or(&[], Vec::as_slice)) }
            if reply["request_id"] == "usage" { return claude(&reply["response"]) }
        }
    }
    None
}

// How it is told

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone { Green, Orange, Red }
pub fn tone(used: f64) -> Tone { if used >= 90.0 { Tone::Red } else if used >= 75.0 { Tone::Orange } else { Tone::Green } }
/// His face beside the limit, by the names of his moods.
pub fn mood(used: Option<f64>, busy: bool) -> &'static str {
    match used { _ if busy => "thinking", None => "calm", Some(100.0..) => "deflated", Some(85.0..) => "unsure", _ => "warm" }
}
/// How full the bar of each model is. It grows with every message up to a busy day, and from there the most used one is the measure.
/// The root keeps a small model visible beside a big one. An answer without a count is taken as a usual one.
pub fn fill(rows: &[Spent], days: u64) -> Vec<f64> {
    let amounts: Vec<f64> = rows.iter().map(|s| if s.tokens() > 0 { s.tokens() } else { s.turns * 20_000 } as f64).collect();
    let full = amounts.iter().fold(if days > 1 { 4_000_000.0 } else { 1_000_000.0 }, |a: f64, b| a.max(*b));
    amounts.iter().map(|a| (a / full).sqrt().min(1.0)).collect()
}
pub fn short(n: i64) -> String { if n < 1000 { n.to_string() } else if n < 1_000_000 { tf!("{n} mil", n = n / 1000) } else { format!("{:.1} M", n as f64 / 1e6).replace('.', if bruh_lang::now() == bruh_lang::Lang::Es { "," } else { "." }) } }
pub fn title(model: &str) -> String {
    let Some(rest) = model.strip_prefix("claude-") else { return model.replace("gpt-", "GPT-") };
    let (version, name): (Vec<_>, Vec<_>) = rest.split('-').filter(|p| !p.is_empty() && p.len() < 8).partition(|p| p.parse::<i64>().is_ok());
    ["Claude".into(), name.iter().map(|n| capital(n)).collect::<Vec<_>>().join(" "), version.join(".")].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The weekly credit Anthropic gives for Claude Duet. It only pays for the work done inside Duet, and no client
/// reports it: it is read from the usage page of claude.ai when the user asks, or written down by hand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DuetCredit {
    pub used: f64, pub total: f64, pub read: f64,
    /// It renews with the week of the plan. From then on the amount says nothing.
    pub resets: Option<f64>,
}
/// Why the page gave no credit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread { /// Bruh may not read other windows.
    Grant, /// No session, no connection, or the line was not in sight.
    Lost }
impl DuetCredit {
    /// The offer lasts until the 8th of January of 2027, 23:59 in California.
    pub const ENDS: f64 = 1_799_481_540.0;
    pub const PAGE: &str = "https://claude.ai/settings/usage";
    /// Shown while the offer lasts, unless it was hidden.
    pub fn shown(now: f64, prefs: &Prefs) -> bool { now < Self::ENDS && prefs.on("duetCreditShown", true) }
    pub fn current(&self, now: f64) -> bool { now < self.resets.unwrap_or(self.read + 7.0 * 86_400.0) }
    pub fn percent(&self) -> f64 { if self.total > 0.0 { (self.used / self.total * 100.0).clamp(0.0, 100.0) } else { 0.0 } }
    /// «USD 81.52 / USD 500 usados», as the page writes it, or only «81,52».
    pub fn parse(text: &str, total: f64) -> Option<(f64, f64)> {
        let number = |text: &str| text.replace(',', ".").parse::<f64>().ok();
        if let Some(pair) = rule!(r"(\d+(?:[.,]\d{1,2})?)\s*(?:/|de|of)\s*(?:USD|US\$|\$)?\s*(\d+(?:[.,]\d{1,2})?)").captures(text)
            && let (Some(used), Some(all)) = (number(&pair[1]), number(&pair[2])) && all > 0.0 { return Some((used, all)) }
        // Any other text with several numbers may be a date or a time.
        let mut numbers = rule!(r"\d+(?:[.,]\d{1,2})?").find_iter(text);
        let only = numbers.next()?;
        if numbers.next().is_some() { None } else { number(only.as_str()).map(|n| (n, total)) }
    }
    /// Writes down what the user copied. `week` is `Usage::week`. Nothing when the text has no amount in it.
    pub fn note(text: &str, week: Option<f64>, prefs: &Prefs) -> Option<Self> {
        Some(Self::take(Self::parse(text, Self::load(prefs).map_or(500.0, |c| c.total))?, week, prefs))
    }
    /// The credit in the words of the whole usage page: the first amount in dollars after the name of Duet, and close to it.
    /// The page has other amounts, and a conversation in its sidebar may be called Duet too.
    pub fn on_page(text: &str) -> Option<(f64, f64)> {
        let found = rule!(r"(?is)duet.{0,160}?(?:(?:USD|US\$|\$)\s*(\d+(?:[.,]\d{1,2})?)|(\d+(?:[.,]\d{1,2})?)\s*(?:USD|US\$|\$))\s*(?:/|de|of)\s*(?:USD|US\$|\$)?\s*(\d+(?:[.,]\d{1,2})?)").captures(text)?;
        let number = |i: usize| found.get(i).and_then(|n| n.as_str().replace(',', ".").parse::<f64>().ok());
        Some((number(1).or_else(|| number(2))?, number(3).filter(|all| *all > 0.0)?))
    }
    /// Opens the usage page in the user's own browser, with their session, and waits for the line of the credit. Nothing else of the
    /// page is kept. Whoever was in front comes back when it was found; otherwise the page stays, to sign in or to look at it.
    pub fn look(os: &dyn bruh_hands::Platform) -> Result<(f64, f64), Unread> {
        use bruh_hands::Grant;
        if !Grant::ALL.into_iter().any(|g| os.has(g)) { return Err(Unread::Grant) }
        let before = os.front().filter(|app| !os.browser(&app.id));
        if !os.visit(Self::PAGE, os.standard().as_ref()) { return Err(Unread::Lost) }
        let end = std::time::Instant::now() + std::time::Duration::from_secs(25);
        // The tab that was there before is still in sight for a moment, maybe with an old amount.
        std::thread::sleep(std::time::Duration::from_millis(1500));
        while std::time::Instant::now() < end {
            if let Some(app) = os.front().filter(|app| os.browser(&app.id)) {
                os.wake(&app);
                if let Some(found) = Self::on_page(&bruh_hands::page_text(os, &app, 20_000)) {
                    os.rest();
                    if let Some(app) = before { os.raise(&app) }
                    return Ok(found);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(900));
        }
        os.rest();
        Err(Unread::Lost)
    }
    /// Keeps what the page said.
    pub fn take((used, total): (f64, f64), week: Option<f64>, prefs: &Prefs) -> Self {
        let credit = Self { used, total, read: now(), resets: week };
        prefs.set("duetCredit", &credit);
        credit
    }
    pub fn load(prefs: &Prefs) -> Option<Self> { prefs.get("duetCredit") }
    pub fn money(amount: f64) -> String { format!("${}", amount.round() as i64) }
}

/// «lunes, 15 de diciembre, 9:30», for the things of every day.
pub(crate) fn when(day: NaiveDate, time: Option<chrono::NaiveTime>) -> String {
    const LONG: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
    let text = format!("{}, {} de {}", DAYS[day.weekday().num_days_from_monday() as usize], day.day(), LONG[day.month0() as usize]);
    match time { Some(time) => format!("{text}, {}", time.format("%-H:%M")), None => text }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn names(plan: &Plan) -> Vec<&str> { plan.quotas.iter().map(|q| q.name.as_str()).collect() }
    fn bill(rows: &[(&str, Spent)]) -> Bill { rows.iter().map(|(n, s)| (n.to_string(), *s)).collect() }

    #[test]
    fn what_each_client_says() {
        let soon = (now() + 3600.0).floor();
        let text = DateTime::from_timestamp(soon as i64, 0).unwrap().format("%FT%T.791621+00:00").to_string();
        let limit = |group: &str, percent: i32, model: Option<&str>| json!({"group": group, "percent": percent, "resets_at": text, "scope": model.map(|m| json!({"model": {"display_name": m}}))});
        let max = claude(&json!({"subscription_type": "max", "rate_limits": {"limits": [limit("session", 16, None), limit("weekly", 9, None), limit("weekly", 100, Some("Fable"))]}})).unwrap();
        assert_eq!((max.name.as_str(), names(&max), max.tightest().unwrap().used, max.blocked(), max.quotas[0].resets), ("Max", vec!["5 horas", "Semana", "Semana · Fable"], 16.0, None, Some(soon)));
        assert!(claude(&json!({"rate_limits": null})).is_none());
        let main = json!({"limitId": "codex", "planType": "plus", "primary": {"usedPercent": 100, "windowDurationMins": 10080, "resetsAt": soon}, "secondary": null});
        let plus = codex(&json!({"rateLimits": main, "rateLimitsByLimitId": {"spark": {"limitId": "spark", "limitName": "Spark", "primary": {"usedPercent": 3, "windowDurationMins": 300}}, "codex": main}})).unwrap();
        assert_eq!((plus.name.as_str(), names(&plus), plus.blocked().unwrap().name.as_str()), ("Plus", vec!["Semana", "5 horas · Spark"], "Semana"));
        let bucket = |window: &str, left: f64| json!({"window": window, "remaining_fraction": left, "reset_time": "2099-12-19T22:09:32Z"});
        let google = antigravity(&json!({"command": {"data": {"groups": [{"name": "Gemini Models", "buckets": [bucket("weekly", 0.25), bucket("5h", 1.0)]}, {"name": "Claude and GPT models", "buckets": [bucket("weekly", 0.0), bucket("5h", 1.0)]}]}}})).unwrap();
        assert_eq!((names(&google), google.tightest().unwrap().used, google.blocked()), (vec!["5 horas", "Semana", "Semana · Otros"], 75.0, None));
        assert!(antigravity(&json!({})).is_none() && windows(&json!({})).is_none());
        assert!(Plan { quotas: vec![Quota { name: "x".into(), used: 100.0, resets: Some(now() - 5.0), scoped: false }], ..Plan::default() }.blocked().is_none());

        let news = windows(&json!({"rate_limit_info": {"unifiedWindows": {"five_hour": {"utilization": 0.16, "resetsAt": soon}, "seven_day": {"utilization": 0.09}}}})).unwrap();
        let mut mixed = Usage::default();
        mixed.take(Some(max), Client::Claude);
        mixed.merge(news, Client::Claude);
        assert_eq!(mixed.plans[&Client::Claude].quotas.iter().map(|q| q.used).collect::<Vec<_>>(), [16.0, 9.0, 100.0]);
        assert_eq!(mixed.plans[&Client::Claude].name, "Max");
    }
    #[test]
    fn only_crossing_the_line_is_news() {
        let (mut usage, soon) = (Usage::default(), now() + 3600.0);
        let said: Vec<String> = [70.0, 79.0, 81.0, 85.0, 100.0, 100.0].iter()
            .flat_map(|used| usage.take(Some(Plan { quotas: vec![Quota { name: "Semana".into(), used: *used, resets: Some(soon), scoped: false }], ..Plan::default() }), Client::Claude)).collect();
        assert!(said.len() == 2 && said[0] == "Ojo: llevas el 81 % del límite de semana de Claude." && said[1].starts_with("Claude agotó su límite de semana. Se renueva "), "{said:?}");
        usage.take(None, Client::Claude);
        assert!(usage.problems[&Client::Claude].contains("Revisa la sesión") && !usage.stale(Client::Claude, 60.0) && usage.stale(Client::Codex, 60.0));
    }
    #[test]
    fn what_was_spent() {
        let spent = Spent::claude(&json!({"modelUsage": {"claude-opus-5-5[1m]": {"inputTokens": 5, "outputTokens": 40, "cacheReadInputTokens": 100, "cacheCreationInputTokens": 20, "costUSD": 0.5}, "claude-haiku-5-5": {"inputTokens": 1, "outputTokens": 2}}}), Some("claude-opus-5-5"));
        assert_eq!(spent["claude-opus-5-5"], Spent { turns: 1, input: 5, cached: 120, output: 40, cost: 0.5, ..Spent::default() });
        assert_eq!(spent["claude-haiku-5-5"].turns, 0);
        let place = crate::prefs::place();
        let mut usage = Usage::default();
        usage.keep(place.join("uso.json"));
        usage.note(spent.clone());
        usage.note(spent);
        let mut again = Usage::default();
        again.keep(place.join("uso.json"));
        std::fs::remove_dir_all(place).unwrap();
        let total = again.total(1);
        assert_eq!((total[0].0.as_str(), total[1].0.as_str(), total[0].1.turns, total[0].1.tokens()), ("claude-opus-5-5", "claude-haiku-5-5", 2, 330));

        // The two efforts of a Gemini model are one row, and its bar grows with each answer, counted or not.
        let google = |turns, input| Spent { client: Client::Antigravity, turns, input, ..Spent::default() };
        let mut both = Usage::default();
        both.note(bill(&[("gemini-4-neon-low", google(7, 0)), ("gemini-4-neon-high", google(2, 900))]));
        assert_eq!(both.total(1), [("gemini-4-neon".to_string(), google(9, 900))]);
        let bar = |input, turns| fill(&[Spent { turns, input, ..Spent::default() }], 1)[0];
        assert!(bar(0, 0) == 0.0 && bar(0, 1) > 0.1 && bar(0, 7) > bar(0, 1) && bar(40_000, 1) > bar(18_000, 1) && bar(18_000, 1) > 0.1 && bar(3_000_000, 1) == 1.0 && fill(&[], 1).is_empty());

        // A model at work shows at once and first, even over five busier ones, and joins the day only when it ends.
        let mut busy = Usage::default();
        busy.note((1..=6).map(|i| (format!("gpt-{i}"), Spent { client: Client::Codex, turns: 1, input: i * 1000, ..Spent::default() })).collect());
        busy.working("a", bill(&[("claude-opus-5-5", Spent { turns: 1, ..Spent::default() })]));
        let rows = busy.rows(1, 5);
        assert!(rows.len() == 5 && rows[0].0 == "claude-opus-5-5" && rows[0].2 && rows[1].0 == "gpt-6");
        busy.working("a", bill(&[("claude-opus-5-5", Spent { turns: 1, input: 50, ..Spent::default() })]));
        assert!(busy.rows(7, 5)[0].1.tokens() == 50 && busy.days.values().all(|d| !d.contains_key("claude-opus-5-5")));
        busy.ended("a");
        assert!(busy.rows(1, 5).iter().all(|r| !r.2) && busy.rows(1, 5)[0].0 == "gpt-6");
    }
    #[test]
    fn in_words() {
        assert_eq!([title("claude-haiku-5-5"), title("gpt-6.2-sol"), title("claude-opus-4-1-20250805")], ["Claude Haiku 5.5", "GPT-6.2-sol", "Claude Opus 4.1"]);
        assert_eq!([short(999), short(18_400), short(2_340_000)], ["999", "18 mil", "2,3 M"]);
        assert_eq!([mood(None, true), mood(None, false), mood(Some(40.0), false), mood(Some(85.0), false), mood(Some(100.0), false)], ["thinking", "calm", "warm", "unsure", "deflated"]);
        let at = |day: u32, hour: u32| NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(hour, 0, 0).unwrap().and_local_timezone(Local).unwrap().timestamp() as f64;
        assert_eq!([wording(at(22, 18), at(22, 9)), wording(at(23, 9), at(22, 9)), wording(at(27, 13), at(22, 9)), wording(at(31, 13), at(22, 9)), wording(at(1, 1), at(22, 9))].map(Option::unwrap_or_default),
            ["a las 18:00", "mañana a las 09:00", "el domingo, 13:00", "el 31 dic, 13:00", ""]);
        assert_eq!(when(NaiveDate::from_ymd_opt(2026, 12, 15).unwrap(), chrono::NaiveTime::from_hms_opt(9, 30, 0)), "martes, 15 de diciembre, 9:30");
    }
    #[test]
    fn the_credit_of_duet() {
        // As claude.ai writes it, in Spanish and in English, and as anyone would type it.
        for (text, used) in [("USD 81.52 / USD 500 usados", 81.52), ("$81.52 / $500 used", 81.52), ("81,52 de 500", 81.52), ("81,52", 81.52), ("$ 120", 120.0), ("Crédito de Claude Duet\nSe restablece el dom, 1:00 a.m.\nUSD 0 / USD 500 usados", 0.0)] {
            assert_eq!(DuetCredit::parse(text, 500.0), Some((used, 500.0)), "{text}");
        }
        for text in ["", "nada", "Se restablece el dom, 1:00 a.m.", "12 / 0"] { assert_eq!(DuetCredit::parse(text, 500.0), None, "{text}") }
        assert!(DuetCredit::parse("40", 250.0) == Some((40.0, 250.0)) && DuetCredit::money(81.52) == "$82");
        let (now, renewal, prefs) = (1_797_886_000.0, 1_798_351_200.0, Prefs::memory());
        let page = "Duet para el curso\nTu Uso Max\nSesión actual\nSe restablece a las 4:50 a.m.\nAhora: día 6 de 7\nRinde el doble\nCrédito de Claude Duet ›\nSe restablece el dom, 1:00 a.m.\nUSD 222.67 / USD 500 usados\nRestablecimientos de límite";
        assert_eq!(DuetCredit::on_page(page), Some((222.67, 500.0)));
        for text in ["Claude Duet credit Resets Sun 1:00 AM $222.67 / $500 used", "Claude Duet\n222,67 $ / 500 $"] { assert_eq!(DuetCredit::on_page(text), Some((222.67, 500.0)), "{text}") }
        let far = format!("Duet\n{}\n$3 / $20", "otra cosa ".repeat(30));
        for text in ["", "Extra usage $3 / $20", "Claude Duet\nAhora: día 6 de 7", &far] { assert_eq!(DuetCredit::on_page(text), None, "{text}") }

        let credit = |used, resets| DuetCredit { used, total: 500.0, read: now, resets };
        assert!((credit(81.52, None).percent() - 16.304).abs() < 1e-3 && credit(900.0, None).percent() == 100.0);
        assert!(credit(1.0, Some(renewal)).current(now) && !credit(1.0, Some(renewal)).current(renewal));
        // Without a renewal it is good for a week.
        assert!(credit(1.0, None).current(now + 6.0 * 86_400.0) && !credit(1.0, None).current(now + 7.0 * 86_400.0));
        assert!(DuetCredit::note("mañana", None, &prefs).is_none() && DuetCredit::load(&prefs).is_none());
        let noted = DuetCredit::note("USD 81.52 / USD 500 usados", Some(renewal), &prefs);
        assert!(noted.is_some() && DuetCredit::load(&prefs) == noted && noted.unwrap().resets == Some(renewal));
        assert!(DuetCredit::shown(now, &prefs) && !DuetCredit::shown(DuetCredit::ENDS, &prefs));
        prefs.set("duetCreditShown", false);
        assert!(!DuetCredit::shown(now, &prefs));
    }
    /// A made up client that answers like Claude.
    #[test]
    #[cfg(unix)]
    fn asked_without_a_model() {
        use std::os::unix::fs::PermissionsExt;
        let place = crate::prefs::place();
        std::fs::create_dir_all(&place).unwrap();
        let program = place.join("claude");
        std::fs::write(&program, "#!/bin/sh\nread a\necho '{\"type\":\"control_response\",\"response\":{\"request_id\":\"start\",\"response\":{\"models\":[{\"value\":\"opus\"}]}}}'\nread b\ncase \"$b\" in *skip_behaviors*) ;; *) exit;; esac\necho '{\"type\":\"control_response\",\"response\":{\"request_id\":\"usage\",\"response\":{\"rate_limits\":{\"five_hour\":{\"utilization\":12}}}}}'\nsleep 20\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
        let learned = std::cell::Cell::new(0);
        let plan = fetch(Client::Claude, &program, "/usr/bin:/bin", |models| learned.set(models.len())).unwrap();
        assert_eq!((names(&plan), plan.quotas[0].used, learned.get()), (vec!["5 horas"], 12.0, 1));
        assert!(fetch(Client::Grok, &program, "", |_| {}).is_none() && fetch(Client::Claude, &place.join("nada"), "", |_| {}).is_none());
        std::fs::remove_dir_all(place).unwrap();
    }
    #[test]
    fn cached_weekly_and_five_hour_refresh() {
        let place = crate::prefs::place();
        let t0 = 1_800_000_000.0;
        let five_h = t0 + 3600.0;
        let week = t0 + 3.0 * 86_400.0;
        let mut usage = Usage::default();
        usage.keep(place.join("uso.json"));
        assert_eq!(usage.need(Client::Claude, t0, 180.0, 21_600.0), RefreshNeed::Initial);

        let full = Plan {
            name: "Max".into(),
            quotas: vec![
                Quota { name: "5 horas".into(), used: 35.0, resets: Some(five_h), scoped: false },
                Quota { name: "Semana".into(), used: 60.0, resets: Some(week), scoped: false },
            ],
            ..Plan::default()
        };
        usage.take_alerts_at(Some(full), Client::Claude, true, t0);
        // Reloaded from disk immediately has weekly + 5h without waiting for a fetch.
        let mut reloaded = Usage::default();
        reloaded.keep(place.join("uso.json"));
        std::fs::remove_dir_all(place).unwrap();
        assert!(reloaded.plans[&Client::Claude].has_weekly(t0 + 10.0));
        assert_eq!(reloaded.need(Client::Claude, t0 + 60.0, 180.0, 21_600.0), RefreshNeed::Fresh);
        assert_eq!(reloaded.need(Client::Claude, t0 + 240.0, 180.0, 21_600.0), RefreshNeed::Short);
        // Once the 5h window passes its reset timestamp, priority jumps to Reset even while week stays valid.
        assert_eq!(reloaded.need(Client::Claude, five_h + 5.0, 180.0, 21_600.0), RefreshNeed::Reset);
        // Partial 5h update preserves the cached weekly quota.
        let only_5h = Plan {
            quotas: vec![Quota { name: "5 horas".into(), used: 5.0, resets: Some(five_h + 18_000.0), scoped: false }],
            ..Plan::default()
        };
        reloaded.take_alerts_at(Some(only_5h), Client::Claude, false, five_h + 10.0);
        assert_eq!(reloaded.plans[&Client::Claude].quotas.len(), 2);
        assert_eq!(reloaded.plans[&Client::Claude].name, "Max");
        assert!(reloaded.plans[&Client::Claude].has_weekly(five_h + 10.0));
        // Next wake aims right after the upcoming reset when sooner than the polling interval.
        assert!((reloaded.next_wake(t0, 900.0, 3600.0) - 900.0).abs() < 1.0);
        assert!((reloaded.next_wake(five_h - 120.0, 900.0, 3600.0) - 900.0).abs() < 1.0);
        assert!((reloaded.next_wake(five_h + 18_000.0 - 200.0, 900.0, 3600.0) - 215.0).abs() < 1.0);
    }
    #[test]
    fn reset_and_reserve_alerts() {
        let t0 = 1_800_000_000.0;
        let r5 = t0 + 1800.0;
        let rw = t0 + 4.0 * 86_400.0;
        let mut usage = Usage::default();
        // Seed Codex with plenty of free capacity and Antigravity with unused sibling pool.
        usage.take_alerts_at(Some(Plan {
            name: "Plus".into(),
            quotas: vec![
                Quota { name: "5 horas".into(), used: 10.0, resets: Some(r5 + 3600.0), scoped: false },
                Quota { name: "Semana".into(), used: 20.0, resets: Some(rw), scoped: false },
            ],
            ..Plan::default()
        }), Client::Codex, true, t0);
        // Claude starts at 60%, then crosses 100% -> triggers limit + reserve suggestion in ChatGPT.
        usage.take_alerts_at(Some(Plan {
            name: "Max".into(),
            quotas: vec![
                Quota { name: "5 horas".into(), used: 60.0, resets: Some(r5), scoped: false },
                Quota { name: "Semana".into(), used: 40.0, resets: Some(rw), scoped: false },
            ],
            ..Plan::default()
        }), Client::Claude, true, t0);
        let hit = usage.take_alerts_at(Some(Plan {
            name: "Max".into(),
            quotas: vec![
                Quota { name: "5 horas".into(), used: 100.0, resets: Some(r5), scoped: false },
                Quota { name: "Semana".into(), used: 45.0, resets: Some(rw), scoped: false },
            ],
            ..Plan::default()
        }), Client::Claude, true, t0 + 60.0);
        assert!(hit.iter().any(|a| a.kind == AlertKind::Limit && a.text.contains("Claude agotó")));
        assert!(hit.iter().any(|a| a.kind == AlertKind::Reserve && a.text.contains("ChatGPT (80 %)")), "{hit:?}");

        // Clock crosses Claude's 5h reset -> proactive reset alert fires once, and subsequent fetch does not duplicate it.
        let by_clock = usage.check_resets(r5 + 20.0);
        assert_eq!(by_clock.len(), 1);
        assert_eq!(by_clock[0].kind, AlertKind::Reset);
        assert!(by_clock[0].text.contains("Claude ya renovó"));
        assert!(usage.check_resets(r5 + 40.0).is_empty());

        let after_fetch = usage.take_alerts_at(Some(Plan {
            name: "Max".into(),
            quotas: vec![
                Quota { name: "5 horas".into(), used: 0.0, resets: Some(r5 + 18_000.0), scoped: false },
                Quota { name: "Semana".into(), used: 45.0, resets: Some(rw), scoped: false },
            ],
            ..Plan::default()
        }), Client::Claude, true, r5 + 45.0);
        assert!(after_fetch.is_empty(), "must not duplicate reset alert: {after_fetch:?}");

        // Provider reserves parsing: Codex reset passes + credits, Claude extra usage, Antigravity sibling pool.
        let cx = codex(&json!({
            "rateLimits": {"limitId": "codex", "planType": "plus", "primary": {"usedPercent": 20, "windowDurationMins": 300, "resetsAt": r5}, "credits": {"hasCredits": true, "unlimited": false, "balance": "15"}},
            "rateLimitResetCredits": {"availableCount": 2, "credits": []}
        })).unwrap();
        assert_eq!(cx.reserves.len(), 2);
        assert_eq!(reserve_title(&cx.reserves[0]), "Pases de reinicio (2)");
        assert_eq!(reserve_title(&cx.reserves[1]), "Créditos extra ($15)");

        let cl = claude(&json!({
            "subscription_type": "max",
            "rate_limits": {
                "five_hour": {"utilization": 40},
                "extra_usage": {"is_enabled": true, "spend_limit_reached": false, "utilization": 25.0}
            }
        })).unwrap();
        assert_eq!(cl.reserves.len(), 1);
        assert_eq!(reserve_title(&cl.reserves[0]), "Uso extra (75 % libre)");

        let ag = antigravity(&json!({"command": {"data": {"groups": [
            {"name": "Gemini Models", "buckets": [{"window": "5h", "remaining_fraction": 0.9}]},
            {"name": "Claude and GPT models", "buckets": [{"window": "5h", "remaining_fraction": 1.0}, {"window": "weekly", "remaining_fraction": 0.8}]}
        ]}}})).unwrap();
        assert_eq!(ag.reserves.len(), 1);
        assert_eq!(reserve_title(&ag.reserves[0]), "Otros modelos (80 % libre)");
    }
}
