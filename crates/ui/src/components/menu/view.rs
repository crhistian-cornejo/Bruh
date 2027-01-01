//! An open menu, with the ones that came out of its rows. It grows out of its button and goes back to it, and like the one of
//! Swift it never takes the keyboard from the field: it listens to the keys while it is open.
use super::{CORNER, EDGE, Entry, GENIE_IN, GENIE_OUT, Heard, Kind, Lamp, OUT, Panel, Plan, Rect, UNFOLD, arrival, beside, entrance, exit, place, room_beside, tall};
use crate::{beat::since, components::fading, controls::glyph, finish, icons::icon, motion::{Moving, ease_out, glide, stir}, theme::{Look, ground, shadow}};
use gpui::{prelude::*, *};
use gpui_component::ActiveTheme as _;
use std::{cell::Cell, rc::Rc, sync::OnceLock, time::{Duration, Instant}};

/// How far in from the edges of the window nothing may float, where its outline cuts it.
static RIM: OnceLock<fn(&App) -> f32> = OnceLock::new();
/// Said once, before the first window. Without it the menus have all of the window.
pub fn inside(rim: fn(&App) -> f32) { let _ = RIM.set(rim); }

/// The measured chat column, in window coordinates, shared by its header and overlays.
#[derive(Clone, Default)]
pub struct Scope(Rc<Cell<Bounds<Pixels>>>);
impl Scope {
    pub fn measure(&self) -> impl IntoElement {
        let bounds = self.0.clone();
        canvas(move |b, window, cx| {
            if bounds.replace(b) != b && is_open(cx) { window.request_animation_frame(); }
        }, |_, _, _, _| {}).absolute().inset_0()
    }

    pub fn bounds(&self) -> Bounds<Pixels> { self.0.get() }
    fn area(&self, view: Bounds<Pixels>) -> Rect { rect(self.0.get().intersect(&view)) }
}

fn rect(b: Bounds<Pixels>) -> Rect { Rect { x: b.origin.x.into(), y: b.origin.y.into(), w: b.size.width.into(), h: b.size.height.into() } }

/// Clip the animation and its shadow to the current chat bounds, even as a panel moves.
struct ScopedCards { scope: Scope, inside: AnyElement }
impl Element for ScopedCards {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        (self.inside.request_layout(window, cx), ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        let mask = ContentMask { bounds: self.scope.0.get(), ..Default::default() };
        window.with_content_mask(Some(mask), |window| { self.inside.prepaint(window, cx); });
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        let mask = ContentMask { bounds: self.scope.0.get(), ..Default::default() };
        window.with_content_mask(Some(mask), |window| self.inside.paint(window, cx));
    }
}

struct Level {
    entries: Vec<Entry>,
    plan: Plan,
    card: Rect,
    /// The corner it grows from, as a share of the card.
    from: (f32, f32),
    /// The row of the menu before that it came out of.
    row: Option<usize>,
    opened: Instant,
    /// Since when it is going, and the size and light it had then.
    leaving: Option<(Instant, f32, f32)>,
    hot: Option<usize>,
    /// The place of the light, which stays when nothing is lit.
    spot: usize,
    top: Moving,
    high: Moving,
    shine: Moving,
    scroll: f32,
    /// The button it comes out of as a genie, when it does.
    neck: Option<Rect>,
    /// The card that has no rows of its own, who had the keyboard before it, and its height on its way to another.
    panel: Option<(Panel, Option<FocusHandle>)>,
    height: Moving,
    /// The tallest it has been: its place is the one of that, so that its top does not move while it shrinks and grows.
    most: f32,
}
pub struct Menu { levels: Vec<Level>, gone: Vec<Level>, /** The one the arrows move. */ active: usize, screen: Rect, /** What it came out of, and whether it goes under it. */ button: (Rect, bool), window: AnyWindowHandle, scope: Option<(Scope, Rect)>, pressed: Option<(usize, usize)>, typed: String, typed_at: Instant, wait: Option<Task<()>>, _subs: Vec<Subscription> }
#[derive(Default)]
struct Current(Option<Entity<Menu>>);
impl Global for Current {}

fn current(cx: &App) -> Option<Entity<Menu>> { cx.try_global::<Current>().and_then(|c| c.0.clone()) }
pub fn is_open(cx: &App) -> bool { current(cx).is_some_and(|m| !m.read(cx).levels.is_empty()) }
pub fn close(cx: &mut App) { if let Some(m) = current(cx) { m.update(cx, |m, cx| m.close(cx)); } }
/// What goes over the whole window: `typing::over` puts it there.
pub fn layer(cx: &App) -> Option<AnyElement> { current(cx).map(|m| deferred(m).with_priority(3).into_any_element()) }

/// Opens a menu by the button that is at `button`, above it when there is room, or below with `down`.
pub fn open(entries: Vec<Entry>, button: Bounds<Pixels>, down: bool, window: &mut Window, cx: &mut App) { show(entries, button, down, None, window, cx) }
fn show(entries: Vec<Entry>, button: Bounds<Pixels>, down: bool, scope: Option<Scope>, window: &mut Window, cx: &mut App) {
    if entries.is_empty() { return; }
    let view = window.viewport_size();
    let rim = RIM.get().map_or(0.0, |rim| rim(cx));
    let screen = scope.as_ref().map_or_else(|| Rect { x: rim, y: rim, w: f32::from(view.width) - 2.0 * rim, h: f32::from(view.height) - 2.0 * rim }, |scope| scope.area(Bounds::new(point(px(0.0), px(0.0)), view)));
    if screen.w <= 2.0 * EDGE || screen.h <= 2.0 * EDGE { return; }
    let by = rect(button);
    let plan = measure(&entries, window, cx).within(screen);
    let plan = if scope.is_some() { plan.beside_chat(screen) } else { plan };
    let (card, up) = place(plan.wide, plan.tall, by, screen, down);
    if card.h <= 0.0 { return; }
    let gone = current(cx).map(|old| old.update(cx, |m, cx| {
        m.close(cx);
        if m.scope.is_none() == scope.is_none() { std::mem::take(&mut m.gone) } else { Vec::new() }
    })).unwrap_or_default();
    // Out of the middle of its button, wherever the edge of the window has pushed it.
    let mut first = Level::new(entries, plan, card, (((by.mid_x() - card.x) / card.w).clamp(0.0, 1.0), if up { 1.0 } else { 0.0 }), None);
    if scope.is_some() && !up && !cx.reduce_motion() { first.neck = Some(by); }
    let menu = cx.new(|cx: &mut Context<Menu>| {
        let weak = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            // A card of its own is asked with the menu let go: what it does may close it.
            let panel = weak.upgrade().and_then(|m| { let m = m.read(cx); m.levels.get(m.active)?.panel.as_ref().map(|(panel, _)| panel.key.clone()) });
            if let Some(key) = panel {
                match key(&event.keystroke, window, cx) {
                    Heard::Kept => cx.stop_propagation(),
                    Heard::Pass => {}
                    Heard::Back => { cx.stop_propagation(); let _ = weak.update(cx, |m, cx| { m.fold(m.active, cx); cx.notify(); }); }
                }
                return;
            }
            let _ = weak.update(cx, |m, cx| if m.key(&event.keystroke, window, cx) { cx.stop_propagation(); });
        });
        let active = cx.observe_window_activation(window, |m, window, cx| if !window.is_window_active() && !m.held(cx) { m.close(cx) });
        let bounds = cx.observe_window_bounds(window, move |m, window, cx| if window.viewport_size() != view {
            if m.scope.is_none() { m.close(cx); } else { cx.notify(); }
        });
        Menu { levels: vec![first], gone, active: 0, screen, button: (by, down), window: window.window_handle(), scope: scope.map(|scope| (scope, by)), pressed: None, typed: String::new(), typed_at: Instant::now() - Duration::from_secs(9), wait: None, _subs: vec![keys, active, bounds] }
    });
    cx.set_global(Current(Some(menu)));
    window.refresh();
}
fn measure(entries: &[Entry], window: &Window, cx: &App) -> Plan {
    let face = font(cx.theme().font_family.clone());
    Plan::new(entries, |text, size| {
        let run = TextRun { len: text.len(), font: face.clone(), color: black(), background_color: None, underline: None, strikethrough: None };
        f32::from(window.text_system().shape_line(text.to_owned().into(), px(size), &[run], None).width)
    })
}
/// A button that opens a menu. `face` is what is seen: it must not answer the click itself.
pub fn trigger(id: impl Into<ElementId>, down: bool, entries: impl Fn(&mut Window, &mut App) -> Vec<Entry> + 'static, face: impl IntoElement) -> Stateful<Div> { button(id, down, None, entries, face) }
/// The same, with the menu under it stretching out of it and drawn back into it.
pub fn trigger_genie(id: impl Into<ElementId>, scope: Scope, entries: impl Fn(&mut Window, &mut App) -> Vec<Entry> + 'static, face: impl IntoElement) -> Stateful<Div> { button(id, true, Some(scope), entries, face) }
fn button(id: impl Into<ElementId>, down: bool, scope: Option<Scope>, entries: impl Fn(&mut Window, &mut App) -> Vec<Entry> + 'static, face: impl IntoElement) -> Stateful<Div> {
    let at = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let seen = at.clone();
    let id = id.into();
    div().id(id.clone()).relative().flex().flex_none().child(stir(id, face))
        .child(canvas(move |b, _, _| seen.set(b), |_, _, _, _| {}).absolute().inset_0())
        .on_click(move |_, window, cx| { cx.stop_propagation(); let all = entries(window, cx); show(all, at.get(), down, scope.clone(), window, cx) })
}

impl Level {
    fn new(entries: Vec<Entry>, plan: Plan, card: Rect, from: (f32, f32), row: Option<usize>) -> Level {
        let on = entries.iter().position(|e| e.on);
        let scroll = on.map_or(0.0, |i| plan.show(&entries, i, 0.0, card.h));
        Level { entries, plan, card, from, row, opened: Instant::now(), leaving: None, hot: None, spot: 0, top: Moving::new(0.0), high: Moving::new(0.0), shine: Moving::new(0.0), scroll, neck: None, panel: None, height: Moving::new(card.h), most: card.h }
    }
    fn has(&self, i: usize) -> bool { self.entries.get(i).is_some_and(Entry::unfolds) }
    fn light(&mut self, i: Option<usize>, still: bool) {
        if i == self.hot { return; }
        let was = self.hot;
        self.hot = i;
        let Some(i) = i else { if still { self.shine.jump(0.0) } else { self.shine.ease(0.0, 0.13, ease_out) } return };
        self.spot = i;
        let inset = if self.entries[i].roomy { super::ROW_INSET } else { 0.0 };
        let (top, high) = (self.plan.tops[i] + inset, tall(&self.entries[i]) - 2.0 * inset);
        if was.is_none() || still { self.top.jump(top); self.high.jump(high); } else { self.top.to(top, glide()); self.high.to(high, glide()); }
        if still { self.shine.jump(1.0) } else { self.shine.ease(1.0, 0.13, ease_out) }
    }
    fn look(&self, reduced: bool) -> (f32, f32) {
        // A genie only says how far out of its lamp it is.
        if self.neck.is_some() {
            return (match self.leaving { Some((at, from, _)) => from * (1.0 - since(at) / GENIE_OUT).max(0.0), None => (since(self.opened) / GENIE_IN).min(1.0) }, 1.0);
        }
        match self.leaving { Some((at, size, seen)) => exit(since(at), size, seen, reduced), None => entrance(since(self.opened), reduced) }
    }
    fn moving(&self) -> bool { self.leaving.is_some() || since(self.opened) < 0.75 || self.top.moving() || self.height.moving() || self.high.moving() || self.shine.moving() }
}

impl Menu {
    pub fn close(&mut self, cx: &mut Context<Self>) { self.fold(0, cx); self.pressed = None; self.wait = None; cx.notify(); }

    /// The panels may resize the chat without resizing the window. Keep the open rows and fit their cards again.
    fn fit_scope(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some((scope, button)) = &self.scope else { return; };
        let screen = scope.area(Bounds::new(point(px(0.0), px(0.0)), window.viewport_size()));
        if screen == self.screen { return; }
        self.screen = screen;
        self.pressed = None;
        if screen.w <= 2.0 * EDGE || screen.h <= 2.0 * EDGE { self.close(cx); return; }
        let by = Rect { x: button.x.min(screen.x + screen.w - button.w).max(screen.x), ..*button };
        for depth in 0..self.levels.len() {
            let level = &self.levels[depth];
            let plan = match &level.panel { Some((panel, _)) => Plan::bare(panel.wide, level.plan.tall).within(screen), None => measure(&level.entries, window, cx).beside_chat(screen) };
            let (card, from, neck) = if let Some(i) = level.row {
                let parent = &self.levels[depth - 1];
                let row_top = parent.card.y + parent.plan.tops[i] - parent.scroll;
                let seat = if level.panel.is_some() { super::panel_beside } else { beside };
                let (card, right) = seat(plan.wide, plan.tall, row_top, parent.card, screen);
                (card, (if right { 0.0 } else { 1.0 }, ((row_top - card.y) / card.h).clamp(0.0, 1.0)), None)
            } else {
                let (card, up) = place(plan.wide, plan.tall, by, screen, true);
                (card, (((by.mid_x() - card.x) / card.w).clamp(0.0, 1.0), if up { 1.0 } else { 0.0 }), (!up && !cx.reduce_motion()).then_some(by))
            };
            let level = &mut self.levels[depth];
            level.scroll = level.scroll.min(plan.most(card.h));
            (level.plan, level.card, level.from, level.neck) = (plan, card, from, neck);
        }
    }
    fn fold(&mut self, depth: usize, cx: &mut Context<Self>) {
        let reduced = cx.reduce_motion();
        while self.levels.len() > depth {
            let mut level = self.levels.pop().expect("there is one");
            let (size, seen) = level.look(reduced);
            level.leaving = Some((Instant::now(), size, seen));
            // The keyboard goes back to who had it, unless someone else has taken it by then.
            if let Some((panel, Some(before))) = level.panel.as_mut().map(|(panel, before)| (panel.focus.clone(), before.take())) {
                let window = self.window;
                cx.defer(move |cx| { let _ = window.update(cx, |_, window, cx| if panel.contains_focused(window, cx) { before.focus(window, cx) }); });
            }
            self.gone.push(level);
        }
        self.active = self.active.min(self.levels.len().saturating_sub(1));
    }
    /// The card of its own that is open, if any: it is always the last.
    fn panel(&self) -> Option<&Panel> { self.levels.last()?.panel.as_ref().map(|(panel, _)| panel) }
    fn held(&self, cx: &App) -> bool { self.panel().is_some_and(|p| (p.held)(cx)) }
    /// Opens what a row has inside, instead of what another one had. `asked`: with a click or a key, and not because the pointer rests.
    fn unfold(&mut self, depth: usize, i: usize, asked: bool, window: &mut Window, cx: &mut Context<Self>) {
        if depth >= self.levels.len() || (!asked && self.held(cx)) { return; }
        if let Some(next) = self.levels.get(depth + 1) { if next.row == Some(i) { return; } self.fold(depth + 1, cx); }
        let level = &self.levels[depth];
        let entry = &level.entries[i];
        if let Some(opens) = entry.opens.clone() { self.unfold_panel(depth, i, asked, opens, window, cx); return; }
        if entry.children.is_empty() { return; }
        let entries = entry.children.clone();
        let (row_top, row_high) = (level.card.y + level.plan.tops[i] - level.scroll, tall(entry));
        let plan = measure(&entries, window, cx).within(self.screen);
        let (card, right) = beside(plan.wide, plan.tall, row_top, level.card, self.screen);
        let from = (if right { 0.0 } else { 1.0 }, ((row_top + row_high / 2.0 - card.y) / card.h).clamp(0.0, 1.0));
        self.levels.push(Level::new(entries, plan, card, from, Some(i)));
        cx.notify();
    }
    fn unfold_panel(&mut self, depth: usize, i: usize, asked: bool, opens: super::Opens, window: &mut Window, cx: &mut Context<Self>) {
        let before = window.focused(cx);
        let panel = opens(window, cx);
        let plan = Plan::bare(panel.wide, (panel.tall)(cx)).within(self.screen);
        let parent = &self.levels[depth];
        let row = if room_beside(plan.wide, parent.card, self.screen) { Some(i) } else {
            // With no room at its side it takes the place of the menu, which is too much for a pointer that only rests.
            if !asked { return; }
            self.fold(0, cx);
            None
        };
        let mut level = Level::new(vec![], plan, Rect::default(), (0.0, 0.0), row);
        level.height.jump(level.plan.tall);
        level.most = level.plan.tall;
        (level.card, level.from) = self.seat(&level, self.levels.last());
        panel.focus.focus(window, cx);
        level.panel = Some((panel, before));
        self.levels.push(level);
        // It has the keyboard from the start, also when it is the pointer that opened it.
        self.active = self.levels.len() - 1;
        cx.notify();
    }
    /// Where a card of its own goes with the height it has now, and the corner it grows from.
    fn seat(&self, level: &Level, parent: Option<&Level>) -> (Rect, (f32, f32)) {
        let (wide, high, most) = (level.plan.wide, level.height.value(), level.most);
        let cut = |card: Rect| Rect { h: card.h.min(high), ..card };
        match (level.row, parent) {
            (Some(i), Some(parent)) => {
                let (top, middle) = (parent.card.y + parent.plan.tops[i] - parent.scroll, tall(&parent.entries[i]) / 2.0);
                // Out of a menu that went up it does not go down over what that one left in sight.
                let from = if parent.from.1 >= 1.0 { parent.card.y + parent.card.h - most + super::PAD } else { top };
                let (card, right) = super::panel_beside(wide, most, from, parent.card, self.screen);
                let card = cut(card);
                (card, (if right { 0.0 } else { 1.0 }, ((top + middle - card.y) / card.h.max(1.0)).clamp(0.0, 1.0)))
            }
            _ => {
                let (by, down) = self.button;
                let (card, up) = place(wide, most, by, self.screen, down);
                let card = cut(card);
                (card, (((by.mid_x() - card.x) / card.w.max(1.0)).clamp(0.0, 1.0), if up { 1.0 } else { 0.0 }))
            }
        }
    }
    /// What is inside may ask for another height while it is open.
    fn fit_panel(&mut self, cx: &App) {
        let Some(last) = self.levels.len().checked_sub(1) else { return };
        let Some(goal) = self.panel().map(|p| (p.tall)(cx)) else { return };
        let level = &mut self.levels[last];
        if cx.reduce_motion() { level.height.jump(goal) } else { level.height.to(goal, glide()) }
        level.plan.tall = goal;
        level.most = level.most.max(goal);
        let seat = self.seat(&self.levels[last], last.checked_sub(1).map(|p| &self.levels[p]));
        (self.levels[last].card, self.levels[last].from) = seat;
    }
    fn under(&self, x: f32, y: f32) -> Option<usize> {
        if !self.screen.has(x, y) || self.scope.as_ref().is_some_and(|(scope, _)| !rect(scope.0.get()).has(x, y)) { return None; }
        self.levels.iter().rposition(|l| l.card.has(x, y))
    }
    fn point(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (x, y, still) = (f32::from(at.x), f32::from(at.y), cx.reduce_motion());
        let under = self.under(x, y);
        // Away from every row, the one a menu came from stays lit.
        for d in 0..self.levels.len() {
            if Some(d) != under { let child = self.levels.get(d + 1).and_then(|l| l.row); if under.is_none_or(|u| d > u) { self.levels[d].light(child, still); } }
        }
        let Some(d) = under else { cx.notify(); return };
        let child = self.levels.get(d + 1).and_then(|l| l.row);
        let level = &self.levels[d];
        let Some(i) = level.plan.row(&level.entries, y - level.card.y + level.scroll) else { self.levels[d].light(child, still); cx.notify(); return };
        self.wait = None;
        // While a card of its own is open it keeps the keys, wherever the pointer goes.
        self.active = if self.panel().is_some() { self.levels.len() - 1 } else { d };
        for up in 0..d { let row = self.levels[up + 1].row; self.levels[up].light(row, still); }
        self.levels[d].light(Some(i), still);
        cx.notify();
        if Some(i) == child || (child.is_none() && !self.levels[d].has(i)) { return; }
        // A moment first: the pointer may only be crossing this row on its way to the menu at the side.
        self.wait = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs_f32(UNFOLD)).await;
            let _ = this.update_in(cx, |m, window, cx| {
                // A row with nothing inside only puts away the menu of another one.
                if m.levels.get(d).is_some_and(|l| !l.has(i)) { if !m.held(cx) { m.fold(d + 1, cx); cx.notify(); } } else { m.unfold(d, i, false, window, cx) }
            });
        }));
    }
    fn press(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        // The click that closes a menu does nothing else, as in any other.
        let Some(d) = self.under(x, y) else { self.close(cx); return };
        let level = &self.levels[d];
        if level.neck.is_some() && since(level.opened) < GENIE_IN { return; }
        self.pressed = level.plan.row(&level.entries, y - level.card.y + level.scroll).map(|i| (d, i));
        if self.scope.is_none() && let Some((d, i)) = self.pressed.take() { self.pick(d, i, window, cx); }
    }
    fn release(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        let Some((d, i)) = self.pressed.take().filter(|(d, _)| self.under(x, y) == Some(*d)) else { return; };
        let level = &self.levels[d];
        if level.plan.row(&level.entries, y - level.card.y + level.scroll) == Some(i) { self.pick(d, i, window, cx); }
    }
    fn pick(&mut self, d: usize, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.levels.get(d).is_some_and(|l| Plan::usable(&l.entries, i)) { return; }
        let still = cx.reduce_motion();
        self.levels[d].light(Some(i), still);
        let entry = &self.levels[d].entries[i];
        if entry.unfolds() { self.wait = None; self.unfold(d, i, true, window, cx); return; }
        let run = entry.run.clone();
        self.close(cx);
        // In the next turn, so that what it opens does not find the menu in the way.
        if let Some(run) = run { window.defer(cx, move |window, cx| run(window, cx)); }
    }
    /// Lights a row from the keyboard and brings it into sight.
    fn go(&mut self, i: Option<usize>, cx: &mut Context<Self>) {
        let Some(i) = i else { return };
        self.wait = None;
        self.fold(self.active + 1, cx);
        let still = cx.reduce_motion();
        let level = &mut self.levels[self.active];
        level.light(Some(i), still);
        level.scroll = level.plan.show(&level.entries, i, level.scroll, level.card.h);
    }
    fn enter(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.wait = None;
        self.unfold(self.active, i, true, window, cx);
        // A card of its own already has the keyboard.
        if self.panel().is_some() || self.levels.len() <= self.active + 1 { return; }
        self.active += 1;
        let still = cx.reduce_motion();
        let level = &mut self.levels[self.active];
        if let Some(first) = Plan::next(&level.entries, None, 1) { level.light(Some(first), still); }
    }
    /// Whether the menu keeps the key.
    fn key(&mut self, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(level) = self.levels.get(self.active) else { return false };
        let m = &stroke.modifiers;
        let command = if cfg!(target_os = "macos") { m.platform } else { m.control };
        if m.platform || m.control || m.alt {
            // The keys that a row shows work with the menu open; any other closes it and goes on its way.
            let hit = (0..level.entries.len()).find(|&i| command && !m.shift && !m.alt && Plan::usable(&level.entries, i) && !level.entries[i].key.is_empty() && level.entries[i].key.eq_ignore_ascii_case(&stroke.key));
            if let Some(i) = hit { self.pick(self.active, i, window, cx); return true; }
            self.close(cx);
            return false;
        }
        let (hot, recent) = (level.hot, self.typed_at.elapsed() < Duration::from_millis(800));
        let has_more = hot.is_some_and(|i| level.has(i));
        match stroke.key.as_str() {
            "escape" => if self.active > 0 { self.fold(self.active, cx) } else { self.close(cx) },
            "down" => { let i = Plan::next(&level.entries, hot, 1); self.go(i, cx) }
            "up" => { let i = Plan::next(&level.entries, hot, -1); self.go(i, cx) }
            "left" => if self.active > 0 { self.fold(self.active, cx) },
            "right" => if let (true, Some(i)) = (has_more, hot) { self.enter(i, window, cx) },
            // A space may be part of the name being typed.
            "space" if !self.typed.is_empty() && recent => { self.typed.push(' '); self.typed_at = Instant::now(); let i = Plan::find(&level.entries, &self.typed); self.go(i, cx) }
            "enter" | "space" => if let Some(i) = hot { if has_more { self.enter(i, window, cx) } else { self.pick(self.active, i, window, cx) } },
            _ => {
                let letters = stroke.key_char.clone().unwrap_or_else(|| stroke.key.clone());
                // Its own letter does it at once, unless a name is being typed. Also in a menu the pointer opened: its letters are in sight.
                let own = (self.active..self.levels.len()).rev().filter(|_| (self.typed.is_empty() || !recent) && !m.shift).find_map(|depth| {
                    let all = &self.levels[depth].entries;
                    (0..all.len()).find(|&i| Plan::usable(all, i) && !all[i].letter.is_empty() && all[i].letter.eq_ignore_ascii_case(&letters)).map(|i| (depth, i))
                });
                if let Some((depth, i)) = own { self.pick(depth, i, window, cx); return true; }
                if letters.chars().count() == 1 && letters.chars().all(char::is_alphanumeric) {
                    if !recent { self.typed.clear(); }
                    self.typed.push_str(&letters);
                    self.typed_at = Instant::now();
                    let i = Plan::find(&level.entries, &self.typed);
                    self.go(i, cx)
                }
            }
        }
        cx.notify();
        true
    }
    fn roll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
        let Some(d) = self.under(x, y) else { self.close(cx); return };
        // It rolls its own list.
        if self.levels[d].panel.is_some() { return; }
        let by = f32::from(event.delta.pixel_delta(px(12.0)).y);
        let level = &mut self.levels[d];
        level.scroll = (level.scroll - by).clamp(0.0, level.plan.most(level.card.h));
        self.point(event.position, window, cx);
    }
}

/// What a row shows, on the box that has been put where it goes.
fn dress(row: Div, level: &Level, i: usize, t: f32, l: Look, s: f32, reduced: bool, window: &mut Window, cx: &mut App) -> Div {
    let e = &level.entries[i];
    let z = move |v: f32| px(v * s);
        match e.kind {
            Kind::Line => row.flex().items_center().px(z(10.0)).child(div().w_full().h(px(1.0)).bg(l.ink.opacity(0.09))),
            // One with a picture names a group: its mark in the column of the rows, and a hairline to the edge that draws itself.
            Kind::Header if e.picture.is_some() => {
                let order = if level.from.1 > 0.5 { level.entries.len() - 1 - i } else { i };
                let (delay, duration) = if level.neck.is_some() { (GENIE_IN * 0.5, GENIE_IN * 0.62) } else { (0.05, 0.32) };
                let drawn = if reduced { 1.0 } else { ease_out((t - delay - (order as f32 * 0.014).min(0.11)) / duration) };
                // As the menu goes, it draws back.
                let gone = level.leaving.map_or(0.0, |(at, ..)| ease_out(since(at) / OUT));
                let ink = l.ink.opacity(0.17);
                row.flex().items_center().gap(z(8.0)).px(z(12.0)).pt(z(6.0))
                    .child(div().flex_none().w(z(18.0)).flex().justify_center().children(e.picture.as_ref().map(|draw| draw(window, cx))))
                    .child(div().flex_none().w(z(level.plan.column())).flex().overflow_hidden().text_size(z(11.5)).line_height(z(14.0)).font_weight(FontWeight::SEMIBOLD).child(fading(e.title.clone())))
                    .child(div().flex_1().h(px(1.0)).child(div().h_full().w(relative(drawn * (1.0 - gone))).bg(linear_gradient(90.0, linear_color_stop(ink, 0.3), linear_color_stop(ink.opacity(0.0), 1.0)))))
            }
            Kind::Header => row.flex().items_center().px(z(12.0)).text_size(z(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(l.soft).child(div().truncate().child(e.title.clone())),
            Kind::Row => row.child(stir(SharedString::from(format!("{i} {}", e.title)), face(e, level.plan.pictures, level.plan.tight(), l, s, window, cx))),
        }
}

/// The ground of a card on its way out of a button: what else comes out of a lamp uses the same.
pub fn smoke(lamp: Lamp, l: &Look) -> impl IntoElement + use<> {
    let tall_now = (lamp.bottom - lamp.top).max(0.0);
    let ground_color = ground(l);
    let edge = l.ink.opacity(0.11);
    canvas(|_, _, _| {}, move |_, _, window, _| {
        if tall_now < 1.0 { return; }
        const SLICES: usize = 56;
        // Closer together at both ends, where the corners turn.
        let at = |i: usize| lamp.top + (lamp.bottom - lamp.top) * (0.5 - 0.5 * (std::f32::consts::PI * i as f32 / SLICES as f32).cos());
        let outline = |mut path: PathBuilder, down: f32| {
            path.move_to(point(px(lamp.sides(lamp.top).0), px(lamp.top + down)));
            for i in 0..=SLICES { path.line_to(point(px(lamp.sides(at(i)).1), px(at(i) + down))); }
            for i in (0..=SLICES).rev() { path.line_to(point(px(lamp.sides(at(i)).0), px(at(i) + down))); }
            path.close();
            path.build()
        };
        // A soft shadow out of faint copies, each a little lower.
        for (down, dark) in [(9.0, 0.012), (7.0, 0.016), (5.0, 0.02), (3.5, 0.024), (2.0, 0.028), (1.0, 0.032)] { if let Ok(path) = outline(PathBuilder::fill(), down) { window.paint_path(path, black().opacity(dark)); } }
        if let Ok(path) = outline(PathBuilder::fill(), 0.0) { window.paint_path(path, ground_color); }
        if let Ok(path) = outline(PathBuilder::stroke(px(1.0)), 0.0) { window.paint_path(path, edge); }
    }).absolute().inset_0()
}

/// The card on its way out of its button or back into it: its ground takes the shape of the lamp's smoke and the rows ride on it,
/// closer together while it is short and squeezed to its width where each one is.
fn genie(level: &Level, neck: Rect, p: f32, l: Look, window: &mut Window, cx: &mut App) -> Div {
    let r = level.card;
    let lamp = Lamp::new(r, neck, p);
    let t = if level.leaving.is_some() { 9.0 } else { since(level.opened) };
    let tall_now = (lamp.bottom - lamp.top).max(0.0);
    let seen = ((tall_now / r.h - 0.35) / 0.55).clamp(0.0, 1.0);
    let smoke = smoke(lamp, &l);
    let mut rows = vec![];
    if seen > 0.0 {
        for (i, e) in level.entries.iter().enumerate() {
            let high = tall(e);
            let middle = lamp.top + (level.plan.tops[i] + high / 2.0 - level.scroll) / r.h * tall_now;
            if middle < lamp.top || middle > lamp.bottom { continue; }
            let (left, right) = lamp.sides(middle);
            // Its mark stays at one edge and its clock at the other, and the words die away in what is left between them.
            let wide = ((right - left) / r.w).clamp(0.0, 1.0);
            let shown = seen * ((wide - 0.4) / 0.4).clamp(0.0, 1.0);
            if shown <= 0.0 { continue; }
            let row = div().absolute().left(px(left)).top(px(middle - high / 2.0)).w(px(right - left)).h(px(high)).overflow_hidden().opacity(shown);
            rows.push(dress(row, level, i, t, l, 1.0, false, window, cx));
        }
    }
    div().absolute().inset_0().text_color(l.ink).child(smoke).children(rows)
}

fn card(level: &Level, l: Look, reduced: bool, window: &mut Window, cx: &mut App) -> Div {
    let (mut s, seen) = level.look(reduced);
    if let Some(neck) = level.neck {
        if s < 1.0 { return genie(level, neck, s, l, window, cx); }
        s = 1.0;
    }
    let z = move |v: f32| px(v * s);
    let (r, from) = (level.card, level.from);
    let (x, y) = (r.x + from.0 * r.w * (1.0 - s), r.y + from.1 * r.h * (1.0 - s));
    let count = level.entries.len();
    let t = if level.leaving.is_some() { 9.0 } else { since(level.opened) };
    // It keeps its size while its card grows round it: what is written in it cannot be drawn at another scale.
    let panel = level.panel.as_ref().map(|(panel, _)| div().absolute().left(px(-from.0 * r.w * (1.0 - s))).top(px(-from.1 * r.h * (1.0 - s))).w(px(r.w)).h(px(r.h)).child(panel.view.clone()));
    let rolls = panel.is_none();
    let light = (level.shine.value() > 0.001).then(|| div().absolute().left(z(5.0)).w(z(r.w - 10.0)).top(z(level.top.value() - level.scroll)).h(z(level.high.value())).rounded(z(9.0)).bg(l.ink.opacity(0.10 * level.shine.value())));
    let rows = level.entries.iter().enumerate().map(|(i, e)| {
        let (dy, k) = arrival(i, count, from.1 > 0.5, t, reduced);
        let row = div().absolute().left_0().w_full().top(z(level.plan.tops[i] - level.scroll + dy)).h(z(tall(e))).opacity(k);
        dress(row, level, i, t, l, s, reduced, window, cx)
    });
    let fade = |top: bool| { let (a, b) = (ground(&l), ground(&l).opacity(0.0)); div().absolute().left_0().w_full().h(z(18.0)).map(|d| if top { d.top_0().rounded_t(z(CORNER)) } else { d.bottom_0().rounded_b(z(CORNER)) }).bg(linear_gradient(180.0, linear_color_stop(if top { a } else { b }, 0.0), linear_color_stop(if top { b } else { a }, 1.0))) };
    div().absolute().left(px(x)).top(px(y)).w(z(r.w)).h(z(r.h)).opacity(seen).rounded(z(CORNER)).bg(ground(&l))
        .shadow(finish::seated(shadow(0.22, 12.0, 4.0))).overflow_hidden().text_color(l.ink)
        .children(light).children(rows).children(panel)
        .when(rolls && level.scroll > 1.0, |d| d.child(fade(true)))
        .when(rolls && level.scroll < level.plan.most(r.h) - 1.0, |d| d.child(fade(false)))
        // The edge is drawn over the rows, as Swift does: it takes no width from them.
        .child(div().absolute().inset_0().rounded(z(CORNER)).border_1().border_color(l.ink.opacity(0.11)))
        .child(finish::lip(CORNER * s, 0.0, finish::edge_light(&l)))
}
fn face(e: &Entry, pictures: bool, tight: bool, l: Look, s: f32, window: &mut Window, cx: &mut App) -> Div {
    let z = move |v: f32| px(v * s);
    let ink = if e.danger { l.bad } else { l.ink };
    div().size_full().flex().items_center().gap(z(8.0)).px(z(12.0)).opacity(if e.off { 0.4 } else { 1.0 })
        .when(pictures, |d| d.child(div().flex_none().size(z(18.0)).flex().items_center().justify_center().children(e.art.as_ref().map(|name| glyph(name, 18.0 * s, ink))).children(e.logo.as_ref().map(|draw| draw(16.0 * s, window, cx))).children(e.picture.as_ref().map(|draw| draw(window, cx)))))
        .child(div().min_w_0().flex().flex_col().gap(z(1.0))
            // In a list with clocks a long title dies away before it reaches them; elsewhere it ends in three dots.
            .child(div().text_size(z(13.0)).line_height(z(16.0)).when(e.danger, |d| d.text_color(l.bad))
                .map(|d| if e.tail.is_some() { d.flex().min_w_0().overflow_hidden().child(fading(e.title.clone())) } else { d.truncate().child(e.title.clone()) }))
            .when(!e.note.is_empty(), |d| d.child(div().truncate().text_size(z(11.0)).line_height(z(14.0)).text_color(l.soft).child(e.note.clone()))))
        .child(div().flex_1().min_w(z(6.0)))
        .map(|d| if let Some(tail) = e.tail.as_ref().filter(|_| !tight) { d.child(div().flex_none().text_size(z(11.0)).text_color(l.soft).font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))).child(tail(window, cx))) }
            else if !e.children.is_empty() || e.opens.is_some() && e.letter.is_empty() { d.child(icon("chevron-right").size(z(12.0)).text_color(l.soft)) }
            else if e.on { d.child(icon("check").size(z(16.0)).text_color(l.ink)) }
            else if !e.key.is_empty() { d.child(div().flex_none().text_size(z(11.5)).text_color(l.soft).child(format!("{}{}", if cfg!(target_os = "macos") { "⌘" } else { "Ctrl " }, e.key.to_uppercase()))) }
            else if !e.letter.is_empty() { d.child(div().flex_none().size(z(18.0)).flex().items_center().justify_center().rounded(z(5.0)).bg(l.ink.opacity(0.06)).text_size(z(10.5)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(e.letter)) }
            else { d })
}

impl Render for Menu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.fit_scope(window, cx);
        self.fit_panel(cx);
        let (l, reduced) = (Look::of(cx), cx.reduce_motion());
        self.gone.retain(|g| g.leaving.is_some_and(|(at, _, _)| since(at) < if g.neck.is_some() { GENIE_OUT } else { OUT } + 0.02));
        if self.levels.is_empty() && self.gone.is_empty() {
            let me = cx.entity();
            cx.defer(move |cx| if current(cx).is_some_and(|m| m == me) { cx.set_global(Current(None)); });
        }
        if self.levels.iter().chain(&self.gone).any(Level::moving) { window.request_animation_frame(); }
        let cards = self.gone.iter().chain(&self.levels).filter(|level| level.card.h > 0.0).map(|level| card(level, l, reduced, window, cx)).collect::<Vec<_>>();
        let inside = div().absolute().inset_0().children(cards).into_any_element();
        let cards = if let Some((scope, _)) = &self.scope { ScopedCards { scope: scope.clone(), inside }.into_any_element() } else { inside };
        div().absolute().inset_0().when(!self.levels.is_empty(), |d| d.occlude()
            .on_mouse_move(cx.listener(|m, e: &MouseMoveEvent, window, cx| m.point(e.position, window, cx)))
            .on_any_mouse_down(cx.listener(|m, e: &MouseDownEvent, window, cx| {
                cx.stop_propagation(); window.prevent_default();
                if m.scope.is_none() || e.button == MouseButton::Left { m.press(e.position, window, cx); }
                else if m.under(e.position.x.into(), e.position.y.into()).is_none() { m.close(cx); }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|m, e: &MouseUpEvent, window, cx| if m.scope.is_some() { cx.stop_propagation(); m.release(e.position, window, cx); }))
            .on_scroll(cx.listener(|m, e: &ScrollEvent, window, cx| { cx.stop_propagation(); m.roll(e, window, cx) })))
            .child(cards)
    }
}
