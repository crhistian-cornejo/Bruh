//! The canvas as `CanvasView.swift` lays it out: the header, the surface and what floats over it.
use super::{handles, inspector, layers, studio::Aim, *};
use crate::{feel::{Tap, tap}, look::*, room::Room, speech::{Edge, tip}};
use std::time::Duration;

pub const HEADER: f32 = crate::sides::geometry::HEAD;

/// The colours of the page of the canvas, and the ones of what floats over it.
#[derive(Clone, Copy)]
pub struct Paint { pub ink: Hsla, pub soft: Hsla, pub line: Hsla, pub card: Hsla, pub dot: Hsla, pub accent: Hsla, /// `windowBackgroundColor` and `controlBackgroundColor`.
    pub ground: Hsla, pub control: Hsla, /// The ink of the window, for what SwiftUI draws.
    pub primary: Hsla }
pub fn paint(cx: &App) -> Paint {
    let l = Look::of(cx);
    let dark = l.paper.l < 0.5;
    let (fill, _) = crate::scenery::main_colours(cx);
    // `Color.accentColor` in the room: the one of the scenery, or the blue of the system without it.
    let accent = if fill == l.ink { Hsla::from(rgb(if dark { 0x0a84ff } else { 0x007aff })) } else { fill };
    // The same paper, ink and lines as the chat beside it, so that the two are one window in every theme.
    Paint { accent, ink: l.ink, soft: l.soft, line: l.line, card: l.card, dot: l.ink.opacity(if dark { 0.13 } else { 0.14 }), ground: l.paper, control: l.float, primary: l.ink }
}

/// `Floating`: what hovers over the canvas.
pub fn floating(radius: f32, cx: &App) -> Div {
    let p = paint(cx);
    div().bg(p.control).rounded(px(radius)).border_1().border_color(p.primary.opacity(0.11))
        .shadow(vec![BoxShadow { color: black().opacity(0.13), offset: point(px(0.0), px(5.0)), blur_radius: px(14.0), spread_radius: px(0.0), inset: false }])
}
/// `HoverStyle`: a capsule of ink over it under the pointer, more when pressed, and its name.
pub fn hover<E: IntoElement + 'static>(id: impl Into<SharedString>, name: impl Into<SharedString>, keys: &'static str, edge: Edge, cx: &App, face: impl FnOnce(f32) -> E + 'static) -> Hover {
    let (id, name, ink) = (id.into(), name.into(), Look::of(cx).ink);
    let tapped = tap(id.clone(), move |p, _, _| {
        div().relative().flex().flex_none().items_center().justify_center().child(face(p.scale))
            .child(div().absolute().inset_0().rounded_full().bg(ink.opacity(if p.held { 0.20 } else { 0.12 * p.light })))
    })
        // The keyboard gets to every one. A press of the pointer leaves it where it was, or the keys of the canvas would go to the button.
        .rounded_full().focusable().tab_stop(true).aria_label(name.clone()).focus_visible(move |s| s.bg(ink.opacity(0.22)))
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
    Hover { tip: tip(id, name).keys(keys).edge(edge), tap: tapped }
}
pub struct Hover { tip: crate::speech::Tip, tap: Tap }
impl Hover {
    pub fn below(mut self) -> Hover { self.tip = self.tip.below(); self }
    pub fn click(mut self, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Hover { self.tap = self.tap.on_click(run); self }
    /// Wraps it in its name. Call it last.
    pub fn done(self) -> impl IntoElement { self.tip.child(self.tap) }
}
/// The same face for what opens a menu.
pub fn menu_button(id: impl Into<SharedString>, name: impl Into<SharedString>, edge: Edge, down: bool, cx: &App, entries: impl Fn(&mut Window, &mut App) -> Vec<crate::typing::menu::Entry> + 'static, face: impl IntoElement) -> crate::speech::Tip {
    let id = id.into();
    let ink = Look::of(cx).ink;
    let face = div().flex().flex_none().rounded_full().child(face);
    tip(id.clone(), name).edge(edge).child(crate::typing::menu::trigger(id, down, entries, face).rounded_full().cursor_pointer().hover(move |s| s.bg(ink.opacity(0.10))).active(|s| s.opacity(0.82)))
}
/// Comes in as `.opacity.combined(with:.offset(y:))` under `.smooth(0.2)`.
pub fn come(id: impl Into<ElementId>, from: f32, what: Div, cx: &App) -> AnyElement {
    if cx.reduce_motion() { return what.into_any_element(); }
    what.with_animation(id, Animation::new(Duration::from_millis(200)).with_easing(crate::feel::ease_out), move |e, t| e.opacity(t).relative().top(px((1.0 - t) * from))).into_any_element()
}

/// The room of the surface, for the canvas of this width.
pub fn area(wide: f32, window: &Window) -> (f32, f32) { (wide, f32::from(window.viewport_size().height).max(1.0)) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Panel { Layers, Inspector }
/// Under this the panels fold by themselves, and the one asked for floats over the surface.
const NARROW: f32 = 640.0;
/// From here the list of layers is open unless the user closed it, or the chat floats beside it.
const ROOMY: f32 = 820.0;
/// From here the zoom sits at the bottom, beside the tools; under it, at the top.
const BESIDE_TOOLS: f32 = 640.0;

/// Whether the layers and the inspector are in sight: what the user said, within the room there is.
fn panels(wide: f32, chosen: bool, layers: Option<bool>, inspector: Option<bool>, over: Option<Panel>) -> (bool, bool) {
    if wide < NARROW { return (over == Some(Panel::Layers), chosen && over == Some(Panel::Inspector)); }
    (layers.unwrap_or(wide >= ROOMY), chosen && inspector.unwrap_or(true))
}
fn shown(room: &Room, wide: f32) -> (bool, bool) {
    let ui = &room.parts.canvas.ui;
    let chosen = room.parts.canvas.studio.as_ref().is_some_and(|s| !s.chosen().is_empty());
    panels(wide, chosen, ui.layers.or(super::hosts(room).then_some(false)), ui.inspect, ui.over)
}
/// Opens or folds one. With room it is remembered; without, it is only for now.
pub fn toggle(room: &mut Room, which: Panel, cx: &mut Context<Room>) {
    let wide = room.parts.canvas.ui.wide;
    let (layers, inspector) = shown(room, wide);
    let on = if which == Panel::Layers { layers } else { inspector };
    if wide < NARROW { room.parts.canvas.ui.over = (!on).then_some(which); }
    else if which == Panel::Layers { room.parts.canvas.ui.layers = Some(!on); room.body.prefs.set("canvas.layers", !on); }
    else { room.parts.canvas.ui.inspect = Some(!on); }
    cx.notify();
}

fn edge(panel: AnyElement, cx: &App) -> Div { div().h_full().flex_none().flex().border_color(paint(cx).primary.opacity(0.08)).child(panel) }
/// Comes in from its side the first time it is drawn.
fn slide(id: &'static str, what: Div, from: f32, cx: &App) -> AnyElement {
    if cx.reduce_motion() { return what.into_any_element(); }
    crate::feel::arrive(id, what, 0.16, point(from, 0.0), crate::feel::ease_out).into_any_element()
}
/// A round button at a corner of the surface, to bring a panel back.
fn corner_button(id: &'static str, icon: &'static str, name: &'static str, which: Panel, cx: &mut Context<Room>) -> Div {
    let ink = paint(cx).primary;
    floating(15.0, cx).p(px(2.0)).occlude().child(hover(id, name, "", Edge::Trailing, cx, move |s| div().size(px(26.0 * s)).flex().items_center().justify_center().child(glyph(icon, 15.0 * s, ink)))
        .below().click(cx.listener(move |room, _, _, cx| toggle(room, which, cx))).done())
}

pub fn draw(room: &mut Room, wide: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let p = paint(cx);
    let opened = room.parts.canvas.studio.as_ref().is_some_and(|s| s.open.is_some() || !s.ready);
    room.parts.canvas.ui.wide = wide;
    let (layers_on, inspector_on) = if opened { (false, false) } else { shown(room, wide) };
    let docked = wide >= NARROW;
    let (left, right) = (if docked && layers_on { layers::WIDE } else { 0.0 }, if docked && inspector_on { inspector::WIDE } else { 0.0 });
    // The list of layers pushes the surface: the view moves back so that what is looked at stays still.
    if !opened && left != room.parts.canvas.ui.pushed {
        let by = room.parts.canvas.ui.pushed - left;
        room.parts.canvas.ui.camera.pan(by, 0.0);
        if let Some(f) = &mut room.parts.canvas.ui.framed { f.0.x += by; }
        room.parts.canvas.ui.pushed = left;
    }
    room.parts.canvas.ui.inspecting = inspector_on;
    let size = area((wide - left - right).max(1.0), window);
    room.parts.canvas.ui.aside = float::takes(room, size.0);
    // Fitted to the width it is going to have, not to the one it has while the panel comes in.
    let goal = room.parts.sides.width.goal();
    aim(room, area((if goal > wide { goal } else { wide }) - left - right, window), cx);
    composer::sync(room, window, cx);
    super::pointed::sync(room, cx);
    if room.parts.canvas.studio.as_mut().is_some_and(|s| std::mem::take(&mut s.write)) { room.fields.text.update(cx, |f, cx| f.focus(window, cx)); }
    shot::work(room, window, cx);
    let surface = surface::draw(room, size, window, cx);
    let s = room.parts.canvas.studio.as_ref().unwrap();
    let shown = s.open.as_ref().map(|o| o.piece.clone());
    let opened = shown.is_some();
    let ready = s.ready;
    let chosen = !s.chosen().is_empty();
    let mut center = div().flex_1().min_w_0().h_full().relative().overflow_hidden().child(surface);
    if !opened && ready {
        center = center.children(overlay(room, size, window, cx));
        // The tools stand beside the chat that floats at the foot; with no room for both, they go to the top.
        let aside = float::pushes(room, size.0);
        let low = !hosts(room) || aside > 0.0 || room.parts.canvas.hushed;
        let top = HEADER + 4.0;
        center = center.child(div().absolute().left(px(aside)).right_0().map(|d| if low { d.bottom(px(16.0)) } else { d.top(px(top)) }).flex().justify_center().child(bar::draw(room, size.0 - aside, cx)));
        let beside = low && size.0 - aside >= BESIDE_TOOLS;
        if bar::column(size.0 - aside) > 0.0 { center = center.child(div().absolute().right(px(12.0)).top_0().bottom_0().flex().items_center().child(bar::media(cx))); }
        if low { center = center.child(div().absolute().right(px(12.0)).map(|d| if beside { d.bottom(px(16.0)) } else { d.top(px(top)) }).child(bar::zoom(room, cx))); }
        let under = if beside { top } else { top + 40.0 };
        if chosen && !inspector_on { center = center.child(div().absolute().right(px(12.0)).top(px(under)).child(corner_button("canvas-inspector-open", "panel-right", t!("Mostrar el inspector"), Panel::Inspector, cx))); }
        // At the top, where it covers neither the box nor the tools.
        if let Some(notice) = bar::notice(room, cx) { center = center.child(div().absolute().top(px(under)).left(px(aside)).right_0().flex().justify_center().px(px(12.0)).child(notice)); }
    }
    let mut body = div().flex_1().min_h_0().relative().flex().overflow_hidden();
    if left > 0.0 { let panel = layers::draw(room, cx); body = body.child(edge(slide("canvas-layers", panel.pt(px(HEADER)), -10.0, cx), cx).border_r_1()); }
    body = body.child(center);
    if right > 0.0 { let panel = inspector::draw(room, window, cx); body = body.child(edge(slide("canvas-inspector", panel.pt(px(HEADER)), 10.0, cx), cx).border_l_1()); }
    // With no room for them beside the surface, they float over it.
    if !docked && layers_on {
        let panel = layers::draw(room, cx);
        body = body.child(floating(14.0, cx).absolute().left(px(8.0)).top(px(HEADER)).bottom(px(8.0)).overflow_hidden().occlude().child(panel));
    }
    if !docked && inspector_on {
        let panel = inspector::draw(room, window, cx);
        body = body.child(floating(14.0, cx).absolute().right(px(8.0)).top(px(HEADER)).bottom(px(8.0)).overflow_hidden().occlude().child(panel));
    }
    if ready && !opened { body = body.children(header::corners(room, wide, layers_on, window, cx)); }
    body = body.children(open::draw(room, window, cx)).children(float::draw(room, size.0, left, window, cx).filter(|_| !opened));
    let header = shown.map(|id| header::opened(room, &id, wide, window, cx));
    // With no ground of its own: what is behind it is what is behind the chat, glass and all.
    div().id("canvas").size_full().flex().flex_col().text_color(p.primary).children(header).child(body)
        .on_drop(cx.listener(|room, paths: &ExternalPaths, _, cx| { cx.stop_propagation(); refs::bring(room, paths.paths().to_vec(), cx) }))
        .into_any_element()
}

/// Sends the camera where the studio asked, now that the room is known.
fn aim(room: &mut Room, size: (f32, f32), cx: &mut Context<Room>) {
    let state = &mut room.parts.canvas;
    let Some(s) = &mut state.studio else { return };
    if !s.ready { return; }
    let still = cx.reduce_motion();
    let room_now = (size.0, size.1, state.ui.aside);
    let Some(aim) = s.aim.take() else {
        // Seen whole and left like that, it goes on being seen whole in the room it has now.
        if let Some((view, was)) = state.ui.framed.filter(|f| f.1 != room_now) {
            if view != state.ui.camera.goal() { state.ui.framed = None; return; }
            let boxes: Vec<_> = s.board.pieces.iter().map(|p| (p.x, p.y, p.w, p.h)).collect();
            let to = camera::beside(&boxes, (size.0 - bar::column(size.0 - state.ui.aside), size.1), state.ui.aside);
            // A window being resized is followed at once; what opens or folds inside of it, softly.
            state.ui.camera.go(to, if still || was.1 != size.1 || (was.0 - size.0).abs() < 60.0 && was.2 == room_now.2 { 0.0 } else { 0.2 });
            state.ui.framed = Some((to, room_now));
        }
        return;
    };
    let whole = matches!(aim, Aim::Fit(_));
    let of = |ids: &[String]| ids.iter().filter_map(|id| s.board.piece(id)).map(|p| (p.x, p.y, p.w, p.h)).collect::<Vec<_>>();
    let boxed = matches!(aim, Aim::Piece(_) | Aim::Pieces(_)) && s.pick.as_ref().and_then(|p| s.board.piece(&p.piece)).is_some_and(|p| p.made());
    let (boxes, at_once) = match aim {
        Aim::Fit(at_once) => (s.board.pieces.iter().map(|p| (p.x, p.y, p.w, p.h)).collect(), at_once),
        Aim::Piece(id) => (of(std::slice::from_ref(&id)), false),
        Aim::Pieces(ids) => (of(&ids), false),
    };
    // Beside a piece whose box is open, what is under it is left for the box.
    let size = if boxed && size.1 > 560.0 { (size.0, size.1 - (size.1 * 0.42).min(330.0)) } else { size };
    let to = camera::beside(&boxes, (size.0 - bar::column(size.0 - state.ui.aside), size.1), state.ui.aside);
    state.ui.camera.go(to, if at_once || still { 0.0 } else { 0.2 });
    state.ui.framed = whole.then_some((to, room_now));
}

/// The question of an empty place, or the box of what is selected.
fn overlay(room: &mut Room, size: (f32, f32), window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    // While pieces are being placed nothing floats over them.
    if room.parts.canvas.ui.drag.as_ref().is_some_and(super::gesture::Drag::arranging) { return vec![]; }
    // What the box may take, for what gives way inside of it in a narrow panel.
    room.parts.canvas.ui.across = size.0;
    let s = room.parts.canvas.studio.as_ref().unwrap();
    if s.board.pieces.iter().all(|p| p.hidden) { return vec![composer::welcome(room, size, cx)]; }
    // What floats stays clear of the bar at the right.
    let size = (size.0 - bar::column(size.0 - float::pushes(room, size.0)), size.1);
    // The measures of the selection are under it: what floats goes under them.
    let measured_under = |r: (f32, f32, f32, f32)| (r.0, r.1, r.2, r.3 + handles::UNDER);
    if !s.many.is_empty() {
        let wide = 420f32.min(size.0 - 24.0);
        let (x, y) = place(handles::selection(room).map(|x| measured_under(x.0)), (wide, 38.0), size);
        let x = beside_chat(x, wide, size.0, room.parts.canvas.ui.aside);
        let row = composer::group(room, cx);
        return vec![div().absolute().left(px(x)).top(px(y)).w(px(wide)).child(come("canvas-group", 0.0, row, cx)).into_any_element()];
    }
    let Some(pick) = s.pick.clone() else { return vec![] };
    if s.busy(&pick.piece) || s.board.piece(&pick.piece).is_none_or(|x| x.hidden) { return vec![]; }
    let live = s.live.as_deref() == Some(&pick.piece);
    let content = if live { composer::live(room, cx) } else { composer::draw(room, window, cx) };
    // Under what is selected while it fits. Otherwise over the tools, always whole and in sight.
    let wide = if live { 340.0 } else { 380f32.min(size.0 - 24.0) };
    let tall = room.parts.canvas.ui.box_tall.max(if live { 38.0 } else { 120.0 });
    // What went wrong is said under the piece: the box leaves it in sight.
    let bad = room.parts.canvas.studio.as_ref().and_then(|s| s.works.get(&pick.piece)).is_some_and(|w| w.bad);
    let spot = surface::spot(room).map(|s| if bad { (s.0, s.1, s.2, s.3 + 38.0) } else { measured_under(s) });
    let (x, y) = place(spot, (wide, tall), size);
    let x = beside_chat(x, wide, size.0, room.parts.canvas.ui.aside);
    let me = cx.entity().downgrade();
    let measured = div().relative().flex().justify_center().child(content).child(canvas(move |b, _, cx| {
        let h = f32::from(b.size.height);
        let _ = me.update(cx, |room, cx| if (room.parts.canvas.ui.box_tall - h).abs() > 0.5 { room.parts.canvas.ui.box_tall = h; cx.notify(); });
    }, |_, _, _, _| {}).absolute().inset_0());
    let key = SharedString::from(format!("canvas-box-{}-{:?}-{live}", pick.piece, pick.n));
    vec![div().absolute().left(px(x)).top(px(y)).w(px(wide)).child(come(key, 0.0, measured, cx)).into_any_element()]
}
/// The chat that floats over the canvas covers what is under it: the box goes beside it while there is room.
fn beside_chat(x: f32, wide: f32, w: f32, aside: f32) -> f32 { if aside > 0.0 && aside + wide + 24.0 <= w { x.max(aside + 12.0) } else { x } }
/// `BoxPlace`: where the box goes for what is selected at `spot`.
pub fn place(spot: Option<(f32, f32, f32, f32)>, of: (f32, f32), area: (f32, f32)) -> (f32, f32) {
    let ((bw, bh), (w, h)) = (of, area);
    let floor = h - 62.0 - bh;
    let mid = spot.map_or(w / 2.0, |s| s.0 + s.2 / 2.0);
    let x = (mid - bw / 2.0).min(w - 12.0 - bw).max(12.0);
    let Some((sx, sy, sw, sh)) = spot.filter(|s| s.0 + s.2 > 0.0 && s.0 < w && s.1 + s.3 > 0.0 && s.1 < h) else { return (x, floor) };
    let _ = (sx, sw);
    if sy + sh + 14.0 <= floor { return (x, (sy + sh + 14.0).max(12.0)); }
    let above = sy - 30.0 - bh;
    (x, if sh < h * 0.45 && above >= 12.0 { above } else { floor })
}

#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, verb: &str, more: &str, window: &mut Window, cx: &mut Context<Room>) {
    super::sample::order(room, verb, more, window, cx)
}

#[cfg(test)]
mod tests {
    use super::{Panel, beside_chat, panels, place};
    #[test]
    fn the_box_does_not_go_under_the_chat() {
        assert_eq!((beside_chat(40.0, 380.0, 1200.0, 400.0), beside_chat(600.0, 380.0, 1200.0, 400.0)), (412.0, 600.0));
        // Without room beside it, or with no chat there, it stays where it was.
        assert_eq!((beside_chat(40.0, 380.0, 700.0, 400.0), beside_chat(40.0, 380.0, 1200.0, 0.0)), (40.0, 40.0));
    }
    #[test]
    fn the_panels_fold_by_themselves_when_there_is_no_room() {
        assert_eq!(panels(1100.0, true, None, None, None), (true, true));
        assert_eq!(panels(1100.0, false, None, None, None), (true, false));
        assert_eq!(panels(700.0, true, None, None, None), (false, true));
        assert_eq!(panels(700.0, true, Some(true), Some(false), None), (true, false));
        // Narrow, what was left open folds; only what is asked for now floats.
        assert_eq!(panels(390.0, true, Some(true), Some(true), None), (false, false));
        assert_eq!(panels(390.0, true, None, None, Some(Panel::Inspector)), (false, true));
    }
    #[test]
    fn the_box_goes_under_what_is_selected_or_over_the_tools() {
        let area = (600.0, 700.0);
        assert_eq!(place(None, (380.0, 120.0), area), (110.0, 518.0));
        assert_eq!(place(Some((100.0, 100.0, 200.0, 150.0)), (380.0, 120.0), area), (12.0, 264.0));
        // No room under it: over it when it is small, else over the tools.
        assert_eq!(place(Some((200.0, 450.0, 200.0, 150.0)), (380.0, 120.0), area), (110.0, 300.0));
        assert_eq!(place(Some((200.0, 100.0, 200.0, 560.0)), (380.0, 120.0), area), (110.0, 518.0));
        // Out of sight it is as if nothing were selected.
        assert_eq!(place(Some((900.0, 100.0, 10.0, 10.0)), (380.0, 120.0), area), (208.0, 518.0));
    }
}
