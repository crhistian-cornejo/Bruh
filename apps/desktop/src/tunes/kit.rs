//! The controls of the player: always white over the light of the cover, and the few of the panel under it.
use crate::speech::tip::Named as _;
use super::{art::white_a, glyphs::{self, Mark}, now::Now};
use crate::{feel::{self, Moving, mix}, look::{Look, glyph}, room::Room};
use bruh_system::music::{Control, Music};
use gpui::{prelude::*, *};
use gpui_component::{Sizable, switch::Switch};
use std::{cell::RefCell, rc::Rc, time::Instant};

pub const QUOTE: Mark = Mark::Icon("lyrics");
pub type Act = WeakEntity<Room>;
/// Does something with the music and draws again.
pub fn order(room: &Act, cx: &mut App, what: impl FnOnce(&mut Music)) {
    let _ = room.update(cx, |room, cx| { if let Some(m) = &mut room.music { what(m); } cx.notify(); });
}
pub fn key(id: &ElementId, part: &str) -> ElementId { ElementId::Name(format!("{id}-{part}").into()) }

/// Down and back up, as `.symbolEffect(.bounce.down)` at 1.7 times its speed.
fn bounce(since: f32) -> f32 { if since >= 0.32 { 1.0 } else { 1.0 - 0.2 * (since / 0.32 * std::f32::consts::PI).sin() } }

/// A round button over the light of the cover, white unless it is told its ink.
#[derive(Clone)]
pub struct Scene { pub title: &'static str, pub mark: Mark, pub size: f32, pub active: bool, pub solid: bool, pub disabled: bool, pub ink: Hsla }
impl Scene {
    pub fn new(title: &'static str, mark: Mark, size: f32) -> Scene { Scene { title, mark, size, active: false, solid: false, disabled: false, ink: white() } }
    pub fn ink(mut self, ink: Hsla) -> Scene { self.ink = ink; self }
    pub fn active(mut self, on: bool) -> Scene { self.active = on; self }
    pub fn disabled(mut self, on: bool) -> Scene { self.disabled = on; self }
    pub fn side(&self) -> f32 { self.size * if self.solid { 2.0 } else { 5.0 / 3.0 } }
    pub fn show(self, id: impl Into<ElementId>, window: &mut Window, cx: &mut App, run: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
        let id = id.into();
        let tapped = window.use_keyed_state(key(&id, "tapped"), cx, |_, _| None::<Instant>);
        let (s, side, seen) = (self.clone(), self.side(), tapped.clone());
        let face = move |p: feel::Press, window: &mut Window, cx: &mut App| {
            let since = seen.read(cx).map_or(1.0, |t| t.elapsed().as_secs_f32());
            if since < 0.32 { window.request_animation_frame(); }
            let light = if s.disabled { 0.0 } else { p.light };
            let back = if s.solid { mix(0.94, 1.0, light) } else { mix(if s.active { 0.14 } else { 0.0 }, 0.18, light) };
            let ink = if s.solid { if s.ink.l > 0.5 { black().opacity(0.85) } else { white() } } else { s.ink.opacity(if s.active { 1.0 } else { mix(0.78, 1.0, light) }) };
            div().size(px(side * p.scale)).flex().items_center().justify_center().rounded_full().bg(s.ink.opacity(back))
                .child(glyphs::mark(s.mark, s.size * p.scale * bounce(since), ink))
        };
        let title = self.title;
        let button = feel::tap(id, face).size(px(side)).aria_label(title).says(title, "");
        if self.disabled { return button.opacity(0.5).cursor_default().into_any_element() }
        button.on_click(move |_, window, cx| {
            if !cx.reduce_motion() { tapped.update(cx, |t, cx| { *t = Some(Instant::now()); cx.notify(); }); }
            run(window, cx)
        }).into_any_element()
    }
}

/// Back, play and forward.
pub fn transport(prefix: &str, now: &Now, size: f32, room: &Act, window: &mut Window, cx: &mut App) -> Div {
    let playing = now.playing();
    let mut play = Scene::new(if playing { t!("Pausar") } else { t!("Reproducir") }, if playing { Mark::Pause } else { Mark::Play }, size * 1.05);
    play.solid = true;
    play.ink = now.ink;
    let make = |name: &str, scene: Scene, command: Control, window: &mut Window, cx: &mut App| {
        let room = room.clone();
        scene.show(SharedString::from(format!("{prefix}-{name}")), window, cx, move |_, cx| order(&room, cx, |m| m.control(command)))
    };
    let back = make("back", Scene::new(t!("Anterior"), Mark::Back, size).ink(now.ink), Control::Previous, window, cx);
    let toggle = make("play", play, Control::Toggle, window, cx);
    let next = make("next", Scene::new(t!("Siguiente"), Mark::Forward, size).ink(now.ink), Control::Next, window, cx);
    div().flex().items_center().justify_center().gap(px(size * 0.4)).child(back).child(toggle).child(next)
}

// MARK: Words that change

struct Swap<T> { now: T, old: Option<T>, at: Moving }
/// Shows a value and, when it changes, lets the old one go out while the new one comes in.
pub fn swap<T: Clone + PartialEq + 'static>(id: impl Into<ElementId>, value: T, seconds: f32, window: &mut Window, cx: &mut App, draw: impl Fn(&T) -> AnyElement) -> AnyElement {
    let start = value.clone();
    let state = window.use_keyed_state(id.into(), cx, move |_, _| Swap { now: start, old: None, at: Moving::new(1.0) });
    let still = cx.reduce_motion();
    let (old, t, moving) = state.update(cx, |s, _| {
        if s.now != value {
            s.old = Some(std::mem::replace(&mut s.now, value.clone()));
            s.at = Moving::new(0.0);
            if still { s.at.jump(1.0) } else { s.at.ease(1.0, seconds, feel::ease_in_out) }
        } else { s.now = value.clone(); }
        let (t, moving) = (s.at.value(), s.at.moving());
        if !moving { s.old = None; }
        (s.old.clone(), t, moving)
    });
    if moving { window.request_animation_frame(); }
    let Some(old) = old else { return draw(&value) };
    div().relative().child(div().opacity(t).child(draw(&value))).child(div().absolute().top_0().left_0().w_full().opacity(1.0 - t).child(draw(&old))).into_any_element()
}

/// The title and the artist, white over the light.
pub fn names(id: &'static str, now: &Now, size: f32, centred: bool, window: &mut Window, cx: &mut App) -> Div {
    let words = swap(id, now.heading.clone(), 0.3, window, cx, |(title, detail): &(String, String)| {
        let line = |words: &str| div().w_full().truncate().when(centred, |d| d.text_center()).child(SharedString::from(words.to_owned()));
        div().w_full().flex().flex_col().gap(px(1.0))
            .child(line(title).text_size(px(size)).line_height(px((size * 1.19).round())).font_weight(FontWeight::BOLD).text_color(now.ink))
            .child(line(detail).text_size(px(size * 0.82)).line_height(px((size * 1.02).round())).font_weight(FontWeight::MEDIUM).text_color(now.ink.opacity(0.72)))
            .into_any_element()
    });
    div().w_full().min_w_0().child(words)
}

// MARK: The line of the song

pub fn clock(seconds: f64) -> String {
    let v = if seconds.is_finite() { seconds.max(0.0) as i64 } else { 0 };
    if v < 3600 { format!("{}:{:02}", v / 60, v % 60) } else { format!("{}:{:02}:{:02}", v / 3600, v / 60 % 60, v % 60) }
}

struct Drag { held: Option<f32>, over: bool, grow: Moving }
impl Drag { fn new() -> Drag { Drag { held: None, over: false, grow: Moving::new(0.0) } } }

/// A line that is filled, grows under the pointer and is dragged or pressed anywhere. `release` says where it was left, from 0 to 1, and `live` where it goes
/// while it is held.
struct Bar { part: f32, held: Entity<Drag>, look: Kind, ink: Hsla, enabled: bool, release: Rc<dyn Fn(f32, &mut App)>, live: Option<Rc<dyn Fn(f32, &mut App)>> }
#[derive(Clone, Copy)]
enum Kind { Song(Hsla), Volume }
fn bar(it: Bar) -> impl IntoElement {
    let at = Rc::new(RefCell::new(None::<Hitbox>));
    let put = at.clone();
    canvas(move |b, window, _| *put.borrow_mut() = Some(window.insert_hitbox(b, HitboxBehavior::Normal)), move |b, _, window, cx| {
        let Some(hit) = at.borrow().clone() else { return };
        let still = cx.reduce_motion();
        let (held, over) = { let d = it.held.read(cx); (d.held, d.over) };
        let part = held.unwrap_or(it.part).clamp(0.0, 1.0);
        let lit = it.enabled && (over || held.is_some());
        let (grow, moving) = it.held.update(cx, |d, _| { let goal = if lit { 1.0 } else { 0.0 }; if still { d.grow.jump(goal) } else { d.grow.ease(goal, 0.13, feel::ease_out) } (d.grow.value(), d.grow.moving()) });
        if moving { window.request_animation_frame(); }
        let (w, mid) = (f32::from(b.size.width), b.origin.y + b.size.height / 2.0);
        let line = |width: f32, tall: f32| Bounds::new(point(b.origin.x, mid - px(tall / 2.0)), size(px(width), px(tall)));
        let knob = |window: &mut Window, x: f32, d: f32, alpha: f32| {
            if alpha <= 0.0 { return }
            let k = Bounds::centered_at(point(b.origin.x + px(x), mid), size(px(d), px(d)));
            window.paint_drop_shadows(k, Corners::all(px(d / 2.0)), &[BoxShadow { color: black().opacity(0.3 * alpha), offset: point(px(0.0), px(0.5)), blur_radius: px(3.0), spread_radius: px(0.0), inset: false }]);
            window.paint_quad(fill(k, white_a(alpha)).corner_radii(px(d / 2.0)));
        };
        match it.look {
            Kind::Song(colour) => {
                let tall = mix(4.0, 7.0, grow);
                window.paint_quad(fill(line(w, tall), it.ink.opacity(0.2)).corner_radii(px(tall / 2.0)));
                let done = (w * part).max(4.0);
                window.paint_quad(fill(line(done, tall), linear_gradient(90.0, linear_color_stop(colour.opacity(0.75), 0.0), linear_color_stop(colour, 1.0))).corner_radii(px(tall / 2.0)));
                knob(window, w * part, 12.0, grow);
            }
            Kind::Volume => {
                let dim = if it.enabled { 1.0 } else { 0.4 };
                window.paint_quad(fill(line(w, 4.0), it.ink.opacity(0.2 * dim)).corner_radii(px(2.0)));
                window.paint_quad(fill(line(w * part, 4.0), it.ink.opacity(0.7 * dim)).corner_radii(px(2.0)));
                // The knob of the small slider of the Mac is wider than tall.
                let k = Bounds::centered_at(point(b.origin.x + px(8.0 + (w - 16.0) * part), mid), size(px(16.0), px(11.5)));
                window.paint_drop_shadows(k, Corners::all(px(5.75)), &[BoxShadow { color: black().opacity(0.3 * dim), offset: point(px(0.0), px(0.5)), blur_radius: px(3.0), spread_radius: px(0.0), inset: false }]);
                window.paint_quad(fill(k, white_a(dim)).corner_radii(px(5.75)));
            }
        }
        if !it.enabled { return }
        window.set_cursor_style(CursorStyle::PointingHand, &hit);
        let along = move |p: Point<Pixels>| (f32::from(p.x - b.origin.x) / w.max(1.0)).clamp(0.0, 1.0);
        let (held_a, held_b, held_c, hit_b) = (it.held.clone(), it.held.clone(), it.held.clone(), hit.clone());
        let (live_a, live_b) = (it.live.clone(), it.live.clone());
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || e.button != MouseButton::Left || !hit.is_hovered(window) { return }
            held_a.update(cx, |d, cx| { d.held = Some(along(e.position)); cx.notify(); });
            if let Some(live) = &live_a { live(along(e.position), cx) }
        });
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble { return }
            let over = hit_b.is_hovered(window);
            held_b.update(cx, |d, cx| {
                if d.held.is_some() { d.held = Some(along(e.position)); cx.notify(); }
                if d.over != over { d.over = over; cx.notify(); }
            });
            if held_b.read(cx).held.is_some() && let Some(live) = &live_b { live(along(e.position), cx) }
        });
        let release = it.release.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase != DispatchPhase::Bubble { return }
            let Some(left) = held_c.update(cx, |d, cx| { cx.notify(); d.held.take() }) else { return };
            release(left, cx);
        });
    }).size_full()
}

/// Where the song goes, with what has gone and what is left under it.
pub fn song_line(id: &'static str, now: &Now, colour: Hsla, clocks: bool, room: &Act, window: &mut Window, cx: &mut App) -> Option<Div> {
    let song = now.song.as_ref().filter(|s| s.duration.is_finite() && s.duration > 0.0)?;
    let long = song.duration;
    let held = window.use_keyed_state(id, cx, |_, _| Drag::new());
    let time = held.read(cx).held.map_or_else(|| song.time(), |p| p as f64 * long).clamp(0.0, long);
    let room = room.clone();
    let release: Rc<dyn Fn(f32, &mut App)> = Rc::new(move |part, cx| order(&room, cx, |m| m.seek(part as f64 * long)));
    let line = div().h(px(14.0)).w_full().child(bar(Bar { part: (song.time() / long) as f32, held, look: Kind::Song(colour), ink: now.ink, enabled: true, release, live: None }));
    Some(div().w_full().flex().flex_col().gap(px(4.0)).child(line).when(clocks, |d| d.child(
        div().flex().justify_between().text_size(px(10.5)).line_height(px(13.0)).font_weight(FontWeight::MEDIUM).font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))).text_color(now.ink.opacity(0.7))
            .child(clock(time)).child(format!("−{}", clock(long - time))))))
}

/// The volume of the player. It is heard while it is dragged, not once it is let go.
pub fn loudness(now: &Now, room: &Act, window: &mut Window, cx: &mut App) -> Div {
    let level = now.song.as_ref().and_then(|s| s.volume);
    let held = window.use_keyed_state("volume", cx, |_, _| Drag::new());
    let room = room.clone();
    let set: Rc<dyn Fn(f32, &mut App)> = Rc::new(move |part, cx| order(&room, cx, |m| m.volume((part * 100.0).round() as i32)));
    let (release, live) = (set.clone(), Some(set));
    let line = div().h(px(14.0)).flex_1().min_w(px(40.0)).child(bar(Bar { part: level.unwrap_or(50) as f32 / 100.0, held, look: Kind::Volume, ink: now.ink, enabled: level.is_some(), release, live }));
    div().flex().items_center().gap(px(6.0)).child(glyphs::mark(Mark::Speaker, 16.0, now.ink.opacity(0.6))).child(line).child(glyphs::mark(Mark::SpeakerLoud, 16.0, now.ink.opacity(0.6)))
}

// MARK: Tabs and switches

struct Strip { from: Moving, width: Moving, over: Option<usize>, down: Option<Point<Pixels>>, spots: Vec<Bounds<Pixels>>, placed: bool }
/// A strip of options with a drop that travels to the chosen one. It can be dragged across.
pub fn tabs(id: &'static str, names: &[&'static str], chosen: usize, window: &mut Window, cx: &mut App, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> AnyElement {
    let l = Look::of(cx);
    let count = names.len();
    let state = window.use_keyed_state(id, cx, |_, _| Strip { from: Moving::new(0.0), width: Moving::new(0.0), over: None, down: None, spots: vec![], placed: false });
    let still = cx.reduce_motion();
    // The strip and the drop as the glass of the Mac reads on each paper.
    let (under, drop_ink) = if l.ink.l > 0.5 { (0.097, 0.161) } else { (0.075, 0.105) };
    let pick = Rc::new(pick);
    let (over, spots) = state.read_with(cx, |s, _| (s.over, s.spots.len()));
    let drop = {
        let state = state.clone();
        canvas(|_, _, _| {}, move |b, _, window, cx| {
            let (x, w, moving) = state.update(cx, |s, _| {
                let Some(spot) = s.spots.get(chosen).copied() else { return (0.0, 0.0, false) };
                let (x, w) = (f32::from(spot.origin.x - b.origin.x), f32::from(spot.size.width));
                if !s.placed || still { s.from.jump(x); s.width.jump(w); s.placed = true } else { s.from.to(x, feel::spring(0.2, 0.18)); s.width.to(w, feel::spring(0.2, 0.18)) }
                (s.from.value(), s.width.value(), s.from.moving() || s.width.moving())
            });
            if w > 0.0 { window.paint_quad(fill(Bounds::new(point(b.origin.x + px(x), b.origin.y + px(2.5)), size(px(w), px(26.0))), l.ink.opacity(drop_ink)).corner_radii(px(13.0))); }
            if moving { window.request_animation_frame(); }
        }).absolute().inset_0()
    };
    if spots < count { window.request_animation_frame(); }
    let mut strip = div().id(id).relative().flex().w_full().p(px(2.5)).rounded_full().border_1().border_color(l.ink.opacity(0.075)).bg(l.ink.opacity(under)).child(drop);
    for (i, name) in names.iter().enumerate() {
        let (seen, hover, down, up, pick) = (state.clone(), state.clone(), state.clone(), state.clone(), pick.clone());
        let on = i == chosen;
        strip = strip.child(div().id((id, i)).relative().flex_1().h(px(26.0)).flex().items_center().justify_center().cursor_pointer().text_size(px(12.0))
            .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
            .text_color(l.ink.opacity(if on { 1.0 } else if over == Some(i) { 0.95 } else { 0.65 }))
            .on_hover(move |on, _, cx| hover.update(cx, |s, cx| { if *on { s.over = Some(i) } else if s.over == Some(i) { s.over = None } cx.notify(); }))
            .on_mouse_down(MouseButton::Left, move |e, _, cx| down.update(cx, |s, _| s.down = Some(e.position)))
            .on_mouse_move(move |e, window, cx| {
                // Six points across and the one under the pointer is taken.
                if e.pressed_button != Some(MouseButton::Left) { return }
                let go = up.read(cx).down.is_some_and(|d| f32::from((e.position.x - d.x).abs()) >= 6.0);
                if go && i != chosen { pick(i, window, cx) }
            })
            .child(*name)
            .child(canvas(move |b, _, cx| seen.update(cx, |s, _| { if s.spots.len() < count { s.spots.resize(count, b) } s.spots[i] = b; }), |_, _, _, _| {}).absolute().inset_0()));
    }
    let strip = strip.on_click({ let state = state.clone(); move |e, window, cx| {
        let at = e.position();
        if let Some(i) = state.read(cx).spots.iter().position(|b| b.contains(&at)) && i != chosen { pick(i, window, cx) }
    } });
    strip.into_any_element()
}

/// A row with its words and its switch at the end.
pub fn switch(id: &'static str, icon: Option<&'static str>, words: &'static str, on: bool, help: &'static str, strong: bool, cx: &App, set: impl Fn(bool, &mut App) + 'static) -> AnyElement {
    let l = Look::of(cx);
    let set = Rc::new(set);
    div().id(SharedString::from(format!("row-{id}"))).flex().items_center().gap(px(8.0))
        .when(!help.is_empty(), |d| d.says(help, ""))
        .children(icon.map(|name| glyph(name, 18.0, l.ink)))
        .child(div().flex_1().min_w_0().when(strong, |d| d.font_weight(FontWeight::SEMIBOLD)).when(icon.is_none() && !strong, |d| d.text_color(l.soft)).child(words))
        .child(Switch::new(id).small().checked(on).on_click(move |on, _, cx| set(*on, cx)))
        .into_any_element()
}
/// The box of the panel under the tabs.
pub fn inset(cx: &App) -> Div {
    let ink = Look::of(cx).ink;
    div().w_full().flex().flex_col().p(px(12.0)).rounded(px(17.0)).bg(ink.opacity(0.055)).border_1().border_color(ink.opacity(0.075))
}

#[cfg(test)]
mod tests {
    use super::{bounce, clock};
    #[test]
    fn times_are_written_as_the_players_write_them() {
        assert_eq!((clock(64.9), clock(135.0), clock(-3.0), clock(f64::NAN), clock(3725.0)), ("1:04".into(), "2:15".into(), "0:00".into(), "0:00".into(), "1:02:05".into()));
    }
    #[test]
    fn a_bounce_ends_where_it_began() { assert!(bounce(0.0) == 1.0 && bounce(0.16) < 0.82 && bounce(0.4) == 1.0); }
}
