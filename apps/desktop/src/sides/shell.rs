//! The frame of the big window: one shape of a solid colour round the chat and its panels. With the bar away it grows a tab at the
//! top left that holds the buttons of the window, so nothing of the page goes under them. GPUI only cuts what is drawn along
//! straight lines, so the frame is painted over the page and it is its curve that rounds it.
use super::{geometry::{BAR, HEAD, NAV, SHELL_RADIUS, inset, line_top, tab}, toggle_rail, trail};
use crate::{hotkeys::{self, Act}, room::Room, scenery};
use gpui::{prelude::*, *};
use std::{cell::Cell, f32::consts::FRAC_PI_2, rc::Rc};

/// Where something joined to the left edge of the page opens into the frame, from top to foot of the window, and how much it is there.
pub type Mouth = Rc<Cell<Option<(f32, f32, f32)>>>;

/// Where the page starts at the left of the window.
pub fn starts(room: &Room) -> f32 {
    let s = &room.parts.sides;
    let out = if s.floating { 0.0 } else { s.rail.value().clamp(0.0, 1.0) };
    inset() + (BAR - inset()) * out
}
/// What the tab takes of the page, from its left edge.
pub fn bite(room: &Room) -> f32 { (tab() - starts(room)).max(0.0) }
/// The same for the header of what is beside the list of threads, which has the edge for itself.
pub fn lead(room: &Room) -> f32 { (bite(room) - room.parts.sides.list.value()).max(0.0) }

type Dot = (f32, f32);
/// A quarter of a circle, from one angle to the next one.
fn turn(at: Dot, r: f32, from: f32, by: f32) -> impl Iterator<Item = Dot> { (0..=12).map(move |n| { let a = from + by * n as f32 / 12.0; (at.0 + r * a.cos(), at.1 + r * a.sin()) }) }
/// The line of the page at its top left corner, from its left edge to its top one. Around the tab it turns out, in and out again.
fn corner(r: f32, tab: Dot) -> Vec<Dot> {
    const E: f32 = 0.5;
    let (w, h) = tab;
    if w < 1.0 || h < 1.0 { return turn((E + r, E + r), r, 2.0 * FRAC_PI_2, FRAC_PI_2).collect(); }
    // While the tab comes out it has no room for whole curves.
    let soft = r.min(w / 2.0).min(h / 2.0);
    let over = r.min(h / 2.0);
    turn((E + soft, E + h + soft), soft, 2.0 * FRAC_PI_2, FRAC_PI_2)
        .chain(turn((E + w - soft, E + h - soft), soft, FRAC_PI_2, -FRAC_PI_2))
        .chain(turn((E + w + over, E + over), over, 2.0 * FRAC_PI_2, FRAC_PI_2)).collect()
}

/// The frame over the page. It hears nothing: the pointer goes through it.
pub fn frame(room: &Room, cx: &App) -> AnyElement {
    // A panel over the whole page has no dock at its edge.
    let mouth = if room.panel_expanded() { Mouth::default() } else { room.parts.crew.dock_mouth() };
    round(bite(room), mouth, cx)
}
/// The same round a page that has neither a tab nor a dock, as the settings.
pub fn plain(cx: &App) -> AnyElement { round(0.0, Mouth::default(), cx) }
fn round(wide: f32, mouth: Mouth, cx: &App) -> AnyElement {
    let (ground, line) = (scenery::shell_chrome(cx), scenery::shell_line(cx));
    // It comes down as it comes out: whole at once, it would be a splinter at first.
    let tab = (wide, HEAD * (wide / 48.0).clamp(0.0, 1.0));
    let r = crate::dressing::eased(SHELL_RADIUS);
    canvas(|_, _, _| {}, move |b, _, window, _| {
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let at = |(x, y): Dot| b.origin + point(px(x), px(y));
        let first = corner(r, tab);
        let (left, top) = (first[0].1, first[first.len() - 1].0);
        // The other three, each from the edge it leaves to the one it reaches.
        let rest = [
            (turn((w - 0.5 - r, 0.5 + r), r, 3.0 * FRAC_PI_2, FRAC_PI_2).collect::<Vec<_>>(), [(w + 1.0, 0.5 + r), (w + 1.0, -1.0), (w - 0.5 - r, -1.0)]),
            (turn((w - 0.5 - r, h - 0.5 - r), r, 0.0, FRAC_PI_2).collect(), [(w - 0.5 - r, h + 1.0), (w + 1.0, h + 1.0), (w + 1.0, h - 0.5 - r)]),
            (turn((0.5 + r, h - 0.5 - r), r, FRAC_PI_2, FRAC_PI_2).collect(), [(-1.0, h - 0.5 - r), (-1.0, h + 1.0), (0.5 + r, h + 1.0)]),
        ];
        let outside = [(top, -1.0), (-1.0, -1.0), (-1.0, left)];
        for (curve, out) in std::iter::once((&first, &outside)).chain(rest.iter().map(|(c, o)| (c, o))) {
            let points: Vec<_> = curve.iter().chain(out).copied().map(at).collect();
            let mut fill = PathBuilder::fill();
            fill.add_polygon(&points, true);
            if let Ok(path) = fill.build() { window.paint_path(path, ground); }
        }
        let open = mouth.get().map(|(a, z, much)| (a - f32::from(b.origin.y), z - f32::from(b.origin.y), much));
        let (a, z) = open.map_or((h / 2.0, h / 2.0), |m| (m.0, m.1));
        let mut edge = PathBuilder::stroke(px(1.0));
        let round: Vec<_> = std::iter::once((0.5, a)).chain(first.iter().copied()).chain(rest.iter().flat_map(|(c, _)| c.iter().copied())).chain([(0.5, z)]).map(at).collect();
        edge.add_polygon(&round, false);
        if let Ok(path) = edge.build() { window.paint_path(path, line); }
        if let Some((a, z, much)) = open {
            let gap = Bounds::new(at((0.0, a)), size(px(1.0), px(z - a)));
            window.paint_quad(fill(gap, line));
            window.paint_quad(fill(gap, ground.opacity(much)));
        }
    }).absolute().inset_0().into_any_element()
}

/// The button of the bar and the way back and forward, in the tab. With the bar in they are over it, at its right.
pub fn tools(room: &Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let there = (bite(room) / (tab() - inset())).clamp(0.0, 1.0);
    if there <= 0.001 { return None; }
    Some(div().absolute().left(px(NAV)).top(px(line_top())).h(px(super::geometry::LINE)).w(px(tab() - NAV)).overflow_hidden().opacity(there).child(buttons(room, false, cx)).into_any_element())
}
/// The three of them in a line: what shows or hides the bar, back and forward.
pub fn buttons(room: &Room, out: bool, cx: &mut Context<Room>) -> Div {
    let (rail, back, ahead) = if out { ("rail-hide", "rail-go-back", "rail-go-ahead") } else { ("rail-back", "tab-go-back", "tab-go-ahead") };
    let says = crate::speech::tip::named(if out { t!("Ocultar la barra") } else { t!("Mostrar la barra") }, &hotkeys::label(Act::Rail));
    div().h_full().flex().flex_none().items_center().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(super::action(rail, "panel-left", says, false, cx).on_click(cx.listener(|room, _, _, cx| toggle_rail(room, cx))))
        .when(crate::interface::new(), |d| d.child(steps(room, back, ahead, cx)))
}
/// Back and forward: the only ones there are, for the pages and for what is open inside them.
pub fn steps(room: &Room, back: &'static str, ahead: &'static str, cx: &mut Context<Room>) -> Div {
    let step = |id: &'static str, art: &'static str, act: Act, way: trail::Way, cx: &mut Context<Room>| {
        let may = trail::can(room, way);
        super::action(id, art, crate::speech::tip::named(if way == trail::Way::Back { t!("Atrás") } else { t!("Adelante") }, &hotkeys::label(act)), false, cx)
            .map(|b| if may { b.on_click(cx.listener(move |room, _, window, cx| trail::go(room, way, window, cx))) } else { b.opacity(0.35).cursor_default() })
    };
    div().h_full().flex().flex_none().items_center().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(step(back, "chevron-left", Act::Back, trail::Way::Back, cx)).child(step(ahead, "chevron-right", Act::Ahead, trail::Way::Ahead, cx))
}

#[cfg(test)]
mod tests {
    use super::{Dot, corner};
    fn joined(all: &[Dot], longest: f32) -> bool { all.windows(2).all(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1) <= longest) }
    #[test]
    fn without_the_tab_it_is_a_plain_round_corner() {
        let all = corner(12.0, (0.0, 0.0));
        assert!(joined(&all, 2.0));
        assert!((all[0].0 - 0.5).abs() < 0.01 && (all[0].1 - 12.5).abs() < 0.01 && (all[12].0 - 12.5).abs() < 0.01 && (all[12].1 - 0.5).abs() < 0.01);
    }
    #[test]
    fn the_tab_keeps_the_page_out_and_joins_both_edges() {
        for wide in [1.0, 6.0, 30.0, 164.0] { for high in [2.0, 20.0, 44.0] {
            let all = corner(12.0, (wide, high));
            let (first, last) = (all[0], all[all.len() - 1]);
            assert!((first.0 - 0.5).abs() < 0.01 && first.1 >= high, "{wide} {high}: it starts at the left edge, under the tab");
            assert!((last.1 - 0.5).abs() < 0.01 && last.0 >= wide, "{wide} {high}: it ends at the top, past the tab");
            assert!(all.iter().all(|p| p.0 >= 0.49 && p.1 >= 0.49));
            // Nothing of the page is left where the buttons are.
            assert!(all.iter().all(|p| p.0 >= wide - 12.0 || p.1 >= high - 12.0), "{wide} {high}");
        } }
    }
}
