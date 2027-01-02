//! The list of conversations, worked out apart from how it is drawn: who goes where and what is said of each.
//! From `ConversationList.swift`, `RailLines.swift` and `Archive.swift`.
use bruh_core::{desk::Status, model::Client};
use std::collections::{HashMap, HashSet};

/// Pull-request status of a thread for Capy-style filtering (`Filters -> PR status`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PrState { #[default] None, Ready, Pending, Draft, Merged, Failed, Closed }
impl PrState {
    pub const ALL: [PrState; 7] = [PrState::Ready, PrState::Pending, PrState::Draft, PrState::Merged, PrState::Failed, PrState::Closed, PrState::None];
    pub fn from_pull(pull: &serde_json::Value) -> Self {
        match pull["state"].as_str().unwrap_or("") {
            "MERGED" => Self::Merged,
            "CLOSED" => Self::Closed,
            "OPEN" => {
                if pull["draft"] == true { Self::Draft }
                else if pull["verdict"] == "failed" || pull["conflict"] == true { Self::Failed }
                else if pull["verdict"] == "running" { Self::Pending }
                else { Self::Ready }
            }
            _ => Self::None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => t!("Lista"),
            Self::Pending => t!("Pendiente"),
            Self::Draft => t!("Borrador"),
            Self::Merged => t!("Fusionada"),
            Self::Failed => t!("Con fallo"),
            Self::Closed => t!("Cerrada"),
            Self::None => t!("Sin PR"),
        }
    }
}

/// How Settled (`Resueltos`) threads appear in the sidebar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SettledFilter { #[default] Show, Hide, Only }
impl SettledFilter {
    pub const ALL: [SettledFilter; 3] = [SettledFilter::Show, SettledFilter::Hide, SettledFilter::Only];
    pub fn label(self) -> &'static str {
        match self {
            Self::Show => t!("Mostrar"),
            Self::Hide => t!("Ocultar"),
            Self::Only => t!("Solo resueltos"),
        }
    }
}

/// Active sidebar thread filters (`Filters -> Project / PR status / Settled`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ThreadFilters {
    /// `None` = all projects, `Some(Some(path))` = specific project, `Some(None)` = threads without a project.
    pub project: Option<Option<String>>,
    pub pr: Option<PrState>,
    pub settled: SettledFilter,
}
impl ThreadFilters {
    pub fn is_empty(&self) -> bool {
        self.project.is_none() && self.pr.is_none() && self.settled == SettledFilter::Show
    }
    pub fn clear(&mut self) { *self = Self::default(); }
    pub fn matches_meta(&self, e: &Entry) -> bool {
        if let Some(proj) = &self.project {
            if e.project.as_deref() != proj.as_deref() { return false; }
        }
        if let Some(pr) = self.pr {
            if e.pr != pr { return false; }
        }
        true
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String, pub title: String, pub project: Option<String>, pub status: Status, pub client: Option<Client>,
    /// The model that answered last: what Antigravity lends from Anthropic carries the mark of Anthropic.
    pub model: String,
    pub updated: f64, pub apart: bool, pub alone: bool, pub pinned: bool, pub done: Option<f64>,
    /// The conversation it is a thread of, and whether it goes right under it.
    pub of: Option<String>, pub under: bool,
    /// The conversation it waits for.
    pub awaits: Option<String>,
    /// It is a group of agents, which has its own place in the bar.
    pub band: bool,
    /// Pull request status derived from `chat.ship.pull`.
    pub pr: PrState,
    /// Custom sidebar folder id, when assigned.
    pub folder: Option<String>,
    /// Worktree branch name for Detailed metadata line.
    pub branch: Option<String>,
}
/// Each thread right under its conversation, when that one is in the same list. One that waits for an answer keeps its place, which
/// is before everything else.
fn nested(all: Vec<Entry>) -> Vec<Entry> {
    let mut goes_mask = Vec::with_capacity(all.len());
    let mut any = false;
    {
        let present: HashSet<&str> = all.iter().map(|e| e.id.as_str()).collect();
        for e in &all {
            let goes = e.status != Status::Waiting
                && !e.pinned
                && e.of.as_deref().is_some_and(|of| present.contains(of));
            any |= goes;
            goes_mask.push(goes);
        }
    }
    if !any { return all; }
    let total = all.len();
    let mut over = Vec::with_capacity(total);
    let mut children: HashMap<String, Vec<Entry>> = HashMap::new();
    for (mut e, goes) in all.into_iter().zip(goes_mask) {
        if goes {
            e.under = true;
            if let Some(of) = e.of.clone() {
                children.entry(of).or_default().push(e);
            }
        } else {
            over.push(e);
        }
    }
    let mut out = Vec::with_capacity(total);
    for p in over {
        let mine = children.remove(&p.id);
        out.push(p);
        if let Some(mine) = mine { out.extend(mine); }
    }
    out
}
/// A project is named by its folder.
pub fn place(project: Option<&str>) -> String { project.map(crate::remote::name_of).unwrap_or_else(|| t!("Sin proyecto").into()) }

/// The pinned ones of every project, in the order they were pinned.
pub fn pinned(all: &[Entry], pins: &[String]) -> Vec<Entry> {
    let pin_index: HashMap<&str, usize> = pins.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
    let mut held: Vec<Entry> = all.iter().filter(|e| e.pinned && e.done.is_none()).cloned().collect();
    held.sort_by_key(|e| pin_index.get(e.id.as_str()).copied().unwrap_or(usize::MAX));
    held
}
/// Everything in one list, the newest first. One that waits for an answer goes before everything else.
pub fn newest(all: &[Entry]) -> Vec<Entry> {
    let mut out: Vec<Entry> = all.iter().filter(|e| !e.pinned && e.done.is_none()).cloned().collect();
    out.sort_by(|a, b| (a.status != Status::Waiting).cmp(&(b.status != Status::Waiting)).then(b.updated.total_cmp(&a.updated)));
    nested(out)
}
/// The ones last used in the time asked for, in the order they come. A thread and its conversation stay together, and what is on its way,
/// needs the user or is open is never left out: a filter must not hide it.
pub fn within(rows: Vec<Entry>, since: super::marks::Since, now: f64, current: Option<&str>) -> Vec<Entry> {
    let Some(reach) = since.reach() else { return rows };
    rows.chunk_by(|_, next| next.under).filter(|g| g.iter().any(|e| now - e.updated <= reach || stays_visible(&e.status) || Some(e.id.as_str()) == current)).flatten().cloned().collect()
}
/// By how each one is: first what waits for the user, then what is on its way and what is new. Each goes by itself, also a thread.
pub fn by_state(all: &[Entry]) -> Vec<(&'static str, Vec<Entry>)> {
    let mut sorted: Vec<Entry> = all.iter().filter(|e| !e.pinned && e.done.is_none()).cloned().collect();
    sorted.sort_by(|a, b| b.updated.total_cmp(&a.updated));
    let mut out: Vec<(&'static str, Vec<Entry>)> = STATES.iter().map(|k| (*k, vec![])).collect();
    for e in sorted { out[match e.status { Status::Waiting => 0, Status::Working => 1, Status::Failed => 2, Status::Ready => 3, Status::Idle => 4 }].1.push(e); }
    out.retain(|g| !g.1.is_empty());
    out
}
/// The parts, by the key each is folded with, which no folder may have.
const STATES: [&str; 5] = ["part:waiting", "part:working", "part:failed", "part:ready", "part:rest"];
pub fn part_name(key: &str) -> &'static str {
    match key {
        "part:waiting" => t!("Esperan tu respuesta"), "part:working" => t!("En curso"), "part:failed" => t!("Con error"), "part:ready" => t!("Sin leer"), _ => t!("Terminadas"),
    }
}
/// The done/settled ones, the most recently settled first.
pub fn done(all: &[Entry]) -> Vec<Entry> {
    let mut out: Vec<Entry> = all.iter().filter(|e| e.done.is_some()).cloned().collect();
    out.sort_by(|a, b| b.done.unwrap_or(0.0).total_cmp(&a.done.unwrap_or(0.0)).then(b.updated.total_cmp(&a.updated)));
    out
}

/// Group active unpinned threads into custom sidebar folders plus remaining ungrouped threads.
pub fn by_folder(all: &[Entry], folders: &[super::marks::SidebarFolder]) -> (Vec<(String, String, Vec<Entry>)>, Vec<Entry>) {
    let mut active: Vec<Entry> = all.iter().filter(|e| !e.pinned && e.done.is_none()).cloned().collect();
    active.sort_by(|a, b| (a.status != Status::Waiting).cmp(&(b.status != Status::Waiting)).then(b.updated.total_cmp(&a.updated)));
    let mut grouped: Vec<(String, String, Vec<Entry>)> = folders.iter().map(|f| (f.id.clone(), f.name.clone(), Vec::new())).collect();
    let index: HashMap<&str, usize> = folders.iter().enumerate().map(|(i, f)| (f.id.as_str(), i)).collect();
    let mut rest = Vec::new();
    for e in active {
        if let Some(fid) = e.folder.as_deref().and_then(|id| index.get(id).copied()) {
            grouped[fid].2.push(e);
        } else {
            rest.push(e);
        }
    }
    for g in &mut grouped {
        g.2 = nested(std::mem::take(&mut g.2));
    }
    (grouped, nested(rest))
}
/// The page's parts: the open project first, the rest by the last time they were used, each in the order of `rank`.
pub fn parts(mut all: Vec<Entry>, open: Option<&str>, rank: impl Fn(&Entry) -> (u8, usize)) -> Vec<(Option<String>, Vec<Entry>)> {
    all.sort_by(|a, b| b.updated.total_cmp(&a.updated));
    let mut out: Vec<(Option<String>, Vec<Entry>)> = Vec::new();
    let mut by_project: HashMap<Option<String>, usize> = HashMap::new();
    for e in all {
        match by_project.get(&e.project).copied() {
            Some(i) => out[i].1.push(e),
            None => {
                let i = out.len();
                by_project.insert(e.project.clone(), i);
                out.push((e.project.clone(), vec![e]));
            }
        }
    }
    // With no folder open, the ones without a project are the open ones.
    out.sort_by_key(|g| g.0.as_deref() != open);
    for g in &mut out { g.1.sort_by_key(&rank); }
    out
}
/// Key in `State::tucked` for the pinned section, kept apart from project paths.
pub const PINS_TUCK: &str = "part:pins";
/// Still on its way: at work, or stopped until the user answers it.
pub fn under_way(status: &Status) -> bool { matches!(status, Status::Working | Status::Waiting) }
pub fn needs_attention(status: &Status) -> bool { matches!(status, Status::Waiting | Status::Failed) }
pub fn stays_visible(status: &Status) -> bool { under_way(status) || *status == Status::Failed }

/// Split only the presentation, never the saved order. Keep a thread with its parent, even across the cut.
/// Leave the current conversation in sight when opening it clears its error.
pub fn preview<'a>(rows: &'a [Entry], limit: usize, slack: usize, current: Option<&str>) -> (Vec<&'a Entry>, Vec<&'a Entry>) {
    if rows.len() <= limit.saturating_add(slack) { return (rows.iter().collect(), vec![]); }
    let mut first = Vec::new();
    let mut rest = Vec::new();
    for group in rows.chunk_by(|_, next| next.under) {
        if group.iter().any(|e| needs_attention(&e.status)) { first.extend(group); }
    }
    for group in rows.chunk_by(|_, next| next.under) {
        if group.iter().any(|e| needs_attention(&e.status)) { continue; }
        if first.len() < limit || group.iter().any(|e| Some(e.id.as_str()) == current) {
            first.extend(group);
        } else { rest.extend(group); }
    }
    (first, rest)
}
/// Under their projects: the open one first and then by the last time they were used. The pinned ones go on top of theirs.
pub fn groups(all: &[Entry], pins: &[String], order: &HashMap<String, Vec<String>>, open: Option<&str>, searching: bool) -> Vec<(Option<String>, Vec<Entry>)> {
    let mut out: Vec<(Option<String>, Vec<Entry>)> = Vec::new();
    let mut by_project: HashMap<Option<String>, usize> = HashMap::new();
    let mut sorted: Vec<&Entry> = all.iter().collect();
    sorted.sort_by(|a, b| b.updated.total_cmp(&a.updated));
    for e in sorted {
        let at = match by_project.get(&e.project).copied() {
            Some(i) => i,
            None => {
                let i = out.len();
                by_project.insert(e.project.clone(), i);
                out.push((e.project.clone(), vec![]));
                i
            }
        };
        if e.done.is_none() { out[at].1.push(e.clone()); }
    }
    let pin_index: HashMap<&str, usize> = pins.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
    for g in &mut out {
        let place = g.0.as_deref().unwrap_or("");
        let order_index: Option<HashMap<&str, usize>> = order.get(place).map(|o| o.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect());
        g.1.sort_by_key(|e| {
            if let Some(&pin) = pin_index.get(e.id.as_str()) { return (0, pin); }
            match order_index.as_ref().and_then(|o| o.get(e.id.as_str()).copied()) {
                Some(at) => (2, at),
                None => (1, 0),
            }
        });
        g.1 = nested(std::mem::take(&mut g.1));
    }
    // A project with everything done leaves, unless it is the open one.
    out.retain(|g| !g.1.is_empty() || (!searching && open.is_some() && g.0.as_deref() == open));
    if !searching && open.is_some() && !out.iter().any(|g| g.0.as_deref() == open) { out.push((open.map(Into::into), vec![])); }
    out.sort_by_key(|g| g.0.as_deref() != open);
    out
}
/// The workspaces: every folder with a conversation and the ones `kept`, though they have none, without the pinned ones, which have
/// their own place over them.
pub fn spaces(all: &[Entry], pins: &[String], order: &HashMap<String, Vec<String>>, open: Option<&str>, kept: &[String], by: super::marks::By) -> Vec<(Option<String>, Vec<Entry>)> {
    use super::marks::By;
    let mut out = groups(all, pins, order, open, false);
    out.retain(|g| g.0.is_some());
    for g in &mut out {
        g.1.retain(|e| !e.pinned);
        if by == By::Recent { continue; }
        for e in &mut g.1 { e.under = false; }
        g.1.sort_by(|a, b| {
            let turn = |e: &Entry| if by == By::State { match e.status { Status::Waiting => 0, Status::Working => 1, Status::Failed => 2, Status::Ready => 3, Status::Idle => 4 } } else { 0 };
            turn(a).cmp(&turn(b)).then(b.updated.total_cmp(&a.updated))
        });
        // By how each is, a thread goes by itself, as in `by_state`.
        if by == By::Date { g.1 = nested(std::mem::take(&mut g.1)); }
    }
    for path in kept { if !out.iter().any(|g| g.0.as_ref() == Some(path)) { out.push((Some(path.clone()), vec![])); } }
    out
}
/// Whether a conversation is found by what was written: its name, the one of its project or something said in it.
pub fn finds<'a>(query: &str, title: &str, project: Option<&str>, mut said: impl Iterator<Item = &'a str>) -> bool {
    let q = fold(query.trim());
    q.is_empty() || fold(title).contains(&q) || project.is_some() && fold(&place(project)).contains(&q) || said.any(|s| fold(s).contains(&q))
}
/// Whether somebody is found by their name alone.
pub fn called(name: &str, query: &str) -> bool { fold(name).contains(&fold(query.trim())) }
/// Without capitals or accents, as the Mac compares.
pub fn fold(text: &str) -> String {
    text.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'ä' => 'a', 'é' | 'è' | 'ë' => 'e', 'í' | 'ì' | 'ï' => 'i', 'ó' | 'ò' | 'ö' => 'o', 'ú' | 'ù' | 'ü' => 'u', c => c }).collect()
}
/// How long ago, in the few letters a list has room for.
pub fn ago(then: f64, now: f64) -> String {
    let s = (now - then).max(0.0);
    if s < 60.0 { return t!("ahora").into(); }
    if s < 3600.0 { return tf!("{} min", (s / 60.0) as u64); }
    if s < 86400.0 { return tf!("{} h", (s / 3600.0) as u64); }
    if s < 7.0 * 86400.0 { return tf!("{} d", (s / 86400.0) as u64); }
    let (_, month, day) = civil((then / 86400.0) as i64);
    bruh_lang::day_month(day, month)
}
/// How long ago, in words, as `.relative(presentation:.named)` says it. Under a day by the clock, over it by the
/// calendar, which is why `days` is worked out apart.
pub fn named(seconds: f64, days: i64) -> String {
    let s = seconds.max(0.0);
    if s < 1.0 { return t!("ahora").into(); }
    if s < 60.0 { return if s < 2.0 { t!("hace 1 segundo").into() } else { tf!("hace {n} segundos", n = s as i64) }; }
    let minutes = (s / 60.0).round() as i64;
    if minutes < 60 { return if minutes == 1 { t!("hace 1 minuto").into() } else { tf!("hace {n} minutos", n = minutes) }; }
    let hours = (s / 3600.0).round() as i64;
    if hours < 24 { return if hours == 1 { t!("hace 1 hora").into() } else { tf!("hace {n} horas", n = hours) }; }
    match days.max(1) {
        1 => t!("ayer").into(),
        2 => t!("anteayer").into(),
        d @ 3..=6 => tf!("hace {n} días", n = d),
        d @ 7..=25 => match (d + 4) / 7 { 1 => t!("la semana pasada").into(), w => tf!("hace {n} semanas", n = w) },
        d => match ((d as f64 + 12.0) / 30.44) as i64 {
            m @ ..=11 => if m <= 1 { t!("el mes pasado").into() } else { tf!("hace {n} meses", n = m) },
            _ => match ((d as f64 + 12.0) / 365.25) as i64 { ..=1 => t!("el año pasado").into(), y => tf!("hace {n} años", n = y) },
        },
    }
}
/// `named` for a moment, with the calendar of this computer.
pub fn since(then: f64, now: f64) -> String {
    let day = |t: f64| chrono::DateTime::from_timestamp(t as i64, 0).unwrap_or_default().with_timezone(&chrono::Local).date_naive();
    named(now - then, (day(now) - day(then)).num_days())
}
/// The piece of a conversation where every word appears, as `Conversation.match`: nothing to say when the title has them all.
pub fn snippet<'a>(query: &str, title: &str, said: impl DoubleEndedIterator<Item = &'a str>) -> Option<String> {
    let wanted = fold(query);
    let words: Vec<&str> = wanted.split_whitespace().collect();
    let Some(first) = words.first() else { return Some(String::new()) };
    let has = |text: &str| { let text = fold(text); words.iter().all(|w| text.contains(w)) };
    if has(title) { return Some(String::new()); }
    let found = said.rev().find(|t| has(t))?;
    let line: Vec<char> = found.split(['\n', '\r']).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ").chars().collect();
    // Folding keeps one letter for each, so a place in one is the same in the other.
    let flat: String = line.iter().map(|c| fold(&c.to_string()).chars().next().unwrap_or(*c)).collect();
    let at = flat.find(first).map(|b| flat[..b].chars().count());
    let Some(at) = at else { return Some(line.iter().take(110).collect()) };
    let start = at.saturating_sub(36);
    Some(format!("{}{}", if start == 0 { "" } else { "…" }, line[start..].iter().take(110).collect::<String>()))
}
/// The date of a day counted from 1970.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = ((doy - (153 * mp + 2) / 5 + 1) as u32, if mp < 10 { mp + 3 } else { mp - 9 } as u32);
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}
/// Which of `count` colours the tile of a project with no picture of its own gets: the same name, always the same one.
pub fn tone(name: &str, count: usize) -> usize {
    (name.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193)) as usize) % count.max(1)
}
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let letters: String = if words.len() > 1 { words.iter().take(2).filter_map(|w| w.chars().next()).collect() } else { name.chars().filter(|c| c.is_alphanumeric()).take(2).collect() };
    letters.to_uppercase()
}
