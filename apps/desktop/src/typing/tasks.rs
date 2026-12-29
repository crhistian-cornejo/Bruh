//! The list of steps of the task, fixed to the top of the field (`Chat/TaskPanel.swift`). Folded it is one line: what it does now
//! and how far it is.
use crate::speech::tip::Named as _;
use super::pill;
use crate::{feel::{Moving, ease_out, smooth, tap}, look::Look, room::Room, scenery::loops, speech::chevron, symbols::icon};
use bruh_core::todo::{self, Stage, Todo};
use gpui::{prelude::*, *};

const ACCENT: u32 = 0x007AFF;
/// What the user last chose: open or folded.
const OPEN: &str = "tasksOpen";

/// Where it goes: behind the tab of the project, or straight behind the field (`TaskPanel.Dock`).
#[derive(Clone, Copy)]
struct Dock { inset: f32, step: f32, under: f32, radius: f32, below: f32 }
fn place(over_project: bool) -> Dock {
    if over_project { Dock { inset: pill::INSET + 8.0, step: 8.0, under: 18.0, radius: 14.0, below: pill::RADIUS } }
    else { Dock { inset: pill::INSET, step: pill::INSET, under: pill::UNDER, radius: pill::RADIUS, below: pill::COMPOSER } }
}

/// Words that change roll up: the new ones come from below as the old leave upwards.
#[derive(Default)]
struct Roll { now: String, before: String, t: Moving }
impl Roll {
    fn set(&mut self, words: &str, still: bool) {
        if self.now == words { return; }
        self.before = std::mem::replace(&mut self.now, words.into());
        self.t = Moving::new(if self.before.is_empty() || still { 1.0 } else { 0.0 });
        self.t.to(1.0, smooth(0.2));
    }
    fn face(&self) -> Div {
        let t = self.t.value().clamp(0.0, 1.0);
        div().relative().overflow_hidden()
            .child(div().relative().top(px(7.0 * (1.0 - t))).opacity(t).truncate().child(self.now.clone()))
            .when(t < 1.0, |d| d.child(div().absolute().left_0().right_0().top(px(-7.0 * t)).opacity(1.0 - t).truncate().child(self.before.clone())))
    }
}

#[derive(Default)]
struct Kept { list: Vec<Todo>, shown: Moving, open: Moving, share: Moving, tall: Moving, rows: f32, hot: bool, lit: Moving, words: Roll, percent: Roll }

fn green(l: &Look) -> Hsla { rgb(if l.paper.l < 0.5 { 0x30D158 } else { 0x34C759 }).into() }
/// How wide a mark is, and the line that joins them.
const MARK: f32 = 18.0;
const RAIL: f32 = 1.5;
/// Done, at work, broken or waiting (`TodoMark`). One that waits says its number, when it is given.
fn mark(key: impl Into<ElementId>, state: Stage, number: Option<usize>, l: &Look) -> Div {
    let green = green(l);
    div().size(px(MARK)).flex_none().flex().items_center().justify_center().map(|d| match (state, number) {
        (Stage::Done, _) => d.child(icon("circle-check").size(px(MARK)).text_color(green.opacity(0.88))),
        (Stage::Doing, _) => d.child(loops::spinner(key, rgb(ACCENT).into())),
        (Stage::Broken, _) => d.child(div().size(px(MARK - 2.0)).rounded_full().bg(l.bad.opacity(0.16)).flex().items_center().justify_center().text_size(px(11.0)).line_height(px(13.0)).font_weight(FontWeight::BOLD).text_color(l.bad).child("!")),
        (Stage::Waiting, Some(n)) => d.child(div().size(px(MARK - 2.0)).rounded_full().border_1().border_color(l.ink.opacity(0.18)).flex().items_center().justify_center().text_size(px(if n > 9 { 8.5 } else { 10.0 })).line_height(px(12.0)).text_color(l.soft).child(n.to_string())),
        (Stage::Waiting, None) => d.child(icon("circle-dot-dashed").size(px(MARK - 2.0)).text_color(l.soft)),
    })
}
/// «1,3 s», «42 s» or «2 min 5 s».
fn spent(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 60 { return if s % 60 == 0 { format!("{} min", s / 60) } else { format!("{} min {} s", s / 60, s % 60) }; }
    if s >= 10 { return format!("{s} s"); }
    let short = format!("{:.1} s", ms.max(100) as f64 / 1000.0);
    if bruh_lang::now() == bruh_lang::Lang::Es { short.replace('.', ",") } else { short }
}

/// Over the field of the conversation in sight, while it has a list and a moment after.
pub fn view(room: &mut Room, over_project: bool, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let chat = room.chat.clone()?;
    let todos = room.desk.read(|s| s.todos.get(&chat).cloned().unwrap_or_default());
    let open = room.body.prefs.on(OPEN, false);
    let kept = window.use_keyed_state(ElementId::Name(format!("tasks {chat}").into()), cx, |_, _| {
        let at = |on: bool| Moving::new(if on { 1.0 } else { 0.0 });
        Kept { shown: at(!todos.is_empty()), open: at(open), share: Moving::new(todo::share(&todos) as f32), ..Kept::default() }
    });
    let still = cx.reduce_motion();
    let max = if room.parts.stage.roomy() { 260.0 } else { 170.0 };
    let l = Look::of(cx);
    let (moving, out) = kept.update(cx, |k, _| {
        if !todos.is_empty() { k.list = todos.clone(); }
        let share = todo::share(&k.list) as f32;
        let tall = k.rows.min(max);
        let goals = [(&mut k.shown, if todos.is_empty() { 0.0 } else { 1.0 }), (&mut k.open, if open { 1.0 } else { 0.0 }), (&mut k.share, share)];
        for (m, goal) in goals { if still { m.jump(goal) } else { m.to(goal, smooth(0.2)) } }
        // The first measure is where it starts, not somewhere to go.
        if still || k.tall.goal() == 0.0 { k.tall.jump(tall) } else { k.tall.to(tall, smooth(0.2)) }
        if still { k.lit.jump(if k.hot { 1.0 } else { 0.0 }) } else { k.lit.ease(if k.hot { 1.0 } else { 0.0 }, 0.13, ease_out) }
        let done = share >= 1.0;
        let broken = k.list.iter().position(|t| t.state == Stage::Broken);
        let words = if let Some(at) = broken { tf!("Se detuvo en el paso {n}", n = at + 1) } else if open && !done { t!("Tareas").to_owned() } else { todo::current(&k.list).map_or(t!("Todo hecho"), |t| t.text.as_str()).to_owned() };
        k.words.set(&words, still);
        k.percent.set(&format!("{} %", (share * 100.0).round() as i32), still);
        let moving = [k.shown, k.open, k.share, k.tall, k.lit, k.words.t, k.percent.t].iter().any(Moving::moving);
        (moving, todos.is_empty() && k.shown.value() <= 0.001)
    });
    if moving { window.request_animation_frame(); }
    if out { return None; }
    let k = kept.read(cx);
    let (shown, folded, share, lit) = (k.shown.value().clamp(0.0, 1.0), k.open.value().clamp(0.0, 1.0), k.share.value().clamp(0.0, 1.0), k.lit.value());
    let tall = k.tall.value() * folded;
    let dock = place(over_project);
    let behind = if over_project { pill::Card { radius: dock.below, at: None } } else { pill::Card::field(room) };
    let done = todo::share(&k.list) >= 1.0;
    let green = green(&l);
    let broken = k.list.iter().any(|t| t.state == Stage::Broken);
    let fill: Hsla = if broken { l.bad } else if done { green } else { rgb(ACCENT).into() };
    let lead = match todo::current(&k.list) {
        Some(now) if !open || broken => mark("tasks-lead", now.state, None, &l),
        _ if done => mark("tasks-lead", Stage::Done, None, &l),
        _ if open => div().size(px(16.0)).flex_none().flex().items_center().justify_center().child(icon("list-checks").size(px(16.0)).text_color(l.soft)),
        _ => mark("tasks-lead", Stage::Doing, None, &l),
    };
    let (words, percent) = (k.words.face().flex_1().min_w_0(), k.percent.face().flex_none());
    let count = k.list.iter().filter(|t| t.state == Stage::Done).count();
    let tip = if open { tf!("Plegar la lista · {count} de {} hechas", k.list.len(), count = count) } else { tf!("Desplegar la lista · {count} de {} hechas", k.list.len(), count = count) };
    let said = tf!("Tareas, {} por ciento", (todo::share(&k.list) * 100.0).round() as i32);
    let line = div().w_full().h(px(32.0)).relative().flex().items_center().gap(px(8.0)).px(px(11.0))
        .text_size(px(12.5)).line_height(px(15.0)).font_weight(FontWeight::MEDIUM).text_color(l.ink)
        .when(open && lit > 0.0, |d| d.child(pill::cap(dock.radius, l.ink.opacity(0.045 * lit))))
        .child(lead).child(words)
        .child(div().flex_none().flex().items_center().gap(px(4.0)).text_size(px(11.5)).line_height(px(14.0))
            .child(icon("circle-check").size(px(14.0)).text_color(if done { green } else { l.faint }))
            .child(percent.text_color(l.soft).font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))))
        .child(chevron("tasks-chevron", open, 8.5, l.soft, -180.0, 0.0))
        // How far it is, along the seam where it meets the rest: edge to edge when open, a short line under the words when folded.
        .child(div().absolute().bottom_0().h(px(1.5)).map(|d| if open {
            d.left_0().right_0().child(div().h_full().w(relative(share)).bg(fill.opacity(0.75)))
        } else {
            d.left(px(11.0)).right(px(11.0)).when(share > 0.0, |d| d.child(div().h_full().min_w(px(3.0)).w(relative(share)).rounded_full().bg(fill.opacity(0.75))))
        }));
    let toggle = kept.clone();
    let head = div().id("tasks-head").w_full().on_hover(move |on, _, cx| toggle.update(cx, |k, cx| { k.hot = *on; cx.notify(); }))
        .child(tap("tasks-line", move |_, _, _| line).w_full().h(px(32.0)).says(tip, "").aria_label(SharedString::from(said))
            .on_click(cx.listener(move |room, _, _, cx| { room.body.prefs.set(OPEN, !open); cx.notify(); })));
    let last = k.list.len().saturating_sub(1);
    let steps: Vec<Div> = k.list.iter().enumerate().map(|(n, item)| {
        let now = matches!(item.state, Stage::Doing | Stage::Broken);
        // The line goes from each mark to the next, and is green as far as the work has come.
        let rail = (n < last).then(|| div().flex_1().min_h(px(5.0)).w(px(RAIL)).my(px(2.0)).rounded_full().bg(if item.state == Stage::Done { green.opacity(0.55) } else { l.ink.opacity(0.13) }));
        let time = match item.state {
            Stage::Done if item.took > 0 => Some(div().child(spent(item.took)).into_any_element()),
            // Only while it is seen: folded, nothing has to be drawn each second.
            Stage::Doing if item.began > 0 && open => Some(crate::crew::bits::elapsed(item.began as f64 / 1000.0).into_any_element()),
            _ => None,
        };
        let go = (item.state == Stage::Broken).then(|| { let chat = chat.clone(); div().pt(px(7.0)).flex().child(tap("tasks-go", move |p, _, _| div().h(px(26.0)).px(px(10.0)).flex().items_center().gap(px(6.0)).rounded_full().bg(l.ink.opacity(0.08 + 0.05 * p.light)).text_size(px(12.0)).line_height(px(15.0)).font_weight(FontWeight::MEDIUM).text_color(l.ink)
            .child(icon("rotate-cw").size(px(13.0)).text_color(l.ink)).child(t!("Seguir desde aquí"))).h(px(26.0)).aria_label(t!("Seguir desde aquí"))
            .on_click(cx.listener(move |room, _, _, cx| { room.desk.go_on(&chat); cx.notify(); }))) });
        div().w_full().flex().gap(px(9.0))
            .child(div().flex_none().w(px(MARK)).flex().flex_col().items_center().child(mark(("tasks-row", item.id), item.state, Some(n + 1), &l)).children(rail))
            .child(div().flex_1().min_w_0().pt(px(1.5)).when(n < last, |d| d.pb(px(10.0))).text_size(px(12.5)).line_height(px(15.0)).text_color(if now { l.ink } else { l.soft }).when(now, |d| d.font_weight(FontWeight::MEDIUM)).child(item.text.clone()).children(go))
            .children(time.map(|t| div().flex_none().pt(px(1.5)).text_size(px(11.5)).line_height(px(15.0)).text_color(l.faint).font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))).child(t)))
    }).collect();
    let rows = div().w_full().flex().flex_col().px(px(11.0)).pt(px(6.0)).pb(px(10.0)).children(steps);
    let measure = kept.clone();
    // It opens like a drawer: the rows do not move, what changes is how much of them is seen.
    let drawer = div().w_full().flex_none().h(px(tall)).overflow_hidden().opacity(folded).child(
        div().id("tasks-rows").w_full().flex_none().max_h(px(max)).overflow_y_scroll().child(
            div().w_full().flex_none().on_children_prepainted(move |all, _, cx| if let Some(b) = all.first() {
                let high = f32::from(b.size.height);
                measure.update(cx, |k, cx| if (k.rows - high).abs() > 0.5 { k.rows = high; cx.notify(); });
            }).child(rows)));
    // With a landscape the ground is its plate; the ink goes over it.
    let tint = l.ink.opacity(if open { 0.035 } else { 0.035 + 0.030 * lit });
    Some(div().mx(px(dock.inset)).mb(px(-dock.under)).relative().top(px(6.0 * (1.0 - shown))).opacity(shown)
        .child(pill::dock(dock.radius, behind, dock.step, dock.under, vec![crate::scenery::field(0.0, cx), tint], None, l.ink.opacity(0.10)))
        .child(div().relative().w_full().flex().flex_col().pb(px(dock.under)).child(head).child(drawer))
        .into_any_element())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_time_is_said_short() {
        assert_eq!([40, 1_340, 9_960, 42_900, 60_000, 125_000].map(super::spent).map(|s| s.replace(',', ".")), ["0.1 s", "1.3 s", "10.0 s", "42 s", "1 min", "2 min 5 s"]);
    }
    #[test]
    fn it_docks_behind_the_project_or_the_field() {
        let (over, plain) = (super::place(true), super::place(false));
        assert_eq!((over.inset, over.step, over.under, over.radius, over.below), (16.0, 8.0, 18.0, 14.0, 16.0));
        assert_eq!((plain.inset, plain.step, plain.under, plain.radius, plain.below), (8.0, 8.0, 24.0, 16.0, 22.0));
    }
}
