//! `places`: a map with numbered pins and a list, tied to each other. Pointing at one lights the other; pressing centres the
//! map on it and opens what is known of it. With where the user starts, the way there is drawn too. In the small chat the map is on top; in the big one, beside the list.
use super::{Answer, blocks::Block, frame, map};
use crate::{feel::{Moving, smooth, tap, tint}, look::*, speech::tip::Named as _};
use bruh_core::ui::{Category, Place, Places, Region, call, chart_of, directions};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc, time::Instant};

/// From this width the list goes beside the map.
const WIDE: f32 = 580.0;
const LIST: f32 = 296.0;
/// What the pins leave free on each side of the map, from the top: its buttons are there.
const FREE: [f32; 4] = [48.0, 32.0, 32.0, 32.0];
/// How many show under the map of the small chat before asking for the rest.
const FEW: usize = 5;
const CLOSER: f64 = 2.5;

pub struct State {
    pub data: Rc<Places>,
    hot: Option<usize>,
    focus: Option<usize>,
    all: bool,
    since: Option<Instant>,
    /// Where the camera is over the whole picture (its middle and how close), and how much the near photo shows.
    camera: [Moving; 3],
    sharp: Moving,
    width: Rc<Cell<f32>>,
    scroll: ScrollHandle,
    /// The points of the places that have one, and which place each is.
    at: Rc<Vec<(f64, f64)>>,
    of: Vec<usize>,
    /// Everything the map has to hold: the places, where the user starts and the way. The new one waits for its picture.
    held: Rc<Vec<(f64, f64)>>,
    walk: bool,
    /// How much of the way is drawn, and which one it is.
    drawn: Moving,
    line: Option<Rc<Vec<(f64, f64)>>>,
}
impl State {
    pub fn new(data: Places) -> State {
        let found: Vec<(usize, (f64, f64))> = data.places.iter().enumerate().filter_map(|(i, p)| Some((i, p.at?))).collect();
        let at: Rc<Vec<(f64, f64)>> = Rc::new(found.iter().map(|f| f.1).collect());
        State { walk: data.walk, held: at.clone(), drawn: Moving::new(1.0), line: None, data: Rc::new(data), hot: None, focus: None, all: false, since: None, camera: [Moving::new(0.5), Moving::new(0.5), Moving::new(1.0)], sharp: Moving::new(0.0), width: Default::default(), scroll: ScrollHandle::new(), at, of: found.iter().map(|f| f.0).collect() }
    }
    /// Which place the pin `n` is.
    fn pinned(&self, place: usize) -> Option<usize> { self.of.iter().position(|&i| i == place) }
}

/// The state of the block `at`, for what is pressed or pointed at.
fn of(a: &mut Answer, at: usize) -> Option<&mut State> { match a.blocks.get_mut(at) { Some(Block::Places(s)) => Some(s), _ => None } }
fn point_at(at: usize, place: usize, cx: &mut Context<Answer>) -> impl Fn(&bool, &mut Window, &mut App) + 'static + use<> {
    let me = cx.entity();
    move |on: &bool, _, cx| me.update(cx, |a, cx| if let Some(s) = of(a, at) {
        let hot = if *on { Some(place) } else { s.hot.filter(|&h| h != place) };
        if s.hot != hot { s.hot = hot; cx.notify(); }
    })
}
/// Presses a place: the map goes to it, and pressed again it shows them all.
pub(super) fn focus(a: &mut Answer, at: usize, place: Option<usize>, scroll: bool, cx: &mut Context<Answer>) {
    let Some(s) = of(a, at) else { return };
    s.focus = if s.focus == place { None } else { place };
    if let Some(i) = s.focus {
        if i >= FEW { s.all = true; }
        if scroll { s.scroll.scroll_to_item(i); }
    }
    cx.notify();
}

/// The map over the whole window, looking at the same.
pub(super) fn enlarge(a: &mut Answer, at: usize, window: &mut Window, cx: &mut Context<Answer>) {
    let Some(s) = of(a, at) else { return };
    let (data, focus, walk) = (s.data.clone(), s.focus, s.walk);
    window.defer(cx, move |window, cx| {
        let atlas = cx.new(|cx| super::atlas::Atlas::new(data, focus, walk, window, cx));
        super::shelf(cx).over = Some(super::Over::Map(atlas));
        cx.refresh_windows();
    });
}
pub fn card(at: usize, state: &mut State, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let shown = frame::arrive(&mut state.since, window, cx);
    let data = state.data.clone();
    // Before it has been measured, a guess from the window: the small chat is narrow.
    let kept = state.width.get();
    let width = if kept > 0.0 { kept } else { (f32::from(window.viewport_size().width) - 80.0).min(640.0) };
    let count = data.places.len();
    // One place alone would leave the column of the list empty: its map takes the whole width.
    let wide = width >= WIDE && !state.at.is_empty() && count > 1;
    let measure = { let (place, me) = (state.width.clone(), cx.entity()); canvas(move |b, window, cx| {
        let w = f32::from(b.size.width);
        if (place.get() - w).abs() > 0.5 { place.set(w); window.defer(cx, move |_, cx| me.update(cx, |_, cx| cx.notify())); }
    }, |_, _, _, _| {}).w_full().h(px(0.0)).mb(px(-8.0)) };
    let rows = if wide || state.all { count } else { count.min(FEW) };
    let room = if wide { LIST } else { width } - 12.0 - 29.0;
    let list: Vec<AnyElement> = (0..rows).map(|i| row(at, i, &data.places[i], count == 1, room, state, l, window, cx)).collect();
    let body = if wide {
        let high = 340.0f32;
        div().flex().gap(px(8.0))
            .child(div().id(("places-list", at)).w(px(LIST)).flex_none().h(px(high)).overflow_y_scroll().track_scroll(&state.scroll).flex().flex_col().gap(px(2.0)).children(list))
            .child(div().flex_1().min_w_0().child(view(at, state, width - LIST - 8.0, high, window, cx)))
    } else {
        let top = (!state.at.is_empty()).then(|| view(at, state, width, if width >= WIDE { 230.0 } else { 200.0 }, window, cx));
        let more = (count > FEW).then(|| {
            let words = if state.all { t!("Ver menos").to_owned() } else { tf!("Ver los {count} sitios", count = count) };
            tap(("places-more", at), move |p, _, _| div().w_full().h(px(28.0)).flex().items_center().justify_center().rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.05 * p.light)).text_size(px(11.5 * p.scale)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(words.clone()))
                .w_full().h(px(28.0)).on_click(cx.listener(move |a, _, _, cx| { if let Some(s) = of(a, at) { s.all = !s.all; cx.notify(); } }))
        });
        div().flex().flex_col().gap(px(6.0)).children(top).child(div().flex().flex_col().gap(px(2.0)).children(list)).children(more)
    };
    let counted = if count == 1 { t!("1 sitio").to_owned() } else { tf!("{count} sitios", count = count) };
    div().w_full().opacity(shown).mt(px((1.0 - shown) * 8.0)).child(frame::shell(l).children(frame::head(data.title.as_deref(), counted, l)).child(measure).child(body)).into_any_element()
}

/// The number of a row, in the colour of its pin. One that is not on the map has no pin, and says so without colour.
fn badge(place: usize, pinned: bool, l: Look) -> Div { map::mark(place, 20.0).when(!pinned, |d| d.bg(l.ink.opacity(0.1)).text_color(l.ink)) }
#[allow(clippy::too_many_arguments)]
fn row(at: usize, i: usize, place: &Place, alone: bool, room: f32, state: &State, l: Look, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let on = state.hot == Some(i) || state.focus == Some(i);
    let meta: Vec<String> = [place.price.clone(), place.category.filter(|c| *c != Category::Other).map(|c| c.label().to_owned())].into_iter().flatten().collect();
    let stars = frame::rating(place.rating, place.reviews, l);
    let dotted = !meta.is_empty();
    let open = alone || state.focus == Some(i);
    let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let now = place.week.as_ref().zip(place.utc).map(|(w, utc)| w.open(utc, clock));
    let known = now.is_some();
    let more = place.image.is_some() || place.week.is_some() || place.address.is_some();
    let line = |words: String| div().w_full().truncate().text_size(px(11.5)).line_height(px(15.0)).text_color(l.soft).child(words);
    let way = directions(place.at, &place.name, place.address.as_deref(), cfg!(windows));
    let phone = place.phone.as_deref().and_then(call);
    let web = place.url.clone();
    let key = at * 100 + i;
    let go = |url: String| move |_: &mut Window, cx: &mut App| cx.open_url(&url);
    let buttons = div().flex().flex_wrap().gap(px(5.0)).pt(px(4.0))
        .children(way.map(|u| frame::action(("way", key), "arrow.triangle.turn.up.right.diamond", t!("Cómo llegar"), cx, go(u))))
        .children(phone.map(|u| { let number = place.phone.clone().unwrap_or_default(); frame::action(("call", key), "phone.fill", t!("Llamar"), cx, go(u)).says(number, "") }))
        .children(web.map(|u| { let host = u.split('/').nth(2).unwrap_or_default().to_owned(); frame::action(("web", key), "globe", t!("Web"), cx, go(u)).says(host, "") }));
    let words = div().flex_1().min_w_0().flex().flex_col()
        .child(div().w_full().truncate().text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::SEMIBOLD).child(place.name.clone()))
        .when(stars.is_some() || dotted, |d| d.child(div().flex().flex_wrap().items_center().gap(px(4.0)).text_size(px(11.5)).line_height(px(15.0)).text_color(l.soft)
            .children(stars.map(|s| s.when(dotted, |s| s.child("·")))).children(meta.iter().enumerate().map(|(n, m)| div().flex_none().when(n > 0, |d| d.child(format!("· {m}"))).when(n == 0, |d| d.child(m.clone()))))))
        .when(!open, |d| d.children(place.address.clone().map(line)))
        // What is known of its timetable says more than the words of a model.
        .children(now.map(|(on, words)| div().w_full().flex().items_center().gap(px(5.0)).text_size(px(11.5)).line_height(px(16.0))
            .child(div().flex_none().size(px(6.0)).rounded_full().bg(if on { l.good } else { l.faint })).child(div().min_w_0().truncate().child(words))))
        .when(!known, |d| d.children(place.hours.clone().map(line)))
        .children(place.note.clone().map(|n| div().w_full().pt(px(2.0)).line_clamp(2).text_size(px(11.5)).line_height(px(15.0)).child(n)));
    let icon = place.category.unwrap_or(Category::Other).symbol();
    let (pinned, chosen) = (place.at.is_some(), state.focus == Some(i));
    // Under the pointer it lights in the ink of the text; pressed, in the colour of its pin.
    let light = crate::feel::follow(("place-light", key), if on { 0.05 } else { 0.0 }, smooth(0.18), window, cx);
    let tone = crate::feel::follow(("place-tone", key), if chosen { 1.0 } else { 0.0 }, smooth(0.22), window, cx);
    let ground = if pinned { map::accent(i).opacity(if l.paper.l < 0.5 { 0.16 } else { 0.1 }) } else { l.ink.opacity(0.08) };
    div().id(("place", key)).role(Role::Button).aria_label(place.name.clone()).aria_selected(chosen).w_full().flex().flex_col().px(px(6.0)).py(px(7.0)).rounded(crate::look::corner::ROW).cursor_pointer()
        .bg(tint(l.ink.opacity(light), ground, tone))
        .on_hover(point_at(at, i, cx))
        .on_click(cx.listener(move |a, _, _, cx| focus(a, at, Some(i), false, cx)))
        .child(div().w_full().flex().items_start().gap(px(9.0)).child(badge(i, pinned, l)).child(words)
            .when(!open, |d| d.children(place.image.clone().map(|u| frame::thumb(&u, 44.0, 44.0, 9.0, icon, cx)))))
        .when(more, |d| { let place = place.clone(); d.child(drawer(("place-more", key), open, move |_, cx| sheet(&place, room, icon, clock, l, cx))) })
        // The buttons have the whole width, so they stay in one line.
        .child(buttons.pl(px(29.0)))
        .into_any_element()
}

/// What is known of a place, open under its row: its photo, where it is and its whole timetable.
fn sheet(place: &Place, room: f32, icon: &'static str, clock: i64, l: Look, cx: &mut App) -> AnyElement {
    // With room, the words go beside the photo.
    let beside = room >= 420.0 && place.image.is_some();
    let wide = if beside { 240.0 } else { room.clamp(120.0, 420.0) };
    let days = place.week.as_ref().map(|w| w.lines(place.utc.map(|utc| (utc, clock)))).unwrap_or_default();
    let words = div().flex_1().min_w_0().flex().flex_col().gap(px(7.0))
        .children(place.address.clone().map(|a| div().w_full().text_color(l.soft).child(a)))
        .when(!days.is_empty(), |d| d.child(div().w_full().flex().flex_col().gap(px(1.0)).children(days.into_iter().map(|(day, hours, today)| {
            div().w_full().flex().gap(px(8.0)).text_color(if today { l.ink } else { l.soft }).when(today, |d| d.font_weight(FontWeight::SEMIBOLD))
                .child(div().flex_none().w(px(58.0)).child(day)).child(div().flex_1().min_w_0().font_features(frame::tabular()).child(hours))
        }))));
    div().w_full().pl(px(29.0)).pt(px(6.0)).flex().map(|d| if beside { d.gap(px(14.0)) } else { d.flex_col().gap(px(7.0)) }).text_size(px(11.5)).line_height(px(16.0))
        .children(place.image.as_ref().map(|u| frame::thumb(u, wide, if beside { 140.0 } else { (wide * 0.5).min(170.0) }, 9.0, icon, cx)))
        .child(words)
        .into_any_element()
}

/// The first `share` of a line, by its length.
fn first(line: &[(f32, f32)], share: f32) -> Vec<(f32, f32)> {
    let long = |w: &[(f32, f32)]| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
    let mut left = line.windows(2).map(long).sum::<f32>() * share.clamp(0.0, 1.0);
    let mut out = vec![];
    for w in line.windows(2) {
        if out.is_empty() { out.push(w[0]); }
        let l = long(w);
        if l >= left { if l > 0.0 { let t = left / l; out.push((w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t)); } break; }
        out.push(w[1]);
        left -= l;
    }
    out
}

/// Where a point of the whole picture falls in the box, seen by the camera (all from 0 to 1).
fn seen(p: (f32, f32), camera: [f32; 3]) -> (f32, f32) { ((p.0 - camera[0]) * camera[2] + 0.5, (p.1 - camera[1]) * camera[2] + 0.5) }

/// The strip for the origin label. Leave the start of the route visible even when
/// there isn't enough space on the opposite side of the dot.
fn origin_label((x, y): (f32, f32), (tx, ty): (f32, f32), wide: f32, high: f32) -> (f32, f32, f32) {
    let width = (wide - 8.0).clamp(0.0, 150.0);
    let side = if tx >= x { x - 12.0 - width } else { x + 12.0 };
    if side >= 4.0 && side + width <= wide - 4.0 { return (side, y - 9.0, width); }
    // Nearly horizontal departures can wobble by a pixel as the map loads.
    // Keep the label towards the nearest edge, leaving the centre for turns.
    let prefer_above = if (ty - y).abs() < 4.0 { y < high / 2.0 } else { ty > y };
    let above = y >= 33.0 && (prefer_above || y + 33.0 > high);
    let left = (x - width / 2.0).clamp(4.0, (wide - width - 4.0).max(4.0));
    (left, if above { y - 30.0 } else { y + 12.0 }, width)
}

/// What floats over the map keeps its presses: the ground under it would open the large one as well.
fn hold(_: &MouseDownEvent, _: &mut Window, cx: &mut App) { cx.stop_propagation(); }
/// The map itself: the photo or the drawing, and the pins over it.
fn view(at: usize, state: &mut State, wide: f32, high: f32, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let dark = l.paper.l < 0.5;
    let still = cx.reduce_motion();
    let me = cx.entity_id();
    // The photo is asked in steps of width, so dragging the window does not ask for one at every point.
    let asked = ((wide / 40.0).round() * 40.0).max(200.0);
    // The way is the one to the place that is pressed, or to the first.
    let from = state.data.from.clone().filter(|_| cfg!(target_os = "macos"));
    let toward = state.focus.and_then(|i| state.pinned(i)).or((!state.at.is_empty()).then_some(0));
    let to = toward.map(|n| state.at[n]);
    let road = from.as_ref().zip(to).map(|(f, to)| map::road(f.1, to, state.walk, me, cx));
    let trail = map::trail(toward.map_or(0, |n| state.of[n]), dark);
    if let Some(f) = &from {
        let line = match &road { Some(map::Road::Found { points, .. }) => Some(points.clone()), _ => None };
        let all: Vec<(f64, f64)> = state.at.iter().copied().chain([f.1]).chain(line.iter().flat_map(|l| l.iter().copied())).collect();
        if *state.held != all {
            let all = Rc::new(all);
            // What is seen stays until the new picture is there: a map that blinks while it is worked out tells nothing.
            let ready = map::frame(&all, asked, high, FREE).is_none_or(|r| map::picture(r, asked, high, dark, &all, me, cx).is_some());
            if ready || state.held.len() == state.at.len() { state.held = all; if still { state.drawn.jump(1.0) } else if line.is_some() { state.drawn.jump(0.0) } state.line = line; }
        }
        if !still && state.drawn.goal() < 1.0 { state.drawn.ease(1.0, 0.8, crate::feel::ease_in_out); }
        if state.drawn.moving() { window.request_animation_frame(); }
    }
    let held = state.held.clone();
    let region = map::frame(&held, asked, high, FREE).unwrap_or(Region { lat: 0.0, lon: 0.0, lat_span: 1.0, lon_span: 1.0 });
    let whole = map::picture(region, asked, high, dark, &held, me, cx);
    let points: Vec<(f32, f32)> = whole.as_ref().map_or_else(|| held.iter().map(|&p| region.place(p)).collect(), |p| p.points.to_vec());
    // With a way drawn it is seen whole.
    let target = state.focus.and_then(|i| state.pinned(i)).filter(|_| from.is_none());
    // As near as it goes without showing past the edge of the picture.
    let edge = 0.5 / CLOSER as f32;
    let goal = target.and_then(|n| points.get(n)).map_or([0.5, 0.5, 1.0], |p| [p.0.clamp(edge, 1.0 - edge), p.1.clamp(edge, 1.0 - edge), CLOSER as f32]);
    for (m, g) in state.camera.iter_mut().zip(goal) { if still { m.jump(g) } else { m.to(g, smooth(0.45)) } }
    let camera = [state.camera[0].value(), state.camera[1].value(), state.camera[2].value()];
    let moving = state.camera.iter().any(Moving::moving);
    // Once there, a photo taken from near takes the place of the stretched one.
    let near = target.map(|n| region.closer(state.at[n], CLOSER));
    let close = near.and_then(|r| map::picture(r, asked, high, dark, &state.at, me, cx));
    let ready = close.is_some() && !moving;
    if still { state.sharp.jump(if ready { 1.0 } else { 0.0 }) } else if ready { state.sharp.ease(1.0, 0.2, crate::feel::ease_out) } else { state.sharp.jump(0.0) }
    let sharp = state.sharp.value();
    if moving || state.sharp.moving() { window.request_animation_frame(); }
    let settled = ready && sharp >= 0.99;
    let paint = {
        let whole = whole.clone();
        move |b: Bounds<Pixels>, _: (), window: &mut Window, cx: &mut App| {
            let size = (f32::from(b.size.width), f32::from(b.size.height));
            let corners = Corners::all(px(9.0));
            // A photo made for a slightly other width fills the box and loses a little at its sides.
            let fill = (size.0 / asked).max(size.1 / high);
            let (full, pad) = ((asked * fill, high * fill), ((size.0 - asked * fill) / 2.0, (size.1 - high * fill) / 2.0));
            let origin = seen((0.0, 0.0), camera);
            let over = Bounds::new(b.origin + point(px(pad.0 + origin.0 * full.0), px(pad.1 + origin.1 * full.1)), gpui::size(px(full.0 * camera[2]), px(full.1 * camera[2])));
            match &whole {
                Some(p) => { if !settled { let _ = window.paint_image(b, over, corners, p.image.clone(), 0, false); } }
                None => map::schematic(b, region, camera[2], |at| seen(region.place(at), camera), l, window, cx),
            }
        }
    };
    let near_photo = close.as_ref().filter(|_| sharp > 0.0).map(|p| img(p.image.clone()).absolute().inset_0().size_full().object_fit(ObjectFit::Cover).rounded(px(9.0)).opacity(sharp));
    // Where each pin is now, in the box.
    let fill = (wide / asked).max(1.0);
    let pins: Vec<(usize, f32, f32)> = state.of.iter().enumerate().filter_map(|(n, &i)| {
        let p = match (&close, settled) { (Some(c), true) => *c.points.get(n)?, _ => seen(*points.get(n)?, camera) };
        // A photo may be a little wider than the box; the drawing is the box itself.
        let (across, down) = if whole.is_some() { (asked * fill, high * fill) } else { (wide, high) };
        let (x, y) = ((p.0 - 0.5) * across + wide / 2.0, (p.1 - 0.5) * down + high / 2.0);
        (x > -4.0 && x < wide + 4.0 && y > -4.0 && y < high + 4.0).then_some((i, x, y))
    }).collect();
    let place = |p: (f32, f32)| { let (across, down) = if whole.is_some() { (asked * fill, high * fill) } else { (wide, high) }; ((p.0 - 0.5) * across + wide / 2.0, (p.1 - 0.5) * down + high / 2.0) };
    let line: Vec<(f32, f32)> = if state.line.is_some() { points.iter().skip(state.at.len() + 1).map(|&p| place(p)).collect() } else { vec![] };
    let begin = from.as_ref().and_then(|_| points.get(state.at.len())).map(|&p| place(p));
    // Use the full path before animating it, so the name doesn't jump during the reveal.
    let depart = begin.and_then(|(x, y)| line.iter().copied().find(|p| (p.0 - x).hypot(p.1 - y) >= 14.0))
        .or_else(|| toward.and_then(|n| points.get(n)).map(|&p| place(p)));
    let line = first(&line, state.drawn.value());
    let trace = (line.len() > 1).then(|| canvas(|_, _, _| (), move |b, _, window, _| window.with_content_mask(Some(ContentMask { bounds: b, ..Default::default() }), |window| {
        // Its own edge of paper keeps it apart from the streets.
        for (thick, colour) in [(8.0, l.paper), (4.5, trail)] {
            let mut path = PathBuilder::stroke(px(thick));
            for (n, p) in line.iter().enumerate() { let p = b.origin + point(px(p.0), px(p.1)); if n == 0 { path.move_to(p) } else { path.line_to(p) } }
            if let Ok(path) = path.build() { window.paint_path(path, colour); }
        }
    })).absolute().inset_0().size_full());
    // The time goes to the corner where nothing is, and the name of the start takes room at its left.
    let taken = |low: bool| pins.iter().map(|p| (p.1, p.2)).chain(begin.map(|(x, y)| (x - 130.0, y))).any(|(x, y)| x < wide.min(210.0) && if low { y > high - 54.0 } else { y < 54.0 });
    let low = !taken(true) || taken(false);
    let start = from.as_ref().and_then(|f| {
        let (x, y) = begin?;
        let (left, top, width) = origin_label((x, y), depart.unwrap_or((wide / 2.0, high / 2.0)), wide, high);
        Some(div().absolute().left(px(x - 7.0)).top(px(y - 7.0)).size(px(14.0)).rounded_full().bg(white()).border(px(4.0)).border_color(trail).shadow(vec![shadow(0.3, 3.0, 1.0)])
            .child(div().absolute().left(px(left - x + 3.0)).top(px(top - y + 3.0)).w(px(width)).flex()
                .map(|d| if left > x { d } else if left + width < x { d.justify_end() } else { d.justify_center() })
                .child(div().min_w_0().h(px(18.0)).px(px(6.0)).flex().items_center().rounded(crate::look::corner::SMALL).bg(l.paper.opacity(0.92)).text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap()
                    .child(div().truncate().child(f.0.clone())))))
    });
    let told = road.map(|road| {
        let walk = state.walk;
        let words = match road { map::Road::Found { meters, seconds, .. } => map::told(meters, seconds), map::Road::Coming => t!("Buscando la ruta…").into(), map::Road::None => t!("Sin ruta").into() };
        let way = |on: bool, id: &'static str, icon: &'static str, says: &'static str| tap((id, at), move |p, _, _| div().size_full().flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(if on { 0.14 } else { 0.08 * p.light })).child(glyph(icon, 14.0 * p.scale, if on { l.ink } else { l.soft })))
            .size(px(24.0)).says(says, "").aria_label(says);
        map::plate(l).on_mouse_down(MouseButton::Left, hold).absolute().left(px(6.0)).map(|d| if low { d.bottom(px(6.0)) } else { d.top(px(6.0)) }).h(px(30.0)).pl(px(2.0)).pr(px(11.0)).gap(px(2.0)).rounded(crate::look::corner::TILE)
            .child(way(!walk, "by-car", "car", t!("En coche")).on_click(cx.listener(move |a, _, _, cx| if let Some(s) = of(a, at) { s.walk = false; cx.notify() })))
            .child(way(walk, "on-foot", "footprints", t!("A pie")).on_click(cx.listener(move |a, _, _, cx| if let Some(s) = of(a, at) { s.walk = true; cx.notify() })))
            .child(div().pl(px(5.0)).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).font_features(frame::tabular()).child(words))
    });
    // The chosen one is drawn over the others, and the one under the pointer over all.
    let mut order: Vec<usize> = (0..pins.len()).collect();
    order.sort_by_key(|&k| (state.hot == Some(pins[k].0), state.focus == Some(pins[k].0)));
    let pins = order.into_iter().map(|k| {
        let (i, x, y) = pins[k];
        let (hot, chosen) = (state.hot == Some(i), state.focus == Some(i));
        let side = crate::feel::follow(("pin-size", at * 100 + i), if chosen { 30.0 } else if hot { 28.0 } else { 23.0 }, crate::feel::snappy(0.25), window, cx);
        let ring = crate::feel::follow(("pin-ring", at * 100 + i), if chosen { 1.0 } else { 0.0 }, smooth(0.22), window, cx);
        let name: SharedString = state.data.places[i].name.clone().into();
        map::pin(i, side, ring).id(("pin", at * 100 + i)).absolute().left(px(x - side / 2.0)).top(px(y - side / 2.0))
            .role(Role::Button).aria_label(name.clone()).aria_selected(chosen).says(name, "")
            .on_mouse_down(MouseButton::Left, hold)
            .on_hover(point_at(at, i, cx))
            .on_click(cx.listener(move |a, _, _, cx| focus(a, at, Some(i), true, cx)))
    }).collect::<Vec<_>>();
    let app = chart_of(from.as_ref().map(|f| f.1), state.focus.or(from.is_some().then(|| state.of.first().copied()).flatten()).or((state.of.len() == 1).then(|| state.of[0])).and_then(|i| Some((state.data.places[i].at?, state.data.places[i].name.as_str()))), state.walk, region, cfg!(windows));
    let corner = |id: &'static str, icon: &'static str, says: &'static str| tap((id, at), move |p, _, _| map::plate(l).size(px(26.0 * p.scale)).justify_center().rounded(crate::look::corner::BUTTON)
        .child(glyph(icon, 14.0 * p.scale, tint(l.soft, l.ink, p.light)))).size(px(26.0)).says(says, "").aria_label(says);
    let corners = div().absolute().top(px(6.0)).right(px(6.0)).flex().gap(px(4.0)).on_mouse_down(MouseButton::Left, hold);
    let leave = [corner("places-app", "external-link", super::atlas::maps()).on_click(move |_, _, cx| cx.open_url(&app)), corner("places-large", "maximize-2", t!("Agrandar el mapa")).on_click(cx.listener(move |a, _, window, cx| enlarge(a, at, window, cx)))];
    let back = state.focus.is_some().then(|| {
        div().child(tap(("places-all", at), move |p, _, _| {
            map::plate(l).h(px(26.0 * p.scale)).px(px(9.0 * p.scale)).gap(px(4.0)).rounded(crate::look::corner::BUTTON).text_size(px(11.0 * p.scale)).font_weight(FontWeight::SEMIBOLD)
                .child(glyph("arrow.down.right.and.arrow.up.left", 12.0, l.ink)).child(t!("Ver todos"))
        }).h(px(26.0)).on_click(cx.listener(move |a, _, _, cx| focus(a, at, None, false, cx))))
    });
    div().id(("map", at)).relative().w_full().h(px(high)).rounded(px(9.0)).overflow_hidden().aria_label(tf!("Mapa con {} sitios", state.at.len()))
        .child(canvas(|_, _, _| (), paint).size_full()).children(near_photo)
        .child(div().absolute().inset_0().rounded(px(9.0)).border_1().border_color(l.ink.opacity(0.08)))
        .children(trace)
        // The map itself, under its pins: a press sees it large.
        .child(div().id(("map-ground", at)).absolute().inset_0().cursor_pointer().on_click(cx.listener(move |a, _, window, cx| enlarge(a, at, window, cx))))
        .children(start).children(pins).child(corners.children(back).children(leave)).children(told).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{State, first, origin_label, seen};
    #[test]
    fn the_origin_leaves_room_for_the_first_turn() {
        let (x, y, w) = origin_label((115.0, 162.0), (145.0, 163.0), 344.0, 200.0);
        assert!(x >= 0.0 && x + w < 344.0 && y > 163.0 && y + 18.0 < 200.0);
        let (x, y, w) = origin_label((225.0, 50.0), (205.0, 52.0), 310.0, 200.0);
        assert!(x >= 0.0 && x + w < 310.0 && y + 18.0 < 50.0);
        let (x, _, w) = origin_label((300.0, 90.0), (350.0, 91.0), 600.0, 200.0);
        assert!(x + w < 300.0);
    }
    #[test]
    fn a_line_grows_from_its_start() {
        let l = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        assert_eq!(first(&l, 0.25), [(0.0, 0.0), (5.0, 0.0)]);
        assert_eq!(first(&l, 0.75), [(0.0, 0.0), (10.0, 0.0), (10.0, 5.0)]);
        assert_eq!(first(&l, 1.0), l);
        assert!(first(&[], 0.5).is_empty());
    }
    use bruh_core::ui::{Ui, read};
    #[test]
    fn only_places_with_a_point_are_pinned_and_numbers_stay() {
        let Ui::Places(p) = read("places", r#"{"places":[{"name":"a"},{"name":"b","lat":1,"lon":2},{"name":"c","lat":3,"lon":4}]}"#).unwrap() else { panic!() };
        let s = State::new(p);
        assert_eq!((s.of.clone(), s.pinned(0), s.pinned(2)), (vec![1, 2], None, Some(1)));
    }
    #[test]
    fn the_camera_keeps_what_it_looks_at_in_the_middle() {
        assert_eq!(seen((0.3, 0.7), [0.3, 0.7, 3.0]), (0.5, 0.5));
        let p = seen((0.2, 0.9), [0.5, 0.5, 1.0]);
        assert!((p.0 - 0.2).abs() < 1e-6 && (p.1 - 0.9).abs() < 1e-6);
    }
}
