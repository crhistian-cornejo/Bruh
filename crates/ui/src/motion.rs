//! How Bruh answers to the hand: quick to respond and gentle to settle, with the same few movements everywhere. The springs are the
//! ones of SwiftUI, by the same formula, so a movement copied from the Swift app keeps its numbers. All of them end: at rest nothing
//! asks for frames. Who asked for less motion sees where things end.
#![allow(dead_code)]
use gpui::{prelude::*, *};
use std::{cell::{Cell, RefCell}, f32::consts::PI, rc::Rc, time::{Duration, Instant}};

/// `.spring(duration:bounce:)` of SwiftUI. From −1, very flat, to 1, that never stops.
pub fn spring(duration: f32, bounce: f32) -> SpringConfig {
    let turn = 2.0 * PI / duration;
    SpringConfig::new(turn * turn, if bounce >= 0.0 { 4.0 * PI * (1.0 - bounce) / duration } else { 4.0 * PI / (duration + 4.0 * PI * bounce) }, 1.0)
}
/// `.smooth`, `.snappy` and `.bouncy` of SwiftUI.
pub fn smooth(duration: f32) -> SpringConfig { spring(duration, 0.0) }
pub fn snappy(duration: f32) -> SpringConfig { spring(duration, 0.15) }
pub fn bouncy(duration: f32) -> SpringConfig { spring(duration, 0.3) }
/// A thing that is taken from one place to another.
pub fn glide() -> SpringConfig { spring(0.26, 0.16) }
/// A button that comes back up. Down it goes at once.
pub fn lift() -> SpringConfig { spring(0.34, 0.45) }
/// A part of a list that opens or folds: it takes a little less to go than to come.
pub fn fold(opening: bool) -> SpringConfig { smooth(if opening { 0.3 } else { 0.24 }) }

/// A cubic curve, as `.timingCurve` of SwiftUI and `cubic-bezier` of CSS.
pub fn curve(x1: f32, y1: f32, x2: f32, y2: f32) -> impl Fn(f32) -> f32 + Copy + 'static {
    move |x| {
        if x <= 0.0 { return 0.0; }
        if x >= 1.0 { return 1.0; }
        let at = |a: f32, b: f32, t: f32| { let u = 1.0 - t; 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t };
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..22 { let t = (low + high) / 2.0; if at(x1, x2, t) < x { low = t } else { high = t } }
        at(y1, y2, (low + high) / 2.0)
    }
}
pub fn ease_out(t: f32) -> f32 { curve(0.0, 0.0, 0.58, 1.0)(t) }
pub fn ease_in(t: f32) -> f32 { curve(0.42, 0.0, 1.0, 1.0)(t) }
pub fn ease_in_out(t: f32) -> f32 { curve(0.42, 0.0, 0.58, 1.0)(t) }
pub fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn tint(a: Hsla, b: Hsla, t: f32) -> Hsla { let (a, b, t): (Rgba, Rgba, f32) = (a.into(), b.into(), t.clamp(0.0, 1.0)); Rgba { r: mix(a.r, b.r, t), g: mix(a.g, b.g, t), b: mix(a.b, b.b, t), a: mix(a.a, b.a, t) }.into() }

/// A number that moves, for what is painted by hand or lives in a view. A new goal half way keeps the speed it had.
#[derive(Clone, Copy, Debug)]
pub struct Moving { state: SpringState, goal: f32, config: SpringConfig, at: Instant, tween: Option<(f32, f32, Instant, fn(f32) -> f32)> }
impl Default for Moving { fn default() -> Moving { Moving::new(0.0) } }
impl Moving {
    pub fn new(value: f32) -> Moving { Moving { state: SpringState { position: value, velocity: 0.0 }, goal: value, config: smooth(0.2), at: Instant::now(), tween: None } }
    pub fn goal(&self) -> f32 { self.goal }
    pub fn value(&self) -> f32 { self.value_at(Instant::now()) }
    pub fn value_at(&self, now: Instant) -> f32 {
        if let Some((from, long, start, ease)) = self.tween { return mix(from, self.goal, ease(((now - start).as_secs_f32() / long).min(1.0))); }
        let s = self.config.step(self.state, self.goal, (now - self.at).as_secs_f32());
        if self.config.is_settled(s, self.goal, 0.001) { self.goal } else { s.position }
    }
    pub fn moving(&self) -> bool {
        let now = Instant::now();
        if let Some((_, long, start, _)) = self.tween { return (now - start).as_secs_f32() < long; }
        !self.config.is_settled(self.config.step(self.state, self.goal, (now - self.at).as_secs_f32()), self.goal, 0.001)
    }
    /// Goes there with a spring. Nothing changes if it was already going.
    pub fn to(&mut self, goal: f32, config: SpringConfig) {
        if self.goal == goal { return; }
        let now = Instant::now();
        self.state = if self.tween.is_some() { SpringState { position: self.value_at(now), velocity: 0.0 } } else { self.config.step(self.state, self.goal, (now - self.at).as_secs_f32()) };
        (self.goal, self.config, self.at, self.tween) = (goal, config, now, None);
    }
    /// Goes there in a fixed time, along a curve.
    pub fn ease(&mut self, goal: f32, seconds: f32, ease: fn(f32) -> f32) {
        if self.goal == goal { return; }
        let from = self.value();
        (self.goal, self.tween) = (goal, Some((from, seconds.max(0.001), Instant::now(), ease)));
    }
    pub fn jump(&mut self, value: f32) { *self = Moving::new(value); }
    /// Adds speed, in units a second: what a hand that lets go leaves it, or the knock against an end. Its spring takes it from there.
    pub fn push(&mut self, speed: f32) {
        let now = Instant::now();
        let mut state = if self.tween.is_some() { SpringState { position: self.value_at(now), velocity: 0.0 } } else { self.config.step(self.state, self.goal, (now - self.at).as_secs_f32()) };
        state.velocity += speed;
        (self.state, self.at, self.tween) = (state, now, None);
    }
}

// MARK: Under the finger

/// How much it gives: the same few points whatever its size, so a long row does not shrink more than a small button.
pub fn depth(width: f32, height: f32) -> f32 { (4.0 / width.max(height).max(1.0)).min(0.07) }

#[derive(Default)]
struct Finger { hot: bool, down: bool, size: Size<Pixels> }
/// What the face of a button knows: how lit it is, how sunk (1 is at rest) and whether it is held.
#[derive(Clone, Copy)]
pub struct Press { pub light: f32, pub scale: f32, pub held: bool }
/// A button that sinks. The place it takes never moves; its face, drawn inside, shrinks by a few points and comes back with a spring.
/// It takes `on_click`, `says` and the rest as any other element, and sizes and paddings go to its place.
#[derive(IntoElement)]
pub struct Tap { base: Stateful<Div>, id: ElementId, face: Box<dyn FnOnce(Press, &mut Window, &mut App) -> AnyElement>, lit: bool, over: Vec<AnyElement> }
/// `face` draws it. Give it `size_full` or let it have its natural size.
pub fn tap<E: IntoElement>(id: impl Into<ElementId>, face: impl FnOnce(Press, &mut Window, &mut App) -> E + 'static) -> Tap {
    let id = id.into();
    Tap { base: div().id(id.clone()).flex().flex_none().items_center().justify_center().cursor_pointer(), id, face: Box::new(move |p, w, cx| face(p, w, cx).into_any_element()), lit: false, over: vec![] }
}
impl Tap { /// It stays lit, as the open tab of a row of tabs.
    pub fn lit(mut self, on: bool) -> Tap { self.lit = on; self } }
impl Styled for Tap { fn style(&mut self) -> &mut StyleRefinement { self.base.style() } }
impl InteractiveElement for Tap { fn interactivity(&mut self) -> &mut Interactivity { self.base.interactivity() } }
impl StatefulInteractiveElement for Tap {}
/// What goes over its face and does not sink with it, as a small count.
impl ParentElement for Tap { fn extend(&mut self, all: impl IntoIterator<Item = AnyElement>) { self.over.extend(all) } }
impl RenderOnce for Tap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key: SharedString = format!("tap-{}", self.id).into();
        let finger = window.use_keyed_state(ElementId::Name(key.clone()), cx, |_, _| Finger::default());
        let (over, down, size) = { let f = finger.read(cx); (f.hot, f.down, f.size) };
        let hot = over || self.lit;
        let (give, face) = (depth(f32::from(size.width), f32::from(size.height)), self.face);
        let (a, b, c, d) = (finger.clone(), finger.clone(), finger.clone(), finger);
        let still = cx.reduce_motion();
        // Down at once, as a key; up with a little spring.
        let config = if down { smooth(0.06) } else { lift() };
        self.base
            .on_hover(move |on, _, cx| a.update(cx, |f, cx| { f.hot = *on; if !on { f.down = false; } cx.notify(); }))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| b.update(cx, |f, cx| { f.down = true; cx.notify(); }))
            .on_mouse_up(MouseButton::Left, move |_, _, cx| c.update(cx, |f, cx| { f.down = false; cx.notify(); }))
            .relative()
            .child(canvas(move |bounds, _, cx| if d.read(cx).size != bounds.size { d.update(cx, |f, _| f.size = bounds.size) }, |_, _, _, _| {}).absolute().inset_0())
            .child(div().size_full().flex().items_center().justify_center().with_spring(ElementId::Name(format!("{key}-a").into()), SpringAnimation::new(config).to(if down && !still { 1.0 } else { 0.0 }), move |place, sunk| {
                place.child(Lit { key: format!("{key}-b").into(), hot, over, held: down, scale: 1.0 - give * sunk, face: Some(face) })
            }))
            .children(self.over)
    }
}
#[derive(IntoElement)]
struct Lit { key: SharedString, hot: bool, over: bool, held: bool, scale: f32, face: Option<Box<dyn FnOnce(Press, &mut Window, &mut App) -> AnyElement>> }
impl RenderOnce for Lit {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let light = window.use_keyed_state(ElementId::Name(self.key.clone()), cx, |_, _| Moving::new(0.0));
        let still = cx.reduce_motion();
        let (value, moving) = light.update(cx, |l, _| { let goal = if self.hot { 1.0 } else { 0.0 }; if still { l.jump(goal) } else { l.ease(goal, 0.13, ease_out) } (l.value(), l.moving()) });
        if moving { window.request_animation_frame(); }
        let face = self.face.take().map(|f| f(Press { light: value, scale: self.scale, held: self.held }, window, cx));
        // Its icons move with the pointer and not with the light: an open tab stays lit, but its icon is at rest.
        let stir = sway(ElementId::Name(format!("{}-c", self.key).into()), self.over, window, cx);
        let play = once(ElementId::Name(format!("{}-d", self.key).into()), self.over, window, cx);
        div().size_full().flex().items_center().justify_center().opacity(if self.held { 0.82 } else { 1.0 }).children(face.map(|inside| Stirred { by: stir, play, over: None, inside }))
    }
}

/// How far the icons of a button are in their movement: there with a little spring, back with none. Still for who asked for less motion.
fn sway(id: ElementId, over: bool, window: &mut Window, cx: &mut App) -> f32 {
    if cx.reduce_motion() { return 0.0; }
    follow(id, if over { 1.0 } else { 0.0 }, if over { spring(0.42, 0.28) } else { smooth(0.3) }, window, cx)
}
/// What an icon does once each time the pointer comes: it goes on to its end even if the pointer leaves, and the end is the start.
/// If the pointer comes back while it is still at it, it does it again when it ends: cut in the middle it would jump.
fn once(id: ElementId, over: bool, window: &mut Window, cx: &mut App) -> f32 {
    if cx.reduce_motion() { return 0.0; }
    let kept = window.use_keyed_state(id, cx, |_, _| Turn::default());
    let p = kept.update(cx, |k, _| k.at(over, Instant::now()));
    if kept.read(cx).from.is_some() { window.request_animation_frame(); }
    p
}
/// Whether the pointer is there, since when the icon moves, and whether it owes another turn.
#[derive(Default)]
struct Turn { over: bool, from: Option<Instant>, again: bool }
impl Turn {
    /// How far it has got, from 0 to 1; 0 is at rest.
    fn at(&mut self, over: bool, now: Instant) -> f32 {
        // Written down also when it leaves: otherwise only the first visit would count.
        let was = std::mem::replace(&mut self.over, over);
        let came = over && !was;
        if came { if self.from.is_none() { self.from = Some(now); } else { self.again = true; } }
        let p = self.from.map_or(0.0, |from| now.duration_since(from).as_secs_f32() / crate::icons::LONG);
        if p < 1.0 { return p; }
        self.from = (std::mem::take(&mut self.again) && self.over).then_some(now);
        0.0
    }
}
/// What moves the icons of a button that is not a `Tap`, as the ones that open a menu. It adds no box of its own.
pub fn stir(id: impl Into<ElementId>, inside: impl IntoElement) -> Stir { Stir { id: id.into(), inside: inside.into_any_element() } }
#[derive(IntoElement)]
pub struct Stir { id: ElementId, inside: AnyElement }
impl RenderOnce for Stir {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let over = window.use_keyed_state(ElementId::Name(format!("stir {:?}", self.id).into()), cx, |_, _| false);
        let by = sway(ElementId::Name(format!("sway {:?}", self.id).into()), *over.read(cx), window, cx);
        let play = once(ElementId::Name(format!("once {:?}", self.id).into()), *over.read(cx), window, cx);
        Stirred { by, play, over: Some(over), inside: self.inside }
    }
}
/// Its icons are drawn while it is laid out, so it is then that they are told how much to move.
struct Stirred { by: f32, play: f32, over: Option<Entity<bool>>, inside: AnyElement }
impl Element for Stirred {
    type RequestLayoutState = ();
    type PrepaintState = Option<Hitbox>;
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        (crate::icons::stirred(self.by, self.play, || self.inside.request_layout(window, cx)), ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> Option<Hitbox> {
        self.inside.prepaint(window, cx);
        self.over.is_some().then(|| window.insert_hitbox(b, HitboxBehavior::Normal))
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), spot: &mut Option<Hitbox>, window: &mut Window, cx: &mut App) {
        self.inside.paint(window, cx);
        let (Some(over), Some(spot)) = (self.over.clone(), spot.clone()) else { return };
        let left = over.clone();
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| if phase == DispatchPhase::Capture {
            let now = spot.is_hovered(window);
            if *over.read(cx) != now { over.update(cx, |o, cx| { *o = now; cx.notify(); }); }
        });
        window.on_mouse_event(move |_: &MouseExitEvent, _, _, cx| if *left.read(cx) { left.update(cx, |o, cx| { *o = false; cx.notify(); }); });
    }
}

/// A number that goes to where it is told each time it is drawn, kept under its name.
pub fn follow(id: impl Into<ElementId>, goal: f32, config: SpringConfig, window: &mut Window, cx: &mut App) -> f32 {
    let kept = window.use_keyed_state(id, cx, |_, _| Moving::new(goal));
    let still = cx.reduce_motion();
    let (value, moving) = kept.update(cx, |m, _| { if still { m.jump(goal) } else { m.to(goal, config) } (m.value(), m.moving()) });
    if moving { window.request_animation_frame(); }
    value
}

// MARK: One light for a list

/// The light of a list goes from one row to the next with the pointer, instead of going out in one and coming on in the other.
/// Keep one for each list. `rows` wraps the list and `row` each of its rows.
pub struct RowLight { owner: Option<ElementId>, spot: [Moving; 4], shine: Moving, base: Point<Pixels>, radius: f32 }
impl RowLight {
    /// The pointer is over this one.
    pub fn on(&self, id: &str) -> bool { matches!(&self.owner, Some(ElementId::Name(n)) if n.as_ref() == id) }
    pub fn new(radius: f32) -> RowLight { RowLight { owner: None, spot: [Moving::new(0.0); 4], shine: Moving::new(0.0), base: point(px(0.0), px(0.0)), radius } }
    fn place(&mut self, b: Bounds<Pixels>, how: Option<SpringConfig>) {
        for (m, v) in self.spot.iter_mut().zip([b.origin.x - self.base.x, b.origin.y - self.base.y, b.size.width, b.size.height]) { let v = f32::from(v); match how { Some(c) => m.to(v, c), None => if m.goal() != v { m.jump(v) } } }
    }
}
/// The list, with its light drawn behind. It takes the styles of a column.
pub fn rows(light: &Entity<RowLight>, ink: Hsla) -> Div {
    let light = light.clone();
    div().relative().flex().flex_col().child(canvas(
        { let light = light.clone(); move |b, _, cx| light.update(cx, |l, _| l.base = b.origin) },
        move |b, _, window, cx| {
            let l = light.read(cx);
            let ([x, y, w, h], shine) = (l.spot.map(|m| px(m.value())), l.shine.value());
            if shine > 0.001 { window.paint_quad(fill(Bounds::new(b.origin + point(x, y), size(w, h)), ink.opacity(shine)).corner_radii(px(l.radius))); }
            if l.shine.moving() || l.spot.iter().any(Moving::moving) { window.request_animation_frame(); }
        }).absolute().inset_0())
}
/// A row that takes the light of its list. Give it no hover background of its own.
pub fn row(light: &Entity<RowLight>, id: impl Into<ElementId>) -> Stateful<Div> {
    let id = id.into();
    let place = Rc::new(RefCell::new(Bounds::<Pixels>::default()));
    let (light, moved, seen, owner) = (light.clone(), light.clone(), place.clone(), id.clone());
    div().id(id.clone()).relative()
        .on_hover(move |on, _, cx| light.update(cx, |l, cx| {
            let still = cx.reduce_motion();
            if *on {
                // From the dark it comes on where the pointer is; lit, it travels.
                let travel = l.shine.goal() > 0.0 && !still;
                l.place(*place.borrow(), travel.then(glide));
                l.owner = Some(id.clone());
                if still { l.shine.jump(1.0) } else { l.shine.ease(1.0, 0.13, ease_out) }
            } else if l.owner.as_ref() == Some(&id) { l.owner = None; if still { l.shine.jump(0.0) } else { l.shine.ease(0.0, 0.13, ease_out) } }
            cx.notify();
        }))
        .child(canvas(move |b, _, cx| { *seen.borrow_mut() = b; if moved.read(cx).owner.as_ref() == Some(&owner) { moved.update(cx, |l, _| if [b.origin.x - l.base.x, b.origin.y - l.base.y, b.size.width, b.size.height].iter().zip(&l.spot).any(|(now, kept)| kept.goal() != f32::from(*now)) { l.place(b, None) }); } }, |_, _, _, _| {}).absolute().inset_0())
}

// MARK: Folding

/// Like a drawer: what is in it stays still and keeps its size, and what changes is how much of it is seen. What is around goes with it.
/// It is only there while something of it shows, so a closed one costs nothing.
pub fn drawer(id: impl Into<ElementId>, open: bool, what: impl FnOnce(&mut Window, &mut App) -> AnyElement + 'static) -> Drawer { Drawer { id: id.into(), open, what: Box::new(what) } }
#[derive(IntoElement)]
pub struct Drawer { id: ElementId, open: bool, what: Box<dyn FnOnce(&mut Window, &mut App) -> AnyElement> }
impl RenderOnce for Drawer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Born open, it does not play its opening.
        let share = window.use_keyed_state(self.id.clone(), cx, |_, _| Moving::new(if self.open { 1.0 } else { 0.0 }));
        let still = cx.reduce_motion();
        let (value, moving) = share.update(cx, |s, _| { let goal = if self.open { 1.0 } else { 0.0 }; if still { s.jump(goal) } else { s.to(goal, fold(self.open)) } (s.value(), s.moving()) });
        if moving { window.request_animation_frame(); }
        if value <= 0.001 && !self.open { return div().into_any_element(); }
        let inside = (self.what)(window, cx);
        // How tall it all is, as last seen. Kept from one frame to the next: it cannot be asked while the window lays out.
        let tall = window.use_keyed_state(ElementId::Name(format!("tall {:?}", self.id).into()), cx, |_, _| Rc::new(Cell::new(0.0f32))).read(cx).clone();
        if value >= 0.999 && !moving { return div().w_full().on_children_prepainted(move |all, _, _| if let Some(b) = all.first() { tall.set(f32::from(b.size.height)) }).child(inside).into_any_element(); }
        div().w_full().opacity((value * 1.25 - 0.1).clamp(0.0, 1.0)).child(Cut { share: value.max(0.0), inside, tall }).into_any_element()
    }
}
/// Shows only a share of the height of what it holds, from the top.
struct Cut { share: f32, inside: AnyElement, tall: Rc<Cell<f32>> }
impl Element for Cut {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        // A very long list opens as one that fills the window.
        style.size.height = px(self.tall.get().min(900.0) * self.share).into();
        style.flex_shrink = 0.0;
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        let all = f32::from(self.inside.layout_as_root(size(AvailableSpace::Definite(b.size.width), AvailableSpace::MinContent), window, cx).height);
        if (all - self.tall.get()).abs() > 0.5 { self.tall.set(all); window.request_animation_frame(); }
        window.with_content_mask(Some(ContentMask { bounds: b, ..Default::default() }), |window| self.inside.prepaint_at(b.origin, window, cx));
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        window.with_content_mask(Some(ContentMask { bounds: b, ..Default::default() }), |window| self.inside.paint(window, cx));
    }
}

/// Comes in from a little away, with the curve given. Stays still for who asked for less motion.
pub fn arrive<E: IntoElement + Styled + 'static>(id: impl Into<ElementId>, what: E, seconds: f32, from: Point<f32>, ease: impl Fn(f32) -> f32 + 'static) -> AnimationElement<E> {
    what.with_animation(id, Animation::new(Duration::from_secs_f32(seconds)).with_easing(ease), move |e, t| e.relative().opacity(t.clamp(0.0, 1.0)).left(px((1.0 - t) * from.x)).top(px((1.0 - t) * from.y)))
}

#[cfg(test)]
mod tests {
    /// Each time the pointer comes the icon moves, also when it comes back in the middle, and at rest it asks for nothing.
    #[test]
    fn an_icon_moves_each_time_the_pointer_comes() {
        let (start, long) = (Instant::now(), crate::icons::LONG);
        let when = |turns: f32| start + Duration::from_secs_f32(long * turns);
        let mut k = Turn::default();
        assert!(k.at(false, start) == 0.0 && k.from.is_none());
        k.at(true, start);
        assert!((k.at(true, when(0.5)) - 0.5).abs() < 0.01);
        // It stays over it: once is enough.
        assert!(k.at(true, when(1.1)) == 0.0 && k.from.is_none());
        assert!(k.at(true, when(2.0)) == 0.0 && k.from.is_none());
        // Second visit; it leaves and comes back halfway: this turn ends and another follows.
        k.at(false, when(2.1));
        k.at(true, when(3.0));
        k.at(false, when(3.3));
        assert!((k.at(true, when(3.5)) - 0.5).abs() < 0.01);
        k.at(true, when(4.05));
        assert!(k.at(true, when(4.5)) > 0.4);
        assert!(k.at(true, when(5.1)) == 0.0 && k.from.is_none());
        // Gone before it ended: it ends, and nothing is owed.
        k.at(false, when(5.2));
        k.at(true, when(6.0));
        k.at(false, when(6.2));
        k.at(true, when(6.4));
        k.at(false, when(6.6));
        assert!(k.at(false, when(7.1)) == 0.0 && k.from.is_none());
    }
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{Moving, Turn, ease_in, ease_in_out, ease_out, smooth, spring};
    use std::time::{Duration, Instant};
    #[test]
    fn springs_are_the_ones_of_swiftui() {
        let s = spring(0.5, 0.0);
        // Spring(duration:0.5,bounce:0) says stiffness 157.91 and damping 25.13.
        assert!((s.stiffness - 157.913).abs() < 0.01 && (s.damping - 25.132).abs() < 0.01);
        assert!((s.canonical().1 - 1.0).abs() < 1e-4);
        assert!((spring(0.34, 0.45).canonical().1 - 0.55).abs() < 1e-4);
    }
    #[test]
    fn curves_begin_and_end_in_place() {
        for c in [ease_out, ease_in, ease_in_out] { assert_eq!((c(0.0), c(1.0)), (0.0, 1.0)); assert!(c(0.3) < c(0.6)); }
        assert!((ease_in_out(0.5) - 0.5).abs() < 1e-3);
    }
    #[test]
    fn a_new_goal_half_way_does_not_jump() {
        let mut m = Moving::new(0.0);
        m.to(100.0, smooth(0.3));
        std::thread::sleep(Duration::from_millis(60));
        let before = m.value();
        m.to(0.0, smooth(0.3));
        assert!(before > 1.0 && (m.value() - before).abs() < 12.0 && m.moving());
        std::thread::sleep(Duration::from_millis(900));
        assert!(m.value() == 0.0 && !m.moving());
    }
}
