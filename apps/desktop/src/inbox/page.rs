//! The page: the header, the three tabs and the sources, the list and, beside it or over it, what is being read.
use super::{compose, detail, motion::Motion, rows::{self, HEADING, ROW}, *};
use crate::{feel::{Moving, RowLight, glide, rows as lit_rows}, landscape::{Band, Calm}, sides::{self, geometry::CORNER}, speech::tip::{Edge, tip}};
use bruh_core::inbox::{Line, lines, sweep::{Cause, cause_of}};
use std::{cell::Cell, rc::Rc};

pub const PAD: f32 = 14.0;
/// Where the line of the head starts: in the big window, in the middle of the height every head has.
fn top(roomy: bool) -> f32 { if roomy { crate::sides::geometry::ROUND } else { PAD } }
/// From this width the list and what is read stand side by side.
pub const WIDE: f32 = 720.0;
/// The widest the list gets alone, as the column of the chat.
const COLUMN: f32 = 660.0;
/// What the list takes of the width beside what is read.
fn column(width: f32) -> f32 { (width * 0.42).clamp(300.0, 400.0) }

/// What the page keeps from one frame to the next.
#[derive(Default)]
pub struct Kept {
    pub scroll: ScrollHandle, pub cards: ScrollHandle,
    pub width: Rc<Cell<f32>>,
    pub pictures: paint::Pictures,
    light: Option<Entity<RowLight>>,
    /// The lines the light was made for.
    lit: Vec<String>,
    /// When the list came in, and since when there is nothing in it.
    pub entered: Option<Motion>, pub empty: Option<Motion>,
    /// Just come to it or to another tab: with room for both, the first thing opens by itself.
    pub fresh: bool,
    /// Where the white of the tabs is.
    seg: Option<Moving>,
    /// Half of the width of the sources, when the list shows them: the land behind the head is calmer there.
    sources: Option<f32>,
}
impl Kept {
    pub fn wide(&self) -> bool { self.width.get() >= WIDE }
}

pub fn choose(room: &mut Room, open: bool, cx: &mut Context<Room>) {
    let still = cx.reduce_motion();
    let s = &mut room.parts.inbox;
    let (now, from) = (s.clock.now(), s.choosing.as_ref().map_or(0.0, |m| m.value(&s.clock)));
    s.choosing = Some(Motion::new(now, from, if open { 1.0 } else { 0.0 }, if still { 0.0 } else if open { 200.0 } else { 130.0 }));
    if open { room.desk.connections.refresh(false); }
    cx.notify();
}

/// Anything on its way.
fn moving(s: &State) -> bool {
    let c = &s.clock;
    let one = |m: &Option<Motion>| m.as_ref().is_some_and(|m| m.moving(c));
    !s.moves.is_empty() || s.folds.values().any(|m| m.moving(c) || (m.goal() > 0.0 && m.elapsed(c) < 700.0))
        || s.wa.moving(c) || s.sweep.as_ref().is_some_and(|w| w.moving(c)) || one(&s.choosing) || one(&s.view.empty) || s.view.entered.as_ref().is_some_and(|m| m.elapsed(c) < 600.0)
        || s.toast.as_ref().is_some_and(|t| t.shown.moving(c)) || s.ask.as_ref().is_some_and(|a| a.open.moving(c)) || s.detail.as_ref().is_some_and(|d| d.turn.moving(c))
}

pub fn render(room: &mut Room, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    #[cfg(feature = "puppet")]
    super::demo::DRAWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let l = Look::of(cx);
    let items = super::all(room);
    let clock = room.parts.inbox.clock;
    room.parts.inbox.moves.retain(|_, m| !m.done(&clock));
    // With nothing left in what was being read, the next one takes its place.
    detail::prune(room, &items);
    super::heed::answer(room, &items, window, cx);
    let s = &mut room.parts.inbox;
    if s.toast.as_ref().is_some_and(|t| t.shown.goal() == 0.0 && !t.shown.moving(&clock)) { s.toast = None; }
    if s.choosing.as_ref().is_some_and(|m| m.goal() == 0.0 && !m.moving(&clock)) { s.choosing = None; }
    let kept = s.view.width.clone();
    let known = kept.get() > 0.0;
    let width = if known { kept.get() } else { 700.0 };
    let wide = width >= WIDE;
    // What opened by itself gives the page back to the list once there is no room beside it; what was begun stays.
    if known && !wide && s.ask.is_none() && s.detail.as_ref().is_some_and(|d| d.auto && d.drafts.values().all(|f| f.0.read(cx).value().trim().is_empty())) {
        (s.detail, s.view.fresh) = (None, true);
    }
    // Asked until something opens: what is read from this computer comes a moment after the page.
    if known && wide && s.view.fresh {
        if s.detail.is_none() { detail::first(room, window, cx); }
        if room.parts.inbox.detail.is_some() { room.parts.inbox.view.fresh = false; }
    }

    // What is in the tab, of the source chosen.
    let time = now();
    let s = &mut room.parts.inbox;
    let shown: Vec<Item> = items.iter().filter(|i| shows(s, i, time) && s.only.is_none_or(|o| i.source == o) && super::listed(s, i, time)).cloned().collect();
    let mut keep: BTreeSet<Kind> = s.open.clone();
    keep.extend(shown.iter().filter(|i| s.moves.contains_key(&i.id)).filter_map(|i| i.group));
    let all = lines(&shown, &keep, s.only, urgent(s.tab, time));
    let now_ = s.clock.now();
    if !all.is_empty() { s.view.empty = None; } else if s.view.empty.is_none() { s.view.empty = Some(Motion::new(now_, 0.0, 1.0, if cx.reduce_motion() { 0.0 } else { 360.0 })); }

    let reading = s.detail.is_some();
    let split = wide && (reading || !all.is_empty());
    let waits = (!all.is_empty() || room.parts.inbox.tab != Tab::Needs).then(|| waits(room, &items, time)).flatten();
    let head = head(room, roomy, wide, split.then(|| column(width)), waits, cx);
    let body = if split {
        let w = column(width);
        let list = list(room, &items, &shown, &all, w, true, window, cx);
        let pane = detail::render(room, &items, width - w - 10.0, true, window, cx);
        div().flex_1().min_h_0().w_full().flex()
            .child(div().w(px(w)).flex_none().h_full().flex().flex_col().child(list))
            .child(div().flex_1().min_w_0().h_full().flex().flex_col().pr(px(10.0)).pb(px(10.0)).child(pane))
    } else {
        let inside = if reading { detail::render(room, &items, width, false, window, cx) } else { list(room, &items, &shown, &all, width.min(COLUMN), false, window, cx) };
        div().flex_1().min_h_0().w_full().flex().justify_center().child(div().w_full().max_w(px(COLUMN)).h_full().flex().flex_col().child(inside))
    };
    // Over a place or a picture of the user's it would only be noise.
    let land = (known && !crate::scenery::pictured(cx)).then(|| {
        let reading = reading && !split;
        let spec = band(room, roomy, width, split.then(|| column(width)), reading, window, cx);
        paint::band(&mut room.parts.inbox.view.pictures, spec, window, cx)
    }).flatten();
    let toast = compose::toast(room, split.then(|| column(width)), &l, cx);
    let sources = room.parts.inbox.choosing.is_some().then(|| sources(room, roomy, cx));
    let sheet = super::sweep::sheet(room, width, &l, cx);
    let card = super::wa::card(room, &l, cx);
    let s = &room.parts.inbox;
    if moving(s) && !s.clock.held() { window.request_animation_frame(); }
    let focus = s.focus.clone();
    div().id("bandeja").size_full().relative().flex().flex_col().pt(px(top(roomy))).key_context(t!("Bandeja")).text_color(l.ink)
        .when_some(focus, |d, f| d.track_focus(&f))
        .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| {
            // Only with the keyboard on the page itself: in a field these keys are the field's.
            if !room.parts.inbox.focus.as_ref().is_some_and(|f| f.is_focused(window)) { return; }
            // Under a card nothing of the page moves.
            if room.parts.inbox.sweep.is_some() || room.parts.inbox.wa.stage.is_some() { return; }
            let keys = &e.keystroke;
            match keys.key.as_str() {
                "z" if keys.modifiers.secondary(cx) => super::undo(room, cx),
                "up" if !keys.modifiers.modified() => detail::step(room, -1, window, cx),
                "down" if !keys.modifiers.modified() => detail::step(room, 1, window, cx),
                "l" if !keys.modifiers.modified() => super::sweep::open_all(room, cx),
                "e" if !keys.modifiers.modified() => { let ids = acting(room); super::deed(room, &ids, Deed::Done, cx) }
                "v" if !keys.modifiers.modified() => { let ids = acting(room); super::deed(room, &ids, Deed::Later, cx) }
                _ => return,
            }
            cx.stop_propagation();
        }))
        .child(canvas(move |b, window, _| { let w = f32::from(b.size.width); if (kept.get() - w).abs() > 0.5 { kept.set(w); window.request_animation_frame(); } }, |_, _, _, _| {}).absolute().inset_0())
        .children(land).child(head).child(body).children(toast).children(sources).children(sheet).children(card)
        .into_any_element()
}

/// What is urgent goes first only among what is asked of the user: what they put away is by its date.
pub fn urgent(tab: Tab, time: f64) -> f64 { if tab == Tab::Needs { time } else { f64::INFINITY } }

/// What a key acts on: what is chosen or, with nothing chosen, what is being read. Only of «Entrada», where there is a way to put it away.
fn acting(room: &Room) -> Vec<String> {
    let (s, time) = (&room.parts.inbox, now());
    if s.tab != Tab::Needs { return vec![]; }
    let ids: Vec<String> = if s.checked.is_empty() { s.detail.as_ref().map(|d| d.ids.clone()).unwrap_or_default() } else { s.checked.iter().cloned().collect() };
    super::all(room).iter().filter(|i| ids.contains(&i.id) && !i.running && !s.sent.contains(&i.id) && s.marks.tab(i, time) == Tab::Needs).map(|i| i.id.clone()).collect()
}

/// The strip of land behind the head: how big, where the words stand on it and what it must leave alone.
fn band(room: &Room, roomy: bool, width: f32, over: Option<f32>, reading: bool, window: &mut Window, cx: &mut Context<Room>) -> Band {
    let l = Look::of(cx);
    let (left, right) = crate::crew::margins(room, roomy);
    let ink = Rgba::from(l.ink);
    // In steps, so that a window being resized does not ask for a picture at every point.
    let step = |v: f32| (v / 8.0).round() as i32 * 8;
    let chips = if reading { None } else { room.parts.inbox.view.sources };
    let (wide, list) = (step(width), over.unwrap_or(width.min(COLUMN)));
    let middle = step(over.unwrap_or(width) / 2.0);
    let from = top(roomy);
    let tall = from + if reading { 40.0 } else if chips.is_some() { 124.0 } else { 90.0 };
    let tabs = each_tab(list) * 1.5 + 4.0;
    let head = (from + 15.0) as i32;
    let (back, tools) = (step(left) + PAD as i32, wide - step(right.min(CORNER)) - PAD as i32);
    let alone = sides::trail::alone(room);
    let mut calm = vec![
        // The name is at the left in the frame, and in the middle with the way back at the left in the rest.
        if alone { Calm { x: back + 32, y: head, half: 46, tall: 13, bare: true } } else { Calm { x: middle, y: head, half: 46, tall: 13, bare: false } },
        Calm { x: back + 15, y: head, half: 14, tall: 12, bare: false },
        Calm { x: tools - 34, y: head, half: 34, tall: 11, bare: false },
    ];
    if !reading {
        calm.push(Calm { x: middle, y: (from + 50.0) as i32, half: tabs as i32, tall: 12, bare: false });
        if let Some(half) = chips { calm.push(Calm { x: middle - tabs as i32 + half as i32, y: (from + 87.0) as i32, half: half as i32, tall: 12, bare: false }); }
    }
    // With the bar closed the buttons of the window are over the page: nothing under them.
    if left > 0.0 { calm.push(Calm { x: step(left) / 2, y: head, half: step(left) / 2, tall: 14, bare: true }); }
    // Between the name and the tools, nearer to these; where there is no room, the sky stays empty.
    let room_for = (tools - 90, middle + 76);
    let orb = (room_for.0 >= room_for.1).then(|| if over.is_some() { (tools - 170).max(room_for.1) } else { ((middle + 190).min(room_for.0)).max(room_for.1) });
    Band {
        theme: crate::scenery::landscape(cx), ink: [ink.r, ink.g, ink.b].map(|v| (v * 255.0).round() as u8), dark: l.ink.l > 0.5,
        scale: window.scale_factor().round().clamp(1.0, 3.0) as usize,
        wide, tall: tall as i32, middle, half: step(list / 2.0), low: over.map(|w| (step(w), (from + 30.0) as i32)), orb, calm,
        round: if roomy { 0 } else { crate::stage::geometry::corner().round() as i32 },
    }
}

/// What waits for an answer, under the name. The tabs count what there is; this, what cannot wait.
fn waits(room: &Room, items: &[Item], time: f64) -> Option<SharedString> {
    let s = &room.parts.inbox;
    let mine = || items.iter().filter(|i| !i.past && counted(s, i, Tab::Needs, time));
    // With something still to be read or that could not be, nobody can say all is done.
    let sure = !s.reading.values().any(|r| !matches!(r, Reading::Never | Reading::Read)) && (!s.marks.on.is_empty() || s.fake);
    // The notice of a machine is urgent, but nobody waits behind it.
    match mine().filter(|i| i.waits()).count() {
        0 => (sure && mine().next().is_none()).then(|| t!("Todo al día.").into()),
        // The bar at the side says how many; here, only while it is away.
        _ if room.parts.sides.rail.value() > 0.5 => None,
        1 => Some(t!("1 espera respuesta").into()),
        n => Some(tf!("{n} esperan respuesta", n = n).into()),
    }
}

/// The header: the way back, the name over the list and what acts on the whole page.
fn head(room: &mut Room, roomy: bool, wide: bool, over: Option<f32>, waits: Option<SharedString>, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let (left, right) = crate::crew::margins(room, roomy);
    // Over the list, the way back goes to it; from the list, to the chat.
    let up = !wide && room.parts.inbox.detail.is_some();
    let says = if up { t!("Volver a la bandeja") } else { t!("Volver al chat") };
    let back = tip("tip bandeja-back", says).edge(Edge::Leading).below()
        .child(sides::back("bandeja-back", says, cx).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |room, _, window, cx| if up { detail::close(room, window, cx) } else { stage::open(room, Page::Chat, window, cx) })));
    let mut tools = vec![];
    let s = &room.parts.inbox;
    if s.reading.iter().any(|(k, r)| k.remote() && *r == Reading::Loading) && s.found.keys().any(|k| k.remote()) {
        tools.push(bruh_ui::components::Spinner::new(l.soft).into_any_element());
    }
    if !s.marks.on.is_empty() || s.fake { tools.push(tool("bandeja-refresh", "rotate-cw", t!("Actualizar"), cx, |room, _, cx| super::refresh(room, cx))); }
    tools.push(tool("bandeja-sources", "sliders-horizontal", t!("Orígenes"), cx, |room, _, cx| { let open = room.parts.inbox.choosing.as_ref().is_none_or(|m| m.goal() == 0.0); choose(room, open, cx) }));
    let line = div().id("bandeja-head").h(px(30.0)).flex_none().w_full().relative().flex().items_center().gap(px(8.0)).pl(px(PAD + left)).pr(px(PAD + right.min(CORNER)));
    let line = if roomy { line.window_control_area(WindowControlArea::Drag).on_mouse_down(MouseButton::Left, |e, window, _| if e.click_count == 2 { window.titlebar_double_click() } else { window.start_window_move() }) } else { line };
    let waits = waits.filter(|_| !up).map(|words| div().text_size(text::SMALL).line_height(px(13.0)).text_color(l.soft).whitespace_nowrap().child(words));
    // With no way back at its left, the name goes where that of every page is.
    if sides::trail::alone(room) {
        return line.child(div().flex_none().text_size(text::LEAD).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Bandeja"))).children(waits).child(div().flex_1()).children(tools).into_any_element();
    }
    line.child(div().absolute().top_0().bottom_0().left_0().map(|d| match over { Some(w) => d.w(px(w)), None => d.right_0() }).flex().flex_col().items_center().justify_center()
            .child(div().text_size(text::BODY).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Bandeja"))).children(waits))
        .child(back).child(div().flex_1()).children(tools).into_any_element()
}
fn tool(id: &'static str, icon: &str, says: &'static str, cx: &mut Context<Room>, run: impl Fn(&mut Room, &mut Window, &mut Context<Room>) + 'static) -> AnyElement {
    tip(SharedString::from(format!("tip {id}")), says).edge(Edge::Trailing).below()
        .child(sides::bare(id, icon, says, false, cx).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(cx.listener(move |room, _, window, cx| run(room, window, cx)))).into_any_element()
}

/// In which tab each thing shows now: the one it is in, and for what is leaving, the one it was in.
pub fn shows(s: &State, item: &Item, time: f64) -> bool {
    s.marks.tab(item, time) == s.tab || s.moves.get(&item.id).is_some_and(|m| m.leaving() && m.from == s.tab)
}
/// Still counted in a tab.
fn counted(s: &State, item: &Item, tab: Tab, time: f64) -> bool {
    match s.moves.get(&item.id).filter(|m| m.leaving()) {
        Some(m) if m.still_there(&s.clock) => m.from == tab,
        _ => s.marks.tab(item, time) == tab,
    }
}

/// The tabs, the sources and the lines, and under them what acts on the chosen when there is nothing beside to do it.
#[allow(clippy::too_many_arguments)]
fn list(room: &mut Room, items: &[Item], shown: &[Item], all: &[Line], width: f32, split: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let tabs = tabs(room, items, width, &l, window, cx);
    let sources = chips(room, items, width, &l, cx);
    let shown_sources = sources.as_ref().map(|s| s.1);
    let notices = notices(room, &l, cx);
    let clean = clean(room, shown, &l, cx);
    room.parts.inbox.view.sources = shown_sources;
    let sources = sources.map(|s| s.0);
    let s = &mut room.parts.inbox;
    // A line that goes from under the pointer (another tab, a deed) says nothing as it leaves: its light would stay over nothing.
    let lines: Vec<String> = all.iter().flat_map(|line| match line {
        Line::One(i) => vec![format!("bandeja-fila-{}", shown[*i].id)],
        Line::Group(kind, members) => std::iter::once(format!("bandeja-grupo-{}", kind.key()))
            .chain(members.iter().filter(|_| kind.opened(&s.open)).map(|i| format!("bandeja-fila-{}", shown[*i].id))).collect(),
    }).collect();
    if s.view.lit != lines {
        let held = s.view.light.as_ref().is_some_and(|light| { let light = light.read(cx); lines.iter().any(|key| light.on(key)) });
        if !held { s.view.light = None; }
        s.view.lit = lines;
    }
    let light = s.view.light.get_or_insert_with(|| cx.new(|_| RowLight::new(9.0))).clone();
    let content = if all.is_empty() {
        empty(room, &l, window, cx)
    } else {
        let lines = drawn(room, shown, all, &light, &l, cx);
        let scroll = room.parts.inbox.view.scroll.clone();
        crate::frost::fade_edges(div().id("bandeja-list").flex_1().min_h_0().w_full().overflow_y_scroll().track_scroll(&scroll)
            .child(lit_rows(&light, l.ink.opacity(0.05)).w_full().flex_none().px(px(if split { 8.0 } else { PAD - 4.0 })).pt(px(2.0)).pb(px(16.0)).children(lines)),
            move |_| { let at = f32::from(-scroll.offset().y); (px(if at > 2.0 { 16.0 } else { 0.0 }), px(if f32::from(scroll.max_offset().y) - at > 2.0 { 22.0 } else { 0.0 })) })
            .flex_1().min_h_0().flex().flex_col().into_any_element()
    };
    let s = &room.parts.inbox;
    // Narrow, the chosen are acted on from the foot of the list.
    let chosen: Vec<String> = if split { vec![] } else { s.checked.iter().cloned().collect() };
    let asking = if split { None } else { compose::asking(room, &l, window, cx) };
    let bar = (!chosen.is_empty() && asking.is_none()).then(|| {
        let n = chosen.len();
        let tab = room.parts.inbox.tab;
        let read = chosen.clone();
        let more = super::sweep::more(room, &items.iter().filter(|i| chosen.contains(&i.id)).collect::<Vec<_>>());
        compose::capsule(&l).gap(px(4.0)).pl(px(10.0))
            .child(div().text_size(text::NOTE).font_weight(FontWeight::MEDIUM).child(if n == 1 { t!("1 elegido").to_owned() } else { tf!("{n} elegidos", n = n) }))
            .child(compose::act("bandeja-leer-elegidos".into(), "layers", t!("Leer juntos"), &l, cx.listener(move |room, _, window, cx| detail::open(room, None, read.clone(), window, cx))))
            .child(compose::deeds("elegidos", &chosen, tab, more, &l, cx).bg(transparent_black()).border_color(transparent_black()).p_0())
            .child(compose::act("bandeja-soltar".into(), "x", t!("Quitar la selección"), &l, cx.listener(|room, _, _, cx| { room.parts.inbox.checked.clear(); cx.notify(); })))
    });
    div().size_full().flex().flex_col().pt(px(4.0))
        .child(tabs).children(sources).children(notices).children(clean).child(content)
        .children(bar.map(|b| div().flex_none().flex().justify_center().pb(px(12.0)).child(b)))
        .children(asking.map(|a| div().flex_none().px(px(PAD)).pb(px(PAD)).child(a)))
        .into_any_element()
}

/// «Limpiar»: how much could go and of what, over the list. Nothing goes from here: it opens what it would do.
fn clean(room: &Room, shown: &[Item], l: &Look, cx: &mut Context<Room>) -> Option<AnyElement> {
    let s = &room.parts.inbox;
    if s.tab != Tab::Needs { return None; }
    let time = now();
    let causes: Vec<Cause> = shown.iter().filter_map(|i| cause_of(i, &s.marks, time)).collect();
    if causes.is_empty() { return None; }
    let names = Cause::ALL.into_iter().filter(|c| causes.contains(c)).map(|c| c.kind().name()).collect::<Vec<_>>().join(", ");
    let line = crate::feel::stir("bandeja-limpiar", div().id("bandeja-limpiar").w_full().h(px(34.0)).flex().items_center().gap(px(8.0)).px(px(10.0)).rounded(corner::PANEL).bg(l.ink.opacity(0.045)).hover(|d| d.bg(l.ink.opacity(0.075))).cursor_pointer()
        .text_size(text::NOTE).line_height(px(16.0)).aria_label(t!("Limpiar"))
        .child(div().flex_none().child(glyph("trash", 13.0, l.ink)))
        .child(div().flex_none().font_weight(FontWeight::MEDIUM).child(tf!("Limpiar · {n}", n = causes.len())))
        .child(div().flex_1().min_w_0().truncate().text_color(l.soft).child(names))
        .child(div().flex_none().child(glyph("chevron-right", 12.0, l.soft)))
        .on_click(cx.listener(|room, _, _, cx| super::sweep::open_all(room, cx))));
    Some(div().flex_none().w_full().px(px(PAD - 4.0)).pt(px(8.0)).pb(px(2.0)).child(line).into_any_element())
}

/// How wide each tab is.
fn each_tab(width: f32) -> f32 { ((width - 2.0 * PAD - 4.0) / 3.0).min(118.0) }
/// «Entrada», «Ver después» and «Archivados» in one capsule of glass, its white going from one to the other.
fn tabs(room: &mut Room, items: &[Item], width: f32, l: &Look, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    const TABS: [(Tab, &str, &str, &str); 3] = [(Tab::Needs, mark!("Entrada"), "inbox", "bandeja-te"), (Tab::Later, mark!("Ver después"), "clock", "bandeja-luego"), (Tab::Closed, mark!("Archivados"), "archive", "bandeja-cerrado")];
    let time = now();
    let still = cx.reduce_motion();
    let each = each_tab(width);
    let s = &mut room.parts.inbox;
    let at = TABS.iter().position(|t| t.0 == s.tab).unwrap_or(0) as f32;
    let seg = s.view.seg.get_or_insert_with(|| Moving::new(at));
    if seg.goal() != at { if still { seg.jump(at) } else { seg.to(at, glide()) } }
    let (x, on_the_way) = (seg.value(), seg.moving());
    if on_the_way { window.request_animation_frame(); }
    let s = &room.parts.inbox;
    let each_tab = TABS.into_iter().map(|(tab, name, icon, id)| {
        let on = s.tab == tab;
        let count = items.iter().filter(|i| !i.past && counted(s, i, tab, time) && (tab != Tab::Needs || s.marks.unread(i, time))).count();
        crate::feel::stir(id, div().id(id).relative().w(px(each)).h(px(26.0)).flex_none().flex().items_center().justify_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON).cursor_pointer()
            .text_color(if on { l.ink } else { l.soft }).when(on, |d| d.font_weight(FontWeight::MEDIUM)).hover(|d| d.text_color(l.ink))
            // In a narrow list the word and its count are worth more than the picture, and the three do not fit.
            .when(each >= 108.0, |d| d.child(glyph(icon, 14.0, if on { l.ink } else { l.soft }))).child(bruh_lang::tr(name))
            // What came is counted in the bar at the side; what waits for later is said nowhere else.
            .when(count > 0 && tab == Tab::Later, |d| d.child(div().text_size(text::SMALL).text_color(l.faint).child(count.to_string())))
            .on_click(cx.listener(move |room, _, _, cx| super::tab(room, tab, cx))))
    }).collect::<Vec<_>>();
    div().flex_none().w_full().flex().justify_center().text_size(text::NOTE).line_height(px(16.0))
        .child(compose::capsule(l).gap_0().child(compose::disc(l).absolute().top(px(2.0)).left(px(2.0 + x * each)).w(px(each)).h(px(26.0))).children(each_tab))
        .into_any_element()
}

/// The sources as their bare logos, from where the tabs start; the chosen one opens to say its name. How many, in its tip.
fn chips(room: &mut Room, items: &[Item], width: f32, l: &Look, cx: &mut Context<Room>) -> Option<(AnyElement, f32)> {
    let time = now();
    let s = &room.parts.inbox;
    let counts: Vec<(Source, usize, String)> = Source::ALL.into_iter().filter_map(|source| {
        let mine: Vec<&Item> = items.iter().filter(|i| i.source == source && !i.past && counted(s, i, s.tab, time)).collect();
        let fresh = mine.iter().filter(|i| s.tab != Tab::Needs || s.marks.unread(i, time)).count();
        let shown = !mine.is_empty() || s.only == Some(source) || source != Source::Agents && s.marks.shows(source);
        shown.then(|| (source, fresh, mine.first().map_or_else(|| "claude".to_owned(), |i| i.thread.clone())))
    }).collect();
    if counts.len() < 2 && s.only.is_none() { return None; }
    let only = s.only;
    // «Todo» and one logo for each.
    let half = (54.0 + 30.0 * counts.len() as f32 + if only.is_some() { 60.0 } else { 0.0 }) / 2.0;
    let chip = |id: SharedString, on: bool| {
        let base = if on { div().rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.09)) } else { div().rounded(crate::look::corner::BUTTON).hover(|d| d.bg(l.ink.opacity(0.07))) };
        base.id(id).h(px(26.0)).min_w(px(28.0)).flex_none().flex().items_center().justify_center().gap(px(5.0)).px(px(if on { 9.0 } else { 5.0 })).cursor_pointer()
    };
    let all = chip("bandeja-todo".into(), only.is_none()).px(px(10.0)).child(t!("Todo")).on_click(cx.listener(|room, _, _, cx| super::only(room, None, cx)));
    let each = counts.into_iter().map(|(source, count, thread)| {
        let id = SharedString::from(format!("bandeja-only-{}", source.key()));
        let name = if source == Source::Agents { t!("Agentes") } else { bruh_lang::tr(source.name()) };
        let on = only == Some(source);
        let icon: AnyElement = if source == Source::Agents { glyph("users", 14.0, l.ink).into_any_element() } else { crate::links::bare(rows::brand(source, &thread), 16.0, l).into_any_element() };
        let button = chip(id.clone(), on).child(icon).when(on, |d| d.child(div().font_weight(FontWeight::MEDIUM).whitespace_nowrap().child(name.to_owned())))
            .on_click(cx.listener(move |room, _, _, cx| super::only(room, if on { None } else { Some(source) }, cx)));
        tip(SharedString::from(format!("tip {id}")), format!("{name} · {count}")).below().child(button).into_any_element()
    }).collect::<Vec<_>>();
    Some(div().flex_none().w_full().flex().justify_center().pt(px(6.0)).text_size(text::NOTE).line_height(px(16.0))
        .child(div().w(px(3.0 * each_tab(width) + 4.0)).flex().items_center().gap(px(2.0)).child(all).children(each)).into_any_element()).map(|row| (row, half))
}

/// The lines, each as far as its own movement has taken it.
fn drawn(room: &mut Room, shown: &[Item], all: &[Line], light: &Entity<RowLight>, l: &Look, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let time = now();
    let s = &room.parts.inbox;
    let (clock, tab) = (s.clock, s.tab);
    let entered = s.view.entered.as_ref().map(|m| m.elapsed(&clock));
    // The first time, the lines come one after another.
    let come = |n: usize, line: AnyElement| -> AnyElement {
        let Some(ms) = entered else { return line };
        let t = ((ms - n.min(12) as f32 * 22.0) / 240.0).clamp(0.0, 1.0);
        if t >= 1.0 { return line; }
        let t = 1.0 - (1.0 - t).powi(3);
        div().relative().w_full().flex_none().top(px((1.0 - t) * 10.0)).opacity(t).child(line).into_any_element()
    };
    // What is open beside is marked in the list.
    let (read, together): (Vec<String>, Option<Kind>) = match s.detail.as_ref() {
        Some(d) if s.checked.is_empty() => (if d.ids.len() == 1 { d.ids.clone() } else { vec![] }, d.kind),
        _ => (vec![], None),
    };
    let loose = all.iter().filter(|line| matches!(line, Line::One(_))).count();
    let mut out = vec![];
    if loose > 0 && loose < all.len() { out.push(rows::yours(l).into_any_element()); }
    for (n, line) in all.iter().enumerate() {
        match line {
            Line::One(i) => {
                let item = &shown[*i];
                let s = &room.parts.inbox;
                let (checked, picked) = (s.checked.contains(&item.id), read.contains(&item.id));
                let frame = rows::frame(&s.moves, &clock, &item.id);
                let row = rows::item(item, room.parts.inbox.marks.unread(item, time), picked, checked, tab, time, light, l, cx);
                out.push(come(n, rows::moved(row, frame, ROW)));
            }
            Line::Group(kind, members) => {
                let kind = *kind;
                let members: Vec<&Item> = members.iter().map(|i| &shown[*i]).collect();
                let s = &room.parts.inbox;
                let frames: Vec<Option<(f32, f32, f32)>> = members.iter().map(|i| rows::frame(&s.moves, &clock, &i.id)).collect();
                let leaving = |i: &Item| s.moves.get(&i.id).is_some_and(|m| m.leaving());
                let staying = members.iter().filter(|i| !leaving(i)).count();
                let open = kind.opened(&s.open);
                let fold = s.folds.get(&kind);
                let p = fold.map_or(if open { 1.0 } else { 0.0 }, |m| m.value(&clock)).max(0.0);
                let since = fold.map(|m| m.elapsed(&clock));
                // With nothing left to stay, its heading goes with the last one.
                let last = (staying == 0).then(|| frames.iter().flatten().copied().max_by(|a, b| a.2.total_cmp(&b.2).then(a.1.total_cmp(&b.1)))).flatten();
                let count = members.iter().filter(|i| !leaving(i) || s.moves.get(&i.id).is_some_and(|m| m.still_there(&clock))).count();
                // The sections of a chat are of people: what can go of them is said over the list.
                let cleanable = if kind.section() { 0 } else { members.iter().filter(|i| cause_of(i, &s.marks, time).is_some()).count() };
                // They come newest first. What is on its way out no longer says when the last one came, unless nothing stays.
                let newest = members.iter().find(|i| !leaving(i)).or(members.first()).map_or(0.0, |i| i.date);
                let head = rows::kind(kind, &members, count, cleanable, newest, open, together == Some(kind), tab, time, light, l, cx);
                out.push(come(n, rows::moved(head, last, HEADING)));
                if p <= 0.001 { continue; }
                // Each one comes a moment after the one above it.
                let seen = |k: usize| match since { Some(ms) if open => ((ms - 30.0 - k.min(10) as f32 * 28.0) / 170.0).clamp(0.0, 1.0), _ => p.min(1.0) };
                let height: f32 = frames.iter().map(|f| f.map_or(1.0, |f| f.2) * ROW).sum();
                let kids: Vec<AnyElement> = members.iter().enumerate().map(|(k, item)| {
                    let s = &room.parts.inbox;
                    let (checked, picked) = (s.checked.contains(&item.id), read.contains(&item.id));
                    let row = rows::item(item, room.parts.inbox.marks.unread(item, time), picked, checked, tab, time, light, l, cx);
                    let row = div().w_full().opacity(seen(k)).child(row);
                    rows::moved(row, frames[k], ROW)
                }).collect();
                out.push(div().relative().w_full().flex_none().h(px(height * p)).overflow_hidden().child(div().flex().flex_col().children(kids)).into_any_element());
            }
        }
    }
    out
}

/// What a source needs before it can bring anything, or what went wrong: one short line each.
fn notices(room: &mut Room, l: &Look, cx: &mut Context<Room>) -> Option<AnyElement> {
    let s = &room.parts.inbox;
    let (mut all, mut helped) = (vec![], vec![]);
    for source in Source::ALL {
        let Some(state) = s.reading.get(&source) else {
            // Mail and Slack wait to be asked, since it costs.
            if source.remote() && !s.fake && s.marks.on.contains(&source) { all.push((source, tf!("{source} se lee al actualizar. Usa tu plan de Claude.", source = bruh_lang::tr(source.name())), Some((t!("Actualizar"), Notice::Read)))); }
            continue;
        };
        let has = s.found.get(&source).is_some_and(|f| !f.is_empty());
        all.push(match state {
            Reading::NeedsAccess | Reading::Missing => { helped.push((source, *state == Reading::Missing)); continue }
            Reading::NotConnected => (source, tf!("{source} no está conectado", source = bruh_lang::tr(source.name())), Some((t!("Conectar"), Notice::Connect))),
            Reading::Failed(why) => (source, why.clone(), Some((t!("Reintentar"), Notice::Read))),
            Reading::Loading if !has => (source, tf!("Leyendo {source}…", source = bruh_lang::tr(source.name())), None),
            _ => continue,
        });
    }
    // Read from its Mac app it only looks: with a line of its own it also answers.
    let offer = s.marks.on.contains(&Source::WhatsApp) && !s.marks.quiet && !helped.iter().any(|h| h.0 == Source::WhatsApp) && super::wa::offered(room) && !super::wa::linked(room);
    if offer { all.push((Source::WhatsApp, t!("WhatsApp sin abrir su app.").into(), Some((t!("Vincular"), Notice::Link)))); }
    let hint = super::heed::Offer::of(s).filter(|_| s.tab == Tab::Needs && s.only.is_none_or(|o| o == Source::IMessage));
    let only = s.only;
    all.retain(|a| only.is_none_or(|o| o == a.0));
    helped.retain(|a| only.is_none_or(|o| o == a.0));
    if all.is_empty() && helped.is_empty() && hint.is_none() { return None; }
    let line = super::wa::offered(room);
    let helps = helped.into_iter().map(|(source, missing)| help(source, missing, line, l, cx)).collect::<Vec<_>>();
    let row = |source: Source, words: String| div().w_full().min_h(px(38.0)).py(px(5.0)).flex().items_center().gap(px(9.0)).pl(px(10.0)).pr(px(6.0)).rounded(corner::PANEL).border_1().border_color(l.ink.opacity(0.08)).text_size(text::NOTE).line_height(px(15.0))
            .child(rows::mark(source, "", 18.0, l))
            .child(div().flex_1().min_w_0().line_clamp(3).child(words));
    let hint = hint.map(|offer| {
        let (words, label) = offer.words();
        row(Source::IMessage, words.into())
            .child(compose::act("bandeja-oferta-no".into(), "x", t!("Ahora no"), l, cx.listener(move |room, _, _, cx| offer.dismiss(room, cx))))
            .child(compose::button("bandeja-oferta".into(), None, label, false, false, l, cx).on_click(cx.listener(move |room, _, _, cx| offer.take(room, cx))))
    });
    let lines = all.into_iter().map(|(source, words, button)| {
        let line = row(source, words);
        match button {
            None => line.child(bruh_ui::components::Spinner::new(l.soft)),
            Some((label, what)) => line.when(what == Notice::Link, |d| d.child(compose::act("bandeja-notice-no".into(), "x", t!("Ahora no"), l, cx.listener(|room, _, _, cx| super::quiet(room, cx))))).child(compose::button(SharedString::from(format!("bandeja-notice-{}", source.key())), None, label, false, false, l, cx)
                .on_click(cx.listener(move |room, _, window, cx| what.run(room, source, window, cx)))),
        }
    }).collect::<Vec<_>>();
    Some(div().flex_none().w_full().px(px(PAD - 4.0)).pt(px(8.0)).flex().flex_col().gap(px(4.0)).children(lines).children(hint).children(helps).into_any_element())
}
/// What the user has to do by hand for a source of this Mac, step by step, each with its button. macOS lets no app ask for this
/// access with a question of its own, so it is told where it is.
fn help(source: Source, missing: bool, offered: bool, l: &Look, cx: &mut Context<Room>) -> AnyElement {
    let name = bruh_lang::tr(source.name());
    let app = if cfg!(debug_assertions) { "bruh-native" } else { "Bruh Native" };
    type Step = (String, Option<(&'static str, Notice)>);
    let line = source == Source::WhatsApp && offered;
    let (title, steps): (String, Vec<Step>) = if line {
        // Its Mac app is no longer needed; who already has it can go on with it.
        (t!("Conecta WhatsApp").into(), vec![(t!("Vincúlalo con tu teléfono: recibe y envía desde aquí.").into(), Some((t!("Vincular"), Notice::Link))),
            if missing { (t!("¿Prefieres su app para Mac? Ábrela y comprueba.").into(), Some((t!("Comprobar"), Notice::Read))) } else { (tf!("¿Prefieres su app para Mac? En «Acceso total al disco», activa {app}.", app = app), Some((t!("Abrir Ajustes"), Notice::Access))) }].into_iter().take(if cfg!(target_os = "macos") { 2 } else { 1 }).collect())
    } else if missing && source == Source::WhatsApp {
        (t!("Conecta WhatsApp").into(), vec![
            (t!("Instala WhatsApp para Mac.").into(), Some((t!("Descargar"), Notice::Download))),
            (t!("En el teléfono: Ajustes › Dispositivos vinculados, y escanea el código.").into(), None),
            (t!("Cuando cargue tus chats, vuelve aquí.").into(), Some((t!("Comprobar"), Notice::Read)))])
    } else if missing {
        (tf!("{name} está vacío", name = name), vec![(t!("Abre Mensajes e inicia sesión con tu cuenta.").into(), None), (t!("Cuando veas tus chats, vuelve aquí.").into(), Some((t!("Comprobar"), Notice::Read)))])
    } else {
        (tf!("Permite leer {name}", name = name), vec![
            (tf!("En «Acceso total al disco», activa {app}.", app = app), Some((t!("Abrir Ajustes"), Notice::Access))),
            (t!("¿No está en la lista? Pulsa + y elígelo.").into(), Some((t!("Mostrar app"), Notice::Show))),
            (t!("Reabre Bruh para que valga.").into(), Some((t!("Reabrir"), Notice::Again)))])
    };
    let steps = steps.into_iter().enumerate().map(|(n, (words, button))| {
        div().w_full().min_h(px(32.0)).flex().items_center().gap(px(9.0))
            .child(div().size(px(18.0)).flex_none().rounded_full().bg(l.ink.opacity(0.08)).flex().items_center().justify_center().text_size(text::SMALL).font_weight(FontWeight::SEMIBOLD).child((n + 1).to_string()))
            .child(div().flex_1().min_w_0().child(words))
            .children(button.map(|(label, what)| compose::button(SharedString::from(format!("bandeja-paso-{}-{n}", source.key())), None, label, n == 0, false, l, cx)
                .on_click(cx.listener(move |room, _, window, cx| what.run(room, source, window, cx)))))
    }).collect::<Vec<_>>();
    div().w_full().flex().flex_col().gap(px(3.0)).pl(px(10.0)).pr(px(6.0)).py(px(8.0)).rounded(corner::PANEL).border_1().border_color(l.ink.opacity(0.08)).text_size(text::NOTE).line_height(px(15.0))
        .child(div().w_full().flex().items_center().gap(px(9.0)).pb(px(3.0))
            .child(rows::mark(source, "", 18.0, l))
            .child(div().flex_1().min_w_0().flex().flex_col()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(div().text_size(text::SMALL).text_color(l.soft).child(if line { t!("Sin abrir su app ni un navegador.") } else { t!("Se lee solo en tu Mac, sin marcar nada como leído.") })))
            .child(compose::act(SharedString::from(format!("bandeja-quitar-{}", source.key())), "x", t!("Quitar"), l, cx.listener(move |room, _, window, cx| Notice::Off.run(room, source, window, cx)))))
        .children(steps).into_any_element()
}
#[derive(Clone, Copy, PartialEq)]
enum Notice { Read, Access, Show, Again, Download, Off, Connect, Link }
impl Notice {
    fn run(self, room: &mut Room, source: Source, window: &mut Window, cx: &mut Context<Room>) {
        match self {
            Notice::Read => if source.local() { super::read_local(room, cx) } else { super::fetch(room, source, cx) },
            // The pane of System Settings where the user gives it, by hand.
            Notice::Access => super::open_access(cx),
            Notice::Show => if let Some(app) = super::bundle() { cx.reveal_path(&app) },
            Notice::Again => cx.restart(),
            Notice::Download => cx.open_url("https://www.whatsapp.com/download"),
            Notice::Link => super::wa::show(room, super::wa::Stage::Ask, cx),
            Notice::Off => super::turn(room, source, false, cx),
            Notice::Connect => { room.parts.stage.choosing = true; stage::open(room, Page::Chat, window, cx); }
        }
    }
}

/// The tab keeps its own illustration while its list is empty.
fn empty(room: &mut Room, l: &Look, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let s = &room.parts.inbox;
    let t = s.view.empty.as_ref().map_or(1.0, |m| m.value(&s.clock));
    let none_on = s.marks.on.is_empty() && !s.fake;
    let loading = s.reading.values().any(|r| *r == Reading::Loading);
    // With a source that could not be read, nobody can say all is done.
    let stuck = s.reading.iter().any(|(source, r)| (s.fake || s.marks.on.contains(source)) && !matches!(r, Reading::Never | Reading::Loading | Reading::Read));
    let (words, more) = match (s.tab, s.only) {
        _ if loading => (t!("Leyendo…"), ""),
        (Tab::Needs, Some(_)) => (t!("Nada de aquí."), t!("Lo demás sigue en «Todo».")),
        (Tab::Needs, None) if stuck => (t!("Nada por ahora."), ""),
        (Tab::Needs, None) if none_on => (t!("Nada te espera."), t!("Elige qué más traigo aquí.")),
        (Tab::Needs, None) => (t!("Todo al día."), t!("Aquí llegan correos, mensajes sin contestar y lo que te pidan tus agentes.")),
        (Tab::Later, _) => (t!("Nada para después."), t!("Lo que dejes para después espera aquí y vuelve mañana.")),
        (Tab::Closed, _) => (t!("Nada archivado."), t!("Archivar es opcional: lo que abres ya queda leído.")),
    };
    use crate::scenery::Illustration;
    let art = match s.tab {
        Tab::Needs => Illustration::Inbox,
        Tab::Later => Illustration::Later,
        Tab::Closed => Illustration::Archive,
    };
    let offer = none_on && s.tab == Tab::Needs && s.only.is_none();
    let sources = offer.then(|| div().flex().flex_wrap().justify_center().gap(px(6.0)).pt(px(10.0)).children(Source::ALL.into_iter().filter(|s| *s != Source::Agents && s.offered()).map(|source| {
        let id = SharedString::from(format!("bandeja-add-{}", source.key()));
        div().id(id).h(px(28.0)).flex().items_center().gap(px(6.0)).px(px(11.0)).rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.06)).cursor_pointer().text_size(text::NOTE)
            .hover(|d| d.bg(l.ink.opacity(0.11))).child(rows::mark(source, "", 16.0, l)).child(bruh_lang::tr(source.name()))
            .on_click(cx.listener(move |room, _, _, cx| super::turn(room, source, true, cx)))
    })));
    div().flex_1().min_h_0().w_full().relative().overflow_hidden().flex().flex_col().items_center().justify_center().px(px(PAD)).pb(px(40.0)).opacity(t)
        .child(div().relative().top(px((1.0 - t) * 10.0)).flex().flex_col().items_center().gap(px(4.0))
            .child(art.on_silk(crate::scenery::cloth::low(window), l.ink))
            .child(div().pt(px(10.0)).text_size(text::LEAD).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).text_center().child(words))
            .children((!more.is_empty()).then(|| div().max_w(px(300.0)).text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft).text_center().child(more)))
            .children(sources))
        .into_any_element()
}

/// What is brought here: each source on or off, how it goes, and how often the ones that cost are read.
fn sources(room: &mut Room, roomy: bool, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let s = &room.parts.inbox;
    let t = s.choosing.as_ref().map_or(0.0, |m| m.value(&s.clock)).clamp(0.0, 1.0);
    let remote_on = s.marks.on.iter().any(|s| s.remote());
    let every = s.marks.every;
    let (line, linked) = (super::wa::offered(room), super::wa::linked(room));
    let lines = Source::ALL.into_iter().filter(|s| *s != Source::Agents && s.offered()).map(|source| {
        let tie = (source == Source::WhatsApp && line).then(|| {
            let (icon, words, stage) = if linked { ("x", t!("Desvincular"), super::wa::Stage::Leave) } else { ("link", t!("Vincular con el teléfono"), super::wa::Stage::Ask) };
            compose::act("bandeja-vinculo".into(), icon, words, &l, cx.listener(move |room, _, _, cx| { choose(room, false, cx); super::wa::show(room, stage.clone(), cx) }))
        });
        let on = s.marks.on.contains(&source);
        let state = match s.reading.get(&source) {
            _ if !on => if source == Source::WhatsApp && linked { t!("Vinculado, en pausa") } else if source.local() { t!("Se lee en este equipo") } else { t!("Con tu conector") }.to_owned(),
            Some(Reading::Loading) => t!("Leyendo…").into(),
            Some(Reading::NeedsAccess) => t!("Falta el acceso").into(),
            Some(Reading::Missing) => t!("No está").into(),
            Some(Reading::NotConnected) => t!("Sin conectar").into(),
            Some(Reading::Failed(_)) => t!("Falló").into(),
            Some(Reading::Read) => match s.found.get(&source).map_or(0, |all| all.iter().filter(|i| !i.past).count()) { 0 => t!("Sin novedades").into(), 1 => t!("1 mensaje").into(), n => tf!("{n} mensajes", n = n) },
            _ => t!("Sin leer todavía").into(),
        };
        div().w_full().h(px(40.0)).flex().items_center().gap(px(10.0)).px(px(8.0))
            .child(rows::mark(source, "", 22.0, &l))
            .child(div().flex_1().min_w_0().flex().flex_col()
                .child(div().text_size(text::BODY).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).child(bruh_lang::tr(source.name())))
                .child(div().text_size(text::SMALL).line_height(px(14.0)).text_color(l.soft).truncate().child(state)))
            .children(tie)
            .child(Switch::new(SharedString::from(format!("bandeja-switch-{}", source.key())), on).small(cx)
                .on_change(cx.listener(move |room, on: &bool, _, cx| super::turn(room, source, *on, cx))))
    }).collect::<Vec<_>>();
    let often = remote_on.then(|| {
        let chips = [(0u32, t!("Nunca")), (30, "30 min"), (60, "1 h"), (240, "4 h")].into_iter().map(|(minutes, words)| {
            let on = every == minutes;
            let base = if on { compose::disc(&l) } else { div().rounded(crate::look::corner::BUTTON) };
            base.id(("bandeja-every", minutes as usize)).flex_1().h(px(22.0)).flex().items_center().justify_center().cursor_pointer().text_size(text::NOTE)
                .when(on, |d| d.font_weight(FontWeight::MEDIUM)).child(words)
                .on_click(cx.listener(move |room, _, _, cx| super::every(room, minutes, cx)))
        }).collect::<Vec<_>>();
        div().flex().flex_col().gap(px(6.0)).px(px(8.0)).pt(px(8.0)).mt(px(4.0)).border_t_1().border_color(l.ink.opacity(0.08))
            .child(div().text_size(text::NOTE).line_height(px(15.0)).text_color(l.soft).child(t!("Leer correo y Slack solos. Usa tu plan de Claude.")))
            .child(compose::capsule(&l).w_full().children(chips))
    });
    // Who gives notice of what comes by the chats.
    let heeds = s.marks.on.iter().any(|s| s.local()).then(|| {
        div().w_full().flex().items_center().gap(px(10.0)).px(px(8.0)).pt(px(8.0)).pb(px(4.0)).mt(px(4.0)).border_t_1().border_color(l.ink.opacity(0.08))
            .child(div().flex_1().min_w_0().text_size(text::NOTE).line_height(px(15.0)).child(t!("Avisarme de mensajes nuevos")))
            .child(Switch::new("bandeja-avisos", !s.marks.hushed).small(cx).on_change(cx.listener(|room, on: &bool, _, cx| super::heed::turn(room, *on, cx))))
    });
    let top = top(roomy) + 34.0;
    let right = if roomy { PAD + crate::crew::margins(room, roomy).1.min(CORNER) } else { PAD };
    let dark = l.paper.l < 0.5;
    div().absolute().inset_0()
        // A click anywhere else puts it away.
        .child(div().id("bandeja-behind").absolute().inset_0().occlude().on_mouse_down(MouseButton::Left, cx.listener(|room, _, _, cx| choose(room, false, cx))))
        .child(div().absolute().top(px(top - (1.0 - t) * 6.0)).right(px(right)).w(px(264.0)).opacity(t)
            .child(floating(&l, 18.0, 0.11).occlude().shadow(vec![shadow(if dark { 0.5 } else { 0.14 }, 18.0, 7.0)]).p(px(6.0)).flex().flex_col().children(lines).children(heeds).children(often)))
        .into_any_element()
}
