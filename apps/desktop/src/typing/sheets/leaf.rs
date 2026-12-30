//! The same sheet, small and whole, at the head of a line or a card that is a document: what an answer hands over, the results of a conversation and their versions.
//! The pointer over the line moves its mark, as in the pile, and its words are written again.
use super::{Cut, Hand, PLAY, WIDE, WRITE, paper};
use crate::feel::{Moving, ease_in_out, ease_out, spring};
use gpui::{prelude::*, *};
use std::{path::{Path, PathBuf}, time::Instant};

const CUT: Cut = Cut { k: TALL / 72.0, tall: 72.0, mark: (27.0, 24.0), grown: (1.6, 1.25), words: [(45.0, 40.0), (52.0, 36.0), (59.0, 26.0)], gives: false };
/// How tall it is in a list.
pub(crate) const TALL: f32 = 40.0;
/// How much it rises under the pointer.
const RISE: f32 = 1.5;

struct Held { over: bool, lift: Moving, pen: Moving, play: Option<Instant> }
/// `line` puts the sheet where it goes and gives the line back, whose pointer it follows.
pub(crate) fn leaf(id: impl Into<ElementId>, path: &Path, tall: f32, line: impl FnOnce(AnyElement) -> Stateful<Div> + 'static) -> Leaf { Leaf { id: id.into(), path: path.to_owned(), tall, line: Box::new(line) } }
/// Where nothing is to be pressed, it does not move.
pub(crate) fn still(path: &Path, tall: f32, cx: &App) -> Div { drawn(path, tall, 0.0, 0.0, 0.0, cx) }

#[derive(IntoElement)]
pub(crate) struct Leaf { id: ElementId, path: PathBuf, tall: f32, line: Box<dyn FnOnce(AnyElement) -> Stateful<Div>> }
impl RenderOnce for Leaf {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let held = window.use_keyed_state(self.id, cx, |_, _| Held { over: false, lift: Moving::new(0.0), pen: Moving::new(0.0), play: None });
        let still = cx.reduce_motion();
        let (lift, pen, play, moving) = held.update(cx, |h, _| {
            let goal = if h.over { 1.0 } else { 0.0 };
            if still { h.lift.jump(goal); h.pen.jump(goal); h.play = None; }
            else { h.lift.to(goal, spring(0.28, 0.3)); if h.over { h.pen.ease(1.0, WRITE * 0.7, ease_in_out) } else { h.pen.ease(0.0, 0.2, ease_out) } }
            let play = h.play.map_or(0.0, |at| at.elapsed().as_secs_f32() / PLAY);
            if play >= 1.0 { h.play = None; }
            (h.lift.value(), h.pen.value(), play.min(1.0), h.play.is_some() || h.lift.moving() || h.pen.moving())
        });
        if moving { window.request_animation_frame(); }
        let sheet = drawn(&self.path, self.tall, lift, pen, play, cx).into_any_element();
        (self.line)(sheet).on_hover(move |on, _, cx| held.update(cx, |h, cx| {
            // A mark that is on its way ends it.
            if *on && !h.over && h.play.is_none() { h.play = Some(Instant::now()); }
            h.over = *on;
            cx.notify();
        }))
    }
}
fn drawn(path: &Path, tall: f32, lift: f32, pen: f32, play: f32, cx: &App) -> Div {
    let cut = Cut { k: tall / CUT.tall, ..CUT };
    div().flex_none().relative().w(px(WIDE * cut.k)).h(px(tall))
        .child(div().absolute().left_0().top(px(-RISE * lift)).size_full().child(paper(path, 0.0, play, Hand { lift, pen, wait: 0.0, light: None }, cut, cx)))
}
