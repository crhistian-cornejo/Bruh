//! The groups of agents: their cover, their rows in the bar and in the page of the agents, and their form. What a group does with a
//! message is in `core/src/crew/bands.rs`; its chat is that of any conversation.
use bruh_ui::components::{Cut, Key, Question, key};
use super::{At, avatar, bits::{self, hairline, inset}, go, rail::first_line};
use crate::{feel::{ease_in_out, row, rows as lit}, look::*, pane::spark, room::Room, scenery::cloth::{Cloth, fold}, sides::{self, action, geometry::{EDGE, OUT, PAIR, PART}}, speech::{shimmer, tip::tip}, typing::menu::{self, Entry}};
use bruh_core::{crew::{Profile, bands::LEAST}, desk::{State as Desk, Status}, model::{Band, Chat, now}};
use bruh_figure::Mood;
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use std::{cell::{Cell, RefCell}, collections::HashMap, f32::consts::{FRAC_PI_2, TAU}, rc::Rc, sync::Arc, time::Instant};

/// How many rows the bar has before the way to the rest.
const FEW: usize = 3;
const LINE: f32 = PAIR + 1.0;
/// The drawings of the covers, all our own, by the name they are kept with. A group made with one that is no more shows its faces.
pub const EMBLEMS: [(&str, &[u8]); 12] = [
    ("compass", include_bytes!("../../assets/emblems/compass.svg")), ("tools", include_bytes!("../../assets/emblems/tools.svg")),
    ("rocket", include_bytes!("../../assets/emblems/rocket.svg")), ("lens", include_bytes!("../../assets/emblems/lens.svg")),
    ("book", include_bytes!("../../assets/emblems/book.svg")), ("palette", include_bytes!("../../assets/emblems/palette.svg")),
    ("megaphone", include_bytes!("../../assets/emblems/megaphone.svg")), ("shield", include_bytes!("../../assets/emblems/shield.svg")),
    ("flask", include_bytes!("../../assets/emblems/flask.svg")), ("camera", include_bytes!("../../assets/emblems/camera.svg")),
    ("sprout", include_bytes!("../../assets/emblems/sprout.svg")), ("trophy", include_bytes!("../../assets/emblems/trophy.svg")),
];
fn title(emblem: &str) -> &'static str {
    match emblem {
        "compass" => t!("Brújula"), "tools" => t!("Herramientas"), "rocket" => t!("Cohete"), "lens" => t!("Lupa"), "book" => t!("Libro"), "palette" => t!("Paleta"),
        "megaphone" => t!("Megáfono"), "shield" => t!("Escudo"), "flask" => t!("Matraz"), "camera" => t!("Cámara"), "sprout" => t!("Brote"), "trophy" => t!("Trofeo"),
        _ => t!("Sus caras"),
    }
}

/// What the form is changing: a group that exists, or a new one.
#[derive(Clone, Default)]
pub struct Draft { chat: Option<String>, band: Band }

/// One in a cover.
#[derive(Clone)]
pub(super) struct Member { id: String, name: String, pub(super) tone: usize, pub(super) busy: bool, asks: bool }
impl Member { fn mood(&self) -> Mood { if self.busy { Mood::Thinking } else { Mood::Calm } } }
fn members(s: &Desk, chat: Option<&str>, band: &Band) -> Vec<Member> {
    band.members.iter().filter_map(|id| s.crew.member(id)).map(|m| Member {
        id: m.profile.id.clone(), name: m.profile.name.clone(), tone: avatar::guise(&m.profile),
        busy: chat.is_some_and(|chat| s.crew.runs(&m.profile.id).any(|(who, _)| bruh_core::crew::talk_of(who) == Some(chat))),
        asks: chat.is_some_and(|chat| { let place = bruh_core::crew::seat(&m.profile.id, chat); s.approvals.iter().any(|a| bruh_core::crew::ask::of_place(&a.chat, &place)) }),
    }).collect()
}
/// What a group does, in a few words: who needs the user or who works. Nothing when it rests.
fn doing(all: &[Member]) -> Option<(String, bool)> {
    let names = |of: fn(&&Member) -> bool| all.iter().filter(of).map(|m| m.name.clone()).collect::<Vec<_>>();
    let asks = names(|m| m.asks);
    if !asks.is_empty() { return Some((match &asks[..] { [one] => tf!("{name} te necesita", name = one), some => tf!("{names} te necesitan", names = listed(some)) }, true)); }
    let busy = names(|m| m.busy);
    match &busy[..] { [] => None, [one] => Some((tf!("{name} está trabajando", name = one), false)), [_, _] => Some((tf!("{names} trabajan", names = listed(&busy)), false)), _ => Some((tf!("{n} están trabajando", n = busy.len()), false)) }
}

fn drawing(name: &str, side: f32, window: &Window) -> Option<Arc<RenderImage>> {
    thread_local!(static MADE: RefCell<HashMap<(&'static str, u32), Arc<RenderImage>>> = RefCell::default());
    let (name, svg) = EMBLEMS.into_iter().find(|e| e.0 == name)?;
    let key = (name, (side * window.scale_factor()).ceil() as u32);
    if let Some(made) = MADE.with_borrow(|m| m.get(&key).cloned()) { return Some(made); }
    let made = super::forms::picture(std::str::from_utf8(svg).ok()?, key.1)?;
    MADE.with_borrow_mut(|m| m.insert(key, made.clone()));
    Some(made)
}

/// Where each face goes in a cover of one point of side, and how big it is: across, down and side.
fn places(count: usize, emblem: bool) -> Vec<[f32; 3]> {
    match (emblem, count) {
        (_, 0) => vec![],
        // At the foot of the emblem, over its edge, and the one in the middle a little lower.
        (true, 1) => vec![[0.31, 0.62, 0.38]],
        (true, 2) => vec![[0.13, 0.61, 0.38], [0.49, 0.61, 0.38]],
        (true, _) => vec![[0.0, 0.57, 0.36], [0.64, 0.57, 0.36], [0.32, 0.65, 0.36]],
        (false, 1) => vec![[0.12, 0.12, 0.76]],
        (false, _) => ring(count.min(3), 0.0),
    }
}
/// The faces of a cover in their circle, `turn` of the way round: the first one is up when it begins.
fn ring(count: usize, turn: f32) -> Vec<[f32; 3]> {
    let (far, side) = if count == 2 { (0.225, 0.54) } else { (0.245, 0.5) };
    (0..count).map(|n| { let a = (n as f32 / count as f32 + turn) * TAU - FRAC_PI_2; [0.5 + far * a.cos() - side / 2.0, 0.5 + far * a.sin() - side / 2.0, side] }).collect()
}
/// Seconds a cover takes to go round while somebody of the group works. At rest each face goes to the place of the next: how long that
/// takes, and every how many seconds.
const LAP: f64 = 6.0;
const PASS: f64 = 1.5;
const EVERY: f64 = 4.0;
/// How far round a cover of `count` is, and at rest between two passes how long until the next one.
fn turned(count: usize, busy: bool, now: f64) -> (f32, Option<f64>) {
    if busy { return ((now / LAP).fract() as f32, None); }
    let pass = (now / EVERY).floor();
    let into = now - pass * EVERY;
    let at = (pass % count as f64 + ease_in_out((into / PASS).min(1.0) as f32) as f64) / count as f64;
    (at.fract() as f32, (into >= PASS).then_some(EVERY - into))
}
/// The faces of a cover without an emblem, going round. Only the layer over the column is drawn as they do (`spark`), and between two
/// passes nothing is.
fn round(faces: Vec<avatar::Drawn>, busy: bool, seen: Rc<Cell<Option<(f32, Instant)>>>) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, cx| spark::paint(b, window, cx, move |b, window, cx| {
        let (count, side) = (faces.len(), f32::from(b.size.width));
        let (goal, wait) = turned(count, busy, bruh_ui::beat::clock());
        let front = avatar::in_front(window);
        let turn = match seen.get() {
            _ if cx.reduce_motion() => 0.0,
            // Behind other windows, or with nobody there, it stays where it was.
            Some((was, _)) if !busy && (!front || bruh_ui::beat::sparing()) => was,
            // Somebody begins or ends: it goes from where it is to where it would be, and does not jump.
            Some((was, at)) => { let off = (goal - was + 0.5).rem_euclid(1.0) - 0.5; if off.abs() < 0.002 { goal } else { was + off * (1.0 - (-at.elapsed().as_secs_f32() * 9.0).exp()) } }
            None => goal,
        };
        seen.set(Some((turn, Instant::now())));
        for (face, [x, y, k]) in faces.iter().zip(ring(count, turn)) {
            face(avatar::around(b.origin + point(px(side * (x + k / 2.0)), px(side * (y + k / 2.0))), side * k), window, cx);
        }
        match wait { Some(wait) if (turn - goal).abs() < 0.002 || !front => if front { bruh_ui::beat::later(wait, window, cx) }, _ if front || busy => crate::speech::beat(24, window, cx), _ => {} }
    })).size_full()
}
/// The cover of a group: the faces of its first three, that go round in a circle, or, with an emblem, the emblem and they at its foot.
/// Under them is a round of silk, with the folds that go with the `name` the group is kept by. They move now and then, as everywhere,
/// and who is at work in the group is seen working.
fn cover(room: &mut Room, name: &str, all: &[Member], emblem: &str, side: f32, window: &mut Window, cx: &mut Context<Room>) -> Div { cover_at(room, name, all, emblem, side, side, side, window, cx) }
/// Asks for the faces of a cover drawn for `made` points, and says whether all of them are there.
pub(super) fn ready(room: &mut Room, all: &[Member], emblem: &str, made: f32, window: &Window) -> bool {
    let places = places(all.len(), EMBLEMS.iter().any(|e| e.0 == emblem));
    all.iter().zip(places).fold(true, |there, (m, [_, _, k])| avatar::ready(room, m.tone, m.mood(), made * k, window) && there)
}
/// The same with its faces drawn for `made` points and its silk for `cloth`, seen at `side`, for one that grows under the pointer.
#[allow(clippy::too_many_arguments)]
pub(super) fn cover_at(room: &mut Room, name: &str, all: &[Member], emblem: &str, made: f32, cloth: f32, side: f32, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let ground = side * 0.94;
    let silk = Cloth::round(cloth * 0.94).seen(side / cloth).fold(fold(name)).faces();
    let mut out = div().relative().size(px(side)).flex_none().child(div().absolute().left(px((side - ground) / 2.0)).top_0().child(silk));
    let art = drawing(emblem, made * 0.54, window);
    if let Some(art) = &art {
        out = out.child(div().absolute().left(px(side * 0.23)).top(px(side * 0.09)).child(img(art.clone()).size(px(side * 0.54))));
    }
    if art.is_none() && all.len() > 1 {
        let some = &all[..all.len().min(3)];
        let faces = some.iter().zip(ring(some.len(), 0.0)).map(|(m, [_, _, k])| avatar::drawn(room, m.tone, m.mood(), made * k, true, window, cx)).collect();
        let key = format!("{} {made}", some.iter().map(|m| m.id.as_str()).collect::<Vec<_>>().join(" "));
        return out.child(round(faces, all.iter().any(|m| m.busy), room.parts.crew.faces.turns.entry(key).or_default().clone()));
    }
    for (m, [x, y, k]) in all.iter().zip(places(all.len(), art.is_some())) {
        let face = avatar::sized(room, m.tone, m.mood(), made * k, side * k, window, cx);
        out = out.child(div().absolute().left(px(side * x)).top(px(side * y)).child(face));
    }
    out
}
/// Whether what is written now goes to a group.
pub fn speaking(room: &Room) -> bool { room.chat.as_ref().is_some_and(|id| room.desk.read(|s| !s.band(id).is_empty())) }
/// The cover of the group of a conversation, if it is one.
pub fn cover_of(room: &mut Room, chat: &Chat, side: f32, window: &mut Window, cx: &mut Context<Room>) -> Option<Div> {
    let band = chat.band.clone()?;
    let all = room.desk.read(|s| members(s, Some(&chat.id), &band));
    Some(cover(room, &chat.id, &all, &band.emblem, side, window, cx))
}

/// Whether the chat of a group has its floating head, as the one of an agent. With nothing said its welcome already has the cover, and
/// beside another thread each one has its own line.
pub fn floats(room: &Room, chat: Option<&Chat>, roomy: bool) -> bool { roomy && !room.divided() && chat.is_some_and(|c| c.band.is_some() && !c.items.is_empty()) }
/// How much of the head goes over the words, that begin under the line of the header.
pub const OVER: f32 = super::chat::HEAD - 44.0;
/// The floating head of a group: its cover in glass, its name and what it does now. Pressing it changes the group. `field` is the name
/// while it is being written.
pub fn head(room: &mut Room, chat: &Chat, field: Option<AnyElement>, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let band = chat.band.clone()?;
    let all = room.desk.read(|s| members(s, Some(&chat.id), &band));
    let picture = cover(room, &chat.id, &all, &band.emblem, 42.0, window, cx).into_any_element();
    let detail = doing(&all).map(|d| d.0).unwrap_or_else(|| if all.len() == 1 { t!("1 agente").into() } else { tf!("{n} agentes", n = all.len()) });
    let working = all.iter().any(|m| m.busy).then(|| l.ink.opacity(0.7));
    let writes = field.is_some();
    let name = field.unwrap_or_else(|| div().max_w_full().truncate().child(crate::decode::name(&chat.id, chat.title.clone())).into_any_element());
    let (badge, id) = (super::chat::badge(picture, name, detail, working, cx), chat.id.clone());
    if writes { return Some(badge.into_any_element()); }
    Some(tip("tip band-head", t!("Editar grupo")).below().child(badge.id("band-head").cursor_pointer().aria_label(t!("Editar grupo"))
        // The header behind it moves the window.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |room, _, window, cx| edit(room, &id, window, cx)))).into_any_element())
}

/// Who answers for it: the one it was given or the first. Nobody when all of them do.
fn leading<'a>(band: &Band, all: &'a [Member]) -> Option<&'a Member> { if band.all { return None; } all.iter().find(|m| band.lead.as_ref() == Some(&m.id)).or(all.first()) }

/// «ana, leo y mia».
pub(super) fn listed(names: &[String]) -> String {
    match names { [] => String::new(), [one] => one.clone(), [first @ .., last] => tf!("{names} y {last}", names = first.join(", "), last = last) }
}

pub(super) struct Row { pub(super) id: String, pub(super) name: String, pub(super) band: Band, pub(super) all: Vec<Member>, at: f64, last: Option<(String, String)>, pub(super) asks: bool, pub(super) news: bool }
impl Row {
    fn new(s: &Desk, c: &Chat) -> Option<Row> {
        let band = c.band.clone()?;
        let who = |i: &bruh_core::model::Item| if i.mine { t!("Tú").to_owned() } else if i.agent.is_empty() { "Bruh".to_owned() } else { i.agent.clone() };
        Some(Row {
            all: members(s, Some(&c.id), &band), band, id: c.id.clone(), name: c.title.clone(), at: c.updated, news: c.news,
            last: c.items.last().map(|i| (who(i), first_line(&i.text))),
            asks: s.status_of(c) == Status::Waiting || s.approvals.iter().any(|a| super::asked_in(s, a, &c.id)),
        })
    }
    pub(super) fn begun(&self) -> bool { self.last.is_some() }
    /// What goes under the name: what is happening, what was said last or, with nothing said yet, who is in it.
    pub(super) fn says(&self, l: &Look) -> AnyElement {
        match doing(&self.all) {
            Some((words, true)) => return div().text_color(l.ink).child(words).into_any_element(),
            _ if self.asks => return div().text_color(l.ink).child(t!("Te necesita")).into_any_element(),
            Some((words, _)) => return shimmer(words).into_any_element(),
            None => {}
        }
        match &self.last {
            Some((who, words)) => div().child(format!("{who}: {words}")).into_any_element(),
            None => div().child(listed(&self.all.iter().map(|m| m.name.clone()).collect::<Vec<_>>())).into_any_element(),
        }
    }
    fn end(&self, l: &Look, cx: &App) -> Div {
        let end = div().flex_none().h(px(17.0)).flex().items_center();
        if self.asks { end.child(glyph("hand", 14.0, l.ink)) }
        else if self.all.iter().any(|m| m.busy) { end.child(crate::speech::matrix::dots(SharedString::from(format!("band work {}", self.id)), l.ink, crate::speech::matrix::Shape::Thinking)) }
        else if self.news { end.child(div().size(px(7.0)).rounded_full().bg(crate::scenery::accent(cx))) }
        else { end.text_size(text::SMALL).text_color(l.soft).child(sides::list::ago(self.at, now())) }
    }
}
/// All of them: the pinned ones, then those that need the user and then by when they moved.
pub(super) fn all(room: &Room) -> Vec<Row> {
    let mut all: Vec<Row> = room.desk.read(|s| s.bands().into_iter().filter_map(|c| Row::new(s, c)).collect());
    let pins = &room.parts.sides.marks.pins;
    all.sort_by_key(|r| (!pins.contains(&r.id), !r.asks));
    all
}

/// «Grupos» in the bar, with as much as it takes. With none there is no section: making the first is in the menu of the agents.
pub fn section(room: &mut Room, alone: bool, wanted: &str, window: &mut Window, cx: &mut Context<Room>) -> (Option<AnyElement>, f32) {
    let mut rows = all(room);
    if !wanted.is_empty() { rows.retain(|r| sides::list::called(&r.name, wanted)); }
    if rows.is_empty() { return (None, 0.0); }
    let l = Look::of(cx);
    let light = room.parts.sides.light("bands", cx);
    let add = action("band-add", "plus", t!("Nuevo grupo"), false, cx).on_click(cx.listener(|room, _, window, cx| create(room, window, cx)));
    let head = div().h(px(28.0)).mr(px(-OUT)).flex_none().flex().items_center().pl(px(EDGE))
        .child(div().flex_1().text_size(text::NOTE).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(t!("Grupos"))).child(add);
    let front = room.parts.stage.view() == crate::stage::View::Chat;
    let on = |room: &Room, r: &Row| front && room.chat.as_ref() == Some(&r.id);
    // The one that is open and those that need the user are never behind the way to the rest.
    let shown = if alone { rows.len() } else { rows.iter().rposition(|r| r.asks || on(room, r)).map_or(FEW, |i| FEW.max(i + 1)).min(rows.len()) };
    let mut out = lit(&light, l.ink.opacity(0.055)).flex().flex_col().gap(px(1.0));
    for r in &rows[..shown] {
        let on = on(room, r);
        let cover = cover(room, &r.id, &r.all, &r.band.emblem, 34.0, window, cx);
        let open = r.id.clone();
        let line = row(&light, SharedString::from(format!("band-{}", r.id))).aria_label(r.name.clone()).w_full().flex().flex_none().items_center().gap(px(9.0)).px(px(EDGE - 1.0)).h(px(PAIR)).rounded(corner::ROW).cursor_pointer()
            .when(on, |d| d.bg(l.ink.opacity(0.09)).child(crate::finish::raised(9.0, 1.0, &l)))
            .child(cover)
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
                .child(div().w_full().flex().items_center().gap(px(8.0)).child(div().flex_1().min_w_0().truncate().text_size(text::BODY).line_height(px(17.0)).font_weight(if on || r.news || r.asks { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).child(r.name.clone())).child(r.end(&l, cx)))
                .child(div().w_full().truncate().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(r.says(&l))))
            .on_click(cx.listener(move |room, _, window, cx| room.show(Some(open.clone()), window, cx)))
            .on_mouse_down(MouseButton::Right, options(r, cx));
        // Apart from the row: that one listens to the pointer for its own light.
        out = out.child(div().id(SharedString::from(format!("over-band-{}", r.id))).flex_none().on_hover(hover(&r.all, cx)).child(line));
    }
    let mut height = 8.0 + 30.0 + shown as f32 * LINE;
    if rows.len() > shown {
        height += PART;
        out = out.child(crate::feel::stir("band-all", row(&light, "band-all").h(px(PART)).flex().flex_none().items_center().px(px(EDGE)).rounded(corner::ROW).cursor_pointer()
            .text_size(text::NOTE).font_weight(FontWeight::MEDIUM).text_color(crate::scenery::quiet_ink(&l, cx)).child(tf!("Ver todos ({})", rows.len()))
            .on_click(cx.listener(|room, _, window, cx| room.show_agents(window, cx)))));
    }
    (Some(div().flex_none().pt(px(8.0)).flex().flex_col().gap(px(2.0)).child(head).child(out).into_any_element()), height)
}
/// The pointer comes over a group: its faces answer.
fn hover(all: &[Member], cx: &mut Context<Room>) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    let tones: Vec<usize> = all.iter().take(3).map(|m| m.tone).collect();
    cx.listener(move |room, on: &bool, _, cx| if *on { for tone in &tones { avatar::poke(room, *tone); } cx.notify(); })
}
/// Group actions under the right button, shared with the collapsed-sidebar dock.
pub(super) fn entries(me: &WeakEntity<Room>, id: &str, busy: bool, begun: bool, cx: &App) -> Vec<Entry> {
    let pinned = me.read_with(cx, |room, _| room.parts.sides.marks.pins.contains(&id.to_owned())).unwrap_or(false);
    let does = |words: &'static str, act: fn(&mut Room, &str, &mut Window, &mut Context<Room>)| { let (me, id) = (me.clone(), id.to_owned()); Entry::row(words, move |window, cx| { let _ = me.update(cx, |room, cx| act(room, &id, window, cx)); }) };
    let mut all = vec![does(t!("Abrir"), |room, id, window, cx| room.show(Some(id.into()), window, cx)).sf("bubble.left", "message-circle"),
        does(t!("Editar grupo…"), edit).sf("pencil", "pencil"),
        if pinned { does(t!("Desanclar"), |room, id, _, cx| room.pin(id, cx)).sf("pin.slash", "pin-off") } else { does(t!("Anclar arriba"), |room, id, _, cx| room.pin(id, cx)).sf("pin", "pin") }];
    if !busy {
        all.push(Entry::line());
        if begun { all.push(does(t!("Archivar"), |room, id, window, cx| { room.archive_chat(id, false, window, cx); }).sf("archivebox", "archive")); }
        all.push(Entry::more(t!("Borrar"), vec![Entry::header(t!("No se puede deshacer")), does(t!("Borrar grupo"), |room, id, window, cx| room.erase_band(id, window, cx)).sf("trash", "trash")]).sf("trash", "trash"));
    }
    all
}
pub(super) fn options(r: &Row, cx: &mut Context<Room>) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    let (me, id, busy, begun) = (cx.weak_entity(), r.id.clone(), r.all.iter().any(|m| m.busy), r.begun());
    move |e, window, cx| {
        menu::open(entries(&me, &id, busy, begun, cx), Bounds::new(e.position, size(px(1.0), px(1.0))), true, window, cx);
    }
}

/// «Grupos» in the page of the agents: the cover in large, the name with when it moved, and two lines of what was said last.
pub fn list(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let rows = all(room);
    if rows.is_empty() { return None; }
    let l = Look::of(cx);
    let count = rows.len();
    let mut out = div().flex_none().p(px(4.0)).rounded(corner::PANEL).bg(l.ink.opacity(0.055)).flex().flex_col();
    for (n, r) in rows.iter().enumerate() {
        let cover = cover(room, &r.id, &r.all, &r.band.emblem, 54.0, window, cx);
        let open = r.id.clone();
        let over = hover(&r.all, cx);
        out = out.child(div().id(SharedString::from(format!("over-band-card-{}", r.id))).flex_none().on_hover(over).child(crate::feel::stir(SharedString::from(format!("band-card-{}", r.id)), press(div().id(SharedString::from(format!("band-card-{}", r.id)))).aria_label(r.name.clone()).focusable().tab_stop(true).w_full().flex_none().px(px(9.0)).py(px(9.0)).flex().items_center().gap(px(13.0)).rounded(corner::TILE).cursor_pointer()
            .hover(move |s| s.bg(l.ink.opacity(0.05))).focus_visible(move |s| s.bg(l.ink.opacity(0.09)))
            .child(cover)
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
                .child(div().flex().items_center().gap(px(8.0)).child(div().flex_1().min_w_0().truncate().text_size(px(14.0)).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(r.name.clone())).child(r.end(&l, cx)).child(glyph("chevron-right", 12.0, l.faint)))
                .child(div().text_size(text::BODY).line_height(px(17.0)).max_h(px(34.0)).overflow_hidden().line_clamp(2).text_color(l.soft).child(r.says(&l))))
            .on_click(cx.listener(move |room, _, window, cx| room.show(Some(open.clone()), window, cx)))
            .on_mouse_down(MouseButton::Right, options(r, cx)))));
        // From the words on, as in a list of messages: under the cover it would cut it from the next one.
        if n + 1 < count { out = out.child(div().h(px(1.0)).ml(px(76.0)).mr(px(9.0)).bg(l.ink.opacity(0.07))); }
    }
    Some(div().flex_none().pt(px(8.0)).flex().flex_col().gap(px(8.0))
        .child(div().pl(px(4.0)).text_size(text::BODY).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Grupos"))).child(out).into_any_element())
}

/// A group with nothing said in it yet: who is in it and how to speak to one alone.
pub fn welcome(room: &mut Room, chat: &Chat, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let band = chat.band.clone()?;
    let all = room.desk.read(|s| members(s, Some(&chat.id), &band));
    let cover = cover(room, &chat.id, &all, &band.emblem, if roomy { 104.0 } else { 76.0 }, window, cx);
    let names: Vec<String> = all.iter().map(|m| m.name.clone()).collect();
    let lead = leading(&band, &all);
    let how = match (lead, names.first()) {
        (_, None) => t!("Ya no queda nadie en el grupo. Edítalo para añadir agentes.").to_owned(),
        (Some(lead), _) => tf!("{name} contesta y reparte el trabajo entre los demás. Con @ hablas con uno solo.", name = lead.name),
        (None, Some(one)) => tf!("Contestan todos. Para hablar con uno solo, escribe @{name}.", name = one),
    };
    Some(div().w_full().flex().flex_col().items_center().text_center().gap(px(5.0)).child(cover.mb(px(9.0)))
        .child(div().max_w_full().truncate().text_size(px(if roomy { 24.0 } else { 19.0 })).line_height(px(if roomy { 30.0 } else { 24.0 })).font_weight(FontWeight::SEMIBOLD).child(chat.title.clone()))
        .child(div().text_size(text::BODY).line_height(px(17.0)).text_color(l.ink.opacity(0.82)).child(listed(&names)))
        .child(div().max_w(px(380.0)).text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft).child(how)).into_any_element())
}

pub fn create(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) { form_of(room, Draft::default(), String::new(), window, cx) }
pub fn edit(room: &mut Room, chat: &str, window: &mut Window, cx: &mut Context<Room>) {
    let Some((name, band)) = room.desk.read(|s| s.chat(chat).and_then(|c| Some((c.title.clone(), c.band.clone()?)))) else { return };
    form_of(room, Draft { chat: Some(chat.into()), band }, name, window, cx);
}
fn form_of(room: &mut Room, draft: Draft, name: String, window: &mut Window, cx: &mut Context<Room>) {
    let Some(f) = &room.parts.crew.fields else { return };
    let new = draft.chat.is_none();
    f.memory.clone().update(cx, |f, cx| f.set_value(draft.band.memory.clone(), window, cx));
    f.goal.clone().update(cx, |f, cx| f.set_value(draft.band.goal.clone(), window, cx));
    f.band.clone().update(cx, |f, cx| { f.set_value(name, window, cx); if new { f.focus(window, cx); } });
    room.parts.crew.band = draft;
    if room.parts.crew.at == At::Band { room.parts.crew.at = At::List; }
    go(room, At::Band, window, cx);
    crate::stage::open(room, crate::stage::Page::Agents, window, cx);
}
/// Keeps the group and opens it, or says why it cannot.
pub fn save(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.crew.at != At::Band { return; }
    let Some(f) = room.parts.crew.fields() else { return };
    let (name, mut draft) = (f.band.read(cx).value().to_string(), room.parts.crew.band.clone());
    draft.band.goal = f.goal.read(cx).value().trim().to_owned();
    // Left as it was, it may have learnt something meanwhile.
    let written = f.memory.read(cx).value().trim().to_owned();
    draft.band.memory = if written != draft.band.memory.trim() { written } else { draft.chat.as_ref().and_then(|id| room.desk.read(|s| Some(s.chat(id)?.band.as_ref()?.memory.clone()))).unwrap_or(written) };
    match room.desk.put_band(draft.chat.as_deref(), &name, draft.band) {
        Ok(id) => { go(room, At::List, window, cx); room.show(Some(id), window, cx) }
        Err(why) => { room.parts.crew.problem = why; cx.notify(); }
    }
}

/// The form: the cover as it will be with its name, who is in it, its emblem and who answers.
pub fn form(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let Some((name, memory, goal)) = room.parts.crew.fields().map(|f| (f.band.clone(), f.memory.clone(), f.goal.clone())) else { return div().into_any_element() };
    let Draft { chat, band } = room.parts.crew.band.clone();
    let everyone: Vec<Profile> = room.desk.read(|s| s.crew.members.iter().map(|m| m.profile.clone()).collect());
    let inside = room.desk.read(|s| members(s, None, &band));
    let ring = move |on: bool| l.ink.opacity(if on { 0.85 } else { 0.0 });
    let small = |words: &'static str| div().text_size(px(12.0)).line_height(px(15.0)).font_weight(FontWeight::SEMIBOLD).child(words);
    let soft = |words: String| div().text_size(px(10.0)).line_height(px(13.0)).text_color(l.soft).child(words);

    let cover = if inside.is_empty() && band.emblem.is_empty() { div().child(Cloth::round(64.0).fold(fold("")).over(glyph("users", 26.0, l.ink))) }
        else { cover(room, chat.as_deref().unwrap_or_default(), &inside, &band.emblem, 64.0, window, cx) };
    let who = inset(&l).flex().items_center().gap(px(14.0)).child(cover)
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(3.0))
            .child(plain_input(&name).text_size(px(17.0)).px(px(0.0)).font_weight(FontWeight::SEMIBOLD).aria_label(t!("Nombre del grupo")))
            .child(soft(if inside.is_empty() { t!("Elige quién está en él").to_owned() } else { listed(&inside.iter().map(|m| m.name.clone()).collect::<Vec<_>>()) })));

    let people: Vec<AnyElement> = everyone.iter().map(|p| {
        let on = band.members.contains(&p.id);
        let picture = avatar::lively(room, avatar::guise(p), if on { Mood::Warm } else { Mood::Calm }, 40.0, None, window, cx);
        let id = p.id.clone();
        press(div().id(SharedString::from(format!("band-member-{id}"))).focusable().tab_stop(true).w(px(74.0)).py(px(7.0)).flex().flex_col().items_center().gap(px(4.0)).rounded(px(12.0)).border_2().border_color(ring(on)).hover(move |d| d.bg(l.ink.opacity(0.06))))
            .aria_label(p.name.clone()).aria_selected(on).child(div().opacity(if on { 1.0 } else { 0.62 }).child(picture))
            .child(div().max_w_full().px(px(4.0)).truncate().text_size(text::NOTE).line_height(px(15.0)).text_color(if on { l.ink } else { l.soft }).child(p.name.clone()))
            .on_click(cx.listener(move |room, _, _, cx| {
                let band = &mut room.parts.crew.band.band;
                if let Some(at) = band.members.iter().position(|m| *m == id) { band.members.remove(at); if band.lead.as_ref() == Some(&id) { band.lead = None; } } else { band.members.push(id.clone()); }
                room.parts.crew.problem.clear();
                room.body.chimes.play(Chime::Pick);
                cx.notify();
            })).into_any_element()
    }).collect();
    let few = everyone.len() < LEAST;
    let team = inset(&l).flex().flex_col().gap(px(9.0)).child(small(t!("Miembros")))
        .child(if few { div().flex().items_center().gap(px(8.0)).child(soft(t!("Para un grupo hacen falta al menos dos agentes.").to_owned()).flex_1())
                .child(bits::button("band-agent", t!("Nuevo agente"), l.ink, cx).on_click(cx.listener(|room, _, window, cx| room.create_agent(window, cx)))) }
            else { div().flex().flex_wrap().gap(px(4.0)).mx(px(-4.0)).children(people) });

    let emblems: Vec<AnyElement> = std::iter::once("").chain(EMBLEMS.map(|e| e.0)).map(|key| {
        let on = band.emblem == key;
        let art = drawing(key, 28.0, window).map_or_else(|| glyph("users", 20.0, l.ink).into_any_element(), |art| img(art).size(px(28.0)).into_any_element());
        tip(SharedString::from(format!("tip band emblem {key}")), title(key)).child(press(div().id(SharedString::from(format!("band-emblem-{key}"))).focusable().tab_stop(true).size(px(42.0)).flex().items_center().justify_center().rounded(px(11.0)).border_2().border_color(ring(on)).hover(move |d| d.bg(l.ink.opacity(0.06))))
            .aria_label(title(key)).aria_selected(on).child(art)
            .on_click(cx.listener(move |room, _, _, cx| { room.parts.crew.band.band.emblem = key.into(); room.body.chimes.play(Chime::Pick); cx.notify(); }))).into_any_element()
    }).collect();
    let art = inset(&l).flex().flex_col().gap(px(9.0)).child(small(t!("Portada"))).child(div().flex().flex_wrap().gap(px(4.0)).mx(px(-4.0)).children(emblems));

    let lead = leading(&band, &inside);
    let (me, now, choices) = (cx.weak_entity(), lead.map(|m| m.id.clone()), inside.clone());
    let leads = move |_: &mut Window, _: &mut App| {
        let set = |to: Option<String>| { let me = me.clone(); move |_: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| { (room.parts.crew.band.band.all, room.parts.crew.band.band.lead) = (to.is_none(), to.clone()); cx.notify(); }); } };
        let mut all: Vec<Entry> = choices.iter().map(|m| Entry::row(m.name.clone(), set(Some(m.id.clone()))).on(now.as_ref() == Some(&m.id))).collect();
        all.extend([Entry::line(), Entry::row(t!("Todos"), set(None)).sf("person.2", "users").on(now.is_none())]);
        all
    };
    // Each answer is paid by the account of who gives it: that is said here, where it is decided.
    let cost = match lead { Some(m) => tf!("{name} contesta y reparte el trabajo entre los demás", name = m.name), None if inside.len() >= LEAST => tf!("Cada mensaje lo contestan {n} agentes, y cada uno gasta sus tokens", n = inside.len()), None => t!("Cada agente gasta sus tokens al contestar").to_owned() };
    let how = inset(&l).flex().flex_col().gap(px(9.0)).text_size(px(11.0)).line_height(px(13.0))
        .child(div().w_full().flex().items_center().gap(px(8.0)).child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child(t!("Quién contesta")).child(soft(cost)))
            .child(bits::menu_field("band-lead", lead.map_or_else(|| t!("Todos").to_owned(), |m| m.name.clone()), None, leads, cx)))
        .child(hairline(&l)).child(soft(t!("Si nombras a uno con @, contesta solo ese.").to_owned()));
    let pace = { let (me, now) = (cx.weak_entity(), band.beat); move |_: &mut Window, _: &mut App| super::pending::beats(now, me.clone(), |room, m| room.parts.crew.band.band.beat = m) };
    let row = |title: &'static str, note: &'static str, control: AnyElement| div().w_full().flex().items_center().gap(px(8.0)).child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child(title).child(soft(note.to_owned()))).child(control);
    let mut alone = inset(&l).flex().flex_col().gap(px(9.0)).text_size(px(11.0)).line_height(px(13.0))
        .child(row(t!("Rondas"), t!("Cada cuánto vuelve solo a lo que dejó pendiente. Sin pendientes no gasta"), bits::menu_field("band-beat", super::pending::beat(band.beat), None, pace, cx).into_any_element()));
    if crate::computer::possible() {
        let lever = Switch::new("band-machine", band.machine).on_change(cx.listener(|room, on: &bool, _, cx| { room.parts.crew.band.band.machine = *on; cx.notify(); })).aria_label(t!("Computadora común"));
        alone = alone.child(hairline(&l)).child(row(t!("Computadora común"), t!("Todos usan la misma, con sus sesiones y archivos"), lever.into_any_element()));
    }

    let empty = goal.read(cx).value().is_empty();
    let goal = inset(&l).flex().flex_col().gap(px(5.0)).child(small(t!("Objetivo")))
        .child(div().relative().mx(px(-4.0)).text_size(px(11.0)).line_height(px(13.0)).when(empty, |d| d.child(div().absolute().top_0().left(px(4.0)).right(px(4.0)).text_color(l.soft).child(t!("Para qué está el grupo. Lo leen todos."))))
            .child(plain_area(&goal).text_size(px(11.0)).line_height(px(13.0)).py(px(0.0)).aria_label(t!("Objetivo"))));
    let empty = memory.read(cx).value().is_empty();
    let memory = inset(&l).flex().flex_col().gap(px(5.0)).child(small(t!("Memoria del grupo")))
        .child(div().relative().mx(px(-4.0)).text_size(px(11.0)).line_height(px(13.0)).when(empty, |d| d.child(div().absolute().top_0().left(px(4.0)).right(px(4.0)).text_color(l.soft).child(t!("Lo que el grupo acuerda y aprende. Se escribe solo mientras trabaja."))))
            .child(plain_area(&memory).text_size(px(11.0)).line_height(px(13.0)).py(px(0.0)).aria_label(t!("Memoria del grupo"))));

    let problem = room.parts.crew.problem.clone();
    let mut foot = div().flex_none().w_full().flex().items_center().gap(px(8.0));
    if let Some(id) = chat.clone().filter(|_| room.parts.crew.removing) {
        foot = foot.child(Question::new("trash", t!("¿Borrar el grupo y su chat?")).ink(l.bad).says(t!("No se puede deshacer."))
            .key(key("band-no", t!("Cancelar"), Key::Keep, Cut::FULL, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.crew.removing = false; cx.notify(); })))
            .key(key("band-gone", t!("Borrar"), Key::Loses, Cut::FULL, cx).on_click(cx.listener(move |room, _, window, cx| { go(room, At::List, window, cx); room.erase_band(&id, window, cx); }))));
    } else {
        if chat.is_some() { foot = foot.child(bits::button("band-remove", t!("Borrar grupo…"), l.ink, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.crew.removing = true; cx.notify(); }))); }
        let back = chat.clone();
        foot = foot.child(div().flex_1())
            .child(bits::button("band-cancel", t!("Cancelar"), l.ink, cx).on_click(cx.listener(move |room, _, window, cx| { go(room, At::List, window, cx); if back.is_some() { room.show(back.clone(), window, cx); } })))
            .child(bits::prominent("band-save", if chat.is_some() { t!("Guardar") } else { t!("Crear grupo") }, window, cx).on_click(cx.listener(|room, _, window, cx| save(room, window, cx))));
    }
    let panels = div().id("band-form").flex().flex_col().gap(px(10.0)).children([who, team, goal, how, alone, memory, art].map(|d| div().flex_none().child(d)));
    div().flex_1().min_h_0().flex().flex_col().gap(px(10.0))
        .child(bits::faded("band-form-scroll", panels, window, cx))
        .children((!problem.is_empty()).then(|| div().flex_none().w_full().text_center().text_size(px(10.0)).line_height(px(13.0)).text_color(rgb(0xff9f0a)).child(problem)))
        .child(foot).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{EMBLEMS, EVERY, PASS, places, ring, title, turned};
    #[test]
    fn every_emblem_is_drawn_and_has_a_name() {
        let mut seen = std::collections::HashSet::new();
        for (name, svg) in EMBLEMS {
            assert!(super::super::forms::picture(std::str::from_utf8(svg).unwrap(), 56).is_some(), "{name}");
            assert!(title(name) != title("") && seen.insert(title(name)), "{name}");
        }
    }
    #[test]
    fn the_faces_stay_in_the_cover() {
        for emblem in [false, true] { for count in 0..6 {
            let all = places(count, emblem);
            assert_eq!(all.len(), count.min(3));
            for [x, y, k] in &all { assert!(*x >= 0.0 && *y >= 0.0 && x + k <= 1.001 && y + k <= 1.02, "{count} {emblem}"); }
            // None is hidden behind another.
            for (i, a) in all.iter().enumerate() { for b in &all[i + 1..] { assert!(((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() > a[2] * 0.8, "{count} {emblem}"); } }
        } }
    }
    #[test]
    fn a_cover_goes_round_and_rests_between_passes() {
        for count in [2, 3] {
            // Each pass leaves every face where the next one was.
            let (a, b) = (turned(count, false, PASS + 0.1), turned(count, false, EVERY + PASS + 0.1));
            assert!((b.0 - a.0 - 1.0 / count as f32).rem_euclid(1.0).min(1.0) < 1e-4 || (b.0 - a.0 - 1.0 / count as f32).abs() < 1e-4, "{a:?} {b:?}");
            assert!(a.1.is_some_and(|w| (w - (EVERY - PASS - 0.1)).abs() < 1e-6) && turned(count, false, 0.4).1.is_none() && turned(count, true, 3.0).1.is_none());
            // Wherever they are, they stay inside and none hides another.
            for step in 0..24 {
                let all = ring(count, step as f32 / 24.0);
                for [x, y, k] in &all { assert!(*x >= -0.001 && *y >= -0.001 && x + k <= 1.001 && y + k <= 1.001, "{count} {step}"); }
                for (i, a) in all.iter().enumerate() { for b in &all[i + 1..] { assert!(((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() > a[2] * 0.8); } }
            }
        }
    }
}
