//! A strip of options that exclude each other, with a drop that travels to the chosen one.
use crate::{motion::{Moving, spring}, theme::Look};
use gpui::{prelude::*, *};
use std::rc::Rc;

struct Strip { from: Moving, width: Moving, over: Option<usize>, down: Option<Point<Pixels>>, spots: Vec<Bounds<Pixels>>, placed: bool }
type Heard = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// As wide as its place, shared among its names. It is clicked or dragged across.
#[derive(IntoElement)]
pub struct Tabs { id: &'static str, names: Vec<SharedString>, chosen: usize, then: Option<Heard> }
impl Tabs {
    pub fn new<N: Into<SharedString>>(id: &'static str, names: impl IntoIterator<Item = N>, chosen: usize) -> Tabs { Tabs { id, names: names.into_iter().map(Into::into).collect(), chosen, then: None } }
    /// Told which one, only when it is another.
    pub fn on_change(mut self, then: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Tabs { self.then = Some(Rc::new(then)); self }
}
impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Tabs { id, names, chosen, then } = self;
        let l = Look::of(cx);
        let count = names.len();
        let state = window.use_keyed_state(id, cx, |_, _| Strip { from: Moving::new(0.0), width: Moving::new(0.0), over: None, down: None, spots: vec![], placed: false });
        let still = cx.reduce_motion();
        // The strip and the drop as the glass of the Mac reads on each paper.
        let (under, drop_ink) = if l.ink.l > 0.5 { (0.097, 0.161) } else { (0.075, 0.105) };
        let pick: Heard = then.unwrap_or_else(|| Rc::new(|_, _, _| {}));
        let (over, spots) = state.read_with(cx, |s, _| (s.over, s.spots.len()));
        let drop = {
            let state = state.clone();
            canvas(|_, _, _| {}, move |b, _, window, cx| {
                let (x, w, moving) = state.update(cx, |s, _| {
                    let Some(spot) = s.spots.get(chosen).copied() else { return (0.0, 0.0, false) };
                    let (x, w) = (f32::from(spot.origin.x - b.origin.x), f32::from(spot.size.width));
                    if !s.placed || still { s.from.jump(x); s.width.jump(w); s.placed = true } else { s.from.to(x, spring(0.2, 0.18)); s.width.to(w, spring(0.2, 0.18)) }
                    (s.from.value(), s.width.value(), s.from.moving() || s.width.moving())
                });
                if w > 0.0 { window.paint_quad(fill(Bounds::new(point(b.origin.x + px(x), b.origin.y + px(2.5)), size(px(w), px(26.0))), l.ink.opacity(drop_ink)).corner_radii(crate::theme::corner::BUTTON)); }
                if moving { window.request_animation_frame(); }
            }).absolute().inset_0()
        };
        if spots < count { window.request_animation_frame(); }
        let mut strip = div().id(id).relative().flex().w_full().p(px(2.5)).rounded(crate::theme::corner::TILE).border_1().border_color(l.ink.opacity(0.075)).bg(l.ink.opacity(under)).child(drop);
        for (i, name) in names.into_iter().enumerate() {
            let (seen, hover, down, up, pick) = (state.clone(), state.clone(), state.clone(), state.clone(), pick.clone());
            let on = i == chosen;
            strip = strip.child(div().id((id, i)).relative().flex_1().h(px(26.0)).flex().items_center().justify_center().cursor_pointer().text_size(px(12.0))
                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                .text_color(l.ink.opacity(if on { 1.0 } else if over == Some(i) { 0.95 } else { 0.65 }))
                .on_hover(move |on, _, cx| hover.update(cx, |s, cx| { if *on { s.over = Some(i) } else if s.over == Some(i) { s.over = None } cx.notify(); }))
                .on_mouse_down(MouseButton::Left, move |e, _, cx| down.update(cx, |s, _| s.down = Some(e.position)))
                .on_mouse_move(move |e, window, cx| {
                    // Six points across and the one under the pointer is taken.
                    if e.pressed_button != Some(MouseButton::Left) { return }
                    let go = up.read(cx).down.is_some_and(|d| f32::from((e.position.x - d.x).abs()) >= 6.0);
                    if go && i != chosen { pick(&i, window, cx) }
                })
                .child(name)
                .child(canvas(move |b, _, cx| seen.update(cx, |s, _| { if s.spots.len() < count { s.spots.resize(count, b) } s.spots[i] = b; }), |_, _, _, _| {}).absolute().inset_0()));
        }
        strip.on_click(move |e, window, cx| {
            let at = e.position();
            if let Some(i) = state.read(cx).spots.iter().position(|b| b.contains(&at)) && i != chosen { pick(&i, window, cx) }
        })
    }
}
