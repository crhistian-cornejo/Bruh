//! `ask`: questions answered by touching, one at a time. The last button sends the answer; what was half written in the chat stays.
use super::{Answer, blocks::Block, frame, shelf};
use crate::{feel::tap, look::*, quiz::{self, Act, Turn}};
use bruh_core::ui::{Ask, Field, FieldKind, Said, amount, snap};
use gpui::{prelude::*, *};
use gpui_component::{Sizable, input::{InputEvent, InputState}};
use std::{cell::Cell, rc::Rc, time::Instant};

pub struct State {
    data: Rc<Ask>,
    said: Vec<Said>,
    since: Option<Instant>,
    /// The words written by hand, or in place of an option, made the first time they are drawn.
    inputs: Vec<Option<Entity<InputState>>>,
    subs: Vec<Subscription>,
    /// Where each slider was drawn, and the one held.
    tracks: Vec<Rc<Cell<Bounds<Pixels>>>>,
    held: Option<usize>,
    turn: Option<Turn>,
    /// It is behind: what was answered to each question, or nothing if the conversation went on in other words.
    past: Option<Vec<(String, String)>>,
}
impl State {
    pub fn new(data: Ask) -> State {
        let count = data.fields.len();
        State { said: data.fields.iter().map(Field::start).collect(), data: Rc::new(data), since: None, inputs: (0..count).map(|_| None).collect(), subs: vec![], tracks: (0..count).map(|_| Default::default()).collect(), held: None, turn: None, past: None }
    }
    #[cfg(feature = "puppet")]
    pub fn puppet_touch(&mut self, field: usize, option: usize) { if let Some(t) = &mut self.turn { t.go(field); } if let Some(s) = self.said.get_mut(field) { touch(s, option); } }
    /// What was written instead of an option.
    fn other(&self, i: usize, cx: &App) -> String {
        if self.data.fields[i].kind == FieldKind::Text { return String::new(); }
        self.inputs[i].as_ref().map(|f| f.read(cx).value().trim().to_owned()).unwrap_or_default()
    }
    fn words(&self, cx: &App) -> String {
        let said: Vec<Said> = self.said.iter().enumerate().map(|(i, s)| match (self.other(i, cx), s) {
            (o, s) if o.is_empty() => s.clone(),
            (o, Said::Many(all)) => { let mut all = all.clone(); all.sort(); Said::Text(all.iter().filter_map(|k| self.data.fields[i].options.get(*k).cloned()).chain([o]).collect::<Vec<_>>().join(", ")) }
            (o, _) => Said::Text(o),
        }).collect();
        self.data.compose(&said)
    }
    fn blank(&self, i: usize, cx: &App) -> bool {
        self.other(i, cx).is_empty() && match &self.said[i] { Said::One(n) => n.is_none(), Said::Many(all) => all.is_empty(), Said::Text(t) => t.trim().is_empty(), Said::Range(_) => false }
    }
}
fn of(a: &mut Answer, at: usize) -> Option<&mut State> { match a.blocks.get_mut(at) { Some(Block::Ask(s)) => Some(s), _ => None } }

/// Touching an option chooses it; touching it again takes it back.
pub fn touch(said: &mut Said, option: usize) {
    match said {
        Said::One(now) => *now = (*now != Some(option)).then_some(option),
        Said::Many(all) => match all.iter().position(|&i| i == option) { Some(at) => { all.remove(at); } None => all.push(option) },
        _ => {}
    }
}
/// The value under the pointer on a slider.
fn under(x: f32, track: Bounds<Pixels>, f: &Field) -> f64 {
    let t = ((x - f32::from(track.origin.x) - 8.0) / (f32::from(track.size.width) - 16.0).max(1.0)).clamp(0.0, 1.0);
    snap(f.min + (f.max - f.min) * t as f64, f.min, f.max, f.step)
}
fn slide(at: usize, i: usize, x: f32, cx: &mut App, me: &Entity<Answer>) {
    me.update(cx, |a, cx| if let Some(s) = of(a, at) {
        let value = Said::Range(under(x, s.tracks[i].get(), &s.data.fields[i]));
        if s.said[i] != value { s.said[i] = value; cx.notify(); }
    });
}

/// Sends it to who asked in `card`. What was in the field, its files and what it quotes stay for the next message.
fn send(card: String, words: String, window: &mut Window, cx: &mut App) {
    let Some(room) = shelf(cx).room.clone() else { return };
    // Once nothing else holds the window.
    window.defer(cx, move |window, cx| { let _ = room.update(cx, |room, cx| {
        use {bruh_system::chime::Chime, crate::{crew::At, stage::Page}};
        if room.parts.stage.page == Page::Archived { return; }
        let agent = match &room.parts.crew.at { At::Chat(id) if room.parts.stage.page == Page::Agents => Some(id.clone()), _ => None };
        if let Some(id) = agent {
            let working = room.desk.read(|s| s.crew.live.contains_key(&id));
            let workspace = room.of(|c| c.project.clone()).unwrap_or_else(|| room.new.project.clone());
            room.body.chimes.play(if working { Chime::Queue } else { Chime::Send });
            room.desk.agent_say(&id, &words, vec![], workspace);
        } else if let Some(id) = room.chat.clone() {
            room.body.chimes.play(if room.live() { Chime::Queue } else { Chime::Send });
            let workspace = room.of(|c| c.copy.as_ref().map(|k| k.root.clone()).or_else(|| c.project.clone())).unwrap_or(room.new.project.clone());
            room.desk.answer_card(&id, &card, &words, workspace);
            room.to_end(cx);
            room.changed(window, cx);
        }
        room.fields.text.update(cx, |f, cx| if agent_free(room.parts.stage.page) { f.focus(window, cx) });
        cx.notify();
    }); });
}
fn agent_free(page: crate::stage::Page) -> bool { page == crate::stage::Page::Chat }

/// Whether the conversation already went on after this question, and with what words.
fn look_back(id: String, at: usize, window: &mut Window, cx: &mut Context<Answer>) {
    let (Some(room), me) = (shelf(cx).room.clone(), cx.weak_entity()) else { return };
    window.defer(cx, move |_, cx| {
        let Some(room) = room.upgrade() else { return };
        let next = room.read(cx).desk.read(|s| s.chats.iter().map(|c| &c.items).chain(s.crew.members.iter().flat_map(|m| std::iter::once(&m.items).chain(m.seats.iter().map(|t| &t.items)))).find_map(|items| {
            let here = items.iter().position(|i| i.id == id)?;
            Some(items[here + 1..].iter().find(|i| i.mine && !i.auto).map(|i| i.text.clone()))
        }).flatten());
        if let Some(words) = next { let _ = me.update(cx, |a, cx| if let Some(s) = of(a, at) { s.past = Some(s.data.heard(&words)); cx.notify(); }); }
    });
}

/// The button: the next question, or what was answered goes out.
pub(super) fn press(a: &mut Answer, at: usize, window: &mut Window, cx: &mut Context<Answer>) {
    let Some(s) = of(a, at) else { return };
    let Some(turn) = &mut s.turn else { return };
    if turn.page + 1 < s.data.fields.len() { turn.go(turn.page + 1); return cx.notify(); }
    let words = s.words(cx);
    if words.is_empty() || s.past.is_some() { return; }
    s.past = Some(s.data.heard(&words));
    cx.notify();
    send(a.id.clone(), words, window, cx);
}
/// Choosing takes the place of what was written, and one of a kind goes on to the next question by itself.
fn choose(a: &mut Answer, at: usize, i: usize, k: usize, window: &mut Window, cx: &mut Context<Answer>) {
    let Some(s) = of(a, at) else { return };
    touch(&mut s.said[i], k);
    let (one, chosen) = (matches!(s.said[i], Said::One(_)), matches!(s.said[i], Said::One(Some(_))));
    let field = s.inputs[i].clone().filter(|_| one);
    let last = i + 1 >= s.data.fields.len();
    cx.notify();
    if let Some(f) = field { f.update(cx, |f, cx| if !f.value().is_empty() { f.set_value("", window, cx) }); }
    if !chosen || last { return; }
    // A moment to see what was chosen.
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(180)).await;
        let _ = this.update(cx, |a, cx| if let Some(s) = of(a, at) && matches!(s.said[i], Said::One(Some(_))) && let Some(t) = &mut s.turn && t.page == i { t.go(i + 1); cx.notify(); });
    }).detach();
}
fn key(a: &mut Answer, at: usize, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Answer>) {
    let Some(s) = of(a, at) else { return };
    let Some(t) = &mut s.turn else { return };
    if !t.focus.is_focused(window) || e.keystroke.modifiers.modified() { return; }
    let (page, count) = (t.page, s.data.fields.len());
    let rows = s.data.fields[page].options.len();
    let Some(act) = quiz::act(&e.keystroke.key, t.cursor, rows) else { return };
    cx.stop_propagation();
    match act {
        Act::Pick(k) if rows > 0 => { t.cursor = Some(k); choose(a, at, page, k, window, cx) }
        Act::To(k) if rows > 0 => t.cursor = Some(k),
        Act::Back => t.go(page.saturating_sub(1)),
        Act::On => t.go((page + 1).min(count - 1)),
        Act::Other => if let Some(f) = s.inputs[page].clone() { f.update(cx, |f, cx| f.focus(window, cx)) },
        Act::Go => press(a, at, window, cx),
        Act::Leave => window.blur(cx),
        _ => {}
    }
    cx.notify();
}

pub fn card(at: usize, state: &mut State, id: &str, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    if state.turn.is_none() { state.turn = Some(Turn::new(cx)); look_back(id.into(), at, window, cx); }
    let shown = frame::arrive(&mut state.since, window, cx);
    let data = state.data.clone();
    if let Some(past) = &state.past { return folded(at, &data, past, l, cx); }
    for (i, f) in data.fields.iter().enumerate() {
        if f.kind == FieldKind::Range || state.inputs[i].is_some() { continue; }
        let free = f.kind == FieldKind::Text;
        let start = match &state.said[i] { Said::Text(t) => t.clone(), _ => String::new() };
        let input = cx.new(|cx| { let mut s = InputState::new(window, cx).placeholder(if free { t!("Escribe aquí") } else { t!("Otra respuesta") }); s.set_value(start, window, cx); s });
        state.subs.push(cx.subscribe_in(&input, window, move |a: &mut Answer, input, event: &InputEvent, window, cx| match event {
            InputEvent::Change => {
                let words = input.read(cx).value().to_string();
                if let Some(s) = of(a, at) {
                    if free { s.said[i] = Said::Text(words) } else if !words.trim().is_empty() && matches!(s.said[i], Said::One(_)) { s.said[i] = Said::One(None) }
                    cx.notify();
                }
            }
            InputEvent::PressEnter { .. } => press(a, at, window, cx),
            _ => {}
        }));
        state.inputs[i] = Some(input);
    }
    let (page, count) = (state.turn.as_ref().map_or(0, |t| t.page).min(data.fields.len() - 1), data.fields.len());
    let (light, away) = state.turn.as_mut().map_or((1.0, 0.0), |t| t.place(window, cx));
    let body = field(at, page, &data.fields[page], state, l, cx);
    let last = page + 1 == count;
    let ready = if last { !state.words(cx).is_empty() } else { true };
    let word: SharedString = if last { data.send.clone().into() } else if state.blank(page, cx) { t!("Omitir").into() } else { t!("Siguiente").into() };
    let strong = last || !state.blank(page, cx);
    let (fill, on_fill) = crate::scenery::main_colours(cx);
    let button = tap(("ask-send", at), move |p, _, _| {
        div().h(px(28.0 * p.scale)).px(px(14.0 * p.scale)).flex().items_center().rounded(crate::look::corner::BUTTON).text_size(px(12.5 * p.scale)).font_weight(FontWeight::SEMIBOLD)
            .map(|d| if strong { d.bg(fill.opacity(if ready { 1.0 - 0.12 * p.light } else { 0.3 })).text_color(on_fill) } else { d.bg(l.ink.opacity(0.07 + 0.05 * p.light)).text_color(l.ink) }).child(word)
    }).h(px(28.0)).on_click(cx.listener(move |a, _, window, cx| press(a, at, window, cx)));
    let turn = |to: usize| cx.listener(move |a: &mut Answer, _: &ClickEvent, _, cx| if let Some(s) = of(a, at) && let Some(t) = &mut s.turn { t.go(to); cx.notify(); });
    let back = quiz::arrow(("ask-back", at), false, page > 0, l).on_click(turn(page.saturating_sub(1)));
    let on = quiz::arrow(("ask-on", at), true, !last, l).on_click(turn((page + 1).min(count - 1)));
    let label = data.fields[page].label.trim_end_matches([':', ' ']).to_owned();
    let focus = state.turn.as_ref().map(|t| t.focus.clone());
    let grab = focus.clone();
    div().id(("ask", at)).w_full().opacity(shown).mt(px((1.0 - shown) * 8.0)).when_some(focus, |d, f| d.track_focus(&f))
        .on_key_down(cx.listener(move |a, e, window, cx| key(a, at, e, window, cx)))
        .on_mouse_up(MouseButton::Left, move |_, window, cx| if let Some(f) = &grab && !f.contains_focused(window, cx) { f.focus(window, cx) })
        .child(frame::shell(l).gap(px(6.0)).overflow_hidden().child(quiz::head(data.title.as_deref(), &label, page, count, Some(back), Some(on), l))
            .child(div().w_full().relative().left(px(away)).opacity(light).child(body))
            .child(div().w_full().flex().justify_end().px(px(4.0)).pb(px(2.0)).child(button)))
        .into_any_element()
}
/// Once answered it takes little: each question with its answer. Touching it opens it again.
fn folded(at: usize, data: &Ask, past: &[(String, String)], l: Look, cx: &mut Context<Answer>) -> AnyElement {
    let rows: Vec<(String, String)> = if past.is_empty() { data.fields.iter().map(|f| (f.label.clone(), String::new())).collect() } else { past.to_vec() };
    let known = !past.is_empty();
    tap(("ask-past", at), move |p, _, _| frame::shell(l).gap(px(3.0)).px(px(12.0)).py(px(9.0)).bg(l.ink.opacity(0.03 + 0.03 * p.light)).children(rows.iter().map(|(q, a)| {
        div().w_full().flex().items_start().gap(px(8.0)).text_size(px(12.5)).line_height(px(18.0))
            .child(div().h(px(18.0)).flex().items_center().child(glyph(if known { "check" } else { "message-circle-question-mark" }, 14.0, l.soft)))
            .child(div().flex_1().min_w_0().flex().flex_wrap().gap_x(px(8.0)).child(div().text_color(l.soft).child(q.clone())).when(known, |d| d.child(div().min_w_0().font_weight(FontWeight::MEDIUM).text_color(l.ink).child(a.clone()))))
    }))).w_full().aria_label(t!("Responder otra vez")).on_click(cx.listener(move |a, _, _, cx| if let Some(s) = of(a, at) { s.past = None; if let Some(t) = &mut s.turn { t.go(0); } cx.notify(); })).into_any_element()
}

fn field(at: usize, i: usize, f: &Field, state: &State, l: Look, cx: &mut Context<Answer>) -> AnyElement {
    let body = match f.kind {
        FieldKind::One | FieldKind::Many => {
            let many = f.kind == FieldKind::Many;
            let under = state.turn.as_ref().and_then(|t| t.cursor);
            let rows = f.options.iter().enumerate().map(|(k, option)| {
                let on = match &state.said[i] { Said::One(n) => *n == Some(k), Said::Many(all) => all.contains(&k), _ => false };
                quiz::row(("ask-option", at * 10000 + i * 100 + k), k, option, f.details.get(k).map_or("", |d| d), on, many, under == Some(k), l)
                    .on_click(cx.listener(move |a, _, window, cx| choose(a, at, i, k, window, cx)))
            }).collect::<Vec<_>>();
            let written = !state.other(i, cx).is_empty();
            div().w_full().flex().flex_col().gap(px(2.0)).children(rows).children(state.inputs[i].as_ref().map(|input| quiz::other(f.options.len(), input, written || under == Some(f.options.len()), many, l))).into_any_element()
        }
        FieldKind::Range => {
            let t = match &state.said[i] { Said::Range(v) => ((v - f.min) / (f.max - f.min)) as f32, _ => 0.0 };
            let (track, held, me) = (state.tracks[i].clone(), state.held == Some(i), cx.entity());
            let now = match &state.said[i] { Said::Range(v) => amount(*v, f.unit.as_deref()), _ => String::new() };
            let ends = div().w_full().flex().justify_between().text_size(px(10.5)).line_height(px(13.0)).text_color(l.soft).font_features(frame::tabular())
                .child(amount(f.min, f.unit.as_deref())).child(amount(f.max, f.unit.as_deref()));
            let paint = canvas(move |b, _, _| track.set(b), move |b, _, window, _| {
                let (x, y, wide) = (f32::from(b.origin.x) + 8.0, f32::from(b.origin.y) + f32::from(b.size.height) / 2.0, f32::from(b.size.width) - 16.0);
                let bar = |from: f32, long: f32| Bounds::new(point(px(from), px(y - 2.0)), size(px(long), px(4.0)));
                window.paint_quad(fill(bar(x, wide), l.ink.opacity(0.12)).corner_radii(px(2.0)));
                window.paint_quad(fill(bar(x, wide * t), l.ink).corner_radii(px(2.0)));
                super::chart::disc((x + wide * t, y), if held { 8.0 } else { 7.0 }, l.ink, Some((2.0, l.paper)), window);
                if !held { return; }
                // While held it follows the pointer anywhere, and lets go wherever it is lifted.
                let (moved, lifted) = (me.clone(), me.clone());
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Bubble && e.pressed_button == Some(MouseButton::Left) { slide(at, i, f32::from(e.position.x), cx, &moved) });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| if phase == DispatchPhase::Bubble { lifted.update(cx, |a, cx| if let Some(s) = of(a, at) { s.held = None; cx.notify(); }) });
            }).size_full();
            let me = cx.entity();
            let line = div().id(("ask-range", at * 100 + i)).w_full().h(px(22.0)).cursor_pointer().aria_label(f.label.clone()).child(paint)
                .on_mouse_down(MouseButton::Left, move |e, _, cx| { me.update(cx, |a, cx| if let Some(s) = of(a, at) { s.held = Some(i); cx.notify(); }); slide(at, i, f32::from(e.position.x), cx, &me) });
            div().w_full().px(px(8.0)).pb(px(4.0)).flex().flex_col().gap(px(2.0)).child(div().text_size(px(17.0)).line_height(px(24.0)).font_weight(FontWeight::SEMIBOLD).font_features(frame::tabular()).child(now)).child(line).child(ends).into_any_element()
        }
        FieldKind::Text => div().mx(px(8.0)).h(px(32.0)).px(px(8.0)).flex().items_center().rounded(crate::look::corner::ROW).border_1().border_color(l.ink.opacity(0.15)).bg(l.ink.opacity(0.03)).text_size(px(13.0))
            .children(state.inputs[i].as_ref().map(|s| plain_input(s).small())).into_any_element(),
    };
    body
}

#[cfg(test)]
mod tests {
    use super::{touch, under};
    use bruh_core::ui::{Field, FieldKind, Said};
    use gpui::{Bounds, point, px, size};
    #[test]
    fn touching_twice_takes_it_back() {
        let (mut one, mut many) = (Said::One(None), Said::Many(vec![]));
        touch(&mut one, 1); assert_eq!(one, Said::One(Some(1)));
        touch(&mut one, 1); assert_eq!(one, Said::One(None));
        for k in [2, 0, 2] { touch(&mut many, k); }
        assert_eq!(many, Said::Many(vec![0]));
    }
    #[test]
    fn a_slider_gives_round_steps_and_stops_at_its_ends() {
        let f = Field { id: "t".into(), label: "t".into(), kind: FieldKind::Range, details: vec![], options: vec![], min: 20.0, max: 200.0, step: 10.0, unit: None, value: None };
        let track = Bounds::new(point(px(100.0), px(0.0)), size(px(196.0), px(22.0)));
        assert_eq!((under(0.0, track, &f), under(198.0, track, &f), under(900.0, track, &f)), (20.0, 110.0, 200.0));
    }
}
