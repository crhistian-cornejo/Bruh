//! The list of steps of the task, over the field. It is a small pill that says what it does now; a
//! click opens it into a card, with each task, what was done for it and how long it took.
mod face;

use crate::speech::{brand, matrix::{self, Shape}, swap::swap, tip::Named as _, webs};
use super::pill;
use crate::{feel::{Moving, mix, smooth, tap}, look::{Look, corner, glyph}, room::Room, symbols::icon};
use bruh_core::todo::{self, Stage, Todo};
use face::{Art, Face};
use gpui::{prelude::*, *};

/// What the user last chose: open or folded.
const OPEN: &str = "tasksOpen";
/// How high the pill is, the air inside it and what parts it from the field.
const PILL: f32 = 36.0;
const AIR: f32 = 5.0;
const APART: f32 = 8.0;
/// The room of the sign of a task, and its mark over it.
const SIGN: f32 = 18.0;
const MARK: f32 = 11.0;

#[derive(Default)]
struct Kept { list: Vec<Todo>, faces: Vec<Face>, shown: Moving, open: Moving, tall: Moving, /** How wide the pill is and how high the card, as they were drawn. */ wide: f32, high: f32, scroll: ScrollHandle, at: Option<usize> }

fn green(l: &Look) -> Hsla { rgb(if l.paper.l < 0.5 { 0x2FA866 } else { 0x2E9E63 }).into() }
/// What a task is about, in its place.
fn sign(art: &Art, side: f32, tone: Hsla, cx: &App) -> AnyElement {
    match art {
        Art::Site(url) => webs::tile(url, side - 1.0).into_any_element(),
        Art::File(name) => brand::badge(name, side - 1.0, cx),
        Art::Icon(name) => glyph(name, side, tone).into_any_element(),
    }
}
/// Done, at work or broken, on the corner of its sign.
fn mark(state: Stage, l: &Look) -> Option<Div> {
    let round = |ground: Hsla| div().size(px(MARK)).rounded_full().bg(ground).flex().items_center().justify_center();
    let face = match state {
        Stage::Waiting => return None,
        Stage::Done => round(green(l)).child(icon("check").size(px(8.0)).text_color(white())),
        Stage::Doing => div().size(px(MARK)).child(bruh_ui::components::Spinner::new(l.ink).sized(MARK, 1.6)),
        Stage::Broken => round(l.bad).text_size(px(8.5)).line_height(px(MARK)).font_weight(FontWeight::BOLD).text_color(white()).child("!"),
    };
    Some(div().absolute().right(px(-5.0)).bottom(px(-3.0)).child(face))
}
/// «1,3 s», «42 s» or «2 min 5 s».
fn spent(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 60 { return if s % 60 == 0 { format!("{} min", s / 60) } else { format!("{} min {} s", s / 60, s % 60) }; }
    if s >= 10 { return format!("{s} s"); }
    let short = format!("{:.1} s", ms.max(100) as f64 / 1000.0);
    if bruh_lang::now() == bruh_lang::Lang::Es { short.replace('.', ",") } else { short }
}

fn clock(l: &Look) -> Div { div().flex_none().text_color(l.soft).font_weight(FontWeight::NORMAL).font_features(crate::cards::tabular()) }

/// Of the conversation in sight, while it has a list and a moment after.
pub fn view(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let chat = room.chat.clone()?;
    let open = room.body.prefs.on(OPEN, false);
    // The steps of the turn at work, or of the answer it became.
    let (todos, faces, title, since, shape) = room.desk.read(|s| {
        let list = s.todos.get(&chat).cloned().unwrap_or_default();
        if list.is_empty() { return (list, vec![], String::new(), None, Shape::Thinking); }
        let (live, talk) = (s.live.get(&chat), s.chat(&chat));
        let steps = live.map(|l| &l.steps[..]).or_else(|| talk.and_then(|c| c.items.iter().rev().find(|i| !i.mine)).map(|i| &i.steps[..])).unwrap_or_default();
        let faces = face::all(&list, steps);
        (list, faces, talk.map(|c| c.title.clone()).unwrap_or_default(), live.map(|l| l.started), Shape::from_chat(s, &chat))
    });
    let kept = window.use_keyed_state(ElementId::Name(format!("tasks {chat}").into()), cx, |_, _| {
        let at = |on: bool| Moving::new(if on { 1.0 } else { 0.0 });
        Kept { shown: at(!todos.is_empty()), open: at(open), ..Kept::default() }
    });
    let still = cx.reduce_motion();
    let (moving, out) = kept.update(cx, |k, _| {
        if !todos.is_empty() { (k.list, k.faces) = (todos.clone(), faces); }
        for (m, goal) in [(&mut k.shown, if todos.is_empty() { 0.0 } else { 1.0 }), (&mut k.open, if open { 1.0 } else { 0.0 })] { if still { m.jump(goal) } else { m.to(goal, smooth(0.28)) } }
        // The first measure is where it starts, not somewhere to go.
        if still || k.tall.goal() == 0.0 { k.tall.jump(k.high) } else { k.tall.to(k.high, smooth(0.2)) }
        ([k.shown, k.open, k.tall].iter().any(Moving::moving), todos.is_empty() && k.shown.value() <= 0.001)
    });
    if moving { window.request_animation_frame(); }
    // The one at work is in sight when it opens and as the work goes on; meanwhile the list is of who reads it.
    let now = open.then(|| todos.iter().position(|t| matches!(t.state, Stage::Doing | Stage::Broken))).flatten();
    kept.update(cx, |k, _| if k.at != now { k.at = now; if let Some(at) = now { k.scroll.scroll_to_item(at + usize::from(at + 1 < k.list.len())); } });
    if out { return None; }
    let l = Look::of(cx);
    let k = kept.read(cx);
    let (shown, t) = (k.shown.value().clamp(0.0, 1.0), k.open.value().clamp(0.0, 1.0));
    // The field as it is drawn, with its border.
    let full = f32::from(room.parts.typing.composer_at.get().size.width) + 2.0;
    let (wide, high) = (mix(k.wide.min(full), full, t), mix(PILL, k.tall.value().max(PILL), t));
    let (many, count) = (k.list.len(), k.list.iter().filter(|t| t.state == Stage::Done).count());
    let (done, broken) = (count == many, k.list.iter().position(|t| t.state == Stage::Broken));
    let current = k.list.iter().position(|t| matches!(t.state, Stage::Doing | Stage::Broken)).or_else(|| k.list.iter().position(|t| t.state == Stage::Waiting));
    let all: u64 = k.list.iter().map(|t| t.took).sum();
    let stopped = broken.map(|at| tf!("Se detuvo en el paso {n}", n = at + 1));
    let said = SharedString::from(tf!("Tareas, {} por ciento", (todo::share(&k.list) * 100.0).round() as i32));
    let tip = if open { tf!("Plegar la lista · {count} de {} hechas", many, count = count) } else { tf!("Desplegar la lista · {count} de {} hechas", many, count = count) };
    // What it is doing, on its own ground: the same matrix as in the conversation, until there is nothing else to do.
    let works = !done && broken.is_none() && since.is_some();
    let tile = |id: &str, side: f32, round: Pixels| div().flex_none().size(px(side)).rounded(round).bg(l.ink.opacity(0.055)).flex().items_center().justify_center().child(
        if works { matrix::dots(SharedString::from(format!("{id} {chat}")), l.ink, shape).scaled(side / 26.0).into_any_element() }
        else { glyph(if broken.is_some() { "circle-alert" } else if done { "circle-check" } else { "list-checks" }, side * 0.6, if broken.is_some() { l.bad } else { l.soft }).into_any_element() });
    // Never half of its height: that is a capsule, which does not follow the corners the user chose.
    let radius = crate::dressing::field(pill::COMPOSER.min(high / 2.0 - 1.0));

    // The pill: what it does now and since when.
    let small = (t < 0.999).then(|| {
        let (words, art) = match current { Some(at) => (stopped.clone().unwrap_or_else(|| k.list[at].text.clone()), k.faces.get(at).map(|f| sign(&f.art, 16.0, l.soft, cx))), None => (t!("Todo hecho").to_owned(), None) };
        let time = match current.map(|at| &k.list[at]) {
            Some(now) if now.state == Stage::Doing && now.began > 0 => Some(crate::crew::bits::elapsed(now.began as f64 / 1000.0).into_any_element()),
            None if all > 0 => Some(div().child(spent(all)).into_any_element()),
            _ => None,
        };
        let line = div().h(px(PILL - 2.0)).max_w(px(full - 2.0)).pl(px(AIR - 1.0)).pr(px(13.0)).flex().items_center().gap(px(8.0)).text_size(px(13.0)).line_height(px(18.0)).font_weight(FontWeight::MEDIUM).text_color(l.ink)
            .child(tile("tasks-small", PILL - 2.0 * AIR, px((radius - AIR).clamp(4.0, PILL / 2.0 - AIR - 1.0)))).children(art)
            .child(swap(format!("tasks-now {chat}"), words.clone(), vec![(words, None)]).sized(13.0, FontWeight::MEDIUM).shining(works).gives().comes(true))
            .children(time.map(|t| clock(&l).child(t)));
        let measure = kept.clone();
        div().flex_none().on_children_prepainted(move |all, _, cx| if let Some(b) = all.first() {
            let wide = f32::from(b.size.width) + 2.0;
            measure.update(cx, |k, cx| if (k.wide - wide).abs() > 0.5 { k.wide = wide; cx.notify(); });
        }).child(tap("tasks-line", move |p, _, _| div().rounded(px(radius - 1.0)).bg(l.ink.opacity(0.04 * p.light)).child(line)).says(tip.clone(), "").aria_label(said.clone())
            .on_click(cx.listener(move |room, _, _, cx| { room.body.prefs.set(OPEN, true); cx.notify(); })))
    });

    // The card it opens into.
    let card = (t > 0.001).then(|| {
        let at = current.map_or(many, |c| c + 1);
        let under = stopped.clone().unwrap_or_else(|| if done { t!("Todo hecho").to_owned() } else { tf!("Paso {n} de {}", many, n = at) });
        let time = match since { Some(from) if !done => Some(crate::crew::bits::elapsed(from).into_any_element()), _ if all > 0 => Some(div().child(spent(all)).into_any_element()), _ => None };
        let head = div().w_full().flex().items_center().gap(px(10.0)).p(px(4.0))
            .child(tile("tasks-large", 36.0, corner::TILE.into()))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
                .child(div().truncate().text_size(px(13.5)).line_height(px(18.0)).font_weight(FontWeight::MEDIUM).text_color(l.ink).child(if title.is_empty() { t!("Tareas").to_owned() } else { title }))
                .child(div().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(under)))
            .children(time.map(|t| clock(&l).self_start().pt(px(1.0)).pr(px(9.0)).text_size(px(12.5)).line_height(px(17.0)).child(t)));
        let head = tap("tasks-head", move |p, _, _| div().w_full().rounded(corner::TILE).bg(l.ink.opacity(0.04 * p.light)).child(head)).w_full().says(tip, "").aria_label(said)
            .on_click(cx.listener(move |room, _, _, cx| { room.body.prefs.set(OPEN, false); cx.notify(); }));
        let rows: Vec<Div> = k.list.iter().zip(&k.faces).enumerate().map(|(n, (item, face))| {
            let (waits, last) = (item.state == Stage::Waiting, n + 1 == many);
            let high = if face.under.is_empty() { 20.0 } else { 34.0 };
            let time = match item.state {
                Stage::Done if item.took > 0 => Some(div().child(spent(item.took)).into_any_element()),
                Stage::Doing if item.began > 0 => Some(crate::crew::bits::elapsed(item.began as f64 / 1000.0).into_any_element()),
                _ => None,
            };
            let go = (item.state == Stage::Broken).then(|| { let chat = chat.clone(); div().pt(px(7.0)).flex().child(bruh_ui::components::Button::new("tasks-go", t!("Seguir desde aquí")).frame(bruh_ui::components::Frame::ROW).tone(bruh_ui::components::Tone::Soft).icon("rotate-cw")
                .on_click(cx.listener(move |room, _, _, cx| { room.desk.go_on(&chat); cx.notify(); }))) });
            div().w_full().flex_none().flex().gap(px(19.0))
                .child(div().flex_none().w(px(SIGN)).flex().flex_col().items_center()
                    .child(div().h(px(high)).flex().items_center().child(div().relative().size(px(SIGN)).flex().items_center().justify_center()
                        .child(div().when(waits, |d| d.opacity(0.55)).child(sign(&face.art, SIGN, l.soft, cx))).children(mark(item.state, &l))))
                    .children((!last).then(|| div().flex_1().min_h(px(8.0)).w(px(1.5)).my(px(3.0)).rounded_full().bg(l.ink.opacity(0.13)))))
                .child(div().flex_1().min_w_0().when(!last, |d| d.pb(px(13.0))).child(div().min_h(px(high)).flex().flex_col().justify_center()
                    .child(div().text_size(px(13.0)).line_height(px(18.0)).font_weight(FontWeight::MEDIUM).text_color(if waits { l.soft } else { l.ink }).child(item.text.clone()))
                    .when(!face.under.is_empty(), |d| d.child(div().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(face.under.clone()))))
                    .children(go))
                .children(time.map(|t| clock(&l).h(px(high)).flex().items_center().text_size(px(12.0)).line_height(px(16.0)).child(t)))
        }).collect();
        let most = if room.parts.stage.roomy() { 300.0 } else { 180.0 };
        let list = div().w_full().rounded(corner::TILE).bg(l.ink.opacity(0.035)).child(div().id("tasks-rows").w_full().max_h(px(most)).overflow_y_scroll().track_scroll(&k.scroll).px(px(13.0)).py(px(11.0)).flex().flex_col().children(rows));
        let measure = kept.clone();
        div().absolute().top_0().left(px((wide - full) / 2.0)).w(px(full - 2.0)).opacity(((t - 0.3) / 0.6).clamp(0.0, 1.0)).on_children_prepainted(move |all, _, cx| if let Some(b) = all.first() {
            let high = f32::from(b.size.height) + 2.0;
            measure.update(cx, |k, cx| if (k.high - high).abs() > 0.5 { k.high = high; cx.notify(); });
        }).child(div().w_full().p(px(8.0)).flex().flex_col().gap(px(8.0)).child(head).child(list))
    });
    // One box all the way: the pill grows into the card, and back.
    let small = small.map(|s| div().w_full().flex().justify_center().opacity((1.0 - t * 2.5).max(0.0)).child(s));
    let from = (1.0 - shown) * 6.0;
    // The ground of the field, over enough paper for a landscape not to be read between the lines.
    let ground = Hsla { a: 1.0, ..l.paper }.blend(crate::scenery::field(0.06, cx)).opacity(0.84);
    let body = div().relative().flex_none().overflow_hidden().rounded(px(radius)).bg(ground).border_1().border_color(l.ink.opacity(0.10)).h(px(high)).max_w_full()
        .when(t > 0.001, |d| d.w(px(wide))).children(small).children(card);
    Some(div().w_full().flex().justify_center().pb(px(APART)).relative().top(px(from)).opacity(shown).child(body).into_any_element())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_time_is_said_short() {
        assert_eq!([40, 1_340, 9_960, 42_900, 60_000, 125_000].map(super::spent).map(|s| s.replace(',', ".")), ["0.1 s", "1.3 s", "10.0 s", "42 s", "1 min", "2 min 5 s"]);
    }
}
