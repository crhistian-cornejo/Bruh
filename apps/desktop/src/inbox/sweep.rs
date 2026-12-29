//! «Limpiar»: a sheet that says what would go, where and how, asks once more and does it in the app each thing lives in. What cannot be
//! done over there is only hidden here, and it is said so. Nothing goes without passing through both steps.
use super::{motion::Motion, *};
use bruh_core::inbox::sweep::{Candidate, Capabilities, Cause, LocalWhy, MailClean, Options, RealAction, WaClean, action_for, cause_of, groups, mutes, single_action};
use bruh_system::waline;

/// How tall one of a group is, open.
const ITEM: f32 = 42.0;
/// The corner of the sheet, and the air to what is inside it: a row has the corner that runs along with it.
const ROUND: f32 = 22.0;
const AIR: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage { /// What would go, to choose.
    Review, /// All that will be done, once more and in few lines.
    Confirm, Running, /// Some could not be.
    Failed }

/// Those that go for the same cause, or because the user chose them, and in the same way.
type Key = (Option<Cause>, RealAction);
struct Block { key: Key, ids: Vec<String>, sources: Vec<Source> }

/// One that could go, as it was when the sheet opened: what is confirmed is what was seen. `cause` is none for what only goes because the
/// user chose it by hand.
struct One { item: Item, cause: Option<Cause>, reason: &'static str }
/// One that could not be, and whether it makes sense to try again.
struct Miss { id: String, why: String, again: bool }

pub struct Sweep {
    pub stage: Stage, open: Motion,
    all: Vec<One>, chosen: BTreeSet<String>,
    /// How many of those chosen are not touched, because somebody or something may still wait in them.
    skipped: usize,
    caps: Capabilities, opts: Options,
    folds: HashMap<Key, Motion>,
    /// Whoever sent junk is also silenced here.
    mute: bool,
    /// Which run this is: what an older one brings counts for nothing.
    run: Arc<Hand>, stopping: bool, done: usize, total: usize, step: Option<RealAction>,
    /// What came out well, by what was done, and what did not.
    went: BTreeMap<RealAction, usize>, missed: Vec<Miss>,
    /// To take back what was only hidden here.
    before: Vec<core::Before>, hidden: Vec<String>,
    scroll: ScrollHandle,
    /// For a script: the first of the next run fails.
    #[cfg(feature = "puppet")]
    pub trip: bool,
}
impl Sweep {
    /// Whether it is in sight, also while it leaves.
    pub fn seen(&self, clock: &motion::Clock) -> bool { self.open.goal() > 0.0 || self.open.moving(clock) }
    pub fn moving(&self, clock: &motion::Clock) -> bool { self.open.moving(clock) || self.folds.values().any(|m| m.moving(clock)) }
    fn action(&self, one: &One) -> RealAction { one.cause.map_or_else(|| single_action(&one.item, self.caps, self.opts), |c| action_for(&one.item, c, self.caps, self.opts)) }
    fn picked(&self) -> impl Iterator<Item = &One> { self.all.iter().filter(|o| self.chosen.contains(&o.item.id)) }
    fn one(&self, id: &str) -> Option<&One> { self.all.iter().find(|o| o.item.id == id) }
    fn blocks(&self) -> Vec<Block> {
        let caused: Vec<Candidate> = self.all.iter().filter_map(|o| Some(Candidate { id: o.item.id.clone(), cause: o.cause?, action: self.action(o), reason: o.reason, source: o.item.source })).collect();
        let mut out: Vec<Block> = groups(&caused).into_iter().map(|g| Block { key: (Some(g.cause), g.action), ids: g.ids, sources: g.sources }).collect();
        let mut by_hand: BTreeMap<RealAction, Block> = BTreeMap::new();
        for one in self.all.iter().filter(|o| o.cause.is_none()) {
            let action = self.action(one);
            let block = by_hand.entry(action).or_insert_with(|| Block { key: (None, action), ids: vec![], sources: vec![] });
            block.ids.push(one.item.id.clone());
            if !block.sources.contains(&one.item.source) { block.sources.push(one.item.source); }
        }
        out.extend(by_hand.into_values());
        out
    }
    /// What will be done with the chosen, and with how many.
    fn plan(&self) -> BTreeMap<RealAction, usize> {
        let mut out = BTreeMap::new();
        for one in self.picked() { *out.entry(self.action(one)).or_insert(0) += 1; }
        out
    }
    /// What came out well, each with where it was done.
    fn summary(&self) -> String { self.went.iter().map(|(action, n)| action.done_words(*n)).collect::<Vec<_>>().join(" · ") }
    /// For a script: the other way of the mails or of the chats, or silencing.
    #[cfg(feature = "puppet")]
    pub fn flip(&mut self, what: &str) {
        match what {
            "mail" => self.opts.mail = if self.opts.mail == MailClean::Trash { MailClean::Archive } else { MailClean::Trash },
            "chats" => (self.opts.whatsapp_junk, self.opts.whatsapp_other) = (WaClean::Archive, WaClean::Archive),
            _ => self.mute = !self.mute,
        }
    }
    /// The chats that are deleted whole when nothing else is asked: junk, and those of only codes.
    fn deletes(&self) -> bool { self.all.iter().any(|o| o.item.source == Source::WhatsApp && o.cause.is_some_and(|c| action_for(&o.item, c, self.caps, Options::default()) == RealAction::WhatsApp(WaClean::Delete))) }
}

/// What the buttons beside some things offer: to clean them, and whether anything of it would be real; and to say they are not junk.
#[derive(Clone, Copy, Default)]
pub struct More { pub clean: Option<bool>, pub spare: bool }
pub fn more(room: &Room, items: &[&Item]) -> More {
    let (s, time) = (&room.parts.inbox, now());
    if s.tab != Tab::Needs || items.is_empty() { return More::default(); }
    let caps = super::capabilities(room);
    let real = items.iter().any(|i| touchable(i) && single_action(i, caps, Options::default()).real());
    More { clean: (real || items.iter().any(|i| cause_of(i, &s.marks, time).is_some())).then_some(real), spare: items.iter().all(|i| matches!(i.group, Some(Kind::Junk | Kind::Offers))) }
}
/// An agent at work, or one that only asks for a yes, has no conversation to put away.
fn touchable(item: &Item) -> bool { !item.running && (item.source != Source::Agents || !item.address.is_empty()) }

/// What is in front of the user in «Entrada».
fn in_front(room: &Room) -> Vec<Item> {
    let (s, time) = (&room.parts.inbox, now());
    super::all(room).into_iter().filter(|i| s.marks.tab(i, time) == Tab::Needs && s.only.is_none_or(|o| i.source == o) && super::listed(s, i, time)).collect()
}
fn caused(room: &Room, items: Vec<Item>) -> Vec<One> {
    let time = now();
    items.into_iter().filter_map(|item| { let cause = cause_of(&item, &room.parts.inbox.marks, time)?; Some(One { reason: item.sign.map_or_else(|| cause.why(), |s| s.words()), cause: Some(cause), item }) }).collect()
}
/// All that can go of what is in sight.
pub fn open_all(room: &mut Room, cx: &mut Context<Room>) { let all = caused(room, in_front(room)); begin(room, all, 0, false, cx) }
/// Only what can go of a kind.
pub fn open_kind(room: &mut Room, kind: Kind, cx: &mut Context<Room>) { let all = caused(room, in_front(room).into_iter().filter(|i| i.group == Some(kind)).collect()); begin(room, all, 0, true, cx) }
/// Those the user chose. With things to clean among them, what is from people, receipts and what is urgent stay out; alone, they were
/// chosen on purpose and can go too.
pub fn open_ids(room: &mut Room, ids: &[String], cx: &mut Context<Room>) {
    let time = now();
    let marks = &room.parts.inbox.marks;
    let items: Vec<Item> = super::all(room).into_iter().filter(|i| ids.contains(&i.id) && marks.tab(i, time) == Tab::Needs).collect();
    let count = items.len();
    let (mut all, mut kept) = (vec![], vec![]);
    for item in items.into_iter().filter(touchable) {
        let why = item.sign.map_or("", |s| s.words());
        if let Some(cause) = cause_of(&item, marks, time) { all.push(One { reason: if why.is_empty() { cause.why() } else { why }, cause: Some(cause), item }); continue; }
        // Too new or unread to go by itself, but nobody waits in it.
        let cause = item.group.filter(|_| !item.many && item.urgency(time) < 3).and_then(|k| Cause::ALL.into_iter().find(|c| c.kind() == k));
        let one = One { reason: why, cause, item };
        if cause.is_some() { all.push(one) } else { kept.push(one) }
    }
    if all.is_empty() { all = kept; }
    let skipped = count - all.len();
    begin(room, all, skipped, true, cx);
}
/// `every`: all marked. Otherwise, only what is really done in its app, and what is only hidden here waits for the user to say.
fn begin(room: &mut Room, all: Vec<One>, skipped: usize, every: bool, cx: &mut Context<Room>) {
    let busy = room.parts.inbox.sweep.as_ref().is_some_and(|w| w.stage == Stage::Running);
    if all.is_empty() || busy { return; }
    let caps = super::capabilities(room);
    let still = cx.reduce_motion();
    let s = &mut room.parts.inbox;
    let open = Motion::spring(s.clock.now(), 0.0, 1.0, if still { 0.0 } else { 260.0 });
    let mut sweep = Sweep { stage: Stage::Review, open, all, chosen: BTreeSet::new(), skipped, caps, opts: Options::default(), folds: HashMap::new(), mute: false, run: Arc::default(), stopping: false, done: 0, total: 0, step: None,
        went: BTreeMap::new(), missed: vec![], before: vec![], hidden: vec![], scroll: ScrollHandle::new(), #[cfg(feature = "puppet")] trip: false };
    let real: BTreeSet<String> = sweep.all.iter().filter(|o| sweep.action(o).real()).map(|o| o.item.id.clone()).collect();
    sweep.chosen = if every || real.is_empty() { sweep.all.iter().map(|o| o.item.id.clone()).collect() } else { real };
    s.sweep = Some(sweep);
    cx.notify();
}

/// The one open, when it can still be touched.
fn live(room: &mut Room) -> Option<&mut Sweep> { room.parts.inbox.sweep.as_mut().filter(|w| w.open.goal() > 0.0) }
fn shut(room: &mut Room, cx: &mut Context<Room>) {
    let still = cx.reduce_motion();
    let s = &mut room.parts.inbox;
    let Some(w) = s.sweep.as_mut().filter(|w| w.open.goal() > 0.0) else { return };
    w.open = Motion::new(s.clock.now(), w.open.value(&s.clock), 0.0, if still { 0.0 } else { 150.0 });
    // What was done before something failed is said when it is left at that.
    let left = (w.stage == Stage::Failed).then(|| { let n = tf!("{n} sin limpiar", n = w.missed.len()); if w.went.is_empty() { n } else { format!("{} · {n}", w.summary()) } });
    if let Some(words) = left { let undo = way_back(room); super::tell(room, words, undo, true, cx); }
    cx.notify();
}
/// Only what was hidden here can come back: with something done in an app, offering it would be a lie.
fn way_back(room: &mut Room) -> Option<(Vec<core::Before>, Vec<String>)> {
    let w = room.parts.inbox.sweep.as_mut()?;
    (!w.hidden.is_empty() && w.went.keys().all(|a| !a.real())).then(|| (std::mem::take(&mut w.before), std::mem::take(&mut w.hidden)))
}
/// It ends after what is under way: cut in the middle, nobody would know what was done and what was not.
fn stop(room: &mut Room, cx: &mut Context<Room>) { if let Some(w) = live(room).filter(|w| w.stage == Stage::Running) { w.stopping = true; cx.notify(); } }
/// Escape, or a click outside: whether there was something of this to close or to stop.
pub fn back(room: &mut Room, cx: &mut Context<Room>) -> bool {
    let Some(running) = live(room).map(|w| w.stage == Stage::Running) else { return false };
    if running { stop(room, cx) } else { shut(room, cx) }
    true
}
pub fn go(room: &mut Room, stage: Stage, cx: &mut Context<Room>) { if let Some(w) = live(room).filter(|w| !w.chosen.is_empty()) { w.stage = stage; cx.notify(); } }
fn toggle(room: &mut Room, ids: &[String], cx: &mut Context<Room>) {
    let Some(w) = live(room) else { return };
    if ids.iter().all(|id| w.chosen.contains(id)) { for id in ids { w.chosen.remove(id); } } else { w.chosen.extend(ids.iter().cloned()); }
    cx.notify();
}
fn unfold(room: &mut Room, key: Key, cx: &mut Context<Room>) {
    let still = cx.reduce_motion();
    let s = &mut room.parts.inbox;
    let Some(w) = s.sweep.as_mut() else { return };
    let (from, open) = w.folds.get(&key).map_or((0.0, true), |m| (m.value(&s.clock), m.goal() == 0.0));
    w.folds.insert(key, Motion::new(s.clock.now(), from, if open { 1.0 } else { 0.0 }, if still { 0.0 } else { 220.0 }).smooth());
    cx.notify();
}
/// For a script: the first group, open.
#[cfg(feature = "puppet")]
pub fn expand(room: &mut Room, cx: &mut Context<Room>) { if let Some(key) = room.parts.inbox.sweep.as_ref().and_then(|w| w.blocks().first().map(|b| b.key)) { unfold(room, key, cx); } }

// --- Doing it ---

/// What is asked of an app at once: all the mails that go the same way, and the chats one by one, to say how it goes.
fn steps(w: &Sweep) -> Vec<(RealAction, Vec<String>)> {
    let mut out: Vec<(RealAction, Vec<String>)> = vec![];
    for action in w.plan().into_keys() {
        let ids: Vec<String> = w.picked().filter(|o| w.action(o) == action).map(|o| o.item.id.clone()).collect();
        match action {
            RealAction::Mail(_) | RealAction::Local(_) => out.push((action, ids)),
            RealAction::WhatsApp(_) | RealAction::AgentArchive => out.extend(ids.into_iter().map(|id| (action, vec![id]))),
        }
    }
    out
}
/// Away from the window, in the app itself. Gives what could not be, and why.
fn act(desk: &Arc<bruh_core::desk::Desk>, action: RealAction, items: &[Item], hand: &Arc<Hand>) -> HashMap<String, String> {
    let all = |why: String| items.iter().map(|i| (i.id.clone(), why.clone())).collect::<HashMap<_, _>>();
    match action {
        RealAction::Mail(how) => match desk.inbox_clean(items, how, hand) {
            // What it does not name was not confirmed, and does not pass for done.
            Ok(report) => items.iter().filter(|i| !report.ok.contains(&i.id)).map(|i| (i.id.clone(), report.failed.iter().find(|f| f.0 == i.id).map_or_else(|| t!("Gmail no confirmó que lo hiciera.").to_owned(), |f| f.1.clone()))).collect(),
            Err(why) => all(why),
        },
        RealAction::WhatsApp(how) => {
            let Some(line) = waline::line() else { return all(t!("WhatsApp no está conectado.").into()) };
            items.iter().filter_map(|i| {
                let chats = if i.sessions.is_empty() { vec![i.thread.clone()] } else { i.sessions.clone() };
                let done = match how { WaClean::Delete => line.delete_chat(&chats), WaClean::Archive => line.archive(&chats, true), WaClean::Mute => line.mute(&chats, true) };
                done.err().map(|why| (i.id.clone(), why))
            }).collect()
        }
        RealAction::AgentArchive => items.iter().filter_map(|i| desk.archive(&i.address, false).err().map(|why| (i.id.clone(), why))).collect(),
        RealAction::Local(_) => HashMap::new(),
    }
}
/// The chosen, one step after another. The last word is of `over`.
pub fn run(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    // A script never reaches any app, whatever it shows.
    let fake = room.parts.inbox.fake || cfg!(feature = "puppet");
    let desk = room.desk.clone();
    let Some(w) = live(room).filter(|w| w.stage != Stage::Running && !w.chosen.is_empty()) else { return };
    let steps = steps(w);
    w.run = Arc::default();
    (w.stage, w.stopping, w.done, w.total, w.step) = (Stage::Running, false, 0, w.chosen.len(), steps.first().map(|s| s.0));
    w.missed.clear();
    let mine = w.run.clone();
    // The selection has served, and its bar is where it will be said how it went.
    room.parts.inbox.checked.clear();
    cx.spawn_in(window, async move |this, cx| {
        for (action, ids) in steps {
            let Ok(Some(items)) = this.update(cx, |room, cx| ready(room, &mine, action, &ids, cx)) else { break };
            if items.is_empty() { continue; }
            let missed = if fake {
                cx.background_executor().timer(Duration::from_millis(900)).await;
                HashMap::new()
            } else {
                let (desk, hand, sent) = (desk.clone(), mine.clone(), items.clone());
                cx.background_executor().spawn(async move { act(&desk, action, &sent, &hand) }).await
            };
            if this.update_in(cx, |room, window, cx| landed(room, &mine, action, &items, missed, window, cx)).is_err() { return; }
        }
        let _ = this.update(cx, |room, cx| over(room, &mine, cx));
    }).detach();
    cx.notify();
}
/// The next ones to go, as they were seen. One with something newer since is left alone: nobody has looked at that yet. None when it
/// has to end here.
fn ready(room: &mut Room, run: &Arc<Hand>, action: RealAction, ids: &[String], cx: &mut Context<Room>) -> Option<Vec<Item>> {
    let now_there: HashMap<String, f64> = super::all(room).into_iter().filter(|i| ids.contains(&i.id)).map(|i| (i.id, i.date)).collect();
    let w = room.parts.inbox.sweep.as_mut().filter(|w| Arc::ptr_eq(&w.run, run) && !w.stopping)?;
    w.step = Some(action);
    let (fresh, items): (Vec<Item>, Vec<Item>) = ids.iter().filter_map(|id| w.one(id)).map(|o| o.item.clone()).partition(|i| now_there.get(&i.id).is_some_and(|at| *at > i.date));
    w.done += fresh.len();
    w.missed.extend(fresh.into_iter().map(|i| Miss { id: i.id, why: t!("Llegó algo nuevo y no se tocó.").into(), again: false }));
    cx.notify();
    Some(items)
}
fn landed(room: &mut Room, run: &Arc<Hand>, action: RealAction, items: &[Item], mut missed: HashMap<String, String>, window: &mut Window, cx: &mut Context<Room>) {
    let (still, time) = (cx.reduce_motion(), now());
    let s = &mut room.parts.inbox;
    let mine = s.sweep.as_mut().filter(|w| Arc::ptr_eq(&w.run, run));
    #[cfg(feature = "puppet")]
    if mine.as_ref().is_some_and(|w| w.trip) { missed.insert(items[0].id.clone(), t!("Gmail no confirmó que lo hiciera.").into()); }
    #[cfg(not(feature = "puppet"))]
    let _ = &mut missed;
    let well: Vec<Item> = items.iter().filter(|i| !missed.contains_key(&i.id)).cloned().collect();
    // Over there it is done, whatever became of the sheet: here it is put away too, so that it does not come back with the next read.
    let mut before = vec![s.marks.apply(&well, Deed::Done, time)];
    let gone: Vec<(String, Tab)> = well.iter().map(|i| (i.id.clone(), Tab::Needs)).collect();
    if let Some(w) = mine {
        if w.mute { let junk: Vec<Item> = well.iter().filter(|i| mutes(i)).cloned().collect(); before.push(s.marks.apply(&junk, Deed::Mute, time)); }
        #[cfg(feature = "puppet")]
        { w.trip = false; }
        w.done += items.len();
        if !well.is_empty() { *w.went.entry(action).or_insert(0) += well.len(); }
        for item in &well { w.chosen.remove(&item.id); }
        w.missed.extend(missed.into_iter().map(|(id, why)| Miss { id, why, again: true }));
        if !action.real() { w.before.append(&mut before); w.hidden.extend(gone.iter().map(|g| g.0.clone())); }
    }
    s.leave(&gone, still);
    for (id, _) in &gone { s.checked.remove(id); }
    super::keep(s, cx);
    let ids: Vec<String> = gone.into_iter().map(|g| g.0).collect();
    heed::seen(room, &ids, cx);
    if action == RealAction::AgentArchive && !room.parts.inbox.fake {
        for item in &well {
            room.parts.sides.marks.forget(&item.address);
            if room.chat.as_deref() == Some(item.address.as_str()) { room.show(None, window, cx); }
        }
    }
    if action.real() { forget(well, cx); }
    cx.notify();
}
/// Out of what was read, once its row has left. What came to that conversation meanwhile stays.
fn forget(gone: Vec<Item>, cx: &mut Context<Room>) {
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_millis(900)).await;
        let _ = this.update(cx, |room, cx| {
            for items in room.parts.inbox.found.values_mut() { items.retain(|i| !gone.iter().any(|g| g.id == i.id && g.date >= i.date)); }
            cx.notify();
        });
    }).detach();
}
fn over(room: &mut Room, run: &Arc<Hand>, cx: &mut Context<Room>) {
    let Some(w) = room.parts.inbox.sweep.as_mut().filter(|w| Arc::ptr_eq(&w.run, run)) else { return };
    // It stays open with what could not be, to try it again.
    if !w.missed.is_empty() { w.stage = Stage::Failed; return cx.notify(); }
    let words = match (w.stopping && !w.chosen.is_empty(), w.went.is_empty()) { (true, true) => t!("Detenido. No se limpió nada.").into(), (true, false) => tf!("Detenido. {done}", done = w.summary()), _ => w.summary() };
    let undo = way_back(room);
    shut(room, cx);
    super::say(room, words, undo, cx);
}
/// Only those that failed, in the same way they were confirmed.
fn again(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(w) = live(room).filter(|w| w.stage == Stage::Failed) else { return };
    w.chosen = w.missed.iter().filter(|m| m.again).map(|m| m.id.clone()).collect();
    run(room, window, cx);
}

// --- How it looks ---

/// A box to choose: filled, half when only some are, or empty.
fn tick(some: bool, all: bool, l: &Look) -> Div {
    let d = div().size(px(18.0)).flex_none().flex().items_center().justify_center().rounded(corner::SMALL);
    if all { d.bg(l.ink).child(glyph("check", 12.0, l.paper)) } else { d.border_1().border_color(l.ink.opacity(0.35)).children(some.then(|| glyph("minus", 12.0, l.ink))) }
}
/// The picture and the colour of what is done: red only for what takes something away over there.
fn face(action: RealAction, l: &Look) -> (&'static str, Hsla) {
    let icon = match action {
        RealAction::Mail(MailClean::Trash) | RealAction::WhatsApp(WaClean::Delete) => "trash",
        RealAction::Mail(MailClean::Spam) => "shield-alert",
        RealAction::Mail(MailClean::Archive) | RealAction::WhatsApp(WaClean::Archive) | RealAction::AgentArchive => "archive",
        RealAction::WhatsApp(WaClean::Mute) => "ban",
        RealAction::Local(_) => "eye",
    };
    (icon, if action.destructive() { l.bad } else { l.soft })
}
/// Two ways to do it, one of them on.
fn either(id: &'static str, name: &'static str, first: &'static str, second: &'static str, on_first: bool, l: &Look, cx: &mut Context<Room>, set: fn(&mut Sweep, bool)) -> Div {
    let side = |words: &'static str, is_first: bool, cx: &mut Context<Room>| {
        let on = is_first == on_first;
        let base = if on { compose::disc(l) } else { div().rounded_full() };
        base.id((id, usize::from(is_first))).h(px(22.0)).px(px(10.0)).flex().items_center().cursor_pointer().text_color(if on { l.ink } else { l.soft }).when(on, |d| d.font_weight(FontWeight::MEDIUM)).child(words)
            .on_click(cx.listener(move |room, _, _, cx| if let Some(w) = live(room) { set(w, is_first); cx.notify(); }))
    };
    div().flex().flex_none().items_center().gap(px(7.0)).child(div().text_color(l.soft).child(name)).child(compose::capsule(l).child(side(first, true, cx)).child(side(second, false, cx)))
}

/// The sheet, over the page.
pub fn sheet(room: &mut Room, width: f32, l: &Look, cx: &mut Context<Room>) -> Option<AnyElement> {
    let s = &mut room.parts.inbox;
    let clock = s.clock;
    if s.sweep.as_ref().is_some_and(|w| w.open.goal() == 0.0 && !w.open.moving(&clock)) { s.sweep = None; }
    let w = s.sweep.as_ref()?;
    let (p, stage) = (w.open.value(&clock).clamp(0.0, 1.0), w.stage);
    let dark = l.paper.l < 0.5;
    let tight = width < 400.0;
    let title: String = match stage {
        Stage::Review => t!("Limpiar bandeja").into(),
        Stage::Confirm => if w.chosen.len() == 1 { t!("¿Limpiar 1 elemento?").into() } else { tf!("¿Limpiar {n} elementos?", n = w.chosen.len()) },
        Stage::Running => t!("Limpiando…").into(),
        Stage::Failed => if w.missed.len() == 1 { t!("1 no se pudo limpiar").into() } else { tf!("{n} no se pudieron limpiar", n = w.missed.len()) },
    };
    let under: Option<String> = match stage {
        Stage::Review if w.all.iter().any(|o| w.action(o).real()) => Some(t!("Actúa directo en tus apps reales. Nada se toca hasta confirmar.").into()),
        Stage::Review => Some(t!("Solo se ocultan en Bruh. En sus apps no cambia nada.").into()),
        Stage::Failed if !w.went.is_empty() => Some(w.summary()),
        _ => None,
    };
    let sign: AnyElement = match stage {
        Stage::Running => crate::scenery::loops::spinner("limpiar-espera", l.soft).into_any_element(),
        Stage::Failed => glyph("circle-alert", 16.0, l.bad).into_any_element(),
        _ => glyph("trash", 16.0, l.ink).into_any_element(),
    };
    let head = div().flex_none().w_full().flex().flex_col().gap(px(3.0)).pl(px(AIR)).pt(px(4.0))
        .child(div().w_full().h(px(26.0)).flex().items_center().gap(px(9.0))
            .child(div().size(px(18.0)).flex_none().flex().items_center().justify_center().child(sign))
            .child(div().flex_1().min_w_0().truncate().text_size(text::LEAD).line_height(px(19.0)).font_weight(FontWeight::SEMIBOLD).child(title))
            .children((stage != Stage::Running).then(|| compose::act("limpiar-cerrar".into(), "x", t!("Cerrar"), l, cx.listener(|room, _, _, cx| shut(room, cx))))))
        .children(under.map(|words| div().pr(px(AIR)).text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft).child(words)));
    let parts = match stage { Stage::Review => review(room, tight, l, cx), Stage::Confirm => confirm(room, l, cx), Stage::Running => running(w, l, cx), Stage::Failed => failed(w, l, cx) };
    Some(div().absolute().inset_0().flex().items_center().justify_center().p(px(14.0))
        .child(div().id("limpiar-detras").absolute().inset_0().occlude().bg(black().opacity(p * if dark { 0.34 } else { 0.12 }))
            // Under way it is not closed by a click that misses: it is stopped by its button.
            .on_mouse_down(MouseButton::Left, cx.listener(|room, _, _, cx| if live(room).is_some_and(|w| w.stage != Stage::Running) { shut(room, cx) })))
        // As tall as what it holds, up to this or to the page.
        .child(div().relative().w(px(460.0)).max_w_full().h_full().max_h(px(620.0)).flex().flex_col().justify_center()
            .child(floating(l, ROUND, 0.11).id("limpiar-hoja").occlude().relative().top(px((1.0 - p) * 10.0)).opacity(p).w_full().max_h_full().overflow_hidden().shadow(vec![shadow(if dark { 0.5 } else { 0.16 }, 26.0, 10.0)])
                .p(px(AIR)).flex().flex_col().gap(px(10.0)).child(head).children(parts)))
        .into_any_element())
}
fn foot(left: Option<String>, all: Vec<AnyElement>, l: &Look) -> AnyElement {
    div().flex_none().w_full().flex().items_center().gap(px(6.0)).pl(px(AIR)).pr(px(2.0)).pb(px(2.0))
        .child(div().flex_1().min_w_0().truncate().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).children(left)).children(all).into_any_element()
}
/// What scrolls between the head and the foot, only as tall as it needs.
fn held(id: &'static str, scroll: &ScrollHandle, rows: Vec<AnyElement>) -> AnyElement {
    let at = scroll.clone();
    crate::frost::fade_edges(div().id(id).w_full().min_h_0().flex_shrink(1.0).overflow_y_scroll().track_scroll(scroll).child(div().w_full().flex_none().flex().flex_col().children(rows)),
        move |_| { let y = f32::from(-at.offset().y); (px(if y > 2.0 { 16.0 } else { 0.0 }), px(if f32::from(at.max_offset().y) - y > 2.0 { 22.0 } else { 0.0 })) })
        .w_full().min_h_0().flex_shrink(1.0).flex().flex_col().into_any_element()
}

fn review(room: &Room, tight: bool, l: &Look, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let Some(w) = room.parts.inbox.sweep.as_ref() else { return vec![] };
    let blocks = w.blocks();
    let has = |of: fn(RealAction) -> bool| blocks.iter().any(|b| of(b.key.1));
    let mail = has(|a| matches!(a, RealAction::Mail(_))).then(|| either("limpiar-correo", t!("Correo:"), t!("Papelera"), t!("Archivar"), w.opts.mail != MailClean::Archive, l, cx, |w, first| w.opts.mail = if first { MailClean::Trash } else { MailClean::Archive }));
    let chats = has(|a| matches!(a, RealAction::WhatsApp(_))).then(|| {
        // With junk among them it speaks of the junk: any other chat is only deleted when it is what was chosen.
        let on = if w.deletes() { w.opts.whatsapp_junk } else { w.opts.whatsapp_other } == WaClean::Delete;
        either("limpiar-whatsapp", "WhatsApp:", t!("Eliminar"), t!("Archivar"), on, l, cx, |w, first| {
            if !first { (w.opts.whatsapp_junk, w.opts.whatsapp_other) = (WaClean::Archive, WaClean::Archive) } else if w.deletes() { w.opts.whatsapp_junk = WaClean::Delete } else { w.opts.whatsapp_other = WaClean::Delete }
        })
    });
    let options = (mail.is_some() || chats.is_some()).then(|| div().flex_none().w_full().flex().flex_wrap().gap_x(px(16.0)).gap_y(px(6.0)).pl(px(AIR)).text_size(text::NOTE).line_height(px(16.0)).children(mail).children(chats).into_any_element());
    let rows = blocks.iter().map(|b| block(room, w, b, tight, l, cx)).collect();
    let n = w.chosen.len();
    let count = match n { 0 => t!("Nada elegido").to_owned(), 1 => t!("1 elegido").to_owned(), n => tf!("{n} elegidos", n = n) };
    let skipped = (w.skipped > 0).then(|| div().flex_none().w_full().px(px(AIR)).text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(if w.skipped == 1 { t!("Otro importante no se toca.").to_owned() } else { tf!("Otros {n} importantes no se tocan.", n = w.skipped) }).into_any_element());
    options.into_iter().chain([held("limpiar-lista", &w.scroll, rows)]).chain(skipped).chain([foot(Some(count), vec![
        compose::button("limpiar-no".into(), None, t!("Cancelar"), false, false, l, cx).on_click(cx.listener(|room, _, _, cx| shut(room, cx))).into_any_element(),
        compose::button("limpiar-sigue".into(), None, t!("Continuar"), true, n == 0, l, cx).on_click(cx.listener(|room, _, _, cx| go(room, Stage::Confirm, cx))).into_any_element()], l)]).collect()
}
/// A group: its box, what it is, what will be done with it and where; and, open, each one of it with its own box.
fn block(room: &Room, w: &Sweep, b: &Block, tight: bool, l: &Look, cx: &mut Context<Room>) -> AnyElement {
    let (cause, action) = b.key;
    let id = format!("{:?}-{:?}", cause, action);
    let key = |what: &str| SharedString::from(format!("limpiar-{what}-{id}"));
    let on = b.ids.iter().filter(|i| w.chosen.contains(*i)).count();
    let fold = w.folds.get(&b.key);
    let (open, p) = (fold.is_some_and(|m| m.goal() > 0.0), fold.map_or(0.0, |m| m.value(&room.parts.inbox.clock)).clamp(0.0, 1.0));
    // Chosen by hand and all of a kind, it has the name of the kind.
    let ones: Vec<&One> = b.ids.iter().filter_map(|id| w.one(id)).collect();
    let alike = ones.first().and_then(|o| o.item.group).filter(|k| ones.iter().all(|o| o.item.group == Some(*k)));
    let (icon, name) = match (cause, alike) { (Some(c), _) => (rows::kind_icon(c.kind()), c.name()), (None, Some(k)) => (rows::kind_icon(k), k.name()), _ => ("inbox", t!("Elegidos")) };
    let logos = b.sources.iter().map(|source| rows::mark(*source, ones.iter().find(|o| o.item.source == *source).map_or("", |o| &o.item.thread), 16.0, l)).collect::<Vec<_>>();
    let unlinked = action == RealAction::Local(LocalWhy::WhatsAppNotLinked) && super::wa::offered(room);
    let (all, which) = (b.ids.clone(), b.key);
    let head = div().id(key("grupo")).w_full().flex().items_center().gap(px(4.0)).pl(px(AIR - 5.0)).pr(px(AIR)).py(px(7.0)).rounded(px(ROUND - AIR)).hover(|d| d.bg(l.ink.opacity(0.045))).cursor_pointer()
        .child(div().id(key("casilla")).size(px(28.0)).flex_none().flex().items_center().justify_center().child(tick(on > 0, on == b.ids.len(), l))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); toggle(room, &all, cx) })))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
            .child(div().h(px(18.0)).flex().items_center().gap(px(6.0)).text_size(text::BODY)
                .child(div().flex_none().child(glyph(icon, 14.0, l.soft)))
                .child(div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(name))
                .child(div().flex_none().text_color(l.faint).child(b.ids.len().to_string())))
            // Where it goes is the point of this sheet: it wraps, but it is never cut.
            .child(div().w_full().text_size(text::NOTE).line_height(px(16.0)).text_color(if action.destructive() { l.bad } else { l.soft }).child(action.label()))
            .children(action.note().map(|note| div().w_full().text_size(text::NOTE).line_height(px(16.0)).text_color(l.faint).child(note))))
        .when(!tight, |d| d.child(div().flex().flex_none().gap(px(4.0)).children(logos)))
        .child(div().flex_none().pl(px(4.0)).child(glyph(if open { "chevron-down" } else { "chevron-right" }, 12.0, l.faint)))
        .on_click(cx.listener(move |room, _, _, cx| unfold(room, which, cx)));
    let link = unlinked.then(|| div().pl(px(AIR + 27.0)).pb(px(6.0)).flex().child(compose::button("limpiar-vincular".into(), None, t!("Vincular WhatsApp"), false, false, l, cx)
        .on_click(cx.listener(|room, _, _, cx| { room.parts.inbox.sweep = None; super::wa::show(room, super::wa::Stage::Ask, cx) }))));
    let kids = (p > 0.001).then(|| div().w_full().flex_none().h(px(ITEM * ones.len() as f32 * p)).overflow_hidden().opacity(p).children(ones.iter().map(|o| each(w, o, tight, l, cx))));
    div().w_full().flex_none().flex().flex_col().child(head).children(link).children(kids).into_any_element()
}
fn each(w: &Sweep, one: &One, tight: bool, l: &Look, cx: &mut Context<Room>) -> Stateful<Div> {
    let item = &one.item;
    let id = item.id.clone();
    let words = if item.subject.is_empty() { &item.detail } else { &item.subject };
    let on = w.chosen.contains(&item.id);
    div().id(SharedString::from(format!("limpiar-uno-{id}"))).w_full().h(px(ITEM)).flex_none().flex().items_center().gap(px(4.0)).pl(px(AIR + 23.0)).pr(px(AIR)).rounded(px(ROUND - AIR)).hover(|d| d.bg(l.ink.opacity(0.045))).cursor_pointer()
        .text_size(text::NOTE).line_height(px(16.0))
        .child(div().size(px(28.0)).flex_none().flex().items_center().justify_center().child(tick(on, on, l)))
        .child(div().flex_1().min_w_0().flex().flex_col()
            .child(div().w_full().flex().gap(px(6.0)).child(div().flex_none().max_w(relative(if tight { 1.0 } else { 0.5 })).truncate().font_weight(FontWeight::MEDIUM).child(item.who.clone())).child(div().flex_1().min_w_0().truncate().text_color(l.soft).child(words.clone())))
            .children((!one.reason.is_empty()).then(|| div().w_full().truncate().text_size(text::SMALL).line_height(px(14.0)).text_color(l.faint).child(one.reason))))
        .on_click(cx.listener(move |room, _, _, cx| toggle(room, std::slice::from_ref(&id), cx)))
}

fn confirm(room: &Room, l: &Look, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let Some(w) = room.parts.inbox.sweep.as_ref() else { return vec![] };
    let plan = w.plan();
    let lines = plan.iter().map(|(action, n)| {
        let (icon, ink) = face(*action, l);
        div().w_full().min_h(px(28.0)).flex().items_center().gap(px(9.0)).px(px(AIR)).text_size(text::BODY).line_height(px(18.0))
            .child(div().size(px(18.0)).flex_none().flex().items_center().justify_center().child(glyph(icon, 15.0, ink)))
            .child(div().flex_1().min_w_0().text_color(if action.destructive() { l.bad } else { l.ink }).child(format!("{n} · {}", action.label()))).into_any_element()
    }).collect::<Vec<_>>();
    // Gmail keeps what is thrown away for a month; WhatsApp does not.
    let last = plan.contains_key(&RealAction::WhatsApp(WaClean::Delete)).then(|| div().flex_none().w_full().px(px(AIR)).text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft).child(t!("Lo que se elimina en WhatsApp no se recupera.")).into_any_element());
    let on = w.mute;
    let mute = w.picked().any(|o| mutes(&o.item)).then(|| div().id("limpiar-silenciar").flex_none().w_full().min_h(px(34.0)).flex().items_center().gap(px(9.0)).px(px(AIR)).rounded(px(ROUND - AIR)).hover(|d| d.bg(l.ink.opacity(0.045))).cursor_pointer().text_size(text::NOTE).line_height(px(16.0))
        .child(tick(on, on, l)).child(div().flex_1().min_w_0().child(t!("Silenciar también a los remitentes de basura en Bruh")))
        .on_click(cx.listener(|room, _, _, cx| if let Some(w) = live(room) { w.mute = !w.mute; cx.notify(); })).into_any_element());
    let apps = plan.keys().any(|a| matches!(a, RealAction::Mail(_) | RealAction::WhatsApp(_)));
    let yes = if apps { t!("Limpiar en apps") } else if plan.contains_key(&RealAction::AgentArchive) { t!("Archivar") } else { t!("Ocultar en Bruh") };
    [div().flex_none().w_full().flex().flex_col().children(lines).into_any_element()].into_iter().chain(last).chain(mute).chain([foot(None, vec![
        compose::button("limpiar-vuelve".into(), None, t!("Volver"), false, false, l, cx).on_click(cx.listener(|room, _, _, cx| go(room, Stage::Review, cx))).into_any_element(),
        compose::button("limpiar-si".into(), None, yes, true, false, l, cx).on_click(cx.listener(|room, _, window, cx| run(room, window, cx))).into_any_element()], l)]).collect()
}
fn running(w: &Sweep, l: &Look, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let part = w.done as f32 / w.total.max(1) as f32;
    let words = tf!("{done} de {total} · {step}", done = w.done, total = w.total, step = w.step.map_or("", RealAction::progress));
    vec![
        div().flex_none().w_full().flex().flex_col().gap(px(9.0)).px(px(AIR))
            .child(div().w_full().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(words))
            .child(div().w_full().h(px(4.0)).rounded_full().bg(l.ink.opacity(0.09)).child(div().h_full().w(relative(part.max(0.03))).rounded_full().bg(l.ink.opacity(0.75)))).into_any_element(),
        foot(w.stopping.then(|| t!("Termina lo que está en curso y se detiene.").to_owned()), vec![compose::button("limpiar-para".into(), None, t!("Detener"), false, w.stopping, l, cx).on_click(cx.listener(|room, _, _, cx| stop(room, cx))).into_any_element()], l)]
}
fn failed(w: &Sweep, l: &Look, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let rows = w.missed.iter().filter_map(|m| Some((m, w.one(&m.id)?))).map(|(m, one)| div().w_full().flex_none().flex().gap(px(9.0)).px(px(AIR)).py(px(5.0)).text_size(text::NOTE).line_height(px(16.0))
        .child(div().w(px(18.0)).h(px(16.0)).flex_none().flex().items_center().justify_center().child(glyph("circle-alert", 14.0, l.bad)))
        .child(div().flex_1().min_w_0().flex().flex_col()
            .child(div().w_full().flex().gap(px(6.0)).child(div().flex_none().max_w(relative(0.5)).truncate().font_weight(FontWeight::MEDIUM).child(one.item.who.clone())).child(div().flex_1().min_w_0().truncate().text_color(l.soft).child(one.item.subject.clone())))
            .child(div().w_full().text_color(l.bad).child(m.why.clone()))).into_any_element()).collect();
    let mut buttons = vec![compose::button("limpiar-deja".into(), None, t!("Cerrar"), false, false, l, cx).on_click(cx.listener(|room, _, _, cx| shut(room, cx))).into_any_element()];
    if w.missed.iter().any(|m| m.again) { buttons.push(compose::button("limpiar-otra".into(), None, t!("Reintentar fallidos"), true, false, l, cx).on_click(cx.listener(|room, _, window, cx| again(room, window, cx))).into_any_element()); }
    vec![held("limpiar-fallos", &w.scroll, rows), foot(None, buttons, l)]
}
