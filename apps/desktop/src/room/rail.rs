//! The bar at the left of the window, as `Rail.swift` and `ConversationList.swift`: the buttons at the top, the conversations with
//! their project, the done ones resting at the bottom and the rest of Bruh under them.
mod drag;
mod menus;
mod page;
mod peek;
mod rows;
mod spaces;
pub(crate) mod split;
mod threads_page;
pub use rows::state_mark_shape;
pub(crate) use drag::Carried;
use drag::Shelf;
use split::{Lane, Way};

use super::*;
use crate::{hotkeys::{self, Act}, crew::At, sides::marks::{By, Density, GroupBy, Since}, stage::{self, Page}};
use settings::automations::page as automations;
use crate::{feel::{arrive, ease_out, rows as lit}, sides::{self, action, geometry::{self, OUT}, list::{self, Entry, SettledFilter}}};
use std::{collections::{HashMap, HashSet}, hash::{DefaultHasher, Hash, Hasher}, rc::Rc, time::{Duration, Instant}};

/// How many of each show at first.
const MANY: usize = 12;
/// What the head of the agents takes of the bar, already counted in what the conversations leave free.
const AGENTS: f32 = 70.0;
/// How many matches of a search are drawn.
const MATCHES: usize = 60;
/// The emblem at the foot of the classic bar.
const EMBLEM: &[u8] = include_bytes!("../../assets/Emblem.png");
fn emblem(side: f32) -> Img {
    static KEPT: std::sync::OnceLock<std::sync::Arc<Image>> = std::sync::OnceLock::new();
    img(KEPT.get_or_init(|| std::sync::Arc::new(Image::from_bytes(ImageFormat::Png, EMBLEM.to_vec()))).clone()).size(px(side)).flex_none()
}
/// His face alone, with nothing behind.
const FACE: &[u8] = include_bytes!("../../assets/brands/bruh-face.png");

/// Holds the strip at one moment, to look at it.
#[cfg(feature = "puppet")]
pub fn hold_slide(room: &mut Room, at: Option<f32>) { let s = &mut room.parts.sides.slide; s.fixed = at.is_some(); if let Some(at) = at { s.at.jump(at) } }

impl Room {
    /// The place of the bar: as wide as the part of it that has come in, with the bar sliding in from the left.
    pub(super) fn rail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.parts.sides;
        let shown = s.rail.value();
        // In a really narrow window it comes over the chat instead, and `sides::over` draws it.
        if s.floating || shown <= 0.001 { return div().w_0().flex_none().into_any_element(); }
        let body = crate::pane::of(self, crate::pane::Kind::Rail, cx);
        div().w(px(geometry::BAR * shown)).h_full().flex_none().relative().overflow_hidden().children((!crate::interface::new()).then(|| crate::scenery::haze(cx)).flatten())
            .child(div().absolute().top_0().bottom_0().left(px(geometry::BAR * (shown - 1.0))).w(px(geometry::BAR)).child(body)).into_any_element()
    }
    /// The bar, with the foot always in its place. Over it the conversations and the music are one strip: opening one slides it in,
    /// and two fingers across the bar take it from one to the other.
    pub fn rail_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let goal = if self.parts.stage.page == Page::Music { 1.0 } else { 0.0 };
        let still = cx.reduce_motion();
        let s = &mut self.parts.sides.slide;
        if s.held.is_none() && !s.fixed { if still { s.at.jump(goal) } else { s.at.to(goal, crate::feel::spring(0.46, 0.1)) } }
        let p = s.at.value();
        if s.at.moving() { window.request_animation_frame(); }
        let bar = geometry::BAR;
        let mut strip = div().flex_1().min_h_0().w_full().relative().overflow_hidden();
        // The one that leaves goes slower than the one that comes, which covers it: neither has a ground of its own, so what is covered is cut.
        if p < 0.999 {
            let bond = self.bond(window, cx);
            let chats = self.chats_pane(window, cx);
            strip = strip.child(div().id("rail-chats").absolute().top_0().bottom_0().left_0().w(px(bar * (1.0 - p).min(1.0))).overflow_hidden()
                .child(div().absolute().top_0().bottom_0().w(px(bar)).left(px(-bar * 0.45 * p.max(0.0) + bar * 0.3 * (-p).max(0.0))).opacity(1.0 - 0.7 * p.clamp(0.0, 1.0)).child(chats).children(bond)));
        }
        if p > 0.001 {
            let music = crate::tunes::bar(self, p.clamp(0.0, 1.0), window, cx);
            strip = strip.child(div().id("rail-music-pane").absolute().top_0().bottom_0().w(px(bar)).left(px(bar * (1.0 - p))).opacity((0.25 + p).clamp(0.0, 1.0)).when(p < 0.999, |d| d.occlude()).child(music));
        }
        let me = cx.entity().downgrade();
        let strip = strip.child(canvas(|_, _, _| {}, move |b, _, window, _| window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || !b.contains(&e.position) { return }
            let took = me.update(cx, |room, cx| room.slide(e, window, cx)).unwrap_or(false);
            if took { cx.stop_propagation(); }
        })).absolute().inset_0());
        // When docked beside the embedded workspace card, the card's left border separates them cleanly without a redundant vertical stroke.
        let bare = self.parts.sides.floating || !crate::interface::new();
        div().relative().size_full().flex().flex_col()
            .when(bare, |d| d.bg(l.ink.opacity(0.028)).border_r_1().border_color(l.ink.opacity(0.08 * (1.0 - 0.6 * p.clamp(0.0, 1.0)))))
            .child(strip).child(div().relative().flex_none().px(px(10.0)).pb(px(8.0)).child(self.footer(cx))).into_any_element()
    }
    /// Two fingers across the bar. True when the movement is of the strip and not of a list in it.
    fn slide(&mut self, e: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let d = e.delta.pixel_delta(px(20.0));
        let (dx, dy) = (f32::from(d.x), f32::from(d.y));
        let ends = matches!(e.touch_phase, TouchPhase::Ended | TouchPhase::Cancelled);
        let now = Instant::now();
        let s = &mut self.parts.sides.slide;
        // What a push leaves behind after it was let go does not push again.
        if s.spent.is_some_and(|at| now - at < Duration::from_millis(140)) && s.held.is_none() && e.touch_phase != TouchPhase::Started { s.spent = Some(now); return dx.abs() > dy.abs(); }
        if s.held.is_none() && (ends || !e.delta.precise() || dx.abs() < 1.0 || dx.abs() <= dy.abs() * 1.4) { return false }
        if ends { self.let_slide(window, cx); return true }
        let v = s.at.value() - dx / geometry::BAR;
        // Past the ends it gives way less and less.
        s.at.jump(if v < 0.0 { v.max(-0.4) * 0.9 } else if v > 1.0 { 1.0 + (v - 1.0).min(0.4) * 0.9 } else { v });
        s.speed = s.speed * 0.6 + (-dx) * 0.4;
        s.held = Some(now);
        cx.notify();
        // What sends no end is over when it goes quiet.
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(160)).await;
            let _ = this.update_in(cx, |room, window, cx| if room.parts.sides.slide.held == Some(now) { room.let_slide(window, cx) });
        }).detach();
        true
    }
    /// It is let go: with speed it goes where it was going, and without it to the nearest.
    fn let_slide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let s = &mut self.parts.sides.slide;
        let music = sides::lands(s.at.value(), s.speed);
        (s.held, s.speed, s.spent) = (None, 0.0, Some(Instant::now()));
        let page = self.parts.stage.page;
        if music && page != Page::Music { stage::open(self, Page::Music, window, cx) } else if !music && page == Page::Music { stage::open(self, Page::Chat, window, cx) }
        cx.notify();
    }
    fn chats_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let searching = self.parts.sides.searching;
        let query = if searching { self.parts.sides.search.as_ref().map(|f| f.read(cx).value().to_string()).unwrap_or_default() } else { String::new() };
        let (entries_key, all, cut) = self.cached_entries(&query);
        // Divided, only what is seen is made: the agents have the bar for themselves, and so do the conversations.
        let lane = self.lane();
        let (ways, pages) = self.ways_list(cx);
        let of_agents = lane == Some(Lane::Agents);
        // There the field looks for agents and groups, and a part with nobody found says nothing.
        let wanted = if of_agents { query.trim() } else { "" };
        let (crew, bands, extra) = if lane == Some(Lane::Threads) { (None, None, -AGENTS) } else {
            let (crew, extra) = crate::crew::rail::section(self, of_agents, wanted, window, cx);
            let (bands, taken) = crate::crew::bands::section(self, of_agents, wanted, window, cx);
            (crew, bands, extra + taken)
        };
        let nobody = (!wanted.is_empty() && crew.is_none() && bands.is_none()).then(|| div().pt(px(24.0)).flex().justify_center().text_size(text::BODY).text_color(l.soft).child(t!("Sin coincidencias")));
        let extra = extra + pages;
        let left = f32::from(window.viewport_size().height) - 340.0 - extra - crate::canvas::extra(self) - crate::archive::RAIL_ROW - if crate::clients::fresh::shows(self) { crate::clients::fresh::ROW } else { 0.0 };
        let detailed = self.parts.sides.marks.density == Density::Detailed;
        let row_h = if detailed { geometry::PAIR + 4.0 } else { geometry::ROW + 1.0 };
        let least = match all.len() { 0 => 0.0, n => 4.0 + geometry::PART + row_h * n.min(2) as f32 };
        // Lower still nothing more can give way: all that is over the foot scrolls as one, and the foot stays in sight.
        let low = left < least;
        let ash = crate::sides::dust::Ash::default();
        self.parts.sides.ash = ash.clone();
        let grouping = self.parts.sides.marks.grouping();
        let settled_only = self.parts.sides.filters.settled == SettledFilter::Only;
        // A search or `Only settled` shows one direct list; otherwise follow Capy's `Group by` (`None` / `Projects` / `Folders`).
        let body = if settled_only {
            self.settled_only_list(&all, detailed, cx)
        } else if !query.is_empty() {
            self.newest_list(entries_key, &all, &query, detailed, cx)
        } else {
            match grouping {
                GroupBy::Projects => self.projects_grouped(entries_key, &all, detailed, cx),
                GroupBy::Folders => self.folders_grouped(&all, detailed, cx),
                GroupBy::None => match self.parts.sides.marks.by {
                    By::State => self.parted_list(&all, detailed, cx),
                    _ => self.newest_list(entries_key, &all, "", detailed, cx),
                },
            }
        };
        if let Some(id) = self.parts.sides.erasing.clone() { let width = self.parts.sides.slim_width.get(); sides::prepare(self, &id, width, true, window, cx); }
        // The buttons of the window have the first line; under it, his face and what is looked for or begun.
        let top = div().h(px(geometry::LINE)).mr(px(-OUT)).flex_none().flex().items_center().justify_end().window_control_area(WindowControlArea::Drag).child(sides::shell::buttons(self, true, cx));
        // The classic bar has all of it in the first line.
        let fresh = crate::interface::new();
        let brand = div().h(px(geometry::LINE)).when(fresh, |d| d.mt(px(6.0))).mr(px(-OUT)).pl(px(geometry::EDGE)).flex_none().flex().items_center().window_control_area(WindowControlArea::Drag)
            .map(|d| match lane { Some(now) => d.ml(px(-4.0)).child(self.lane_switch(now, window, cx)), None => d.when(fresh, |d| d.child(bruh_face(22.0))) }).child(div().flex_1())
            .child(action("rail-search", "search", if of_agents { t!("Buscar agentes y grupos") } else { t!("Buscar") }, searching, cx).on_click(cx.listener(|room, _, window, cx| room.seek(!room.parts.sides.searching, window, cx))))
            // Beside the agents, what is made are agents and groups, each from its own part.
            .when(!of_agents, |d| d.child(action("new", "square-pen", crate::speech::tip::named(t!("Nueva conversación"), &hotkeys::label(Act::New)), false, cx).on_click(cx.listener(|room, _, window, cx| room.show(None, window, cx)))))
            .when(!fresh, |d| d.child(sides::shell::buttons(self, true, cx)));
        // With the bar divided, what has nothing in it does not take a place among the conversations.
        let boards = (grouping == GroupBy::None && (lane.is_none() || crate::canvas::any_loose(self))).then(|| crate::canvas::section(self, cx));
        // Unified Capy `Threads` (`Hilos`) header in every grouping mode (`+` and `...` with View/Filter/New folder).
        let header = Some(self.header(cx).into_any_element());
        let filter_pills = self.active_filter_pills(cx);
        let new_folder = self.parts.sides.creating_folder.then(|| self.folder_field(cx));
        let search = searching.then(|| self.search_field(cx));
        let chats = div().relative().flex().flex_col().pt(px(2.0)).child(body).when(cut > 0, |d| d.child(div().px(px(geometry::EDGE)).py(px(6.0)).text_size(text::SMALL).text_color(l.faint).child(tf!("Y {cut} más. Escribe algo más para afinar.", cut = cut)))).child(crate::sides::dust::layer(&ash));
        let middle = if of_agents {
            ways.into_iter().chain(search).chain([scrolls("bar-agents", 0.0, div().flex().flex_col().children(crew).children(bands).children(nobody), window, cx)]).collect()
        } else if low {
            vec![scrolls("bar", 0.0, div().flex().flex_col().children(ways).children(crew).children(bands).children(boards).children(header).children(filter_pills).children(new_folder).children(search).child(chats), window, cx)]
        } else {
            let mut all: Vec<AnyElement> = ways.into_iter().chain(crew).collect();
            all.extend(bands);
            all.extend(boards);
            all.extend(header);
            all.extend(filter_pills);
            all.extend(new_folder);
            all.extend(search);
            all.push(scrolls("chats", least, chats, window, cx));
            all
        };
        let archived = crate::archive::rail_row(self, cx);
        div().size_full().flex().flex_col().px(px(10.0)).pt(px(geometry::line_top()))
            .when(fresh, |d| d.child(top))
            .child(brand)
            .children(middle)
            .when(!of_agents, |d| d.child(div().flex_none().pt(px(4.0)).child(archived)))
            .children(crate::clients::fresh::line(self, cx))
            .children(peek::card(self, window, cx))
            .into_any_element()
    }
    fn entries_key(&self, query: &str) -> u64 {
        let s = &self.parts.sides;
        let mut h = DefaultHasher::new();
        self.desk.turn().hash(&mut h);
        query.hash(&mut h);
        self.bar_divided().hash(&mut h);
        s.marks.pins.hash(&mut h);
        s.marks.grouping().hash(&mut h);
        s.marks.density.hash(&mut h);
        s.filters.hash(&mut h);
        // Settled state changes with manual close/reopen and hourly auto-settle ticks.
        ((bruh_core::model::now() / 60.0) as u64).hash(&mut h);
        s.marks.closed.len().hash(&mut h);
        for (k, v) in &s.marks.closed { (k, v.to_bits()).hash(&mut h); }
        s.marks.kept.len().hash(&mut h);
        for (k, v) in &s.marks.kept { (k, v.to_bits()).hash(&mut h); }
        s.marks.folders.len().hash(&mut h);
        for f in &s.marks.folders { (&f.id, &f.name, &f.chats).hash(&mut h); }
        if !s.fake.is_empty() {
            let mut fakes: Vec<(&String, u8)> = s.fake.iter().map(|(k, v)| (k, v.clone() as u8)).collect();
            fakes.sort_unstable();
            fakes.hash(&mut h);
        }
        s.gone.len().hash(&mut h);
        for g in &s.gone { g.entry.id.hash(&mut h); }
        (bruh_lang::now() as u8).hash(&mut h);
        h.finish().max(1)
    }

    fn cached_entries(&self, query: &str) -> (u64, Rc<Vec<Entry>>, usize) {
        let key = self.entries_key(query);
        {
            let cache = self.parts.sides.rail_cache.borrow();
            if cache.entries_key == key {
                return (key, cache.entries.clone(), cache.cut);
            }
        }
        let mut all = self.entries(query);
        // The groups have their own place over the conversations. A search looks for them too.
        if query.is_empty() || self.lane() == Some(Lane::Threads) { all.retain(|e| !e.band); }
        // Apply sidebar Project and PR-status filters (Settled visibility is handled per-section).
        let filters = &self.parts.sides.filters;
        if filters.project.is_some() || filters.pr.is_some() {
            all.retain(|e| filters.matches_meta(e));
        }
        // Drawing hundreds of matches at each key is what makes a search slow, and nobody reads them: the newest are enough.
        let cut = if query.is_empty() { 0 } else { all.len().saturating_sub(MATCHES) };
        if cut > 0 { all.sort_by(|a, b| b.updated.total_cmp(&a.updated)); all.truncate(MATCHES); }
        let entries = Rc::new(all);
        let mut cache = self.parts.sides.rail_cache.borrow_mut();
        cache.entries_key = key;
        cache.entries = entries.clone();
        cache.cut = cut;
        (key, entries, cut)
    }

    /// The conversations that have something in them, with what the list needs of each. The ones leaving stay until they are gone.
    pub fn entries(&self, query: &str) -> Vec<Entry> {
        let s = &self.parts.sides;
        let now = bruh_core::model::now();
        let pins: HashSet<&str> = s.marks.pins.iter().map(String::as_str).collect();
        let mut found = self.found.borrow_mut();
        let mut all: Vec<Entry> = self.desk.read(|state| state.talks().chain(state.bands().into_iter().filter(|c| c.items.is_empty())).filter(|c| found.finds(query, c)).map(|c| {
            let status = s.fake.get(&c.id).cloned().unwrap_or_else(|| state.status_of(c));
            let pinned = pins.contains(c.id.as_str());
            let done = s.marks.done_since(c, &status, now);
            let pr = list::PrState::from_pull(&c.ship.pull);
            let folder = s.marks.folder_of(&c.id).map(str::to_owned);
            let branch = c.copy.as_ref().map(|k| k.branch.clone()).filter(|b| !b.is_empty());
            // Who answered last, with the model it gave; with no answer yet, the one chosen.
            let (client, model) = c.items.iter().rev().find_map(|i| i.client.map(|k| (k, i.model.clone()))).unwrap_or_else(|| (c.engine.client, c.engine.model.clone()));
            Entry {
                id: c.id.clone(), // «Conversación» is also what a chat with no words of its own is kept as.
                title: if c.title.is_empty() || c.title == "Conversación" { t!("Conversación").into() } else { c.title.clone() }, project: c.project.clone(),
                client: Some(client), model, updated: c.updated, apart: c.copy.is_some(), alone: c.automation.is_some(),
                pinned, done, status, of: c.born.as_ref().and(c.parent.clone()), under: false, band: c.band.is_some(), awaits: c.awaits.iter().find(|a| !a.skip && a.end.is_none()).map(|a| a.title.clone()),
                pr, folder, branch,
            }
        }).collect());
        all.extend(s.gone.iter().map(|g| g.entry.clone()));
        all
    }

    fn header(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let add = action("rail-add", "plus", crate::speech::tip::named(t!("Nueva conversación"), &hotkeys::label(Act::New)), false, cx).on_click(cx.listener(|room, _, window, cx| room.show(None, window, cx)));
        section_head(t!("Hilos"), add.into_any_element(), self.header_menu(cx), cx)
            // Alone in a divided bar it starts where the agents do: going from one to the other, the name stays at its height.
            .mt(px(if self.bar_divided() { geometry::APART - 4.0 } else { geometry::APART }))
    }

    /// Compact dismissible pills shown right below `Hilos` when any sidebar filter is active.
    fn active_filter_pills(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let f = &self.parts.sides.filters;
        let since = self.parts.sides.marks.since;
        if f.is_empty() && since == Since::All { return None; }
        let l = Look::of(cx);
        let pill = |id: &'static str, text: String, on_clear: Box<dyn Fn(&mut Room, &mut Context<Room>)>| {
            div().id(id).h(px(22.0)).px(px(7.0)).rounded(px(6.0)).bg(l.ink.opacity(0.06)).border_1().border_color(l.ink.opacity(0.09))
                .flex().items_center().gap(px(4.0)).text_size(px(11.0)).text_color(l.ink.opacity(0.82)).cursor_pointer()
                .hover(move |s| s.bg(l.ink.opacity(0.11)))
                .child(div().max_w(px(140.0)).truncate().child(text))
                .child(glyph("x", 10.0, l.soft))
                .on_click(cx.listener(move |room, _, _, cx| { on_clear(room, cx); cx.notify(); }))
        };
        let mut pills = Vec::new();
        if let Some(proj) = &f.project {
            let label = list::place(proj.as_deref());
            pills.push(pill("flt-proj", label, Box::new(|room, _| { room.parts.sides.filters.project = None; })));
        }
        if let Some(pr) = f.pr {
            pills.push(pill("flt-pr", format!("PR: {}", pr.label()), Box::new(|room, _| { room.parts.sides.filters.pr = None; })));
        }
        if f.settled != SettledFilter::Show {
            pills.push(pill("flt-settled", format!("{}: {}", t!("Resueltos"), f.settled.label()), Box::new(|room, _| { room.parts.sides.filters.settled = SettledFilter::Show; })));
        }
        if since != Since::All {
            pills.push(pill("flt-since", since.name().into(), Box::new(|room, _| { room.parts.sides.marks.since = Since::All; room.parts.sides.keep(); })));
        }
        Some(div().flex_none().flex().flex_wrap().gap(px(4.0)).px(px(geometry::EDGE)).pt(px(2.0)).pb(px(4.0)).children(pills).into_any_element())
    }

    /// Inline field for creating a new custom sidebar folder.
    fn folder_field(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(field) = self.parts.sides.folder_input.clone() else { return div().into_any_element() };
        TextField::new(&field, cx).h(px(28.0)).my(px(4.0)).px(px(geometry::EDGE)).font_weight(FontWeight::MEDIUM)
            .on_escape(cx.listener(|room, _, _, cx| { room.parts.sides.creating_folder = false; room.parts.sides.renaming_folder = None; cx.notify(); }))
            .into_any_element()
    }

    pub fn start_new_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.parts.sides.creating_folder = true;
        self.parts.sides.renaming_folder = None;
        if let Some(f) = self.parts.sides.folder_input.clone() {
            f.update(cx, |f, cx| { f.set_value("", window, cx); f.focus(window, cx); });
        }
        cx.notify();
    }

    pub fn rename_folder_start(&mut self, folder_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.parts.sides.marks.folders.iter().find(|f| f.id == folder_id).map(|f| f.name.clone()).unwrap_or_default();
        self.parts.sides.renaming_folder = Some(folder_id.to_owned());
        self.parts.sides.creating_folder = false;
        if let Some(f) = self.parts.sides.folder_input.clone() {
            f.update(cx, |f, cx| { f.set_value(current, window, cx); f.focus(window, cx); });
        }
        cx.notify();
    }

    /// Mark every unread conversation as read (Capy's `Mark all as read`).
    pub fn mark_all_read(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<String> = self.desk.read(|s| s.chats.iter().filter(|c| c.news).map(|c| c.id.clone()).collect());
        for id in ids {
            self.desk.seen(&id);
        }
        self.parts.sides.unread = None;
        cx.notify();
    }

    /// Mark a thread as Settled (`Resuelto`) or reopen it, with a brief Undo toast.
    pub fn settle(&mut self, id: &str, settled: bool, cx: &mut Context<Self>) {
        let now = bruh_core::model::now();
        let title = self.desk.read(|s| s.chat(id).map(|c| c.title.clone())).unwrap_or_else(|| t!("Conversación").into());
        if settled {
            self.parts.sides.marks.close(id, now);
            self.body.chimes.play(Chime::Fold);
        } else {
            self.parts.sides.marks.reopen(id, now);
            self.body.chimes.play(Chime::Unfold);
        }
        self.parts.sides.keep();
        self.parts.sides.settled_toast_seq += 1;
        let seq = self.parts.sides.settled_toast_seq;
        self.parts.sides.settled_toast = Some(sides::SettledToast {
            chat_id: id.to_owned(),
            title: if title.is_empty() { t!("Conversación").into() } else { title },
            settled,
            seq,
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = this.update(cx, |room, cx| {
                if room.parts.sides.settled_toast.as_ref().is_some_and(|t| t.seq == seq) {
                    room.parts.sides.settled_toast = None;
                    cx.notify();
                }
            });
        }).detach();
        cx.notify();
    }

    /// Collapsible `Resueltos N` (`Settled N`) section matching Capy's bottom-of-threads layout.
    pub(super) fn settled_section(&mut self, all: &[Entry], detailed: bool, light: &Entity<crate::feel::RowLight>, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.parts.sides.filters.settled == SettledFilter::Hide { return None; }
        let settled = list::done(all);
        if settled.is_empty() { return None; }
        let shut = self.parts.sides.marks.done_folded;
        let line = self.section("done", t!("Resueltos"), settled.len(), Some(shut), cx);
        let seen = self.unfolding("in done", !shut);
        let rows: Vec<AnyElement> = if seen {
            settled.iter().map(|e| self.chat_row(e, detailed, light, cx)).collect()
        } else {
            vec![]
        };
        Some(
            div().flex().flex_col().pt(px(8.0)).pb(px(4.0))
                .child(line)
                .child(drawer("done-drawer", !shut, move |_, _| div().flex().flex_col().children(rows).into_any_element()))
                .into_any_element(),
        )
    }

    /// Direct list of settled threads when `Filters -> Settled -> Only settled` is active.
    fn settled_only_list(&mut self, all: &[Entry], detailed: bool, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let settled = list::done(all);
        if settled.is_empty() { return empty(t!("Sin hilos resueltos"), cx).into_any_element(); }
        let light = self.parts.sides.light("recent", cx);
        let rows: Vec<AnyElement> = settled.iter().map(|e| self.chat_row(e, detailed, &light, cx)).collect();
        lit(&light, l.ink.opacity(0.06)).children(rows).into_any_element()
    }

    /// Capy `Group by: Projects`: pinned at top, clean collapsible projects + loose chats, then collapsible `Resueltos N`.
    fn projects_grouped(&mut self, entries_key: u64, all: &[Entry], detailed: bool, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        if !cx.has_active_drag() { self.parts.sides.target = None; }
        let held = list::pinned(all, &self.parts.sides.marks.pins);
        let light = self.parts.sides.light("recent", cx);
        let pins: Vec<AnyElement> = held.iter().map(|e| self.chat_row(e, detailed, &light, cx)).collect();
        let projects = self.project_list(entries_key, all, detailed, cx);
        let loose: Vec<Entry> = all.iter().filter(|e| !e.pinned && e.done.is_none() && e.project.is_none()).cloned().collect();
        let loose_block = (!loose.is_empty()).then(|| {
            let folded = self.parts.sides.marks.folded.contains("part:chats");
            let head = self.section("part:chats", t!("Sin proyecto"), loose.len(), Some(folded), cx);
            let body = self.cut_rows("part:chats", &loose, !folded, detailed, &light, cx);
            div().flex().flex_col().pt(px(if crate::interface::new() { geometry::APART } else { 6.0 })).child(head).child(body)
        });
        let settled = self.settled_section(all, detailed, &light, cx);
        // One light for all that is not in a project: the pinned ones, the loose ones and the settled ones.
        lit(&light, l.ink.opacity(0.06)).children(pins).child(projects).children(loose_block).children(settled).into_any_element()
    }

    /// Capy `Group by: Folders`: pinned at top, user-created collapsible folders, ungrouped threads, then collapsible `Resueltos N`.
    fn folders_grouped(&mut self, all: &[Entry], detailed: bool, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        if !cx.has_active_drag() { self.parts.sides.target = None; }
        let held = list::pinned(all, &self.parts.sides.marks.pins);
        let light = self.parts.sides.light("recent", cx);
        let (folders, rest) = list::by_folder(all, &self.parts.sides.marks.folders);
        let mut out = lit(&light, l.ink.opacity(0.06));
        if !held.is_empty() {
            let rows: Vec<AnyElement> = held.iter().map(|e| self.chat_row(e, detailed, &light, cx)).collect();
            out = out.children(rows);
        }
        if folders.is_empty() && rest.is_empty() && held.is_empty() {
            let settled = self.settled_section(all, detailed, &light, cx);
            if settled.is_none() {
                return empty(t!("Aún no hay conversaciones"), cx).into_any_element();
            }
            return out.children(settled).into_any_element();
        }
        for (fid, name, rows) in folders {
            let fold_key = format!("folder:{fid}");
            let folded = self.parts.sides.marks.folded.contains(&fold_key);
            let head = self.folder_line(&fid, &name, folded, rows.len(), cx);
            let f_light = self.parts.sides.light(&fold_key, cx);
            let seen = self.unfolding(&fold_key, !folded);
            let children: Vec<AnyElement> = if seen {
                rows.iter().map(|e| self.chat_row(e, detailed, &f_light, cx)).collect()
            } else {
                vec![]
            };
            let ink = l.ink;
            out = out.child(
                div().flex().flex_col().child(head).when(!rows.is_empty(), |d| {
                    d.child(drawer(SharedString::from(format!("fdrawer-{fid}")), !folded, move |_, _| {
                        lit(&f_light, ink.opacity(0.06)).pl(px(10.0)).children(children).into_any_element()
                    }))
                }),
            );
        }
        if !rest.is_empty() {
            let head = (!self.parts.sides.marks.folders.is_empty()).then(|| self.section("ungrouped", t!("Sin carpeta"), rest.len(), None, cx));
            let rows: Vec<AnyElement> = rest.iter().map(|e| self.chat_row(e, detailed, &light, cx)).collect();
            out = out.child(div().flex().flex_col().pt(px(4.0)).children(head).children(rows));
        }
        out.children(self.settled_section(all, detailed, &light, cx)).into_any_element()
    }
    pub fn seek(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.parts.sides.searching = on;
        // What was read to find is only kept while looking.
        if !on { self.found.get_mut().clear(); }
        if let Some(f) = self.parts.sides.search.clone() { f.update(cx, |f, cx| { if on { f.focus(window, cx) } else { f.set_value("", window, cx) } }); }
        if !on { self.fields.text.update(cx, |f, cx| f.focus(window, cx)); }
        cx.notify();
    }
    fn search_field(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(field) = self.parts.sides.search.clone() else { return div().into_any_element() };
        let what = SearchField::new(&field, cx).h(px(30.0)).my(px(6.0)).flex_none().gap(px(8.0)).px(px(geometry::EDGE)).rounded(corner::BUTTON).clearable("unsearch");
        let wrap = div().flex_none().on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" { room.seek(false, window, cx); })).child(what);
        if cx.reduce_motion() { return wrap.into_any_element(); }
        arrive("rail-search-in", wrap, 0.16, point(0.0, -10.0), ease_out).into_any_element()
    }

    /// Whether what a «Ver más» hides has to be made: while it is open and the moment it takes to fold. Hidden rows cost as much as
    /// the ones in sight.
    fn unfolding(&mut self, key: &str, open: bool) -> bool {
        let lately = &mut self.parts.sides.lately;
        if open { lately.insert(key.to_owned(), std::time::Instant::now()); return true; }
        if lately.get(key).is_some_and(|at| at.elapsed().as_secs_f32() < 0.8) { return true; }
        lately.remove(key);
        false
    }
    /// The pinned ones, over whatever the order of the rest is.
    fn pinned_part(&mut self, held: &[Entry], query: &str, detailed: bool, light: &Entity<crate::feel::RowLight>, cx: &mut Context<Self>) -> Option<AnyElement> {
        if held.is_empty() { self.parts.sides.tuck(list::PINS_TUCK, false, false); return None; }
        let shut = self.parts.sides.marks.pins_folded && query.is_empty();
        // Folded with something at work, each row closes by itself and those at work stay, going up as the others leave.
        let tucked = self.parts.sides.tuck(list::PINS_TUCK, shut, held.iter().any(|e| list::stays_visible(&e.status)));
        let line = self.section("pins", t!("Ancladas"), held.len(), Some(shut), cx);
        let inside: Vec<AnyElement> = held.iter().map(|e| {
            let row = self.chat_row(e, detailed, light, cx);
            drawer(SharedString::from(format!("pin-keep-{}", e.id)), !tucked || list::stays_visible(&e.status), move |_, _| row).into_any_element()
        }).collect();
        Some(div().flex().flex_col().pb(px(6.0)).child(line).child(drawer("pins-drawer", !shut || tucked, move |_, _| div().flex().flex_col().children(inside).into_any_element())).into_any_element())
    }
    /// One list cut in parts that fold, by how each one is.
    fn parted_list(&mut self, all: &[Entry], detailed: bool, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        if !cx.has_active_drag() { self.parts.sides.target = None; }
        let held = list::pinned(all, &self.parts.sides.marks.pins);
        let parts = self.states(all);
        let light = self.parts.sides.light("recent", cx);
        let settled = self.settled_section(all, detailed, &light, cx);
        if parts.is_empty() && held.is_empty() && settled.is_none() { return empty(if all.is_empty() { t!("Aún no hay conversaciones") } else { t!("Nada en este tiempo") }, cx).into_any_element(); }
        let mut out = lit(&light, l.ink.opacity(0.06)).children(self.pinned_part(&held, "", detailed, &light, cx));
        for (key, rows) in parts {
            let shut = self.parts.sides.marks.folded.contains(key);
            let line = self.section(key, list::part_name(key), rows.len(), Some(shut), cx);
            let body = self.cut_rows(key, &rows, !shut, detailed, &light, cx);
            out = out.child(div().flex().flex_col().pb(px(6.0)).child(line).child(body));
        }
        out.children(settled).into_any_element()
    }
    /// The newest first, the pinned ones apart over them, and settled threads below.
    fn newest_list(&mut self, entries_key: u64, all: &[Entry], query: &str, detailed: bool, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        if !cx.has_active_drag() { self.parts.sides.target = None; }
        let (held, newest) = {
            let mut h = DefaultHasher::new();
            entries_key.hash(&mut h);
            self.parts.sides.marks.pins.hash(&mut h);
            let key = h.finish().max(1);
            let mut cache = self.parts.sides.rail_cache.borrow_mut();
            if cache.recent_key != key {
                cache.held = Rc::new(list::pinned(all, &self.parts.sides.marks.pins));
                cache.newest = Rc::new(list::newest(all));
                cache.recent_key = key;
            }
            (cache.held.clone(), cache.newest.clone())
        };
        // A search looks in all of them.
        let newest = if query.is_empty() && self.parts.sides.marks.since != Since::All { Rc::new(self.lately(newest.to_vec())) } else { newest };
        let (first, rest) = list::preview(&newest, if query.is_empty() { self.many(MANY) } else { newest.len() }, 2, self.chat.as_deref());
        let open = self.parts.sides.wide.contains("recent");
        let light = self.parts.sides.light("recent", cx);
        // The canvases have their own section in the bar, unless a search looks for them too.
        let boards = if query.is_empty() { vec![] } else { let mut all = crate::canvas::found(self, query); all.sort_by(|a, b| b.updated.total_cmp(&a.updated)); all };
        let settled = query.is_empty().then(|| self.settled_section(all, detailed, &light, cx)).flatten();
        let mut out = lit(&light, l.ink.opacity(0.06)).children(held.iter().map(|e| self.chat_row(e, detailed, &light, cx)));
        if newest.is_empty() && held.is_empty() && boards.is_empty() && settled.is_none() { out = out.child(empty(if !query.is_empty() { t!("Sin coincidencias") } else if all.is_empty() { t!("Aún no hay conversaciones") } else { t!("Nada en este tiempo") }, cx)); }
        let mut boards = boards.into_iter().peekable();
        for e in first {
            // The ones that wait for an answer stay first; the rest go by date.
            while e.status != bruh_core::desk::Status::Waiting && boards.peek().is_some_and(|b| b.updated > e.updated) { let card = boards.next().unwrap(); out = out.child(crate::canvas::board_row(self, &card, detailed, &light, cx)); }
            out = out.child(self.chat_row(e, detailed, &light, cx));
        }
        for card in boards { out = out.child(crate::canvas::board_row(self, &card, detailed, &light, cx)); }
        if !rest.is_empty() {
            let hidden = rest.len();
            let seen = self.unfolding("recent", open);
            let rest: Vec<AnyElement> = rest.into_iter().take(if seen { hidden } else { 0 }).map(|e| self.chat_row(e, detailed, &light, cx)).collect();
            out = out.child(drawer("recent-more", open, move |_, _| crate::frost::well("recent-well", px(258.0), rest).into_any_element())).child(self.more_line("recent", hidden, &light, cx));
        }
        out.children(settled).into_any_element()
    }
    /// Under their projects, what each has hanging from it.
    fn project_list(&mut self, entries_key: u64, all: &[Entry], detailed: bool, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let open = self.of(|c| c.project.clone()).flatten().or_else(|| self.chat.is_none().then(|| self.new.project.clone()).flatten());
        // The ones he chose are there with nothing in them yet.
        let kept = self.desk.read(|s| s.prefs.spaces.clone());
        let base_groups = {
            let marks = &self.parts.sides.marks;
            let mut h = DefaultHasher::new();
            entries_key.hash(&mut h);
            marks.pins.hash(&mut h);
            open.hash(&mut h);
            (marks.by as u8).hash(&mut h);
            kept.hash(&mut h);
            if !marks.order.is_empty() {
                let mut keys: Vec<&String> = marks.order.keys().collect();
                keys.sort_unstable();
                for k in keys {
                    k.hash(&mut h);
                    marks.order[k].hash(&mut h);
                }
            }
            let key = h.finish().max(1);
            let mut cache = self.parts.sides.rail_cache.borrow_mut();
            if cache.groups_key != key {
                cache.groups = Rc::new(list::spaces(all, &marks.pins, &marks.order, open.as_deref(), &kept, marks.by));
                cache.groups_key = key;
            }
            cache.groups.clone()
        };
        // Each project has its canvases too, even with no conversation left in sight.
        let mut boards = crate::canvas::found(self, "");
        boards.retain(|c| c.project.is_some());
        boards.sort_by(|a, b| b.updated.total_cmp(&a.updated));
        let extra_projects: Vec<Option<String>> = {
            let mut seen: HashSet<Option<&str>> = base_groups.iter().map(|g| g.0.as_deref()).collect();
            let mut extra = Vec::new();
            for card in &boards {
                if seen.insert(card.project.as_deref()) { extra.push(card.project.as_deref().map(Into::into)); }
            }
            extra
        };
        // Opening a conversation of another project moves none of them: each stays where it is until the user moves it.
        let mut keys: Vec<String> = base_groups.iter().map(|g| g.0.clone().unwrap_or_default()).collect();
        keys.extend(extra_projects.iter().map(|p| p.clone().unwrap_or_default()));
        self.parts.sides.seat(&keys);
        let held_index: HashMap<String, usize> = self.parts.sides.marks.projects.iter().enumerate().map(|(i, p)| (p.clone(), i)).collect();
        let mut order: Vec<usize> = (0..base_groups.len() + extra_projects.len()).collect();
        let project_of = |idx: usize| -> Option<&str> {
            if idx < base_groups.len() { base_groups[idx].0.as_deref() } else { extra_projects[idx - base_groups.len()].as_deref() }
        };
        order.sort_by_key(|&idx| held_index.get(project_of(idx).unwrap_or("")).copied().unwrap_or(0));
        if order.is_empty() { return empty(t!("Aún no hay proyectos"), cx).into_any_element(); }
        let fresh = crate::interface::new();
        let mut out = div().flex().flex_col();
        for (n, idx) in order.into_iter().enumerate() {
            let (project, rows): (Option<String>, &[Entry]) = if idx < base_groups.len() {
                (base_groups[idx].0.clone(), &base_groups[idx].1)
            } else {
                (extra_projects[idx - base_groups.len()].clone(), &[])
            };
            let key = project.clone().unwrap_or_default();
            let folded = self.parts.sides.marks.folded.contains(&key);
            let mine: Vec<_> = boards.iter().filter(|c| c.project.as_deref() == project.as_deref()).cloned().collect();
            // The whole of it, name and conversations, takes another project that is carried over it.
            let spot = format!("s:{key}");
            let aimed = self.aimed(&spot, cx);
            // The line says where it would go: under this one when the carried one comes from above.
            let after = aimed && self.parts.sides.carried.as_ref().is_some_and(|c| held_index.get(c.as_str()) < held_index.get(key.as_str()));
            let (aim, onto) = (spot.clone(), key.clone());
            let mut block = div().id(SharedString::from(spot)).relative().flex().flex_col().flex_none().when(fresh && n > 0, |d| d.mt(px(geometry::APART)))
                .on_drag_move::<Shelf>(cx.listener(move |room, ev: &DragMoveEvent<Shelf>, _, cx| { room.parts.sides.carried = Some(ev.drag(cx).key.clone()); room.aim(&aim, ev, cx) }))
                .on_drop(cx.listener(move |room, held: &Shelf, _, cx| room.drop_shelf(&held.key, &onto, cx)))
                .child(self.project_line(project.clone(), folded, rows.len() + mine.len(), cx))
                .when(aimed, |d| d.child(drag::mark_line(l.ink).when(after, |m| m.top_auto().bottom(px(-3.0))).when(!after, |m| m.top(px(1.5)))));
            if rows.is_empty() && mine.is_empty() { out = out.child(block); continue; }
            let light = self.parts.sides.light(&format!("p{key}"), cx);
            // Folded with something at work, each row closes by itself and those at work stay, going up as the others leave.
            let tucked = self.parts.sides.tuck(&key, folded, rows.iter().any(|e| list::stays_visible(&e.status)));
            let shelf: Vec<AnyElement> = mine.iter().map(|c| crate::canvas::line(self, c, &light, cx)).collect();
            let (first, hidden) = list::preview(rows, 5, 1, self.chat.as_deref());
            let more = !hidden.is_empty();
            let first: Vec<AnyElement> = first.into_iter().map(|e| {
                let row = self.chat_row(e, detailed, &light, cx);
                drawer(SharedString::from(format!("keep-{}", e.id)), !tucked || list::stays_visible(&e.status), move |_, _| row).into_any_element()
            }).collect();
            let wide = self.parts.sides.wide.contains(&key);
            let seen = more && self.unfolding(&key, wide && !folded);
            // One at work that «Ver más» hides comes out from there while it is folded: it is never in both places.
            let out_of_more = |e: &Entry| tucked && list::stays_visible(&e.status);
            let mut late: Vec<AnyElement> = vec![];
            for &e in &hidden {
                let on = out_of_more(e);
                if !self.unfolding(&format!("late-{}", e.id), on) || (!on && seen) { continue; }
                let row = self.chat_row(e, detailed, &light, cx);
                late.push(drawer(SharedString::from(format!("late-{}", e.id)), on, move |_, _| row).into_any_element());
            }
            let rest: Vec<AnyElement> = if seen { hidden.iter().copied().filter(|e| !out_of_more(e)).map(|e| self.chat_row(e, detailed, &light, cx)).collect() } else { vec![] };
            let line = more.then(|| self.more_line(&key, hidden.len(), &light, cx));
            let (ink, inner, below) = (l.ink, key.clone(), key.clone());
            block = block.child(drawer(SharedString::from(format!("drawer-{key}")), !folded || tucked, move |_, _| {
                // In the new one they are under the name of the project and nothing else: no step in, no line to hang from.
                lit(&light, ink.opacity(0.06)).when(!fresh, |d| d.pl(px(geometry::ICON + geometry::EDGE))
                    .child(div().absolute().left(px(geometry::EDGE + geometry::ICON / 2.0 - 0.5)).top(px(3.0)).bottom(px(3.0)).w(px(1.0)).bg(ink.opacity(0.10))))
                    .when(!shelf.is_empty(), |d| d.child(drawer(SharedString::from(format!("shelf-{inner}")), !tucked, move |_, _| div().flex().flex_col().children(shelf).into_any_element())))
                    .children(first)
                    .when(more, |d| d.child(drawer(SharedString::from(format!("wide-{inner}")), wide && !tucked, move |_, _| crate::frost::well(format!("wide-rows-{inner}"), px(258.0), rest).into_any_element())))
                    .children(late)
                    .children(line.map(|line| drawer(SharedString::from(format!("line-{below}")), !tucked, move |_, _| line))).into_any_element()
            }));
            out = out.child(block);
        }
        out.into_any_element()
    }

    /// Capy-style footer: the picture of the user of the computer, that opens their menu, on the left and uniform 28×28 rounded module buttons on the right.
    fn footer(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let l = Look::of(cx);
        // The page that is open keeps its soft square fill, and another click goes back to the chat.
        let page = self.parts.stage.page;
        let (threads_on, crew, tunes) = (page == Page::Threads || sides::list_beside(self), page == Page::Agents && self.parts.crew.at == At::List, page == Page::Music);
        let badge = crate::archive::auto_badge(self);
        let fresh = crate::interface::new();
        let face = div().relative().size(px(26.0)).flex_none().flex().items_center().justify_center().map(|d| if fresh { d.child(crate::owner::portrait(26.0, 7.5, cx)) } else { d.child(emblem(24.0)) })
            .when(badge > 0, |d| {
                let label = if badge > 9 { "9+".to_owned() } else { badge.to_string() };
                d.child(div().absolute().top(px(-4.0)).right(px(-5.0)).min_w(px(15.0)).h(px(15.0)).px(px(3.5)).rounded_full()
                    .bg(l.good).border(px(1.5)).border_color(l.paper)
                    .flex().items_center().justify_center().text_size(text::TINY).line_height(px(12.0)).font_weight(FontWeight::BOLD).text_color(white())
                    .child(label))
            });
        let foot = div().flex_none().mt(px(4.0)).flex().flex_col().child(div().h(px(1.0)).mx(px(-10.0)).bg(l.ink.opacity(0.06)));
        if self.pages_at_top() { return foot.child(div().pt(px(6.0)).child(self.me_row(face, cx))); }
        let buttons: Vec<AnyElement> = self.ways_here().into_iter().filter(|w| fresh || *w != Way::Threads).map(|way| match way {
            Way::Threads => footer_icon("rail-threads", "list", t!("Todos los hilos"), threads_on, cx.listener(move |room, _, window, cx| stage::open(room, if room.parts.stage.page == Page::Threads { Page::Chat } else { Page::Threads }, window, cx)), cx),
            Way::Inbox => crate::inbox::rail_button(self, cx), Way::Pulls => crate::pulls::rail_button(self, cx), Way::Automations => automations::rail_button(self, cx),
            Way::Agents => footer_icon("rail-agents", "users", t!("Agentes"), crew, cx.listener(move |room, _, window, cx| if crew { stage::open(room, Page::Chat, window, cx) } else { room.show_agents(window, cx) }), cx),
            Way::Music => footer_icon("rail-music", "music", crate::speech::tip::named(t!("Música"), &hotkeys::label(Act::Music)), tunes, cx.listener(move |room, _, window, cx| stage::open(room, if tunes { Page::Chat } else { Page::Music }, window, cx)), cx),
        }).collect();
        foot.child(div().pt(px(7.0)).flex().items_center().gap(px(2.0)).child(div().pl(px(2.0)).child(self.me_menu(face, cx))).child(div().flex_1()).children(buttons))
    }

    pub fn fork_from(&mut self, chat: &str, item: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.desk.fork(chat, item, false) { Ok(id) => { self.body.chimes.play(Chime::Fork); self.show(Some(id), window, cx) } Err(why) => { self.notice = Some(why); cx.notify(); } }
    }
    pub fn pin(&mut self, id: &str, cx: &mut Context<Self>) {
        let on = self.parts.sides.marks.pin(id);
        self.body.chimes.play(if on { Chime::Pin } else { Chime::Unpin });
        self.parts.sides.keep();
        cx.notify();
    }
    pub fn rename_start(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.desk.read(|s| s.chat(id).map(|c| c.title.clone())).unwrap_or_default();
        let Some(field) = self.parts.sides.rename.clone() else { return };
        field.update(cx, |f, cx| { f.set_value(name, window, cx); f.focus(window, cx); });
        (self.parts.sides.renaming, self.parts.sides.heading) = (Some(id.into()), false);
        cx.notify();
    }
    /// Erased, its question stays a moment turning into dust. One that is working cannot be.
    pub fn start_erase(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.entries("").into_iter().find(|e| e.id == id) else { return };
        if matches!(entry.status, Status::Working) || self.parts.sides.gone.iter().any(|g| g.entry.id == id) { return; }
        let s = &mut self.parts.sides;
        let page = s.asking.as_deref() == Some(id);
        (s.asking, s.erasing) = (None, None);
        let dust = s.ready.take().filter(|r| r.0 == id && r.1 != page).map(|r| r.2);
        // Erasing from the list does not leave it, also when it is the open one.
        let browsing = self.parts.stage.browsing;
        if self.erase(id, false, window, cx) {
            self.body.chimes.play(Chime::Erase);
            let tall = if page { sides::ASK_CARD + 4.0 } else { sides::ASK_CARD + 1.0 };
            self.parts.sides.gone.push(sides::Gone { entry, since: Instant::now(), dust, tall, page, fixed: None });
            self.parts.stage.browsing = browsing;
        } else if page { self.parts.sides.asking = Some(id.into()); }
        cx.notify();
    }
    /// A group has no row in the list to turn into dust: it goes at once.
    pub(crate) fn erase_band(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.erase(id, false, window, cx) { self.body.chimes.play(Chime::Erase); }
    }
    /// Work that is nowhere else is not lost in one click: it asks once more.
    fn erase(&mut self, chat: &str, force: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match self.desk.delete(chat, force) {
            Ok(()) => {
                // Its pin and its place are let go when its dust is gone, so that it does not move while it leaves.
                self.risky = None;
                self.risky_archive = false;
                if self.chat.as_deref() == Some(chat) { self.show(None, window, cx); } else { self.changed(window, cx); }
                true
            }
            Err(why) if bruh_core::desk::Desk::risky(&why) => { self.risky = Some(chat.into()); self.risky_archive = false; cx.notify(); false }
            Err(why) => { self.notice = Some(why); cx.notify(); false }
        }
    }
    pub fn archive_chat(&mut self, id: &str, force: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        crate::archive::archive_chat(self, id, force, window, cx)
    }
}
/// What scrolls in the bar, at least so tall, its edges fading where there is more.
pub(crate) fn scrolls(id: &'static str, least: f32, what: Div, window: &mut Window, cx: &mut App) -> AnyElement {
    let scroll = window.use_keyed_state(id, cx, |_, _| ScrollHandle::new()).read(cx).clone();
    let list = div().id(id).flex_1().min_h_0().overflow_y_scroll().track_scroll(&scroll).child(what);
    crate::frost::fade_edges(list, move |_| {
        let at = f32::from(-scroll.offset().y);
        let (top, bottom) = crate::frost::bands(at, f32::from(scroll.max_offset().y) - at);
        (px(top), px(bottom))
    }).flex_1().min_h(px(least)).flex().flex_col().into_any_element()
}
/// The name of a part of the bar, with its button to add and its menu.
pub(crate) fn section_head(words: &'static str, add: AnyElement, more: AnyElement, cx: &App) -> Div {
    // The plus and the dots under the buttons of the top, each in a column as wide as theirs.
    div().h(px(28.0)).mr(px(-OUT)).flex_none().flex().items_center().pl(px(geometry::EDGE))
        .child(div().flex_1().text_size(text::NOTE).text_color(Look::of(cx).soft).font_weight(FontWeight::MEDIUM).child(words)).child(add).child(div().w(px(30.0)).flex().justify_center().child(more))
}
/// Uniform 28×28 Capy-style rounded-square footer icon button shared across all 6 bottom bar destinations.
/// The face of Bruh, in its colours.
pub(crate) fn bruh_face(size: f32) -> Img {
    static KEPT: std::sync::OnceLock<std::sync::Arc<Image>> = std::sync::OnceLock::new();
    img(KEPT.get_or_init(|| std::sync::Arc::new(Image::from_bytes(ImageFormat::Png, FACE.to_vec()))).clone()).size(px(size)).flex_none()
}
pub(crate) fn footer_icon(
    id: impl Into<SharedString>,
    icon_name: &'static str,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let l = Look::of(cx);
    let id: SharedString = id.into();
    let label: SharedString = label.into();
    let tip_id: SharedString = format!("tip-{id}").into();
    let btn = crate::feel::tap(id, move |p, _, _| {
        let bg = if active {
            l.ink.opacity(0.095 + 0.03 * p.light)
        } else {
            l.ink.opacity(if p.held { 0.10 } else { 0.055 * p.light })
        };
        let fg = if active { l.ink } else { l.ink.opacity(0.60 + 0.38 * p.light) };
        div()
            .size(px(28.0 * p.scale))
            .rounded(corner::BUTTON)
            .flex()
            .items_center()
            .justify_center()
            .bg(bg)
            .child(glyph(icon_name, 15.0 * p.scale, fg))
    })
    .size(px(28.0))
    .flex_none()
    .aria_label(label.clone())
    .on_click(on_click);
    crate::speech::tip::tip(tip_id, label).edge(crate::speech::tip::Edge::Center).child(btn).into_any_element()
}
fn empty(words: &'static str, cx: &App) -> Div { div().h(px(geometry::ROW)).px(px(geometry::EDGE)).flex().items_center().text_size(text::NOTE).text_color(Look::of(cx).soft).child(words) }
