//! The page of the agents (`AgentsPanel.swift`): one card for each, with what it is doing or how it ended.
use super::{At, bits, go};
use crate::{feel::tap, look::*, room::Room, speech::{self, shimmer}, typing::menu::{self, Entry}};
use bruh_core::crew::Profile;
use bruh_figure::Mood;
use gpui::{prelude::*, *};

struct Card { profile: Profile, mood: Mood, task: String, run: Option<(f64, &'static str)>, waiting: usize, last: Option<bool>, count: Option<super::badge::Count> }

pub fn page(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let tabs = super::templates::tabs(room, cx);
    if room.parts.crew.templates { return super::templates::page(room, tabs, window, cx); }
    let cards: Vec<Card> = room.desk.read(|s| s.crew.members.iter().map(|m| {
        let run = s.crew.at_work(&m.profile.id);
        let last = m.items.last().filter(|i| !i.mine).map(|i| i.failed);
        Card {
            count: super::badge::of(s, &m.profile.id), profile: m.profile.clone(), last, waiting: s.crew.behind(&m.profile.id),
            mood: if run.is_some() { Mood::Thinking } else if last == Some(true) { Mood::Unsure } else { Mood::Warm },
            task: run.map(|r| r.task.about().to_owned()).or_else(|| m.items.iter().rev().find(|i| i.mine).map(|i| i.text.clone())).unwrap_or_default(),
            run: run.map(|r| (r.started, r.activity())),
        }
    }).collect());
    let empty = cards.is_empty();
    let rows: Vec<AnyElement> = cards.into_iter().map(|c| card(room, c, window, cx)).collect();
    // One list, as the team under it: five cards one after another weighed more than what they said.
    let rows = (!empty).then(|| div().flex_none().p(px(4.0)).rounded(corner::PANEL).bg(l.ink.opacity(0.055)).flex().flex_col().children(rows));
    // Who is at work goes first, with the helpers of each: the list of all of them keeps its place under it, and says its name.
    let board = super::board_view::section(room, window, cx);
    let rows = rows.map(|rows| if board.is_some() { div().flex_none().pt(px(8.0)).flex().flex_col().gap(px(8.0)).child(div().pl(px(4.0)).text_size(text::BODY).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Tus agentes"))).child(rows) } else { rows });
    let nothing = empty.then(|| div().w_full().py(px(30.0)).px(px(18.0)).flex().flex_col().items_center().gap(px(7.0)).text_center()
        .child(crate::scenery::Illustration::Agents.on_silk(board.is_some() || crate::scenery::cloth::low(window), l.ink))
        .child(div().text_size(text::BODY).line_height(px(16.0)).font_weight(FontWeight::BOLD).child(t!("Crea tu primer agente")))
        .child(div().max_w(px(310.0)).text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft).child(t!("Elige su modelo, su esfuerzo y su carpeta. Después llámalo en el chat con @ y su nombre."))));
    let (fill, rest, color) = bits::filled(window, cx);
    let new = tap("agent-new", move |p, _, _| div().h(px(24.0)).px(px(11.0)).flex().items_center().gap(px(7.0)).rounded(corner::SMALL).bg(fill.opacity(if rest < 1.0 { rest + 0.05 * p.light } else { 1.0 - 0.14 * p.light }))
        .text_size(text::BODY).line_height(px(16.0)).text_color(color).child(glyph("plus", 14.0, color)).child(t!("Nuevo agente"))).h(px(24.0))
        .on_click(cx.listener(|room, _, window, cx| super::edit(room, Profile::default(), window, cx)));
    let busy = room.live();
    let groups = super::bands::list(room, window, cx);
    // With one agent there is no group to make.
    let group = room.desk.read(|s| s.crew.members.len() >= bruh_core::crew::bands::LEAST).then(|| bits::button("band-new", t!("Nuevo grupo"), l.ink, cx).on_click(cx.listener(|room, _, window, cx| super::bands::create(room, window, cx))));
    div().flex_1().min_h_0().flex().flex_col().gap(px(10.0))
        .child(tabs)
        .child(bits::faded("agents-list-scroll", div().id("agents-list").flex().flex_col().gap(px(8.0)).children(board).children(nothing).children(rows).children(groups), window, cx))
        .child(div().flex_none().flex().items_center().gap(px(8.0))
            .child(speech::tip::tip("tip agent-new", t!("Nuevo agente")).child(new)).children(group)
            .child(div().flex_1())
            .when(busy, |d| d.child(speech::tip::tip("tip agent-halt", t!("Parar solo a Bruh"))
                .child(bits::button("agent-halt", t!("Detener a Bruh"), l.ink, cx).on_click(cx.listener(|room, _, _, cx| { room.stop(cx); room.body.chimes.play(bruh_system::chime::Chime::Stop); }))))))
        .into_any_element()
}

fn card(room: &mut Room, c: Card, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let p = &c.profile;
    let tone = super::avatar::guise(p);
    let id = p.id.clone();
    let head = div().relative().flex_none().child(super::avatar::lively(room, tone, c.mood, 38.0, Some(p.client), window, cx)).children(super::badge::over(&format!("card-{id}"), c.count, window, cx));
    let model = super::model_name(p.client, &p.model);
    let details = super::summary(p);
    let name = p.name.clone();
    let fresh = c.task.is_empty();
    let (fill, on_fill) = (l.ink, l.paper);
    let status = match (&c.run, c.last) {
        (Some((since, doing)), _) => Some(div().flex_none().flex().flex_col().items_end().gap(px(2.0))
            .child(div().flex().items_center().gap(px(5.0)).text_color(l.faint).child(Spinner::new(super::avatar::ink(tone, cx)).sized(12.5, 1.6).track(l.ink.opacity(0.13))).child(bits::elapsed(*since)))
            .child(div().font_weight(FontWeight::MEDIUM).child(shimmer(bruh_lang::tr(*doing))))
            .when(c.waiting > 0, |d| d.child(tf!("+{} en espera", c.waiting)))),
        // What needs you is the one thing here that looks like a button; the whole row opens it.
        (None, Some(true)) => Some(div().flex_none().h(px(26.0)).px(px(12.0)).flex().items_center().rounded_full().bg(fill).child(div().text_size(text::NOTE).font_weight(FontWeight::MEDIUM).text_color(on_fill).child(t!("Revisar")))),
        (None, Some(false)) => Some(div().flex_none().flex().items_center().gap(px(6.0))
            .child(glyph("check", 12.0, l.soft)).child(if bruh_lang::now() == bruh_lang::Lang::Es { "Listo" } else { t!("Terminado") })),
        (None, None) => None,
    };
    let working = c.run.is_some();
    let open = id.clone();
    let face_id = SharedString::from(format!("agent-card-{id}"));
    let cut = window.use_keyed_state(SharedString::from(format!("agent-cut-{id}")), cx, |_, _| false);
    let whole = !*cut.read(cx);
    let words = if fresh { t!("Sin tareas todavía").to_owned() } else { c.task.split_whitespace().collect::<Vec<_>>().join(" ") };
    let measured = words.clone();
    let inner = tap(face_id, move |press, _, _| div().size_full().px(px(10.0 * press.scale)).py(px(9.0 * press.scale)).flex().items_center().gap(px(11.0)).rounded(corner::TILE).bg(l.ink.opacity(0.05 * press.light))
        .child(head)
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
            .child(div().flex().items_baseline().gap(px(7.0)).line_height(px(16.0))
                .child(div().flex_none().max_w(relative(0.6)).truncate().text_size(text::BODY).font_weight(FontWeight::SEMIBOLD).child(name))
                .child(div().min_w_0().truncate().text_size(text::NOTE).text_color(l.soft).child(model)))
            .child(div().relative().text_size(text::NOTE).line_height(px(16.0)).text_color(if fresh { l.faint } else { l.ink })
                .child(div().truncate().child(words))
                // Whether it fits is only known here: the label says it whole when it does not.
                .child(canvas(move |b, window, cx| {
                    let run = window.text_style().to_run(measured.len());
                    let over = window.text_system().shape_line(measured.into(), text::NOTE, &[run], None).width > b.size.width + px(0.5);
                    if *cut.read(cx) != over { cut.update(cx, |cut, cx| { *cut = over; cx.notify(); }); }
                }, |_, _, _, _| {}).absolute().inset_0())))
        .children(status.map(|s| s.text_size(text::SMALL).line_height(px(14.0)).text_color(l.soft))))
        .w_full().flex_none().focusable().tab_stop(true).focus_visible(move |s| s.bg(l.ink.opacity(0.09))).rounded(corner::TILE)
        .on_click(cx.listener(move |room, _, window, cx| go(room, At::Chat(open.clone()), window, cx)));
    // What the row no longer says is under the pointer: the effort, the folder and what it may do, and the task when it is cut.
    let says = if whole { details } else { format!("{}\n{details}", c.task.chars().take(160).collect::<String>()) };
    let profile = c.profile.clone();
    let me = cx.weak_entity();
    // Where there is room, the card of the agent says all of this and more, and two would be one too many.
    let carded = super::hovercard::fits(window);
    let row = div().flex_none().on_mouse_down(MouseButton::Right, move |e, window, cx| {
        let (edit, halt, again) = (me.clone(), me.clone(), profile.clone());
        let mut all = vec![Entry::row(t!("Editar"), move |window, cx| { let _ = edit.update(cx, |room, cx| super::edit(room, again.clone(), window, cx)); }).sf("pencil", "pencil")];
        if working { let id = id.clone(); all.push(Entry::row(t!("Detener"), move |_, cx| { let _ = halt.update(cx, |room, cx| { super::halt_all(room, &id); cx.notify(); }); }).sf("stop.circle", "circle-stop")); }
        menu::open(all, Bounds::new(e.position, size(px(1.0), px(1.0))), true, window, cx);
    }).child(speech::tip::tip(SharedString::from(format!("tip card {}", c.profile.id)), says).quiet(carded).child(inner));
    super::hovercard::wrap(room, &c.profile.id, row, window, cx)
}
