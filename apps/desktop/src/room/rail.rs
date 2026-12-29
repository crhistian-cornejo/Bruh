//! The bar at the left of the window, as `Rail.swift` and `ConversationList.swift`: the buttons at the top, the conversations with
//! their project, the done ones resting at the bottom and the rest of Bruh under them.
mod drag;
mod menus;
mod page;
mod rows;
mod spaces;
pub use rows::state_mark_shape;
pub(crate) use rows::Chevron;
pub(crate) use drag::Carried;
use drag::Shelf;

use super::*;
use crate::{hotkeys::{self, Act}, crew::At, sides::marks::{By, Since}, stage::{self, Page}};
use settings::automations::page as automations;
use crate::{feel::{arrive, ease_out, rows as lit}, sides::{self, action, drawer, geometry::{self, OUT}, list::{self, Entry}}};
use gpui_component::{input::Input, Sizable};
use std::{collections::{HashMap, HashSet}, hash::{DefaultHasher, Hash, Hasher}, rc::Rc, time::{Duration, Instant}};

/// How many of each show at first.
const MANY: usize = 12;
/// How many matches of a search are drawn.
const MATCHES: usize = 60;
/// What the emblem goes in so that it starts where the rows do: its button has four of its own.
const EMBLEM_IN: f32 = geometry::EDGE - 4.0;
const EMBLEM: &[u8] = include_bytes!("../../assets/Emblem.png");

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
        div().w(px(geometry::BAR * shown)).h_full().flex_none().relative().overflow_hidden().children(crate::scenery::haze(cx))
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
        // While the music is in, the bar takes its colour.
        let tint = if p > 0.001 { crate::tunes::tint(self, cx) } else { None }.map(|c| div().absolute().inset_0().opacity(p.clamp(0.0, 1.0)).bg(c));
        let me = cx.entity().downgrade();
        let strip = strip.child(canvas(|_, _, _| {}, move |b, _, window, _| window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || !b.contains(&e.position) { return }
            let took = me.update(cx, |room, cx| room.slide(e, window, cx)).unwrap_or(false);
            if took { cx.stop_propagation(); }
        })).absolute().inset_0());
        div().relative().size_full().flex().flex_col().bg(l.ink.opacity(0.028)).border_r_1().border_color(l.ink.opacity(0.08 * (1.0 - 0.6 * p.clamp(0.0, 1.0))))
            .children(tint).child(strip).child(div().relative().flex_none().px(px(10.0)).pb(px(8.0)).child(self.footer(cx))).into_any_element()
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
        let mac = cfg!(target_os = "macos");
        let searching = self.parts.sides.searching;
        let query = if searching { self.parts.sides.search.as_ref().map(|f| f.read(cx).value().to_string()).unwrap_or_default() } else { String::new() };
        let (entries_key, all, cut) = self.cached_entries(&query);
        let (crew, extra) = crate::crew::rail::section(self, window, cx);
        let left = f32::from(window.viewport_size().height) - 300.0 - extra - crate::canvas::extra(self) - crate::archive::RAIL_ROW - if crate::clients::fresh::shows(self) { crate::clients::fresh::ROW } else { 0.0 };
        let least = match all.len() { 0 => 0.0, n => 4.0 + geometry::PART + (geometry::PAIR + 1.0) * n.min(2) as f32 };
        // Lower still nothing more can give way: all that is over the foot scrolls as one, and the foot stays in sight.
        let low = left < least;
        let ash = crate::sides::dust::Ash::default();
        self.parts.sides.ash = ash.clone();
        // A search is one list whatever the order: what answers best is not looked for part by part.
        let halves = !self.parts.sides.marks.flat && query.is_empty();
        let body = match self.parts.sides.marks.by {
            _ if halves => self.halves(entries_key, &all, cx),
            By::State if query.is_empty() => self.parted_list(&all, cx),
            _ => self.newest_list(entries_key, &all, &query, cx),
        };
        if let Some(id) = self.parts.sides.erasing.clone() { let width = self.parts.sides.slim_width.get(); sides::prepare(self, &id, width, true, window, cx); }
        // So that what is seen is as far from one edge of the bar as from the other.
        let top = div().h(px(34.0)).mr(px(-OUT)).flex_none().flex().items_center().justify_end().window_control_area(WindowControlArea::Drag)
            .child(action("rail-search", "search", t!("Buscar"), searching, cx).on_click(cx.listener(|room, _, window, cx| room.seek(!room.parts.sides.searching, window, cx))))
            .child(action("new", "square-pen", if mac { t!("Nueva conversación  ⌘N") } else { t!("Nueva conversación  Ctrl+N") }, false, cx).on_click(cx.listener(|room, _, window, cx| room.show(None, window, cx))))
            .child(action("rail-hide", "panel-left", if mac { t!("Ocultar la barra  ⌘B") } else { t!("Ocultar la barra  Ctrl+B") }, false, cx).on_click(cx.listener(|room, _, _, cx| sides::toggle_rail(room, cx))));
        let boards = self.parts.sides.marks.flat.then(|| crate::canvas::section(self, cx));
        // The halves carry their own names, which go up with them.
        let header = (!halves).then(|| self.header(cx).into_any_element());
        let search = searching.then(|| self.search_field(cx));
        let chats = div().relative().flex().flex_col().pt(px(2.0)).child(body).when(cut > 0, |d| d.child(div().px(px(geometry::EDGE)).py(px(6.0)).text_size(text::SMALL).text_color(l.faint).child(tf!("Y {cut} más. Escribe algo más para afinar.", cut = cut)))).child(crate::sides::dust::layer(&ash));
        let middle = if low {
            vec![scrolls("bar", 0.0, div().flex().flex_col().child(crew).children(boards).children(header).children(search).child(chats), window, cx)]
        } else {
            let mut all = vec![crew];
            all.extend(boards);
            all.extend(header);
            all.extend(search);
            all.push(scrolls("chats", least, chats, window, cx));
            all
        };
        let archived = crate::archive::rail_row(self, cx);
        div().size_full().flex().flex_col().px(px(10.0)).pt(px(geometry::TOP))
            .child(top)
            .children(middle)
            .child(div().flex_none().pt(px(4.0)).child(archived))
            .children(crate::clients::fresh::line(self, cx))
            .into_any_element()
    }
    fn entries_key(&self, query: &str) -> u64 {
        let s = &self.parts.sides;
        let mut h = DefaultHasher::new();
        self.desk.turn().hash(&mut h);
        query.hash(&mut h);
        s.marks.pins.hash(&mut h);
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
        let pins: HashSet<&str> = s.marks.pins.iter().map(String::as_str).collect();
        let mut found = self.found.borrow_mut();
        let mut all: Vec<Entry> = self.desk.read(|state| state.talks().filter(|c| found.finds(query, c)).map(|c| {
            let status = s.fake.get(&c.id).cloned().unwrap_or_else(|| state.status_of(c));
            let pinned = pins.contains(c.id.as_str());
            // Who answered last, with the model it gave; with no answer yet, the one chosen.
            let (client, model) = c.items.iter().rev().find_map(|i| i.client.map(|k| (k, i.model.clone()))).unwrap_or_else(|| (c.engine.client, c.engine.model.clone()));
            Entry {
                id: c.id.clone(), // «Conversación» is also what a chat with no words of its own is kept as.
                title: if c.title.is_empty() || c.title == "Conversación" { t!("Conversación").into() } else { c.title.clone() }, project: c.project.clone(),
                client: Some(client), model, updated: c.updated, apart: c.copy.is_some(), alone: c.automation.is_some(),
                pinned, done: None, status, of: c.born.as_ref().and(c.parent.clone()), under: false,
            }
        }).collect());
        all.extend(s.gone.iter().map(|g| g.entry.clone()));
        all
    }

    fn header(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let add = action("rail-add", "square-pen", crate::speech::tip::named(t!("Nueva conversación"), &hotkeys::label(Act::New)), false, cx).on_click(cx.listener(|room, _, window, cx| room.show(None, window, cx)));
        section_head(t!("Hilos"), add.into_any_element(), self.header_menu(cx), cx).mt(px(geometry::APART))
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
        let l = Look::of(cx);
        let Some(field) = self.parts.sides.search.clone() else { return div().into_any_element() };
        let written = !field.read(cx).value().is_empty();
        let what = div().h(px(28.0)).mt(px(6.0)).mb(px(6.0)).flex_none().flex().items_center().gap(px(7.0)).px(px(9.0)).rounded_full().bg(l.ink.opacity(0.06))
            .child(glyph("search", 14.0, l.soft)).child(div().flex_1().min_w_0().text_size(text::BODY).child(Input::new(&field).appearance(false).xsmall()))
            .when(written, |d| d.child(crate::feel::stir("unsearch", div().id("unsearch").cursor_pointer().child(glyph("circle-x", 16.0, l.soft)).on_click(cx.listener(|room, _, window, cx| { if let Some(f) = &room.parts.sides.search { f.update(cx, |f, cx| f.set_value("", window, cx)); } cx.notify(); })))));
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
    fn pinned_part(&mut self, held: &[Entry], query: &str, light: &Entity<crate::feel::RowLight>, cx: &mut Context<Self>) -> Option<AnyElement> {
        if held.is_empty() { self.parts.sides.tuck(list::PINS_TUCK, false, false); return None; }
        let shut = self.parts.sides.marks.pins_folded && query.is_empty();
        // Folded with something at work, each row closes by itself and those at work stay, going up as the others leave.
        let tucked = self.parts.sides.tuck(list::PINS_TUCK, shut, held.iter().any(|e| list::stays_visible(&e.status)));
        let line = self.section("pins", t!("Ancladas"), held.len(), Some(shut), cx);
        let inside: Vec<AnyElement> = held.iter().map(|e| {
            let row = self.chat_row(e, true, light, cx);
            drawer(SharedString::from(format!("pin-keep-{}", e.id)), !tucked || list::stays_visible(&e.status), move || row).into_any_element()
        }).collect();
        Some(div().flex().flex_col().pb(px(6.0)).child(line).child(drawer("pins-drawer", !shut || tucked, move || div().flex().flex_col().children(inside).into_any_element())).into_any_element())
    }
    /// One list cut in parts that fold, by how each one is.
    fn parted_list(&mut self, all: &[Entry], cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        if !cx.has_active_drag() { self.parts.sides.target = None; }
        let held = list::pinned(all, &self.parts.sides.marks.pins);
        let parts = self.states(all);
        if parts.is_empty() && held.is_empty() { return empty(if all.is_empty() { t!("Aún no hay conversaciones") } else { t!("Nada en este tiempo") }, cx).into_any_element(); }
        let light = self.parts.sides.light("recent", cx);
        let mut out = lit(&light, l.ink.opacity(0.06)).children(self.pinned_part(&held, "", &light, cx));
        for (key, rows) in parts {
            let shut = self.parts.sides.marks.folded.contains(key);
            let line = self.section(key, list::part_name(key), rows.len(), Some(shut), cx);
            let body = self.cut_rows(key, &rows, !shut, true, &light, cx);
            out = out.child(div().flex().flex_col().pb(px(6.0)).child(line).child(body));
        }
        out.into_any_element()
    }
    /// The newest first, the pinned ones apart over them.
    fn newest_list(&mut self, entries_key: u64, all: &[Entry], query: &str, cx: &mut Context<Self>) -> AnyElement {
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
        let mut out = lit(&light, l.ink.opacity(0.06)).children(self.pinned_part(&held, query, &light, cx));
        if !newest.is_empty() && !held.is_empty() { out = out.child(self.section("active", t!("Activas"), newest.len(), None, cx)); }
        if newest.is_empty() && held.is_empty() && boards.is_empty() { out = out.child(empty(if !query.is_empty() { t!("Sin coincidencias") } else if all.is_empty() { t!("Aún no hay conversaciones") } else { t!("Nada en este tiempo") }, cx)); }
        let mut boards = boards.into_iter().peekable();
        for e in first {
            // The ones that wait for an answer stay first; the rest go by date.
            while e.status != bruh_core::desk::Status::Waiting && boards.peek().is_some_and(|b| b.updated > e.updated) { let card = boards.next().unwrap(); out = out.child(crate::canvas::board_row(self, &card, true, &light, cx)); }
            out = out.child(self.chat_row(e, true, &light, cx));
        }
        for card in boards { out = out.child(crate::canvas::board_row(self, &card, true, &light, cx)); }
        if !rest.is_empty() {
            let hidden = rest.len();
            let seen = self.unfolding("recent", open);
            let rest: Vec<AnyElement> = rest.into_iter().take(if seen { hidden } else { 0 }).map(|e| self.chat_row(e, true, &light, cx)).collect();
            out = out.child(drawer("recent-more", open, move || crate::frost::well("recent-well", px(258.0), rest).into_any_element())).child(self.more_line("recent", hidden, &light, cx));
        }
        out.into_any_element()
    }
    /// Under their projects, what each has hanging from it.
    fn project_list(&mut self, entries_key: u64, all: &[Entry], cx: &mut Context<Self>) -> AnyElement {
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
        let mut out = div().flex().flex_col();
        for idx in order {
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
            let mut block = div().id(SharedString::from(spot)).relative().flex().flex_col().flex_none()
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
                let row = self.chat_row(e, false, &light, cx);
                drawer(SharedString::from(format!("keep-{}", e.id)), !tucked || list::stays_visible(&e.status), move || row).into_any_element()
            }).collect();
            let wide = self.parts.sides.wide.contains(&key);
            let seen = more && self.unfolding(&key, wide && !folded);
            // One at work that «Ver más» hides comes out from there while it is folded: it is never in both places.
            let out_of_more = |e: &Entry| tucked && list::stays_visible(&e.status);
            let mut late: Vec<AnyElement> = vec![];
            for &e in &hidden {
                let on = out_of_more(e);
                if !self.unfolding(&format!("late-{}", e.id), on) || (!on && seen) { continue; }
                let row = self.chat_row(e, false, &light, cx);
                late.push(drawer(SharedString::from(format!("late-{}", e.id)), on, move || row).into_any_element());
            }
            let rest: Vec<AnyElement> = if seen { hidden.iter().copied().filter(|e| !out_of_more(e)).map(|e| self.chat_row(e, false, &light, cx)).collect() } else { vec![] };
            let line = more.then(|| self.more_line(&key, hidden.len(), &light, cx));
            let (ink, inner, below) = (l.ink, key.clone(), key.clone());
            block = block.child(drawer(SharedString::from(format!("drawer-{key}")), !folded || tucked, move || {
                lit(&light, ink.opacity(0.06)).pl(px(geometry::ICON + geometry::EDGE))
                    .child(div().absolute().left(px(geometry::EDGE + geometry::ICON / 2.0 - 0.5)).top(px(3.0)).bottom(px(3.0)).w(px(1.0)).bg(ink.opacity(0.10)))
                    .when(!shelf.is_empty(), |d| d.child(drawer(SharedString::from(format!("shelf-{inner}")), !tucked, move || div().flex().flex_col().children(shelf).into_any_element())))
                    .children(first)
                    .when(more, |d| d.child(drawer(SharedString::from(format!("wide-{inner}")), wide && !tucked, move || crate::frost::well(format!("wide-rows-{inner}"), px(258.0), rest).into_any_element())))
                    .children(late)
                    .children(line.map(|line| drawer(SharedString::from(format!("line-{below}")), !tucked, move || line))).into_any_element()
            }));
            out = out.child(block);
        }
        out.into_any_element()
    }

    /// Whose Bruh this is, and the places that are not conversations.
    fn footer(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let l = Look::of(cx);
        static KEPT: std::sync::OnceLock<std::sync::Arc<Image>> = std::sync::OnceLock::new();
        // The page that is open keeps its light, and another click goes back to the chat.
        let page = self.parts.stage.page;
        let (crew, tunes) = (page == Page::Agents && self.parts.crew.at == At::List, page == Page::Music);
        let badge = crate::archive::auto_badge(self);
        let emblem = KEPT.get_or_init(|| std::sync::Arc::new(Image::from_bytes(ImageFormat::Png, EMBLEM.to_vec()))).clone();
        let face = div().relative().size(px(24.0)).flex_none()
            .child(img(emblem).size(px(24.0)).min_w(px(24.0)).flex_none())
            .when(badge > 0, |d| {
                let label = if badge > 9 { "9+".to_owned() } else { badge.to_string() };
                d.child(div().absolute().top(px(-4.0)).right(px(-5.0)).min_w(px(15.0)).h(px(15.0)).px(px(3.5)).rounded_full()
                    .bg(l.good).border(px(1.5)).border_color(l.paper)
                    .flex().items_center().justify_center().text_size(text::TINY).line_height(px(12.0)).font_weight(FontWeight::BOLD).text_color(white())
                    .child(label))
            });
        let (inbox, pulls, automations) = (crate::inbox::rail_button(self, cx), crate::pulls::rail_button(self, cx), automations::rail_button(self, cx));
        div().flex_none().mt(px(6.0)).flex().flex_col()
            .child(div().h(px(1.0)).mx(px(-10.0)).bg(l.ink.opacity(0.07)))
            .child(div().pt(px(6.0)).mr(px(-OUT)).flex().items_center().gap(px(2.0))
                .child(div().pl(px(EMBLEM_IN)).child(self.me_menu(face, cx)))
                .child(div().flex_1())
                .child(inbox).child(pulls).child(automations)
                .child(action("rail-agents", "users", t!("Agentes"), crew, cx).on_click(cx.listener(move |room, _, window, cx| if crew { stage::open(room, Page::Chat, window, cx) } else { room.show_agents(window, cx) })))
                .child(action("rail-music", "music", crate::speech::tip::named(t!("Música"), &hotkeys::label(Act::Music)), tunes, cx).on_click(cx.listener(move |room, _, window, cx| stage::open(room, if tunes { Page::Chat } else { Page::Music }, window, cx))))
                .child(action("settings", "settings", crate::speech::tip::named(t!("Ajustes"), &hotkeys::label(Act::Settings)), false, cx).on_click(cx.listener(|room, _, window, cx| room.configure(None, window, cx)))))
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
            let tall = if page { sides::TALL_CARD + 4.0 } else { sides::SLIM_CARD + 1.0 };
            self.parts.sides.gone.push(sides::Gone { entry, since: Instant::now(), dust, tall, page, fixed: None });
            self.parts.stage.browsing = browsing;
        } else if page { self.parts.sides.asking = Some(id.into()); }
        cx.notify();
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
fn scrolls(id: &'static str, least: f32, what: Div, window: &mut Window, cx: &mut App) -> AnyElement {
    let scroll = window.use_keyed_state(id, cx, |_, _| ScrollHandle::new()).read(cx).clone();
    let list = div().id(id).flex_1().min_h_0().overflow_y_scroll().track_scroll(&scroll).child(what);
    crate::frost::fade_edges(list, move |_| {
        let at = f32::from(-scroll.offset().y);
        let (top, bottom) = crate::frost::bands(at, f32::from(scroll.max_offset().y) - at);
        (px(top), px(bottom))
    }).flex_1().min_h(px(least)).flex().flex_col().into_any_element()
}
/// The name of a part of the bar, with its button to add and its menu.
fn section_head(words: &'static str, add: AnyElement, more: AnyElement, cx: &App) -> Div {
    // The plus and the dots under the buttons of the top, each in a column as wide as theirs.
    div().h(px(28.0)).mr(px(-OUT)).flex_none().flex().items_center().pl(px(geometry::EDGE))
        .child(div().flex_1().text_size(text::NOTE).text_color(Look::of(cx).soft).font_weight(FontWeight::MEDIUM).child(words)).child(add).child(div().w(px(30.0)).flex().justify_center().child(more))
}
fn empty(words: &'static str, cx: &App) -> Div { div().h(px(geometry::ROW)).px(px(geometry::EDGE)).flex().items_center().text_size(text::NOTE).text_color(Look::of(cx).soft).child(words) }
