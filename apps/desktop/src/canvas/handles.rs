//! What is drawn around what is chosen while it is arranged by hand: its box with its measures, the handles that resize it, the
//! lines a move lines up with and the marquee. All in the ink of the theme.
use super::{gesture::{Drag, Tool}, surface::{self, Area}, view::Paint, *};
use crate::room::Room;
use bruh_core::board::arrange::{self, Handle, Rect};

/// How near a handle or an edge the pointer takes it.
const NEAR: f32 = 5.0;
/// The room the measures take under the selection, for what floats there to keep clear of them.
pub const UNDER: f32 = 22.0;

/// The box around what is chosen and in sight, on the surface, and in the world as it is being placed.
pub fn selection(room: &Room) -> Option<(Area, Rect)> {
    let s = room.parts.canvas.studio.as_ref()?;
    let pieces: Vec<_> = s.chosen().iter().filter_map(|id| s.board.piece(id)).filter(|p| !p.hidden).map(|p| surface::place(room, p)).collect();
    let boxes: Vec<Rect> = pieces.iter().map(|p| (p.x, p.y, p.w, p.h)).collect();
    let world = arrange::bounds(&boxes)?;
    let view = room.parts.canvas.ui.camera.view();
    let (x, y) = view.screen(world.0, world.1);
    Some(((x, y, world.2 as f32 * view.z, world.3 as f32 * view.z), world))
}
/// Whether it can be resized now: nothing locked in it, nothing inside a design chosen and nothing being tried.
fn resizable(room: &Room) -> bool {
    let Some(s) = &room.parts.canvas.studio else { return false };
    let all = s.chosen();
    room.parts.canvas.ui.tool == Tool::Select && !all.is_empty() && s.live.is_none() && s.pick.as_ref().is_none_or(|p| p.n.is_none()) && s.loose(&all).len() == all.len()
}
/// The handle under the point.
pub fn under(room: &Room, at: (f32, f32)) -> Option<Handle> {
    if !resizable(room) { return None; }
    let ((x, y, w, h), _) = selection(room)?;
    // A very small one is moved by its middle: only the corner that grows it is taken.
    if w < 24.0 || h < 24.0 { return Handle::under((x as f64, y as f64, w as f64, h as f64), (at.0 as f64, at.1 as f64), 3.0).filter(|h| *h == Handle(1, 1)); }
    Handle::under((x as f64, y as f64, w as f64, h as f64), (at.0 as f64, at.1 as f64), NEAR as f64)
}
pub fn cursor(h: Handle) -> CursorStyle {
    match (h.0, h.1) {
        (0, _) => CursorStyle::ResizeUpDown,
        (_, 0) => CursorStyle::ResizeLeftRight,
        (a, b) if a == b => CursorStyle::ResizeUpLeftDownRight,
        _ => CursorStyle::ResizeUpRightDownLeft,
    }
}

fn frame((x, y, w, h): Area) -> Div { div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h)) }

/// Over the pieces.
pub fn draw(room: &Room, p: Paint) -> Vec<AnyElement> {
    let mut all: Vec<AnyElement> = vec![];
    let ui = &room.parts.canvas.ui;
    let Some(s) = &room.parts.canvas.studio else { return all };
    let view = ui.camera.view();
    match &ui.drag {
        Some(Drag::Move { moved: true, guides, ids, dx, dy, copy, .. }) => {
            // Where the copies will be left.
            if *copy { for r in s.rects(ids) { let (x, y) = view.screen(r.0 + dx, r.1 + dy); all.push(frame((x, y, r.2 as f32 * view.z, r.3 as f32 * view.z)).border_1().border_color(p.ink.opacity(0.7)).bg(p.ink.opacity(0.05)).into_any_element()); } }
            for g in guides {
                let area = if g.vertical { let (x, y) = view.screen(g.at, g.from); (x.round(), y, 1.0, ((g.to - g.from) as f32 * view.z).max(1.0)) }
                    else { let (x, y) = view.screen(g.from, g.at); (x, y.round(), ((g.to - g.from) as f32 * view.z).max(1.0), 1.0) };
                all.push(frame(area).bg(p.ink.opacity(0.55)).into_any_element());
            }
        }
        Some(Drag::Around { from, to, moved: true, .. }) => all.push(frame((from.0.min(to.0), from.1.min(to.1), (to.0 - from.0).abs(), (to.1 - from.1).abs())).border_1().border_color(p.ink.opacity(0.6)).bg(p.ink.opacity(0.06)).into_any_element()),
        _ => {}
    }
    let Some((at, world)) = selection(room) else { return all };
    let (x, y, w, h) = at;
    // Several are one box; each keeps its own thin outline.
    if !s.many.is_empty() { all.push(frame((x - 1.0, y - 1.0, w + 2.0, h + 2.0)).border_1().border_color(p.ink).into_any_element()); }
    if resizable(room) && !matches!(ui.drag, Some(Drag::Move { moved: true, .. })) {
        for handle in Handle::ALL {
            // On a narrow side the middle handle would sit on the corners.
            if !handle.corner() && (handle.0 == 0 && w < 48.0 || handle.1 == 0 && h < 48.0) { continue; }
            if (w < 24.0 || h < 24.0) && handle != Handle(1, 1) { continue; }
            let c = handle.at((x as f64, y as f64, w as f64, h as f64));
            all.push(frame((c.0 as f32 - 4.0, c.1 as f32 - 4.0, 8.0, 8.0)).rounded(px(1.5)).bg(p.ground).border_1().border_color(p.ink).into_any_element());
        }
    }
    if !s.chosen().iter().any(|id| s.busy(id)) && s.live.is_none() {
        let words = format!("{} × {}", world.2.round() as i64, world.3.round() as i64);
        all.push(div().absolute().left(px(x + w / 2.0 - 60.0)).w(px(120.0)).top(px(y + h + 6.0)).flex().justify_center()
            .child(div().h(px(16.0)).px(px(5.0)).rounded(px(4.0)).bg(p.ink).text_color(p.ground).text_size(px(10.0)).line_height(px(16.0)).whitespace_nowrap().font_weight(FontWeight::MEDIUM).child(words)).into_any_element());
    }
    all
}
