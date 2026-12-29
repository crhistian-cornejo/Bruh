//! The glass of the card beside him.
use super::place::{TIP, Tip};
use gpui::*;

/// The card beside him, with its tip, in one piece so that neither the glass nor its edge is drawn twice where they meet.
pub fn card(bounds: Bounds<Pixels>, radius: f32, tip: Option<Tip>, window: &mut Window) {
    let outline = |inset: f32, mut path: PathBuilder| {
        let (x, y) = (f32::from(bounds.origin.x) + inset, f32::from(bounds.origin.y) + inset);
        let (w, h) = (f32::from(bounds.size.width) - 2.0 * inset, f32::from(bounds.size.height) - 2.0 * inset);
        let r = (radius - inset).min(h / 2.0).min(w / 2.0).max(0.0);
        let at = |x: f32, y: f32| point(px(x), px(y));
        // One side of the tip: it leaves the edge flat and ends round.
        let beak = |path: &mut PathBuilder, along: f32, on: &dyn Fn(f32, f32) -> Point<Pixels>| {
            let (out, half) = (TIP.0 - inset * 0.4, TIP.1);
            path.line_to(on(along - half, 0.0));
            path.cubic_bezier_to(on(along, out), on(along - half * 0.45, 0.0), on(along - half * 0.4, out));
            path.cubic_bezier_to(on(along + half, 0.0), on(along + half * 0.4, out), on(along + half * 0.45, 0.0));
        };
        let turn = |path: &mut PathBuilder, to: Point<Pixels>, corner: Point<Pixels>| path.curve_to(to, corner);
        path.move_to(at(x + r, y));
        if let Some(Tip::Up(a)) = tip { beak(&mut path, a - inset, &|along, out| at(x + along, y - out)); }
        path.line_to(at(x + w - r, y));
        turn(&mut path, at(x + w, y + r), at(x + w, y));
        if let Some(Tip::Right(a)) = tip { beak(&mut path, a - inset, &|along, out| at(x + w + out, y + along)); }
        path.line_to(at(x + w, y + h - r));
        turn(&mut path, at(x + w - r, y + h), at(x + w, y + h));
        if let Some(Tip::Down(a)) = tip { beak(&mut path, w - (a - inset), &|along, out| at(x + w - along, y + h + out)); }
        path.line_to(at(x + r, y + h));
        turn(&mut path, at(x, y + h - r), at(x, y + h));
        if let Some(Tip::Left(a)) = tip { beak(&mut path, h - (a - inset), &|along, out| at(x - out, y + h - along)); }
        path.line_to(at(x, y + r));
        turn(&mut path, at(x + r, y), at(x, y));
        path.close();
        path.build()
    };
    if let Ok(path) = outline(0.0, PathBuilder::fill()) { window.paint_path(path, black().opacity(0.9)); }
    if let Ok(path) = outline(0.5, PathBuilder::stroke(px(1.0))) { window.paint_path(path, white().opacity(0.14)); }
}
