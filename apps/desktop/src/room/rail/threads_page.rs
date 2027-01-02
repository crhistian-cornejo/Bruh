//! Full-page `View all threads` browser modeled after Capy's Threads screen:
//! segmented `My threads / All threads / Archived` tabs, active filter chips,
//! and collapsible `Agents`, `Threads`, and `Settled` sections with project & model pills. What is opened from it goes at its side,
//! and the list stays (`sides::open_beside`).
use super::{rows::{green, orange}, *};
use crate::{
    sides::{
        ThreadsTab,
        Front,
        geometry::{self, HEAD},
        list::{SettledFilter, ago, place},
    },
    typing::menu,
};
use bruh_core::{catalog, model::now};

const PAD: f32 = 16.0;

impl Room {
    /// The place of the list beside what was opened from it, as wide as it is now.
    pub(crate) fn threads_slot(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let wide = self.parts.sides.list.value();
        if wide <= 0.5 { return None; }
        let l = Look::of(cx);
        // Going away it is not laid out again: the edge of the thread covers it.
        let whole = wide.max(self.parts.sides.list.goal()).max(geometry::LIST);
        let what = crate::pane::of(self, crate::pane::Kind::List, cx);
        Some(div().w(px(wide)).h_full().flex_none().relative().overflow_hidden()
            .child(div().absolute().top_0().bottom_0().left_0().w(px(whole)).child(what))
            .child(div().absolute().top_0().bottom_0().right_0().w(px(1.0)).bg(l.ink.opacity(0.09))).into_any_element())
    }
    /// Full-page Capy-style `Hilos` (`View all threads`) view inside the embedded workspace.
    pub(crate) fn threads_page(&mut self, roomy: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let dark = l.paper.l < 0.5;
        let left_inset = if roomy { sides::shell::bite(self) } else { 0.0 };
        let tab = self.parts.sides.threads_tab;
        let searching = self.parts.sides.threads_searching;
        let query = if searching {
            self.parts.sides.threads_search.as_ref().map(|f| f.read(cx).value().to_string()).unwrap_or_default()
        } else {
            String::new()
        };

        // Top 44px header matching Capy (`Threads` on left; search + `+` on right).
        let header = div()
            .id("threads-page-head")
            .h(px(HEAD))
            .flex_none()
            .w_full()
            .px(px(PAD))
            .pl(px(PAD + left_inset))
            .border_b_1()
            .border_color(l.ink.opacity(0.07))
            .flex()
            .items_center()
            .gap(px(8.0))
            .window_control_area(WindowControlArea::Drag)
            .on_mouse_down(MouseButton::Left, |e, window, _| {
                if e.click_count == 2 { window.titlebar_double_click(); } else { window.start_window_move(); }
            })
            .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Hilos")))
            .child(div().flex_1())
            .child(
                crate::room::panel::header_icon(
                    "tp-search",
                    "search",
                    t!("Buscar hilos"),
                    searching,
                    cx.listener(|room, _, window, cx| {
                        room.parts.sides.threads_searching = !room.parts.sides.threads_searching;
                        if let Some(f) = room.parts.sides.threads_search.clone() {
                            f.update(cx, |f, cx| {
                                if room.parts.sides.threads_searching { f.focus(window, cx); } else { f.set_value("", window, cx); }
                            });
                        }
                        cx.notify();
                    }),
                    cx,
                ),
            )
            .child(
                crate::room::panel::header_icon(
                    "tp-new",
                    "plus",
                    t!("Nueva conversación"),
                    false,
                    cx.listener(|room, _, window, cx| room.show(None, window, cx)),
                    cx,
                ),
            );

        // Segmented tabs (`My threads` / `All threads` / `Archived`) + right action buttons (`New folder`, `Filters`, `View`).
        let seg_btn = |id: &'static str, label: &'static str, target: ThreadsTab| {
            let on = tab == target;
            div()
                .id(id)
                .h(px(28.0))
                .px(px(11.0))
                .rounded(corner::SMALL)
                .cursor_pointer()
                .flex()
                .items_center()
                .text_size(px(12.5))
                .font_weight(if on { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .text_color(if on { l.ink } else { l.soft })
                .bg(if on { l.ink.opacity(if dark { 0.13 } else { 0.08 }) } else { transparent_black() })
                .border_1()
                .border_color(if on { l.ink.opacity(if dark { 0.14 } else { 0.09 }) } else { l.ink.opacity(0.06) })
                .hover(move |s| s.bg(l.ink.opacity(if on { 0.11 } else { 0.05 })))
                .child(label)
                .on_click(cx.listener(move |room, _, _, cx| {
                    room.parts.sides.threads_tab = target;
                    cx.notify();
                }))
        };
        let me_flt = cx.entity().downgrade();
        let me_view = cx.entity().downgrade();
        let flt_btn = menu::trigger(
            "tp-filters",
            true,
            move |_, cx| me_flt.update(cx, |room, cx| room.filters_menu_entries(cx)).unwrap_or_default(),
            div()
                .size(px(28.0))
                .rounded(corner::SMALL)
                .border_1()
                .border_color(l.ink.opacity(0.08))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(l.ink.opacity(0.06)))
                .child(glyph("list-filter", 14.0, l.soft)),
        );
        let view_btn = menu::trigger(
            "tp-view",
            true,
            move |_, cx| me_view.update(cx, |room, cx| room.threads_menu_entries(cx)).unwrap_or_default(),
            div()
                .size(px(28.0))
                .rounded(corner::SMALL)
                .border_1()
                .border_color(l.ink.opacity(0.08))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(l.ink.opacity(0.06)))
                .child(glyph("sliders-horizontal", 14.0, l.soft)),
        );
        let new_folder_btn = div()
            .id("tp-new-folder")
            .size(px(28.0))
            .rounded(corner::SMALL)
            .border_1()
            .border_color(l.ink.opacity(0.08))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |s| s.bg(l.ink.opacity(0.06)))
            .child(glyph("folder-plus", 14.0, l.soft))
            .on_click(cx.listener(|room, _, window, cx| {
                room.start_new_folder(window, cx);
                if !room.parts.sides.rail_on() { sides::toggle_rail(room, cx); }
            }));

        let controls = div()
            .flex_none()
            .px(px(PAD))
            .pt(px(12.0))
            .pb(px(8.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(seg_btn("tp-tab-mine", t!("Mis hilos"), ThreadsTab::Mine))
            .child(seg_btn("tp-tab-all", t!("Todos"), ThreadsTab::All))
            .child(seg_btn("tp-tab-arch", t!("Archivados"), ThreadsTab::Archived))
            .child(div().flex_1())
            .child(new_folder_btn)
            .child(flt_btn)
            .child(view_btn);

        // Search input row when toggled on.
        let search_row = searching.then(|| {
            self.parts.sides.threads_search.clone().map(|field| {
                div().flex_none().px(px(PAD)).pb(px(8.0)).child(
                    SearchField::new(&field, cx)
                        .h(px(30.0))
                        .px(px(10.0))
                        .clearable("tp-unsearch")
                        .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| {
                            if e.keystroke.key == "escape" {
                                room.parts.sides.threads_searching = false;
                                if let Some(f) = room.parts.sides.threads_search.clone() {
                                    f.update(cx, |f, cx| f.set_value("", window, cx));
                                }
                                cx.notify();
                            }
                        })),
                )
            })
        }).flatten();

        // Filter chips strip (`Automations are Hidden ×`, plus any active project/PR/settled filters).
        let chip_strip = self.threads_page_chips(tab, cx);

        let body = if tab == ThreadsTab::Archived {
            self.threads_page_archived(&query, cx)
        } else {
            self.threads_page_live(tab, &query, cx)
        };

        let scroll = window.use_keyed_state("threads-page-scroll", cx, |_, _| ScrollHandle::new()).read(cx).clone();
        div()
            .id("threads-page")
            .size_full()
            .flex()
            .flex_col()
            .text_color(l.ink)
            .child(header)
            .child(controls)
            .children(search_row)
            .children(chip_strip)
            .child(
                div()
                    .id("threads-page-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .px(px(PAD))
                    .pb(px(24.0))
                    .child(body),
            )
            .into_any_element()
    }

    fn threads_page_chips(&mut self, tab: ThreadsTab, cx: &mut Context<Self>) -> Option<AnyElement> {
        let l = Look::of(cx);
        let hide_auto = tab == ThreadsTab::Mine && self.parts.sides.threads_hide_auto;
        let f = self.parts.sides.filters.clone();
        let since = self.parts.sides.marks.since;
        if !hide_auto && f.is_empty() && since == Since::All {
            return None;
        }
        let chip = |id: &'static str, icon_name: &'static str, k: &'static str, verb: &'static str, val: String, on_x: Box<dyn Fn(&mut Room, &mut Context<Room>)>| {
            div()
                .id(id)
                .h(px(25.0))
                .px(px(8.0))
                .rounded(corner::SMALL)
                .border_1()
                .border_color(l.ink.opacity(0.09))
                .bg(l.ink.opacity(0.025))
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_size(px(12.0))
                .child(glyph(icon_name, 13.0, l.soft))
                .child(div().text_color(l.ink.opacity(0.85)).child(k))
                .child(div().text_color(l.faint).child(verb))
                .child(div().font_weight(FontWeight::MEDIUM).text_color(l.ink).child(val))
                .child(
                    div()
                        .id(SharedString::from(format!("{id}-x")))
                        .size(px(16.0))
                        .rounded(corner::CHIP)
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(move |s| s.bg(l.ink.opacity(0.09)))
                        .child(glyph("x", 11.0, l.soft))
                        .on_click(cx.listener(move |room, _, _, cx| { on_x(room, cx); cx.notify(); })),
                )
        };
        let mut chips = Vec::new();
        if hide_auto {
            chips.push(chip("tp-chip-auto", "calendar-clock", t!("Automatizaciones"), "·", t!("Ocultas").into(), Box::new(|room, _| room.parts.sides.threads_hide_auto = false)));
        }
        if let Some(proj) = &f.project {
            chips.push(chip("tp-chip-proj", "folder", t!("Proyecto"), "·", list::place(proj.as_deref()), Box::new(|room, _| room.parts.sides.filters.project = None)));
        }
        if let Some(pr) = f.pr {
            chips.push(chip("tp-chip-pr", "git-pull-request", t!("Estado de PR"), "·", pr.label().into(), Box::new(|room, _| room.parts.sides.filters.pr = None)));
        }
        if f.settled != SettledFilter::Show {
            chips.push(chip("tp-chip-settled", "circle-check", t!("Resueltos"), "·", f.settled.label().into(), Box::new(|room, _| room.parts.sides.filters.settled = SettledFilter::Show)));
        }
        if since != Since::All {
            chips.push(chip("tp-chip-since", "clock", t!("Desde"), "·", since.name().into(), Box::new(|room, _| { room.parts.sides.marks.since = Since::All; room.parts.sides.keep(); })));
        }
        Some(div().flex_none().px(px(PAD)).pb(px(10.0)).flex().flex_wrap().gap(px(6.0)).children(chips).into_any_element())
    }

    fn threads_page_live(&mut self, tab: ThreadsTab, query: &str, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let q = list::fold(query.trim());
        let mut all = self.entries(query);
        all.retain(|e| !e.band);
        if tab == ThreadsTab::Mine && self.parts.sides.threads_hide_auto {
            all.retain(|e| !e.alone);
        }
        let filters = self.parts.sides.filters.clone();
        if filters.project.is_some() || filters.pr.is_some() {
            all.retain(|e| filters.matches_meta(e));
        }
        if self.parts.sides.marks.since != Since::All && q.is_empty() {
            all = self.lately(all);
        }

        // Agents (`Captains`) section.
        let agents: Vec<(String, String, Option<String>, bool, usize)> = self.desk.read(|s| {
            s.crew.members.iter().filter(|m| {
                q.is_empty()
                    || list::fold(&m.profile.name).contains(&q)
                    || m.profile.folder.as_deref().is_some_and(|p| list::fold(&place(Some(p))).contains(&q))
            }).map(|m| {
                let attention = s.approvals.iter().any(|a| a.chat.strip_prefix(bruh_core::crew::ASKS).is_some_and(|w| bruh_core::crew::owner(w) == m.profile.id))
                    || s.crew.at_work(&m.profile.id).is_some();
                (m.profile.id.clone(), m.profile.name.clone(), m.profile.folder.clone(), attention, crate::crew::avatar::guise(&m.profile))
            }).collect()
        });

        let mut active: Vec<Entry> = if filters.settled == SettledFilter::Only {
            vec![]
        } else {
            let mut v: Vec<Entry> = all.iter().filter(|e| e.done.is_none()).cloned().collect();
            v.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.updated.total_cmp(&a.updated)));
            v
        };
        let settled: Vec<Entry> = if filters.settled == SettledFilter::Hide {
            vec![]
        } else {
            list::done(&all)
        };

        let mut sections = div().w_full().flex().flex_col().gap(px(6.0));
        // With the bar divided the agents have their own half and their own page.
        if !agents.is_empty() && !self.bar_divided() && filters.settled != SettledFilter::Only {
            let folded = self.parts.sides.threads_folded.contains("agents");
            sections = sections.child(self.tp_section_bar("agents", t!("Agentes"), agents.len(), folded, cx));
            if !folded {
                for (aid, name, folder, attention, tone) in agents {
                    let open_id = aid.clone();
                    let on = self.parts.sides.listed == Some(Front::Agent(aid.clone()));
                    let pill = folder.as_deref().map(|p| self.tp_pill("folder", place(Some(p)), cx));
                    let avatar = div()
                        .size(px(22.0))
                        .rounded(corner::SMALL)
                        .flex_none()
                        .bg(crate::crew::avatar::plain(tone).opacity(0.28))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(l.ink)
                        .child(list::initials(&name));
                    sections = sections.child(
                        div()
                            .id(SharedString::from(format!("tp-agent-{aid}")))
                            .h(px(40.0))
                            .px(px(12.0))
                            .rounded(corner::ROW)
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .map(|d| chosen(d, on, &l, cx))
                            .child(avatar)
                            .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).child(name))
                            .children(pill)
                            .child(div().w(px(22.0)).flex().justify_end().when(attention, |d| d.child(div().size(px(7.0)).rounded_full().bg(crate::scenery::accent(cx)))))
                            .on_click(cx.listener(move |room, _, window, cx| sides::open_beside(room, Front::Agent(open_id.clone()), window, cx))),
                    );
                }
            }
        }

        if !active.is_empty() {
            let folded = self.parts.sides.threads_folded.contains("threads");
            sections = sections.child(self.tp_section_bar("threads", t!("Hilos"), active.len(), folded, cx));
            if !folded {
                for e in active.drain(..) {
                    sections = sections.child(self.tp_thread_row(&e, cx));
                }
            }
        }

        if !settled.is_empty() {
            let folded = filters.settled != SettledFilter::Only && self.parts.sides.threads_folded.contains("settled");
            sections = sections.child(self.tp_section_bar("settled", t!("Resueltos"), settled.len(), folded, cx));
            if !folded {
                for e in &settled {
                    sections = sections.child(self.tp_thread_row(e, cx));
                }
            }
        }

        if all.is_empty() && self.desk.read(|s| s.crew.members.is_empty()) {
            sections = sections.child(
                div().py(px(40.0)).flex().justify_center().text_size(px(13.0)).text_color(l.soft)
                    .child(if !q.is_empty() { t!("Sin coincidencias") } else { t!("Aún no hay conversaciones") }),
            );
        }

        sections.into_any_element()
    }

    fn tp_section_bar(&mut self, key: &'static str, title: &'static str, count: usize, folded: bool, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        div()
            .id(SharedString::from(format!("tp-sec-{key}")))
            .h(px(32.0))
            .px(px(12.0))
            .mt(px(4.0))
            .rounded(corner::ROW)
            .bg(l.ink.opacity(0.042))
            .hover(move |s| s.bg(l.ink.opacity(0.068)))
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(Chevron::new(format!("tp-ch-{key}"), !folded).size(8.5).ink(l.faint))
            .child(div().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).text_color(l.ink.opacity(0.86)).child(title))
            .child(div().text_size(px(12.0)).text_color(l.faint).child(count.to_string()))
            .on_click(cx.listener(move |room, _, _, cx| {
                let set = &mut room.parts.sides.threads_folded;
                if !set.remove(key) { set.insert(key.to_owned()); }
                cx.notify();
            }))
            .into_any_element()
    }

    fn tp_pill(&self, icon_name: &'static str, label: String, cx: &App) -> AnyElement {
        let l = Look::of(cx);
        div()
            .h(px(24.0))
            .px(px(8.0))
            .rounded(corner::SMALL)
            .border_1()
            .border_color(l.ink.opacity(0.09))
            .bg(l.paper.opacity(0.6))
            .flex()
            .items_center()
            .gap(px(5.0))
            .text_size(px(11.5))
            .text_color(l.ink.opacity(0.8))
            .child(glyph(icon_name, 12.5, l.soft))
            .child(div().max_w(px(140.0)).truncate().child(label))
            .into_any_element()
    }

    /// Only the ones in sight are made, as in the bar.
    fn tp_thread_row(&mut self, e: &Entry, cx: &mut Context<Self>) -> AnyElement {
        let tall = if sides::list_beside(self) { 46.0 } else { 40.0 };
        let (me, e) = (cx.entity().downgrade(), e.clone());
        bruh_ui::components::unseen(tall, move |_, cx| me.update(cx, |room, cx| room.tp_whole_row(&e, cx)).unwrap_or_else(|_| div().into_any_element())).into_any_element()
    }
    fn tp_whole_row(&mut self, e: &Entry, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let id = e.id.clone();
        let show_id = id.clone();
        let menu_id = id.clone();
        let settled = e.done.is_some();
        let settle_id = id.clone();
        let mark: AnyElement = match e.status {
            Status::Working => {
                let shape = self.desk.read(|s| crate::speech::matrix::Shape::from_chat(s, &id));
                state_mark_shape(&id, &e.status, shape, cx)
            }
            Status::Waiting => div().size(px(16.0)).rounded_full().bg(l.ink).flex().items_center().justify_center().child(glyph("hand", 11.0, l.paper)).into_any_element(),
            Status::Ready => glyph("check", 14.0, green(&l, cx)).into_any_element(),
            Status::Failed => glyph("x", 14.0, orange(&l, cx)).into_any_element(),
            Status::Idle => glyph(if settled { "circle-check" } else { "message-circle" }, 14.0, l.faint).into_any_element(),
        };
        // Beside a thread there is no room for the pills: what they say goes under the title.
        let beside = sides::list_beside(self);
        let on = beside && self.parts.sides.listed == Some(Front::Talk(id.clone()));
        let under = beside.then(|| {
            let model = e.client.map(|c| if e.model.is_empty() { c.name().to_owned() } else { catalog::short(&e.model, c, self.parts.clients.lists()) });
            div().min_w_0().truncate().text_size(text::SMALL).line_height(px(14.0)).text_color(l.faint)
                .child([e.project.as_deref().map(|p| place(Some(p))), model].into_iter().flatten().collect::<Vec<_>>().join(" · "))
        });
        let proj_pill = e.project.as_deref().filter(|_| !beside).map(|p| self.tp_pill("folder", place(Some(p)), cx));
        let model_pill = e.client.filter(|_| !beside).map(|c| {
            let model_name = if e.model.is_empty() {
                c.name().to_owned()
            } else {
                catalog::short(&e.model, c, self.parts.clients.lists())
            };
            div()
                .h(px(24.0))
                .px(px(8.0))
                .rounded(corner::SMALL)
                .border_1()
                .border_color(l.ink.opacity(0.09))
                .bg(l.paper.opacity(0.6))
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_size(px(11.5))
                .text_color(l.ink.opacity(0.8))
                .child(crate::speech::brand::maker(Some(c), &e.model, 12.5))
                .child(div().max_w(px(150.0)).truncate().child(model_name))
                .into_any_element()
        });
        let group = SharedString::from(format!("tp-row-{id}"));
        div()
            .id(group.clone())
            .group(group.clone())
            .h(px(if beside { 46.0 } else { 40.0 }))
            .px(px(12.0))
            .rounded(corner::ROW)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(10.0))
            .map(|d| chosen(d, on, &l, cx))
            .child(div().w(px(20.0)).flex_none().flex().justify_center().child(mark))
            .child(
                div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
                    .child(div().min_w_0().flex().items_center().gap(px(6.0))
                        .child(div().min_w_0().truncate().text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::MEDIUM)
                            .text_color(if settled { l.soft } else { l.ink })
                            .child(e.title.clone()))
                        .when(e.pinned, |d| d.child(glyph("pin", 12.0, l.faint))))
                    .children(under),
            )
            .children(proj_pill)
            .children(model_pill)
            .child(
                div()
                    .id(SharedString::from(format!("tp-settle-{id}")))
                    .opacity(0.0)
                    .group_hover(group, |s| s.opacity(1.0))
                    .h(px(22.0))
                    .px(px(7.0))
                    .rounded(corner::SMALL)
                    .bg(l.ink.opacity(0.07))
                    .hover(move |s| s.bg(l.ink.opacity(0.13)))
                    .flex()
                    .items_center()
                    .text_size(px(11.0))
                    .text_color(l.ink.opacity(0.8))
                    .child(if settled { t!("Reabrir") } else { t!("Resolver") })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |room, _, _, cx| {
                        cx.stop_propagation();
                        room.settle(&settle_id, !settled, cx);
                    })),
            )
            .child(div().w(px(44.0)).flex_none().flex().justify_end().text_size(px(12.0)).text_color(l.faint).child(ago(e.updated, now())))
            .on_click(cx.listener(move |room, _, window, cx| sides::open_beside(room, Front::Talk(show_id.clone()), window, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |room, ev: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                room.chat_menu(&menu_id, ev.position, window, cx);
            }))
            .into_any_element()
    }

    fn threads_page_archived(&mut self, query: &str, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let q = list::fold(query.trim());
        let archived: Vec<bruh_core::archive::Archived> = self.desk.read(|s| {
            s.archived.iter().filter(|a| {
                q.is_empty()
                    || list::fold(&a.title).contains(&q)
                    || a.project.as_deref().is_some_and(|p| list::fold(&place(Some(p))).contains(&q))
            }).cloned().collect()
        });
        if archived.is_empty() {
            return div().py(px(40.0)).flex().justify_center().text_size(px(13.0)).text_color(l.soft)
                .child(if !q.is_empty() { t!("Sin coincidencias") } else { t!("No hay conversaciones archivadas") })
                .into_any_element();
        }
        let mut out = div().w_full().flex().flex_col().gap(px(4.0));
        for a in archived {
            let aid = a.id.clone();
            let open_id = a.id.clone();
            let proj_pill = a.project.as_deref().map(|p| self.tp_pill("folder", place(Some(p)), cx));
            out = out.child(
                div()
                    .id(SharedString::from(format!("tp-arch-{}", a.id)))
                    .h(px(40.0))
                    .px(px(12.0))
                    .rounded(corner::ROW)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .hover(move |s| s.bg(l.ink.opacity(0.045)))
                    .child(glyph("archive", 14.0, l.faint))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).text_color(l.ink.opacity(0.84)).child(if a.title.is_empty() { t!("Conversación").into() } else { a.title }))
                    .children(proj_pill)
                    .child(
                        div()
                            .id(SharedString::from(format!("tp-unarch-{aid}")))
                            .h(px(24.0))
                            .px(px(8.0))
                            .rounded(corner::SMALL)
                            .border_1()
                            .border_color(l.ink.opacity(0.09))
                            .hover(move |s| s.bg(l.ink.opacity(0.08)))
                            .flex()
                            .items_center()
                            .text_size(px(11.5))
                            .text_color(l.ink)
                            .child(t!("Restaurar"))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |room, _, window, cx| {
                                cx.stop_propagation();
                                if let Ok(restored) = room.desk.unarchive(&aid) {
                                    room.show(Some(restored), window, cx);
                                }
                            })),
                    )
                    .child(div().w(px(44.0)).flex_none().flex().justify_end().text_size(px(12.0)).text_color(l.faint).child(ago(a.archived_at, now())))
                    .on_click(cx.listener(move |room, _, window, cx| {
                        let _ = open_id;
                        crate::stage::open(room, crate::stage::Page::Archived, window, cx);
                    })),
            );
        }
        out.into_any_element()
    }
}

/// The row of what is open beside the list has a line of its own round it; the rest light up under the pointer.
fn chosen(row: Stateful<Div>, on: bool, l: &Look, cx: &App) -> Stateful<Div> {
    let ink = l.ink;
    if on { row.bg(ink.opacity(0.05)).border_1().border_color(crate::scenery::accent(cx)) } else { row.border_1().border_color(transparent_black()).hover(move |s| s.bg(ink.opacity(0.045))) }
}
