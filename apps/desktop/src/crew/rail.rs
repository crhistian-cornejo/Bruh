//! The agents in the bar: up to three pinned ones in large, side by side, and under them the rest with what each is at. Pins keep
//! their order, and a question never hides behind the disclosure.
use super::{At, avatar, badge};
use crate::{feel::{row, rows as lit}, look::*, room::Room, sides::{self, action}, speech::{shimmer, tip::{Edge, tip}}, stage::View, typing::menu::{self, Entry}};
use bruh_figure::Mood;
use bruh_system::chime::Chime;
use crate::sides::geometry::{EDGE, ICON, PAIR, PART};
use gpui::{prelude::*, *};

pub(super) const MOST: usize = 3;
/// How many go under the pinned ones before the disclosure.
const FEW: usize = 3;
/// A row is as tall as that of a conversation, and the point under it.
const LINE: f32 = PAIR + 1.0;
const WELL: f32 = LINE * 4.0;
/// The first row there is, with nobody yet.
const FIRST: f32 = 33.0;
/// The picture of a pinned one, its place with the name under it, and the picture of a row.
pub(super) const LARGE: f32 = 56.0;
const TILE: f32 = 88.0;
pub(super) const SMALL: f32 = 32.0;
/// How much of its picture the face takes.
pub(super) const FACE: f32 = 0.76;
const PINS: &str = "crew.pins";

#[derive(Default)]
pub struct State { all: bool, hot: Option<String>, pub(super) about: super::about::State }

impl State {
    pub fn hot(&self) -> Option<&str> { self.hot.as_deref() }
    pub(super) fn quiet(&mut self) { self.hot = None; }
}
/// Until the user picks, the pinned ones are the first ones.
pub fn pinned(saved: Option<&[String]>, members: &[String]) -> Vec<String> {
    match saved { None => members.iter().take(MOST).cloned().collect(), Some(all) => all.iter().filter(|id| members.contains(id)).take(MOST).cloned().collect() }
}
/// With the three places taken, the last one leaves its own to the new one.
pub fn toggled(id: &str, saved: Option<&[String]>, members: &[String]) -> Vec<String> {
    let mut all = pinned(saved, members);
    match all.iter().position(|p| p == id) { Some(at) => { all.remove(at); } None => { all.truncate(MOST - 1); all.push(id.into()); } }
    all
}

pub(super) struct Row { pub(super) id: String, pub(super) name: String, pub(super) tone: usize, pub(super) doing: Option<&'static str>, /// What it was asked to do, and what it asks the user.
    task: String, question: String, last: Option<(f64, String)>, pub(super) count: Option<badge::Count> }

impl Row {
    pub(super) fn asks(&self) -> bool { self.count.is_some_and(|n| n.why == badge::Why::Asks) }
    pub(super) fn mood(&self) -> Mood { if self.doing.is_some() { Mood::Thinking } else { Mood::Calm } }
}
/// All of them, in the order they were made.
pub(super) fn all(room: &Room) -> Vec<Row> {
    room.desk.read(|s| s.crew.members.iter().map(|m| Row {
        id: m.profile.id.clone(), name: m.profile.name.clone(), tone: avatar::guise(&m.profile),
        doing: s.crew.at_work(&m.profile.id).map(|r| word(r.activity())), task: s.crew.at_work(&m.profile.id).map(|r| first_line(r.task.about())).unwrap_or_default(),
        question: s.approvals.iter().find(|a| a.chat.strip_prefix(bruh_core::crew::ASKS).is_some_and(|who| bruh_core::crew::owner(who) == m.profile.id)).map(|a| a.title.clone()).unwrap_or_default(),
        last: m.items.last().map(|i| (i.created, first_line(&i.text))), count: badge::of(s, &m.profile.id),
    }).collect())
}
/// One of them as it is named in a list elsewhere: what it needs, what it is at or the last thing said, and when.
pub struct Mate { pub id: String, pub name: String, pub tone: usize, pub says: String, pub last: Option<f64> }
/// All of them, the pinned ones first.
pub fn mates(room: &Room) -> Vec<Mate> {
    let mut all = all(room);
    let pins = pins(room, &all);
    all.sort_by_key(|r| (pins.iter().position(|id| id == &r.id).unwrap_or(MOST), !r.asks(), r.doing.is_none()));
    all.into_iter().map(|r| {
        let says = if r.asks() { if r.question.is_empty() { t!("Te necesita").to_owned() } else { r.question.clone() } } else if let Some(doing) = r.doing { if r.task.is_empty() { doing.to_owned() } else { r.task.clone() } } else { r.last.as_ref().map(|l| l.1.clone()).unwrap_or_default() };
        Mate { tone: r.tone, says, last: r.last.map(|l| l.0), id: r.id, name: r.name }
    }).collect()
}
/// The pinned ones, as the user has them.
pub(super) fn pins(room: &Room, all: &[Row]) -> Vec<String> {
    let members: Vec<String> = all.iter().map(|r| r.id.clone()).collect();
    pinned(room.body.prefs.get::<Vec<String>>(PINS).as_deref(), &members)
}

/// `alone` in the bar, all of them are seen: the whole of it scrolls. With something `wanted`, only who is called that, one under
/// another, and nothing when nobody is.
/// Return the extra height with the rows so scrolling uses the same count as the rendered roster.
pub fn section(room: &mut Room, alone: bool, wanted: &str, window: &mut Window, cx: &mut Context<Room>) -> (Option<AnyElement>, f32) {
    let l = Look::of(cx);
    let light = room.parts.sides.light("crew", cx);
    let mut all = all(room);
    if !wanted.is_empty() {
        all.retain(|r| sides::list::called(&r.name, wanted));
        if all.is_empty() { return (None, 0.0); }
    }
    let add = action("crew-add", "plus", t!("Nuevo agente"), false, cx).on_click(cx.listener(|room, _, window, cx| room.create_agent(window, cx)));
    let head = div().h(px(28.0)).mr(px(-crate::sides::geometry::OUT)).flex_none().flex().items_center().pl(px(EDGE))
        .child(div().flex_1().text_size(text::NOTE).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(t!("Agentes"))).children(busy(room, cx)).child(add)
        .child(div().w(px(30.0)).flex().justify_center().child(room.crew_menu(cx)));
    let mut out = lit(&light, l.ink.opacity(0.055)).flex().flex_col().gap(px(1.0));
    let mut height = FIRST;
    if all.is_empty() {
        out = out.child(crate::feel::stir("first-agent", row(&light, "first-agent").w_full().flex().items_center().gap(px(EDGE)).px(px(EDGE)).h(px(FIRST - 1.0)).rounded(corner::ROW).cursor_pointer()
            .child(div().w(px(ICON)).flex().flex_none().justify_center().child(glyph("users", 18.0, l.soft)))
            .child(div().text_size(text::BODY).child(t!("Crea tu primer agente")))
            .on_click(cx.listener(|room, _, window, cx| room.create_agent(window, cx)))));
    } else {
        let pins = pins(room, &all);
        // With the full list open, selecting a row must not move it away from the pointer.
        let open = room.parts.crew.rail.all;
        let front = all.iter().find(|r| is_on(room, &r.id)).map(|r| r.id.clone());
        let selected = |r: &Row| !open && front.as_ref() == Some(&r.id);
        all.sort_by_key(|r| (pins.iter().position(|id| id == &r.id).unwrap_or(MOST), !r.asks(),
            !selected(r), !open && r.doing.is_none(), !open && r.count.is_none()));
        let last_name = pins.last().filter(|_| pins.len() == MOST).and_then(|id| all.iter().find(|r| &r.id == id)).map(|r| r.name.clone());
        let says = |id: &str| pinning(&pins, id, last_name.as_deref());
        // The pinned ones have their own place, three to a line whoever they are, so nobody moves when one is taken away.
        let rest = all.split_off(if wanted.is_empty() { pins.len() } else { 0 });
        if !all.is_empty() {
            height = TILE + 5.0;
            let tiles: Vec<AnyElement> = all.iter().map(|r| tile(room, r, says(&r.id), window, cx)).collect();
            out = out.child(div().w_full().h(px(TILE)).mb(px(4.0)).flex_none().flex().gap(px(2.0)).map(|d| if crate::interface::new() {
                // They grow from the middle, each as wide as with the line full.
                d.justify_center().children(tiles.into_iter().map(|t| div().flex_1().min_w_0().max_w(relative(0.328)).h_full().flex().child(t)))
            } else { d.children(tiles).children((all.len()..MOST).map(|_| div().flex_1())) }));
        } else { height = 0.0; }
        let shown = if alone { rest.len() } else { rest.iter().rposition(|r| r.asks() || selected(r)).map_or(FEW, |i| FEW.max(i + 1)).min(rest.len()) };
        height += shown as f32 * LINE;
        out = out.children(rest.iter().take(shown).map(|r| line(room, r, says(&r.id), &light, window, cx)));
        if rest.len() > shown {
            height += PART + if open { ((rest.len() - shown) as f32 * LINE).min(WELL) } else { 0.0 };
            let more: Vec<AnyElement> = rest.iter().skip(shown).map(|r| div().flex_none().pb(px(1.0)).child(line(room, r, says(&r.id), &light, window, cx)).into_any_element()).collect();
            let words = if open { t!("Ver menos").to_owned() } else { tf!("Ver todos ({})", all.len() + rest.len()) };
            out = out.child(div().flex().flex_col()
                .child(drawer("crew-rest", open, move |_, _| crate::frost::well("crew-rest-rows", px(WELL), more).into_any_element()))
                .child(crate::feel::stir("crew-all", row(&light, "crew-all").h(px(PART)).flex().flex_none().items_center().gap(px(5.0)).px(px(EDGE)).rounded(corner::ROW).cursor_pointer()
                    .text_size(text::NOTE).font_weight(FontWeight::MEDIUM).text_color(crate::scenery::quiet_ink(&l, cx)).child(words).child(Chevron::new("crew-all", open).down())
                    .on_click(cx.listener(|room, _, _, cx| { room.parts.crew.rail.all = !room.parts.crew.rail.all; cx.notify(); })))));
        }
    }
    let section = div().flex_none().pt(px(8.0)).flex().flex_col().gap(px(2.0)).child(head).child(out).children(super::about::card(room, window, cx)).child(super::about::gate(cx)).into_any_element();
    (Some(section), height - 40.0)
}

/// How many are at work beside the name of the section, helpers and conversations too, and the way to all of them. Alone there
/// is nothing to say.
fn busy(room: &Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let (many, asks) = room.desk.read(super::board::count);
    if many == 0 { return None; }
    let says = match (asks, many) { (true, _) => t!("Te necesita").to_owned(), (_, 1) => t!("1 tarea en marcha").into(), (_, n) => tf!("{n} tareas en marcha", n = n) };
    let pill = crate::feel::tap("crew-busy", move |p, _, _| div().h(px(18.0 * p.scale)).min_w(px(18.0)).px(px(6.0)).flex().items_center().justify_center().rounded_full()
        .map(|d| if asks { d.bg(l.ink.opacity(1.0 - 0.14 * p.light)).text_color(l.paper) } else { d.bg(l.ink.opacity(0.09 + 0.06 * p.light)).text_color(l.ink) })
        .text_size(text::SMALL).line_height(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(if many > 99 { "99+".to_owned() } else { many.to_string() }))
        .h(px(18.0)).aria_label(says.clone()).on_click(cx.listener(|room, _, window, cx| room.show_agents(window, cx)));
    Some(tip("tip crew-busy", says).child(pill).into_any_element())
}

fn word(activity: &'static str) -> &'static str { match activity { "Ejecutando comandos" => t!("Ejecutando"), "Editando archivos" => t!("Editando"), "Usando herramientas" => t!("Trabajando"), other => bruh_lang::tr(other) } }
/// The first line of a message, without its marks.
pub fn first_line(text: &str) -> String {
    // An answer to something begins with what it answers, which is for the model.
    let own = crate::speech::Quote::unwrap(text).map(|q| q.1);
    let text = own.as_deref().unwrap_or(text);
    text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().filter(|c| !"*_`#>".contains(*c)).collect::<String>().trim().to_owned()
}

/// What pinning this one does. `last` is the pinned one that would leave its place, when there is no other.
pub(super) fn pinning(pins: &[String], id: &str, last: Option<&str>) -> String {
    if pins.iter().any(|p| p == id) { t!("Desanclar").to_owned() } else { last.map_or_else(|| t!("Anclar arriba").into(), |n| tf!("Anclar en el lugar de {n}", n = n)) }
}
pub(super) fn is_on(room: &Room, id: &str) -> bool { room.parts.stage.view() == View::Agents && matches!(&room.parts.crew.at, At::Chat(who) if bruh_core::crew::owner(who) == id) }
fn pin(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let members: Vec<String> = room.desk.read(|s| s.crew.members.iter().map(|m| m.profile.id.clone()).collect());
    let saved: Option<Vec<String>> = room.body.prefs.get(PINS);
    let was = pinned(saved.as_deref(), &members).iter().any(|p| p == id);
    room.body.prefs.set(PINS, toggled(id, saved.as_deref(), &members));
    room.body.chimes.play(if was { Chime::Unpin } else { Chime::Pin });
    room.parts.crew.rail.hot = None;
    super::about::hush(room, cx);
    cx.notify();
}
fn hover(id: &str, cx: &mut Context<Room>) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    let id = id.to_owned();
    cx.listener(move |room, on: &bool, window, cx| {
        if *on && super::about::gone(room, window) { return; }
        if !on && !super::about::gone(room, window) { super::about::back(room); }
        let hot = &mut room.parts.crew.rail.hot;
        let came = *on && hot.as_ref() != Some(&id);
        if *on { *hot = Some(id.clone()) } else if hot.as_ref() == Some(&id) { *hot = None }
        if came && let Some(tone) = room.desk.read(|s| s.crew.member(&id).map(|m| avatar::guise(&m.profile))) { avatar::poke(room, tone); }
        super::about::over(room, &id, *on, cx);
        cx.notify();
    })
}
/// «Abrir» and pinning, shared with the collapsed-sidebar dock.
pub(super) fn entries(me: &WeakEntity<Room>, id: &str, says: &str) -> Vec<Entry> {
    let (a, b, open, held) = (me.clone(), me.clone(), id.to_owned(), id.to_owned());
    vec![Entry::row(t!("Abrir"), move |window, cx| { let _ = a.update(cx, |room, cx| super::open(room, open.clone(), window, cx)); }).sf("bubble.left", "message-circle"),
        Entry::row(says.to_owned(), move |_, cx| { let _ = b.update(cx, |room, cx| pin(room, &held, cx)); }).sf(if says == t!("Desanclar") { "pin.slash" } else { "pin" }, if says == t!("Desanclar") { "pin-off" } else { "pin" })]
}
/// «Abrir» and pinning, under the right button.
pub(super) fn options(id: &str, says: &str, cx: &mut Context<Room>) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    let (me, id, says) = (cx.weak_entity(), id.to_owned(), says.to_owned());
    move |e, window, cx| {
        let _ = me.update(cx, |room, cx| super::about::hush(room, cx));
        menu::open(entries(&me, &id, &says), Bounds::new(e.position, size(px(1.0), px(1.0))), true, window, cx);
    }
}
/// Over the row and not in it: a button inside another one does not get its clicks. It does not cover the row for the pointer either:
/// the row would think it was left, take the button away, find the pointer again and bring it back, for ever.
fn pin_button(room: &Room, id: &str, says: String, cx: &mut Context<Room>) -> Option<AnyElement> {
    if room.parts.crew.rail.hot.as_deref() != Some(id) { return None; }
    let l = Look::of(cx);
    let held = id.to_owned();
    let button = crate::feel::stir(SharedString::from(format!("pin-{id}")), div().id(SharedString::from(format!("pin-{id}"))).size(px(22.0)).flex().items_center().justify_center().rounded(px(6.0)).cursor_pointer().bg(l.paper.opacity(0.92)).hover(|s| s.bg(l.paper))
        .child(glyph(if says == t!("Desanclar") { "pin-off" } else { "pin" }, 14.0, l.ink)).on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); pin(room, &held, cx) })));
    Some(tip(SharedString::from(format!("tip pin {id}")), says).edge(Edge::Leading).child(button).into_any_element())
}

/// An agent on the ground of its own colours, square as a picture: the round ones are of people.
fn portrait(room: &mut Room, r: &Row, size: f32, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let picture = avatar::lively(room, r.tone, r.mood(), size * FACE, None, window, cx);
    framed(r, picture, size, cx)
}
/// A face on that ground.
pub(super) fn framed(r: &Row, picture: AnyElement, size: f32, cx: &App) -> Div {
    let dark = avatar::dark(cx);
    let own = avatar::plain(r.tone);
    let (top, foot) = if dark { (0.34, 0.16) } else { (0.36, 0.17) };
    div().size(px(size)).flex_none().flex().items_center().justify_center().rounded(px(size * 0.23))
        .bg(linear_gradient(180.0, linear_color_stop(own.opacity(top), 0.0), linear_color_stop(own.opacity(foot), 1.0))).child(div().flex_none().child(picture))
}
/// One of the pinned ones. Over its picture, only what changes: that it needs the user, that it answered or that it is at work.
fn tile(room: &mut Room, r: &Row, says: String, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let on = is_on(room, &r.id);
    let ring = crate::scenery::accent(cx);
    let hot = room.parts.crew.rail.hot.as_deref() == Some(&r.id);
    let pinner = pin_button(room, &r.id, says.clone(), cx);
    let picture = portrait(room, r, LARGE, window, cx).relative()
        .children(r.doing.map(|_| div().absolute().right(px(-3.0)).bottom(px(-3.0)).size(px(19.0)).flex().items_center().justify_center().rounded(px(6.0)).bg(l.paper)
            .child(crate::speech::matrix::dots(SharedString::from(format!("tile work {}", r.id)), l.ink, crate::speech::matrix::Shape::Thinking))))
        .children(r.count.filter(|n| n.why != badge::Why::Works && !hot).map(|n| {
            let asks = n.why == badge::Why::Asks;
            div().absolute().top(px(-4.0)).right(px(-4.0)).min_w(px(16.0)).h(px(16.0)).px(px(4.0)).flex().items_center().justify_center().rounded_full().border(px(1.5)).border_color(l.paper)
                .bg(if asks { l.ink } else { ring }).text_color(l.paper).text_size(text::TINY).line_height(px(12.0)).font_weight(FontWeight::BOLD).child(if n.many > 9 { "9+".to_owned() } else { n.many.to_string() })
        }));
    let open = r.id.clone();
    let said = match (&r.count, r.doing) { (Some(n), _) => format!("{}: {}", r.name, n.says()), (None, Some(doing)) => format!("{}: {doing}", r.name), _ => r.name.clone() };
    let over = l.ink.opacity(if on { 0.10 } else { 0.05 });
    let body = press(div().id(SharedString::from(format!("tile-{}", r.id)))).focusable().tab_stop(true).aria_label(said).aria_selected(on).size_full().flex().flex_col().items_center().justify_center().gap(px(5.0)).rounded(px(12.0))
        .border(px(1.5)).border_color(l.ink.opacity(0.0)).when(on, |d| d.bg(l.ink.opacity(0.09))).hover(move |s| s.bg(over)).focus_visible(move |s| s.border_color(ring))
        .child(picture)
        .child(div().max_w_full().px(px(3.0)).truncate().text_size(text::NOTE).line_height(px(16.0)).font_weight(if on || r.count.is_some() { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).text_color(l.ink.opacity(if on || r.count.is_some() { 1.0 } else { 0.75 })).child(r.name.clone()))
        .on_click(cx.listener(move |room, _, window, cx| { super::about::hush(room, cx); super::open(room, open.clone(), window, cx) }))
        .on_mouse_down(MouseButton::Right, options(&r.id, &says, cx));
    div().id(SharedString::from(format!("over-tile-{}", r.id))).relative().flex_1().min_w_0().h_full().on_hover(hover(&r.id, cx))
        .child(body).child(super::about::place(room, &r.id))
        .children(pinner.map(|b| div().absolute().top(px(2.0)).right(px(2.0)).child(b)))
        .into_any_element()
}

/// The picture, the name with when it last said something, and under it what it needs, what it is at or what it said.
fn line(room: &mut Room, r: &Row, says: String, light: &Entity<crate::feel::RowLight>, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let on = is_on(room, &r.id);
    let picture = portrait(room, r, SMALL, window, cx);
    let hot = room.parts.crew.rail.hot.as_deref() == Some(&r.id);
    let pinner = pin_button(room, &r.id, says.clone(), cx);
    let bold = on || r.count.is_some_and(|n| n.why != badge::Why::Works);
    let end = div().flex_none().h(px(17.0)).flex().items_center().opacity(if hot { 0.0 } else { 1.0 });
    let end = match r.count {
        Some(n) if n.why == badge::Why::Asks => end.child(glyph("hand", 14.0, l.ink)),
        Some(n) if n.why == badge::Why::News => end.child(div().size(px(7.0)).rounded_full().bg(crate::scenery::accent(cx))),
        _ if r.doing.is_some() => end.child(crate::speech::matrix::dots(SharedString::from(format!("row work {}", r.id)), l.ink, crate::speech::matrix::Shape::Thinking)),
        _ => end.text_size(text::SMALL).text_color(l.soft).children(r.last.as_ref().map(|(at, _)| sides::list::ago(*at, bruh_core::model::now()))),
    };
    let detail = div().w_full().truncate().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft);
    let detail = if r.asks() { detail.text_color(l.ink).child(if r.question.is_empty() { t!("Te necesita").to_owned() } else { r.question.clone() }) }
        else if let Some(doing) = r.doing { if r.task.is_empty() { detail.child(shimmer(doing)) } else { detail.child(r.task.clone()) } }
        else { detail.child(r.last.as_ref().map(|(_, words)| words.clone()).filter(|w| !w.is_empty()).unwrap_or_else(|| t!("Sin mensajes todavía").to_owned())) };
    let open = r.id.clone();
    let said = r.count.as_ref().map_or_else(|| r.name.clone(), |n| format!("{}: {}", r.name, n.says()));
    let body = row(light, SharedString::from(format!("crew-{}", r.id))).aria_label(said).w_full().flex().flex_none().items_center().gap(px(10.0)).px(px(EDGE)).h(px(PAIR)).rounded(corner::ROW).cursor_pointer()
        .when(on, |d| d.bg(l.ink.opacity(0.09)).child(crate::finish::raised(9.0, 1.0, &l)))
        .child(picture)
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
            .child(div().w_full().flex().items_center().gap(px(8.0)).child(div().flex_1().min_w_0().truncate().text_size(text::BODY).line_height(px(17.0)).font_weight(if bold { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).child(r.name.clone())).child(end))
            .child(detail))
        .on_click(cx.listener(move |room, _, window, cx| { super::about::hush(room, cx); super::open(room, open.clone(), window, cx) }))
        .on_mouse_down(MouseButton::Right, options(&r.id, &says, cx));
    div().id(SharedString::from(format!("over-crew-{}", r.id))).relative().flex_none().on_hover(hover(&r.id, cx))
        .child(body).child(super::about::place(room, &r.id))
        .children(pinner.map(|b| div().absolute().top(px(3.0)).right(px(5.0)).child(b)))
        .into_any_element()
}
