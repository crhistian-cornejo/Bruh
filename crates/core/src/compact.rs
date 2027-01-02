//! Context window compaction (manual & automatic).
//! Follows the Claude Code / T3 Code model: native compaction where supported (`Claude`, `Codex`),
//! structured harness-level compaction with a persisted boundary everywhere else (`Antigravity`, `Grok`,
//! `Devin`, `OpenCode`, `Cursor`), and an automatic threshold trigger guarded by a circuit breaker.
use crate::model::{Chat, Client, Item, Kind};
use std::path::PathBuf;

/// Default auto-compact trigger as a percentage of the context window.
pub const DEFAULT_THRESHOLD_PCT: u8 = 85;
/// Minimum headroom reserved before the hard context limit on large windows (matches Claude Code's ~33k buffer).
pub const MIN_BUFFER_TOKENS: u64 = 33_000;
/// Where a conversation sums up when nobody chose. Every step reads all of it again, so in a window of a million tokens one that is
/// let to fill it costs much more for each thing it does, and answers no better. It is where Claude Code does it on `auto`, which
/// Anthropic tunes for cost and quality: a window of 400k, less its buffer.
pub const LEAN: u64 = 367_000;
/// One that nobody uses sums up from this size on, as Claude Code does in its own window and not when it is run by another program.
pub const IDLE: u64 = 200_000;
/// When, in seconds since the last request: just before the hour its cache lasts. The summary then reads the conversation from the
/// cache; a minute too late it would pay all of it anew, so past the end it is let be.
pub const IDLE_FROM: f64 = 50.0 * 60.0;
pub const IDLE_UNTIL: f64 = 57.0 * 60.0;
/// Unused for longer than this, no cache has it any more: the next message pays all of it anew.
pub const COLD: f64 = 3_600.0;
/// Maximum consecutive auto-compact failures on a conversation before tripping the circuit breaker.
pub const MAX_FAILURES: u8 = 2;

/// Token count at which auto-compact should trigger for a given context `window` and configured `pct` (0 = disabled).
pub fn threshold(window: u64, pct: u8) -> u64 {
    if window == 0 || pct == 0 { return 0; }
    let by_pct = (window as f64 * (pct.clamp(50, 95) as f64 / 100.0)).round() as u64;
    if window > MIN_BUFFER_TOKENS * 2 {
        by_pct.min(window.saturating_sub(MIN_BUFFER_TOKENS))
    } else {
        by_pct
    }
}

/// SumUp a conversation leaves room by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SumUp {
    /// Where its client recommends, or at `DEFAULT_THRESHOLD_PCT` for the ones that say nothing.
    #[default] Auto,
    /// At this share of its head.
    At(u8),
    Never,
}
/// The place to tell the clients that take it, which sum up also in the middle of a long turn: the one the user chose, or `LEAN`
/// in a window so large that theirs would come much later.
pub fn chosen(window: u64, when: SumUp) -> Option<u64> {
    match when {
        SumUp::At(part) => Some(threshold(window, part)).filter(|t| *t > 0),
        SumUp::Auto => (threshold(window, DEFAULT_THRESHOLD_PCT) > LEAN).then_some(LEAN),
        SumUp::Never => None,
    }
}
/// Where this conversation will sum up. 0 when it never does, or when its size is not known.
pub fn limit(chat: &Chat, when: SumUp) -> u64 {
    let window = chat.context.unwrap_or_default().window;
    match when {
        SumUp::Never => 0,
        SumUp::At(part) => threshold(window, part),
        SumUp::Auto => chat.makeup.as_ref().map(|m| m.limit).filter(|l| *l > 0 && *l < window).unwrap_or_else(|| threshold(window, DEFAULT_THRESHOLD_PCT)).min(LEAN),
    }
}

/// Rough token estimate (~4 UTF-8 bytes per token).
pub fn estimate_tokens(text: &str) -> u64 {
    if text.is_empty() { 0 } else { (text.len() as u64).div_ceil(4) }
}

/// What the conversation takes of the head of who answers, and whether it was counted. Some clients never say it: of those it is a
/// guess from what was said, and from the summary of what was folded. Nothing before the first answer.
pub fn held(chat: &Chat) -> Option<(u64, bool)> {
    if let Some(head) = chat.context.filter(|c| c.used > 0) { return Some((head.clamped_used(), true)); }
    if !chat.items.iter().any(|i| !i.mine && !i.auto && i.client.is_some()) { return None; }
    let folded = chat.compaction.as_ref().filter(|c| !c.summary.is_empty());
    let from = folded.and_then(|c| chat.items.iter().position(|i| i.id == c.up_to)).map_or(0, |at| at + 1);
    let said: u64 = chat.items[from..].iter().filter(|i| !i.auto).map(|i| estimate_tokens(&i.text)).sum();
    Some((said + folded.map_or(0, |c| estimate_tokens(&c.summary)), false))
}

/// Whether the active client supports native in-session compaction when a non-fork session exists.
pub fn has_native(chat: &Chat, client: Client) -> bool {
    matches!(client, Client::Claude | Client::Codex)
        && chat.sessions.iter().any(|s| s.client == client && !s.fork)
}

/// What the conversation says of having left room.
pub fn told(before: u64, after: u64) -> String {
    if after > 0 && after < before { tf!("Conversación compactada: de {} a {} mil tokens", before / 1000, after / 1000) }
    else { t!("Conversación compactada").into() }
}

/// The same, of one that was summed up while nobody used it.
pub fn told_idle(before: u64, after: u64) -> String {
    if after > 0 && after < before { tf!("Conversación compactada mientras no la usabas: de {} a {} mil tokens", before / 1000, after / 1000) }
    else { t!("Conversación compactada mientras no la usabas").into() }
}

/// Whether this conversation has enough history or a live session to be compacted.
pub fn can_compact(chat: &Chat) -> bool {
    let real_items = chat.items.iter().filter(|i| !i.auto && !i.text.trim().is_empty()).count();
    real_items >= 2 || chat.sessions.iter().any(|s| matches!(s.client, Client::Claude | Client::Codex) && !s.fork)
}

/// The id of the latest real (non-auto) item in `chat`.
pub fn latest_item_id(chat: &Chat) -> Option<String> {
    chat.items.iter().rev().find(|i| !i.auto).map(|i| i.id.clone())
}

/// Whether automatic compaction should fire after a turn completes on `chat`.
pub fn should_autocompact(chat: &Chat, when: SumUp, failures: u8) -> bool {
    if failures >= MAX_FAILURES { return false; }
    let Some(head) = chat.context.filter(|h| h.window > 0 && h.used > 0) else { return false };
    let mut limit = limit(chat, when);
    // Grok sums up inside of its session, which loses less than starting another: Bruh only steps in when it did not.
    if limit > 0 && chat.makeup.as_ref().is_some_and(|m| m.client == Client::Grok) { limit = limit.max(threshold(head.window, 95)); }
    if limit == 0 || head.clamped_used() < limit { return false; }
    let Some(last) = latest_item_id(chat) else { return false };
    if chat.compaction.as_ref().is_some_and(|c| c.up_to == last) { return false; }
    can_compact(chat)
}

/// Who answers here: chosen by nobody, it is whoever answered last.
pub fn voice(chat: &Chat) -> Client {
    if chat.engine.automatic() { chat.items.iter().rev().find_map(|i| i.client).unwrap_or(chat.engine.client) } else { chat.engine.client }
}

/// Whether to sum up a long conversation that has been left alone, so that the next message does not pay all of it again. Only with
/// Claude, which says how long its cache lasts. Threads and side questions are over once they answer: nobody comes back to them.
pub fn should_sum_idle(chat: &Chat, when: SumUp, failures: u8, time: f64) -> bool {
    let Some(at) = chat.warm else { return false };
    if when == SumUp::Never || failures >= MAX_FAILURES || !(IDLE_FROM..IDLE_UNTIL).contains(&(time - at)) { return false; }
    if chat.born.is_some() || chat.aside.is_some() || chat.wake.is_some() || chat.context.unwrap_or_default().clamped_used() < IDLE { return false; }
    let last = chat.items.iter().rev().find_map(|i| i.client);
    if last != Some(Client::Claude) || voice(chat) != Client::Claude || !has_native(chat, Client::Claude) { return false; }
    let Some(last) = latest_item_id(chat) else { return false };
    chat.compaction.as_ref().is_none_or(|c| c.up_to != last) && can_compact(chat)
}

/// Whether going on with this one reads again from the start a long conversation that no cache holds any more: how many tokens. Said
/// once, for the user to sum it up first if he wants, and never again when he closes it.
pub fn cold(chat: &Chat, time: f64) -> Option<u64> {
    let used = chat.context.unwrap_or_default().clamped_used();
    if used <= IDLE || chat.hushed || chat.born.is_some() || chat.aside.is_some() || chat.band.is_some() || chat.automation.is_some() || chat.wake.is_some() { return None; }
    let last = chat.items.last()?;
    // One that ended badly, or that offers something, already has its own thing to say there.
    if last.mine || last.cut || last.failed || last.plan || chat.space.as_ref().is_some_and(|s| s.how == crate::model::Found::Offer) { return None; }
    if time - last.created.max(chat.warm.unwrap_or(0.0)) <= COLD { return None; }
    let said = latest_item_id(chat)?;
    (chat.compaction.as_ref().is_none_or(|c| c.up_to != said) && can_compact(chat)).then_some(used)
}

/// Builds a Claude-Code-style structured compaction prompt for harness-level summarization.
/// Returns `(up_to_item_id, prompt_text)`.
pub fn summary_prompt(chat: &Chat) -> Option<(String, String)> {
    let up_to = latest_item_id(chat)?;
    let start = chat.compaction.as_ref()
        .and_then(|c| chat.items.iter().position(|i| i.id == c.up_to).map(|idx| idx + 1))
        .unwrap_or(0);
    let mut sections: Vec<String> = Vec::new();
    if let Some(prev) = chat.compaction.as_ref().filter(|c| !c.summary.is_empty()) {
        sections.push(format!("## Resumen previo\n{}", prev.summary));
    }
    let max_chars = 96_000usize;
    let slice: Vec<&Item> = chat.items[start..].iter().filter(|i| !i.auto && !i.text.trim().is_empty()).collect();
    // Walk from newest backwards if very long, preserving most recent context intact.
    let mut kept: Vec<String> = Vec::new();
    let mut total = 0usize;
    for item in slice.iter().rev() {
        let who = if item.mine { "Usuario" } else { "Asistente" };
        let body: String = item.text.chars().take(6_000).collect();
        let mut entry = format!("{who}: {body}");
        if let Some(ch) = &item.changes {
            if !ch.files.is_empty() {
                let names: Vec<&str> = ch.files.iter().take(12).map(|f| f.path.as_str()).collect();
                entry.push_str(&format!("\n[Archivos modificados: {}]", names.join(", ")));
            }
        }
        if !item.files.is_empty() {
            let names: Vec<&str> = item.files.iter().take(8).map(String::as_str).collect();
            entry.push_str(&format!("\n[Adjuntos: {}]", names.join(", ")));
        }
        if total + entry.len() > max_chars && !kept.is_empty() { break; }
        total += entry.len();
        kept.push(entry);
    }
    kept.reverse();
    if kept.is_empty() && sections.is_empty() { return None; }
    if !kept.is_empty() {
        let transcript = kept.join("\n\n");
        sections.push(format!("## Mensajes a compactar\n{transcript}"));
    }
    let prompt = format!(
        "Resume esta conversación para continuar el trabajo con el contexto limpio sin perder ningún detalle importante. \
         Responde SOLO con el resumen estructurado (sin saludo ni explicaciones previas), en el mismo idioma de la conversación, usando estas secciones breves y densas:\n\
         1. Objetivo principal y petición actual del usuario\n\
         2. Decisiones clave y arquitectura acordada\n\
         3. Archivos modificados o revisados (rutas exactas y estado)\n\
         4. Errores resueltos, restricciones y preferencias importantes\n\
         5. Pendientes y próximos pasos concretos\n\
         No uses herramientas. No copies contraseñas, claves ni otros secretos: di dónde están y conserva la regla que los protege.\n\n{}",
        sections.join("\n\n")
    );
    Some((up_to, prompt))
}

/// Live activity summary for the Context card while the agent is running.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveActivity {
    /// Short header status next to "Contexto", e.g. "leyendo", "editando", "compactando".
    pub status: String,
    /// Human-readable action phrase for the live pill, e.g. "Leyendo validators.ts".
    pub phrase: String,
    /// Short filename or target currently touched, used to highlight its chip.
    pub target: Option<String>,
}

fn short_name(path: &str) -> String {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_owned()
}

/// Extracts a real file path (preserving spaces in directories such as `Mobile Documents`)
/// and resolves it against `folder` when relative.
pub fn extract_path(detail: &str, folder: Option<&str>) -> Option<(String, Option<PathBuf>)> {
    let trimmed = detail.trim().trim_matches(|c| matches!(c, '"' | '\'' | '`'));
    if trimmed.is_empty() || trimmed.contains('\n') || trimmed.len() > 360 {
        return None;
    }
    // Strip common trailing metadata like " (lines 1-40)", " #L10", or ":12-40" / ":42".
    let mut candidate = trimmed;
    if let Some((before, _)) = candidate.split_once(" (") {
        candidate = before.trim();
    }
    if let Some((before, _)) = candidate.split_once(" #L") {
        candidate = before.trim();
    }
    if let Some((before, after)) = candidate.rsplit_once(':') {
        if !after.is_empty() && after.chars().all(|c| c.is_ascii_digit() || c == '-') && !before.ends_with('/') {
            candidate = before.trim();
        }
    }
    let candidate = candidate.trim_matches(|c| matches!(c, '"' | '\'' | '`'));
    if candidate.is_empty() { return None; }

    // If it contains a path separator or looks like a filename with an extension, accept it whole
    // instead of splitting on whitespace (which breaks macOS iCloud paths like `Mobile Documents`).
    let has_sep = candidate.contains('/') || candidate.contains('\\');
    let last_seg = short_name(candidate);
    let looks_like_file = last_seg.contains('.') && !last_seg.starts_with('.') && !last_seg.ends_with('.');
    if !has_sep && !looks_like_file {
        return None;
    }
    // Reject obvious URLs or command flags masquerading as paths.
    if candidate.starts_with("http://") || candidate.starts_with("https://") || candidate.starts_with('-') {
        return None;
    }

    let resolved = if candidate.starts_with('~') {
        std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .ok()
            .map(|home| PathBuf::from(candidate.replacen('~', &home, 1)))
    } else {
        let p = PathBuf::from(candidate);
        if p.is_absolute() {
            Some(p)
        } else {
            folder.map(|f| PathBuf::from(f).join(&p)).or(Some(p))
        }
    };
    let name = short_name(candidate);
    if name.is_empty() { return None; }
    Some((name, resolved))
}

fn is_file_step(step: &crate::model::Step) -> bool {
    step.kind == Kind::Edit
        || matches!(
            step.tool.as_str(),
            "read" | "Read" | "view_file" | "read_file" | "doc_read" | "doc_page"
                | "edit" | "Edit" | "edit_file" | "MultiEdit" | "replace_file_content" | "multi_replace_file_content"
                | "write" | "Write" | "write_file" | "write_to_file"
        )
}

/// Derives the live header status and action phrase from an active turn in `desk::Live`.
pub fn live_activity(live: &crate::desk::Live, folder: Option<&str>) -> LiveActivity {
    if live.compacting {
        return LiveActivity {
            status: t!("compactando").into(),
            phrase: t!("Compactando").into(),
            target: None,
        };
    }
    if !live.trying.is_empty() { return LiveActivity { status: t!("trabajando").into(), phrase: live.trying.clone(), target: None }; }
    if let Some(step) = live.steps.iter().rev().find(|s| s.running).or_else(|| live.steps.last()) {
        if !step.webs.is_empty() {
            return LiveActivity {
                status: t!("leyendo").into(),
                phrase: t!("Leyendo la web").into(),
                target: Some(t!("Web").into()),
            };
        }
        if is_file_step(step) {
            let target = extract_path(&step.detail, folder).map(|(name, _)| name);
            let editing = step.kind == Kind::Edit
                || matches!(step.tool.as_str(), "edit" | "Edit" | "edit_file" | "MultiEdit" | "replace_file_content" | "multi_replace_file_content" | "write" | "Write" | "write_file" | "write_to_file");
            let phrase = match (&target, editing) {
                (Some(name), true) => tf!("Editando {name}", name = name),
                (Some(name), false) => tf!("Leyendo {name}", name = name),
                (None, true) => t!("Editando archivos").into(),
                (None, false) => t!("Leyendo archivos").into(),
            };
            return LiveActivity {
                status: if editing { t!("editando").into() } else { t!("leyendo").into() },
                phrase,
                target,
            };
        }
        if step.kind == Kind::Command {
            let cmd: String = step.detail.trim().chars().take(28).collect();
            let phrase = if cmd.is_empty() { t!("Ejecutando comando").into() } else { tf!("Ejecutando {cmd}", cmd = cmd) };
            return LiveActivity {
                status: t!("trabajando").into(),
                phrase,
                target: Some(t!("Herramientas").into()),
            };
        }
        if step.kind == Kind::Thinking {
            return LiveActivity {
                status: t!("pensando").into(),
                phrase: t!("Analizando el contexto").into(),
                target: None,
            };
        }
        if !step.title.trim().is_empty() {
            return LiveActivity {
                status: t!("trabajando").into(),
                phrase: step.title.trim().to_owned(),
                target: Some(t!("Herramientas").into()),
            };
        }
    }
    let phase = live.phase.trim();
    LiveActivity {
        status: t!("leyendo").into(),
        phrase: if phase.is_empty() { t!("Revisando el contexto").into() } else { phase.to_owned() },
        target: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Compaction, Head, Step};

    #[test]
    fn what_nobody_counted_is_guessed_from_the_words() {
        let item = |id: &str, mine, text: &str| Item { id: id.into(), mine, text: text.into(), client: (!mine).then_some(Client::Perplexity), ..Item::default() };
        let mut chat = Chat { items: vec![item("a", true, &"x".repeat(400))], ..Chat::default() };
        assert_eq!(held(&chat), None, "nobody has answered yet");
        chat.items.push(item("b", false, &"x".repeat(4_000)));
        assert_eq!(held(&chat), Some((1_100, false)));
        // Folded, what counts is its summary and what came after.
        chat.compaction = Some(Compaction { up_to: "a".into(), summary: "x".repeat(40), ..Compaction::default() });
        assert_eq!(held(&chat), Some((1_010, false)));
        chat.context = Some(Head { used: 30_000, window: 200_000 });
        assert_eq!(held(&chat), Some((30_000, true)));
    }
    #[test]
    fn threshold_matches_claude_code_buffers() {
        // 200k window reserves 33k buffer -> 167k (83.5%), matching Claude Code.
        assert_eq!(threshold(200_000, 85), 167_000);
        // 1M window at 85% -> 850k (below 1M - 33k = 967k).
        assert_eq!(threshold(1_000_000, 85), 850_000);
        // Disabled when 0%.
        assert_eq!(threshold(200_000, 0), 0);
        assert_eq!(threshold(0, 85), 0);
    }

    #[test]
    fn autocompact_respects_threshold_boundary_and_circuit_breaker() {
        let mut chat = Chat {
            context: Some(Head { used: 168_000, window: 200_000 }),
            items: vec![
                Item { id: "u1".into(), mine: true, text: "hola".into(), ..Item::default() },
                Item { id: "a1".into(), mine: false, text: "respuesta".into(), ..Item::default() },
            ],
            ..Chat::default()
        };
        assert!(should_autocompact(&chat, SumUp::At(85), 0));
        assert!(should_autocompact(&chat, SumUp::At(85), 1));
        // Circuit breaker trips at MAX_FAILURES.
        assert!(!should_autocompact(&chat, SumUp::At(85), MAX_FAILURES));
        // Disabled when pct == 0.
        assert!(!should_autocompact(&chat, SumUp::Never, 0));
        // Does not re-trigger on the same turn boundary.
        chat.compaction = Some(Compaction { up_to: "a1".into(), summary: "resumen".into(), before: 168_000, after: 12_000, at: 1.0, auto: true });
        assert!(!should_autocompact(&chat, SumUp::At(85), 0));
        // New turn arrives -> eligible again if still over threshold.
        chat.items.push(Item { id: "u2".into(), mine: true, text: "sigue".into(), ..Item::default() });
        assert!(should_autocompact(&chat, SumUp::At(85), 0));
    }

    #[test]
    fn the_client_says_where_unless_the_user_does() {
        use crate::makeup::Makeup;
        let mut chat = Chat { context: Some(Head { used: 370_000, window: 1_000_000 }), ..Chat::default() };
        assert_eq!([limit(&chat, SumUp::Auto), limit(&chat, SumUp::At(60)), limit(&chat, SumUp::Never)], [LEAN, 600_000, 0]);
        chat.makeup = Some(Makeup { client: Client::Claude, limit: 367_000, ..Makeup::default() });
        assert_eq!([limit(&chat, SumUp::Auto), limit(&chat, SumUp::At(60))], [LEAN, 600_000], "no more than what a step should cost");
        chat.makeup = Some(Makeup { client: Client::Claude, limit: 160_000, ..Makeup::default() });
        assert_eq!(limit(&chat, SumUp::Auto), 160_000, "its client may ask for less");
        assert_eq!((chosen(1_000_000, SumUp::At(60)), chosen(0, SumUp::At(60)), chosen(1_000_000, SumUp::Auto)), (Some(600_000), None, Some(LEAN)));
        assert_eq!((chosen(200_000, SumUp::Auto), chosen(1_000_000, SumUp::Never)), (None, None), "a small window is left to its client");
        chat.items = vec![Item { id: "u".into(), mine: true, text: "hola".into(), ..Item::default() }, Item { id: "a".into(), text: "sí".into(), ..Item::default() }];
        assert!(should_autocompact(&chat, SumUp::Auto, 0) && !should_autocompact(&chat, SumUp::At(60), 0));
        // Grok does it by itself: only past the point where it should have.
        chat.makeup = Some(Makeup { client: Client::Grok, limit: 300_000, ..Makeup::default() });
        assert!(!should_autocompact(&chat, SumUp::Auto, 0));
        chat.context = Some(Head { used: 960_000, window: 1_000_000 });
        assert!(should_autocompact(&chat, SumUp::Auto, 0));
    }

    #[test]
    fn only_a_long_one_of_claude_left_alone_sums_up_idle() {
        use crate::model::{Aside, Born, Engine, Session};
        let talk = |by: Client| Chat {
            engine: Engine::new(by, "m", ""), warm: Some(1_000.0), context: Some(Head { used: IDLE, window: 1_000_000 }),
            sessions: vec![Session { client: by, id: "s".into(), ..Session::default() }],
            items: vec![Item { id: "u".into(), mine: true, text: "hola".into(), ..Item::default() }, Item { id: "a".into(), text: "sí".into(), client: Some(by), ..Item::default() }],
            ..Chat::default()
        };
        let due = |c: &Chat| should_sum_idle(c, SumUp::Auto, 0, 1_000.0 + IDLE_FROM);
        let chat = talk(Client::Claude);
        assert!(due(&chat) && should_sum_idle(&chat, SumUp::At(90), 0, 1_000.0 + IDLE_FROM), "also below the size that was chosen, as Claude Code");
        assert!(!should_sum_idle(&chat, SumUp::Never, 0, 1_000.0 + IDLE_FROM) && !should_sum_idle(&chat, SumUp::Auto, MAX_FAILURES, 1_000.0 + IDLE_FROM));
        for time in [1_000.0, 999.0 + IDLE_FROM, 1_000.0 + IDLE_UNTIL, 0.0] { assert!(!should_sum_idle(&chat, SumUp::Auto, 0, time), "{time}"); }
        assert!(!due(&talk(Client::Codex)), "nobody knows how long its cache lasts");
        let but = |change: fn(&mut Chat)| { let mut c = talk(Client::Claude); change(&mut c); due(&c) };
        assert!(!but(|c| c.warm = None) && !but(|c| c.context = Some(Head { used: IDLE - 1, window: 1_000_000 })));
        assert!(!but(|c| c.sessions[0].fork = true) && !but(|c| c.engine = Engine::new(Client::Codex, "m", "")) && !but(|c| c.items[1].client = Some(Client::Codex)));
        assert!(!but(|c| c.born = Some(Born::default())) && !but(|c| c.aside = Some(Aside::default())) && !but(|c| c.wake = Some(9e9)));
        assert!(!but(|c| c.compaction = Some(Compaction { up_to: "a".into(), ..Compaction::default() })));
    }

    #[test]
    fn a_long_cold_conversation_is_told_until_it_is_closed() {
        use crate::model::{Aside, Engine};
        let chat = Chat {
            engine: Engine::new(Client::Claude, "m", ""), context: Some(Head { used: IDLE + 1, window: 1_000_000 }),
            items: vec![Item { created: 900.0, mine: true, text: "hola".into(), ..Item::default() }, Item { id: "a".into(), created: 1_000.0, text: "sí".into(), client: Some(Client::Claude), ..Item::default() }],
            sessions: vec![crate::model::Session { client: Client::Claude, id: "s".into(), last: "a".into(), ..Default::default() }], ..Chat::default()
        };
        assert_eq!((cold(&chat, 1_000.0 + COLD), cold(&chat, 1_001.0 + COLD)), (None, Some(IDLE + 1)));
        let but = |change: fn(&mut Chat)| { let mut c = chat.clone(); change(&mut c); cold(&c, 1e6) };
        assert_eq!(but(|_| {}), Some(IDLE + 1));
        assert!(but(|c| c.hushed = true).is_none() && but(|c| c.context = Some(Head { used: IDLE, window: 1_000_000 })).is_none() && but(|c| c.warm = Some(999_000.0)).is_none());
        assert!(but(|c| c.compaction = Some(Compaction { up_to: "a".into(), ..Compaction::default() })).is_none() && but(|c| c.aside = Some(Aside::default())).is_none() && but(|c| c.wake = Some(9e9)).is_none());
        // Kept with it, and an old one without it is read as open.
        let hushed = Chat { hushed: true, ..chat };
        assert!(serde_json::from_str::<Chat>(&serde_json::to_string(&hushed).unwrap()).unwrap().hushed && !serde_json::from_str::<Chat>("{}").unwrap().hushed);
    }

    #[test]
    fn paths_with_spaces_keep_real_filename_and_resolve_path() {
        let icloud = "/Users/ana/Library/Mobile Documents/com~apple~CloudDocs/Proyectos/Bruh/apps/desktop/src/room/panel/place.rs:12-40";
        let (name, path) = extract_path(icloud, None).expect("extracts path with spaces");
        assert_eq!(name, "place.rs");
        assert_eq!(
            path,
            Some(PathBuf::from("/Users/ana/Library/Mobile Documents/com~apple~CloudDocs/Proyectos/Bruh/apps/desktop/src/room/panel/place.rs"))
        );
        let (rel_name, rel_path) = extract_path("src/validators.ts (lines 1-80)", Some("/repo")).expect("resolves relative path");
        assert_eq!(rel_name, "validators.ts");
        assert_eq!(rel_path, Some(PathBuf::from("/repo/src/validators.ts")));
    }

    #[test]
    fn live_activity_detects_reading_and_compacting() {
        let mut live = crate::desk::Live::pretend(
            "",
            vec![Step { kind: Kind::Tool, tool: "read_file".into(), detail: "src/validators.ts".into(), running: true, ..Step::default() }],
        );
        let reading = live_activity(&live, Some("/repo"));
        assert_eq!(reading.target.as_deref(), Some("validators.ts"));

        live.compacting = true;
        let compacting = live_activity(&live, Some("/repo"));
        assert!(compacting.target.is_none());
    }
}
