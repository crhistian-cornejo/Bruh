//! What somebody else is doing, in one line: the step it is at takes the place of the one before, and what it saw goes to a pile
//! beside it. For the threads of a conversation, that are not in sight.
use super::{rows::{self, What}, sights::{self, Heap}, swap::{Sign, swap}};
use crate::look::Look;
use bruh_core::model::Step;
use gpui::*;
use std::{cell::Cell, rc::Rc};

/// The line and the pile. `over` is what it says when there is no step to tell, as what it brought once it is done.
pub(crate) fn ticker(key: &str, steps: &[Step], over: Option<String>, window: &mut Window, cx: &mut App) -> (AnyElement, Option<AnyElement>) {
    let l = Look::of(cx);
    let rows = rows::rows(steps);
    let now = rows.iter().rev().find(|r| !matches!(r.what, What::Think | What::Note)).filter(|_| over.is_none());
    let picture = now.and_then(|r| r.steps.iter().flat_map(|s| &s.pictures).last());
    let (mark, sign, words) = match (now, over) {
        (Some(r), _) => (r.id().to_owned(), Some(picture.map_or(Sign::Icon(r.icon()), |p| Sign::Picture(p.path.clone()))), r.name()),
        (None, words) => ("over".to_owned(), None, words.unwrap_or_else(|| t!("Empezando").into())),
    };
    let spot = |what: &str, window: &mut Window, cx: &mut App| window.use_keyed_state(ElementId::Name(format!("{what} {key}").into()), cx, |_, _| Rc::new(Cell::new(Point::default()))).read(cx).clone();
    let (from, place) = (spot("mini", window, cx), spot("heap", window, cx));
    let line = swap(format!("doing {key}"), mark, vec![(words, None)]).sized(12.0, FontWeight::NORMAL).gives().stays(0.4).signed(sign, from.clone());
    let slides = sights::slides(steps.iter());
    // The one it is looking at is still in the line.
    let cards: Vec<_> = sights::of(steps).filter(|(_, p)| picture.is_none_or(|q| q.path != p.path)).collect();
    let heap = (sights::of(steps).next().is_some()).then(|| sights::heap(Heap { key, cards, slides: &slides, away: false, from: Some(from) }, None, place, window, cx));
    (div().w_full().h(px(18.0)).flex().items_center().text_color(l.soft).child(line).into_any_element(), heap)
}
