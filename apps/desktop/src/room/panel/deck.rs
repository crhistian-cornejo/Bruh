//! Right-sidebar workspace state modeled after Capy's pane system (`ThreadPaneHost` / `PaneTabStrip` / `TileSurface`):
//! each conversation or agent keeps its own tab list, optional side-by-side or stacked split pane, closed-tab history,
//! expand/restore state, and collapsed launcher sections.
use crate::room::Side;
use gpui::{Bounds, Entity, Pixels, ScrollHandle};
use gpui_component::input::InputState;
use serde::{Deserialize, Serialize};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
};

/// Maximum closed tabs remembered per conversation/agent for "Reopen closed tab".
const MAX_CLOSED: usize = 20;

/// Split orientation between primary and secondary panes inside the right sidebar.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    /// Side by side (`Split right`).
    #[default]
    Horizontal,
    /// Stacked top and bottom (`Split down`).
    Vertical,
}

/// Serializable descriptor of a persistent right-sidebar tab (modeled on Capy's `thread-pane-v2`).
/// Unknown future variants deserialize cleanly to `NewTab` so saved files never break across versions.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SavedTab {
    #[default]
    NewTab,
    Changes,
    Pulls,
    Pull {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        number: Option<u64>,
    },
    Threads,
    Files,
    File {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<PathBuf>,
    },
    Library,
    Web,
    Terminal,
    Tasks,
    Aside,
    Simulator,
    Computer,
    Canvas,
    #[serde(other)]
    Unknown,
}

impl SavedTab {
    fn from_tab(tab: &Tab) -> Option<Self> {
        Some(match tab {
            Tab::NewTab => Self::NewTab,
            Tab::Changes => Self::Changes,
            Tab::Pulls => Self::Pulls,
            Tab::Pull { number } => Self::Pull { number: *number },
            Tab::Threads => Self::Threads,
            Tab::Files => Self::Files,
            Tab::File(path) => Self::File { path: path.clone() },
            Tab::Library => Self::Library,
            Tab::Web => Self::Web,
            Tab::Terminal(_) => Self::Terminal,
            Tab::Tasks => Self::Tasks,
            Tab::Aside => Self::Aside,
            Tab::Simulator => Self::Simulator,
            Tab::Computer => Self::Computer,
            Tab::Canvas => Self::Canvas,
            // Live subagent inspection is transient across restarts.
            Tab::Subagent { .. } => return None,
        })
    }

    fn into_tab(self) -> Tab {
        match self {
            Self::NewTab | Self::Unknown => Tab::NewTab,
            Self::Changes => Tab::Changes,
            Self::Pulls => Tab::Pulls,
            Self::Pull { number } => Tab::Pull { number },
            Self::Threads => Tab::Threads,
            Self::Files => Tab::Files,
            Self::File { path } => Tab::File(path),
            Self::Library => Tab::Library,
            Self::Web => Tab::Web,
            Self::Terminal => Tab::Terminal(None),
            Self::Tasks => Tab::Tasks,
            Self::Aside => Tab::Aside,
            Self::Simulator => Tab::Simulator,
            Self::Computer => Tab::Computer,
            Self::Canvas => Tab::Canvas,
        }
    }
}

/// Serializable pane strip (ordered tabs + active index).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedPane {
    pub tabs: Vec<SavedTab>,
    pub active: usize,
}

/// Serializable split pane attached alongside primary.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedSplit {
    pub axis: Axis,
    pub ratio: f32,
    pub pane: SavedPane,
}

/// Persisted independent right-sidebar state for one conversation, group, or Captain/agent.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedWorkspace {
    /// Whether this thread/captain left its right sidebar open (`true`) or closed (`false`).
    pub open: bool,
    pub primary: SavedPane,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary: Option<SavedSplit>,
    /// `0` = primary pane, `1` = secondary pane.
    pub focused: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub folded: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub expanded_sections: Vec<String>,
    /// Per-thread/captain independent right-sidebar width when resized by hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
}

impl SavedWorkspace {
    /// Active `Side` represented by this saved workspace when open.
    pub fn active_side(&self) -> Side {
        let pane = if self.focused == 1 {
            self.secondary.as_ref().map(|s| &s.pane).unwrap_or(&self.primary)
        } else {
            &self.primary
        };
        pane.tabs
            .get(pane.active)
            .or_else(|| pane.tabs.first())
            .cloned()
            .unwrap_or(SavedTab::NewTab)
            .into_tab()
            .side()
    }
}

/// What a single tab in the right sidebar displays.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Tab {
    /// Capy's `+ New tab` dynamic launcher (search + responsive quick strip + live sections + More).
    NewTab,
    /// Code diffs and git review (`Side::Changes`).
    Changes,
    /// Project pull requests list (`Side::Pulls`).
    Pulls,
    /// Pull request detail (`Side::Pull`).
    Pull { number: Option<u64> },
    /// Agent conversations or child threads (`Side::Threads`).
    Threads,
    /// Project file tree (`Side::Files`).
    Files,
    /// Conversation outputs or an opened file (`Side::File`).
    File(Option<PathBuf>),
    /// Project documents library (`Side::Library`).
    Library,
    /// Embedded browser (`Side::Web`).
    Web,
    /// Embedded terminal session (`Side::Terminal`; each shell session gets its own top-level tab).
    Terminal(Option<u64>),
    /// Background commands (`Side::Tasks`).
    Tasks,
    /// Side question thread (`Side::Aside`).
    Aside,
    /// Mobile simulator (`Side::Simulator`).
    Simulator,
    /// Virtual desktop (`Side::Computer`).
    Computer,
    /// Interactive canvas (`Side::Canvas`).
    Canvas,
    /// Live or historical subagent inspector inside a right-sidebar tab (`Side::Subagent`).
    Subagent { id: String, name: String },
}

impl Tab {
    /// Corresponding `Side` enum variant kept in sync with `Room::side`.
    pub fn side(&self) -> Side {
        match self {
            Tab::NewTab => Side::Home,
            Tab::Changes => Side::Changes,
            Tab::Pulls => Side::Pulls,
            Tab::Pull { .. } => Side::Pull,
            Tab::Threads => Side::Threads,
            Tab::Files => Side::Files,
            Tab::File(_) => Side::File,
            Tab::Library => Side::Library,
            Tab::Web => Side::Web,
            Tab::Terminal(_) => Side::Terminal,
            Tab::Tasks => Side::Tasks,
            Tab::Aside => Side::Aside,
            Tab::Simulator => Side::Simulator,
            Tab::Computer => Side::Computer,
            Tab::Canvas => Side::Canvas,
            Tab::Subagent { .. } => Side::Subagent,
        }
    }

    /// Build a tab from a `Side` plus optional contextual payload.
    pub fn from_side(
        side: Side,
        file: Option<PathBuf>,
        pull: Option<u64>,
        subagent: Option<(String, String)>,
        terminal: Option<u64>,
    ) -> Option<Tab> {
        Some(match side {
            Side::Home => Tab::NewTab,
            Side::Changes => Tab::Changes,
            Side::Pulls => Tab::Pulls,
            Side::Pull => Tab::Pull { number: pull },
            Side::Threads => Tab::Threads,
            Side::Files => Tab::Files,
            Side::File => Tab::File(file),
            Side::Library => Tab::Library,
            Side::Web => Tab::Web,
            Side::Terminal => Tab::Terminal(terminal),
            Side::Tasks => Tab::Tasks,
            Side::Aside => Tab::Aside,
            Side::Simulator => Tab::Simulator,
            Side::Computer => Tab::Computer,
            Side::Canvas => Tab::Canvas,
            Side::Subagent => {
                let (id, name) = subagent?;
                Tab::Subagent { id, name }
            }
            Side::Settings | Side::Routines => return None,
        })
    }

    /// Native or single-instance views that must not be mounted twice simultaneously across split panes.
    pub fn singleton(&self) -> bool {
        !matches!(self, Tab::NewTab | Tab::File(Some(_)) | Tab::Terminal(Some(_)) | Tab::Subagent { .. })
    }

    /// Whether two tabs represent the same view (used for deduplication when opening).
    pub fn same_target(&self, other: &Tab) -> bool {
        match (self, other) {
            (Tab::NewTab, Tab::NewTab) => true,
            (Tab::Pull { .. }, Tab::Pull { .. }) => true,
            (Tab::File(Some(a)), Tab::File(Some(b))) => a == b,
            (Tab::File(None), Tab::File(None)) => true,
            (Tab::Terminal(Some(a)), Tab::Terminal(Some(b))) => a == b,
            (Tab::Terminal(None), Tab::Terminal(_)) | (Tab::Terminal(_), Tab::Terminal(None)) => true,
            (Tab::Subagent { id: a, .. }, Tab::Subagent { id: b, .. }) => a == b,
            _ => self == other,
        }
    }

    /// Icon name in Bruh's icon set.
    pub fn icon(&self) -> &'static str {
        match self {
            Tab::NewTab => "plus",
            Tab::Changes => "diff",
            Tab::Pulls | Tab::Pull { .. } => "git-pull-request",
            Tab::Threads => "git-fork",
            Tab::Files => "folder",
            Tab::File(_) => "doc.richtext",
            Tab::Library => "files",
            Tab::Web => "globe",
            Tab::Terminal(_) => "square-terminal",
            Tab::Tasks => "activity",
            Tab::Aside => "messages-square",
            Tab::Simulator => "smartphone",
            Tab::Computer => "monitor",
            Tab::Canvas => "shapes",
            Tab::Subagent { .. } => "users",
        }
    }

    /// Human-readable label shown on the tab pill.
    pub fn title(&self) -> String {
        match self {
            Tab::NewTab => t!("Nueva pestaña").into(),
            Tab::Changes => t!("Cambios").into(),
            Tab::Pulls => t!("Pull requests").into(),
            Tab::Pull { number: Some(n) } => format!("#{n}"),
            Tab::Pull { number: None } => t!("Pull request").into(),
            Tab::Threads => t!("Hilos").into(),
            Tab::Files => t!("Archivos").into(),
            Tab::File(Some(path)) => path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| t!("Resultados").into()),
            Tab::File(None) => t!("Resultados").into(),
            Tab::Library => t!("Documentos").into(),
            Tab::Web => t!("Navegador").into(),
            Tab::Terminal(_) => t!("Terminal").into(),
            Tab::Tasks => t!("Tareas").into(),
            Tab::Aside => t!("Al margen").into(),
            Tab::Simulator => t!("Simulador").into(),
            Tab::Computer => t!("Computadora").into(),
            Tab::Canvas => t!("Lienzo").into(),
            Tab::Subagent { name, .. } => name.clone(),
        }
    }
}

/// One open tab inside a pane group.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TabEntry {
    pub id: u64,
    pub tab: Tab,
}

/// A pane holding an ordered strip of tabs and an active index.
#[derive(Clone, Debug)]
pub struct PaneGroup {
    pub tabs: Vec<TabEntry>,
    pub active: usize,
}

impl PaneGroup {
    pub fn active_entry(&self) -> Option<&TabEntry> {
        self.tabs.get(self.active)
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.active_entry().map(|e| &e.tab)
    }

    fn clamp_active(&mut self) {
        if self.tabs.is_empty() {
            self.active = 0;
        } else if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
    }
}

/// Result of closing one or more tabs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CloseOutcome {
    /// Panel stays open with this tab active in the focused pane.
    Stay(Tab),
    /// The last remaining tab in the panel was closed, so the panel should close.
    ClosePanel,
}

/// Per-thread / per-agent right-sidebar layout (tabs, split pane, expand state, closed history).
#[derive(Clone, Debug)]
pub struct Workspace {
    pub primary: PaneGroup,
    pub secondary: Option<(Axis, f32, PaneGroup)>,
    /// `0` = primary pane, `1` = secondary pane.
    pub focused: usize,
    /// When `Some(idx)`, that pane expands to fill the main window area.
    pub expanded: Option<usize>,
    /// Recently closed non-NewTab tabs (LIFO).
    pub closed: Vec<Tab>,
    /// Launcher sections folded by the user (e.g. `"more"`, `"needs"`, `"working"`, `"pulls"`).
    pub folded: HashSet<String>,
    /// Launcher sections whose preview limit is expanded ("Show more").
    pub expanded_sections: HashSet<String>,
    next_id: u64,
}

impl Default for Workspace {
    fn default() -> Self {
        let mut ws = Self {
            primary: PaneGroup { tabs: Vec::new(), active: 0 },
            secondary: None,
            focused: 0,
            expanded: None,
            closed: Vec::new(),
            folded: HashSet::new(),
            expanded_sections: HashSet::new(),
            next_id: 1,
        };
        let first = ws.make_entry(Tab::NewTab);
        ws.primary.tabs.push(first);
        ws
    }
}

impl Workspace {
    fn make_entry(&mut self, tab: Tab) -> TabEntry {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        TabEntry { id, tab }
    }

    pub fn pane(&self, idx: usize) -> Option<&PaneGroup> {
        match idx {
            0 => Some(&self.primary),
            1 => self.secondary.as_ref().map(|(_, _, p)| p),
            _ => None,
        }
    }

    pub fn pane_mut(&mut self, idx: usize) -> Option<&mut PaneGroup> {
        match idx {
            0 => Some(&mut self.primary),
            1 => self.secondary.as_mut().map(|(_, _, p)| p),
            _ => None,
        }
    }

    pub fn focused_pane(&self) -> usize {
        if self.secondary.is_some() && self.focused == 1 { 1 } else { 0 }
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.pane(self.focused_pane()).and_then(PaneGroup::active_tab)
    }

    pub fn has_split(&self) -> bool {
        self.secondary.is_some()
    }

    pub fn push_closed(&mut self, tab: Tab) {
        if tab == Tab::NewTab {
            return;
        }
        self.closed.retain(|t| !t.same_target(&tab));
        self.closed.push(tab);
        if self.closed.len() > MAX_CLOSED {
            self.closed.remove(0);
        }
    }

    /// Open a tab inside `pane_idx`:
    /// - If the same tab is already open in `pane_idx`, select it (and remove any blank active `NewTab`).
    /// - If it's a singleton already open in the *other* pane, focus that other pane on it.
    /// - If the active tab in `pane_idx` is `Tab::NewTab`, replace it in place.
    /// - Otherwise insert right after the active tab and activate it.
    pub fn open_tab(&mut self, pane_idx: usize, tab: Tab) -> Tab {
        let pane_idx = if pane_idx == 1 && self.secondary.is_some() { 1 } else { 0 };
        if tab == Tab::NewTab {
            return self.open_new_tab(pane_idx);
        }

        // 1. Already open in target pane?
        if let Some(pos) = self.pane(pane_idx).and_then(|p| p.tabs.iter().position(|e| e.tab.same_target(&tab))) {
            let replacing_blank = self.pane(pane_idx).and_then(PaneGroup::active_tab) == Some(&Tab::NewTab);
            if let Some(p) = self.pane_mut(pane_idx) {
                p.tabs[pos].tab = tab.clone();
                if replacing_blank && p.tabs.len() > 1 {
                    let blank_idx = p.active;
                    p.tabs.remove(blank_idx);
                    p.active = if blank_idx < pos { pos - 1 } else { pos };
                } else {
                    p.active = pos;
                }
            }
            self.focused = pane_idx;
            return tab;
        }

        // 2. Singleton already open in the sibling pane? Focus that pane so native views never mount twice.
        if tab.singleton() && self.secondary.is_some() {
            let other = 1 - pane_idx;
            if let Some(pos) = self.pane(other).and_then(|p| p.tabs.iter().position(|e| e.tab.same_target(&tab))) {
                if let Some(p) = self.pane_mut(other) {
                    p.tabs[pos].tab = tab.clone();
                    p.active = pos;
                }
                self.focused = other;
                return tab;
            }
        }

        // 3. Replace active `NewTab` in place, or insert right after active tab.
        let entry = self.make_entry(tab.clone());
        if let Some(p) = self.pane_mut(pane_idx) {
            if p.active_tab() == Some(&Tab::NewTab) {
                p.tabs[p.active] = entry;
            } else {
                let at = (p.active + 1).min(p.tabs.len());
                p.tabs.insert(at, entry);
                p.active = at;
            }
        }
        self.focused = pane_idx;
        tab
    }

    /// Focus an existing `NewTab` in `pane_idx`, or append a new one and activate it.
    pub fn open_new_tab(&mut self, pane_idx: usize) -> Tab {
        let pane_idx = if pane_idx == 1 && self.secondary.is_some() { 1 } else { 0 };
        if let Some(pos) = self.pane(pane_idx).and_then(|p| p.tabs.iter().position(|e| e.tab == Tab::NewTab)) {
            if let Some(p) = self.pane_mut(pane_idx) {
                p.active = pos;
            }
            self.focused = pane_idx;
            return Tab::NewTab;
        }
        let entry = self.make_entry(Tab::NewTab);
        if let Some(p) = self.pane_mut(pane_idx) {
            p.tabs.push(entry);
            p.active = p.tabs.len() - 1;
        }
        self.focused = pane_idx;
        Tab::NewTab
    }

    /// Activate an existing tab by entry id.
    pub fn select_tab(&mut self, pane_idx: usize, tab_id: u64) -> Option<Tab> {
        let pane_idx = if pane_idx == 1 && self.secondary.is_some() { 1 } else { 0 };
        let pos = self.pane(pane_idx)?.tabs.iter().position(|e| e.id == tab_id)?;
        let p = self.pane_mut(pane_idx)?;
        p.active = pos;
        let tab = p.tabs[pos].tab.clone();
        self.focused = pane_idx;
        Some(tab)
    }

    /// Close a single tab by entry id. Collapses split panes when emptied, or signals panel close.
    pub fn close_tab(&mut self, pane_idx: usize, tab_id: u64) -> CloseOutcome {
        let pane_idx = if pane_idx == 1 && self.secondary.is_some() { 1 } else { 0 };
        let removed = self.pane_mut(pane_idx).and_then(|p| {
            let pos = p.tabs.iter().position(|e| e.id == tab_id)?;
            let entry = p.tabs.remove(pos);
            if pos < p.active {
                p.active = p.active.saturating_sub(1);
            }
            p.clamp_active();
            Some(entry.tab)
        });
        if let Some(tab) = removed {
            self.push_closed(tab);
        }
        self.settle_empty_panes()
    }

    /// Close all tabs in `pane_idx` except `keep_id`.
    pub fn close_others(&mut self, pane_idx: usize, keep_id: u64) -> CloseOutcome {
        let pane_idx = if pane_idx == 1 && self.secondary.is_some() { 1 } else { 0 };
        let mut dropped = Vec::new();
        if let Some(p) = self.pane_mut(pane_idx) {
            p.tabs.retain(|e| {
                if e.id == keep_id {
                    true
                } else {
                    dropped.push(e.tab.clone());
                    false
                }
            });
            p.clamp_active();
        }
        for tab in dropped {
            self.push_closed(tab);
        }
        self.focused = pane_idx;
        self.settle_empty_panes()
    }

    /// Close all tabs to the left of `target_id` in `pane_idx`.
    pub fn close_left(&mut self, pane_idx: usize, target_id: u64) -> CloseOutcome {
        let pane_idx = if pane_idx == 1 && self.secondary.is_some() { 1 } else { 0 };
        let mut dropped = Vec::new();
        if let Some(p) = self.pane_mut(pane_idx) {
            if let Some(pos) = p.tabs.iter().position(|e| e.id == target_id) {
                for entry in p.tabs.drain(0..pos) {
                    dropped.push(entry.tab);
                }
                p.active = p.active.saturating_sub(pos);
                p.clamp_active();
            }
        }
        for tab in dropped {
            self.push_closed(tab);
        }
        self.settle_empty_panes()
    }

    /// Close all tabs to the right of `target_id` in `pane_idx`.
    pub fn close_right(&mut self, pane_idx: usize, target_id: u64) -> CloseOutcome {
        let pane_idx = if pane_idx == 1 && self.secondary.is_some() { 1 } else { 0 };
        let mut dropped = Vec::new();
        if let Some(p) = self.pane_mut(pane_idx) {
            if let Some(pos) = p.tabs.iter().position(|e| e.id == target_id) {
                if pos + 1 < p.tabs.len() {
                    for entry in p.tabs.drain(pos + 1..) {
                        dropped.push(entry.tab);
                    }
                    p.clamp_active();
                }
            }
        }
        for tab in dropped {
            self.push_closed(tab);
        }
        self.settle_empty_panes()
    }

    /// Close every tab in `pane_idx`.
    pub fn close_all(&mut self, pane_idx: usize) -> CloseOutcome {
        let pane_idx = if pane_idx == 1 && self.secondary.is_some() { 1 } else { 0 };
        let dropped: Vec<Tab> = self
            .pane_mut(pane_idx)
            .map(|p| {
                p.active = 0;
                p.tabs.drain(..).map(|e| e.tab).collect()
            })
            .unwrap_or_default();
        for tab in dropped {
            self.push_closed(tab);
        }
        self.settle_empty_panes()
    }

    fn settle_empty_panes(&mut self) -> CloseOutcome {
        if let Some((_, _, sec)) = &self.secondary {
            if sec.tabs.is_empty() {
                self.secondary = None;
                if self.focused == 1 {
                    self.focused = 0;
                }
                if self.expanded == Some(1) {
                    self.expanded = None;
                }
            }
        }
        if self.primary.tabs.is_empty() {
            if let Some((_, _, sec)) = self.secondary.take() {
                self.primary = sec;
                self.focused = 0;
                if self.expanded == Some(1) {
                    self.expanded = Some(0);
                }
            } else {
                // Re-seed with a fresh `+ New tab` so reopening the panel starts cleanly on the launcher.
                let blank = self.make_entry(Tab::NewTab);
                self.primary.tabs.push(blank);
                self.primary.active = 0;
                self.focused = 0;
                self.expanded = None;
                return CloseOutcome::ClosePanel;
            }
        }
        let active = self.active_tab().cloned().unwrap_or(Tab::NewTab);
        CloseOutcome::Stay(active)
    }

    /// Split a tab into a side-by-side or stacked sibling pane (Capy's `Split right` / `Split down`).
    pub fn split_tab(&mut self, from_pane: usize, tab_id: u64, axis: Axis) -> Tab {
        let from_pane = if from_pane == 1 && self.secondary.is_some() { 1 } else { 0 };
        self.expanded = None;

        // Already split: update axis and move tab across if source has multiple tabs.
        if self.secondary.is_some() {
            if let Some((cur_axis, _, _)) = &mut self.secondary {
                *cur_axis = axis;
            }
            let can_move = self.pane(from_pane).is_some_and(|p| p.tabs.len() > 1);
            if can_move {
                if let Some(moved) = self.pane_mut(from_pane).and_then(|p| {
                    let pos = p.tabs.iter().position(|e| e.id == tab_id)?;
                    let e = p.tabs.remove(pos);
                    if pos < p.active {
                        p.active = p.active.saturating_sub(1);
                    }
                    p.clamp_active();
                    Some(e)
                }) {
                    let target = 1 - from_pane;
                    let tab = moved.tab.clone();
                    if let Some(dst) = self.pane_mut(target) {
                        dst.tabs.push(moved);
                        dst.active = dst.tabs.len() - 1;
                    }
                    self.focused = target;
                    return tab;
                }
            }
            return self.active_tab().cloned().unwrap_or(Tab::NewTab);
        }

        // Single pane -> create secondary pane.
        let count = self.primary.tabs.len();
        if count > 1 {
            if let Some(pos) = self.primary.tabs.iter().position(|e| e.id == tab_id) {
                let moved = self.primary.tabs.remove(pos);
                if pos < self.primary.active {
                    self.primary.active = self.primary.active.saturating_sub(1);
                }
                self.primary.clamp_active();
                let tab = moved.tab.clone();
                self.secondary = Some((axis, 0.5, PaneGroup { tabs: vec![moved], active: 0 }));
                self.focused = 1;
                return tab;
            }
        }

        // Only one tab in primary: keep it in primary and open `+ New tab` in secondary so the user picks what goes beside it.
        let fresh = self.make_entry(Tab::NewTab);
        self.secondary = Some((axis, 0.5, PaneGroup { tabs: vec![fresh], active: 0 }));
        self.focused = 1;
        Tab::NewTab
    }

    /// Reopen the most recently closed tab in `pane_idx`.
    pub fn reopen_closed(&mut self, pane_idx: usize) -> Option<Tab> {
        let tab = self.closed.pop()?;
        Some(self.open_tab(pane_idx, tab))
    }

    /// Toggle Capy's expand/restore (`⤢` / `⤡`) for a pane.
    pub fn toggle_expand(&mut self, pane_idx: usize) {
        let pane_idx = if pane_idx == 1 && self.secondary.is_some() { 1 } else { 0 };
        if self.expanded == Some(pane_idx) {
            self.expanded = None;
        } else {
            self.focused = pane_idx;
            self.expanded = Some(pane_idx);
        }
    }

    /// Update split divider fraction (clamped so neither pane collapses).
    pub fn set_ratio(&mut self, ratio: f32) {
        if let Some((_, r, _)) = &mut self.secondary {
            *r = ratio.clamp(0.22, 0.78);
        }
    }

    /// Sync an external `Room::side` change (shortcuts, citation clicks, `show_web`, puppet commands).
    pub fn sync_side(
        &mut self,
        side: Side,
        file: Option<PathBuf>,
        pull: Option<u64>,
        subagent: Option<(String, String)>,
        terminal: Option<u64>,
    ) {
        let Some(target) = Tab::from_side(side, file, pull, subagent, terminal) else { return };
        if self.active_tab().is_some_and(|cur| cur.same_target(&target)) {
            // Update metadata (e.g. pull number or file path) on the already-active tab.
            let idx = self.focused_pane();
            if let Some(p) = self.pane_mut(idx) {
                if let Some(entry) = p.tabs.get_mut(p.active) {
                    entry.tab = target;
                }
            }
            return;
        }
        let pane = self.focused_pane();
        self.open_tab(pane, target);
    }

    /// Whether a collapsible section in `+ New tab` is currently folded.
    pub fn is_folded(&self, section: &str) -> bool {
        self.folded.contains(section)
    }

    pub fn toggle_folded(&mut self, section: &str) {
        if !self.folded.remove(section) {
            self.folded.insert(section.to_owned());
        }
    }

    pub fn is_section_expanded(&self, section: &str) -> bool {
        self.expanded_sections.contains(section)
    }

    pub fn toggle_section_expanded(&mut self, section: &str) {
        if !self.expanded_sections.remove(section) {
            self.expanded_sections.insert(section.to_owned());
        }
    }

    /// Snapshot persistent workspace state (skipping ephemeral closed stack, expand zoom, and transient subagents).
    pub fn to_saved(&self, open: bool, width: Option<f32>) -> SavedWorkspace {
        let save_pane = |p: &PaneGroup| -> SavedPane {
            let mut tabs = Vec::with_capacity(p.tabs.len());
            let mut active = 0usize;
            for (i, entry) in p.tabs.iter().enumerate() {
                if let Some(st) = SavedTab::from_tab(&entry.tab) {
                    if i == p.active {
                        active = tabs.len();
                    }
                    tabs.push(st);
                }
            }
            if tabs.is_empty() {
                tabs.push(SavedTab::NewTab);
                active = 0;
            } else if active >= tabs.len() {
                active = tabs.len() - 1;
            }
            SavedPane { tabs, active }
        };
        let primary = save_pane(&self.primary);
        let secondary = self.secondary.as_ref().and_then(|(axis, ratio, p)| {
            let mut tabs = Vec::with_capacity(p.tabs.len());
            let mut active = 0usize;
            for (i, entry) in p.tabs.iter().enumerate() {
                if let Some(st) = SavedTab::from_tab(&entry.tab) {
                    if i == p.active {
                        active = tabs.len();
                    }
                    tabs.push(st);
                }
            }
            if tabs.is_empty() {
                return None;
            }
            if active >= tabs.len() {
                active = tabs.len() - 1;
            }
            Some(SavedSplit {
                axis: *axis,
                ratio: (ratio.clamp(0.22, 0.78) * 1000.0).round() / 1000.0,
                pane: SavedPane { tabs, active },
            })
        });
        let mut folded: Vec<String> = self.folded.iter().cloned().collect();
        folded.sort();
        let mut expanded_sections: Vec<String> = self.expanded_sections.iter().cloned().collect();
        expanded_sections.sort();
        SavedWorkspace {
            open,
            primary,
            secondary: secondary.clone(),
            focused: if secondary.is_some() && self.focused == 1 { 1 } else { 0 },
            folded,
            expanded_sections,
            width: width.map(|w| w.round()),
        }
    }

    /// Reconstruct a live workspace from its persisted snapshot (clamping indices and split ratio safely).
    pub fn from_saved(saved: &SavedWorkspace) -> Self {
        let mut next_id = 1u64;
        let mut load_pane = |sp: &SavedPane| -> PaneGroup {
            let mut tabs = Vec::with_capacity(sp.tabs.len().max(1));
            for st in &sp.tabs {
                let id = next_id;
                next_id = next_id.wrapping_add(1).max(1);
                tabs.push(TabEntry { id, tab: st.clone().into_tab() });
            }
            if tabs.is_empty() {
                let id = next_id;
                next_id = next_id.wrapping_add(1).max(1);
                tabs.push(TabEntry { id, tab: Tab::NewTab });
            }
            let active = sp.active.min(tabs.len() - 1);
            PaneGroup { tabs, active }
        };
        let primary = load_pane(&saved.primary);
        let secondary = saved.secondary.as_ref().and_then(|sec| {
            if sec.pane.tabs.is_empty() {
                return None;
            }
            let ratio = if sec.ratio.is_finite() && sec.ratio > 0.0 {
                sec.ratio.clamp(0.22, 0.78)
            } else {
                0.5
            };
            Some((sec.axis, ratio, load_pane(&sec.pane)))
        });
        let focused = if secondary.is_some() && saved.focused == 1 { 1 } else { 0 };
        Self {
            primary,
            secondary,
            focused,
            expanded: None,
            closed: Vec::new(),
            folded: saved.folded.iter().cloned().collect(),
            expanded_sections: saved.expanded_sections.iter().cloned().collect(),
            next_id,
        }
    }
}

/// Global right-sidebar controller stored inside `sides::State`.
#[derive(Default)]
pub struct Deck {
    /// Per-thread / per-agent workspaces keyed by `Room::whose()`.
    pub workspaces: HashMap<String, Workspace>,
    /// Independent search inputs for primary (0) and secondary (1) `+ New tab` launchers so split panes never share an InputState.
    pub search: [Option<Entity<InputState>>; 2],
    /// Language last applied to each pane's search input placeholder.
    pub search_lang: [Option<bruh_lang::Lang>; 2],
    /// Whether each pane's search input placeholder is currently Captain-oriented.
    pub search_captain: [Option<bool>; 2],
    /// Horizontal tab-strip scroll handles for primary (0) and secondary (1) panes.
    pub strip_scroll: [ScrollHandle; 2],
    /// Last `(active_idx, tab_count, strip_width_px)` per pane so newly selected tabs or panel resizes auto-reveal the active tab.
    pub strip_state: [(Option<usize>, usize, i32); 2],
    /// Pending tab index to reveal from under the faded edges of each pane's tab strip.
    pub strip_wants: [Rc<Cell<Option<usize>>>; 2],
    /// Split container bounds (for dragging the split divider).
    pub split_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// Active drag on the split divider inside the right panel.
    pub resizing_split: bool,
    /// Active subagent inspected via `Side::Subagent` (id, name).
    pub subagent: Option<(String, String)>,
}

impl Deck {
    pub fn of(&self, who: &str) -> Option<&Workspace> {
        self.workspaces.get(who)
    }

    pub fn of_mut(&mut self, who: &str) -> &mut Workspace {
        self.workspaces.entry(who.to_owned()).or_default()
    }

    pub fn expanded_for(&self, who: &str) -> Option<usize> {
        self.workspaces.get(who).and_then(|w| w.expanded)
    }

    pub fn split_axis(&self, who: &str) -> Option<Axis> {
        self.workspaces.get(who).and_then(|w| w.secondary.as_ref().map(|(a, _, _)| *a))
    }

    /// Whether `side` is currently the active tab in either the primary or secondary split pane for `who`.
    pub fn is_side_visible(&self, who: &str, side: Side) -> bool {
        let Some(ws) = self.workspaces.get(who) else { return false };
        ws.primary.active_tab().is_some_and(|t| t.side() == side)
            || ws.secondary.as_ref().is_some_and(|(_, _, p)| p.active_tab().is_some_and(|t| t.side() == side))
    }

    /// Hydrate per-thread and per-captain workspaces loaded from disk without clobbering any already edited in memory.
    pub fn hydrate(&mut self, saved: &HashMap<String, SavedWorkspace>) {
        for (who, snap) in saved {
            self.workspaces.entry(who.clone()).or_insert_with(|| Workspace::from_saved(snap));
        }
    }

    /// Transfer a brand-new conversation's workspace when it receives its persistent id.
    pub fn born(&mut self, id: &str) {
        if let Some(ws) = self.workspaces.remove(crate::own::NEW) {
            self.workspaces.insert(id.to_owned(), ws);
        }
    }

    /// Drop workspaces whose conversation or agent was deleted.
    pub fn retain(&mut self, stays: impl Fn(&str) -> bool) {
        self.workspaces.retain(|who, _| stays(who));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_from_new_tab_replaces_it_in_place() {
        let mut ws = Workspace::default();
        assert_eq!(ws.primary.tabs.len(), 1);
        assert_eq!(ws.active_tab(), Some(&Tab::NewTab));

        ws.open_tab(0, Tab::Terminal(Some(1)));
        assert_eq!(ws.primary.tabs.len(), 1);
        assert_eq!(ws.active_tab(), Some(&Tab::Terminal(Some(1))));

        // Opening another tab appends next to it.
        ws.open_tab(0, Tab::Web);
        assert_eq!(ws.primary.tabs.len(), 2);
        assert_eq!(ws.primary.active, 1);
        assert_eq!(ws.active_tab(), Some(&Tab::Web));

        // Clicking + adds a single NewTab; clicking + again focuses it without duplicating.
        ws.open_new_tab(0);
        assert_eq!(ws.primary.tabs.len(), 3);
        assert_eq!(ws.active_tab(), Some(&Tab::NewTab));
        ws.open_new_tab(0);
        assert_eq!(ws.primary.tabs.len(), 3);

        // Picking an already-open tab from NewTab focuses it and removes the blank NewTab.
        ws.open_tab(0, Tab::Terminal(Some(1)));
        assert_eq!(ws.primary.tabs.len(), 2);
        assert_eq!(ws.active_tab(), Some(&Tab::Terminal(Some(1))));
    }

    #[test]
    fn closing_tabs_tracks_history_and_closes_panel_when_last_goes() {
        let mut ws = Workspace::default();
        ws.open_tab(0, Tab::Changes);
        ws.open_tab(0, Tab::Terminal(Some(1)));
        let term_id = ws.primary.tabs[1].id;

        assert_eq!(ws.close_tab(0, term_id), CloseOutcome::Stay(Tab::Changes));
        assert_eq!(ws.closed, vec![Tab::Terminal(Some(1))]);

        let ch_id = ws.primary.tabs[0].id;
        assert_eq!(ws.close_tab(0, ch_id), CloseOutcome::ClosePanel);
        assert_eq!(ws.closed, vec![Tab::Terminal(Some(1)), Tab::Changes]);
        // Re-seeded cleanly with NewTab for next open.
        assert_eq!(ws.active_tab(), Some(&Tab::NewTab));

        // Reopen restores LIFO.
        assert_eq!(ws.reopen_closed(0), Some(Tab::Changes));
        assert_eq!(ws.reopen_closed(0), Some(Tab::Terminal(Some(1))));
        assert_eq!(ws.reopen_closed(0), None);
    }

    #[test]
    fn splitting_and_collapsing_panes_works_cleanly() {
        let mut ws = Workspace::default();
        ws.open_tab(0, Tab::Changes);
        let only_id = ws.primary.tabs[0].id;

        // Splitting a single-tab pane keeps primary and opens NewTab in secondary.
        assert_eq!(ws.split_tab(0, only_id, Axis::Horizontal), Tab::NewTab);
        assert!(ws.has_split());
        assert_eq!(ws.focused, 1);
        assert_eq!(ws.primary.active_tab(), Some(&Tab::Changes));
        assert_eq!(ws.pane(1).and_then(PaneGroup::active_tab), Some(&Tab::NewTab));

        // Picking Terminal in secondary replaces secondary's NewTab.
        ws.open_tab(1, Tab::Terminal(Some(1)));
        assert_eq!(ws.pane(1).and_then(PaneGroup::active_tab), Some(&Tab::Terminal(Some(1))));

        // Opening an already-open singleton (`Changes`) from secondary focuses primary instead of duplicating.
        ws.open_tab(1, Tab::Changes);
        assert_eq!(ws.focused, 0);
        assert_eq!(ws.pane(1).unwrap().tabs.len(), 1);

        // Closing the last tab in secondary collapses the split.
        let sec_id = ws.pane(1).unwrap().tabs[0].id;
        assert_eq!(ws.close_tab(1, sec_id), CloseOutcome::Stay(Tab::Changes));
        assert!(!ws.has_split());
        assert_eq!(ws.focused, 0);
    }

    #[test]
    fn closing_primary_when_split_promotes_secondary() {
        let mut ws = Workspace::default();
        ws.open_tab(0, Tab::Changes);
        ws.open_tab(0, Tab::Terminal(Some(1)));
        let term_id = ws.primary.tabs[1].id;
        ws.split_tab(0, term_id, Axis::Vertical);
        assert_eq!(ws.primary.tabs.len(), 1);

        let prim_id = ws.primary.tabs[0].id;
        assert_eq!(ws.close_tab(0, prim_id), CloseOutcome::Stay(Tab::Terminal(Some(1))));
        assert!(!ws.has_split());
        assert_eq!(ws.primary.active_tab(), Some(&Tab::Terminal(Some(1))));
    }

    #[test]
    fn close_others_left_right_and_expand_toggle() {
        let mut ws = Workspace::default();
        ws.open_tab(0, Tab::Changes);
        ws.open_tab(0, Tab::Terminal(Some(1)));
        ws.open_tab(0, Tab::Web);
        ws.open_tab(0, Tab::Files);
        let mid_id = ws.primary.tabs[2].id; // Web

        ws.close_left(0, mid_id);
        assert_eq!(ws.primary.tabs.len(), 2); // Web, Files
        assert_eq!(ws.primary.tabs[0].tab, Tab::Web);

        ws.close_right(0, mid_id);
        assert_eq!(ws.primary.tabs.len(), 1);
        assert_eq!(ws.primary.tabs[0].tab, Tab::Web);

        ws.toggle_expand(0);
        assert_eq!(ws.expanded, Some(0));
        ws.toggle_expand(0);
        assert_eq!(ws.expanded, None);
    }

    #[test]
    fn saved_workspace_round_trips_split_tabs_width_and_skips_transient_subagent() {
        let mut ws = Workspace::default();
        ws.open_tab(0, Tab::Files);
        ws.open_tab(0, Tab::File(Some(PathBuf::from("/tmp/example.rs"))));
        ws.open_tab(0, Tab::Subagent { id: "s1".into(), name: "Worker".into() });
        let file_id = ws.primary.tabs[1].id;
        ws.split_tab(0, file_id, Axis::Horizontal);
        ws.set_ratio(0.62);
        ws.toggle_folded("more");
        ws.toggle_section_expanded("pulls");

        let saved = ws.to_saved(true, Some(540.0));
        assert!(saved.open);
        assert_eq!(saved.width, Some(540.0));
        // Transient subagent is skipped, leaving Files in primary and File in secondary.
        assert_eq!(saved.primary.tabs, vec![SavedTab::Files]);
        assert!(saved.secondary.is_some());

        let json = serde_json::to_string(&saved).expect("serialize saved workspace");
        let back: SavedWorkspace = serde_json::from_str(&json).expect("deserialize saved workspace");
        assert_eq!(back, saved);

        let restored = Workspace::from_saved(&back);
        assert_eq!(restored.primary.tabs.len(), 1);
        assert_eq!(restored.primary.active_tab(), Some(&Tab::Files));
        let (axis, ratio, sec) = restored.secondary.as_ref().expect("split restored");
        assert_eq!(*axis, Axis::Horizontal);
        assert!((*ratio - 0.62).abs() < 0.01);
        assert_eq!(sec.active_tab(), Some(&Tab::File(Some(PathBuf::from("/tmp/example.rs")))));
        assert!(restored.is_folded("more"));
        assert!(restored.is_section_expanded("pulls"));
        assert_eq!(restored.expanded, None);
        assert!(restored.closed.is_empty());
    }

    #[test]
    fn unknown_future_saved_tabs_and_empty_json_load_cleanly() {
        let empty: SavedWorkspace = serde_json::from_str("{}").expect("empty object");
        let ws = Workspace::from_saved(&empty);
        assert_eq!(ws.active_tab(), Some(&Tab::NewTab));
        assert!(!empty.open);

        let future: SavedWorkspace = serde_json::from_str(
            r#"{"open":true,"primary":{"tabs":[{"kind":"future_widget"},{"kind":"web"}],"active":99}}"#,
        )
        .expect("future tab variant");
        let ws = Workspace::from_saved(&future);
        assert_eq!(ws.primary.tabs.len(), 2);
        assert_eq!(ws.primary.tabs[0].tab, Tab::NewTab);
        assert_eq!(ws.primary.active_tab(), Some(&Tab::Web));
    }
}
