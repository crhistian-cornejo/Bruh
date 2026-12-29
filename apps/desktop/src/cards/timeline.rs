//! `timeline`: an itinerary, or steps with their hour, down a single line.
use super::{Answer, frame, results::along};
use crate::look::*;
use bruh_core::ui::{Step, Timeline, directions};
use gpui::{prelude::*, *};
use std::{rc::Rc, time::Instant};

pub struct State { data: Rc<Timeline>, since: Option<Instant> }
impl State { pub fn new(data: Timeline) -> State { State { data: Rc::new(data), since: None } } }

/// The one that goes on now: the first not done, once something is.
pub fn now(steps: &[Step]) -> Option<usize> { steps.iter().any(|s| s.done).then(|| steps.iter().position(|s| !s.done)).flatten() }

/// The column of the hours, as wide as the longest one asks; beyond that it breaks in two lines.
fn hours(steps: &[Step]) -> f32 {
    let longest = steps.iter().filter_map(|s| s.time.as_ref()).map(|t| t.chars().count()).max().unwrap_or(0);
    (longest as f32 * 7.2 + 4.0).clamp(40.0, 84.0)
}

pub fn card(at: usize, state: &mut State, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let shown = frame::arrive(&mut state.since, window, cx);
    let data = state.data.clone();
    let timed = data.steps.iter().any(|s| s.time.is_some());
    let wide = hours(&data.steps);
    let current = now(&data.steps);
    let count = data.steps.len();
    let done = data.steps.iter().filter(|s| s.done).count();
    let counted = match (done, count) { (0, 1) => t!("1 paso").to_owned(), (0, n) => tf!("{n} pasos", n = n), (d, n) => tf!("{d} de {n}", d = d, n = n) };
    // The day runs from blue to amber.
    let colour = |i: usize| along(i as f32 / count.saturating_sub(1).max(1) as f32, l);
    let dark = l.paper.l < 0.5;
    // How far it got, a stretch for each step.
    let progress = (done > 0).then(|| div().w_full().flex().gap(px(2.0)).px(px(4.0)).children(data.steps.iter().enumerate().map(|(i, s)| {
        div().flex_1().h(px(3.0)).rounded_full().bg(if s.done { colour(i) } else if current == Some(i) { colour(i).opacity(0.4) } else { l.ink.opacity(0.1) })
    })));
    let rows: Vec<AnyElement> = data.steps.iter().enumerate().map(|(i, s)| {
        let lit = current == Some(i);
        let tone = colour(i);
        let dot = if s.done {
            div().size(px(15.0)).rounded_full().bg(tone.opacity(if dark { 0.24 } else { 0.15 })).flex().items_center().justify_center().child(glyph("check", 10.0, tone))
        } else if lit {
            div().size(px(17.0)).rounded_full().bg(tone.opacity(0.22)).flex().items_center().justify_center().child(div().size(px(9.0)).rounded_full().bg(tone))
        } else {
            div().size(px(9.0)).rounded_full().border(px(2.0)).border_color(tone)
        };
        // The line joins this dot to the next one: in colour once it was walked.
        let walked = |i: usize| if data.steps[i].done { colour(i).opacity(0.5) } else { l.ink.opacity(0.14) };
        let segment = |i: usize| div().absolute().left(px(8.0)).w(px(1.0)).bg(walked(i));
        let rail = div().relative().flex_none().w(px(17.0))
            .when(i > 0, |d| d.child(segment(i - 1).top_0().h(px(5.0))))
            .when(i + 1 < count, |d| d.child(segment(i).top(px(25.0)).bottom_0()))
            .child(div().absolute().top(px(6.5)).left_0().size(px(17.0)).flex().items_center().justify_center().child(dot));
        let group = SharedString::from(format!("step{at}-{i}"));
        let way = s.at.and_then(|p| directions(Some(p), &s.title, None, cfg!(windows)));
        div().group(group.clone()).w_full().flex().items_stretch().gap(px(8.0)).px(px(6.0)).rounded(px(8.0))
            .when(lit, |d| d.bg(tone.opacity(if dark { 0.11 } else { 0.08 })))
            .when(timed, |d| d.child(div().flex_none().w(px(wide)).pt(px(7.0)).text_right().text_size(px(11.5)).line_height(px(15.0)).font_weight(FontWeight::SEMIBOLD).font_features(frame::tabular())
                .text_color(if lit { tone } else if s.done { l.faint } else { l.soft }).child(s.time.clone().unwrap_or_default())))
            .child(rail)
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).py(px(6.0))
                .child(div().w_full().text_size(px(13.0)).line_height(px(17.0)).font_weight(if lit { FontWeight::BOLD } else { FontWeight::SEMIBOLD }).when(s.done, |d| d.text_color(l.soft)).child(s.title.clone()))
                .children(s.detail.clone().map(|t| div().w_full().text_size(px(11.5)).line_height(px(15.0)).text_color(if s.done { l.faint } else { l.soft }).child(t))))
            // Its way there waits for the pointer, and keeps its place.
            .children(way.map(|u| div().flex_none().pt(px(5.0)).opacity(0.0).group_hover(group, |s| s.opacity(1.0))
                .child(frame::action(("step-way", at * 100 + i), "arrow.triangle.turn.up.right.diamond", t!("Ir"), cx, move |_, cx| cx.open_url(&u)))))
            .into_any_element()
    }).collect();
    div().w_full().opacity(shown).mt(px((1.0 - shown) * 8.0))
        .child(frame::shell(l).children(frame::head(data.title.as_deref(), counted, l)).children(progress).child(div().w_full().flex().flex_col().children(rows)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{hours, now};
    use bruh_core::ui::Step;
    #[test]
    fn the_column_of_the_hours_grows_with_them() {
        let steps = |time: &str| vec![Step { time: Some(time.into()), ..Step::default() }];
        assert!(hours(&steps("9:00")) == 40.0 && hours(&steps("11:00 a. m.")) > 80.0 && hours(&steps("mañana por la tarde")) == 84.0);
    }
    #[test]
    fn the_current_one_is_the_first_left_once_something_is_done() {
        let steps = |done: &[bool]| done.iter().map(|&done| Step { done, ..Step::default() }).collect::<Vec<_>>();
        assert_eq!((now(&steps(&[false, false])), now(&steps(&[true, false, false])), now(&steps(&[true, true]))), (None, Some(1), None));
    }
}
