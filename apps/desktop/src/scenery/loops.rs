//! What turns, blinks or shines while something is at work, as Loops.swift draws it: the matrix of an answer on its way.
//! Still for who asked for less motion.
#![allow(dead_code)]
use super::beat;
use gpui::{prelude::*, *};
use std::f32::consts::TAU;

/// How lit a diagonal of the matrix is, from its place in the turn.
pub fn light(turn: f32, band: usize) -> f32 {
    let wave = 0.5 + 0.5 * ((turn - (band + 1) as f32 / 5.0) * TAU).cos();
    0.14 + 0.62 * wave * wave
}

/// Five by five dots with a soft diagonal sweep. `dot` is the side of each cell (4 in the Swift app).
pub fn reply_matrix(id: impl Into<ElementId>, tint: Hsla, dot: f32) -> ReplyMatrix { ReplyMatrix { id: id.into(), tint, dot } }
#[derive(IntoElement)]
pub struct ReplyMatrix { id: ElementId, tint: Hsla, dot: f32 }
impl RenderOnce for ReplyMatrix {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let still = cx.reduce_motion();
        if !still { beat::again(self.id.clone(), 20.0, window, cx); }
        let (tint, dot, turn) = (self.tint, self.dot, if still { 0.0 } else { beat::turn(2.0) });
        canvas(|_, _, _| {}, move |b, _, window, _| {
            let (inset, side) = (dot * 0.19, dot - dot * 0.38);
            for row in 0..5 {
                for column in 0..5 {
                    let at = b.origin + point(px(column as f32 * dot + inset), px(row as f32 * dot + inset));
                    let alpha = light(turn, (row + column) % 5);
                    window.paint_quad(fill(Bounds::new(at, size(px(side), px(side))), tint.opacity(alpha)).corner_radii(px(side / 2.0)));
                }
            }
        }).size(px(dot * 5.0)).flex_none()
    }
}

#[cfg(test)]
mod tests {
    use super::light;
    #[test]
    fn the_numbers_of_the_swift_app() {
        // Its brightest is when the turn is at its diagonal.
        assert!((light(0.2, 0) - 0.76).abs() < 1e-5 && (light(0.7, 0) - 0.14).abs() < 1e-5);
        assert!((0..5).all(|band| (0.14..=0.7601).contains(&light(0.3, band))));
    }
}
