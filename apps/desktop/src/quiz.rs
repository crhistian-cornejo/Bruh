//! How Bruh asks, wherever he does it: one question at a time, its options numbered and explained, room for another answer, and
//! the keyboard for all of it. The block `ask` and the questions of the clients are drawn with these pieces.
use crate::{feel::{curve, mix, tap, tint, Tap}, look::*};
use gpui::{prelude::*, *};
use gpui_component::{Sizable, input::InputState};
use std::time::Instant;

/// Which question is in sight and which row the arrows are on.
pub struct Turn { pub page: usize, pub cursor: Option<usize>, pub focus: FocusHandle, since: Option<Instant>, back: bool }
impl Turn {
    pub fn new(cx: &mut App) -> Turn { Turn { page: 0, cursor: None, focus: cx.focus_handle(), since: None, back: false } }
    /// The next one comes from the right and the one before from the left.
    pub fn go(&mut self, page: usize) {
        if page == self.page { return; }
        (self.back, self.page, self.cursor, self.since) = (page < self.page, page, None, Some(Instant::now()));
    }
    /// How far what is in sight has come: its opacity and where it is.
    pub fn place(&mut self, window: &mut Window, cx: &App) -> (f32, f32) {
        let Some(since) = self.since else { return (1.0, 0.0) };
        let t = since.elapsed().as_secs_f32() / 0.24;
        if t >= 1.0 || cx.reduce_motion() { self.since = None; return (1.0, 0.0); }
        window.request_animation_frame();
        let k = curve(0.2, 0.9, 0.3, 1.0)(t);
        (k, mix(if self.back { -14.0 } else { 14.0 }, 0.0, k))
    }
}

/// What a key asks of the question in sight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act { Pick(usize), Other, To(usize), Back, On, Go, Leave }
/// `rows` counts the options, without the one to write in.
pub fn act(key: &str, cursor: Option<usize>, rows: usize) -> Option<Act> {
    Some(match key {
        "up" => Act::To(cursor.map_or(rows, |c| c.checked_sub(1).unwrap_or(rows))),
        "down" => Act::To(cursor.map_or(0, |c| if c >= rows { 0 } else { c + 1 })),
        "left" => Act::Back,
        "right" => Act::On,
        "escape" => Act::Leave,
        "enter" | "space" => match cursor { Some(c) if c < rows => Act::Pick(c), Some(_) => Act::Other, None if key == "enter" => Act::Go, None => return None },
        digit => match digit.parse::<usize>().ok()? { n if (1..=rows).contains(&n) => Act::Pick(n - 1), n if n == rows + 1 => Act::Other, _ => return None },
    })
}

/// The small square with the number of a row. Chosen, it fills.
fn number(n: usize, on: bool, many: bool, light: f32, l: Look) -> Div {
    div().size(px(20.0)).flex_none().flex().items_center().justify_center().rounded(px(6.0)).text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).font_features(crate::cards::tabular())
        .bg(if on { l.ink } else { l.ink.opacity(0.07 + 0.05 * light) }).text_color(if on { l.paper } else { tint(l.soft, l.ink, light) })
        .map(|d| if on && many { d.child(glyph("check", 12.0, l.paper)) } else { d.child(n.to_string()) })
}
/// An option: its number, what it says and why one would choose it.
#[allow(clippy::too_many_arguments)]
pub fn row(id: impl Into<ElementId>, at: usize, label: &str, about: &str, on: bool, many: bool, under: bool, l: Look) -> Tap {
    let (words, more) = (label.to_owned(), about.to_owned());
    tap(id, move |p, _, _| {
        let light = if under { 1.0 } else { p.light };
        div().w_full().flex().items_start().gap(px(10.0)).px(px(8.0)).py(px(7.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(if on { 0.085 } else { 0.05 * light }))
            .child(number(at + 1, on, many, light, l))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child(div().text_size(px(13.0)).line_height(px(20.0)).font_weight(FontWeight::MEDIUM).text_color(l.ink).child(words))
                .when(!more.is_empty(), |d| d.child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(more))))
    }).w_full().aria_label(label.to_owned())
}
/// The last row, to answer something else.
pub fn other(at: usize, field: &Entity<InputState>, on: bool, many: bool, l: Look) -> Div {
    div().w_full().flex().items_center().gap(px(10.0)).px(px(8.0)).py(px(5.0)).rounded(crate::look::corner::ROW).when(on, |d| d.bg(l.ink.opacity(0.085)))
        .child(number(at + 1, on, many, 0.0, l)).child(div().flex_1().min_w_0().ml(px(-8.0)).text_size(px(13.0)).child(plain_input(field).small()))
}
/// The question, with what it is about over it when there is something to say, and how many are left.
pub fn head(over: Option<&str>, words: &str, page: usize, of: usize, back: Option<Tap>, on: Option<Tap>, l: Look) -> Div {
    let pager = (of > 1).then(|| div().flex_none().h(px(20.0)).flex().items_center().gap(px(2.0)).text_size(px(11.5)).font_features(crate::cards::tabular()).text_color(l.soft)
        .children(back).child(tf!("{page} de {all}", page = page + 1, all = of)).children(on));
    div().w_full().flex().items_start().gap(px(10.0)).px(px(8.0)).pt(px(4.0))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
            .children(over.map(|o| div().text_size(px(11.5)).line_height(px(16.0)).text_color(l.soft).child(o.to_owned())))
            .child(div().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child(words.to_owned())))
        .children(pager)
}
/// The arrows of the pager.
pub fn arrow(id: impl Into<ElementId>, next: bool, ready: bool, l: Look) -> Tap {
    tap(id, move |p, _, _| div().size(px(20.0)).flex().items_center().justify_center().rounded(px(6.0)).bg(l.ink.opacity(if ready { 0.08 * p.light } else { 0.0 }))
        .child(glyph(if next { "chevron-right" } else { "chevron-left" }, 12.0, if ready { tint(l.soft, l.ink, p.light) } else { l.ink.opacity(0.2) })))
        .size(px(20.0)).aria_label(if next { t!("Siguiente") } else { t!("Anterior") })
}

#[cfg(test)]
mod tests {
    use super::{Act, act};
    #[test]
    fn the_keyboard_answers_a_question() {
        assert_eq!((act("1", None, 3), act("4", None, 3), act("5", None, 3), act("a", None, 3)), (Some(Act::Pick(0)), Some(Act::Other), None, None));
        assert_eq!((act("down", None, 3), act("down", Some(3), 3), act("up", Some(0), 3)), (Some(Act::To(0)), Some(Act::To(0)), Some(Act::To(3))));
        assert_eq!((act("enter", Some(1), 3), act("enter", Some(3), 3), act("enter", None, 3), act("space", None, 3)), (Some(Act::Pick(1)), Some(Act::Other), Some(Act::Go), None));
    }
}
