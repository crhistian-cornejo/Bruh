//! What turns or shines for ever inside a column, painted beside it and not in it. A ring of twelve points asked for its whole
//! column to be laid out and painted again at each of its steps, and with something at work there is always one in the bar, one in
//! the header, one in the conversation and one over the field.
//!
//! The column says where each one goes and gives how it is painted; a layer right after it paints them, and only the layer asks to
//! be drawn again. They stay in the column, as anything else, while it moves (what comes in or goes out has a see-through that is
//! only of the column), where its edges fade, and under what says `inside`.
use super::Kind;
use gpui::{prelude::*, *};
use std::{cell::{Cell, RefCell}, collections::HashMap, rc::Rc, time::{Duration, Instant}};

type Paint = Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App)>;
#[derive(Clone)]
struct Spark { at: Bounds<Pixels>, mask: ContentMask<Pixels>, paint: Paint }
/// Two drawings of a column nearer than this are of something that moves in it: what only turns goes slower.
const MOVES: Duration = Duration::from_millis(30);

thread_local! {
    /// The layer of each column, by the column.
    static LAYERS: RefCell<HashMap<EntityId, WeakEntity<Layer>>> = RefCell::default();
    static INSIDE: Cell<usize> = const { Cell::new(0) };
}
/// Everything in its column, as it was before: for the script that compares.
#[cfg(feature = "puppet")]
pub static OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn off() -> bool {
    #[cfg(feature = "puppet")]
    return OFF.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(feature = "puppet"))]
    false
}

/// The ones of a column.
#[derive(Default)]
pub struct Layer { sparks: Vec<Spark>, drawn: Option<Instant>, calm: bool }
impl Layer {
    /// The column is made again, and will say again what it has.
    fn again(&mut self, now: Instant) {
        self.sparks.clear();
        self.calm = calm(self.drawn.replace(now), now);
    }
}
impl Render for Layer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        // Told apart as it is painted: the column says them in this same frame.
        canvas(|_, _, _| {}, move |_, _, window, cx| for s in me.read(cx).sparks.clone() {
            window.with_content_mask(Some(s.mask), |window| (s.paint)(s.at, window, cx));
        }).absolute().size_0()
    }
}
/// The first drawing of a column may be something that comes in, and so may one that follows another at once.
fn calm(last: Option<Instant>, now: Instant) -> bool { last.is_some_and(|t| now - t > MOVES) }

pub(super) fn of(column: EntityId, cx: &mut App) -> Entity<Layer> {
    let layer = cx.new(|_| Layer::default());
    LAYERS.with_borrow_mut(|all| all.insert(column, layer.downgrade()));
    layer
}
pub(super) fn again(layer: &Entity<Layer>, cx: &mut App) { layer.update(cx, |l, _| l.again(Instant::now())); }
/// For the words of the script that measures.
#[cfg(feature = "puppet")]
pub(super) fn count(layer: &Entity<Layer>, cx: &App) -> usize { layer.read(cx).sparks.len() }

/// Paints something that moves by itself: `paint` ends by asking for its next step (`speech::beat`), and it is whoever paints it that
/// is drawn again. Called while painting.
pub fn paint(at: Bounds<Pixels>, window: &mut Window, cx: &mut App, paint: impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static) {
    let layer = LAYERS.with_borrow(|all| all.get(&window.current_view()).cloned()).and_then(|l| l.upgrade());
    let Some(layer) = layer.filter(|_| !off()) else { return paint(at, window, cx) };
    let mask = window.content_mask();
    // Folded or out of sight: whatever brings it back draws the column.
    if !at.intersects(&mask.bounds) { return; }
    let goes = INSIDE.get() == 0 && bruh_ui::glass::whole(&at) && layer.read(cx).calm;
    if !goes { return paint(at, window, cx); }
    layer.update(cx, |l, _| l.sparks.push(Spark { at, mask, paint: Rc::new(paint) }));
}

/// Keeps in the column what turns in `what`. For what rests half seen or hidden: a layer does not know how much of it there is.
pub fn inside(what: impl IntoElement) -> Inside { Inside(what.into_any_element()) }
pub struct Inside(AnyElement);
impl Element for Inside {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) { (self.0.request_layout(window, cx), ()) }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) { self.0.prepaint(window, cx); }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        INSIDE.set(INSIDE.get() + 1);
        self.0.paint(window, cx);
        INSIDE.set(INSIDE.get() - 1);
    }
}

/// Which columns have a layer of their own. The one of the conversation is drawn every time, but its parts are not.
pub(super) fn has(kind: Kind) -> bool { kind != Kind::Column }

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{MOVES, calm};
    use std::time::{Duration, Instant};
    #[test]
    fn it_leaves_its_column_only_when_it_is_still() {
        let now = Instant::now();
        assert!(!calm(None, now));
        assert!(!calm(Some(now), now + Duration::from_millis(16)));
        assert!(!calm(Some(now), now + MOVES));
        // A step of what turns, at its usual pace and saving the battery.
        assert!(calm(Some(now), now + Duration::from_millis(41)) && calm(Some(now), now + Duration::from_millis(83)));
    }
}
