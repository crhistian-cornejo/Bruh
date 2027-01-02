//! Capy-style `+ New tab` launcher for the right sidebar (`NewTabPage` / `ToolsRow` / dynamic sections / `More`):
//! shared between Captains/Agents/Groups and regular Threads, adapting its search placeholder, quick action strip,
//! live activity sections (`Te necesita`, `En curso`, `Subagentes`, `Pendientes`, `Pull requests`, `Cambios`, `En ejecución`),
//! and de-duplicated collapsible `Más` list.
use super::super::*;
use super::deck::Tab;
use crate::{
    crew::{bits, helpers as crew_helpers},
    feel::tap,
    pulls::kit,
    sides::{list::ago, state_mark_shape},
    speech::{Edge, tip},
};
use bruh_core::{
    crew::helpers::State as Work,
    model::now,
    pace::{Duty, On, Stage},
    snapshot::Album,
};

/// Preview cap for dynamic sections before showing "N más" (matches Capy's `aC = 3`, `cC = 5`).
const PREVIEW: usize = 3;
const LIVE_PREVIEW: usize = 5;
/// Width thresholds below which the quick-action strip switches from icon+label to icon-only buttons.
/// Matches Capy's `hC` container breakpoints (`@max-[24rem]` for 5+ tools, `@max-[22rem]` for <=4 tools).
/// And never with a label that does not fit: each language has its own lengths.
fn quick_icon_only<'a>(wide: f32, labels: impl Iterator<Item = &'a str>) -> bool {
    let (mut count, mut asked) = (0, 0.0);
    for label in labels {
        count += 1;
        asked += 35.0 + label.chars().map(|c| if c as u32 > 0x2E80 { 12.5 } else { 7.0 }).sum::<f32>();
    }
    wide < asked || if count >= 5 { wide < 475.0 } else { wide < 365.0 }
}

/// As many digits as the system writes them: from ten thousand, in groups.
pub(super) fn grouped(n: u32) -> String {
    let digits = n.to_string();
    if digits.len() < 5 {
        return digits;
    }
    digits
        .char_indices()
        .flat_map(|(i, c)| {
            [
                (i > 0 && (digits.len() - i) % 3 == 0).then_some(
                    if bruh_lang::now() == bruh_lang::Lang::Es { '.' } else { ',' },
                ),
                Some(c),
            ]
        })
        .flatten()
        .collect()
}

/// Action executed when a launcher row or quick button is picked inside pane `pane_idx`.
#[derive(Clone)]
enum Pick {
    Tab(Tab),
    OpenPlace,
    Thread(String),
    NewThread,
    Pull(bruh_core::pulls::Repo, u64),
    Subagent(String, String),
    Automations,
    FocusSearch,
    SearchPulls(String),
    SearchFiles,
}

#[derive(Clone)]
struct QuickTool {
    id: &'static str,
    key: &'static str,
    icon: &'static str,
    label: &'static str,
    pick: Pick,
}

#[derive(Clone)]
struct MoreItem {
    id: &'static str,
    key: Option<&'static str>,
    icon: &'static str,
    label: String,
    count: Option<String>,
    pick: Pick,
}

#[derive(Clone)]
struct SearchHit {
    id: String,
    key: Option<&'static str>,
    icon: &'static str,
    title: String,
    meta: Option<String>,
    pick: Pick,
}

impl Room {
    /// Whether the active surface behaves as a Captain (agent chat or multi-agent group).
    pub(super) fn is_captain_view(&self) -> bool {
        self.parts.sides.agent.is_some()
            || self.chat.as_deref().is_some_and(|id| self.desk.read(|s| s.is_band(id)))
    }

    /// Ensure pane `pane_idx`'s launcher search field exists and matches the current language + Captain/Thread context.
    fn launcher_search(&mut self, pane_idx: usize, captain: bool, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        let slot = pane_idx.min(1);
        let lang = bruh_lang::now();
        let placeholder = if captain {
            t!("Buscar hilos, tareas, PRs y pestañas")
        } else {
            t!("Buscar subagentes, PRs y pestañas")
        };
        let deck = &mut self.parts.sides.deck;
        let field = deck.search[slot]
            .get_or_insert_with(|| {
                let f = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
                cx.subscribe(&f, |_, _, e: &InputEvent, cx| {
                    if matches!(e, InputEvent::Change) {
                        cx.notify();
                    }
                })
                .detach();
                f
            })
            .clone();
        if deck.search_lang[slot] != Some(lang) || deck.search_captain[slot] != Some(captain) {
            field.update(cx, |f, cx| f.set_placeholder(placeholder, window, cx));
            deck.search_lang[slot] = Some(lang);
            deck.search_captain[slot] = Some(captain);
        }
        field
    }

    /// Focus pane `pane_idx`'s launcher search field (used by `/` shortcut and the `Todo lo demás` row).
    pub(super) fn focus_launcher_search(&mut self, pane_idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        let captain = self.is_captain_view();
        let field = self.launcher_search(pane_idx, captain, window, cx);
        field.update(cx, |f, cx| f.focus(window, cx));
        cx.notify();
    }

    /// Execute a launcher selection inside `pane_idx`, clearing any search query cleanly.
    fn run_pick(&mut self, pane_idx: usize, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        let slot = pane_idx.min(1);
        if let Some(field) = self.parts.sides.deck.search[slot].clone() {
            if !field.read(cx).value().is_empty() {
                field.update(cx, |f, cx| f.set_value("", window, cx));
            }
        }
        match pick {
            Pick::Tab(tab) => self.open_panel_tab(pane_idx, tab, window, cx),
            Pick::OpenPlace => crate::sides::open_place(self, cx),
            Pick::Thread(id) => {
                self.show(Some(id), window, cx);
                if self.parts.stage.page != crate::stage::Page::Chat {
                    crate::stage::open(self, crate::stage::Page::Chat, window, cx);
                }
            }
            Pick::NewThread => {
                if self.is_captain_view() {
                    self.show(None, window, cx);
                    if self.parts.stage.page != crate::stage::Page::Chat {
                        crate::stage::open(self, crate::stage::Page::Chat, window, cx);
                    }
                } else if crate::aside::can(self) {
                    let who = self.whose();
                    self.parts.sides.deck.of_mut(&who).open_tab(pane_idx, Tab::Aside);
                    crate::aside::open_fresh(self, window, cx);
                } else {
                    self.show(None, window, cx);
                }
            }
            Pick::Pull(repo, number) => {
                crate::pulls::open_in_panel(self, repo, number, cx);
                let who = self.whose();
                self.parts.sides.deck.of_mut(&who).open_tab(pane_idx, Tab::Pull { number: Some(number) });
                cx.notify();
            }
            Pick::Subagent(id, name) => {
                self.parts.sides.deck.subagent = Some((id.clone(), name.clone()));
                self.open_panel_tab(pane_idx, Tab::Subagent { id, name }, window, cx);
            }
            Pick::Automations => {
                crate::room::settings::automations::page::visit(self, window, cx);
            }
            Pick::FocusSearch => self.focus_launcher_search(pane_idx, window, cx),
            Pick::SearchPulls(query) => {
                let who = self.whose();
                self.parts.sides.deck.of_mut(&who).open_tab(pane_idx, Tab::Pulls);
                crate::pulls::search_in_panel(self, query, window, cx);
            }
            Pick::SearchFiles => {
                self.open_panel_tab(pane_idx, Tab::Files, window, cx);
            }
        }
    }

    /// Render Capy's `+ New tab` page for pane `pane_idx`.
    pub(super) fn home(&mut self, pane_idx: usize, wide: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let dark = l.paper.l < 0.5;
        let captain = self.is_captain_view();
        let agent = self.parts.sides.agent.is_some();
        let who = self.whose();

        let search_field = self.launcher_search(pane_idx, captain, window, cx);
        let raw_query = search_field.read(cx).value().to_string();
        let query = raw_query.trim().to_owned();
        let searching = !query.is_empty();

        // Top search bar (Capy's rounded card input with `/` chip).
        let search_bg = if dark { l.ink.opacity(0.06) } else { l.card };
        let clear_field = search_field.clone();
        let trailing_chip: AnyElement = if searching {
            tap(SharedString::from(format!("launcher-search-clear-{pane_idx}")), move |p, _, _| {
                div()
                    .size(px(20.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(corner::CHIP)
                    .bg(l.ink.opacity(0.08 * p.light))
                    .child(glyph("x", 12.0, l.soft))
            })
            .size(px(20.0))
            .aria_label(t!("Limpiar búsqueda"))
            .on_click(cx.listener(move |_, _, window, cx| {
                clear_field.update(cx, |f, cx| f.set_value("", window, cx));
                cx.notify();
            }))
            .into_any_element()
        } else {
            div()
                .min_w(px(20.0))
                .h(px(20.0))
                .px(px(5.0))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(corner::CHIP)
                .bg(l.ink.opacity(0.055))
                .border_1()
                .border_color(l.ink.opacity(0.11))
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(l.soft)
                .child("/")
                .into_any_element()
        };

        let search_bar = div()
            .flex_none()
            .w_full()
            .px(px(10.0))
            .pt(px(10.0))
            .pb(px(6.0))
            .child(
                div()
                    .w_full()
                    .h(px(30.0))
                    .px(px(8.0))
                    .rounded(corner::ROW)
                    .bg(search_bg)
                    .border_1()
                    .border_color(l.ink.opacity(if dark { 0.14 } else { 0.12 }))
                    .when(!dark, |d| d.shadow(vec![shadow(0.05, 3.0, 1.0)]))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(glyph("search", 14.0, l.soft))
                    .child(div().flex_1().min_w_0().child(plain_input(&search_field).px_0().text_size(text::BODY).aria_label(t!("Buscar"))))
                    .child(trailing_chip),
            );

        // Collect live context shared by both the launcher sections and instant search.
        let folder = self
            .of(|c| c.copy.as_ref().map(|k| k.root.clone()).or_else(|| c.project.clone()))
            .flatten()
            .or_else(|| self.chat.is_none().then(|| self.new.project.clone()).flatten())
            .or_else(|| crate::pulls::folder(self));
        let has_folder = folder.is_some();
        let has_git = folder.as_ref().is_some_and(|p| Album::suits(std::path::Path::new(p)));
        let (diff_files, diff_added, diff_removed) = self
            .parts
            .sides
            .counts
            .as_ref()
            .filter(|c| Some(&c.0) == folder.as_ref())
            .map(|c| (c.1, c.2, c.3))
            .unwrap_or_default();

        // Quick-action toolbar items (Capy's `ToolsRow` — adapts Captain vs Thread while keeping Side Chat 1 click away).
        let mut quick: Vec<QuickTool> = Vec::new();
        quick.push(QuickTool { id: "web", key: "B", icon: "globe", label: t!("Navegador"), pick: Pick::Tab(Tab::Web) });
        if captain && crate::computer::possible() {
            quick.push(QuickTool { id: "computer", key: "K", icon: "monitor", label: t!("Computadora"), pick: Pick::Tab(Tab::Computer) });
        }
        quick.push(QuickTool { id: "terminal", key: "X", icon: "square-terminal", label: t!("Terminal"), pick: Pick::Tab(Tab::Terminal(None)) });
        if has_folder {
            quick.push(QuickTool { id: "files", key: "F", icon: "folder", label: t!("Archivos"), pick: Pick::Tab(Tab::Files) });
        }
        if !captain {
            quick.push(QuickTool { id: "aside", key: "C", icon: "messages-square", label: t!("Al margen"), pick: Pick::Tab(Tab::Aside) });
            if crate::computer::possible() {
                quick.push(QuickTool { id: "computer", key: "K", icon: "monitor", label: t!("Computadora"), pick: Pick::Tab(Tab::Computer) });
            }
        } else {
            quick.push(QuickTool {
                id: "thread",
                key: "N",
                icon: "plus",
                label: t!("Hilo"),
                pick: Pick::NewThread,
            });
        }

        // Threads grouped by [needs_you, working, done].
        let [needs_threads, working_threads, done_threads] = super::threads::grouped(self);
        let total_threads = needs_threads.len() + working_threads.len() + done_threads.len();

        // Active squad members for multi-agent groups (so Captain/Group launchers surface live crew work).
        let squad_work: Vec<bruh_core::crew::bands::Work> = if captain && !agent {
            self.chat
                .as_deref()
                .map(|id| self.desk.read(|s| s.band_work(id)))
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        // Subagents of the open conversation (live first, or latest turn).
        let subagents = if !agent { crew_helpers::latest_of_chat(self) } else { Vec::new() };
        let active_subagents: Vec<_> = subagents
            .iter()
            .filter(|h| matches!(h.state, Work::Working | Work::Failed) || h.asking)
            .cloned()
            .collect();
        let needs_subagents: Vec<_> = subagents
            .iter()
            .filter(|h| h.asking || h.state == Work::Failed)
            .cloned()
            .collect();

        // Pending duties from `bruh_core::pace` (atomic `/swarm` queue + waiting items).
        let pending_list = crate::crew::pending::list(self);
        let duties: Vec<Duty> = pending_list
            .as_ref()
            .map(|list| self.desk.read(|s| s.pace.left(list).into_iter().cloned().collect()))
            .unwrap_or_default();
        let needs_duties: Vec<Duty> = duties.iter().filter(|d| d.needs_user()).cloned().collect();
        let other_duties: Vec<Duty> = duties.iter().filter(|d| !d.needs_user()).cloned().collect();

        // Open pull requests for the current project.
        let open_prs = crate::pulls::open_previews(self, cx);

        // Live running items ("En ejecución" / Capy's "Open now").
        let running_jobs = if !agent { super::jobs::running(self) } else { Vec::new() };
        let term_busy = crate::terminal::working(self);
        let web_host = url::Url::parse(&self.web.address)
            .ok()
            .filter(|_| self.web.opened())
            .and_then(|u| u.host_str().map(str::to_owned));

        // Outputs / Documents / Aside counts.
        let results_count = if agent { 0 } else { self.parts.outputs.pieces.len() };
        if !agent && has_folder {
            crate::library::follow(self, cx);
        }
        let docs_count = if !agent && has_folder { crate::library::count(self) } else { 0 };
        let aside_count = if !agent { crate::aside::many(self) } else { 0 };

        // Flags for items already promoted into live sections so `Más` never duplicates them.
        let has_live_prs = !open_prs.is_empty();
        let has_live_diff = !captain && has_git && diff_files > 0;
        let has_live_subagents = !captain && !active_subagents.is_empty();
        let has_live_tasks = !running_jobs.is_empty();

        // Build `Más` rows: never hide any of Bruh's side panels (only skip items already promoted to live sections above).
        let mut more_items: Vec<MoreItem> = Vec::new();
        if captain {
            more_items.push(MoreItem {
                id: "threads",
                key: Some("T"),
                icon: "git-fork",
                label: t!("Hilos").into(),
                count: (total_threads > 0).then(|| total_threads.to_string()),
                pick: Pick::Tab(Tab::Threads),
            });
            if has_folder && !has_live_prs {
                more_items.push(MoreItem {
                    id: "pulls",
                    key: Some("P"),
                    icon: "git-pull-request",
                    label: t!("Pull requests").into(),
                    count: None,
                    pick: Pick::Tab(Tab::Pulls),
                });
            }
            if !agent && has_git {
                more_items.push(MoreItem {
                    id: "diffs",
                    key: Some("D"),
                    icon: "diff",
                    label: t!("Cambios").into(),
                    count: (diff_files > 0).then(|| diff_files.to_string()),
                    pick: Pick::Tab(Tab::Changes),
                });
            }
            if !agent && has_folder {
                more_items.push(MoreItem {
                    id: "library",
                    key: Some("L"),
                    icon: "files",
                    label: t!("Documentos").into(),
                    count: (docs_count > 0).then(|| docs_count.to_string()),
                    pick: Pick::Tab(Tab::Library),
                });
            }
            if !agent {
                more_items.push(MoreItem {
                    id: "aside",
                    key: Some("C"),
                    icon: "messages-square",
                    label: t!("Al margen").into(),
                    count: (aside_count > 0).then(|| aside_count.to_string()),
                    pick: Pick::Tab(Tab::Aside),
                });
            }
            if !agent && crate::simulator::allowed(self) {
                more_items.push(MoreItem {
                    id: "simulator",
                    key: None,
                    icon: "smartphone",
                    label: t!("Simulador").into(),
                    count: None,
                    pick: Pick::Tab(Tab::Simulator),
                });
            }
            more_items.push(MoreItem {
                id: "automations",
                key: Some("A"),
                icon: "clock",
                label: t!("Automatizaciones").into(),
                count: None,
                pick: Pick::Automations,
            });
            more_items.push(MoreItem {
                id: "canvas",
                key: None,
                icon: "shapes",
                label: t!("Lienzo").into(),
                count: None,
                pick: Pick::Tab(Tab::Canvas),
            });
        } else {
            if !has_live_diff && (has_git || self.parts.outputs.changed()) {
                more_items.push(MoreItem {
                    id: "diffs",
                    key: Some("D"),
                    icon: "diff",
                    label: t!("Cambios").into(),
                    count: None,
                    pick: Pick::Tab(Tab::Changes),
                });
            }
            more_items.push(MoreItem {
                id: "outputs",
                key: Some("O"),
                icon: "doc.richtext",
                label: t!("Resultados").into(),
                count: (results_count > 0).then(|| results_count.to_string()),
                pick: Pick::Tab(Tab::File(None)),
            });
            if has_folder && !has_live_prs {
                more_items.push(MoreItem {
                    id: "pulls",
                    key: Some("P"),
                    icon: "git-pull-request",
                    label: t!("Pull requests").into(),
                    count: None,
                    pick: Pick::Tab(Tab::Pulls),
                });
            }
            if has_folder {
                more_items.push(MoreItem {
                    id: "library",
                    key: Some("L"),
                    icon: "files",
                    label: t!("Documentos").into(),
                    count: (docs_count > 0).then(|| docs_count.to_string()),
                    pick: Pick::Tab(Tab::Library),
                });
            }
            more_items.push(MoreItem {
                id: "threads",
                key: Some("T"),
                icon: "git-fork",
                label: t!("Hilos").into(),
                count: (total_threads > 0).then(|| total_threads.to_string()),
                pick: Pick::Tab(Tab::Threads),
            });
            if !has_live_tasks {
                more_items.push(MoreItem {
                    id: "tasks",
                    key: None,
                    icon: "activity",
                    label: t!("Tareas").into(),
                    count: None,
                    pick: Pick::Tab(Tab::Tasks),
                });
            }
            if crate::simulator::allowed(self) {
                more_items.push(MoreItem {
                    id: "simulator",
                    key: None,
                    icon: "smartphone",
                    label: t!("Simulador").into(),
                    count: None,
                    pick: Pick::Tab(Tab::Simulator),
                });
            }
            more_items.push(MoreItem {
                id: "canvas",
                key: None,
                icon: "shapes",
                label: t!("Lienzo").into(),
                count: None,
                pick: Pick::Tab(Tab::Canvas),
            });
            more_items.push(MoreItem {
                id: "automations",
                key: Some("A"),
                icon: "clock",
                label: t!("Automatizaciones").into(),
                count: None,
                pick: Pick::Automations,
            });
            if aside_count > 0 {
                more_items.push(MoreItem {
                    id: "aside-list",
                    key: None,
                    icon: "messages-square",
                    label: t!("Al margen").into(),
                    count: Some(aside_count.to_string()),
                    pick: Pick::Tab(Tab::Aside),
                });
            }
        }
        more_items.push(MoreItem {
            id: "everything-else",
            key: None,
            icon: "search",
            label: t!("Todo lo demás").into(),
            count: None,
            pick: Pick::FocusSearch,
        });

        // INSTANT SEARCH MODE (when query is non-empty).
        if searching {
            let needle = query.to_lowercase();
            let upper = query.to_uppercase();
            let mut exact_key: Vec<SearchHit> = Vec::new();
            let mut title_hits: Vec<SearchHit> = Vec::new();
            let mut meta_hits: Vec<SearchHit> = Vec::new();

            let mut consider = |hit: SearchHit| {
                if hit.key.is_some_and(|k| k == upper) {
                    exact_key.push(hit);
                } else if hit.title.to_lowercase().contains(&needle) {
                    title_hits.push(hit);
                } else if hit.meta.as_deref().is_some_and(|m| m.to_lowercase().contains(&needle)) {
                    meta_hits.push(hit);
                }
            };

            for tool in &quick {
                consider(SearchHit {
                    id: format!("q-{}", tool.id),
                    key: Some(tool.key),
                    icon: tool.icon,
                    title: tool.label.to_owned(),
                    meta: None,
                    pick: tool.pick.clone(),
                });
            }
            for item in &more_items {
                if item.id == "everything-else" {
                    continue;
                }
                consider(SearchHit {
                    id: format!("m-{}", item.id),
                    key: item.key,
                    icon: item.icon,
                    title: item.label.clone(),
                    meta: item.count.clone(),
                    pick: item.pick.clone(),
                });
            }
            for line in needs_threads.iter().chain(&working_threads).chain(&done_threads) {
                consider(SearchHit {
                    id: format!("th-{}", line.id),
                    key: None,
                    icon: "git-fork",
                    title: line.title.clone(),
                    meta: Some(line.under.clone()),
                    pick: Pick::Thread(line.id.clone()),
                });
            }
            for h in &subagents {
                consider(SearchHit {
                    id: format!("sub-{}", h.id),
                    key: None,
                    icon: "users",
                    title: h.name.clone(),
                    meta: Some(format!("{} · {}", crew_helpers::profile(&h.engine), h.doing)),
                    pick: Pick::Subagent(h.id.clone(), h.name.clone()),
                });
            }
            for pr in &open_prs {
                consider(SearchHit {
                    id: format!("pr-{}", pr.number),
                    key: None,
                    icon: "git-pull-request",
                    title: format!("#{} {}", pr.number, pr.title),
                    meta: Some(pr.repo.name.clone()),
                    pick: Pick::Pull(pr.repo.clone(), pr.number),
                });
            }
            for d in &duties {
                consider(SearchHit {
                    id: format!("duty-{}", d.id),
                    key: None,
                    icon: "list-checks",
                    title: d.title.clone(),
                    meta: (!d.owner.is_empty()).then(|| d.owner.clone()),
                    pick: Pick::OpenPlace,
                });
            }
            for (id, name, cmd, _, _) in &running_jobs {
                consider(SearchHit {
                    id: format!("job-{id}"),
                    key: None,
                    icon: "activity",
                    title: name.clone(),
                    meta: Some(cmd.clone()),
                    pick: Pick::Tab(Tab::Tasks),
                });
            }

            let all_hits: Vec<SearchHit> = exact_key
                .into_iter()
                .chain(title_hits)
                .chain(meta_hits)
                .take(40)
                .collect();

            let mut body = div().w_full().flex().flex_col().gap(px(2.0)).px(px(10.0)).pb(px(24.0));
            if all_hits.is_empty() {
                body = body.child(
                    div()
                        .px(px(8.0))
                        .py(px(10.0))
                        .text_size(px(13.0))
                        .text_color(l.soft)
                        .child(t!("Sin coincidencias")),
                );
            } else {
                body = body.child(
                    div()
                        .px(px(8.0))
                        .pt(px(4.0))
                        .pb(px(4.0))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(l.soft)
                        .child(t!("Resultados")),
                );
                for hit in all_hits {
                    let pick = hit.pick.clone();
                    body = body.child(self.launcher_compact_row(
                        SharedString::from(format!("search-hit-{pane_idx}-{}", hit.id)),
                        hit.icon,
                        hit.title,
                        hit.meta,
                        hit.key,
                        move |room, window, cx| room.run_pick(pane_idx, pick.clone(), window, cx),
                        cx,
                    ));
                }
            }

            // Capy's "Search" jump actions below results.
            let mut jump_rows: Vec<AnyElement> = Vec::new();
            if has_folder {
                let q = query.clone();
                jump_rows.push(self.launcher_compact_row(
                    SharedString::from(format!("search-jump-pulls-{pane_idx}")),
                    "search",
                    tf!("Pull requests con «{q}»", q = query),
                    None,
                    None,
                    move |room, window, cx| room.run_pick(pane_idx, Pick::SearchPulls(q.clone()), window, cx),
                    cx,
                ));
                jump_rows.push(self.launcher_compact_row(
                    SharedString::from(format!("search-jump-files-{pane_idx}")),
                    "search",
                    tf!("Archivos del proyecto",),
                    None,
                    None,
                    move |room, window, cx| room.run_pick(pane_idx, Pick::SearchFiles, window, cx),
                    cx,
                ));
            }
            if !jump_rows.is_empty() {
                body = body
                    .child(
                        div()
                            .px(px(8.0))
                            .pt(px(10.0))
                            .pb(px(4.0))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(l.soft)
                            .child(t!("Buscar")),
                    )
                    .children(jump_rows);
            }

            return div()
                .size_full()
                .flex()
                .flex_col()
                .child(search_bar)
                .child(div().id(SharedString::from(format!("launcher-scroll-{pane_idx}"))).flex_1().min_h_0().overflow_y_scroll().child(body))
                .into_any_element();
        }

        // DEFAULT LAUNCHER MODE: Quick Strip + Live Sections + Collapsible `Más`.
        let mut sections: Vec<AnyElement> = Vec::new();

        // 1. Responsive Quick Action Strip (icon + label when wide, evenly distributed icons when narrow).
        let icon_only = quick_icon_only(wide, quick.iter().map(|t| t.label));
        let strip = div()
            .w_full()
            .h(px(32.0))
            .flex_none()
            .flex()
            .items_center()
            .when(icon_only, |d| d.justify_between())
            .when(!icon_only, |d| d.gap(px(2.0)))
            .children(quick.into_iter().map(|tool| {
                let pick = tool.pick.clone();
                let tip_label = tool.label;
                let key = tool.key;
                let btn = tap(SharedString::from(format!("quick-{pane_idx}-{}", tool.id)), move |p, _, _| {
                    div()
                        .h(px(30.0))
                        .when(icon_only, |d| d.w(px(32.0)))
                        .when(!icon_only, |d| d.px(px(6.5)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(5.0))
                        .rounded(corner::SMALL)
                        .bg(l.ink.opacity(0.06 * p.light))
                        .text_size(px(12.5))
                        .text_color(crate::feel::tint(l.soft, l.ink, p.light))
                        .child(glyph(tool.icon, 15.0, crate::feel::tint(l.soft, l.ink, p.light)))
                        .when(!icon_only, |d| d.child(div().whitespace_nowrap().child(tool.label)))
                })
                .h(px(30.0))
                .aria_label(tip_label)
                .on_click(cx.listener(move |room, _, window, cx| room.run_pick(pane_idx, pick.clone(), window, cx)));
                tip(SharedString::from(format!("tip-quick-{pane_idx}-{}", tool.id)), tip_label)
                    .keys(key)
                    .edge(Edge::Center)
                    .below()
                    .quiet(!icon_only)
                    .child(btn)
            }));
        sections.push(strip.into_any_element());

        // 2. "Te necesita" (Needs you): waiting/failed threads + asking squad agents + asking/failed subagents + user-blocked duties.
        let mut needs_rows: Vec<AnyElement> = Vec::new();
        for w in squad_work.iter().filter(|w| w.asks) {
            let place = w.place.clone();
            needs_rows.push(self.launcher_two_line_row(
                SharedString::from(format!("nt-needs-sq-{pane_idx}-{}", w.id)),
                glyph("hand", 14.0, l.ink).into_any_element(),
                w.name.clone(),
                t!("Te necesita").into(),
                None,
                None,
                move |room, window, cx| crate::crew::open(room, place.clone(), window, cx),
                cx,
            ));
        }
        for line in &needs_threads {
            let id = line.id.clone();
            let mark = state_mark_shape(&format!("nt-needs-{id}"), &line.status, line.shape, cx);
            needs_rows.push(self.launcher_two_line_row(
                SharedString::from(format!("nt-needs-th-{pane_idx}-{id}")),
                mark,
                line.title.clone(),
                line.under.clone(),
                Some(line.when.clone().into_any_element()),
                None,
                move |room, window, cx| room.run_pick(pane_idx, Pick::Thread(id.clone()), window, cx),
                cx,
            ));
        }
        for h in &needs_subagents {
            let (id, name) = (h.id.clone(), h.name.clone());
            let mark = crew_helpers::mark(&h.state, h.asking, cx);
            let meta = if h.asking {
                t!("Te necesita").into()
            } else {
                h.why.clone().unwrap_or_else(|| t!("No pudo terminar").into())
            };
            needs_rows.push(self.launcher_two_line_row(
                SharedString::from(format!("nt-needs-sub-{pane_idx}-{id}")),
                mark,
                h.name.clone(),
                meta,
                None,
                None,
                move |room, window, cx| room.run_pick(pane_idx, Pick::Subagent(id.clone(), name.clone()), window, cx),
                cx,
            ));
        }
        for d in &needs_duties {
            let title = d.title.clone();
            let under = if !d.owner.is_empty() {
                tf!("Te espera · {who}", who = d.owner)
            } else {
                t!("Te espera").into()
            };
            needs_rows.push(self.launcher_two_line_row(
                SharedString::from(format!("nt-needs-duty-{pane_idx}-{}", d.id)),
                glyph("hand", 14.0, l.ink).into_any_element(),
                title,
                under,
                None,
                None,
                move |room, window, cx| room.run_pick(pane_idx, Pick::OpenPlace, window, cx),
                cx,
            ));
        }
        if !needs_rows.is_empty() {
            sections.push(self.launcher_section(
                pane_idx,
                &who,
                "needs",
                t!("Te necesita"),
                Some(needs_rows.len().to_string()),
                PREVIEW,
                needs_rows,
                None,
                cx,
            ));
        }

        // 3. "En curso" (In progress) — working threads + active group squad agents.
        let mut working_rows: Vec<AnyElement> = working_threads
            .iter()
            .map(|line| {
                let id = line.id.clone();
                let mark = state_mark_shape(&format!("nt-work-{id}"), &line.status, line.shape, cx);
                self.launcher_two_line_row(
                    SharedString::from(format!("nt-work-th-{pane_idx}-{id}")),
                    mark,
                    line.title.clone(),
                    line.under.clone(),
                    Some(line.when.clone().into_any_element()),
                    None,
                    move |room, window, cx| room.run_pick(pane_idx, Pick::Thread(id.clone()), window, cx),
                    cx,
                )
            })
            .collect();
        for w in squad_work.iter().filter(|w| !w.asks && w.doing.is_some()) {
            let place = w.place.clone();
            let (doing, since) = w.doing.as_ref().unwrap();
            let mark = state_mark_shape(&format!("nt-sq-{}", w.id), &bruh_core::desk::Status::Working, crate::speech::matrix::Shape::from_doing(doing), cx);
            let meta = if !w.files.is_empty() {
                format!("{} · {}", bruh_lang::tr(crate::crew::doing_word(doing)), tf!("{n} archivos", n = w.files.len()))
            } else {
                bruh_lang::tr(crate::crew::doing_word(doing)).into()
            };
            working_rows.push(self.launcher_two_line_row(
                SharedString::from(format!("nt-work-sq-{pane_idx}-{}", w.id)),
                mark,
                w.name.clone(),
                meta,
                Some(bits::elapsed(*since).into_any_element()),
                None,
                move |room, window, cx| crate::crew::open(room, place.clone(), window, cx),
                cx,
            ));
        }
        if !working_rows.is_empty() {
            let open_threads: Option<Box<dyn Fn(&mut Room, &mut Window, &mut Context<Room>)>> =
                (!working_threads.is_empty()).then(|| {
                    Box::new(move |room: &mut Room, window: &mut Window, cx: &mut Context<Room>| {
                        room.run_pick(pane_idx, Pick::Tab(Tab::Threads), window, cx)
                    }) as Box<dyn Fn(&mut Room, &mut Window, &mut Context<Room>)>
                });
            sections.push(self.launcher_section(
                pane_idx,
                &who,
                "working",
                t!("En curso"),
                Some(working_rows.len().to_string()),
                PREVIEW,
                working_rows,
                open_threads,
                cx,
            ));
        }

        // 4. "Subagentes" — live subagents for Threads.
        if has_live_subagents {
            let rows: Vec<AnyElement> = active_subagents
                .iter()
                .map(|h| {
                    let (id, name) = (h.id.clone(), h.name.clone());
                    let mark = crew_helpers::mark(&h.state, h.asking, cx);
                    let meta = format!("{} · {}", crew_helpers::profile(&h.engine), h.doing);
                    let elapsed = (h.state == Work::Working).then(|| bits::elapsed(h.started).into_any_element());
                    self.launcher_two_line_row(
                        SharedString::from(format!("nt-sub-{pane_idx}-{id}")),
                        mark,
                        h.name.clone(),
                        meta,
                        elapsed,
                        None,
                        move |room, window, cx| room.run_pick(pane_idx, Pick::Subagent(id.clone(), name.clone()), window, cx),
                        cx,
                    )
                })
                .collect();
            sections.push(self.launcher_section(
                pane_idx,
                &who,
                "subagents",
                t!("Subagentes"),
                Some(rows.len().to_string()),
                PREVIEW,
                rows,
                None,
                cx,
            ));
        }

        // 5. "Pendientes" — open / claimed duties (atomic swarm queue & follow-ups).
        if !other_duties.is_empty() {
            let rows: Vec<AnyElement> = other_duties
                .iter()
                .map(|d| {
                    let icon = match (&d.state, &d.on) {
                        (Stage::Claimed, _) => "play",
                        (Stage::Waiting, On::User) => "hand",
                        (Stage::Waiting, _) => "hourglass",
                        _ if d.every > 0 => "repeat",
                        _ => "circle",
                    };
                    let state_text = match (&d.state, &d.on) {
                        (Stage::Claimed, _) if !d.owner.is_empty() => tf!("Reclamado por {who}", who = d.owner),
                        (Stage::Claimed, _) => t!("Reclamado").into(),
                        (Stage::Waiting, _) => t!("En espera").into(),
                        _ => t!("Pendiente").into(),
                    };
                    self.launcher_two_line_row(
                        SharedString::from(format!("nt-duty-{pane_idx}-{}", d.id)),
                        glyph(icon, 14.0, if d.claimed() { l.ink } else { l.soft }).into_any_element(),
                        d.title.clone(),
                        state_text,
                        None,
                        None,
                        move |room, window, cx| room.run_pick(pane_idx, Pick::OpenPlace, window, cx),
                        cx,
                    )
                })
                .collect();
            let open_place: Option<Box<dyn Fn(&mut Room, &mut Window, &mut Context<Room>)>> =
                Some(Box::new(move |room, window, cx| room.run_pick(pane_idx, Pick::OpenPlace, window, cx)));
            sections.push(self.launcher_section(
                pane_idx,
                &who,
                "pending",
                t!("Pendientes"),
                Some(rows.len().to_string()),
                PREVIEW,
                rows,
                open_place,
                cx,
            ));
        }

        // 6. "Pull requests" — open PRs of the current project.
        if has_live_prs {
            let failing = open_prs.iter().filter(|p| p.failing).count();
            let count_text = if failing > 0 {
                tf!("{f} con fallo · {n} abiertas", f = failing, n = open_prs.len())
            } else if open_prs.len() == 1 {
                t!("1 abierta").into()
            } else {
                tf!("{n} abiertas", n = open_prs.len())
            };
            let time = now();
            let rows: Vec<AnyElement> = open_prs
                .iter()
                .map(|pr| {
                    let (icon, ink) = kit::sign_of(pr.state, pr.draft, &l);
                    let repo = pr.repo.clone();
                    let number = pr.number;
                    let meta = if pr.failing {
                        format!("{}#{} · {}", pr.repo.name, pr.number, t!("Fallan"))
                    } else {
                        format!("{}#{}", pr.repo.name, pr.number)
                    };
                    self.launcher_two_line_row(
                        SharedString::from(format!("nt-pr-{pane_idx}-{number}")),
                        glyph(icon, 14.0, if pr.failing { l.bad } else { ink }).into_any_element(),
                        pr.title.clone(),
                        meta,
                        Some(ago(pr.updated, time).into_any_element()),
                        None,
                        move |room, window, cx| room.run_pick(pane_idx, Pick::Pull(repo.clone(), number), window, cx),
                        cx,
                    )
                })
                .collect();
            let open_pulls: Option<Box<dyn Fn(&mut Room, &mut Window, &mut Context<Room>)>> =
                Some(Box::new(move |room, window, cx| room.run_pick(pane_idx, Pick::Tab(Tab::Pulls), window, cx)));
            sections.push(self.launcher_section(
                pane_idx,
                &who,
                "pulls",
                t!("Pull requests"),
                Some(count_text),
                PREVIEW,
                rows,
                open_pulls,
                cx,
            ));
        }

        // 7. "Cambios" — Threads only when git has modified files (matches Capy's inline Diffs row).
        if has_live_diff {
            let files_word = if diff_files == 1 {
                t!("1 archivo").into()
            } else {
                tf!("{n} archivos", n = diff_files)
            };
            let stats = div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(12.0))
                .font_features(crate::cards::tabular())
                .child(div().text_color(l.soft).child(files_word))
                .when(diff_added > 0, |d| d.child(div().text_color(l.good).child(format!("+{}", grouped(diff_added)))))
                .when(diff_removed > 0, |d| d.child(div().text_color(l.bad).child(format!("−{}", grouped(diff_removed)))));
            let diff_row = div()
                .id(SharedString::from(format!("nt-diffs-{pane_idx}")))
                .w_full()
                .min_h(px(44.0))
                .px(px(8.0))
                .py(px(6.0))
                .rounded(corner::ROW)
                .cursor_pointer()
                .hover(move |s| s.bg(l.ink.opacity(0.055)))
                .flex()
                .items_start()
                .gap(px(8.0))
                .child(div().w(px(16.0)).h(px(18.0)).flex_none().flex().items_center().justify_center().child(glyph("diff", 14.0, l.soft)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(div().text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(t!("Cambios")))
                        .child(stats),
                )
                .on_click(cx.listener(move |room, _, window, cx| room.run_pick(pane_idx, Pick::Tab(Tab::Changes), window, cx)));
            sections.push(diff_row.into_any_element());
        }

        // 8. "En ejecución" (Open now): running jobs (with End button), running terminal, live web page.
        let mut live_rows: Vec<AnyElement> = Vec::new();
        for (id, name, cmd, stoppable, started) in &running_jobs {
            let stop_id = id.clone();
            let stop_btn = stoppable.then(|| {
                tap(SharedString::from(format!("nt-stop-{pane_idx}-{id}")), move |p, _, _| {
                    div()
                        .h(px(22.0))
                        .px(px(7.0))
                        .rounded(corner::SMALL)
                        .flex()
                        .items_center()
                        .bg(l.ink.opacity(0.08 + 0.06 * p.light))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(l.ink)
                        .child(t!("Detener"))
                })
                .h(px(22.0))
                .on_click(cx.listener(move |room, _, _, cx| {
                    cx.stop_propagation();
                    room.desk.stop_job(&stop_id);
                    cx.notify();
                }))
                .into_any_element()
            });
            live_rows.push(self.launcher_two_line_row(
                SharedString::from(format!("nt-job-{pane_idx}-{id}")),
                glyph("square-terminal", 14.0, l.good).into_any_element(),
                name.clone(),
                cmd.clone(),
                Some(bits::elapsed(*started).into_any_element()),
                stop_btn,
                move |room, window, cx| room.run_pick(pane_idx, Pick::Tab(Tab::Tasks), window, cx),
                cx,
            ));
        }
        if term_busy {
            live_rows.push(self.launcher_two_line_row(
                SharedString::from(format!("nt-term-live-{pane_idx}")),
                glyph("square-terminal", 14.0, l.good).into_any_element(),
                t!("Terminal").into(),
                t!("En ejecución").into(),
                None,
                None,
                move |room, window, cx| room.run_pick(pane_idx, Pick::Tab(Tab::Terminal(None)), window, cx),
                cx,
            ));
        }
        if let Some(host) = web_host {
            live_rows.push(self.launcher_two_line_row(
                SharedString::from(format!("nt-web-live-{pane_idx}")),
                glyph("globe", 14.0, l.soft).into_any_element(),
                host,
                t!("Navegador").into(),
                None,
                None,
                move |room, window, cx| room.run_pick(pane_idx, Pick::Tab(Tab::Web), window, cx),
                cx,
            ));
        }
        if !live_rows.is_empty() {
            sections.push(self.launcher_section(
                pane_idx,
                &who,
                "live",
                t!("En ejecución"),
                Some(live_rows.len().to_string()),
                LIVE_PREVIEW,
                live_rows,
                None,
                cx,
            ));
        }

        // 9. Collapsible "Más" section (Capy's `new-tab-more`).
        let more_rows: Vec<AnyElement> = more_items
            .into_iter()
            .map(|item| {
                let pick = item.pick.clone();
                self.launcher_compact_row(
                    SharedString::from(format!("nt-more-{pane_idx}-{}", item.id)),
                    item.icon,
                    item.label,
                    item.count,
                    None,
                    move |room, window, cx| room.run_pick(pane_idx, pick.clone(), window, cx),
                    cx,
                )
            })
            .collect();
        sections.push(self.launcher_section(
            pane_idx,
            &who,
            "more",
            t!("Más"),
            None,
            10,
            more_rows,
            None,
            cx,
        ));

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(search_bar)
            .child(
                div()
                    .id(SharedString::from(format!("panel-tools-{pane_idx}")))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .px(px(10.0))
                            .pt(px(2.0))
                            .pb(px(28.0))
                            .children(sections),
                    ),
            )
            .into_any_element()
    }

    /// Collapsible section with Capy's rounded subtle header bar (`bg-section`, count, chevron, preview cap).
    #[allow(clippy::too_many_arguments)]
    fn launcher_section(
        &self,
        pane_idx: usize,
        who: &str,
        key: &'static str,
        label: &'static str,
        count: Option<String>,
        preview: usize,
        items: Vec<AnyElement>,
        open_all: Option<Box<dyn Fn(&mut Room, &mut Window, &mut Context<Room>)>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let l = Look::of(cx);
        let ws = self.parts.sides.deck.of(who);
        let folded = ws.is_some_and(|w| w.is_folded(key));
        let expanded = ws.is_some_and(|w| w.is_section_expanded(key));
        let total = items.len();
        let shown = if expanded || total <= preview { total } else { preview };
        let hidden = total.saturating_sub(shown);

        let who_toggle = who.to_owned();
        let header_group = SharedString::from(format!("nt-sec-hdr-{pane_idx}-{key}"));
        let open_btn = open_all.map(|run| {
            tap(SharedString::from(format!("nt-sec-open-{pane_idx}-{key}")), move |p, _, _| {
                div()
                    .size(px(22.0))
                    .rounded(corner::CHIP)
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(l.ink.opacity(0.08 * p.light))
                    .child(glyph("arrow-up-right", 13.0, l.soft))
            })
            .size(px(22.0))
            .opacity(0.0)
            .group_hover(header_group.clone(), |s| s.opacity(1.0))
            .on_click(cx.listener(move |room, _, window, cx| {
                cx.stop_propagation();
                run(room, window, cx);
            }))
        });

        let header = div()
            .id(header_group.clone())
            .group(header_group)
            .w_full()
            .h(px(28.0))
            .px(px(8.0))
            .rounded(corner::SMALL)
            .bg(l.ink.opacity(0.045))
            .hover(move |s| s.bg(l.ink.opacity(0.07)))
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(l.ink.opacity(0.82))
                    .child(label),
            )
            .when_some(count, |d, c| {
                d.child(
                    kit::figures(div())
                        .text_size(px(11.5))
                        .text_color(l.soft)
                        .child(c),
                )
            })
            .child(Chevron::new(SharedString::from(format!("nt-chev-{pane_idx}-{key}")), !folded).size(8.5).ink(l.soft))
            .child(div().flex_1())
            .children(open_btn)
            .on_click(cx.listener(move |room, _, _, cx| {
                room.parts.sides.deck.of_mut(&who_toggle).toggle_folded(key);
                cx.notify();
            }));

        let mut col = div().w_full().flex().flex_col().gap(px(2.0)).child(header);
        if !folded {
            col = col.children(items.into_iter().take(shown));
            if hidden > 0 || (expanded && total > preview) {
                let who_more = who.to_owned();
                let more_label: String = if expanded {
                    t!("Mostrar menos").into()
                } else {
                    tf!("{n} más", n = hidden)
                };
                col = col.child(
                    div()
                        .id(SharedString::from(format!("nt-more-btn-{pane_idx}-{key}")))
                        .h(px(30.0))
                        .pl(px(32.0))
                        .pr(px(8.0))
                        .rounded(corner::SMALL)
                        .cursor_pointer()
                        .hover(move |s| s.bg(l.ink.opacity(0.05)))
                        .flex()
                        .items_center()
                        .text_size(px(12.5))
                        .text_color(l.soft)
                        .child(more_label)
                        .on_click(cx.listener(move |room, _, _, cx| {
                            room.parts.sides.deck.of_mut(&who_more).toggle_section_expanded(key);
                            cx.notify();
                        })),
                );
            }
        }
        col.into_any_element()
    }

    /// Compact single-line row (`32px`) used in `Más` and Search results (matches Capy's `pC`).
    #[allow(clippy::too_many_arguments)]
    fn launcher_compact_row(
        &self,
        id: SharedString,
        icon: &'static str,
        label: String,
        meta: Option<String>,
        shortcut: Option<&'static str>,
        on_click: impl Fn(&mut Room, &mut Window, &mut Context<Room>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let l = Look::of(cx);
        div()
            .id(id)
            .w_full()
            .h(px(32.0))
            .px(px(8.0))
            .rounded(corner::SMALL)
            .cursor_pointer()
            .hover(move |s| s.bg(l.ink.opacity(0.055)))
            .flex()
            .items_center()
            .gap(px(9.0))
            .child(div().w(px(16.0)).flex_none().flex().items_center().justify_center().child(glyph(icon, 14.5, l.soft)))
            .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).text_color(l.ink).child(label))
            .when_some(meta, |d, m| {
                d.child(
                    kit::figures(div())
                        .flex_none()
                        .max_w(px(120.0))
                        .truncate()
                        .text_size(px(12.0))
                        .text_color(l.soft)
                        .child(m),
                )
            })
            .when_some(shortcut, |d, k| {
                d.child(
                    div()
                        .min_w(px(18.0))
                        .h(px(18.0))
                        .px(px(4.0))
                        .rounded(corner::CHIP)
                        .border_1()
                        .border_color(l.ink.opacity(0.13))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(l.soft)
                        .child(k),
                )
            })
            .on_click(cx.listener(move |room, _, window, cx| on_click(room, window, cx)))
            .into_any_element()
    }

    /// Two-line live activity row (`44px`) used in `Te necesita`, `En curso`, `Subagentes`, `Pendientes`, `Pull requests`, and `En ejecución` (matches Capy's `dS`).
    #[allow(clippy::too_many_arguments)]
    fn launcher_two_line_row(
        &self,
        id: SharedString,
        icon: AnyElement,
        title: String,
        meta: String,
        trailing: Option<AnyElement>,
        action: Option<AnyElement>,
        on_click: impl Fn(&mut Room, &mut Window, &mut Context<Room>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let l = Look::of(cx);
        let group = SharedString::from(format!("row-grp-{id}"));
        div()
            .id(id)
            .group(group.clone())
            .w_full()
            .min_h(px(44.0))
            .px(px(8.0))
            .py(px(5.0))
            .rounded(corner::SMALL)
            .cursor_pointer()
            .hover(move |s| s.bg(l.ink.opacity(0.055)))
            .flex()
            .items_start()
            .gap(px(8.0))
            .child(div().w(px(16.0)).h(px(18.0)).flex_none().flex().items_center().justify_center().child(icon))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).line_height(px(17.0)).text_color(l.ink).child(title))
                            .when_some(trailing, |d, t| {
                                d.child(
                                    kit::figures(div())
                                        .flex_none()
                                        .text_size(px(11.5))
                                        .text_color(l.soft)
                                        .child(t),
                                )
                            }),
                    )
                    .when(!meta.is_empty(), |d| {
                        d.child(div().min_w_0().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(meta))
                    }),
            )
            .when_some(action, |d, act| {
                d.child(
                    div()
                        .flex_none()
                        .self_center()
                        .opacity(0.0)
                        .group_hover(group, |s| s.opacity(1.0))
                        .child(act),
                )
            })
            .on_click(cx.listener(move |room, _, window, cx| on_click(room, window, cx)))
            .into_any_element()
    }
}
