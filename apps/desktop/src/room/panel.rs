//! Capy-style right sidebar: multi-tab workspace per conversation or agent (`deck`),
//! optional side-by-side or stacked split panes (`TileSurface`), expand/restore (`⤢`),
//! right-click tab management, and the dynamic `+ New tab` launcher (`home`).
pub(crate) mod deck;
mod home;
pub(crate) mod jobs;
pub(crate) mod head;
mod place;
mod threads;
pub(crate) mod lantern;

use super::*;
use crate::{
    feel::tap,
    sides::{self, geometry},
    speech::{Edge, tip, tip::Named as _},
    typing::menu::{self, Entry},
};
use bruh_core::desk::Shipment;
use deck::{Axis, CloseOutcome, Tab, TabEntry};
use gpui_component::input::{Input, Textarea};

/// Minimum width of a single right-panel pane when split horizontally.
const SPLIT_USUAL: f32 = 760.0;

/// Uniform 28×28 Capy-style icon button for `pane_header` (exact midline alignment, subtle hover, tooltip below).
pub(crate) fn header_icon(
    id: impl Into<SharedString>,
    icon: &'static str,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let l = Look::of(cx);
    let id: SharedString = id.into();
    let label: SharedString = label.into();
    let tip_id: SharedString = format!("tip-{id}").into();
    let icon_btn = tap(id, move |p, _, _| {
        let bg = if active {
            l.ink.opacity(0.10 + 0.04 * p.light)
        } else {
            l.ink.opacity(if p.held { 0.11 } else { 0.06 * p.light })
        };
        let fg = if active {
            l.ink
        } else {
            l.ink.opacity(0.62 + 0.38 * p.light)
        };
        div()
            .size(px(28.0 * p.scale))
            .rounded(px(7.0))
            .flex()
            .items_center()
            .justify_center()
            .bg(bg)
            .child(glyph(icon, 15.0 * p.scale, fg))
    })
    .size(px(28.0))
    .flex_none()
    .aria_label(label.clone())
    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    .on_click(on_click);
    tip(tip_id, label)
        .edge(Edge::Trailing)
        .below()
        .child(icon_btn)
        .into_any_element()
}

impl Room {
    /// Whether any pane in the active conversation/agent workspace is expanded (`⤢`).
    pub(crate) fn panel_expanded(&self) -> bool {
        self.side.is_some()
            && !matches!(self.side, Some(Side::Settings | Side::Routines | Side::Canvas))
            && self.parts.sides.deck.expanded_for(&self.whose()).is_some()
    }

    pub(crate) fn side_width(&self, side: Side, window: &Window) -> f32 {
        let marks = &self.parts.sides.marks;
        let viewport = f32::from(window.viewport_size().width);
        // The canvas takes what the chat leaves, or all of the window, where the bar is not either.
        if side == Side::Canvas {
            return crate::canvas::width(
                marks.widths.get(sides::kind(side)).copied().unwrap_or_else(|| sides::usual(side)),
                viewport,
                marks.rail && !crate::canvas::lone(self),
                crate::canvas::lone(self),
            );
        }
        // Expanded pane (`⤢`) takes the entire workspace width beside the left rail.
        let who = self.whose();
        if self.parts.sides.deck.expanded_for(&who).is_some() {
            let taken = if self.parts.sides.rail_on() && !self.parts.sides.floating {
                geometry::BAR + geometry::inset()
            } else {
                geometry::inset() * 2.0
            };
            return (viewport - taken).max(geometry::NARROW).round();
        }
        // A horizontal split inside the right sidebar needs comfortable room for two panes.
        let horiz_split = self.parts.sides.deck.split_axis(&who) == Some(Axis::Horizontal);
        // A page that is going needs what the browser does, until the user says another width.
        let usual = if side == Side::File && crate::outputs::going(self) { Side::Web } else { side };
        let usual = if crate::explorer::beside(self) && side == Side::File {
            crate::explorer::WIDE
        } else {
            sides::usual(usual)
        };
        let per_thread = marks.workspaces.get(&who).and_then(|w| w.width);
        let mut wanted = per_thread
            .or_else(|| marks.widths.get(sides::kept_as(self, side)).copied())
            .unwrap_or(usual);
        if horiz_split {
            wanted = wanted.max(SPLIT_USUAL);
        }
        geometry::side_width(wanted, viewport - self.parts.sides.list.goal(), marks.rail)
    }

    /// Open a tab inside pane `pane_idx` and run any view-specific initialization.
    pub(crate) fn open_panel_tab(
        &mut self,
        pane_idx: usize,
        tab: Tab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let who = self.whose();
        let opened = self.parts.sides.deck.of_mut(&who).open_tab(pane_idx, tab);
        self.activate_tab(&opened, window, cx);
    }

    /// Synchronize `Room::side` and tool-specific state with a chosen `Tab`.
    fn activate_tab(&mut self, tab: &Tab, window: &mut Window, cx: &mut Context<Self>) {
        match tab {
            Tab::NewTab => {
                self.side = Some(Side::Home);
                cx.notify();
            }
            Tab::Changes => {
                crate::review::open_project(self, cx);
            }
            Tab::Pulls => {
                self.side = Some(Side::Pulls);
                cx.notify();
            }
            Tab::Pull { .. } => {
                self.side = Some(Side::Pull);
                cx.notify();
            }
            Tab::Threads => {
                self.side = Some(Side::Threads);
                cx.notify();
            }
            Tab::Files => {
                crate::explorer::open(self, cx);
            }
            Tab::File(Some(path)) => {
                crate::outputs::open_at(self, path.clone(), Default::default(), cx);
            }
            Tab::File(None) => {
                crate::outputs::list_or_file(self, cx);
            }
            Tab::Library => {
                crate::library::open(self, cx);
            }
            Tab::Web => {
                self.open_web(window, cx);
            }
            Tab::Terminal(id) => {
                crate::terminal::select_session(self, *id, cx);
            }
            Tab::Tasks => {
                self.side = Some(Side::Tasks);
                cx.notify();
            }
            Tab::Aside => {
                crate::aside::open(self, window, cx);
            }
            Tab::Simulator => {
                self.open_simulator(cx);
            }
            Tab::Computer => {
                self.open_computer(cx);
            }
            Tab::Canvas => {
                self.open_canvas(cx);
            }
            Tab::Subagent { id, name } => {
                self.parts.sides.deck.subagent = Some((id.clone(), name.clone()));
                self.side = Some(Side::Subagent);
                cx.notify();
            }
        }
    }

    /// Apply a close outcome returned by `Workspace`: focus remaining tab or close the right sidebar.
    fn apply_close(&mut self, outcome: CloseOutcome, window: &mut Window, cx: &mut Context<Self>) {
        match outcome {
            CloseOutcome::Stay(tab) => self.activate_tab(&tab, window, cx),
            CloseOutcome::ClosePanel => {
                self.side = None;
                cx.notify();
            }
        }
    }

    /// The place of the panel: as wide as what has come in of it. The panel is laid out once at its whole width and slides in
    /// with the edge of the chat, so nothing inside it moves around. Closing, it goes on being drawn until it is gone.
    pub(super) fn panel_slot(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.parts.sides;
        let (shown, wide, dragging) = (s.panel.value().clamp(0.0, 1.0), s.width.value(), s.dragging.is_some());
        let Some(side) = s.drawn.filter(|_| shown > 0.001) else {
            return div().w_0().flex_none().into_any_element();
        };
        // In a divided chat it goes under its own thread: `workspace` draws it.
        if self.panel_under(window) {
            return div().w_0().flex_none().into_any_element();
        }
        let expanded = self.panel_expanded();
        let what = crate::pane::of(self, crate::pane::Kind::Panel, cx);
        let strained = if dragging { crate::finish::strain(self.parts.sides.past) } else { 0.0 };
        let strained = crate::feel::follow("edge-limit", strained, crate::feel::smooth(0.16), window, cx);
        let slot = if expanded {
            div().flex_1().min_w_0().h_full().relative().child(div().size_full().opacity(shown).child(what))
        } else {
            div()
                .w(px(wide * shown))
                .h_full()
                .flex_none()
                .relative()
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .overflow_hidden()
                        .child(div().absolute().top_0().bottom_0().left_0().w(px(wide)).opacity(shown).child(what)),
                )
                .child(self.edge(side, wide, dragging, strained, cx))
        };
        slot.into_any_element()
    }

    /// The line between the chat and the panel: it widens the panel, and two clicks give it back its usual width.
    fn edge(&mut self, side: Side, wide: f32, dragging: bool, strained: f32, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let hot = dragging || self.parts.sides.hot.as_deref() == Some("edge");
        let hint = div()
            .absolute()
            .left(px(3.5))
            .w(px(4.0))
            .h(px(42.0))
            .rounded_full()
            .bg(if dragging { gpui_component::Theme::global(cx).primary } else { l.ink.opacity(0.4) });
        let hint = if cx.reduce_motion() {
            hint.opacity(if hot { 1.0 } else { 0.0 }).into_any_element()
        } else {
            hint.with_animation(
                ("edge-hint", hot as usize),
                Animation::new(std::time::Duration::from_millis(140)).with_easing(crate::feel::ease_out),
                move |d, t| d.opacity(if hot { t } else { 0.0 }),
            )
            .into_any_element()
        };
        div()
            .id("edge")
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(-5.5))
            .w(px(11.0))
            .flex()
            .items_center()
            .cursor_col_resize()
            .occlude()
            .says(t!("Cambiar el ancho"), "")
            .child(div().absolute().top_0().bottom_0().left(px(5.0)).w(px(1.0)).bg(l.ink.opacity(0.09)))
            .child(hint)
            .child(crate::finish::limit_glow(self.parts.sides.past_at, strained, gpui_component::Theme::global(cx).primary))
            .on_hover(cx.listener(|room, on: &bool, _, cx| {
                let s = &mut room.parts.sides;
                if *on {
                    s.hot = Some("edge".into());
                } else if s.hot.as_deref() == Some("edge") {
                    s.hot = None;
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |room, e: &MouseDownEvent, window, cx| {
                    if e.click_count == 2 {
                        let key = sides::kept_as(room, side);
                        room.parts.sides.marks.widths.remove(key);
                        let who = room.whose();
                        if let Some(ws) = room.parts.sides.marks.workspaces.get_mut(&who) {
                            ws.width = None;
                        }
                        let usual = room.side_width(side, window);
                        if cx.reduce_motion() {
                            room.parts.sides.width.jump(usual);
                        } else {
                            room.parts.sides.width.ease(usual, 0.2, crate::feel::ease_out);
                        }
                        room.parts.sides.keep();
                    } else {
                        room.parts.sides.dragging = Some(wide - (f32::from(window.viewport_size().width) - f32::from(e.position.x)));
                        (room.parts.sides.past, room.parts.sides.past_at) = (0.0, f32::from(e.position.y));
                    }
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    /// Render the right sidebar (single pane or split tile surface).
    pub(super) fn panel(&mut self, side: Side, chat: Option<&Chat>, wide: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // Canvas owns its own full header and floating corner controls.
        if side == Side::Canvas {
            return crate::canvas::panel(self, wide, window, cx);
        }
        let who = self.whose();
        let (has_split, split_axis, split_ratio, expanded) = {
            let ws = self.parts.sides.deck.of_mut(&who);
            (
                ws.has_split(),
                ws.secondary.as_ref().map(|(a, _, _)| *a),
                ws.secondary.as_ref().map(|(_, r, _)| *r).unwrap_or(0.5),
                ws.expanded,
            )
        };
        let panel_under = self.panel_under(window);
        let root_close = !panel_under;

        // If a single pane is expanded (`⤢`), show only that pane across the whole panel.
        if let Some(exp_idx) = expanded {
            let idx = if exp_idx == 1 && has_split { 1 } else { 0 };
            let inner = self.pane_view(idx, wide, root_close, chat, window, cx);
            return div().size_full().flex().flex_col().child(inner).into_any_element();
        }

        // Single pane (default).
        if !has_split {
            let inner = self.pane_view(0, wide, root_close, chat, window, cx);
            return div().size_full().flex().flex_col().child(inner).into_any_element();
        }

        // Split tile surface (Capy's `TileSurface`: `Axis::Horizontal` side-by-side or `Axis::Vertical` stacked).
        let axis = split_axis.unwrap_or(Axis::Horizontal);
        let across = axis == Axis::Horizontal;
        let primary_wide = if across { (wide * split_ratio).round() } else { wide };
        let secondary_wide = if across { (wide - primary_wide).max(1.0) } else { wide };
        let first = self.pane_view(0, primary_wide, !across && root_close, chat, window, cx);
        let second = self.pane_view(1, secondary_wide, across && root_close, chat, window, cx);
        let bounds_cell = self.parts.sides.deck.split_bounds.clone();
        let divider = self.panel_split_divider(across, split_ratio, cx);

        div()
            .id("panel-tile-surface")
            .size_full()
            .relative()
            .flex()
            .when(!across, |d| d.flex_col())
            .child(canvas(move |b, _, _| bounds_cell.set(b), |_, _, _, _| {}).absolute().inset_0())
            .child(
                div()
                    .relative()
                    .overflow_hidden()
                    .min_w_0()
                    .min_h_0()
                    .flex_none()
                    .when(across, |d| d.w(px(primary_wide)).h_full())
                    .when(!across, |d| d.h(relative(split_ratio)).w_full())
                    .child(first),
            )
            .child(
                div()
                    .relative()
                    .overflow_hidden()
                    .min_w_0()
                    .min_h_0()
                    .flex_1()
                    .child(second),
            )
            .child(divider)
            .into_any_element()
    }

    /// Draggable divider between two split panes inside the right sidebar (double-click resets to 50/50).
    fn panel_split_divider(&self, across: bool, at: f32, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let resizing = self.parts.sides.deck.resizing_split;
        let who = self.whose();
        let mut grip = div()
            .id("panel-split-divider")
            .absolute()
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .cursor(if across { CursorStyle::ResizeLeftRight } else { CursorStyle::ResizeUpDown })
            .when(across, |d| d.top_0().ml(px(-4.0)).w(px(9.0)).h_full())
            .when(!across, |d| d.left_0().mt(px(-4.0)).h(px(9.0)).w_full())
            .child(
                div()
                    .absolute()
                    .bg(l.ink.opacity(0.11))
                    .when(across, |d| d.left(px(4.0)).w(px(1.0)).h_full())
                    .when(!across, |d| d.top(px(4.0)).h(px(1.0)).w_full()),
            )
            .child(
                div()
                    .rounded_full()
                    .bg(if resizing { gpui_component::Theme::global(cx).primary } else { l.ink.opacity(0.22) })
                    .when(across, |d| d.w(px(3.0)).h(px(30.0)))
                    .when(!across, |d| d.h(px(3.0)).w(px(30.0))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |room, e: &MouseDownEvent, _, cx| {
                    if e.click_count == 2 {
                        room.parts.sides.deck.of_mut(&who).set_ratio(0.5);
                    } else {
                        room.parts.sides.deck.resizing_split = true;
                    }
                    cx.stop_propagation();
                    cx.notify();
                }),
            );
        grip = if across { grip.left(relative(at)) } else { grip.top(relative(at)) };
        if resizing {
            let me = cx.weak_entity();
            grip = grip.child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let held = me.clone();
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture {
                                let _ = held.update(cx, |room, cx| {
                                    if e.pressed_button != Some(MouseButton::Left) {
                                        room.parts.sides.deck.resizing_split = false;
                                    } else {
                                        let b = room.parts.sides.deck.split_bounds.get();
                                        let delta = e.position - b.origin;
                                        let (pos, len) = if across {
                                            (f32::from(delta.x), f32::from(b.size.width))
                                        } else {
                                            (f32::from(delta.y), f32::from(b.size.height))
                                        };
                                        if len > 1.0 {
                                            let who = room.whose();
                                            room.parts.sides.deck.of_mut(&who).set_ratio(pos / len);
                                        }
                                    }
                                    cx.notify();
                                });
                            }
                        });
                        let done = me.clone();
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture {
                                let _ = done.update(cx, |room, cx| {
                                    room.parts.sides.deck.resizing_split = false;
                                    cx.notify();
                                });
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            );
        }
        grip.into_any_element()
    }

    /// Render a single pane inside the right sidebar: Capy tab strip header + optional contextual sub-bar + active body.
    fn pane_view(
        &mut self,
        pane_idx: usize,
        wide: f32,
        show_close_panel: bool,
        chat: Option<&Chat>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let who = self.whose();
        let (tabs, active_idx, expanded, has_closed) = {
            let ws = self.parts.sides.deck.of_mut(&who);
            let p = ws.pane(pane_idx).unwrap_or(&ws.primary);
            (
                p.tabs.clone(),
                p.active,
                ws.expanded == Some(pane_idx),
                !ws.closed.is_empty(),
            )
        };
        let active_tab = tabs
            .get(active_idx)
            .map(|e| e.tab.clone())
            .unwrap_or(Tab::NewTab);
        let active_side = active_tab.side();

        let header = self.pane_header(
            pane_idx,
            &tabs,
            active_idx,
            &active_tab,
            expanded,
            has_closed,
            show_close_panel,
            cx,
        );
        let subbar = self.pane_subbar(&active_tab, cx);
        let body = self.pane_body(pane_idx, &active_tab, chat, wide, window, cx);

        let l = Look::of(cx);
        let sheet = matches!(
            active_side,
            Side::Changes | Side::Terminal | Side::Simulator | Side::Computer
        )
        .then(|| l.sheet);

        div()
            .id(SharedString::from(format!("right-pane-{pane_idx}")))
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .when_some(sheet, |d, c| d.bg(c.opacity(0.9)))
            .when(active_side == Side::Aside, |d| {
                d.relative().child(crate::scenery::beam(crate::scenery::Spot::Aside, cx))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |room, _, window, cx| {
                    let who = room.whose();
                    let tab = {
                        let ws = room.parts.sides.deck.of_mut(&who);
                        if ws.focused == pane_idx {
                            None
                        } else {
                            ws.focused = pane_idx;
                            ws.pane(pane_idx).and_then(|p| p.active_tab()).cloned()
                        }
                    };
                    if let Some(tab) = tab {
                        room.activate_tab(&tab, window, cx);
                    }
                }),
            )
            .on_key_down(cx.listener(move |room, e: &KeyDownEvent, window, cx| {
                let slot = pane_idx.min(1);
                if active_tab != Tab::NewTab || e.keystroke.modifiers.modified() {
                    return;
                }
                let search_focused = room
                    .parts
                    .sides
                    .deck
                    .search[slot]
                    .as_ref()
                    .is_some_and(|f| f.read(cx).focus_handle(cx).is_focused(window));
                if search_focused {
                    return;
                }
                match e.keystroke.key.as_str() {
                    "/" => {
                        room.focus_launcher_search(pane_idx, window, cx);
                        cx.stop_propagation();
                    }
                    "b" => {
                        room.open_panel_tab(pane_idx, Tab::Web, window, cx);
                        cx.stop_propagation();
                    }
                    "x" => {
                        room.open_panel_tab(pane_idx, Tab::Terminal(None), window, cx);
                        cx.stop_propagation();
                    }
                    "f" => {
                        room.open_panel_tab(pane_idx, Tab::Files, window, cx);
                        cx.stop_propagation();
                    }
                    "c" => {
                        room.open_panel_tab(pane_idx, Tab::Aside, window, cx);
                        cx.stop_propagation();
                    }
                    "d" => {
                        room.open_panel_tab(pane_idx, Tab::Changes, window, cx);
                        cx.stop_propagation();
                    }
                    "p" => {
                        room.open_panel_tab(pane_idx, Tab::Pulls, window, cx);
                        cx.stop_propagation();
                    }
                    "t" => {
                        room.open_panel_tab(pane_idx, Tab::Threads, window, cx);
                        cx.stop_propagation();
                    }
                    "l" => {
                        room.open_panel_tab(pane_idx, Tab::Library, window, cx);
                        cx.stop_propagation();
                    }
                    "o" => {
                        room.open_panel_tab(pane_idx, Tab::File(None), window, cx);
                        cx.stop_propagation();
                    }
                    "k" if crate::computer::possible() => {
                        room.open_panel_tab(pane_idx, Tab::Computer, window, cx);
                        cx.stop_propagation();
                    }
                    "a" => {
                        crate::room::settings::automations::page::visit(room, window, cx);
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }))
            .child(header)
            .children(subbar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(body),
            )
            .into_any_element()
    }

    /// Capy's top header strip (`PaneTabStrip` + pinned `+` + inline view actions + `⤢` expand + `◧` close).
    #[allow(clippy::too_many_arguments)]
    fn pane_header(
        &mut self,
        pane_idx: usize,
        tabs: &[TabEntry],
        active_idx: usize,
        active_tab: &Tab,
        expanded: bool,
        has_closed: bool,
        show_close_panel: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let l = Look::of(cx);
        let dark = l.paper.l < 0.5;
        let active_bg = l.ink.opacity(if dark { 0.13 } else { 0.075 });
        let task_dot = jobs::indicator(self, &l);
        let pull_ink = crate::pulls::tint_of(self, cx);
        let total = tabs.len();
        let tab_ids: Vec<u64> = tabs.iter().map(|e| e.id).collect();
        let slot = pane_idx.min(1);
        let scroll = self.parts.sides.deck.strip_scroll[slot].clone();
        let strip_w = f32::from(scroll.bounds().size.width).round() as i32;
        let state = (Some(active_idx), total, strip_w);
        if self.parts.sides.deck.strip_state[slot] != state || strip_w <= 0 {
            self.parts.sides.deck.strip_state[slot] = state;
            self.parts.sides.deck.strip_wants[slot].set(Some(active_idx));
        }
        let wants = self.parts.sides.deck.strip_wants[slot].clone();

        let pills: Vec<AnyElement> = tabs
            .iter()
            .enumerate()
            .map(|(i, entry)| {
                let on = i == active_idx;
                let is_new = entry.tab == Tab::NewTab;
                let id = entry.id;
                let tab_for_click = entry.tab.clone();
                let tab_for_close = entry.tab.clone();
                let tab_for_mid = entry.tab.clone();
                let group = SharedString::from(format!("pane-tab-{pane_idx}-{id}"));
                let title = match &entry.tab {
                    Tab::Terminal(tid) => crate::terminal::tab_title(self, *tid),
                    other => other.title(),
                };
                let icon_name = entry.tab.icon();
                let icon_color = match (&entry.tab, pull_ink) {
                    (Tab::Pull { .. }, Some(ink)) => ink,
                    _ => l.ink.opacity(if on { 0.88 } else { 0.56 }),
                };
                let tab_icon: AnyElement = match &entry.tab {
                    Tab::File(Some(path)) => crate::cards::files::mark(path, 14.0, cx).into_any_element(),
                    _ => glyph(icon_name, 13.5, icon_color).into_any_element(),
                };
                let live_dot = match &entry.tab {
                    _ if on => None,
                    Tab::Terminal(tid) if crate::terminal::tab_busy(self, *tid) => Some(l.good),
                    Tab::Tasks => task_dot,
                    _ => None,
                };
                // Show close button on hover, or on active non-blank tabs (and on NewTab when > 1 tab).
                let show_x = !is_new || total > 1;
                let close_btn = show_x.then(|| {
                    div()
                        .id(SharedString::from(format!("pane-tab-x-{pane_idx}-{id}")))
                        .size(px(16.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.5))
                        .cursor_pointer()
                        .hover(move |s| s.bg(l.ink.opacity(0.13)))
                        .when(!on, |d| d.opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0)))
                        .child(glyph("x", 10.5, l.soft))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |room, _, window, cx| {
                            cx.stop_propagation();
                            match &tab_for_close {
                                Tab::File(Some(path)) => crate::outputs::forget_tab(room, path),
                                Tab::Terminal(Some(tid)) => crate::terminal::close_session(room, *tid, window, cx),
                                _ => {}
                            }
                            let who = room.whose();
                            let out = room.parts.sides.deck.of_mut(&who).close_tab(pane_idx, id);
                            room.apply_close(out, window, cx);
                        }))
                });

                let tab_tip = match &entry.tab {
                    Tab::File(Some(path)) => Some(path.to_string_lossy().into_owned()),
                    Tab::Terminal(tid) => crate::terminal::tab_folder_tip(self, *tid),
                    _ => None,
                };
                let ids_ctx = tab_ids.clone();
                let pill = div()
                    .id(group.clone())
                    .group(group)
                    .h(px(28.0))
                    .max_w(px(180.0))
                    .flex_none()
                    .pl(px(8.0))
                    .pr(px(if show_x { 5.0 } else { 9.0 }))
                    .rounded(px(7.0))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .when(on, |d| d.bg(active_bg))
                    .when(!on, |d| d.hover(move |s| s.bg(l.ink.opacity(0.05))))
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .flex()
                            .items_center()
                            .child(tab_icon)
                            .when_some(live_dot, |d, color| {
                                d.child(div().absolute().top(px(-2.0)).right(px(-2.0)).size(px(5.0)).rounded_full().bg(color))
                            }),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .line_height(px(16.0))
                            .when(is_new, |d| d.italic())
                            .when(on && !is_new, |d| d.font_weight(FontWeight::MEDIUM))
                            .text_color(if on {
                                if is_new { l.ink.opacity(0.85) } else { l.ink }
                            } else {
                                l.soft
                            })
                            .child(title),
                    )
                    .children(close_btn)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |room, _, window, cx| {
                        let who = room.whose();
                        room.parts.sides.deck.of_mut(&who).select_tab(pane_idx, id);
                        room.activate_tab(&tab_for_click, window, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(move |room, _, window, cx| {
                            cx.stop_propagation();
                            match &tab_for_mid {
                                Tab::File(Some(path)) => crate::outputs::forget_tab(room, path),
                                Tab::Terminal(Some(tid)) => crate::terminal::close_session(room, *tid, window, cx),
                                _ => {}
                            }
                            let who = room.whose();
                            let out = room.parts.sides.deck.of_mut(&who).close_tab(pane_idx, id);
                            room.apply_close(out, window, cx);
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |room, e: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            room.open_tab_menu(pane_idx, id, i, &ids_ctx, has_closed, e.position, window, cx);
                        }),
                    );
                match tab_tip {
                    Some(text) => tip(SharedString::from(format!("tip-pane-tab-{pane_idx}-{id}")), text)
                        .edge(Edge::Center)
                        .below()
                        .child(pill)
                        .into_any_element(),
                    None => pill.into_any_element(),
                }
            })
            .collect();

        // `+` button sits right after the clipped tab strip (exact 28×28 Capy alignment, never collides with trailing actions).
        let plus_btn = tip(SharedString::from(format!("tip-pane-plus-{pane_idx}")), t!("Nueva pestaña"))
            .edge(Edge::Center)
            .below()
            .child(
                tap(SharedString::from(format!("pane-plus-{pane_idx}")), move |p, _, _| {
                    div()
                        .size(px(28.0 * p.scale))
                        .rounded(px(7.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(l.ink.opacity(if p.held { 0.11 } else { 0.06 * p.light }))
                        .child(glyph("plus", 15.0 * p.scale, l.ink.opacity(0.62 + 0.38 * p.light)))
                })
                .size(px(28.0))
                .flex_none()
                .aria_label(t!("Nueva pestaña"))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |room, _, window, cx| {
                    let who = room.whose();
                    room.parts.sides.deck.of_mut(&who).open_new_tab(pane_idx);
                    room.side = Some(Side::Home);
                    room.focus_launcher_search(pane_idx, window, cx);
                })),
            );

        // Compact 28×28 view actions hosted inline on the right of the tab header instead of wasting an extra bar.
        let mut inline_tools: Vec<AnyElement> = Vec::new();
        match active_tab {
            Tab::File(_) if self.parts.outputs.file.is_some() => {
                inline_tools.extend(crate::outputs::header_tools(self, cx));
            }
            Tab::Pulls | Tab::Pull { .. } => inline_tools.push(crate::pulls::again(self, cx).into_any_element()),
            Tab::Aside => inline_tools.extend(crate::aside::tools(self, cx)),
            Tab::Terminal(_) => {
                inline_tools.push(crate::terminal::add_button(self, pane_idx, cx));
            }
            Tab::Subagent { id, .. } => {
                inline_tools.extend(crate::crew::panel::header_tools(self, id, cx));
            }
            _ => {}
        }
        let tools_divider = (!inline_tools.is_empty()).then(|| {
            div()
                .w(px(1.0))
                .h(px(14.0))
                .mx(px(2.0))
                .flex_none()
                .bg(l.ink.opacity(0.1))
        });

        // Trailing controls: inline view actions + uniform 28×28 Expand (`⤢`) + Close panel (`◧`, Capy clean style without gray circle).
        let expand_tip = if expanded { t!("Restaurar paneles") } else { t!("Expandir panel") };
        let expand_btn = header_icon(
            format!("pane-expand-{pane_idx}"),
            if expanded { "minimize-2" } else { "maximize-2" },
            expand_tip,
            expanded,
            cx.listener(move |room, _, _, cx| {
                let who = room.whose();
                let ws = room.parts.sides.deck.of_mut(&who);
                ws.toggle_expand(pane_idx);
                if let Some(tab) = ws.active_tab() {
                    room.side = Some(tab.side());
                }
                cx.notify();
            }),
            cx,
        );

        let close_panel_btn = show_close_panel.then(|| {
            let keys = crate::hotkeys::label(crate::hotkeys::Act::Panel);
            let btn = tap("panel-button", move |p, _, _| {
                div()
                    .size(px(28.0 * p.scale))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(l.ink.opacity(if p.held { 0.11 } else { 0.06 * p.light }))
                    .child(glyph("panel-right", 15.0 * p.scale, l.ink.opacity(0.62 + 0.38 * p.light)))
            })
            .size(px(28.0))
            .flex_none()
            .aria_label(t!("Ocultar el panel"))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|room, _, _, cx| crate::outputs::toggle(room, cx)));
            tip("tip-panel-button", t!("Ocultar el panel"))
                .keys(keys)
                .edge(Edge::Trailing)
                .below()
                .child(btn)
                .into_any_element()
        });

        let pills_scroller = crate::frost::fade_sides(
            div()
                .id(SharedString::from(format!("pane-strip-{pane_idx}")))
                .min_w_0()
                .flex_shrink(1.0)
                .h(px(28.0))
                .flex()
                .items_center()
                .gap(px(3.0))
                .overflow_x_scroll()
                .restrict_scroll_to_axis()
                .track_scroll(&scroll)
                .children(pills),
            scroll.clone(),
        )
        .min_w_0()
        .flex_shrink(1.0)
        .h(px(28.0))
        .flex()
        .items_center()
        .overflow_hidden()
        .child(crate::frost::reveal(scroll, wants));

        // With the whole page for it and the bar away, the tab of the frame is over its left end.
        let lead = if expanded { sides::shell::lead(self) } else { 0.0 };
        div()
            .h(px(geometry::HEAD))
            .flex_none()
            .w_full()
            .pl(px(10.0 + lead))
            .pr(px(10.0))
            .border_b_1()
            .border_color(l.ink.opacity(0.08))
            .flex()
            .items_center()
            .gap(px(6.0))
            .window_control_area(WindowControlArea::Drag)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(28.0))
                    .flex()
                    .items_center()
                    .gap(px(3.0))
                    .overflow_hidden()
                    .child(pills_scroller)
                    .child(plus_btn),
            )
            .child(
                div()
                    .flex_none()
                    .h(px(28.0))
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .children(inline_tools)
                    .children(tools_divider)
                    .child(expand_btn)
                    .children(close_panel_btn),
            )
            .into_any_element()
    }

    /// Capy's tab right-click menu (`RailMenuItems`: close variants, split right/down, reopen closed).
    #[allow(clippy::too_many_arguments)]
    fn open_tab_menu(
        &self,
        pane_idx: usize,
        tab_id: u64,
        pos: usize,
        all_ids: &[u64],
        has_closed: bool,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let me = cx.weak_entity();
        let has_others = all_ids.len() > 1;
        let has_left = pos > 0;
        let has_right = pos + 1 < all_ids.len();

        let close_with = |f: fn(&mut deck::Workspace, usize, u64) -> CloseOutcome| {
            let me = me.clone();
            move |window: &mut Window, cx: &mut App| {
                let _ = me.update(cx, |room, cx| {
                    let who = room.whose();
                    let before: Vec<std::path::PathBuf> = room
                        .parts
                        .sides
                        .deck
                        .of(&who)
                        .and_then(|w| w.pane(pane_idx))
                        .map(|p| {
                            p.tabs
                                .iter()
                                .filter_map(|e| match &e.tab {
                                    Tab::File(Some(path)) => Some(path.clone()),
                                    _ => None,
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let before_terms: Vec<u64> = room
                        .parts
                        .sides
                        .deck
                        .of(&who)
                        .and_then(|w| w.pane(pane_idx))
                        .map(|p| {
                            p.tabs
                                .iter()
                                .filter_map(|e| match &e.tab {
                                    Tab::Terminal(Some(tid)) => Some(*tid),
                                    _ => None,
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let out = f(room.parts.sides.deck.of_mut(&who), pane_idx, tab_id);
                    for path in before {
                        let still_open = room.parts.sides.deck.of(&who).is_some_and(|w| {
                            w.primary
                                .tabs
                                .iter()
                                .chain(w.secondary.iter().flat_map(|(_, _, s)| s.tabs.iter()))
                                .any(|e| matches!(&e.tab, Tab::File(Some(p)) if p == &path))
                        });
                        if !still_open {
                            crate::outputs::forget_tab(room, &path);
                        }
                    }
                    for tid in before_terms {
                        let still_open = room.parts.sides.deck.of(&who).is_some_and(|w| {
                            w.primary
                                .tabs
                                .iter()
                                .chain(w.secondary.iter().flat_map(|(_, _, s)| s.tabs.iter()))
                                .any(|e| matches!(&e.tab, Tab::Terminal(Some(t)) if *t == tid))
                        });
                        if !still_open {
                            crate::terminal::close_session(room, tid, window, cx);
                        }
                    }
                    room.apply_close(out, window, cx);
                });
            }
        };

        let entries = vec![
            Entry::row(t!("Cerrar pestaña"), close_with(deck::Workspace::close_tab)).icon("x"),
            Entry::row(t!("Cerrar las demás"), close_with(deck::Workspace::close_others))
                .icon("x")
                .enabled(has_others),
            Entry::row(t!("Cerrar a la izquierda"), close_with(deck::Workspace::close_left))
                .icon("x")
                .enabled(has_left),
            Entry::row(t!("Cerrar a la derecha"), close_with(deck::Workspace::close_right))
                .icon("x")
                .enabled(has_right),
            Entry::row(t!("Cerrar todas"), close_with(|ws, idx, _| ws.close_all(idx))).icon("x"),
            Entry::line(),
            Entry::row(t!("Dividir a la derecha"), {
                let me = me.clone();
                move |window, cx| {
                    let _ = me.update(cx, |room, cx| {
                        let who = room.whose();
                        let active = room.parts.sides.deck.of_mut(&who).split_tab(pane_idx, tab_id, Axis::Horizontal);
                        room.activate_tab(&active, window, cx);
                    });
                }
            })
            .icon("split-right"),
            Entry::row(t!("Dividir hacia abajo"), {
                let me = me.clone();
                move |window, cx| {
                    let _ = me.update(cx, |room, cx| {
                        let who = room.whose();
                        let active = room.parts.sides.deck.of_mut(&who).split_tab(pane_idx, tab_id, Axis::Vertical);
                        room.activate_tab(&active, window, cx);
                    });
                }
            })
            .icon("split-bottom"),
            Entry::line(),
            Entry::row(t!("Reabrir pestaña cerrada"), {
                let me = me.clone();
                move |window, cx| {
                    let _ = me.update(cx, |room, cx| {
                        let who = room.whose();
                        if let Some(tab) = room.parts.sides.deck.of_mut(&who).reopen_closed(pane_idx) {
                            room.activate_tab(&tab, window, cx);
                        }
                    });
                }
            })
            .icon("rotate-ccw")
            .enabled(has_closed),
        ];
        menu::open(entries, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx);
    }

    /// Clean contextual sub-toolbar below the tab strip — ONLY for views that genuinely carry a full toolbar
    /// (single-button actions like Pulls refresh, Aside tools, and single-Terminal `+` live inline in `pane_header`).
    fn pane_subbar(&mut self, tab: &Tab, cx: &mut Context<Self>) -> Option<AnyElement> {
        let l = Look::of(cx);
        let bar = |inner: AnyElement| {
            div()
                .h(px(32.0))
                .flex_none()
                .w_full()
                .px(px(10.0))
                .border_b_1()
                .border_color(l.ink.opacity(0.07))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(inner)
                .into_any_element()
        };
        match tab {
            Tab::Changes if crate::review::has_header(self) => Some(bar(crate::review::header(self, cx))),
            Tab::File(_) => {
                // Only versioned media pieces carry a back + version sub-bar; regular open files host wrap/`…` inline in `pane_header`.
                crate::outputs::piece_line(self, cx)
                    .map(|piece_bar| div().flex_none().w_full().border_b_1().border_color(l.ink.opacity(0.07)).child(piece_bar).into_any_element())
            }
            Tab::Simulator => Some(bar(crate::simulator::header(self, cx))),
            Tab::Computer => Some(bar(crate::computer::header(self, cx))),
            _ => None,
        }
    }

    /// Render the content body of an active tab inside pane `pane_idx`.
    fn pane_body(
        &mut self,
        pane_idx: usize,
        tab: &Tab,
        chat: Option<&Chat>,
        wide: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match tab {
            Tab::NewTab => self.home(pane_idx, wide, window, cx),
            Tab::Tasks => self.tasks(window, cx),
            Tab::Threads => self.threads(cx),
            Tab::Pulls => crate::pulls::beside(self, false, wide, window, cx),
            Tab::Pull { .. } => crate::pulls::beside(self, true, wide, window, cx),
            Tab::Changes if self.parts.review.shipping => self.changes(chat, window, cx),
            Tab::Changes => crate::review::page(self, window, cx),
            Tab::Web => crate::web::bar::page(self, wide, window, cx),
            Tab::Terminal(id) => {
                let who = self.whose();
                let (focused_pane, both_terminal) = self
                    .parts
                    .sides
                    .deck
                    .of(&who)
                    .map(|w| {
                        let both = w.has_split()
                            && matches!(w.primary.active_tab(), Some(Tab::Terminal(_)))
                            && w.pane(1).is_some_and(|p| matches!(p.active_tab(), Some(Tab::Terminal(_))));
                        (w.focused_pane(), both)
                    })
                    .unwrap_or((0, false));
                let interactive = !both_terminal || pane_idx == focused_pane;
                crate::terminal::stage(self, *id, pane_idx, interactive, window, cx)
            }
            Tab::Simulator => crate::simulator::page(self, window, cx),
            Tab::Computer => crate::computer::page(self, window, cx),
            Tab::File(_) => crate::outputs::page(self, wide, window, cx),
            Tab::Files => crate::explorer::page(self, window, cx),
            Tab::Library => crate::library::page(self, window, cx),
            Tab::Aside => crate::aside::panel(self, window, cx),
            Tab::Subagent { id, .. } => crate::crew::panel::in_panel(self, id, window, cx),
            Tab::Canvas => crate::canvas::panel(self, wide, window, cx),
        }
    }

    fn changes(&mut self, chat: Option<&Chat>, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let Some(c) = chat.filter(|c| c.project.is_some()) else {
            return div()
                .p(px(14.0))
                .child(note(t!("Abre una conversación con un proyecto y aquí verás lo que cambia, su rama y su pull request."), cx))
                .into_any_element();
        };
        let git = &c.ship.git;
        if !git.is_object() {
            return div()
                .p(px(14.0))
                .child(note(t!("Sin git no hay ramas ni pull request, pero puedes deshacer los cambios de cada respuesta."), cx))
                .into_any_element();
        }
        let of = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_owned();
        let (dirty, busy) = (git["dirty"].as_u64().unwrap_or(0), !c.ship.busy.is_empty());
        let (branch, trunk, pull) = (of(git, "branch"), of(git, "trunk"), c.ship.pull.clone());
        let has = pull["state"] == "OPEN";
        let github = of(git, "remote").contains("github");
        let mut out = div().id("changes").flex_1().min_h_0().overflow_y_scroll().px(px(14.0)).pb(px(14.0)).flex().flex_col().gap(px(10.0));
        out = out.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(glyph("git-branch", 18.0, l.ink))
                .child(div().min_w_0().truncate().child(branch.clone()))
                .child(div().flex_1())
                .child(note(
                    if dirty == 0 {
                        t!("Sin cambios por confirmar").into()
                    } else {
                        tf!("{} por confirmar", bruh_core::desk::counted(dirty as usize))
                    },
                    cx,
                )),
        );
        if c.copy.is_some() {
            out = out.child(
                card(cx)
                    .child(note(t!("Trabaja en una copia aparte. Tu proyecto sigue como lo tenías."), cx))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .child(button("bring", t!("Unir al proyecto"), true, cx).on_click(cx.listener(|room, _, _, cx| {
                                let Some(id) = room.chat.clone() else { return };
                                room.later(cx, move |d| {
                                    d.bring(&id).map(|n| {
                                        if n == 0 {
                                            t!("No había nada nuevo. Quité la copia.").into()
                                        } else {
                                            tf!("Uní {} y quité la copia.", bruh_core::desk::counted(n))
                                        }
                                    })
                                });
                            })))
                            .child(
                                button(
                                    "drop",
                                    if self.risky.as_deref() == Some("copia") { t!("Descartar de verdad") } else { t!("Descartar la copia") },
                                    false,
                                    cx,
                                )
                                .on_click(cx.listener(|room, _, _, cx| {
                                    let Some(id) = room.chat.clone() else { return };
                                    // The first click only asks.
                                    if room.risky.as_deref() != Some("copia") {
                                        room.risky = Some("copia".into());
                                        return cx.notify();
                                    }
                                    room.risky = None;
                                    room.later(cx, move |d| d.drop_copy(&id, true).map(|_| t!("Quité la copia. El proyecto no cambió.").into()));
                                })),
                            ),
                    ),
            );
        }
        if has {
            out = out.child(self.pull(c, &pull, cx));
        }
        let unpushed = git["unpushed"].as_u64().unwrap_or(0);
        if dirty > 0 || unpushed > 0 || (!has && github && branch != trunk) {
            let mut form = card(cx)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().flex_1().min_w_0().child(title(
                            if has {
                                t!("Subir a la pull request")
                            } else if github {
                                t!("Confirmar y abrir una pull request")
                            } else {
                                t!("Confirmar")
                            },
                            cx,
                        )))
                        .child(
                            button("propose", if self.proposing { t!("Escribiendo…") } else { t!("Proponer") }, false, cx)
                                .when(self.proposing, |d| d.opacity(0.45))
                                .on_click(cx.listener(|room, _, window, cx| room.propose(window, cx))),
                        ),
                )
                .child(Input::new(&self.fields.message));
            if !has && github {
                form = form.child(Input::new(&self.fields.title)).child(Textarea::new(&self.fields.body));
            }
            let up = |pull: bool, draft: bool| {
                cx.listener(move |room: &mut Room, _: &ClickEvent, _, cx| {
                    let Some(id) = room.chat.clone() else { return };
                    let (message, name, body) = (
                        room.fields.message.read(cx).value().trim().to_string(),
                        room.fields.title.read(cx).value().trim().to_string(),
                        room.fields.body.read(cx).value().to_string(),
                    );
                    let name = if name.is_empty() { message.clone() } else { name };
                    if message.is_empty() && name.is_empty() {
                        room.notice = Some(t!("Escribe qué cambia.").into());
                        return cx.notify();
                    }
                    room.desk.ship(
                        &id,
                        Shipment {
                            message: if message.is_empty() { name.clone() } else { message },
                            pull: pull.then_some((name, body)),
                            draft,
                        },
                    );
                    cx.notify();
                })
            };
            let mut row = div().flex().flex_wrap().gap(px(8.0));
            if !has && github {
                row = row
                    .child(button("open", t!("Abrir pull request"), true, cx).on_click(up(true, false)))
                    .child(button("draft", t!("Como borrador"), false, cx).on_click(up(true, true)));
            }
            row = row.child(button("push", t!("Confirmar y subir"), has, cx).on_click(up(false, false)));
            out = out.child(
                form.child(row.when(busy, |d| d.opacity(0.45)))
                    .child(note(t!("No sale nada de este equipo hasta que pulses."), cx)),
            );
        }
        if busy {
            out = out.child(div().flex().items_center().gap(px(8.0)).child(dot("ship", l.ink, true, cx)).child(note(c.ship.busy.clone(), cx)));
        }
        if !c.ship.problem.is_empty() {
            out = out.child(note(c.ship.problem.clone(), cx).text_color(l.bad));
        }
        out.into_any_element()
    }

    /// Has the model of the conversation write what the form asks for, from what changed. What the user had written stays.
    fn propose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, folder, engine)) = self.front().and_then(|c| {
            Some((
                c.id.clone(),
                c.copy.as_ref().map(|k| k.path.clone()).or(c.project.clone())?,
                c.engine.clone(),
            ))
        }) else {
            return;
        };
        if std::mem::replace(&mut self.proposing, true) {
            return;
        }
        cx.notify();
        cx.spawn_in(window, async move |room, cx| {
            let words = cx
                .background_executor()
                .spawn(async move { crate::life::commits::write(engine.client, &engine.model, std::path::Path::new(&folder), true) })
                .await;
            let _ = room.update_in(cx, |room, window, cx| {
                room.proposing = false;
                let f = &room.fields;
                let fill = |now: String, said: &str| (now.trim().is_empty() && !said.is_empty()).then(|| said.to_owned());
                if room.chat.as_ref() == Some(&id) {
                    if let Some(t) = fill(f.message.read(cx).value().to_string(), &words.message) {
                        f.message.clone().update(cx, |i, cx| i.set_value(t, window, cx));
                    }
                    if let Some(t) = fill(f.title.read(cx).value().to_string(), &words.title) {
                        f.title.clone().update(cx, |i, cx| i.set_value(t, window, cx));
                    }
                    if let Some(t) = fill(f.body.read(cx).value().to_string(), &words.body) {
                        f.body.clone().update(cx, |i, cx| i.set_value(t, window, cx));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pull(&mut self, c: &Chat, pull: &Value, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let url = pull["url"].as_str().unwrap_or("").to_owned();
        let failed = pull["verdict"] == "failed";
        let (line, ink) = match pull["verdict"].as_str().unwrap_or("") {
            "ok" => (t!("Las comprobaciones pasaron"), l.good),
            "failed" => (t!("Fallan comprobaciones"), l.bad),
            "running" => (t!("Comprobando…"), l.wait),
            _ => (t!("Sin comprobaciones"), l.soft),
        };
        let id = c.id.clone();
        card(cx)
            .child(crate::feel::stir(
                "pull",
                div()
                    .id("pull")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .child(glyph("git-pull-request", 18.0, l.ink))
                    .child(div().flex_1().min_w_0().truncate().child(format!("#{} {}", pull["number"], pull["title"].as_str().unwrap_or(""))))
                    .child(glyph("arrow-up-right", 16.0, l.soft))
                    .on_click(move |_, window, cx| if url.starts_with("https://") { crate::pulls::links::follow(&url, window, cx) }),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .text_size(px(12.5))
                    .child(dot("verdict", ink, pull["verdict"] == "running", cx))
                    .child(line),
            )
            .children(
                pull["checks"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .take(12)
                    .map(|k| {
                        let (name, ink) = match k["state"].as_str().unwrap_or("") {
                            "ok" => ("check", l.good),
                            "failed" => ("x", l.bad),
                            _ => ("ellipsis", l.wait),
                        };
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .pl(px(2.0))
                            .text_size(px(12.5))
                            .text_color(l.soft)
                            .child(glyph(name, 14.0, ink))
                            .child(div().min_w_0().truncate().child(k["name"].as_str().unwrap_or("").to_owned()))
                    })
                    .collect::<Vec<_>>(),
            )
            .when(pull["conflict"] == true, |d| d.child(note(t!("Choca con la rama principal."), cx).text_color(l.bad)))
            .when(failed, |d| {
                let id = id.clone();
                d.child(div().flex().child(button("repair", t!("Arreglar lo que falla"), true, cx).on_click(cx.listener(move |room, _, _, _| room.desk.repair(&id, false)))))
            })
            .child(
                Switch::new("auto", c.ship.fix)
                    .small(cx)
                    .label(t!("Corregir automáticamente"))
                    .on_change(cx.listener(move |room, on: &bool, _, cx| {
                        room.desk.autofix(&id, *on);
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    /// A new conversation starts with nothing beside it, whatever was open in the one before.
    pub(crate) fn shut_panel(&mut self, cx: &mut Context<Self>) {
        let who = self.whose();
        self.parts.sides.marks.around.remove(&who);
        self.parts.sides.shut_place();
        if let Some(ws) = self.parts.sides.deck.workspaces.get_mut(&who) {
            ws.expanded = None;
        }
        if matches!(self.side, Some(Side::Settings | Side::Routines)) {
            self.parts.sides.forget_beside();
        } else {
            self.side = None;
        }
        cx.notify();
    }

    /// Remembers what the one in front has beside it, before another takes its place. Under the settings it is what waits there.
    pub(crate) fn save_panel(&mut self) {
        let side = if self.under_settings() { self.parts.sides.beside() } else { self.side };
        let who = self.whose();
        if !who.is_empty() {
            let open = side.is_some() && !matches!(side, Some(Side::Canvas | Side::Settings | Side::Routines)) || self.parts.sides.waits;
            let existing_width = self.parts.sides.marks.workspaces.get(&who).and_then(|w| w.width);
            if open || self.parts.sides.deck.of(&who).is_some() || self.parts.sides.marks.workspaces.contains_key(&who) {
                let snap = self.parts.sides.deck.of(&who)
                    .map(|ws| ws.to_saved(open, existing_width))
                    .unwrap_or_else(|| deck::Workspace::default().to_saved(open, existing_width));
                if self.parts.sides.marks.workspaces.get(&who) != Some(&snap) {
                    self.parts.sides.marks.workspaces.insert(who.clone(), snap);
                    self.parts.sides.keep();
                }
            }
        }
        self.parts.sides.agent = None;
        match side {
            Some(side) => {
                self.parts.sides.panels.insert(who, side);
            }
            None => {
                self.parts.sides.panels.remove(&who);
            }
        }
    }

    fn under_settings(&self) -> bool {
        matches!(self.side, Some(Side::Settings | Side::Routines))
    }

    /// What the button of the panel opens with an agent in front.
    pub(crate) fn panel_of_agent(&self) -> Side {
        let who = self.whose();
        if let Some(tab) = self.parts.sides.deck.of(&who).and_then(|w| w.active_tab()) {
            let s = tab.side();
            if choose_for_agent(Some(s)).is_some() {
                return s;
            }
        }
        choose_for_agent(self.parts.sides.panels.get(&who).copied()).unwrap_or(Side::Home)
    }

    /// The panel goes with what is in front. The chat of an agent has its own, and coming back to the conversation brings back what it had.
    pub(crate) fn follow_front(&mut self, cx: &mut Context<Self>) {
        use crate::{crew::At, stage::Page};
        if self.under_settings() {
            return;
        }
        let now = match (self.parts.stage.page, &self.parts.crew.at) {
            (Page::Agents, At::Chat(id)) => Some(bruh_core::crew::owner(id).to_owned()),
            // On the way from one agent to another nothing moves.
            (Page::Agents, _) => return,
            _ => None,
        };
        if now == self.parts.sides.agent {
            return;
        }
        self.save_panel();
        self.parts.sides.agent = now;
        self.switch_panel(cx);
    }

    /// Puts beside the chat what the one that came to the front (`whose`) had, open or shut, and nothing of the one before. Runs
    /// after `self.changed(...)` so its results and its questions are up to date.
    pub(crate) fn switch_panel(&mut self, cx: &mut Context<Self>) {
        self.parts.sides.jobs = Default::default();
        self.parts.sides.waits = false;
        let who = self.whose();
        // Hydrate from persisted per-thread/captain workspace if not yet in memory.
        if let Some(saved_ws) = self.parts.sides.marks.workspaces.get(&who).cloned() {
            self.parts.sides.deck.workspaces.entry(who.clone()).or_insert_with(|| deck::Workspace::from_saved(&saved_ws));
        }
        let saved_open = self.parts.sides.marks.workspaces.get(&who).map(|w| w.open);
        let active_tab = self.parts.sides.deck.of(&who).and_then(|w| w.active_tab()).cloned();
        let saved = match saved_open {
            Some(false) => None,
            Some(true) => active_tab.as_ref().map(Tab::side).or_else(|| self.parts.sides.panels.get(&who).copied()).or(Some(Side::Home)),
            None => self.parts.sides.panels.get(&who).copied(),
        };

        if self.parts.sides.agent.is_some() {
            let side = choose_for_agent(saved);
            if let (Some(Side::File), Some(Tab::File(Some(path)))) = (side, &active_tab) {
                if path.is_file() {
                    crate::outputs::open_at(self, path.clone(), Default::default(), cx);
                }
            } else if let (Some(Side::Terminal), Some(Tab::Terminal(tid))) = (side, &active_tab) {
                crate::terminal::select_session(self, *tid, cx);
            }
            self.side = side;
            return cx.notify();
        }
        if self.chat.is_none() {
            return self.shut_panel(cx);
        }
        // Its canvas comes back with it.
        let side = if crate::canvas::wanted(self).is_some() {
            Some(Side::Canvas)
        } else if saved == Some(Side::Home) {
            // If the user explicitly left the right-sidebar launcher open on this thread, restore it faithfully.
            Some(Side::Home)
        } else {
            choose_panel(saved, self.panel_context())
        };
        // Restore persisted file or terminal tab targets cleanly across thread switches and restarts.
        let side = if side == Some(Side::File) {
            let restored_saved_path = matches!(&active_tab, Some(Tab::File(Some(p))) if p.is_file())
                && {
                    if let Some(Tab::File(Some(p))) = &active_tab {
                        crate::outputs::open_at(self, p.clone(), Default::default(), cx);
                    }
                    true
                };
            if restored_saved_path || crate::outputs::restore_file(self, cx) || crate::outputs::first(self, cx) {
                Some(Side::File)
            } else {
                Some(Side::Home)
            }
        } else {
            if let (Some(Side::Terminal), Some(Tab::Terminal(tid))) = (side, &active_tab) {
                crate::terminal::select_session(self, *tid, cx);
            }
            side
        };
        cx.notify();
        if self.under_settings() {
            self.parts.sides.put_beside(side);
        } else {
            self.side = side;
        }
    }

    fn panel_context(&self) -> ThreadPanelContext {
        let has_changes = self
            .of(|c| c.project.as_deref().is_some_and(|p| bruh_core::snapshot::Album::suits(std::path::Path::new(p))))
            .unwrap_or(false);
        ThreadPanelContext {
            loose: sides::loose(self),
            has_jobs: jobs::any(self),
            has_outputs: self.parts.outputs.made(),
            has_file: crate::outputs::has_file(self),
            has_changes: has_changes || self.parts.outputs.changed(),
            has_asides: crate::aside::many(self) > 0,
            can_aside: crate::aside::can(self),
            simulator_allowed: crate::simulator::allowed(self),
            has_threads: threads::any(self),
            has_project: crate::pulls::folder(self).is_some(),
            has_pull: crate::pulls::number(self).is_some(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ThreadPanelContext {
    /// It has no folder: beside it goes what it made, and nothing else comes along from the one before.
    pub loose: bool,
    pub has_jobs: bool,
    pub has_outputs: bool,
    pub has_file: bool,
    pub has_changes: bool,
    pub has_asides: bool,
    pub can_aside: bool,
    pub simulator_allowed: bool,
    pub has_threads: bool,
    pub has_project: bool,
    pub has_pull: bool,
}

fn panel_valid_for_thread(side: Side, ctx: ThreadPanelContext) -> bool {
    match side {
        Side::Tasks => ctx.has_jobs,
        Side::File => ctx.has_file || ctx.has_outputs,
        Side::Changes => ctx.has_changes,
        Side::Aside => ctx.has_asides || ctx.can_aside,
        Side::Simulator => ctx.simulator_allowed,
        Side::Home | Side::Terminal | Side::Web => true,
        // It is of the conversation that has it on.
        Side::Canvas | Side::Subagent => false,
        Side::Computer => crate::computer::possible(),
        Side::Threads => ctx.has_threads,
        Side::Pulls | Side::Files | Side::Library => ctx.has_project,
        Side::Pull => ctx.has_pull,
        Side::Settings | Side::Routines => false,
    }
}

/// Which panel a conversation comes back with: the one it had. One that never opened any, or left it shut, has none; one whose
/// panel has nothing to show any more goes to its nearest.
pub(crate) fn choose_panel(saved: Option<Side>, ctx: ThreadPanelContext) -> Option<Side> {
    let saved = saved?;
    if panel_valid_for_thread(saved, ctx) && !(ctx.loose && saved == Side::Home) {
        return Some(saved);
    }
    if ctx.loose {
        return ctx.has_outputs.then_some(Side::File);
    }
    Some(if saved == Side::Pull && ctx.has_project { Side::Pulls } else { Side::Home })
}

/// The same with an agent/Captain in front, which supports the Capy launcher plus its workspace tabs.
fn choose_for_agent(saved: Option<Side>) -> Option<Side> {
    saved.filter(|s| {
        matches!(
            s,
            Side::Home
                | Side::Threads
                | Side::Pulls
                | Side::Pull
                | Side::Files
                | Side::Library
                | Side::Web
                | Side::Terminal
                | Side::Computer
        )
    })
}

#[cfg(test)]
mod panel_switch_tests {
    use super::{Side, ThreadPanelContext, choose_for_agent, choose_panel};

    const PROJECT: ThreadPanelContext = ThreadPanelContext {
        loose: false,
        has_jobs: true,
        has_outputs: true,
        has_file: true,
        has_changes: true,
        has_asides: true,
        can_aside: true,
        simulator_allowed: true,
        has_threads: true,
        has_project: true,
        has_pull: true,
    };

    #[test]
    fn each_conversation_comes_back_with_its_own_panel_open_or_shut() {
        for side in [
            Side::Web,
            Side::Terminal,
            Side::Files,
            Side::Changes,
            Side::File,
            Side::Tasks,
            Side::Aside,
            Side::Simulator,
            Side::Threads,
            Side::Pull,
            Side::Home,
        ] {
            assert_eq!(choose_panel(Some(side), PROJECT), Some(side));
        }
        // It never opened one, or left it shut: whatever the one before had, there is none.
        assert_eq!(choose_panel(None, PROJECT), None);
    }

    #[test]
    fn a_panel_with_nothing_to_show_any_more_goes_to_its_nearest() {
        let bare = ThreadPanelContext::default();
        for side in [Side::Tasks, Side::Changes, Side::File, Side::Files, Side::Pull] {
            assert_eq!(choose_panel(Some(side), bare), Some(Side::Home));
        }
        assert_eq!(choose_panel(Some(Side::Pull), ThreadPanelContext { has_project: true, ..bare }), Some(Side::Pulls));
    }

    #[test]
    fn with_no_folder_only_what_it_made_or_opened_is_beside_it() {
        let loose = ThreadPanelContext { loose: true, ..Default::default() };
        let made = ThreadPanelContext { has_outputs: true, ..loose };
        assert_eq!((choose_panel(Some(Side::Home), loose), choose_panel(Some(Side::Home), made)), (None, Some(Side::File)));
        assert_eq!((choose_panel(Some(Side::Web), loose), choose_panel(None, made)), (Some(Side::Web), None));
    }

    #[test]
    fn an_agent_has_its_own_panel_and_nothing_of_the_conversation_behind() {
        assert_eq!(choose_for_agent(None), None);
        for of_chat in [Side::Changes, Side::File, Side::Tasks, Side::Aside] {
            assert_eq!(choose_for_agent(Some(of_chat)), None);
        }
        for own in [Side::Home, Side::Web, Side::Threads, Side::Pulls, Side::Files, Side::Terminal] {
            assert_eq!(choose_for_agent(Some(own)), Some(own));
        }
    }
}
