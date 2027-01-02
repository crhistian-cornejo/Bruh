//! What is not made until it is in sight.
use gpui::{prelude::*, *};

/// A row of a long list that says how tall it is and is only built when some of it can be seen: five hundred cost what twenty do.
/// The one that is built has to be that tall, because the others are placed without asking it.
pub fn unseen(tall: f32, build: impl FnOnce(&mut Window, &mut App) -> AnyElement + 'static) -> Unseen { Unseen { tall, build: Some(Box::new(build)), made: None } }
type Build = Box<dyn FnOnce(&mut Window, &mut App) -> AnyElement>;
pub struct Unseen { tall: f32, build: Option<Build>, made: Option<AnyElement> }
impl Element for Unseen {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = px(self.tall).into();
        style.flex_shrink = 0.0;
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        let seen = window.content_mask().bounds;
        // A hair more than what is seen: a shadow or a mark of the next one may come out of its row.
        if b.bottom() + px(8.0) < seen.top() || b.top() - px(8.0) > seen.bottom() { return; }
        let Some(build) = self.build.take() else { return };
        // Its own row takes all the width, as it would inside the list.
        let mut made = div().w_full().flex().flex_col().child(build(window, cx)).into_any_element();
        let all = made.layout_as_root(size(AvailableSpace::Definite(b.size.width), AvailableSpace::MinContent), window, cx);
        debug_assert!((f32::from(all.height) - self.tall).abs() < 0.6, "a row said {} and is {}", self.tall, all.height);
        made.prepaint_at(b.origin, window, cx);
        self.made = Some(made);
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        if let Some(made) = &mut self.made { made.paint(window, cx) }
    }
}
