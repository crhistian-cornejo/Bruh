//! The columns of the big window, each a view of its own. A frame that only the landscape or a spinner asked for draws again the
//! column it is in, and the others give back what they drew: without this every step of a small thing laid out the whole window.
//!
//! A column is given back only when nothing it shows can have changed: nobody touches the window, the room said nothing and no
//! small state of the window (a caret, the light of a list) moved. And every two seconds it is drawn anyway. What turns for ever in
//! one goes in a layer of its own (`spark`).
pub use bruh_ui::spark;
use crate::{feel::RowLight, float, room::Room, stage};
use gpui::{prelude::*, *};
use gpui_component::input::{EditorState, InputState, TextareaState};
use std::{cell::{Cell, RefCell}, rc::Rc, time::{Duration, Instant}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Rail, Column, Place, Panel, /** Of the conversation in the column. */ Head, Talk, Field, /** The agents at the edge of the chat while the bar is away. */ Dock }
const KINDS: [Kind; 8] = [Kind::Rail, Kind::Column, Kind::Place, Kind::Panel, Kind::Head, Kind::Talk, Kind::Field, Kind::Dock];
/// How long after the last movement of the hand everything is still drawn each time.
const TOUCHED: f64 = 1.5;
/// The longest a column is given back without looking.
const STALE: Duration = Duration::from_secs(2);

thread_local!(static ALL: RefCell<(Vec<WeakEntity<Pane>>, Option<EntityId>)> = const { RefCell::new((Vec::new(), None)) });
/// Something that is read while drawing and is no view changed: whoever may show it is drawn again. The caret of the message
/// blinks all the time, and it is only of its field.
fn stirred(who: EntityId, cx: &mut App) {
    let told: Vec<_> = ALL.with_borrow(|(all, field)| all.iter().enumerate().filter(|(n, _)| *field != Some(who) || *n == Kind::Field as usize).filter_map(|(_, p)| p.upgrade()).collect());
    for pane in told { pane.update(cx, |_, cx| cx.notify()); }
}
/// The states that say they changed by themselves, without the room knowing. They are not views, so the column they are in would
/// not be drawn again for them. One of another type that is read while drawing goes here too.
pub fn watch(cx: &mut App) {
    fn follow<T: 'static>(cx: &mut App) { cx.observe_new::<T>(|_, _, cx| { let who = cx.entity_id(); cx.observe_self(move |_, cx| stirred(who, cx)).detach() }).detach(); }
    follow::<InputState>(cx);
    follow::<TextareaState>(cx);
    follow::<EditorState>(cx);
    follow::<RowLight>(cx);
    follow::<bool>(cx);
    follow::<crate::typing::effort::Knob>(cx);
    follow::<crate::speech::Pick>(cx);
}

// How many times each has been made, for the script that measures.
#[cfg(feature = "puppet")]
thread_local!(pub static DRAWN: Cell<[usize; 8]> = const { Cell::new([0; 8]) });

pub struct Pane { room: WeakEntity<Room>, kind: Kind, _told: [Subscription; 2],
    /// Something was said to it since it was last laid out by its contents, and how tall it was then.
    news: bool, tall: Rc<Cell<f32>>,
    /// What turns in it, painted right after it.
    over: Option<Entity<spark::Layer>> }
impl Render for Pane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = self.kind;
        #[cfg(feature = "puppet")]
        DRAWN.with(|d| { let mut all = d.get(); all[kind as usize] += 1; d.set(all); });
        if let Some(over) = &self.over { spark::again(over, cx); }
        self.room.update(cx, |room, cx| room.pane(kind, window, cx)).unwrap_or_else(|_| Empty.into_any_element())
    }
}

/// The panes of this window, and whether what they keep is still true.
#[derive(Default)]
pub struct State { panes: Vec<Entity<Pane>>, whole: Option<Instant>, keeps: bool,
    /// The landscape of a new chat goes under its column and not in it, so that its steps leave the column alone.
    pub lifted: bool,
    /// The column shows a conversation, drawn in three parts. GPUI gives back nothing of what is inside a view that it draws again
    /// out of its cache, so the column itself is then never kept: only its parts are.
    pub parted: bool,
    /// The panel holds the conversation, which floats over its canvas: then it is the panel that is never kept.
    pub hosted: bool,
    /// What the bar said of the conversations the last time they changed.
    pub outline: u64,
    /// The whole window is drawn a moment after the last news that were only told to the conversation.
    late: Option<Task<()>> }
impl State {
    /// The column that holds the others, as a small thing in it would tell it.
    #[cfg(feature = "puppet")]
    pub fn nudge(&self, cx: &mut App) { let id = self.panes.get(Kind::Column as usize).map(Entity::entity_id); if let Some(id) = id { cx.notify(id); } }
    /// The bar at the left alone, as the light of one of its rows does.
    #[cfg(feature = "puppet")]
    pub fn nudge_bar(&self, cx: &mut App) { let id = self.panes.get(Kind::Rail as usize).map(Entity::entity_id); if let Some(id) = id { cx.notify(id); } }
    /// How many things turn over each column.
    #[cfg(feature = "puppet")]
    pub fn sparks(&self, cx: &App) -> Vec<usize> { self.panes.iter().map(|p| p.read(cx).over.as_ref().map_or(0, |o| spark::count(o, cx))).collect() }
    /// Only the words of the conversation have something new: what the others show has not changed.
    fn words(&self, cx: &mut App) { for kind in [Kind::Column, Kind::Talk] { if let Some(pane) = self.panes.get(kind as usize) { pane.update(cx, |_, cx| cx.notify()); } } }
}
pub fn start(room: &mut Room, cx: &mut Context<Room>) {
    let me = cx.entity();
    room.parts.panes.panes = KINDS.iter().map(|&kind| cx.new(|cx| Pane {
        room: me.downgrade(), kind, news: true, tall: Rc::default(), over: (kind != Kind::Column).then(|| spark::of(cx.entity_id(), cx)),
        _told: [cx.observe(&me, |_, _, cx| cx.notify()), cx.observe_self(|pane: &mut Pane, _| pane.news = true)],
    })).collect();
    ALL.with(|a| *a.borrow_mut() = (room.parts.panes.panes.iter().map(Entity::downgrade).collect(), Some(room.fields.text.entity_id())));
}
/// More of the same answer: only its column hears it now. Whatever else had changed with it, and nobody thought of, is seen in the
/// end, though no other frame is ever asked for: the last news waits those two seconds and tells everyone.
pub fn words(room: &mut Room, cx: &mut Context<Room>) {
    room.parts.panes.words(cx);
    room.parts.panes.late = Some(cx.spawn(async move |room, cx| {
        cx.background_executor().timer(STALE).await;
        let _ = room.update(cx, |_, cx| cx.notify());
    }));
}
/// Before a frame of the big window: whether the columns may give back what they had.
pub fn begin(room: &mut Room, window: &Window) {
    let touched = (window.is_window_active() || window.is_window_hovered()) && float::pressed() < TOUCHED;
    let s = &mut room.parts.panes;
    let fresh = s.whole.is_some_and(|w| w.elapsed() < STALE);
    s.keeps = (!touched || pretending()) && fresh && room.parts.stage.shape == stage::Shape::Room;
    if !s.keeps { room.parts.panes.whole = Some(Instant::now()); }
}
/// The column, as large as what holds it.
pub fn of(room: &Room, kind: Kind, cx: &App) -> AnyElement {
    let s = &room.parts.panes;
    let Some(pane) = s.panes.get(kind as usize).cloned() else { return Empty.into_any_element() };
    let over = pane.read(cx).over.clone();
    let what = if s.keeps && !(kind == Kind::Column && s.parted) && !(kind == Kind::Panel && s.hosted) { pane.cached(StyleRefinement::default().size_full()).into_any_element() } else { div().size_full().child(pane).into_any_element() };
    div().size_full().relative().child(what).children(over).into_any_element()
}

/// One that is as tall as what it has: it keeps its height only while nobody told it anything.
pub fn tall(room: &Room, kind: Kind, cx: &mut App) -> AnyElement {
    let s = &room.parts.panes;
    let Some(pane) = s.panes.get(kind as usize).cloned() else { return Empty.into_any_element() };
    let (news, tall, over) = pane.update(cx, |p, _| (std::mem::replace(&mut p.news, false), p.tall.clone(), p.over.clone()));
    let place = div().w_full().flex_none().relative();
    if s.keeps && !news && tall.get() > 0.0 { return place.child(pane.cached(StyleRefinement::default().w_full().flex_none().h(px(tall.get())))).children(over).into_any_element(); }
    place.child(pane).children(over).child(canvas(move |b, _, _| tall.set(b.size.height.into()), |_, _, _, _| {}).absolute().inset_0()).into_any_element()
}

/// The script that measures has no hand on the window, but whoever runs it may be moving theirs.
#[cfg(feature = "puppet")]
pub static ALONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn pretending() -> bool {
    #[cfg(feature = "puppet")]
    return ALONE.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(feature = "puppet"))]
    false
}
