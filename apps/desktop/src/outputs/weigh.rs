//! Two versions of a picture one over the other, with a line that uncovers one or the other. Of a video, its first picture.
use super::*;
use crate::feel::{Moving, smooth};
use std::cell::Cell;

pub(super) struct Weigh { at: Moving, held: bool, stage: Rc<Cell<Bounds<Pixels>>> }
impl Weigh {
    /// It opens from the edge to the middle, which says by itself what the line does.
    pub(super) fn new(still: bool) -> Weigh {
        let mut at = Moving::new(if still { 0.5 } else { 0.0 });
        at.to(0.5, smooth(0.42));
        Weigh { at, held: false, stage: Default::default() }
    }
    fn pull(&mut self, to: Point<Pixels>) {
        let b = self.stage.get();
        self.at.jump((f32::from(to.x - b.origin.x) / f32::from(b.size.width).max(1.0)).clamp(0.0, 1.0));
    }
}
/// Each one: its picture and the number it is told by. The older one at the left.
pub(super) fn stage(room: &Room, old: (Option<PathBuf>, u32), new: (Option<PathBuf>, u32), (wide, high): (f32, f32), window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let w = room.parts.outputs.open.as_ref()?.weigh.as_ref()?;
    if w.at.moving() { window.request_animation_frame(); }
    let (at, held, kept) = (w.at.value().clamp(0.0, 1.0), w.held, w.stage.clone());
    let face = move |path: Option<PathBuf>| div().absolute().top_0().left_0().w(px(wide)).h(px(high)).children(path.map(|p| img(crate::shown::at(p, wide, high)).size_full().object_fit(ObjectFit::Contain).rounded(px(14.0))));
    let me = cx.entity().downgrade();
    let hand = held.then(|| canvas(|_, _, _| (), move |_, _, window, _| {
        let (moves, ends) = (me.clone(), me);
        let on = |room: &mut Room, run: &mut dyn FnMut(&mut Weigh)| if let Some(w) = room.parts.outputs.open.as_mut().and_then(|o| o.weigh.as_mut()) { run(w) };
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = moves.update(cx, |room, cx| { on(room, &mut |w| w.pull(e.position)); cx.notify(); }); });
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = ends.update(cx, |room, cx| { on(room, &mut |w| w.held = false); cx.notify(); }); });
    }).absolute().inset_0());
    let pill = |n: u32, seen: f32| div().opacity(seen).child(piece::over_pill(format!("v{n}")));
    Some(div().id("weigh").relative().w(px(wide)).h(px(high)).flex_none().rounded(px(14.0)).cursor_col_resize().aria_label(t!("Comparar"))
        .child(canvas(move |b, _, _| kept.set(b), |_, _, _, _| {}).absolute().inset_0())
        .child(face(new.0))
        .child(div().absolute().top_0().left_0().bottom_0().w(px(wide * at)).overflow_hidden().child(face(old.0)))
        // Each number goes out before the line reaches it.
        .child(div().absolute().left(px(10.0)).bottom(px(10.0)).child(pill(old.1, ((wide * at - 50.0) / 16.0).clamp(0.0, 1.0))))
        .child(div().absolute().right(px(10.0)).bottom(px(10.0)).child(pill(new.1, ((wide * (1.0 - at) - 50.0) / 16.0).clamp(0.0, 1.0))))
        .child(div().absolute().top_0().bottom_0().left(px(wide * at - 1.0)).w(px(2.0)).bg(white()).shadow(vec![shadow(0.3, 6.0, 0.0)]))
        .child(div().absolute().top(px(high / 2.0 - 14.0)).left(px((wide * at - 14.0).clamp(-6.0, wide - 22.0))).size(px(28.0)).rounded_full().bg(white()).shadow(vec![shadow(0.3, 6.0, 1.0)]).flex().items_center().justify_center().child(glyph("arrow-left-right", 14.0, black().opacity(0.85))))
        .children(hand)
        .on_mouse_down(MouseButton::Left, cx.listener(|room, e: &MouseDownEvent, _, cx| {
            if let Some(w) = room.parts.outputs.open.as_mut().and_then(|o| o.weigh.as_mut()) { w.held = true; w.pull(e.position); }
            cx.notify();
        })).into_any_element())
}
