//! The number over the face of an agent: what it waits for from you, how much it has under way or what you have not read yet. One
//! at a time, and what needs you goes first.
use crate::{feel::{bouncy, follow}, look::*, room::Room};
use bruh_core::{crew::ASKS, desk::State};
use gpui::{prelude::*, *};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why { Asks, Works, News }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Count { pub why: Why, pub many: usize }

pub fn of(s: &State, agent: &str) -> Option<Count> {
    let asks = s.approvals.iter().filter(|a| a.chat.strip_prefix(ASKS).is_some_and(|who| bruh_core::crew::owner(who.split('/').next().unwrap_or(who)) == agent)).count();
    let works = s.crew.runs(agent).count() + s.crew.behind(agent);
    choose(asks, works, s.crew.member(agent).map_or(0, |m| m.news))
}
fn choose(asks: usize, works: usize, news: usize) -> Option<Count> {
    [(Why::Asks, asks), (Why::Works, works), (Why::News, news)].into_iter().find(|c| c.1 > 0).map(|(why, many)| Count { why, many })
}
impl Count {
    pub(super) fn says(self) -> String {
        match (self.why, self.many) {
            (Why::Asks, 1) => t!("1 pregunta para ti").into(), (Why::Asks, n) => tf!("{n} preguntas para ti", n = n),
            (Why::Works, 1) => t!("1 tarea en marcha").into(), (Why::Works, n) => tf!("{n} tareas en marcha", n = n),
            (Why::News, 1) => t!("1 respuesta sin leer").into(), (Why::News, n) => tf!("{n} respuestas sin leer", n = n),
        }
    }
}

/// Goes inside the frame of the face, at its corner. It is asked for also with nothing to say, so that it can come and go.
pub fn over(agent: &str, now: Option<Count>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let l = Look::of(cx);
    let there = follow(SharedString::from(format!("badge-{agent}")), if now.is_some() { 1.0 } else { 0.0 }, bouncy(0.32), window, cx);
    // While it leaves it keeps what it said.
    let kept = window.use_keyed_state(SharedString::from(format!("badge-kept-{agent}")), cx, |_, _| None::<Count>);
    let shown = now.or(*kept.read(cx))?;
    if now.is_some() && *kept.read(cx) != now { kept.update(cx, |k, _| *k = now); }
    if there <= 0.02 { return None; }
    let label = if shown.many > 9 { "9+".to_owned() } else { shown.many.to_string() };
    let ground = match shown.why { Why::Asks => l.bad, Why::Works => l.good, Why::News => l.ink };
    let z = |v: f32| px(v * there.max(0.0));
    let place = div().absolute().top(px(-5.0)).right(px(-6.0)).min_w(px(17.0)).h(px(17.0)).flex().items_center().justify_center();
    Some(place.id(SharedString::from(format!("badge-of-{agent}"))).child(div().flex_none().min_w(z(17.0)).h(z(17.0)).px(z(4.0)).rounded_full().bg(ground).border(px(1.5)).border_color(l.paper)
        .flex().items_center().justify_center().text_size(z(10.0)).line_height(z(12.0)).font_weight(FontWeight::BOLD).text_color(l.paper).child(label))
        .aria_label(shown.says()).into_any_element())
}

/// The chat of the agent that is before the user: nothing of it is news any more.
pub fn see(room: &Room, window: &Window) {
    if !window.is_window_active() || room.parts.stage.view() != crate::stage::View::Agents { return; }
    if let super::At::Chat(id) = &room.parts.crew.at { if bruh_core::crew::talk_of(id).is_none() { room.desk.agent_seen(id); } }
}

#[cfg(test)]
mod tests {
    use super::{Count, Why, choose};
    #[test]
    fn what_needs_you_goes_first() {
        assert_eq!(choose(0, 0, 0), None);
        assert_eq!(choose(0, 0, 3), Some(Count { why: Why::News, many: 3 }));
        assert_eq!(choose(0, 2, 3), Some(Count { why: Why::Works, many: 2 }));
        assert_eq!(choose(1, 2, 3), Some(Count { why: Why::Asks, many: 1 }));
    }
}
