//! Where each thumbnail of the chat was last drawn, so that the viewer grows out of it and, whichever picture it ends on,
//! goes back into that one's. A thumbnail says its place as it is painted, under a name of its own.
use gpui::{prelude::*, *};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc};

#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub bounds: Bounds<Pixels>,
    /// What of the window shows it: a list scrolled under its header hides a part.
    pub mask: Bounds<Pixels>,
    pub round: f32,
    /// The picture is fitted whole in its bounds instead of filling them.
    pub contain: bool,
}
#[derive(Default)]
pub struct Kept {
    pub spots: HashMap<SharedString, Seen>,
    /// The thumbnail whose picture is out in the viewer, and whose viewer it is.
    pub out: Option<(EntityId, SharedString)>,
    /// Where each video was left.
    pub times: HashMap<PathBuf, f64>,
}
#[derive(Default, Clone)]
struct Spots(Rc<RefCell<Kept>>);
impl Global for Spots {}

pub fn kept(cx: &mut App) -> Rc<RefCell<Kept>> {
    if !cx.has_global::<Spots>() { cx.set_global(Spots::default()); }
    cx.global::<Spots>().0.clone()
}
/// Goes in the box of a thumbnail, over its picture, and remembers where it is.
pub fn placed(spot: impl Into<SharedString>, round: f32) -> impl IntoElement { place(spot.into(), round, false) }
/// For a thumbnail that shows its picture whole, with room to spare in its box.
pub fn placed_whole(spot: impl Into<SharedString>, round: f32) -> impl IntoElement { place(spot.into(), round, true) }
fn place(spot: SharedString, round: f32, contain: bool) -> impl IntoElement {
    canvas(|_, _, _| (), move |bounds, _, window, cx| {
        let kept = kept(cx);
        let mut kept = kept.borrow_mut();
        // A very long session does not keep every place it ever drew.
        if kept.spots.len() > 600 { kept.spots.clear(); }
        kept.spots.insert(spot.clone(), Seen { bounds, mask: window.content_mask().bounds, round, contain });
    }).absolute().inset_0()
}
/// Its picture is out: its place in the chat stays empty meanwhile.
pub fn out(spot: &str, cx: &App) -> bool {
    cx.try_global::<Spots>().is_some_and(|s| s.0.borrow().out.as_ref().is_some_and(|o| o.1.as_ref() == spot))
}
