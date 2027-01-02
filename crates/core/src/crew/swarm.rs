//! Swarm orchestration contract (`/swarm`), deterministic runtime limits, and bounded sibling coalescing.
//!
//! Models Capy Swarms on top of Bruh's local helpers (`crew::helpers`) and atomic task queue (`pace`):
//! a Captain receives a goal and hard runtime limits (concurrency, total workers, token budget, allowed models,
//! and blind independent verification). Bruh enforces every limit deterministically before dispatch and batches
//! routine sibling finishes with bounded coalescing while letting urgent blockers bypass the hold immediately.
use crate::model::{Client, Engine, nice};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Default simultaneous workers in a `/swarm` run.
pub const DEFAULT_CONCURRENT: usize = 4;
/// Upper bound on simultaneous workers (matches `helpers::ONCE`).
pub const MAX_CONCURRENT: usize = 10;
/// Default total workers across one `/swarm` turn/session.
pub const DEFAULT_TOTAL: usize = 24;
/// Upper bound on total workers in one `/swarm` session.
pub const MAX_TOTAL: usize = 64;
/// Default token spend cap for `/swarm` (1M tokens; 0 = unlimited).
pub const DEFAULT_BUDGET: u64 = 1_000_000;
/// Sliding hold window (ms) for routine sibling completions in `/swarm`.
pub const DEFAULT_COALESCE_MS: u64 = 3_000;
/// Hard ceiling (ms) on how long the first routine completion waits for siblings.
pub const DEFAULT_COALESCE_MAX_MS: u64 = 8_000;
/// Lighter default coalescing for plain non-swarm `run_agents` waves.
pub const PLAIN_COALESCE_MS: u64 = 1_500;
pub const PLAIN_COALESCE_MAX_MS: u64 = 4_000;

/// Persistent `/swarm` contract stored on a conversation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Swarm {
    pub active: bool,
    pub goal: String,
    /// Optional command verified when work claims completion (e.g. `cargo test`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub check: String,
    /// Maximum number of workers running at the same time (1..=10).
    pub max_concurrent: usize,
    /// Maximum total workers across this swarm (1..=64).
    pub max_total: usize,
    /// Hard token budget across all workers in raw tokens. 0 means unlimited.
    pub budget: u64,
    /// Restrict worker dispatch to these families/models (empty = any installed model).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub allowed_models: Vec<String>,
    /// Independent verifier runs on a second model family with zero finder notes.
    pub blind_verify: bool,
    /// User explicitly approved this contract (via composer sheet or Approval card).
    pub approved: bool,
    /// Bounded sibling coalescing sliding hold (ms).
    pub coalesce_ms: u64,
    /// Bounded sibling coalescing hard cap (ms).
    pub coalesce_max_ms: u64,
    /// Accumulated worker tokens observed across this swarm.
    pub spent: u64,
    /// What the turns before this one had spent, and how many workers the whole swarm has started: its limits are of all of it.
    pub past: u64,
    pub launched: usize,
    /// Count of coordinator wakes that coalesced 2 or more sibling completions.
    pub coalesced_turns: u32,
    /// Total sibling completions delivered inside coalesced multi-sibling wakes.
    pub coalesced_workers: u32,
    /// Number of worker waves dispatched under this swarm.
    pub waves: u32,
}

impl Default for Swarm {
    fn default() -> Self {
        Self {
            active: false,
            goal: String::new(),
            check: String::new(),
            max_concurrent: DEFAULT_CONCURRENT,
            max_total: DEFAULT_TOTAL,
            budget: DEFAULT_BUDGET,
            allowed_models: Vec::new(),
            blind_verify: true,
            approved: false,
            coalesce_ms: DEFAULT_COALESCE_MS,
            coalesce_max_ms: DEFAULT_COALESCE_MAX_MS,
            spent: 0,
            past: 0,
            launched: 0,
            coalesced_turns: 0,
            coalesced_workers: 0,
            waves: 0,
        }
    }
}

impl Swarm {
    /// What this turn may still spend. None without a limit.
    pub fn left(&self) -> Option<u64> { (self.budget > 0).then(|| self.budget.saturating_sub(self.past)) }

    pub fn effective_concurrent(&self) -> usize {
        let n = if self.max_concurrent == 0 { DEFAULT_CONCURRENT } else { self.max_concurrent };
        n.clamp(1, MAX_CONCURRENT)
    }

    pub fn effective_total(&self) -> usize {
        let min_total = self.effective_concurrent();
        let n = if self.max_total == 0 { DEFAULT_TOTAL } else { self.max_total };
        n.clamp(min_total, MAX_TOTAL)
    }

    pub fn coalesce_window(&self) -> (u64, u64) {
        let hold = if self.coalesce_ms == 0 { DEFAULT_COALESCE_MS } else { self.coalesce_ms.min(15_000) };
        let cap = if self.coalesce_max_ms == 0 { DEFAULT_COALESCE_MAX_MS } else { self.coalesce_max_ms.min(30_000) };
        (hold, cap.max(hold))
    }

    /// Deterministic model allow-list check enforced on every worker dispatch.
    pub fn allows(&self, engine: &Engine) -> bool {
        if self.allowed_models.is_empty() {
            return true;
        }
        let aliases = client_aliases(engine.client);
        let model_key = super::key(&engine.model);
        let nice_key = super::key(&nice(&engine.model));
        self.allowed_models.iter().any(|raw| {
            let wanted = super::key(raw);
            if wanted.is_empty() || matches!(wanted.as_str(), "all" | "todos" | "*") {
                return true;
            }
            if aliases.iter().any(|a| *a == wanted) {
                return true;
            }
            if !model_key.is_empty() && (model_key == wanted || model_key.contains(&wanted)) {
                return true;
            }
            if !nice_key.is_empty() && (nice_key == wanted || nice_key.contains(&wanted)) {
                return true;
            }
            let tokens: Vec<&str> = wanted.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
            !tokens.is_empty() && tokens.iter().all(|w| aliases.contains(w) || model_key.contains(w) || nice_key.contains(w))
        })
    }

    pub fn budget_label(&self) -> String {
        format_tokens(self.budget)
    }

    pub fn models_label(&self) -> String {
        if self.allowed_models.is_empty() {
            t!("Todos").into()
        } else {
            self.allowed_models.join(", ")
        }
    }

    /// Captain protocol injected into every turn while `/swarm` is active on a conversation.
    pub fn hint(&self, active_workers: usize, queued_workers: usize, open: usize, claimed: usize, done: usize) -> String {
        let budget = if self.budget == 0 { "sin tope".to_owned() } else { format!("{} ({} usados)", format_tokens(self.budget), format_tokens(self.spent)) };
        let models = if self.allowed_models.is_empty() { "cualquier modelo disponible".to_owned() } else { self.allowed_models.join(", ") };
        let verify = if self.blind_verify {
            "activada (con review:true o blind_review:true el verificador corre en otra familia sin leer las notas del ejecutor)".to_owned()
        } else {
            "desactivada".to_owned()
        };
        let check = if self.check.is_empty() {
            String::new()
        } else {
            format!("\n- Comprobación obligatoria: `{}` (pásala como check cuando aplique).", self.check)
        };
        let (hold, cap) = self.coalesce_window();
        format!(
            "MODO ENJAMBRE (/swarm) ACTIVO. Eres el Capitán de este enjambre y Bruh hace cumplir estos límites de forma determinista en runtime:\n\
            - Objetivo: «{}»{}\n\
            - Concurrencia máxima: {} subagentes simultáneos (activos ahora: {}, en cola: {}). Los extra quedan en cola automática y arrancan al liberarse hueco.\n\
            - Límite total de subagentes: {}.\n\
            - Presupuesto de tokens: {} (al 100% Bruh detiene el enjambre automáticamente).\n\
            - Modelos permitidos: {} (cualquier otro es rechazado al despachar).\n\
            - Verificación ciega independiente: {}.\n\
            - Cola atómica (pending): {} abiertos, {} reclamados, {} hechos.\n\
            - Coalescencia acotada de hermanos: {} ms deslizante / {} ms máximo (los fallos, bloqueos y preguntas despiertan en 0 ms).\n\n\
            Cómo dirigir el enjambre:\n\
            1. Primero descompón el objetivo en tickets independientes en la cola atómica con `pending` (`action: \"add_batch\"`, `items: [{{title, note, high}}]`).\n\
            2. Lanza oleadas de subagentes en una sola llamada a `run_agents` (puedes incluir más que la concurrencia máxima: Bruh los encola). Usa `apart: true` cuando editen código, `ticket: \"<id>\"` para vincular cada worker a su ticket atómico (o deja que reclamen con `pending` `action: \"claim\"`), y `review: true` para verificación ciega en cambios o hallazgos críticos.\n\
            3. Respeta el límite de modelos y presupuesto. Si un worker falla o se bloquea, Bruh libera su ticket automáticamente y te despierta al instante para decidir.\n\
            4. No repitas trabajo ya hecho ni edites lo que delegaste. Al completar la cola, entrega una síntesis verificada en una sola voz.",
            self.goal,
            check,
            self.effective_concurrent(),
            active_workers,
            queued_workers,
            self.effective_total(),
            budget,
            models,
            verify,
            open,
            claimed,
            done,
            hold,
            cap,
        )
    }
}

fn client_aliases(client: Client) -> &'static [&'static str] {
    match client {
        Client::Claude => &["claude", "anthropic"],
        Client::Codex => &["codex", "gpt", "openai", "chatgpt"],
        Client::Antigravity => &["gemini", "antigravity", "google"],
        Client::Grok => &["grok", "xai"],
        Client::Devin => &["devin", "cognition"],
        Client::Cursor => &["cursor"],
        Client::Opencode => &["opencode", "gratis", "free"],
        Client::Perplexity => &["perplexity"],
    }
}

/// Human-friendly compact token formatter: `0` -> «Sin tope», `500_000` -> «500k», `1_000_000` -> «1M».
pub fn format_tokens(tokens: u64) -> String {
    if tokens == 0 {
        return t!("Sin tope").into();
    }
    if tokens >= 1_000_000 {
        if tokens % 1_000_000 == 0 {
            format!("{}M", tokens / 1_000_000)
        } else {
            format!("{:.1}M", tokens as f64 / 1_000_000.0)
        }
    } else if tokens >= 1_000 {
        format!("{}k", (tokens + 500) / 1_000)
    } else {
        tokens.to_string()
    }
}

/// Parses budget shorthand like `500k`, `1m`, `1.5M`, `200000`, `0`, `none`, `sin`.
pub fn parse_budget(raw: &str) -> Option<u64> {
    let clean = raw.trim().to_lowercase().replace('_', "");
    if clean.is_empty() {
        return None;
    }
    if matches!(clean.as_str(), "0" | "none" | "unlimited" | "sin" | "ilimitado") {
        return Some(0);
    }
    if let Some(num) = clean.strip_suffix('m') {
        return num.parse::<f64>().ok().filter(|v| *v >= 0.0).map(|v| (v * 1_000_000.0).round() as u64);
    }
    if let Some(num) = clean.strip_suffix('k') {
        return num.parse::<f64>().ok().filter(|v| *v >= 0.0).map(|v| (v * 1_000.0).round() as u64);
    }
    clean.parse::<u64>().ok()
}

/// Result of parsing a `/swarm` or `/enjambre` slash command typed by the user.
#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub goal: String,
    pub swarm: Swarm,
    pub has_flags: bool,
}

/// Parses `/swarm` or `/enjambre` with optional leading inline flags:
/// `--max N`, `--total N`, `--budget 500k`, `--models claude,gpt`, `--check "cargo test"`, `--no-blind`, `--coalesce 3000`.
pub fn parse_command(raw: &str) -> Option<Parsed> {
    let trimmed = raw.trim();
    let rest = ["/swarm", "/enjambre"].into_iter().find_map(|cmd| {
        let head = trimmed.get(..cmd.len())?;
        if !head.eq_ignore_ascii_case(cmd) {
            return None;
        }
        let after = &trimmed[cmd.len()..];
        (after.is_empty() || after.starts_with(char::is_whitespace)).then(|| after.trim())
    })?;

    let mut swarm = Swarm { active: true, ..Swarm::default() };
    let mut has_flags = false;
    let mut cursor = rest;

    loop {
        cursor = cursor.trim_start();
        if cursor.is_empty() {
            break;
        }
        // Only consume flag tokens at the start of the command arguments so the prompt itself is never mangled.
        let Some((flag, after_flag)) = split_token(cursor) else { break };
        let lower = flag.to_lowercase();

        // Support both `--key=value` and `key=value` forms.
        if let Some((k, _)) = lower.strip_prefix("--").unwrap_or(&lower).split_once('=')
            && apply_kv(&mut swarm, k, &unquote(&flag[flag.find('=').unwrap() + 1..]))
        {
            has_flags = true;
            cursor = after_flag;
            continue;
        }

        match lower.as_str() {
            "--blind" | "--ciega" => {
                swarm.blind_verify = true;
                has_flags = true;
                cursor = after_flag;
            }
            "--no-blind" | "--sin-ciega" => {
                swarm.blind_verify = false;
                has_flags = true;
                cursor = after_flag;
            }
            "--max" | "--workers" | "--concurrencia" => {
                let Some((val, next)) = split_token(after_flag.trim_start()) else { break };
                if let Ok(n) = val.parse::<usize>() {
                    swarm.max_concurrent = n.clamp(1, MAX_CONCURRENT);
                    has_flags = true;
                    cursor = next;
                } else {
                    break;
                }
            }
            "--total" => {
                let Some((val, next)) = split_token(after_flag.trim_start()) else { break };
                if let Ok(n) = val.parse::<usize>() {
                    swarm.max_total = n.clamp(1, MAX_TOTAL);
                    has_flags = true;
                    cursor = next;
                } else {
                    break;
                }
            }
            "--budget" | "--presupuesto" => {
                let Some((val, next)) = split_token(after_flag.trim_start()) else { break };
                if let Some(b) = parse_budget(val) {
                    swarm.budget = b;
                    has_flags = true;
                    cursor = next;
                } else {
                    break;
                }
            }
            "--models" | "--modelos" => {
                let Some((val, next)) = split_token(after_flag.trim_start()) else { break };
                swarm.allowed_models = split_models(val);
                has_flags = true;
                cursor = next;
            }
            "--check" | "--verificar" => {
                let Some((val, next)) = split_token(after_flag.trim_start()) else { break };
                swarm.check = unquote(val);
                has_flags = true;
                cursor = next;
            }
            "--coalesce" => {
                let Some((val, next)) = split_token(after_flag.trim_start()) else { break };
                if let Ok(ms) = val.parse::<u64>() {
                    swarm.coalesce_ms = ms.clamp(100, 15_000);
                    swarm.coalesce_max_ms = swarm.coalesce_max_ms.max(swarm.coalesce_ms);
                    has_flags = true;
                    cursor = next;
                } else {
                    break;
                }
            }
            _ => break,
        }
    }

    let goal = cursor.trim().to_owned();
    swarm.goal = goal.clone();
    Some(Parsed { goal, swarm, has_flags })
}

fn apply_kv(swarm: &mut Swarm, key: &str, value: &str) -> bool {
    match key {
        "max" | "workers" | "concurrencia" => {
            let Ok(n) = value.parse::<usize>() else { return false };
            swarm.max_concurrent = n.clamp(1, MAX_CONCURRENT);
            true
        }
        "total" => {
            let Ok(n) = value.parse::<usize>() else { return false };
            swarm.max_total = n.clamp(1, MAX_TOTAL);
            true
        }
        "budget" | "presupuesto" => {
            let Some(b) = parse_budget(value) else { return false };
            swarm.budget = b;
            true
        }
        "models" | "modelos" => {
            swarm.allowed_models = split_models(value);
            true
        }
        "check" | "verificar" => {
            swarm.check = value.trim().to_owned();
            true
        }
        "blind" | "ciega" => {
            swarm.blind_verify = !matches!(value.to_lowercase().as_str(), "false" | "0" | "no");
            true
        }
        "coalesce" => {
            let Ok(ms) = value.parse::<u64>() else { return false };
            swarm.coalesce_ms = ms.clamp(100, 15_000);
            swarm.coalesce_max_ms = swarm.coalesce_max_ms.max(swarm.coalesce_ms);
            true
        }
        _ => false,
    }
}

fn split_models(raw: &str) -> Vec<String> {
    let clean = unquote(raw);
    if matches!(clean.to_lowercase().as_str(), "all" | "todos" | "*") {
        return Vec::new();
    }
    clean.split(',').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect()
}

fn unquote(raw: &str) -> String {
    let s = raw.trim();
    if s.len() >= 2 && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\''))) {
        s[1..s.len() - 1].to_owned()
    } else {
        s.to_owned()
    }
}

/// Splits one shell-like token (respecting matching quotes) from the start of `input`.
fn split_token(input: &str) -> Option<(&str, &str)> {
    let input = input.trim_start();
    if input.is_empty() {
        return None;
    }
    let bytes = input.as_bytes();
    let mut quote: Option<u8> = None;
    for (i, &b) in bytes.iter().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b.is_ascii_whitespace() => return Some((&input[..i], &input[i..])),
            None => {}
        }
    }
    Some((input, ""))
}

/// Decision returned by [`Coalescer::observe`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coalesce {
    /// Keep waiting so nearby routine sibling completions can land in the same Captain turn.
    Wait,
    /// Wake the Captain now. `urgent` is true when a failure, blocker, ask, or budget limit bypassed the hold.
    Flush { urgent: bool },
}

/// Bounded sibling coalescing state machine (Capy Swarms):
/// - Urgent events (failures, refusals/blockers, pending user Asks, budget cap, user input) flush in 0 ms.
/// - Wave completion (`!working`) flushes in 0 ms.
/// - Routine sibling finishes while peers still work start a sliding hold (`hold`) capped at `max_hold` from the first finish.
#[derive(Clone, Debug)]
pub struct Coalescer {
    hold: Duration,
    max_hold: Duration,
    first_at: Option<Instant>,
    deadline: Option<Instant>,
    seen_done: usize,
}

impl Coalescer {
    pub fn new(hold_ms: u64, max_hold_ms: u64) -> Self {
        let hold = Duration::from_millis(hold_ms);
        let max_hold = Duration::from_millis(max_hold_ms.max(hold_ms));
        Self { hold, max_hold, first_at: None, deadline: None, seen_done: 0 }
    }

    pub fn observe(&mut self, now: Instant, working: bool, done_non_urgent: usize, urgent: bool) -> Coalesce {
        if urgent {
            return Coalesce::Flush { urgent: true };
        }
        if !working {
            return Coalesce::Flush { urgent: false };
        }
        if done_non_urgent == 0 {
            self.first_at = None;
            self.deadline = None;
            self.seen_done = 0;
            return Coalesce::Wait;
        }
        let first = *self.first_at.get_or_insert(now);
        let cap = first + self.max_hold;
        if self.deadline.is_none() || done_non_urgent > self.seen_done {
            self.seen_done = done_non_urgent;
            self.deadline = Some((now + self.hold).min(cap));
        }
        if self.deadline.is_some_and(|d| now >= d) {
            Coalesce::Flush { urgent: false }
        } else {
            Coalesce::Wait
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_swarm_command_and_flags() {
        let plain = parse_command("/swarm audita los endpoints de pago").unwrap();
        assert_eq!(plain.goal, "audita los endpoints de pago");
        assert!(!plain.has_flags);
        assert_eq!((plain.swarm.max_concurrent, plain.swarm.budget, plain.swarm.blind_verify), (DEFAULT_CONCURRENT, DEFAULT_BUDGET, true));

        let with_flags = parse_command("/swarm --max 3 --budget 500k --models claude,gpt --check \"cargo test -p bruh_core\" --no-blind arregla los fallos").unwrap();
        assert!(with_flags.has_flags);
        assert_eq!(with_flags.goal, "arregla los fallos");
        assert_eq!(with_flags.swarm.max_concurrent, 3);
        assert_eq!(with_flags.swarm.budget, 500_000);
        assert_eq!(with_flags.swarm.allowed_models, vec!["claude", "gpt"]);
        assert_eq!(with_flags.swarm.check, "cargo test -p bruh_core");
        assert!(!with_flags.swarm.blind_verify);

        let kv = parse_command("/enjambre max=6 budget=2m models=opus revisa todo").unwrap();
        assert_eq!((kv.swarm.max_concurrent, kv.swarm.budget, kv.goal.as_str()), (6, 2_000_000, "revisa todo"));
        assert_eq!(kv.swarm.allowed_models, vec!["opus"]);

        let empty = parse_command("/swarm").unwrap();
        assert!(empty.goal.is_empty());
        assert!(parse_command("/swarms algo").is_none());
        assert!(parse_command("haz un /swarm").is_none());
    }

    #[test]
    fn deterministic_model_allowlist() {
        let mut sw = Swarm::default();
        let opus = Engine::new(Client::Claude, "claude-opus-5-6", "high");
        let astra = Engine::new(Client::Codex, "gpt-6.3-astra", "medium");
        let gemini = Engine::new(Client::Antigravity, "gemini-4-neon", "high");
        assert!(sw.allows(&opus) && sw.allows(&astra) && sw.allows(&gemini));

        sw.allowed_models = vec!["Claude".into()];
        assert!(sw.allows(&opus) && !sw.allows(&astra) && !sw.allows(&gemini));

        sw.allowed_models = vec!["sonnet".into(), "gpt".into()];
        assert!(!sw.allows(&opus) && sw.allows(&astra));
        assert!(sw.allows(&Engine::new(Client::Claude, "claude-sonnet-5-6", "")));
    }

    #[test]
    fn bounded_sibling_coalescing_slides_caps_and_fast_paths_urgent() {
        let t0 = Instant::now();
        // 1. Urgent event skips hold immediately (0 ms) even with working siblings.
        let mut c = Coalescer::new(3_000, 8_000);
        assert_eq!(c.observe(t0, true, 0, true), Coalesce::Flush { urgent: true });

        // 2. When no siblings remain working, flush immediately (0 ms).
        let mut c = Coalescer::new(3_000, 8_000);
        assert_eq!(c.observe(t0, false, 1, false), Coalesce::Flush { urgent: false });

        // 3. Routine completion starts hold; second sibling extends window, capped at max_hold.
        let mut c = Coalescer::new(3_000, 7_000);
        assert_eq!(c.observe(t0, true, 1, false), Coalesce::Wait);
        assert_eq!(c.observe(t0 + Duration::from_millis(2_500), true, 1, false), Coalesce::Wait);
        // Sibling #2 arrives at t=2.5s -> slides deadline to 5.5s.
        assert_eq!(c.observe(t0 + Duration::from_millis(2_500), true, 2, false), Coalesce::Wait);
        assert_eq!(c.observe(t0 + Duration::from_millis(5_000), true, 2, false), Coalesce::Wait);
        // Sibling #3 arrives at t=5.0s -> slides deadline, capped at t0 + 7.0s (not 8.0s).
        assert_eq!(c.observe(t0 + Duration::from_millis(5_000), true, 3, false), Coalesce::Wait);
        assert_eq!(c.observe(t0 + Duration::from_millis(6_900), true, 3, false), Coalesce::Wait);
        assert_eq!(c.observe(t0 + Duration::from_millis(7_000), true, 3, false), Coalesce::Flush { urgent: false });

        // 4. Urgent event mid-hold flushes immediately.
        let mut c = Coalescer::new(3_000, 8_000);
        assert_eq!(c.observe(t0, true, 1, false), Coalesce::Wait);
        assert_eq!(c.observe(t0 + Duration::from_millis(200), true, 1, true), Coalesce::Flush { urgent: true });
    }
}
