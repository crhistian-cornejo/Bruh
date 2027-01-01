//! The agents and the groups while the bar is away: a notch at the left edge of the chat, at half its height. Under the pointer it is
//! the Dock of the Mac: a wave goes with the pointer, what it reaches grows out of the bar and the one under it says its name. Who is at
//! work goes first and, after a line, the groups. Where the words of the chat need that edge it is only a mark until the pointer comes.
use super::{At, GRID, avatar, badge::Why, bands, rail};
use crate::{feel::{Moving, follow, mix, smooth, spring, tint}, look::*, pane, room::{Room, field::READABLE}, speech::shimmer, stage::View, typing::menu::{self, Entry}};
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use std::{cell::Cell, collections::HashMap, f32::consts::FRAC_PI_2, rc::Rc};

fn open_menu(entries: Vec<Entry>, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
    menu::open(entries, Bounds::new(at, gpui::size(px(1.0), px(1.0))), true, window, cx);
}
/// Preference key that shows or hides the dock while the sidebar is collapsed.
pub const PREF: &str = "crew.dock";
pub fn on(room: &Room) -> bool { room.body.prefs.on(PREF, true) }
fn hide_entry(me: &WeakEntity<Room>) -> Entry {
    let me = me.clone();
    Entry::row(t!("Ocultar dock de agentes"), move |_, cx| {
        let _ = me.update(cx, |room, cx| {
            room.body.prefs.set(PREF, false);
            room.body.chimes.play(Chime::Off);
            room.parts.crew.dock.over = false;
            cx.notify();
        });
    }).sf("eye.slash", "eye-off")
}

/// A tile at rest and the one under the pointer, and the air between two.
const BASE: f32 = 24.0;
const BIG: f32 = 48.0;
const SLOT: f32 = BASE + 6.0;
/// How far from the pointer the wave goes, at each side: two whole neighbours and half of the third.
const WAVE: f32 = 2.5 * SLOT;
/// The air at the left of a tile, where the dot of who works goes, at its right, and over the first one.
const LEFT: f32 = 7.0;
const RIGHT: f32 = 5.0;
const END: f32 = 9.0;
/// What the line before the groups takes.
const LINE: f32 = 13.0;
/// As thin as it gets beside words, the mark of each one there, and what the pointer has to find.
const SLIM: f32 = 9.0;
const MARK: f32 = 5.0;
const FIND: f32 = 14.0;
/// With more than fit they get smaller down to this; from there on the rest are behind the last tile.
const LEAST: f32 = 0.7;
/// What stays free over it and under it, with the room it takes to grow.
const APART: f32 = 104.0;
/// The size the covers are drawn at, the same as in the page of the agents and in the bar. Their silk is always the large one: changing
/// it for another would leave them a moment without any.
const COVER: (f32, f32) = (34.0, 54.0);
/// How wide its column is, with the name at its side, and the longest name.
const SPAN: f32 = 460.0;
const NAME: f32 = 190.0;

#[derive(Default)]
pub struct State {
    /// The pointer is in it, how far it has opened, and where the pointer is from the first tile at rest. The wave goes with the pointer
    /// and never after it; only if it comes back while it closes, `slip` takes the wave there from where it was.
    over: bool, open: Moving, at: f32, slip: Moving, hot: Option<String>,
    /// How much of a mark it is, how tall, and where each one goes: when somebody begins to work it goes up, and the rest make room.
    slim: Moving, tall: Moving, seats: HashMap<String, Moving>,
    /// Where the chat is.
    area: Rc<Cell<Bounds<Pixels>>>,
}

/// The magnification of the Dock, by the formula of its patent (US 7,434,177): each edge goes away from the pointer by
/// `push · sin(π/2 · d/WAVE)`, and past the wave all go the same `push`, with their size. A tile grows by what its two edges part. The
/// pointer itself never moves: what is under it is the same at rest and grown, so nothing slips away from it.
#[derive(Clone, Copy)]
struct Lens { at: f32, push: f32 }
impl Lens {
    /// `open` of the way to where a tile of `base` with the pointer in its middle is `BIG`.
    fn new(at: f32, base: f32, open: f32) -> Lens { Lens { at, push: open * (BIG - base) / 2.0 / (FRAC_PI_2 * base / 2.0 / WAVE).sin() } }
    fn place(self, u: f32) -> f32 { u + self.push * (FRAC_PI_2 * ((u - self.at) / WAVE).clamp(-1.0, 1.0)).sin() }
}

/// How many of each there are in it, how big, and where their middles go from the start of the first one.
#[derive(Debug, PartialEq)]
struct Plan { unit: f32, agents: usize, groups: usize, more: usize, spots: Vec<f32>, line: Option<f32>, tall: f32 }
fn plan(agents: usize, groups: usize, high: f32) -> Plan {
    let whole = |n: usize, both: bool| n as f32 * SLOT - (SLOT - BASE) + if both { LINE } else { 0.0 };
    let (mut a, mut g, mut more) = (agents, groups, 0);
    if whole(a + g, a > 0 && g > 0) * LEAST > high {
        let fit = ((high / LEAST - LINE + SLOT - BASE) / SLOT).max(3.0) as usize;
        g = groups.min(fit / 3);
        a = agents.min(fit - g - 1);
        // What the agents leave free is for the groups.
        g = groups.min(fit - a - 1);
        more = agents + groups - a - g;
    }
    let count = a + usize::from(more > 0) + g;
    let both = count > g && g > 0;
    let unit = (high / whole(count, both)).clamp(LEAST, 1.0);
    let first = count - g;
    let spots = (0..count).map(|n| (n as f32 * SLOT + BASE / 2.0 + if both && n >= first { LINE } else { 0.0 }) * unit).collect();
    Plan { unit, agents: a, groups: g, more, spots, line: both.then(|| (first as f32 * SLOT - (SLOT - BASE) / 2.0 + LINE / 2.0) * unit), tall: whole(count, both) * unit }
}

/// Whether a page of that width, in the middle of `area`, leaves no room at its left for the whole of it.
fn tight(area: f32, page: f32) -> bool { (area - page) / 2.0 < LEFT + BASE + RIGHT + 6.0 }

fn busy(r: &rail::Row) -> bool { r.doing.is_some() || r.count.is_some_and(|n| n.why != Why::News) }
/// Who goes in it, each half with those at work first.
fn who(room: &Room) -> (Vec<rail::Row>, Vec<bands::Row>, Vec<String>) {
    let (mut agents, mut groups) = (rail::all(room), bands::all(room));
    let pins = rail::pins(room, &agents);
    agents.sort_by_key(|r| (!busy(r), pins.iter().position(|id| *id == r.id).unwrap_or(rail::MOST)));
    groups.sort_by_key(|r| !(r.asks || r.all.iter().any(|m| m.busy)));
    (agents, groups, pins)
}

/// Its place over the chat: it comes out of the edge as the bar leaves.
pub fn slot(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let there = on(room) && matches!(room.parts.stage.view(), View::Chat | View::Agents) && !room.parts.panes.hosted
        && room.desk.read(|s| !s.crew.members.is_empty() || !s.bands().is_empty());
    let shown = follow("crew-dock", if there { 1.0 } else { 0.0 }, smooth(0.28), window, cx) * (1.0 - room.parts.sides.rail.value().clamp(0.0, 1.0));
    let s = &mut room.parts.crew.dock;
    if shown <= 0.001 { (s.over, s.hot) = (false, None); s.open.jump(0.0); return None; }
    let area = s.area.clone();
    Some(div().absolute().inset_0()
        .child(canvas(move |b, window, _| if area.replace(b) != b { window.request_animation_frame() }, |_, _, _, _| {}).absolute().inset_0())
        .child(div().absolute().top_0().bottom_0().left(px(-(LEFT + BASE + RIGHT) * (1.0 - shown))).w(px(SPAN)).opacity(shown).child(pane::of(room, pane::Kind::Dock, cx)))
        .into_any_element())
}

/// Where the pointer is, from the first tile at rest, or that it left.
fn moved(room: &mut Room, to: Option<f32>, all: &[(String, f32, Vec<usize>)], cx: &mut Context<Room>) {
    let s = &mut room.parts.crew.dock;
    if to.is_none() && !s.over { return; }
    let came_in = !std::mem::replace(&mut s.over, to.is_some());
    let hot = to.and_then(|u| all.iter().min_by(|a, b| (a.1 - u).abs().total_cmp(&(b.1 - u).abs())));
    if let Some(u) = to {
        if came_in { s.slip.jump(if s.open.value() > 0.02 { s.at + s.slip.value() - u } else { 0.0 }); s.slip.to(0.0, smooth(0.14)); }
        s.at = u;
    }
    let came = hot.filter(|h| came_in || s.hot.as_ref() != Some(&h.0)).map(|h| h.2.clone()).unwrap_or_default();
    // Leaving, the name of the last one stays while it fades.
    if let Some(h) = hot { s.hot = Some(h.0.clone()); }
    // The one it comes to answers, as in the bar.
    for tone in came { avatar::poke(room, tone); }
    cx.notify();
}

/// One of them, as it is where it goes: how big, how much of its face is seen instead of its mark, and what goes around it.
struct Tile { id: String, name: String, face: Div, tint: Hsla, round: f32, on: bool, busy: bool, dot: Option<Hsla> }

pub fn body(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let still = cx.reduce_motion();
    let area = room.parts.crew.dock.area.get();
    let high = f32::from(area.size.height);
    let (agents, groups, pins) = who(room);
    let Plan { unit, agents: some, groups: few, more, spots, line, tall } = plan(agents.len(), groups.len(), high - 2.0 * APART);
    if high < 2.0 * APART || spots.is_empty() { return Empty.into_any_element(); }
    let names: Vec<String> = agents[..some].iter().map(|r| r.id.clone()).chain((more > 0).then(|| " more".to_owned())).chain(groups[..few].iter().map(|r| r.id.clone())).collect();
    // Beside words that reach this edge there is no room for faces. The templates reach it before the rest: under it they lose their clicks.
    let grid = room.parts.stage.view() == View::Agents && room.parts.crew.at == At::List && room.parts.crew.templates;
    let narrow = room.divided() || tight(f32::from(area.size.width), if grid { GRID } else { READABLE });

    let s = &mut room.parts.crew.dock;
    let put = |m: &mut Moving, to: f32, how: SpringConfig| if still { m.jump(to) } else { m.to(to, how) };
    put(&mut s.open, if s.over { 1.0 } else { 0.0 }, smooth(if s.over { 0.2 } else { 0.26 }));
    put(&mut s.slim, if narrow { 1.0 } else { 0.0 }, smooth(0.3));
    if s.tall.goal() == 0.0 { s.tall.jump(tall) } else { put(&mut s.tall, tall, spring(0.42, 0.1)) }
    s.seats.retain(|id, _| names.contains(id));
    for (id, to) in names.iter().zip(&spots) { put(s.seats.entry(id.clone()).or_insert_with(|| Moving::new(*to)), *to, spring(0.42, 0.1)); }
    if [&s.open, &s.slip, &s.slim, &s.tall].into_iter().chain(s.seats.values()).any(Moving::moving) { window.request_animation_frame(); }
    let (over, hot, open) = (s.over, s.hot.clone(), s.open.value());
    let (seats, tall): (Vec<f32>, f32) = (names.iter().map(|id| s.seats[id].value()).collect(), s.tall.value());
    // How much of the faces is seen.
    let full = mix(1.0, open.clamp(0.0, 1.0), s.slim.value());
    let base = BASE * unit;
    // Who asked for less motion sees them at rest, with their names.
    let lens = Lens::new(s.at + s.slip.value(), base, if still { 0.0 } else { open });
    let top = (high - tall) / 2.0;
    let y = move |u: f32| top + lens.place(u);
    // As in the Dock, the bar gets longer and never thicker: it is the tiles that come out of it.
    let bar = mix(SLIM, LEFT + base + RIGHT, full);

    let last = (pins.len() == rail::MOST).then(|| agents.iter().find(|r| pins.last() == Some(&r.id)).map(|r| r.name.clone())).flatten();
    let front = (room.parts.stage.view() == View::Chat).then(|| room.chat.clone()).flatten();
    let accent = crate::scenery::accent(cx);
    let mut out = div().size_full().relative()
        .child(canvas(|_, _, _| {}, move |b, _, window, _| ground(b.origin, y(-END), y(tall + END), bar, &l, window)).absolute().inset_0());
    // Under the tiles, so that they get their clicks; and nothing of the chat behind it hears the pointer.
    let spotted: Vec<(String, f32, Vec<usize>)> = names.iter().zip(&spots).enumerate().map(|(n, (id, at))| {
        let tones = if n < some { vec![agents[n].tone] } else if n + few >= names.len() { groups[n + few - names.len()].all.iter().take(3).map(|m| m.tone).collect() } else { vec![] };
        (id.clone(), *at, tones)
    }).collect();
    let reach = if over { LEFT + BIG + RIGHT } else { bar.max(FIND) };
    let me = cx.weak_entity();
    let bg_menu = me.clone();
    out = out.child(div().absolute().left_0().top(px(y(-END))).h(px(y(tall + END) - y(-END))).w(px(reach)).occlude()
        .on_mouse_down(MouseButton::Right, move |e, window, cx| {
            cx.stop_propagation();
            open_menu(vec![hide_entry(&bg_menu)], e.position, window, cx);
        })
        .child(canvas(|b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal), move |_, hit, window, _| {
            let gone = me.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| if phase == DispatchPhase::Capture {
                let to = hit.is_hovered(window).then(|| (f32::from(e.position.y - area.origin.y) - top).clamp(0.0, tall));
                let _ = me.update(cx, |room, cx| moved(room, to, &spotted, cx));
            });
            // Out of the window the pointer moves no more for it.
            window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = gone.update(cx, |room, cx| moved(room, None, &[], cx)); });
        }).absolute().inset_0()));
    if let Some(at) = line { out = out.child(div().absolute().left(px(LEFT)).top(px(y(at) - 0.5)).w(px((bar - LEFT - RIGHT).max(0.0))).h(px(1.0)).opacity(full).bg(l.ink.opacity(0.18))); }

    for (n, (id, c)) in names.iter().zip(&seats).enumerate() {
        let (from, to) = (y(c - base / 2.0), y(c + base / 2.0));
        let size = (to - from) * mix(MARK / BASE, 1.0, full);
        // Drawn small at rest, and large only once it is there and wanted: until then the small one is seen larger.
        let large = size > base * 1.35;
        let tile = if n < some {
            let r = &agents[n];
            let large = open > 0.0 && avatar::ready(room, r.tone, r.mood(), rail::LARGE * rail::FACE, window) && large;
            let face = avatar::sized(room, r.tone, r.mood(), if large { rail::LARGE } else { rail::SMALL } * rail::FACE, size * rail::FACE, window, cx);
            Tile { id: id.clone(), name: r.name.clone(), face: rail::framed(r, face, size, cx), tint: avatar::plain(r.tone), round: size * 0.23, on: rail::is_on(room, id), busy: busy(r),
                dot: r.count.and_then(|n| match n.why { Why::Asks => Some(l.ink), Why::News => Some(accent), Why::Works => None }) }
        } else if n + few >= names.len() {
            let r = &groups[n + few - names.len()];
            let large = open > 0.0 && bands::ready(room, &r.all, &r.band.emblem, COVER.1, window) && large;
            Tile { id: id.clone(), name: r.name.clone(), face: bands::cover_at(room, id, &r.all, &r.band.emblem, if large { COVER.1 } else { COVER.0 }, COVER.1, size, window, cx), tint: r.all.first().map_or(l.soft, |m| avatar::plain(m.tone)), round: size / 2.0, on: front.as_ref() == Some(id), busy: r.asks || r.all.iter().any(|m| m.busy),
                dot: if r.asks { Some(l.ink) } else { r.news.then_some(accent) } }
        } else {
            Tile { id: id.clone(), name: tf!("Ver todos ({})", agents.len() + groups.len()), tint: l.soft, round: size / 2.0, on: false, busy: false, dot: None,
                face: div().size(px(size)).flex_none().flex().items_center().justify_center().rounded_full().bg(l.ink.opacity(0.09)).text_size(px(size * 0.4)).font_weight(FontWeight::SEMIBOLD).text_color(l.soft).child(format!("+{more}")) }
        };
        // It takes all of its place, so that between two of them there is nowhere to miss.
        let (a, b) = (y(c - SLOT * unit / 2.0), y(c + SLOT * unit / 2.0));
        let (x, up) = (mix((SLIM - size) / 2.0, LEFT, full), (from + to - size) / 2.0 - a);
        let w = bar.max(x + size + RIGHT);
        let grown = ((size / base - 1.0) / (BIG / base - 1.0)).clamp(0.0, 1.0);
        let around = mix(2.0, 3.5, grown);
        let key = tile.id.clone();
        let place = press(div().id(SharedString::from(format!("dock-{}", tile.id)))).focusable().tab_stop(true).aria_label(tile.name.clone()).aria_selected(tile.on)
            .absolute().left_0().top(px(a)).w(px(w)).h(px(b - a)).rounded_r(px(8.0)).focus_visible(move |s| s.bg(l.ink.opacity(0.09)))
            .when(tile.on, |d| d.child(div().absolute().left(px(x - around)).top(px(up - around)).size(px(size + 2.0 * around)).rounded(px(tile.round + around)).opacity(full).bg(tint(l.float, l.ink, 0.16))))
            .when(full > 0.0, |d| d.child(div().absolute().left(px(x)).top(px(up)).opacity(full).rounded(px(tile.round)).bg(l.float).when(grown > 0.0, |d| d.shadow(vec![shadow(0.16 * grown, 5.0, 1.5)])).child(tile.face)))
            .when(full < 1.0, |d| { let long = if tile.busy { MARK * 2.4 } else { MARK }; d.child(div().absolute().left(px((SLIM - MARK) / 2.0)).top(px((b - a - long) / 2.0)).w(px(MARK)).h(px(long)).rounded_full().opacity(1.0 - full).bg(tile.dot.unwrap_or(tile.tint))) })
            // As the Dock marks what is open.
            .when(tile.busy, |d| d.child(div().absolute().left(px(2.0)).top(px((b - a) / 2.0 - 1.5)).size(px(3.0)).rounded_full().opacity(full).bg(l.ink.opacity(0.8))))
            .children(tile.dot.map(|ink| { let side = mix(8.0, 12.0, grown); div().absolute().left(px(x + size - side * 0.7)).top(px(up - side * 0.3)).size(px(side)).rounded_full().border(px(1.5)).border_color(l.float).opacity(full).bg(ink) }));
        let place = if n < some {
            let says = rail::pinning(&pins, id, last.as_deref());
            let (me, id) = (cx.weak_entity(), id.clone());
            place.on_click(cx.listener(move |room, _, window, cx| super::open(room, key.clone(), window, cx))).on_mouse_down(MouseButton::Right, move |e, window, cx| {
                cx.stop_propagation();
                let mut all = rail::entries(&me, &id, &says);
                all.extend([Entry::line(), hide_entry(&me)]);
                open_menu(all, e.position, window, cx);
            })
        } else if n + few >= names.len() {
            let group = &groups[n + few - names.len()];
            let (me, id, busy, begun) = (cx.weak_entity(), group.id.clone(), group.all.iter().any(|m| m.busy), group.begun());
            place.on_click(cx.listener(move |room, _, window, cx| room.show(Some(key.clone()), window, cx))).on_mouse_down(MouseButton::Right, move |e, window, cx| {
                cx.stop_propagation();
                let mut all = bands::entries(&me, &id, busy, begun, cx);
                all.extend([Entry::line(), hide_entry(&me)]);
                open_menu(all, e.position, window, cx);
            })
        } else {
            let me = cx.weak_entity();
            place.on_click(cx.listener(|room, _, window, cx| room.show_agents(window, cx))).on_mouse_down(MouseButton::Right, move |e, window, cx| {
                cx.stop_propagation();
                let open = me.clone();
                let all = vec![Entry::row(t!("Ver todos"), move |window, cx| { let _ = open.update(cx, |room, cx| room.show_agents(window, cx)); }).sf("person.2", "users"), Entry::line(), hide_entry(&me)];
                open_menu(all, e.position, window, cx);
            })
        };
        out = out.child(place);
        if (over || open > 0.01) && hot.as_ref() == Some(id) {
            let doing = if n < some { let r = &agents[n]; r.count.filter(|n| n.why != Why::Works).map(|n| div().child(n.says()).into_any_element()).or_else(|| r.doing.map(|d| shimmer(d).into_any_element())) }
                else if tile.busy { Some(groups[n + few - names.len()].says(&l)) } else { None };
            // At once, as there: it only fades when the pointer leaves.
            out = out.child(div().absolute().left(px(w + 5.0)).top(px((from + to) / 2.0 - 14.0)).h(px(28.0)).flex().items_center().opacity(if over { 1.0 } else { open.clamp(0.0, 1.0) }).child(
                floating(&l, 9.0, 0.12).max_w(px(SPAN - w - 20.0)).px(px(10.0)).h(px(28.0)).flex().items_center().gap(px(7.0)).whitespace_nowrap().text_size(text::NOTE).line_height(px(16.0)).shadow(vec![shadow(0.2, 8.0, 2.0)])
                    .child(div().flex_none().max_w(px(NAME)).truncate().font_weight(FontWeight::SEMIBOLD).child(tile.name))
                    .children(doing.map(|d| div().flex_none().text_color(l.soft).child(d)))));
        }
    }
    out.into_any_element()
}

/// Its ground, that comes out of the edge with a short flare as the notch does out of the top of the screen.
fn ground(o: Point<Pixels>, top: f32, foot: f32, wide: f32, l: &Look, window: &mut Window) {
    let flare = 10.0f32.min(wide * 0.6);
    let r = 14.0f32.min(wide - flare);
    let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| (0..=10).map(move |n| { let a = mix(from, to, n as f32 / 10.0).to_radians(); o + point(px(x + r * a.cos()), px(y + r * a.sin())) });
    let points: Vec<Point<Pixels>> = arc(flare, top - flare, flare, 180.0, 90.0).chain(arc(wide - r, top + r, r, 270.0, 360.0))
        .chain(arc(wide - r, foot - r, r, 0.0, 90.0)).chain(arc(flare, foot + flare, flare, 270.0, 180.0)).collect();
    let mut fill = PathBuilder::fill();
    fill.add_polygon(&points, true);
    if let Ok(path) = fill.build() { window.paint_path(path, l.float); }
    let mut edge = PathBuilder::stroke(px(1.0));
    edge.add_polygon(&points, false);
    if let Ok(path) = edge.build() { window.paint_path(path, l.ink.opacity(0.1)); }
}

#[cfg(test)]
mod tests {
    use super::{BASE, BIG, GRID, LEAST, Lens, READABLE, SLOT, plan, tight};
    #[test]
    fn what_is_under_the_pointer_does_not_move_and_nothing_overlaps() {
        for at in [0.0, 40.0, 131.0, 240.0] {
            let lens = Lens::new(at, BASE, 1.0);
            assert_eq!(lens.place(at), at);
            let all: Vec<(f32, f32)> = (0..8).map(|n| n as f32 * SLOT).map(|u| (lens.place(u), lens.place(u + BASE))).collect();
            assert!(all.windows(2).all(|w| w[0].1 < w[1].0), "{all:?}");
            assert!(all.iter().all(|(a, b)| b - a >= BASE - 0.01 && b - a <= BIG + 0.01));
        }
    }
    #[test]
    fn the_wave_is_that_of_the_dock() {
        let lens = Lens::new(BASE / 2.0, BASE, 1.0);
        let wide = |n: f32| lens.place(n * SLOT + BASE) - lens.place(n * SLOT);
        // The one under the pointer is as big as it gets, its neighbours follow it, and past the wave they only make room, all the same.
        assert!((wide(0.0) - BIG).abs() < 0.01);
        assert!(wide(1.0) > BASE * 1.7 && wide(2.0) > BASE * 1.2 && wide(2.0) < wide(1.0));
        assert!((wide(5.0) - BASE).abs() < 0.01 && (lens.place(300.0) - 300.0 - lens.push).abs() < 0.01 && (lens.place(500.0) - 500.0 - lens.push).abs() < 0.01);
        // Closed, nobody has moved.
        assert_eq!(Lens::new(40.0, BASE, 0.0).place(77.0), 77.0);
    }
    #[test]
    fn it_is_only_a_mark_where_the_page_reaches_it() {
        for (page, least) in [(READABLE, 744.0), (GRID, 864.0)] { assert!(tight(least - 1.0, page) && !tight(least, page), "{page}"); }
        // Where the words of the chat leave it room and the templates do not.
        assert!(!tight(800.0, READABLE) && tight(800.0, GRID));
    }
    #[test]
    fn the_groups_go_after_a_line_that_is_only_there_between_two() {
        let both = plan(3, 2, 600.0);
        assert!(both.line.is_some_and(|y| both.spots[2] < y && y < both.spots[3]) && both.unit == 1.0 && both.more == 0);
        assert!(both.spots[3] - both.spots[2] > both.spots[1] - both.spots[0]);
        assert!(plan(3, 0, 600.0).line.is_none() && plan(0, 2, 600.0).line.is_none() && plan(0, 0, 600.0).spots.is_empty());
    }
    #[test]
    fn with_more_than_fit_they_shrink_and_then_the_rest_are_counted() {
        let many = plan(14, 3, 420.0);
        assert!(many.unit < 1.0 && many.more == 0 && many.tall <= 420.5);
        let crowd = plan(60, 9, 420.0);
        assert!(crowd.unit >= LEAST && crowd.tall <= 420.5 && crowd.agents + crowd.groups + crowd.more == 69);
        assert!(crowd.agents > crowd.groups && crowd.groups > 0 && crowd.spots.len() == crowd.agents + crowd.groups + 1);
    }
}
