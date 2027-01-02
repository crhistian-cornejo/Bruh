//! What the window of the chat draws, as the small card beside him and as the big room: one header, one page at a time and the field.
//! From `ChatBubble.swift` and `CompanionCard.swift`.
use crate::{hotkeys::{self, Act}, feel::{Moving, follow, smooth, tap}, look::*, room::Room, sides::{self, geometry}, speech::tip::{Edge, tip}, stage::{self, Page, View}, typing::menu::{self, Entry}};
use bruh_core::{desk::Status, model::Chat};
use gpui::{prelude::*, *};

const PAD: f32 = 14.0;
/// The cross has more air in its button than the emblem has at the other end: its group goes out by it.
const TUCK: f32 = 5.0;
/// How far a page comes from. The chat is on the left and what it opens, on the right: going back always looks like going back.
const AWAY: f32 = 38.0;
const EMBLEM: &[u8] = include_bytes!("../assets/Emblem.png");
/// The widest the list of conversations gets in the big one.
const LIST: f32 = 660.0;

#[derive(Default)]
pub struct State { pub(crate) menus: menu::Scope, emblem: Option<std::sync::Arc<Image>>, turn: Moving, from: View, to: View,
    /// The chat of a subagent in the place of its conversation, and how far it has come in.
    inner: Moving, within: Option<String> }

pub fn emblem(room: &mut Room) -> std::sync::Arc<Image> { room.parts.card.emblem.get_or_insert_with(|| std::sync::Arc::new(Image::from_bytes(ImageFormat::Png, EMBLEM.to_vec()))).clone() }
/// A button of the header, with its name under it.
fn tool(id: &'static str, name: &str, says: &'static str, keys: &str, edge: Edge, cx: &mut Context<Room>, run: impl Fn(&mut Room, &mut Window, &mut Context<Room>) + 'static) -> AnyElement {
    tip(SharedString::from(format!("tip {id}")), says).keys(keys).edge(edge).below().child(sides::bare(id, name, says, false, cx).on_click(cx.listener(move |room, _, window, cx| run(room, window, cx)))).into_any_element()
}
pub fn new_chat(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) { room.parts.stage.browsing = false; room.show(None, window, cx); room.fields.text.update(cx, |f, cx| f.focus(window, cx)); }

/// The chat is there at once, without crossing with the page that leaves.
pub fn land(room: &mut Room) {
    let view = room.parts.stage.view();
    let c = &mut room.parts.card;
    (c.from, c.to) = (view, view);
    c.turn.jump(1.0);
}
/// Whether the landscape of a chat goes under the column, in the window itself. While pages cross it goes with its own.
pub fn lift(room: &mut Room, chat: Option<&Chat>, roomy: bool, cx: &App) -> bool {
    let c = &room.parts.card;
    let settled = room.parts.stage.view() == View::Chat && c.to == View::Chat && (c.turn.goal() == 0.0 || !c.turn.moving());
    let parted = roomy && settled && crate::crew::helpers::inside(room).is_none();
    let lifted = parted && (bare(room, chat) || crate::scenery::landscape_in_chat(cx));
    (room.parts.panes.parted, room.parts.panes.lifted) = (parted, lifted);
    lifted
}
/// The greeting of a new conversation, or what was said in it.
pub fn talk(room: &mut Room, chat: Option<&Chat>, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    if bare(room, chat) { welcome(room, chat, roomy, window, cx) } else { room.talk_of(roomy, window, cx) }
}
/// Nothing has been said in it.
pub fn bare(room: &Room, chat: Option<&Chat>) -> bool { chat.is_none_or(|c| c.items.is_empty()) && !room.live() }
/// The page and its header, crossing with the one that leaves.
pub fn column(room: &mut Room, chat: Option<&Chat>, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let view = match room.parts.stage.view() { View::Chat if room.parts.aside.over && !roomy => View::Aside, v => v };
    let still = cx.reduce_motion();
    let c = &mut room.parts.card;
    if view != c.to {
        (c.from, c.to) = (c.to, view);
        c.turn.jump(0.0);
        if still { c.turn.jump(1.0) } else { c.turn.to(1.0, smooth(0.2)) }
    }
    let (from, t) = (c.from, if c.turn.goal() == 0.0 { 1.0 } else { c.turn.value().clamp(0.0, 1.0) });
    let moving = c.turn.moving() && t < 0.999;
    if moving { window.request_animation_frame(); }
    let mut body = div().relative().size_full();
    if moving {
        let side = if from == View::Chat { -1.0 } else { 1.0 };
        let old = page(room, from, chat, roomy, window, cx);
        body = body.child(div().absolute().top_0().bottom_0().w_full().left(px(if still { 0.0 } else { side * AWAY * t })).opacity(1.0 - t).child(old));
    }
    let side = if view == View::Chat { -1.0 } else { 1.0 };
    let now = page(room, view, chat, roomy, window, cx);
    body.child(div().absolute().top_0().bottom_0().w_full().left(px(if still || !moving { 0.0 } else { side * AWAY * (1.0 - t) })).opacity(if moving { t } else { 1.0 }).child(now)).into_any_element()
}

fn page(room: &mut Room, view: View, chat: Option<&Chat>, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    // The music brings its own.
    if view == View::Threads { return room.threads_page(roomy, window, cx); }
    if view == View::Music { return crate::tunes::page(room, window, cx); }
    if view == View::Agents { return crate::crew::page(room, roomy, window, cx); }
    if view == View::Aside { return crate::aside::page(room, window, cx); }
    if view == View::Inbox { return crate::inbox::page(room, roomy, window, cx); }
    if view == View::Archived { return crate::archive::page(room, roomy, window, cx); }
    if view == View::Automations { return crate::room::settings::automations::page::page(room, roomy, window, cx); }
    if view == View::Pulls { return crate::pulls::page(room, roomy, window, cx); }
    if view == View::Usage { return crate::usage::page(room, roomy, window, cx); }
    // In the big window the header and the field are drawn apart: words that arrive go by without laying them out again.
    let within = if view == View::Chat { crate::crew::helpers::inside(room) } else { None };
    if view == View::Chat && roomy {
        let still = cx.reduce_motion();
        let c = &mut room.parts.card;
        if c.within != within {
            c.within = within.clone();
            c.inner.jump(0.0);
            if still { c.inner.jump(1.0) } else { c.inner.to(1.0, smooth(0.24)) }
        }
        if c.inner.moving() { window.request_animation_frame(); }
    }
    let (come, side) = (if room.parts.card.inner.goal() == 0.0 { 1.0 } else { room.parts.card.inner.value().clamp(0.0, 1.0) }, if within.is_some() { 1.0 } else { -1.0 });
    let step = move |what: AnyElement| if come >= 0.999 { what } else { div().relative().left(px(side * 10.0 * (1.0 - come))).size_full().opacity(come).child(what).into_any_element() };
    if let Some(id) = within {
        let what = crate::crew::helper_page(room, &id, window, cx);
        let scenery = crate::scenery::landscape_in_chat(cx).then(|| crate::landscape::behind(room, false, window, cx)).flatten();
        return div().relative().size_full().children(scenery).child(step(what)).into_any_element();
    }
    let apart = roomy && view == View::Chat;
    let head = if apart { crate::pane::tall(room, crate::pane::Kind::Head, cx) } else { header(room, view, chat, roomy, window, cx) };
    let top = if roomy { geometry::TOP } else { PAD };
    let frame = div().size_full().flex().flex_col().pt(px(top)).child(div().px(px(PAD)).child(head));
    match view {
        View::Chat => {
            let empty = bare(room, chat);
            let shows = empty || crate::scenery::landscape_in_chat(cx);
            let talk = if room.parts.panes.parted { div().flex_1().min_h_0().child(crate::pane::of(room, crate::pane::Kind::Talk, cx)).into_any_element() } else { talk(room, chat, roomy, window, cx) };
            let talk = sides::switch(room.chat.as_deref(), talk, cx);
            let field = if apart { crate::pane::tall(room, crate::pane::Kind::Field, cx) } else { room.composer(chat, window, cx).into_any_element() };
            let badge = chat.filter(|c| crate::crew::bands::floats(room, Some(c), roomy)).and_then(|c| { let field = naming(room, Some(&c.id), cx).map(|f| f.w(px(200.0)).into_any_element()); crate::crew::bands::head(room, c, field, window, cx) });
            let rivals = chat.and_then(|c| c.group.clone()).map(|g| room.rivals(&g, cx));
            // The landscape goes first, behind header and field alike.
            let scenery = (shows && !room.parts.panes.lifted).then(|| crate::landscape::behind(room, !empty, window, cx)).flatten();
            let field = if shows { div().relative().flex_none().child(crate::landscape::keep(false, window, cx)).child(field).into_any_element() } else { field.into_any_element() };
            // A new chat has its field in the middle, under the greeting. With the first message it goes down to its place.
            let (field, foot) = if roomy {
                use std::{cell::Cell, rc::Rc};
                let kept = window.use_keyed_state("field-middle", cx, |window, _| (Rc::new(Cell::new(f32::from(window.viewport_size().height) - top - 44.0)), Rc::new(Cell::new(FIELD))));
                let (whole, tall) = kept.read(cx).clone();
                let up = crate::feel::follow("field-up", if empty { 1.0 } else { 0.0 }, smooth(0.42), window, cx);
                let (lift, ground) = middle(whole.get(), tall.get(), up);
                crate::landscape::ground((up > 0.0).then_some(ground), window, cx);
                let told = |cell: Rc<Cell<f32>>| canvas(move |b: Bounds<Pixels>, window, _| if (cell.replace(b.size.height.into()) - f32::from(b.size.height)).abs() > 0.5 { window.request_animation_frame(); }, |_, _, _, _| {}).absolute().inset_0();
                let measure = div().absolute().left_0().right_0().bottom_0().top(px(top + 44.0)).child(told(whole));
                (div().relative().flex_none().child(told(tall)).child(field).into_any_element(), Some((measure, div().flex_none().h(px(lift)).children((empty && chat.is_none_or(|c| c.band.is_none())).then(|| crate::starts::view(room, lift, window, cx)).flatten()))))
            } else { crate::landscape::ground(None, window, cx); (field, None) };
            let (measure, foot) = foot.unzip();
            frame.relative().children(measure).child(crate::scenery::beam(crate::scenery::Spot::Chat, cx)).children(scenery).children(rivals).child(div().h(px(10.0)).flex_none()).child(talk).child(div().absolute().left_0().right_0().bottom_0().top(px(top + 44.0)).child(crate::scenery::wave(crate::scenery::Spot::Chat))).child(field).children(foot)
                // Over the words, that go up behind it.
                .children(badge.map(|b| div().absolute().top(px(top)).left_0().right_0().px(px(96.0)).flex().justify_center().child(b))).into_any_element()
        }
        View::List => {
            let list = room.listing(window, cx);
            frame.child(div().flex_1().min_h_0().flex().flex_col().items_center().px(px(PAD)).pt(px(10.0)).pb(px(PAD)).child(div().w_full().max_w(px(if roomy { LIST } else { 4000.0 })).flex_1().min_h_0().flex().flex_col().child(list))).into_any_element()
        }
        View::Connectors => { let list = crate::links::page(room, roomy, window, cx); frame.child(div().flex_1().min_h_0().pt(px(10.0)).px(px(PAD)).pb(px(PAD)).child(list)).into_any_element() }
        View::Threads | View::Agents | View::Music | View::Inbox | View::Archived | View::Automations | View::Pulls | View::Usage | View::Aside => frame.child(div().flex_1()).into_any_element(),
    }
}

/// The field where the title of a conversation is written, while it is.
fn naming(room: &Room, known: Option<&str>, cx: &mut Context<Room>) -> Option<TextField> {
    let s = &room.parts.sides;
    let field = s.rename.clone().filter(|_| s.heading && s.renaming.is_some() && s.renaming.as_deref() == known)?;
    Some(TextField::new(&field, cx).w(px(320.0)).min_w_0().rounded(crate::look::corner::ROW).font_weight(FontWeight::SEMIBOLD)
        // The header moves the window: not while a hand is on the field.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_escape(cx.listener(|room, _, _, cx| { room.parts.sides.renaming = None; cx.stop_propagation(); cx.notify(); })))
}
pub fn header(room: &mut Room, view: View, chat: Option<&Chat>, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    // In the big one the buttons of the window take the left while the bar is away, and the one of the panel the right corner.
    // Divided, the left one is of whoever stands first, which may be the other thread.
    let away = 1.0 - room.parts.sides.rail.value().clamp(0.0, 1.0);
    let corner = !(roomy && view == View::Chat && room.other_first());
    let (left, right) = if roomy { (if corner { sides::shell::lead(room) } else { 0.0 }, room.corner()) } else { (4.0, 0.0) };
    let line = div().h(px(34.0)).flex_none().w_full().flex().items_center().gap(px(10.0)).pl(px(left)).pr(px(right));
    let line = if roomy { mover(line) } else { line.id("head") };
    let title = |words: &str| div().text_size(px(13.0)).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(words.to_owned());
    match view {
        View::Chat if !roomy => {
            let over = crate::canvas::hosts(room);
            let empty = chat.is_none_or(|c| c.items.is_empty());
            let name = if empty { "Bruh".to_owned() } else { chat.map(|c| c.title.clone()).filter(|t| !t.is_empty()).unwrap_or(t!("Conversación").into()) };
            let busy = room.live();
            let goal = if busy { 0.92 } else { 1.0 };
            let emblem = emblem(room);
            let c = &mut room.parts.card;
            let size = 27.0 * follow("emblem", goal, smooth(0.5), window, cx);
            let me = cx.weak_entity();
            let of = chat.map(|c| c.id.clone()).unwrap_or_default();
            let face = tap("title", move |p, _, _| div().h(px(28.0)).max_w_full().px(px(8.0)).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON).bg(title_wash(&l, p))
                .child(div().min_w_0().truncate().text_size(px(13.5)).line_height(px(17.0)).font_weight(FontWeight::SEMIBOLD).child(crate::decode::name(&of, name.clone())))
                .child(icon("chevron-down").size(px(12.0)).flex_none().text_color(l.soft))).h(px(28.0)).max_w_full();
            line.child(div().size(px(27.0)).flex_none().flex().items_center().justify_center().child(img(emblem).size(px(size))))
                .child(div().flex_1().min_w_0().flex().child(menu::trigger_genie("title-menu", c.menus.clone(), move |_, cx| me.update(cx, |room, cx| entries(room, cx)).unwrap_or_default(), face).ml(px(-6.0)).min_w_0().flex_shrink(1.0)))
                .children(elsewhere(room, cx))
                .child(div().flex_none().flex().mr(px(-TUCK))
                    .child(tool("card-new", "square-pen", t!("Nueva conversación"), &hotkeys::label(Act::New), Edge::Trailing, cx, new_chat))
                    // Over a canvas it is the same card, and it closes into its emblem. What puts it beside is in the corner of the canvas, once.
                    .children((!over).then(|| tool("card-grow", "maximize-2", t!("Ampliar"), "", Edge::Trailing, cx, stage::grow)))
                    .child(if over { tool("card-shut", "x", t!("Plegar la conversación"), "", Edge::Trailing, cx, crate::canvas::hush) } else { tool("card-shut", "x", t!("Cerrar"), "esc", Edge::Trailing, cx, stage::away) })).into_any_element()
        }
        View::Chat => {
            let name = chat.filter(|c| !c.items.is_empty() || c.band.is_some()).map(|c| c.title.clone()).filter(|t| !t.is_empty()).unwrap_or(t!("Nueva conversación").into());
            let known = chat.filter(|c| !c.items.is_empty() || c.band.is_some()).map(|c| c.id.clone());
            let floats = crate::crew::bands::floats(room, chat, roomy);
            let field = if floats { None } else { naming(room, known.as_deref(), cx).map(|f| f.ml(px(-8.0)).into_any_element()) };
            let name = field.unwrap_or_else(|| div().text_size(px(13.0)).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).min_w_0().truncate().child(crate::decode::name(known.as_deref().unwrap_or_default(), name)).into_any_element());
            let cover = chat.filter(|_| !floats).and_then(|c| crate::crew::bands::cover_of(room, c, 26.0, window, cx));
            let more = div().flex_none().ml(px(if floats { 0.0 } else { -6.0 })).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(room.title_menu(known.as_deref().unwrap_or_default(), cx));
            let heading = div().min_w_0().ml(px(if corner { -10.0 * (1.0 - away) } else { 0.0 })).flex().items_center();
            // With two on screen, the title of the one that has the keyboard stands on a plate of its own.
            let heading = if room.divided() {
                let shut = tip("tip leave-side", t!("Cerrar este lado")).below().child(sides::bare("leave-side", "x", t!("Cerrar este lado"), false, cx)
                    .on_click(cx.listener(|room, _, window, cx| room.leave_side(window, cx))));
                heading.child(floating(&l, 10.0, 0.1).min_w_0().h(px(30.0)).pl(px(10.0)).pr(px(2.0)).flex().items_center().gap(px(8.0)).child(name).child(more)
                    .child(div().flex_none().ml(px(-6.0)).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(shut)))
            } else if floats { heading.child(more) } else { heading.gap(px(10.0)).children(cover).child(name).child(more) };
            line.children(corner.then(|| sides::rail_button(room, cx))).child(heading).child(div().flex_1()).children(elsewhere(room, cx)).children(room.divided().then(|| sides::own_corner(room, window, cx))).into_any_element()
        }
        View::List => line.child(back(cx)).child(title(t!("Hilos"))).child(div().flex_1()).child(tool("list-new", "square-pen", t!("Nueva conversación"), &hotkeys::label(Act::New), Edge::Trailing, cx, new_chat)).into_any_element(),
        View::Connectors => {
            let tools = (!roomy).then(|| {
                let spin = room.desk.connections.said().loading.then(|| Spinner::new(l.soft));
                [div().child(title(t!("Conectores"))).into_any_element(), div().flex_1().into_any_element()].into_iter().chain(spin.map(IntoElement::into_any_element)).chain([crate::links::refresh_tool(room, cx)]).collect::<Vec<_>>()
            });
            line.child(back(cx)).children(tools.into_iter().flatten()).into_any_element()
        }
        View::Threads | View::Music | View::Agents | View::Inbox | View::Archived | View::Automations | View::Pulls | View::Usage | View::Aside => line.pl(px(left.max(0.0))).justify_center().relative()
            .when(!sides::trail::alone(room), |d| d.child(div().absolute().left(px(if roomy { left } else { 0.0 })).child(to_chat(cx)))).child(title(if view == View::Threads { t!("Hilos") } else if view == View::Music { t!("Música") } else if view == View::Archived { t!("Archivadas") } else if view == View::Usage { t!("Uso") } else { t!("Agentes") })).into_any_element(),
    }
}
/// The empty part of a header moves the window, and two clicks widen it, as a title bar does.
fn mover(line: Div) -> Stateful<Div> {
    line.id("head").window_control_area(WindowControlArea::Drag).on_mouse_down(MouseButton::Left, |e, window, _| if e.click_count == 2 { window.titlebar_double_click() } else { window.start_window_move() })
}
fn back(cx: &mut Context<Room>) -> AnyElement {
    tool("back", "chevron-left", t!("Volver"), "", Edge::Leading, cx, |room, window, cx| { (room.parts.stage.browsing, room.parts.stage.choosing) = (false, false); room.fields.text.update(cx, |f, cx| f.focus(window, cx)); cx.notify(); })
}
/// Music and the agents are pages of their own, with a round button of glass to the chat.
fn to_chat(cx: &mut Context<Room>) -> AnyElement {
    tip("tip to-chat", t!("Volver al chat")).edge(Edge::Leading).below().child(sides::back("to-chat", t!("Volver al chat"), cx).on_click(cx.listener(|room, _, window, cx| stage::open(room, Page::Chat, window, cx)))).into_any_element()
}

/// The small chat inside the big window, over a canvas: the same header, words and field, in its own card.
pub fn small(room: &mut Room, chat: Option<&Chat>, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let head = header(room, View::Chat, chat, false, window, cx);
    let talk = if bare(room, chat) { welcome(room, chat, false, window, cx) } else { div().flex_1().min_h_0().child(crate::pane::of(room, crate::pane::Kind::Talk, cx)).into_any_element() };
    let field = crate::pane::tall(room, crate::pane::Kind::Field, cx);
    div().size_full().relative().child(room.parts.card.menus.measure())
        .child(div().size_full().flex().flex_col().pt(px(PAD)).child(div().px(px(PAD)).child(head)).child(div().h(px(6.0)).flex_none()).child(talk).child(field)).into_any_element()
}

/// Everything that is not used at every moment, under the name of the conversation.
fn entries(room: &mut Room, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.weak_entity();
    let mut others: Vec<(String, String, bool, f64)> = room.desk.read(|s| s.talks().filter(|c| room.chat.as_ref() != Some(&c.id)).map(|c| (c.id.clone(), c.title.clone(), matches!(s.status_of(c), Status::Working | Status::Waiting), c.updated)).collect());
    others.sort_by(|a, b| b.3.total_cmp(&a.3));
    let go = |run: fn(&mut Room, &mut Window, &mut Context<Room>)| { let me = me.clone(); move |window: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| run(room, window, cx)); } };
    let mut all = vec![];
    if !others.is_empty() {
        all.push(Entry::header(t!("Recientes")));
        for (id, name, busy, _) in others.into_iter().take(5) {
            let me = me.clone();
            let name = if name.chars().count() > 44 { format!("{}…", name.chars().take(44).collect::<String>().trim()) } else { name };
            all.push(Entry::row(name, move |window, cx| { let _ = me.update(cx, |room, cx| room.show(Some(id.clone()), window, cx)); }).icon(if busy { "message-circle-more" } else { "message-circle" }));
        }
        all.push(Entry::row(t!("Todas las conversaciones…"), go(|room, _, cx| { room.parts.stage.browsing = true; cx.notify(); })).icon("rotate-ccw-clock"));
        all.push(Entry::line());
    }
    all.push(Entry::row(t!("Lienzo"), go(|room, window, cx| crate::canvas::begin(room, window, cx))).sf("square.on.circle", "shapes"));
    all.push(Entry::row(t!("Agentes"), go(|room, window, cx| room.show_agents(window, cx))).icon("users"));
    all.push(Entry::row(t!("Bandeja"), go(|room, window, cx| stage::open(room, Page::Inbox, window, cx))).icon("inbox"));
    all.push(Entry::row(t!("Pull requests"), go(|room, window, cx| stage::open(room, Page::Pulls, window, cx))).icon("git-pull-request"));
    all.push(Entry::row(t!("Uso y tokens"), go(|room, window, cx| stage::open(room, Page::Usage, window, cx))).icon("gauge"));
    all.push(Entry::row(t!("Automatizaciones"), go(|room, window, cx| stage::open(room, Page::Automations, window, cx))).icon("calendar-clock"));
    all.push(Entry::row(t!("Archivadas"), go(|room, window, cx| stage::open(room, Page::Archived, window, cx))).icon("archive"));
    all.push(Entry::line());
    all.push(Entry::row(t!("Ajustes…"), go(settings)).icon("settings").key(","));
    all
}
/// The settings have the big window.
pub fn settings(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) { room.configure(None, window, cx); }

fn activity(room: &Room) -> Vec<(Busy, Status)> {
    let making = crate::canvas::making(room);
    room.desk.read(|s| s.talks().filter_map(|c| {
        // What its canvas is still making is work of its own, although it already answered.
        let status = match s.status_of(c) { Status::Idle | Status::Ready if making.contains(&c.id) => Status::Working, now => now };
        matches!(status, Status::Working | Status::Waiting | Status::Ready | Status::Failed)
            .then(|| (Busy { id: c.id.clone(), title: c.title.clone(), project: c.project.clone(), updated: c.updated }, status))
    }).collect())
}

/// Work and unread results, in the same menu from any conversation.
pub(crate) fn elsewhere(room: &mut Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let all = activity(room);
    let news = all.iter().find(|(_, status)| matches!(status, Status::Ready | Status::Failed));
    let (words, says, state, shape) = match (news, all.as_slice()) {
        (Some((one, state)), _) => (t!("Ver").to_owned(), if *state == Status::Failed { tf!("«{name}» se detuvo", name = one.title) } else { tf!("«{name}» terminó", name = one.title) }, state.clone(), crate::speech::matrix::Shape::Thinking),
        (None, []) => return None,
        (None, [(one, state)]) => {
            let shape = if *state == Status::Working { room.desk.read(|s| crate::speech::matrix::Shape::from_chat(s, &one.id)) } else { crate::speech::matrix::Shape::Thinking };
            (String::new(), tf!("«{}» sigue en marcha", one.title), state.clone(), shape)
        }
        (None, all) => (all.len().to_string(), tf!("{n} conversaciones siguen en marcha", n = all.len()), Status::Working, crate::speech::matrix::Shape::Helping),
    };
    let bare = words.is_empty();
    let face = tap("elsewhere", move |p, _, cx| div().h(px(28.0)).px(px(if bare { 7.0 } else { 8.0 })).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON).bg(title_wash(&l, p))
        .child(sides::state_mark_shape("elsewhere", &state, shape, cx)).when(!bare, |d| d.child(div().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).child(words.clone())))).h(px(28.0));
    let me = cx.weak_entity();
    let rows = move |_: &mut Window, cx: &mut App| me.update(cx, |room, cx| {
        let all = activity(room).into_iter().map(|(chat, _)| chat).collect();
        running(room, all, cx)
    }).unwrap_or_default();
    // Over a canvas, with the card of the chat closed, there is nothing of the chat to keep it in.
    let button = if crate::canvas::hosts(room) && room.parts.canvas.hushed { menu::trigger("elsewhere-menu", true, rows, face) } else { menu::trigger_genie("elsewhere-menu", room.parts.card.menus.clone(), rows, face) };
    let button = button.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    Some(tip("tip elsewhere", says).edge(Edge::Trailing).below().quiet(menu::is_open(cx)).child(button).into_any_element())
}

/// One of the conversations at work, as the list of them needs it.
#[derive(Clone)]
struct Busy { id: String, title: String, project: Option<String>, updated: f64 }

/// Each project with its own, the latest first in both. The ones with no project go last.
fn by_project(mut all: Vec<Busy>) -> Vec<(Option<String>, Vec<Busy>)> {
    all.sort_by(|a, b| b.updated.total_cmp(&a.updated));
    let mut groups: Vec<(Option<String>, Vec<Busy>)> = Vec::new();
    for one in all {
        match groups.iter_mut().find(|g| g.0 == one.project) { Some(g) => g.1.push(one), None => groups.push((one.project.clone(), vec![one])) }
    }
    groups.sort_by_key(|g| g.0.is_none());
    groups
}

/// The rows of that list. Each mark is asked again as it is drawn: one may end or ask for something while the list is open.
fn running(room: &mut Room, busy: Vec<Busy>, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.weak_entity();
    let making = crate::canvas::making(room);
    let mut all = vec![];
    for (project, talks) in by_project(busy) {
        let name = project.as_deref().and_then(|p| std::path::Path::new(p).file_name()).map(|n| n.to_string_lossy().into_owned());
        // The same picture of the project as in the bar, or its initials.
        let (of, seen) = (project.clone(), me.clone());
        all.push(Entry::header(name.unwrap_or_else(|| t!("Sin proyecto").into()))
            .picture(move |_, cx| seen.update(cx, |room, cx| room.chip_of(of.as_deref(), cx)).unwrap_or_else(|_| div().into_any_element())));
        for Busy { id, title, .. } in talks {
            let (me, desk, of, mine) = (me.clone(), room.desk.clone(), id.clone(), id.clone());
            let busy = making.contains(&id);
            // Since when its turn goes. An agent at work has none.
            let began = desk.read(|s| s.live.get(&id).map(|l| l.started));
            let mut row = Entry::row(title, move |window, cx| { let _ = me.update(cx, |room, cx| room.show(Some(id.clone()), window, cx)); })
                .picture(move |_, cx| {
                    let (status, shape) = desk.read(|s| {
                        let status = match s.status(&of) { Status::Idle | Status::Ready if busy => Status::Working, now => now };
                        let shape = if status == Status::Working { crate::speech::matrix::Shape::from_chat(s, &of) } else { crate::speech::matrix::Shape::Thinking };
                        (status, shape)
                    });
                    sides::state_mark_shape(&format!("busy-{of}"), &status, shape, cx)
                });
            // The ones that work on a canvas carry its sign.
            let drawn = room.desk.canvas_of(&mine).is_some_and(|k| k.on);
            if drawn || began.is_some() {
                row = row.tail(move |_, cx| {
                    let l = Look::of(cx);
                    div().flex().items_center().gap(px(7.0)).children(drawn.then(|| glyph("shapes", 13.0, l.soft))).children(began.map(crate::crew::bits::elapsed)).into_any_element()
                });
            }
            all.push(row);
        }
    }
    all
}

/// The greeting with the line of its project, and the field with its project and its apps, as tall as they are with nothing written.
const GREETING: f32 = 54.0;
const FIELD: f32 = 148.0;
/// The air between them.
const GAP: f32 = 12.0;
/// What the tallest things of the land take over its ground.
const HEAD: f32 = 150.0;
/// How much stays free under the field of a new chat and how high the ground of the land is, both over the bottom. `whole` is what there
/// is under the header, `tall` the field as it is and `up` goes from 0, in its place of always, to 1, in the middle.
fn middle(whole: f32, tall: f32, up: f32) -> (f32, f32) {
    // As it grows with what is written its top stays where it is, and so does the greeting.
    let above = ((whole - GREETING - GAP - FIELD) * 0.47).max(0.0) + GREETING + GAP;
    // The land does not go up with it: it stays under the field, low enough for its trees and houses to be seen whole.
    let (rest, under) = (tall + 4.0, (whole - above - FIELD - HEAD).clamp(26.0, FIELD + 4.0));
    ((whole - above - tall).max(0.0) * up, rest + (under - rest) * up)
}

/// Nothing said yet: only the greeting. What else there is to do is already in the bar.
fn welcome(room: &mut Room, chat: Option<&Chat>, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let hello = crate::hello::Hello::now(room, window, cx);
    let group = chat.and_then(|c| crate::crew::bands::welcome(room, c, roomy, window, cx));
    // In the small chat the cat of the landscape sits on the field: that much stays free under the greeting, so that nothing is written over it.
    const CAT: f32 = 62.0;
    div().flex_1().min_h_0().flex().flex_col().map(|d| if roomy { d.justify_end() } else { d.justify_center() }).items_center().px(px(PAD)).pb(px(if roomy { GAP } else { CAT }))
        .child(div().relative().child(crate::landscape::keep(true, window, cx)).w_full().max_w(px(if roomy { crate::dressing::chat_wide() } else { 4000.0 })).px(px(7.0)).flex().flex_col().gap(px(14.0)).text_size(px(13.0)).line_height(px(16.0))
            .map(|d| if let Some(group) = group { d.child(group) } else { match crate::links::welcome_chosen(room, cx) {
                Some(chosen) => d.child(chosen),
                None => d.child(crate::owner::greeting(if roomy { 28.0 } else { 22.0 }, &hello, cx)),
            } })).into_any_element()
}
/// `TitleStyle`: a pill of ink under the pointer, more of it while held.
fn title_wash(l: &Look, p: crate::feel::Press) -> Hsla { l.ink.opacity(if p.held { 0.13 } else { 0.07 * p.light }) }

#[cfg(test)]
mod tests {
    use super::{Busy, FIELD, GAP, GREETING, by_project, middle};
    #[test]
    fn the_field_of_a_new_chat_is_in_the_middle_and_goes_down_to_its_place() {
        for whole in [380.0f32, 436.0, 516.0, 700.0, 860.0, 1200.0] {
            let (lift, ground) = middle(whole, FIELD, 1.0);
            let top = whole - lift - FIELD;
            // The greeting fits over it, and there is about as much over the two as under them.
            assert!(top >= GREETING + GAP && ((top - GREETING - GAP) - lift).abs() < 0.08 * whole, "{whole}: {top} {lift}");
            // The ground is seen under the field.
            assert!(ground >= 26.0 && ground + 50.0 < lift, "{whole}: {ground} {lift}");
            // Lines written grow downwards: the top does not move.
            assert!((whole - middle(whole, FIELD + 40.0, 1.0).0 - FIELD - 40.0 - top).abs() < 0.01);
            // With the conversation begun, both as always.
            assert_eq!(middle(whole, 110.0, 0.0), (0.0, 114.0));
        }
        // A field taller than what there is never pushes anything out.
        assert_eq!(middle(300.0, 400.0, 1.0).0, 0.0);
    }
    #[test]
    fn those_at_work_go_by_project_the_latest_first() {
        let one = |id: &str, project: Option<&str>, updated: f64| Busy { id: id.into(), title: id.into(), project: project.map(Into::into), updated };
        let all = vec![one("suelta", None, 9.0), one("vieja", Some("/p/a"), 1.0), one("b", Some("/p/b"), 3.0), one("nueva", Some("/p/a"), 5.0)];
        let found: Vec<(Option<String>, Vec<String>)> = by_project(all).into_iter().map(|(p, all)| (p, all.into_iter().map(|c| c.id).collect())).collect();
        let ids = |all: &[&str]| all.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(found, [(Some("/p/a".into()), ids(&["nueva", "vieja"])), (Some("/p/b".into()), ids(&["b"])), (None, ids(&["suelta"]))]);
    }
}
