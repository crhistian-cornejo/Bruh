//! The second thread owns a list, not a second Room. There is only one keyboard, one
//! set of commands and one connection to Desk. Focus moves those to the clicked side.
use super::*;
use crate::{sides::geometry, speech::tip::tip, stage::View};
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge { Left, Right, Top, Bottom }

impl Edge {
    fn first(self) -> bool { matches!(self, Self::Left | Self::Top) }
    fn across(self) -> bool { matches!(self, Self::Left | Self::Right) }
    fn opposite(self) -> Self {
        match self { Self::Left => Self::Right, Self::Right => Self::Left, Self::Top => Self::Bottom, Self::Bottom => Self::Top }
    }
    // A narrow window (or a wide tool panel) stacks the threads until there is room again.
    fn fit(self, width: f32, height: f32) -> Self {
        if self.across() && width < 720. && height >= 480. {
            if self.first() { Self::Top } else { Self::Bottom }
        } else if !self.across() && height < 480. && width >= 720. {
            if self.first() { Self::Left } else { Self::Right }
        } else { self }
    }
    fn at(x: f32, y: f32) -> Self {
        if (x - 0.5).abs() >= (y - 0.5).abs() {
            if x < 0.5 { Self::Left } else { Self::Right }
        } else if y < 0.5 { Self::Top } else { Self::Bottom }
    }
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Left => t!("Dividir a la izquierda"), Self::Right => t!("Dividir a la derecha"),
            Self::Top => t!("Dividir hacia arriba"), Self::Bottom => t!("Dividir hacia abajo"),
        }
    }
}

fn share(wanted: f32, length: f32, across: bool) -> f32 {
    let least = ((if across { 360.0 } else { 240.0 }) / length.max(1.)).min(0.5);
    wanted.clamp(least, 1.0 - least)
}

/// How present the words are on the side without the keyboard: read without effort, and never taken for the one in hand.
const QUIET: f32 = 0.68;

struct Other {
    edge: Edge,
    picking: bool,
    chat: Option<String>,
    list: ListState,
    fraction: f32,
}

/// The line that is held: the one between the threads, or the one between a thread and its panel.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Grip { Threads, Panel }

/// What a thread keeps over its panel until the user says otherwise.
const OVER: f32 = 0.54;

#[derive(Default)]
pub(super) struct Split {
    other: Option<Other>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    hover: Option<Edge>,
    resizing: Option<Grip>,
    /// The half that has the keyboard, and what its thread keeps of it over the panel.
    half: Rc<Cell<Bounds<Pixels>>>,
    over: Option<f32>,
    /// What the room remembers of the conversation in front, of the other one: the chat as it was and the head of its folder.
    front: std::cell::RefCell<(u64, Option<Rc<Chat>>)>,
    head: (std::path::PathBuf, crate::typing::git::Head),
    /// The other field and its row of buttons.
    /// What ties the two of them in the bar.
    pub(super) bond: super::bond::Bond,
    field: Rc<Cell<Bounds<Pixels>>>,
    tools: Rc<Cell<Bounds<Pixels>>>,
}

impl Room {
    pub(crate) fn divided(&self) -> bool { self.split.other.is_some() }

    /// The thread without the keyboard stands first, at the left or on top: the corner of the window is over it, not over the one in hand.
    pub(crate) fn other_first(&self) -> bool { self.split.other.as_ref().is_some_and(|o| o.edge.first()) }

    /// A new conversation asked for in the corner of the window opens in the thread under that corner.
    pub(crate) fn new_in_corner(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.other_first() { self.focus_other(window, cx); }
        self.show(None, window, cx);
    }

    #[cfg(feature = "puppet")]
    pub(crate) fn split_with(&mut self, id: Option<&str>, cx: &mut Context<Self>) { self.divide(id, Edge::Right, cx); }
    /// With the other side still to be chosen.
    pub(crate) fn split_right(&mut self, cx: &mut Context<Self>) { self.divide(None, Edge::Right, cx); }

    /// There are two conversations on screen, each with its row in the bar.
    pub(super) fn tied(&self) -> bool { self.parts.stage.page == crate::stage::Page::Chat && self.chat.is_some() && self.split.other.as_ref().is_some_and(|o| !o.picking && o.chat.is_some()) }

    /// It is on screen too, on the side that does not have the keyboard.
    pub(super) fn beside(&self, id: &str) -> bool {
        self.split.other.as_ref().is_some_and(|o| !o.picking && o.chat.as_deref() == Some(id))
    }

    /// Closes the side in hand: the other one stays, and takes the keyboard.
    pub(crate) fn leave_side(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_other(window, cx);
        self.join(cx);
    }

    pub(super) fn divide(&mut self, id: Option<&str>, edge: Edge, cx: &mut Context<Self>) {
        let target = id.filter(|id| Some(*id) != self.chat.as_deref());
        if let Some(other) = self.split.other.as_mut().filter(|o| target.is_none() || o.chat.as_deref() == target) {
            other.edge = edge;
        } else {
            let rows = target.and_then(|id| self.desk.read(|s| s.chat(id).map(|c| c.items.len() + 1)));
            if target.is_some() && rows.is_none() { return; }
            let list = ListState::new(rows.unwrap_or(0), ListAlignment::Bottom, px(600.));
            list.set_follow_mode(FollowMode::Tail);
            self.split.other = Some(Other { edge, chat: target.map(str::to_owned), picking: target.is_none(), list, fraction: 0.5 });
        }
        self.split.hover = None;
        self.parts.sides.target = None;
        self.remeasure();
        cx.notify();
    }

    pub(super) fn join(&mut self, cx: &mut Context<Self>) {
        self.split.other = None;
        self.split.resizing = None;
        self.remeasure();
        cx.notify();
    }

    // When following the other chat through a sidebar click or notification, keep both
    // histories at their physical positions. A third chat replaces only the focused one.
    pub(super) fn swap_lists(&mut self, next: &Option<String>) -> bool {
        let Some(o) = &mut self.split.other else { return false };
        if o.picking || &o.chat != next { return false; }
        o.chat = self.chat.clone();
        o.edge = o.edge.opposite();
        std::mem::swap(&mut o.list, &mut self.list);
        std::mem::swap(&mut self.parts.typing.head, &mut self.split.head);
        self.seen = self.list.item_count();
        self.shape = (next.clone(), self.seen.saturating_sub(1), false);
        self.list.remeasure();
        o.list.remeasure();
        true
    }

    pub(super) fn sync_split(&mut self) {
        let Some(o) = &mut self.split.other else { return };
        let Some(id) = &o.chat else { return };
        let Some(rows) = self.desk.read(|s| s.chat(id).map(|c| c.items.len() + 1)) else {
            self.split.other = None;
            return;
        };
        let old = o.list.item_count();
        if rows < old { o.list.reset(rows); }
        else if rows > old { let start = old.saturating_sub(1); o.list.splice(start..old, rows - start); }
        else { o.list.remeasure_items(rows - 1..rows); }
    }

    fn focus_other(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(o) = &self.split.other else { return };
        if o.picking { return; }
        self.show(o.chat.clone(), window, cx);
        self.fields.text.update(cx, |f, cx| f.focus(window, cx));
    }

    pub(crate) fn aside_head(&mut self) -> &mut (std::path::PathBuf, crate::typing::git::Head) { &mut self.split.head }
    pub(super) fn swap_memory(&mut self) {
        std::mem::swap(&mut self.front, &mut self.split.front);
        std::mem::swap(&mut self.parts.typing.head, &mut self.split.head);
    }

    /// One click is enough for a button of the other side: it takes the keyboard, and the press goes on to the button that is
    /// now in the same place. Only for the row of the field: a press on what was said is not known to fall on the same thing.
    fn press_other(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (before, on_tools) = (self.chat.clone(), self.split.tools.get().contains(&at));
        self.focus_other(window, cx);
        if !on_tools || self.chat == before { return; }
        // The first frame lays it out and the second one finds it there.
        window.on_next_frame(move |window, _| window.on_next_frame(move |window, cx| {
            let (button, modifiers) = (MouseButton::Left, Modifiers::default());
            window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button, position: at, modifiers, click_count: 1, first_mouse: false }), cx);
            window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button, position: at, modifiers, click_count: 1 }), cx);
        }));
    }

    fn picker(&self, edge: Edge, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let mut choices = self.desk.read(|s| s.talks().filter(|c| Some(&c.id) != self.chat.as_ref())
            .map(|c| (c.updated, c.id.clone(), c.title.clone())).collect::<Vec<_>>());
        choices.sort_by(|a, b| b.0.total_cmp(&a.0));
        let row = |id: String, icon: &str, name: String| {
            div().id(SharedString::from(format!("split-choice-{id}"))).flex_none().w_full().h(px(36.)).px(px(10.)).flex().items_center()
                .rounded(px(9.)).gap(px(10.)).cursor_pointer().hover(move |s| s.bg(l.ink.opacity(0.07)))
                .child(glyph(icon, 16., l.soft)).child(div().min_w_0().truncate().text_size(text::BODY).child(name))
        };
        let new = self.chat.is_some().then(|| row(String::new(), "square-pen", t!("Nueva conversación").into())
            .on_click(cx.listener(move |room, _, window, cx| {
                if let Some(o) = &mut room.split.other { o.picking = false; }
                room.focus_other(window, cx);
            })));
        div().flex_1().min_h_0().flex().flex_col().items_center().justify_center().px(px(16.)).pb(px(18.))
            .child(div().id("split-choices").w_full().max_w(px(340.)).max_h_full().overflow_y_scroll().flex().flex_col()
                .children(new).children(choices.into_iter().map(|(_, id, name)| {
                    row(id.clone(), "message-circle", name).on_click(cx.listener(move |room, _, _, cx| room.divide(Some(&id), edge, cx)))
                }))).into_any_element()
    }

    fn other_pane(&mut self, edge: Edge, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let other = self.split.other.as_ref().unwrap();
        let (id, picking, list_state, chosen) = (other.chat.clone(), other.picking, other.list.clone(), other.edge);
        let title = if picking { t!("Elige otro hilo").to_owned() } else {
            id.as_ref().and_then(|id| self.desk.read(|s| s.chat(id).map(|c| c.title.clone())))
                .unwrap_or_else(|| t!("Nueva conversación").to_owned())
        };
        let left = if edge.first() && cfg!(target_os = "macos") { geometry::LIGHTS * (1. - self.parts.sides.rail.value().clamp(0., 1.)) } else { 0. };
        let right = if matches!(edge, Edge::Right | Edge::Top) { self.corner() } else { 0. };
        let close = tip("tip join-split", t!("Cerrar este lado")).below().child(
            crate::sides::bare("join-split", "x", t!("Cerrar este lado"), false, cx)
                .on_click(cx.listener(|room, _, _, cx| room.join(cx))));
        // The first of the two carries what belongs to the corner of the window, also without the keyboard. Its empty box, with
        // the bar in, would still take a gap, which the title gives back.
        let away = 1.0 - self.parts.sides.rail.value().clamp(0., 1.);
        let corner = edge.first().then(|| crate::sides::rail_button(self, cx));
        let back = if corner.is_some() { -8. * (1. - away) } else { 0. };
        let head = div().h(px(geometry::HEAD)).flex_none().pl(px(14. + left)).pr(px(10. + right)).flex().items_center().gap(px(8.))
            .children(corner)
            .child(div().id("split-title").ml(px(back)).flex_1().min_w_0().truncate().text_size(text::BODY).font_weight(FontWeight::SEMIBOLD).text_color(l.soft)
                .when(!picking, |d| d.cursor_pointer().on_click(cx.listener(|room, _, w, cx| room.focus_other(w, cx)))).child(title))
            .child(close);
        let pane = div().id("other-thread").flex().flex_col().size_full().overflow_hidden().bg(l.ink.opacity(0.018)).child(head);
        if picking { return pane.child(self.picker(chosen, cx)).into_any_element(); }
        let field = self.composer_aside(id.clone(), self.split.field.clone(), self.split.tools.clone(), window, cx);
        let me = cx.weak_entity();
        let rows = id.map(|id| list(list_state, move |at, window, cx| {
            me.update(cx, |room, cx| room.thread_item(&id, at, true, window, cx)).unwrap_or_else(|_| Empty.into_any_element())
        }).size_full());
        // The first click focuses this thread. Until then, its actions must never fire
        // against the focused conversation. Wheel events still reach its own list.
        pane.child(div().flex_1().min_h_0().relative().flex().flex_col()
            .child(div().flex_1().min_h_0().mt(px(10.)).opacity(QUIET).children(rows))
            .child(div().flex_none().opacity(QUIET).child(field))
            .child(div().id("activate-thread").absolute().inset_0().block_mouse_except_scroll().cursor_pointer()
                .on_click(cx.listener(|room, e: &ClickEvent, window, cx| room.press_other(e.position(), window, cx))))).into_any_element()
    }

    /// The line between two halves. It lies over where they touch and takes no room of its own: neither the ground nor the light
    /// of a message reached what it took, and a pale strip was seen beside it. `at` is how far along it is.
    fn divider(&self, across: bool, of: Grip, at: f32, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let resizing = self.split.resizing == Some(of);
        let mut grip = div().id(("thread-divider", of as usize)).absolute().flex().items_center().justify_center().occlude()
            .cursor(if across { CursorStyle::ResizeLeftRight } else { CursorStyle::ResizeUpDown })
            .when(across, |d| d.top_0().ml(px(-4.)).w(px(9.)).h_full()).when(!across, |d| d.left_0().mt(px(-4.)).h(px(9.)).w_full())
            .child(div().absolute().bg(l.ink.opacity(0.12)).when(across, |d| d.left(px(4.)).w(px(1.)).h_full())
                .when(!across, |d| d.top(px(4.)).h(px(1.)).w_full()))
            .child(div().rounded_full().bg(if resizing { l.hue } else { l.ink.opacity(0.22) })
                .when(across, |d| d.w(px(3.)).h(px(34.))).when(!across, |d| d.h(px(3.)).w(px(34.))))
            .on_mouse_down(MouseButton::Left, cx.listener(move |room, e: &MouseDownEvent, _, cx| {
                if e.click_count == 2 {
                    match of { Grip::Panel => room.split.over = None, Grip::Threads => if let Some(o) = &mut room.split.other { o.fraction = 0.5; } }
                } else { room.split.resizing = Some(of); }
                cx.stop_propagation();
                cx.notify();
            }));
        grip = if across { grip.left(relative(at)) } else { grip.top(relative(at)) };
        if resizing {
            let me = cx.weak_entity();
            grip = grip.child(canvas(|_, _, _| {}, move |_, _, window, _| {
                let held = me.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Capture {
                    let _ = held.update(cx, |room, cx| {
                        if e.pressed_button != Some(MouseButton::Left) { room.split.resizing = None; }
                        else {
                            let b = match of { Grip::Threads => room.split.bounds.get(), Grip::Panel => room.split.half.get() };
                            let delta = e.position - b.origin;
                            let (pos, length) = if across { (delta.x, b.size.width) } else { (delta.y, b.size.height) };
                            let part = share(f32::from(pos) / f32::from(length).max(1.), length.into(), across);
                            match of { Grip::Panel => room.split.over = Some(part), Grip::Threads => if let Some(o) = &mut room.split.other { o.fraction = part; } }
                        }
                        cx.notify();
                    });
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| if phase == DispatchPhase::Capture {
                    let _ = me.update(cx, |room, cx| { room.split.resizing = None; cx.notify(); });
                });
            }).absolute().size_0());
        }
        grip.into_any_element()
    }

    /// Whether what the thread opens goes under it. The canvas needs the whole height, and half of a low window has room for
    /// one thing. It is asked of the window and not of what was drawn, which changes with the answer.
    pub(crate) fn panel_under(&self, window: &Window) -> bool {
        let Some(o) = &self.split.other else { return false };
        if self.side.or(self.parts.sides.drawn) == Some(Side::Canvas) || self.parts.stage.view() != View::Chat { return false; }
        let view = window.viewport_size();
        let (wide, high) = (f32::from(view.width) - geometry::BAR * self.parts.sides.rail.goal(), f32::from(view.height));
        let edge = o.edge.fit(wide, high);
        let part = if edge.across() { 1. } else if edge.first() { 1. - o.fraction } else { o.fraction };
        high * part >= 480.
    }
    pub(crate) fn half_width(&self) -> f32 { self.split.half.get().size.width.into() }

    pub(super) fn workspace(&mut self, column: AnyElement, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let chat = div().relative().overflow_hidden().child(self.parts.card.menus.measure()).child(column);
        let shown = self.parts.sides.panel.value().clamp(0., 1.);
        let active = if self.panel_under(window) {
            let half = self.split.half.clone();
            let high = f32::from(half.get().size.height);
            let under = (self.parts.sides.drawn.is_some() && shown > 0.001).then(|| {
                let tall = (high * (1. - share(self.split.over.unwrap_or(OVER), high, false))).max(0.);
                let what = crate::pane::of(self, crate::pane::Kind::Panel, cx);
                // Laid out once at its whole height and uncovered, as when it is beside the chat.
                div().flex_none().w_full().relative().opacity(shown)
                    .child(div().relative().w_full().h(px(tall * shown)).overflow_hidden().child(div().absolute().top_0().left_0().w_full().h(px(tall)).child(what)))
                    .child(self.divider(false, Grip::Panel, 0., cx))
            });
            div().size_full().relative().flex().flex_col().child(canvas(move |b, _, _| half.set(b), |_, _, _, _| {}).absolute().inset_0())
                .child(chat.flex_1().min_h_0().w_full()).children(under)
        } else { chat.size_full() };
        if self.parts.stage.view() != View::Chat { return active.into_any_element(); }
        let bounds = self.split.bounds.clone();
        let b = bounds.get();
        let (width, height) = (f32::from(b.size.width), f32::from(b.size.height));
        let mut frame = div().id("thread-workspace").size_full().relative().flex()
            .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().inset_0())
            .on_drag_move::<Carried>(cx.listener(|room, e: &DragMoveEvent<Carried>, _, cx| {
                let b = e.bounds;
                let hover = (b.contains(&e.event.position) && Some(&e.drag(cx).id) != room.chat.as_ref()).then(|| {
                    let p = e.event.position - b.origin;
                    Edge::at(p.x / b.size.width, p.y / b.size.height).fit(b.size.width.into(), b.size.height.into())
                });
                if room.split.hover != hover { room.split.hover = hover; cx.notify(); }
            }))
            .on_drop(cx.listener(|room, held: &Carried, _, cx| {
                if let Some(edge) = room.split.hover.take() && room.chat.as_ref() != Some(&held.id) {
                    room.divide(Some(&held.id), edge, cx);
                }
            }));
        if let Some(other) = &self.split.other {
            let edge = other.edge.fit(width, height);
            let across = edge.across();
            let fraction = share(other.fraction, if across { width } else { height }, across);
            let mut passive = self.other_pane(edge, window, cx);
            if !cx.reduce_motion() {
                let way = if edge.first() { -18. } else { 18. };
                let from = if across { point(way, 0.) } else { point(0., way) };
                passive = crate::feel::arrive("split-arrives", div().size_full().child(passive), 0.24, from, crate::feel::ease_out).into_any_element();
            }
            let (first, last) = if edge.first() { (passive, active.into_any_element()) } else { (active.into_any_element(), passive) };
            let slot = || div().relative().overflow_hidden().min_w_0().min_h_0();
            frame = frame.when(!across, |d| d.flex_col())
                .child(slot().flex_none().when(across, |d| d.w(relative(fraction)).h_full()).when(!across, |d| d.h(relative(fraction)).w_full()).child(first))
                .child(slot().flex_1().child(last))
                .child(self.divider(across, Grip::Threads, fraction, cx));
        } else { frame = frame.child(active); }
        if cx.has_active_drag() {
            // Over the field it goes with the message, and nothing is divided.
            if let Some(edge) = self.split.hover.filter(|_| !self.aimed(super::field::FIELD, cx)) {
                let l = Look::of(cx);
                let shade = div().absolute().when(edge.across(), |d| d.w(relative(0.5)).h_full())
                    .when(!edge.across(), |d| d.h(relative(0.5)).w_full())
                    .when(edge == Edge::Right, |d| d.right_0()).when(edge == Edge::Bottom, |d| d.bottom_0())
                    .child(div().absolute().inset(px(7.)).rounded(px(16.)).bg(l.hue.opacity(0.10)).border_1().border_color(l.hue.opacity(0.6))
                        // Away from the pointer, which carries the name of the thread over the middle.
                        .flex().justify_center().py(px(56.)).map(|d| if edge == Edge::Top { d.items_end() } else { d.items_start() }).child(floating(&l, 12., 0.08).px(px(14.)).py(px(9.)).text_size(text::BODY).child(edge.name())));
                frame = frame.child(shade);
            }
        } else { self.split.hover = None; }
        frame.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    // Not `*`: it would bring the `test` of GPUI over the one of Rust.
    use super::{Edge, share};
    #[test]
    fn four_drop_zones_and_focus_swap() {
        for (x, y, edge) in [(0.05, 0.6, Edge::Left), (0.9, 0.5, Edge::Right), (0.5, 0.1, Edge::Top), (0.4, 0.85, Edge::Bottom)] {
            assert_eq!(Edge::at(x, y), edge);
            assert_eq!(edge.opposite().opposite(), edge);
            assert_ne!(edge.first(), edge.opposite().first());
        }
    }
    #[test]
    fn a_narrow_chat_stacks_without_losing_order() {
        assert_eq!(Edge::Left.fit(610., 800.), Edge::Top);
        assert_eq!(Edge::Right.fit(610., 800.), Edge::Bottom);
        assert_eq!(Edge::Bottom.fit(920., 410.), Edge::Right);
        assert_eq!(share(0.1, 900., true), 0.4);
        assert_eq!(share(0.95, 600., false), 0.6);
        assert_eq!(share(0.99, 0., true), 0.5);
    }
}
