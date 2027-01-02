//! The conversation (`ChatBubble.swift`, `AnswerRow.swift`, `QuestionRow`, `ChangesCard`): what was said, what was done and what
//! waits for an answer. How it moves is in `speech`. The same list serves the small card and the big window (`roomy`).
use crate::speech::tip::Named as _;
use super::*;
use crate::{feel::{Moving, ease_out, follow, smooth, tap, tint}, speech::{self, Doing, Entry, Edge, List, Passage, Quote, Whole, brand, replies, split, tip}};
use std::time::Instant;

/// How wide the text of a conversation gets (`Readable`).
/// What the composer leaves between the list and the first thing over its field.
const FIELD_AIR: f32 = 10.0;

/// What a row offers under the pointer: it comes and goes in 0.16 s. Returns how much of it is seen.
fn offered(key: &str, keep: bool, window: &mut Window, cx: &mut App) -> (Entity<(bool, Moving)>, f32) {
    let state = window.use_keyed_state(ElementId::Name(format!("over {key}").into()), cx, move |_, _| (false, Moving::new(if keep { 1.0 } else { 0.0 })));
    let still = cx.reduce_motion();
    let (value, moving) = state.update(cx, |(over, seen), _| { let goal = if *over || keep { 1.0 } else { 0.0 }; if still { seen.jump(goal) } else { seen.ease(goal, 0.16, ease_out) } (seen.value(), seen.moving()) });
    if moving { window.request_animation_frame(); }
    (state, value)
}
/// A row that was gone to, lit while it is found with the eyes.
fn shine(lit: f32, cx: &App) -> Div { if lit <= 0.0 { div() } else { div().rounded(px(18.0)).bg(Look::of(cx).ink.opacity(0.07 * lit)) } }
/// A round button of 25 points under an answer (`ReplyActionStyle`).
fn action(id: SharedString, icon: &'static str, strong: bool, cx: &App) -> crate::feel::Tap {
    let l = Look::of(cx);
    let ink = if strong { l.ink } else { l.soft };
    tap(id, move |p, _, _| div().size(px(25.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(if p.held { 0.16 } else { 0.08 * p.light }))
        // The filled square that stops the reading.
        .child(if icon == "stop" { div().size(px(9.0 * p.scale)).rounded(px(2.0)).bg(ink).into_any_element() } else { glyph(icon, 16.0 * p.scale, ink).into_any_element() })).size(px(25.0))
}
/// A word that does something, in the cards and under a message.
fn word(id: impl Into<SharedString>, words: &'static str, color: Hsla, strong: bool) -> crate::feel::Tap {
    let id: SharedString = id.into();
    tap(id, move |p, _, _| div().h(px(22.0 * p.scale)).px(px(6.0)).flex().items_center().text_size(px(12.0 * p.scale)).text_color(color).when(strong, |d| d.font_weight(FontWeight::MEDIUM)).child(words)).h(px(22.0)).aria_label(words)
}
/// The line that says who answers: the logo of its model, or the emblem, and its name.
pub(crate) fn byline(client: Option<Client>, name: String) -> Div {
    div().h(px(20.0)).flex().items_center().gap(px(7.0)).child(brand::maker(client, &name, if client.is_some() { 16.0 } else { 17.0 }))
        .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).text_size(px(12.5)).line_height(px(16.0)).child(name))
}
/// Who wrote an item, as the chat says it.
pub(crate) fn who(client: Option<Client>, model: &str) -> (Option<Client>, String) {
    if !model.is_empty() {
        let client = client.unwrap_or(if model.starts_with("gpt") { Client::Codex } else { Client::Claude });
        let name = nice(model);
        // What Antigravity lends from Anthropic is called as in its house, and by that name it gets its mark.
        return (Some(client), if (client == Client::Claude || bruh_core::catalog::lent(client, model)) && !name.starts_with("Claude") { format!("Claude {name}") } else { name });
    }
    match client { Some(c) => (Some(c), tf!("{} · Automático", c.name())), None => (None, "Bruh".into()) }
}

/// Before a message of the user, who takes over when it is not who answered last. Each answer keeps the model that gave it.
fn handed_to(chat: &bruh_core::model::Chat, at: usize, live: Option<&bruh_core::model::Engine>) -> Option<(Option<Client>, String)> {
    let speaks = |i: &&Item| !i.mine && i.client.is_some() && i.agent.is_empty();
    // Several at once were compared: nobody took over from anybody.
    let before = chat.items[..at].iter().rev().find(speaks)?;
    let rest = &chat.items[at + 1..];
    let next = match rest.iter().take_while(|i| !i.mine).find(speaks) {
        Some(i) => who(i.client, &i.model),
        // Not answered yet: the one at work, only for the last message.
        None if rest.is_empty() => { let e = live?; who(Some(e.client), &e.model) }
        None => return None,
    };
    (next.1 != who(before.client, &before.model).1).then_some(next)
}
/// The thin line where another model takes over.
fn handoff(client: Option<Client>, name: String, cx: &App) -> Div {
    let l = Look::of(cx);
    let line = || div().flex_1().h(px(1.0)).bg(l.ink.opacity(0.1));
    div().w_full().flex().items_center().gap(px(10.0)).pt(px(8.0)).pb(px(16.0)).child(line())
        .child(div().flex_none().max_w(relative(0.8)).flex().items_center().gap(px(6.0)).text_size(px(11.5)).line_height(px(15.0)).text_color(l.soft).child(t!("Continúa con")).child(brand::maker(client, &name, 13.0)).child(div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).text_color(l.ink.opacity(0.8)).child(name)))
        .child(line())
}

/// What an answer took, after what can be done with it: the figure, and under the pointer what it is made of.
fn tokens(i: &Item, l: &Look) -> Option<AnyElement> {
    let [sent, cached, written] = i.spent.map(|n| n as i64);
    let all = sent + cached + written;
    if all == 0 { return None; }
    let short = bruh_system::usage::short;
    Some(tip(format!("t{}", i.id), tf!("{} tokens nuevos, {} en caché y {} escritos", short(sent), short(cached), short(written)))
        .child(div().h(px(28.0)).px(px(6.0)).flex().items_center().whitespace_nowrap().text_size(text::SMALL).text_color(l.soft).font_features(crate::cards::tabular()).child(tf!("{} tokens", short(all)))).into_any_element())
}

impl Room {
    /// The ones that got the same message, one beside the other.
    pub(crate) fn rivals(&mut self, group: &str, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let all: Vec<(String, String, Status, Option<(u64, u64)>)> = self.desk.read(|s| s.chats.iter().filter(|c| c.group.as_deref() == Some(group)).map(|c| {
            let sum = c.items.iter().filter_map(|i| i.changes.as_ref()).fold((0, 0), |a, c| (a.0 + c.added(), a.1 + c.removed()));
            (c.id.clone(), c.engine.name(), s.status_of(c), (sum != (0, 0)).then_some(sum))
        }).collect());
        let done = all.iter().all(|a| !matches!(a.2, Status::Working | Status::Waiting));
        div().px(px(14.0)).pb(px(8.0)).flex().flex_wrap().items_center().gap(px(6.0)).border_b_1().border_color(l.line).children(all.into_iter().map(|(id, name, status, sum)| {
            let on = self.chat.as_deref() == Some(&id);
            let key = format!("v{id}");
            chip(SharedString::from(key.clone()), "message-circle", name, on, cx).when(matches!(status, Status::Working | Status::Waiting), |d| d.child(dot(key, l.ink, true, cx))).when_some(sum, |d, (a, r)| d.child(count(a, r, cx)))
                .on_click(cx.listener(move |room, _, window, cx| room.show(Some(id.clone()), window, cx)))
        })).child(div().flex_1()).when(done, |d| d.child(button("keep", t!("Quedarme con esta"), true, cx).on_click(cx.listener(|room, _, _, cx| { let Some(id) = room.chat.clone() else { return }; room.later(cx, move |desk| desk.keep(&id).map(|n| tf!("Traje {} al proyecto y quité las otras copias.", bruh_core::desk::counted(n)))); }))))
            .into_any_element()
    }

    /// The conversation: `roomy` in the big window, without it in the small card.
    pub(crate) fn talk_of(&mut self, roomy: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        // It follows the end until the user goes up, and again when a message of theirs goes.
        if std::mem::take(&mut self.parts.speech.follow) { self.list.set_follow_mode(FollowMode::Tail); (self.parts.speech.down, self.parts.speech.held) = (None, None); }
        // While something opens it is kept where it is, frame by frame: one that still fits goes back to its end by itself.
        if let Some(until) = self.parts.speech.held { if Instant::now() < until { self.keep_place(); } else { self.parts.speech.held = None; } }
        // The way down, a piece in each frame.
        if let Some((way, done)) = &mut self.parts.speech.down {
            let at = way.value();
            self.list.scroll_by(px(at - *done));
            *done = at;
            if way.moving() { window.request_animation_frame(); } else { self.parts.speech.down = None; self.list.set_follow_mode(FollowMode::Tail); }
        }
        let page = self.parts.speech.page.map(|p| (p.value(), p.moving())).unwrap_or((1.0, false));
        if page.1 { window.request_animation_frame(); }
        let below = self.below();
        let far = !self.list.is_following_tail() && self.parts.speech.down.is_none() && below > 30.0;
        // The documents behind the field float over the end of the list: its last line stops clear of them.
        let cover = self.parts.typing.cover;
        let foot = follow("talk-foot", (cover.high - FIELD_AIR).max(0.0), smooth(0.3), window, cx);
        if (foot - self.parts.speech.foot).abs() > 0.01 { self.parts.speech.foot = foot; let last = self.list.item_count(); self.list.remeasure_items(last.saturating_sub(1)..last); }
        let me = cx.entity().downgrade();
        let rows = list(self.list.clone(), move |at, window, cx| me.update(cx, |room, cx| room.item(at, roomy, window, cx)).unwrap_or_else(|_| div().into_any_element())).size_full().opacity(page.0);
        let seen = window.use_keyed_state("to-end", cx, |_, _| Moving::new(0.0));
        let still = cx.reduce_motion();
        let (shown, moving) = seen.update(cx, |s, _| { let goal = if far { 1.0 } else { 0.0 }; if still { s.jump(goal) } else { s.ease(goal, 0.2, ease_out) } (s.value(), s.moving()) });
        if moving { window.request_animation_frame(); }
        // A long pile reaches the middle: the arrow goes over it.
        let aside = follow("to-end-aside", cover.over_middle(f32::from(self.parts.typing.composer_at.get().size.width), 24.0), smooth(0.3), window, cx);
        // How many messages there are from the last one in sight to the end. As it leaves it keeps saying what it said.
        let left = if far { self.unseen() } else { 0 };
        let said = window.use_keyed_state("to-end-said", cx, |_, _| 0usize);
        let left = said.update(cx, |s, _| { if far { *s = left; } *s });
        let end = (shown > 0.001).then(|| {
            let words = match left { 0 => t!("Ir al final").to_owned(), 1 => t!("1 mensaje").to_owned(), n => tf!("{n} mensajes", n = n) };
            let label = SharedString::from(words.clone());
            // Over the words: its ground is made whole, so they do not show through it.
            let face = tap("to-end", move |p, _, _| div().h(px(30.0 * p.scale)).px(px(13.0)).flex().items_center().gap(px(7.0)).rounded(crate::look::corner::BUTTON).bg(crate::look::ground(&l).blend(l.ink.opacity(0.05 * p.light))).border_1().border_color(l.ink.opacity(0.1)).shadow(crate::finish::seated(shadow(0.1, 6.0, 2.0)))
                .text_size(px(12.5)).line_height(px(16.0)).text_color(tint(l.soft, l.ink, 0.35 + 0.65 * p.light)).whitespace_nowrap()
                .child(glyph("arrow-down", 14.0 * p.scale, tint(l.soft, l.ink, 0.35 + 0.65 * p.light))).child(words.clone())).h(px(30.0))
                .aria_label(label).on_click(cx.listener(|room, _, _, cx| room.to_end(cx)));
            div().absolute().bottom(px(4.0 + aside)).left_0().right_0().flex().justify_center().opacity(shown).child(face)
        });
        let guide = if roomy && f32::from(window.viewport_size().width) > 640.0 { self.guide(window, cx) } else { None };
        let floats = self.chat.as_ref().is_some_and(|id| self.desk.read(|s| crate::crew::bands::floats(self, s.chat(id), roomy)));
        div().flex_1().min_h_0().flex().flex_col()
            .capture_any_mouse_down(cx.listener(|room, e: &MouseDownEvent, _, cx| if e.button == MouseButton::Left { let pick = room.parts.speech.pick(); if !pick.read(cx).key.is_empty() { pick.update(cx, |p, _| p.clear()); cx.notify(); } }))
            // Swift's mask over the whole list: clear at the very top and bottom, whole 3.5 % and 3 % in.
            .child(div().relative().flex_1().min_h_0().child(crate::frost::fade_edges(rows, move |b| (if floats { px(crate::crew::bands::OVER) } else { b.size.height * 0.035 }, b.size.height * 0.03)).size_full()).children(end).children(guide))
            .into_any_element()
    }
    /// What is opened by hand grows downwards, from where it was clicked.
    pub(crate) fn hold_talk(&mut self) { self.parts.speech.held = Some(Instant::now() + speech::HAND); self.keep_place(); }
    /// At the end the list has no place of its own, as it only looks at its last row: it is given the one it is seen at. With one
    /// already, it only has to stop going after the end.
    fn keep_place(&mut self) {
        if !self.list.is_following_tail() { return; }
        if self.list.logical_scroll_top().item_ix < self.list.item_count() { self.list.pause_following_tail(); } else { self.list.scroll_by(-self.list.viewport_bounds().size.height); }
    }
    /// The messages that begin under what is seen: those of each side, and not the rows that only say something of the work.
    fn unseen(&self) -> usize {
        let foot = self.list.viewport_bounds().bottom() - px(24.0);
        let (top, count) = (self.list.logical_scroll_top().item_ix, self.list.item_count());
        // The first one that is not in sight: those that were never drawn have no place yet.
        let next = (top..count).find(|i| *i > top && self.list.bounds_for_item(*i).is_none_or(|b| b.top() > foot)).unwrap_or(count);
        let Some(id) = &self.chat else { return 0 };
        self.desk.read(|s| s.chat(id).map_or(0, |c| c.items.iter().skip(next).filter(|i| !i.cut && !i.compacted && (!i.text.trim().is_empty() || !i.files.is_empty())).count()))
    }
    /// How much of the list is under what is seen.
    fn below(&self) -> f32 { f32::from(self.list.max_offset_for_scrollbar().y + self.list.scroll_px_offset_for_scrollbar().y) }
    /// Back to the end, walking when it may be seen to move.
    pub(crate) fn to_end(&mut self, cx: &mut Context<Self>) {
        let below = self.below().max(0.0);
        let mut way = Moving::new(0.0);
        if cx.reduce_motion() { self.parts.speech.follow = true; } else { way.to(below, smooth(0.3)); self.parts.speech.down = Some((way, 0.0)); }
        cx.notify();
    }
    #[cfg(feature = "puppet")]
    pub(crate) fn talk_state(&self) -> String { format!("filas {} arriba {:?} sigue {} debajo {} alto {:?}", self.list.item_count(), self.list.logical_scroll_top(), self.list.is_following_tail(), self.below(), self.list.viewport_bounds().size.height) }
    /// Rows changed their height without the desk knowing.
    pub(crate) fn remeasure(&mut self) { self.list.remeasure(); }
    /// The same when what grew is under the first line in sight, which does not move for it.
    pub(crate) fn grown(&mut self) { self.list.remeasure_items(0..self.list.item_count()); }
    /// The list moved by so much, as the wheel moves it. At the end its position counts the whole view, so that goes first.
    #[cfg(feature = "puppet")]
    pub(crate) fn scroll_talk(&mut self, by: f32, cx: &mut Context<Self>) {
        let end = if self.list.is_following_tail() && by < 0.0 { f32::from(self.list.viewport_bounds().size.height) } else { 0.0 };
        self.list.scroll_by(px(by - end));
        cx.notify();
    }
    /// The piece that goes with the next message, inside the field with what is written about it.
    pub(crate) fn quote_chip(&mut self, q: Quote, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let close = tap("unquote", move |p, _, _| div().size(px(20.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::SMALL).bg(l.ink.opacity(0.08 * p.light)).child(glyph("x", 14.0 * p.scale, l.soft))).size(px(20.0))
            .on_click(cx.listener(|room, _, _, cx| { room.parts.speech.quote = None; cx.notify(); }));
        let chip = div().flex().items_center().gap(px(8.0)).pl(px(10.0)).pr(px(5.0)).py(px(6.0)).rounded(px(14.0)).bg(l.ink.opacity(0.06)).child(glyph("reply", 14.0, l.ink))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(l.soft).child(format!("“{}”", q.plain().replace('\n', " "))))
            .child(div().flex_none().px(px(7.0)).py(px(3.0)).rounded(crate::look::corner::SMALL).bg(l.ink.opacity(0.07)).text_size(px(10.5)).line_height(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(match q.author.as_str() { "Tú" => t!("Tú").to_owned(), "Lienzo" => t!("Lienzo").to_owned(), _ => crate::cards::files::middle(q.name(), 34) }))
            .child(tip("tip unquote", t!("Quitar la cita")).edge(Edge::Trailing).child(close));
        if cx.reduce_motion() { return chip.into_any_element(); }
        crate::feel::arrive("quote-chip", chip, 0.2, point(0.0, 4.0), ease_out).into_any_element()
    }

    /// How far a row that just came has arrived: 1 when it is in its place.
    fn entrance(&mut self, key: &str, window: &mut Window, cx: &App) -> f32 {
        let Some(at) = self.parts.speech.born.get(key) else { return 1.0 };
        let spring = smooth(0.2);
        let state = spring.step(SpringState { position: 0.0, velocity: 0.0 }, 1.0, at.elapsed().as_secs_f32());
        if cx.reduce_motion() || spring.is_settled(state, 1.0, 0.002) { self.parts.speech.born.remove(key); return 1.0; }
        window.request_animation_frame();
        state.position.clamp(0.0, 1.0)
    }
    /// A row of the list. Only the ones in sight are made.
    fn item(&mut self, at: usize, roomy: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(id) = self.chat.clone() else { return div().into_any_element() };
        self.thread_item(&id, at, roomy, window, cx)
    }
    pub(super) fn thread_item(&mut self, id: &str, at: usize, roomy: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (item, all, project, touched) = self.desk.read(|s| s.chat(id).map(|c| (c.items.get(at).cloned(), c.items.len(), c.project.clone(), bruh_core::ui::touched(&c.items, at))).unwrap_or_default());
        let after_cut = at > 0 && item.as_ref().is_some_and(|i| i.auto) && self.desk.read(|s| s.chat(id).is_some_and(|c| c.items[at - 1].cut));
        // The margin of the scrolled content, and the space between rows.
        let edge = if roomy { 20.0 } else { 7.0 };
        // The head of a group floats over the first ones.
        let over = if at == 0 && self.desk.read(|s| crate::crew::bands::floats(self, s.chat(id), roomy)) { crate::crew::bands::OVER } else { 0.0 };
        let tail = item.is_none();
        let hand = item.as_ref().filter(|i| i.mine).and_then(|_| self.desk.read(|s| handed_to(s.chat(id)?, at, s.live.get(id).map(|l| &l.engine))));
        let what = match item {
            // Its card already says it.
            Some(_) if touched => None,
            // Going on by itself is already said by the line of the cut.
            Some(i) if i.mine && after_cut => None,
            Some(i) if i.cut => Some(div().child(self.cut_line(id, &i, at + 1 == all, cx))),
            Some(i) if i.compacted => Some(div().child(speech::compacted::line(&i.id, &i.text, i.created, window, cx))),
            // What others left is said by its card, and not by the words that woke it.
            Some(i) if i.mine && crate::waits::back(self, &i, cx).is_some() => { let t = self.entrance(&i.id, window, cx); Some(div().relative().top(px((1.0 - t) * 12.0)).opacity(t).children(crate::waits::back(self, &i, cx))) }
            Some(i) if i.mine => { let (t, lit) = (self.entrance(&i.id, window, cx), self.glint(&i.id, window)); Some(shine(lit, cx).relative().top(px((1.0 - t) * 26.0)).opacity(t).child(self.mine(i, self.desk.read(|s| s.is_band(id)), window, cx))) }
            Some(i) => {
                let (t, lit) = (self.entrance(&i.id, window, cx), self.glint(&i.id, window));
                let mut words = self.answer(id, i, at + 1 == all, window, cx);
                if at + 1 == all && speech::playing(self, id).is_none() { words = self.given_back(id, words, window, cx); }
                Some(shine(lit, cx).relative().top(px((1.0 - t) * 12.0)).opacity(t).child(words))
            }
            None => self.working(id, window, cx).map(|w| div().child(w)),
        };
        // Over what is of the thread, also when it knows what was said before.
        let from = self.desk.read(|s| s.chat(id).filter(|c| c.born.as_ref().is_some_and(|b| b.from.min(all) == at)).map(|c| Chat { parent: c.parent.clone(), born: c.born.clone(), ..Chat::default() })).and_then(|c| crate::threads::origin(self, &c, cx));
        let notice = project.filter(|_| at == 0 && !roomy).map(|p| div().w_full().flex().justify_center().py(px(2.0)).mb(px(10.0)).child(project_notice(&p, cx)));
        div().w_full().flex().flex_col().items_center().px(px(crate::dressing::chat_air(roomy))).pt(px(if at == 0 { edge + over } else if what.is_some() { 10.0 } else { 0.0 }))
            // After the last row, the mark of the end and the margin.
            .when(tail, |d| d.pb(px((11.0 + edge).max(self.parts.speech.foot))))
            .children(notice)
            .children(from)
            .children(hand.map(|(client, name)| handoff(client, name, cx).max_w(px(if roomy { crate::dressing::chat_wide() } else { 100_000.0 }))))
            .children(what.map(|w| w.w_full().max_w(px(if roomy { crate::dressing::chat_wide() } else { 100_000.0 })))).into_any_element()
    }

    /// Bruh closed half way through a turn: it is not a failure of anyone, so it is said quietly, and gone on with from here.
    pub(crate) fn cut_line(&mut self, who: &str, i: &Item, last: bool, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let waits = last && self.desk.was_cut(who);
        let words = if waits { t!("Bruh se cerró a mitad de esta tarea.") } else { t!("Bruh se cerró y la tarea siguió desde aquí.") };
        let who = who.to_owned();
        div().w_full().flex().flex_wrap().items_center().gap(px(8.0)).px(px(4.0)).py(px(4.0))
            .child(div().min_w_0().flex().items_center().gap(px(7.0)).child(glyph("refresh-cw", 14.0, l.soft)).child(div().min_w_0().text_size(px(12.5)).line_height(px(17.0)).text_color(l.soft).child(words)))
            .when(waits, |d| d.child(button(SharedString::from(format!("pick-up {}", i.id)), t!("Retomar"), false, cx).on_click(cx.listener(move |room, _, _, cx| { room.desk.pick_up(&who); cx.notify(); }))))
            .into_any_element()
    }
    /// A message of the user: independent social post card(s) above when attached, and a quiet prompt bubble below (`QuestionRow`).
    fn mine(&mut self, i: Item, band: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let (id, asks) = (i.id.clone(), self.back.as_ref() == Some(&i.id));
        let (quote, words) = match Quote::unwrap(&i.text).or_else(|| crate::canvas::pointed_sent(&i.text)) { Some((q, rest)) => (Some(q), rest), None => (None, i.text.clone()) };
        let words = if words.chars().count() > 3_000 { format!("{}…", words.chars().take(3_000).collect::<String>()) } else { words };
        let key = format!("u{id}");
        self.author(&key, "Tú", cx);
        let post_copy = i.posts.first().map(|p| if !p.text.is_empty() { p.text.clone() } else { p.url.clone() }).unwrap_or_default();
        let copy = if !words.is_empty() { words.clone() } else if let Some(q) = &quote { q.text.clone() } else { post_copy };
        let (aloud, back) = (if !words.is_empty() { words.clone() } else { copy.clone() }, id.clone());
        let has_bubble = i.posts.is_empty() || !words.is_empty() || !i.files.is_empty() || quote.is_some() || i.auto || i.source.is_some();

        let posts_block: Vec<AnyElement> = i.posts.iter().enumerate().map(|(n, post)| {
            crate::social::chat_card(&format!("{key}-{n}"), post, cx)
        }).collect();

        let bubble = has_bubble.then(|| {
            div().min_w_0().max_w_full().flex().flex_col().items_start().gap(px(4.0)).px(px(13.0)).py(px(10.0)).rounded(px(18.0)).bg(l.ink.opacity(0.07)).text_size(px(14.0)).line_height(px(19.0))
                .children(crate::links::answered(&i, cx))
                // What Bruh asked himself, said as the Swift says where a message comes from.
                .when(i.auto, |d| d.child(div().text_size(px(10.0)).line_height(px(13.0)).font_weight(FontWeight::BOLD).opacity(0.85).child(if let Some(from) = crate::waits::from(&i) { tf!("De «{name}»", name = from.title) } else if bruh_core::handed(&i.text) || bruh_core::pace::by_itself(&i.text) { t!("Automático").into() } else { t!("Objetivo").into() })))
                .when(!i.files.is_empty(), |d| d.child(div().id(SharedString::from(format!("files {key}"))).max_w_full().overflow_x_scroll().flex().gap(px(6.0)).children((0..i.files.len()).map(|n| attached(&format!("mine·{id}"), &i.files, n, cx)))))
                .when_some(quote, |d, q| {
                    let (here, text) = (id.clone(), q.text.clone());
                    // In a row of its own, which lets it be narrower than its words.
                    d.child(div().max_w_full().min_w_0().flex().child(replies::piece(SharedString::from(format!("piece {key}")), crate::cards::files::middle(q.name(), 48), &q.text, l.ink, true).on_click(cx.listener(move |room, _, _, cx| room.go_to_piece(&here, "", &text, cx)))))
                })
                .when(!words.is_empty(), |d| d.child(div().my(px(-1.0)).child(self.said_with(&key, &words, &i.files, cx))))
                .children(crate::waits::chips(&i, cx))
        });

        let post_link = i.posts.first().map(|p| p.url.clone());
        let stack = div().id(SharedString::from(format!("row {key}"))).min_w_0().max_w_full().flex().flex_col().items_end().gap(px(6.0))
            .on_mouse_down(MouseButton::Right, cx.listener(move |room, e: &MouseDownEvent, _, cx| {
                let (copy, aloud, back, post_link) = (copy.clone(), aloud.clone(), back.clone(), post_link.clone());
                let cite = copy.clone();
                let mut entries = vec![
                    Entry::row("reply", t!("Responder"), move |room, window, cx| room.cite(cite.clone(), "Tú".into(), window, cx)),
                    Entry::row("copy", t!("Copiar"), move |_, _, cx| crate::shortcuts::copy(copy.clone(), cx)),
                ];
                if let Some(link) = post_link {
                    entries.push(Entry::row("link", t!("Copiar enlace"), move |_, _, cx| crate::shortcuts::copy(link.clone(), cx)));
                }
                entries.push(Entry::row("volume-2", t!("Escuchar"), move |room, _, _| room.body.voice().say(aloud.clone(), None)));
                entries.push(Entry::row("undo-2", t!("Volver aquí"), move |room, _, cx| { room.back = Some(back.clone()); room.remeasure(); cx.notify(); }));
                room.menu(e.position, entries, cx);
            }))
            .children(posts_block)
            .children(bubble);

        let confirm = asks.then(|| {
            let (all, only) = (id.clone(), id.clone());
            let row = div().flex().items_center().justify_end().flex_wrap().gap(px(2.0)).child(div().text_size(px(12.0)).text_color(l.soft).pr(px(4.0)).child(t!("Vuelvo a justo antes de este mensaje.")))
                .child(word("back-no", t!("No"), l.soft, false).on_click(cx.listener(|room, _, _, cx| { room.back = None; room.remeasure(); cx.notify(); })))
                .child(word("back-only", t!("Solo la conversación"), l.ink, false).on_click(cx.listener(move |room, _, window, cx| room.rewind(&only, false, window, cx))))
                .child(word("back-all", t!("Sí, con los archivos"), l.wait, true).on_click(cx.listener(move |room, _, window, cx| room.rewind(&all, true, window, cx))));
            rise(SharedString::from(format!("b{id}")), row, cx)
        });
        let felt = replies::pills(&i, Some(crate::look::ground(&l)), cx);
        // In a group it is always there. With a model it comes with the pointer, in the space there is between two messages.
        let (over, seen) = offered(&key, band, window, cx);
        let at = crate::speech::hour::mark(i.created, &l).mr(px(4.0));
        let under = div().relative().max_w_full().flex().flex_col().items_end().when(i.steered, |d| d.pb(px(18.0))).when(felt.is_some(), |d| d.pb(px(16.0))).child(stack)
            .children(felt.map(|f| f.absolute().bottom(px(0.0)).left(px(10.0))))
            .when(i.steered, |d| d.child(div().absolute().bottom_0().right(px(4.0)).flex().items_center().gap(px(4.0)).text_size(px(10.5)).line_height(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(glyph("corner-down-right", 14.0, l.soft)).child(t!("Añadido a la tarea"))));
        let at = if band { at } else { at.absolute().top_full().right_0().text_size(px(10.0)).line_height(px(10.0)).opacity(seen) };
        div().id(SharedString::from(format!("sent {key}"))).relative().w_full().flex().flex_col().items_end().gap(px(4.0)).pl(px(28.0))
            .on_hover(move |on, _, cx| over.update(cx, |s, cx| { s.0 = *on; cx.notify(); }))
            .child(under).child(at).children(confirm).into_any_element()
    }
    pub(crate) fn copy(&mut self, mark: &str, text: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        self.body.chimes.play(bruh_system::chime::Chime::Copy);
        let (mark, at) = (mark.to_owned(), Instant::now());
        self.parts.speech.copied.insert(mark.clone(), at);
        // The mark that says so stays 1.4 s.
        cx.spawn(async move |room, cx| {
            cx.background_executor().timer(Duration::from_millis(1400)).await;
            let _ = room.update(cx, |room, cx| if room.parts.speech.copied.get(&mark) == Some(&at) { room.parts.speech.copied.remove(&mark); cx.notify(); });
        }).detach();
        cx.notify();
    }

    /// What was said between the steps, and each stretch of them in one line that opens. `doing` is for the last one, while it is not
    /// over: its steps go up under it, and it folds where it is when something is said. Who wants it all in one line has one, and `took`
    /// is how long the whole answer did.
    pub(crate) fn passages(&mut self, owner: &str, parts: Vec<Passage>, author: &str, doing: Option<Doing>, took: Option<f64>, webs: &[bruh_core::webs::Web], window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let whole = self.in_one().then(|| Whole { writes: doing.as_ref().is_some_and(|d| d.writes), took });
        let parts = if whole.is_some() { speech::gathered(parts) } else { parts };
        let count = parts.len();
        let slides = speech::slides(parts.iter().flat_map(|p| match p { Passage::Work(steps) => steps.as_slice(), _ => &[] }));
        parts.into_iter().enumerate().map(|(i, p)| match p {
            Passage::Work(steps) => match doing.as_ref().filter(|_| i + 1 == count) {
                Some(d) => self.step_list(List { key: d.key.clone(), owner, steps: &steps, working: true, faced: false, doing: d.doing.clone(), shape: Some(d.shape), listed: true, quiet: true, open: d.open, since: d.since, whole, slides: &slides }, window, cx),
                None => self.step_list(List { key: String::new(), owner, steps: &steps, working: false, faced: false, doing: String::new(), shape: None, listed: true, quiet: true, open: false, since: None, whole, slides: &slides }, window, cx),
            },
            Passage::Compacted(s) => speech::compacted::line(&s.id, &s.detail, s.ended, window, cx).into_any_element(),
            Passage::Words(ref id, ref said) => {
                let key = format!("{owner}:t{id}");
                // Completed intermediate text uses the same block renderer as the final answer so tables, code and charts match.
                self.author(&format!("m{key}"), author, cx);
                crate::cards::sourced(said, &key, false, &[], (webs, false), window, cx)
            }
        }).collect()
    }
    pub(crate) fn author(&mut self, key: &str, name: &str, cx: &mut App) { self.parts.speech.pick().update(cx, |p, _| { p.authors.insert(key.to_owned().into(), name.to_owned()); }); }

    pub(crate) fn cite(&mut self, text: String, author: String, window: &mut Window, cx: &mut Context<Self>) {
        self.parts.speech.quote = Some(Quote { text, author });
        self.fields.text.update(cx, |f, cx| f.focus(window, cx));
        cx.notify();
    }
    fn read_aloud(&mut self, id: &str, text: &str) {
        if self.reading.as_deref() == Some(id) { self.body.voice().stop_reading() } else { self.body.voice().say(text.to_owned(), Some(id.to_owned())) }
    }
    /// «Más acciones»: what the Swift has, and under a line what Bruh Native adds.
    #[cfg(feature = "puppet")]
    pub(crate) fn more_at(&mut self, id: &str, at: Point<Pixels>, cx: &mut Context<Self>) { self.more(id, at, cx) }
    fn more(&mut self, id: &str, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(chat) = self.chat.clone() else { return };
        let (found, live) = self.desk.read(|s| (s.chat(&chat).and_then(|c| {
            let n = c.items.iter().position(|i| i.id == id)?;
            let asked = c.items[..n].iter().rev().find(|i| i.mine).cloned();
            Some((c.items[n].clone(), asked))
        }), s.live.contains_key(&chat)));
        let Some((item, asked)) = found else { return };
        let (_, author) = who(item.client, &item.model);
        let (text, fork, id) = (item.text.clone(), item.id.clone(), item.id.clone());
        let mut all = vec![Entry::Emoji(item.id.clone()), Entry::Line, Entry::row("reply", t!("Responder"), move |room, window, cx| room.cite(text.clone(), author.clone(), window, cx))];
        if let Some(asked) = &asked {
            let words = asked.text.clone();
            let posts = asked.posts.clone();
            let empty = self.fields.text.read(cx).value().is_empty() && !self.parts.social.has_pending();
            all.push(Entry::row("pencil", t!("Editar pregunta"), move |room, window, cx| {
                let (quote, words) = match Quote::unwrap(&words).or_else(|| crate::canvas::pointed_sent(&words)) { Some((q, rest)) => (Some(q), rest), None => (None, words.clone()) };
                room.parts.speech.quote = quote;
                room.parts.social.pending = posts.clone();
                let words = crate::pulls::field::back(room, &words);
                room.fields.text.update(cx, |f, cx| { f.set_value(words, window, cx); f.focus(window, cx); });
                cx.notify();
            }).enabled(empty && !live));
        }
        if !item.model.is_empty() {
            let model = item.model.clone();
            all.push(Entry::row("cpu", t!("Copiar modelo"), move |_, _, cx| crate::shortcuts::copy(model.clone(), cx)));
        }
        all.push(Entry::Line);
        all.push(Entry::row("git-fork", t!("Seguir por otra vía desde aquí"), move |room, window, cx| { if let Some(chat) = room.chat.clone() { room.fork_from(&chat, &fork, window, cx); } }));
        if let Some(asked) = asked {
            all.push(Entry::row("undo-2", t!("Volver aquí"), move |room, _, cx| { room.back = Some(asked.id.clone()); room.remeasure(); cx.notify(); }).enabled(!live));
        }
        if item.changes.as_ref().is_some_and(|c| c.undone && !c.mixed && code_changes(c).is_some()) {
            let chat = self.chat.clone().unwrap_or_default();
            all.push(Entry::row("redo-2", t!("Rehacer los cambios"), move |room, _, cx| room.undo_changes(&chat, &id, cx)));
        }
        self.menu(at, all, cx);
    }

    /// An answer (`AnswerRow`): who, what it used, what it said and, under the pointer, what to do with it.
    fn answer(&mut self, chat: &str, i: Item, last: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let (client, name) = who(i.client, &i.model);
        // The plan has a card of its own, so the words are only what was said besides.
        let plan = i.proposal.clone();
        let (mut parts, rest) = if plan.is_empty() { speech::split_item(&i) } else { let mut said = i.clone(); said.text = i.text.strip_suffix(plan.as_str()).unwrap_or(&i.text).trim_end().to_owned(); said.part = true; speech::split_item(&said) };
        speech::told_once(&mut parts, &crate::cards::given(&i));
        // What had not come out yet when it ended drains as before.
        let now = Instant::now();
        let mut shown = rest.clone();
        let mut coming = false;
        // A plan is a document that is handed over: written letter by letter outside its card, it would jump into it at the end.
        if !plan.is_empty() { self.parts.speech.reveals.remove(&i.id); }
        if let Some(r) = self.parts.speech.reveals.get_mut(&i.id) {
            r.step(now);
            if r.ready(now) { self.parts.speech.reveals.remove(&i.id); } else { (shown, coming) = (r.buffer.visible.clone(), true); }
        }
        let webs = crate::speech::webs::behind(&i.steps, &i.text, cx);
        let passages = self.passages(&i.id, parts, &name, None, Some(i.seconds).filter(|s| *s > 0.0), &webs, window, cx);
        let key = format!("m{}", i.id);
        self.author(&key, &name, cx);
        // The line of its work already says what it used, and opens to tell it step by step.
        let worked = i.steps.iter().any(|s| !matches!(s.kind, bruh_core::model::Kind::Thinking | bruh_core::model::Kind::Note));
        let source = if coming || worked { None } else { crate::links::answered(&i, cx) };
        // What it made in the project is handed over too, so a picture is seen here.
        let handed = crate::cards::given(&i);
        let words = (!shown.is_empty() || !handed.is_empty()).then(|| if coming { self.sourced(&key, &webs); self.reply(&key, &shown, Some(i.id.as_str()), window, cx).into_any_element() } else { crate::cards::sourced(&rest, &i.id, i.failed, &handed, (&webs, !i.part), window, cx) });
        if self.parts.speech.reveals.get(&i.id).is_some_and(|r| r.busy(now)) { bruh_ui::beat::step(window, cx); }

        let copy_mark = format!("c{}", i.id);
        let copied = self.parts.speech.copied.contains_key(&copy_mark);
        let reading = self.reading.as_ref() == Some(&i.id);
        let keep = !coming && (last || copied || reading);
        let (state, seen) = offered(&key, keep || (last && self.parts.speech.hover), window, cx);
        // What was cut by something added is not an answer yet: what is done with one comes under the last.
        let actions = (!coming && !i.part).then(|| {
            let (copy, mark, aloud, read, more) = (i.text.clone(), copy_mark.clone(), i.text.clone(), i.id.clone(), i.id.clone());
            let (tip_read, tip_share, tip_more) = (format!("l{}", i.id), format!("s{}", i.id), format!("f{}", i.id));
            let shared = i.text.clone();
            let (tip_reply, tip_react, answered, named, felt) = (format!("r{}", i.id), format!("e{}", i.id), i.text.clone(), name.clone(), i.id.clone());
            div().flex().items_center().gap(px(2.0)).ml(px(-6.0)).relative().top(px((1.0 - seen) * 3.0)).opacity(seen)
                .child(tip(copy_mark.clone(), if copied { t!("Copiado") } else { t!("Copiar") }).edge(Edge::Leading).child(action(copy_mark.into(), if copied { "check" } else { "copy" }, copied, cx).on_click(cx.listener(move |room, _, _, cx| room.copy(&mark, &copy, cx)))))
                .child(tip(tip_reply.clone(), t!("Responder")).child(action(tip_reply.into(), "reply", false, cx).on_click(cx.listener(move |room, _, window, cx| room.cite(answered.clone(), named.clone(), window, cx)))))
                .child(tip(tip_react.clone(), t!("Reaccionar")).child(action(tip_react.into(), "face-slightly-smiling", false, cx).on_click(cx.listener(move |room, e: &ClickEvent, _, cx| room.react_at(&felt, e.position(), cx)))))
                .child(tip(tip_read.clone(), if reading { t!("Detener lectura") } else { t!("Escuchar") }).child(action(tip_read.into(), if reading { "circle-stop" } else { "volume-2" }, false, cx).on_click(cx.listener(move |room, _, _, _| room.read_aloud(&read, &aloud)))))
                // The share sheet of the system. Windows has no equal one to call from here.
                .when(cfg!(target_os = "macos"), |d| d.child(tip(tip_share.clone(), t!("Compartir")).child(action(tip_share.into(), "share", false, cx).on_click(move |e: &ClickEvent, window, _| {
                    #[cfg(target_os = "macos")]
                    brand::share(&shared, e.position(), window);
                    #[cfg(not(target_os = "macos"))]
                    let _ = (&shared, e, window);
                }))))
                .child(tip(tip_more.clone(), t!("Más acciones")).child(action(tip_more.into(), "ellipsis", false, cx).on_click(cx.listener(move |room, e: &ClickEvent, _, cx| room.more(&more, e.position(), cx)))))
                .children(tokens(&i, &l))
                // Whoever signs with their face has it beside their name.
                .when(i.agent.is_empty(), |d| d.child(crate::speech::hour::mark(i.created, &l).pl(px(6.0))))
        });
        let (copy, cite, author, aloud, read, mark) = (i.text.clone(), i.text.clone(), name.clone(), i.text.clone(), i.id.clone(), format!("c{}", i.id));
        let rest_column = words.map(|w| div().w_full().flex().flex_col().gap(px(5.0)).children(source).child(div().w_full().when(i.failed, |d| d.text_color(l.bad)).child(w)));
        div().id(SharedString::from(format!("row {key}"))).w_full().flex().flex_col().gap(px(7.0)).px(px(4.0))
            .on_hover(move |on, _, cx| state.update(cx, |s, cx| { s.0 = *on; cx.notify(); }))
            .on_mouse_down(MouseButton::Right, cx.listener(move |room, e: &MouseDownEvent, _, cx| {
                let (copy, cite, author, aloud, read, mark, reading) = (copy.clone(), cite.clone(), author.clone(), aloud.clone(), read.clone(), mark.clone(), room.reading.as_ref() == Some(&read));
                room.menu(e.position, vec![
                    Entry::Emoji(read.clone()), Entry::Line,
                    Entry::row("copy", t!("Copiar"), move |room, _, cx| room.copy(&mark, &copy, cx)),
                    Entry::row("reply", t!("Responder"), move |room, window, cx| room.cite(cite.clone(), author.clone(), window, cx)),
                    Entry::row(if reading { "circle-stop" } else { "volume-2" }, if reading { t!("Detener lectura") } else { t!("Escuchar") }, move |room, _, _| room.read_aloud(&read, &aloud)),
                ], cx);
            }))
            .child(if i.agent.is_empty() { byline(client, name).into_any_element() } else { crate::crew::helpers::byline(self, &i.agent, client.unwrap_or(bruh_core::model::Client::Claude), &i.model, i.created, window, cx).into_any_element() })
            .when(!i.quick.is_empty(), |d| d.child(self.quick_notes(&i.id, &i.quick, cx)))
            .when(!i.helpers.is_empty(), |d| d.child(crate::crew::helpers::chips(&i.helpers, cx)))
            .children(i.reply.as_ref().map(|r| {
                let (here, to, text) = (i.id.clone(), r.to.clone(), r.text.clone());
                div().w_full().flex().child(replies::piece(SharedString::from(format!("piece {key}")), r.author.clone(), &r.text, l.ink, true).on_click(cx.listener(move |room, _, _, cx| room.go_to_piece(&here, &to, &text, cx))))
            }))
            .children(passages)
            .children(rest_column)
            .children(replies::pills(&i, None, cx))
            .when_some(i.changes.as_ref().filter(|_| !coming).and_then(code_changes), |d, c| d.child(self.changes_card(chat, &i.id, c, cx)))
            .when(!coming && !plan.is_empty(), |d| { let waits = i.plan && last && !self.desk.read(|s| s.live.contains_key(chat)); d.child(self.proposal(&i, waits, window, cx)) })
            .children(if coming { None } else { crate::outputs::proposed::cards(self, chat, &i, cx) })
            .children(if coming { None } else { crate::threads::cards(self, chat, &i.offers, window, cx) })
            .children(actions)
            .into_any_element()
    }

    /// The plan it handed in, whole, with what can be done with it (`docs/generated-ui.md`).
    fn proposal(&mut self, i: &Item, waits: bool, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let l = Look::of(cx);
        let mark = format!("p{}", i.id);
        let (copied, text, key) = (self.parts.speech.copied.contains_key(&mark), i.proposal.clone(), mark.clone());
        let head = div().h(px(34.0)).pl(px(12.0)).pr(px(6.0)).flex().items_center().gap(px(7.0)).border_b_1().border_color(l.ink.opacity(0.08))
            .child(glyph("clipboard-list", 16.0, l.soft)).child(div().flex_1().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(t!("Plan")))
            .child(tip(mark.clone(), if copied { t!("Copiado") } else { t!("Copiar el plan") }).child(action(mark.into(), if copied { "check" } else { "copy" }, copied, cx).on_click(cx.listener(move |room, _, _, cx| room.copy(&key, &text, cx)))));
        let body = crate::cards::answer(&i.proposal, &format!("{}:plan", i.id), false, &[], window, cx);
        div().w_full().rounded(px(12.0)).bg(l.ink.opacity(0.03)).border_1().border_color(l.ink.opacity(0.11)).flex().flex_col()
            .child(head).child(div().w_full().px(px(14.0)).py(px(12.0)).child(body))
            .when(waits, |d| d.child(div().px(px(12.0)).py(px(9.0)).border_t_1().border_color(l.ink.opacity(0.08)).child(accept(&i.id, cx))))
    }
    /// `place` is the conversation the answer is in, or the agents' key with the one that gave it.
    pub(crate) fn undo_changes(&mut self, place: &str, item: &str, cx: &mut Context<Self>) {
        let (id, item) = (place.to_owned(), item.to_owned());
        (self.parts.speech.asking_undo, self.parts.speech.undoing) = (None, Some(item.clone()));
        self.parts.speech.undo_failed.remove(&item);
        let desk = self.desk.clone();
        cx.spawn(async move |this, cx| {
            let (at, answer) = (id.clone(), item.clone());
            let done = cx.background_executor().spawn(async move { let done = desk.undo(&at, &answer); desk.look(&at); done }).await;
            // Why it could not be done is said in its own card.
            let _ = this.update(cx, |room, cx| {
                room.parts.speech.undoing = None;
                match done { Ok(_) => room.body.chimes.play(bruh_system::chime::Chime::Undo), Err(why) => { room.parts.speech.undo_failed.insert(item, why); } }
                room.remeasure();
                cx.notify();
            });
        }).detach();
        self.remeasure();
        cx.notify();
    }
    fn see_changes(&mut self, item: &str, path: Option<&str>, cx: &mut Context<Self>) { crate::review::open(self, Some(item.to_owned()), path.map(str::to_owned), cx); }
    /// What an answer left in the project (`ChangesCard`). Each file opens its changes.
    pub(crate) fn changes_card(&mut self, place: &str, item: &str, c: Changes, cx: &mut Context<Self>) -> AnyElement {
        const SHORT: usize = 4;
        let l = Look::of(cx);
        let open_key = format!("changes {item}");
        let open = self.parts.speech.opened.contains(&open_key);
        let asking = self.parts.speech.asking_undo.as_deref() == Some(item);
        let busy = self.desk.working_in(std::path::Path::new(&c.folder)) || (!place.starts_with(bruh_core::crew::ASKS) && self.live());
        let files = c.files.len();
        let shown = if open { files.min(60) } else if files == SHORT + 1 { SHORT + 1 } else { files.min(SHORT) };
        let (undo, ask, from) = (item.to_owned(), item.to_owned(), place.to_owned());
        let review = item.to_owned();
        // Folded, only how much changed is left.
        let fold_key = format!("folded {item}");
        let folded = self.parts.speech.opened.contains(&fold_key);
        let mut head = div().id(SharedString::from(format!("head {item}"))).h(px(36.0)).pl(px(9.0)).pr(px(8.0)).flex().items_center().gap(px(8.0)).cursor_pointer()
            .aria_label(if folded { t!("Ver los archivos") } else { t!("Plegar los archivos") })
            .on_click(cx.listener(move |room, _, _, cx| { if !room.parts.speech.opened.remove(&fold_key) { room.parts.speech.opened.insert(fold_key.clone()); } room.remeasure(); cx.notify(); }))
            .child(Chevron::new(format!("changes {item}"), !folded))
            .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(if files == 1 { t!("1 archivo modificado").to_owned() } else { tf!("{files} archivos modificados", files = files) }))
            .when(!asking, |d| d.child(count(c.added(), c.removed(), cx)))
            .child(div().flex_1().min_w(px(4.0)));
        let working = self.parts.speech.undoing.as_deref() == Some(item);
        let failed = self.parts.speech.undo_failed.get(item).cloned();
        head = if working {
            head.child(bruh_ui::components::Spinner::new(l.soft).sized(12.0, 1.5).track(l.ink.opacity(0.1)))
        } else if c.undone {
            head.child(div().text_color(l.soft).child(t!("Deshecho")))
        } else if asking {
            head.child(word(format!("no {item}"), t!("No"), l.soft, false).on_click(cx.listener(|room, _, _, cx| { room.parts.speech.asking_undo = None; cx.notify(); })))
                .child(word(format!("yes {item}"), t!("Sí, deshacer"), l.wait, false).on_click(cx.listener(move |room, _, _, cx| room.undo_changes(&from, &undo, cx))))
        } else {
            let back = SharedString::from(format!("z{item}"));
            let button = tap(back.clone(), move |p, _, _| div().size(px(22.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.08 * p.light)).opacity(if busy { 0.4 } else { 1.0 }).child(glyph("undo-2", 14.0 * p.scale, l.soft))).size(px(22.0))
                .on_click(cx.listener(move |room, _, _, cx| { if !busy { room.parts.speech.asking_undo = Some(ask.clone()); cx.notify(); } }));
            let see = tap(SharedString::from(format!("y{item}")), move |p, _, _| div().h(px(22.0 * p.scale)).px(px(10.0)).flex().items_center().rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.09 + 0.05 * p.light)).font_weight(FontWeight::MEDIUM).child(t!("Revisar"))).h(px(22.0))
                .on_click(cx.listener(move |room, _, _, cx| room.see_changes(&review, None, cx)));
            head.when(!c.mixed, |d| d.child(tip(back.clone(), if busy { t!("Tarea en curso") } else { t!("Deshacer estos cambios") }).edge(Edge::Trailing).child(button)))
                .child(tip(format!("y{item}"), t!("Ver los cambios")).keys(crate::hotkeys::label(crate::hotkeys::Act::Changes)).edge(Edge::Trailing).child(see))
        };
        let list = c.files.iter().take(shown).enumerate().map(|(n, f)| {
            let (path, item) = (f.path.clone(), item.to_owned());
            let name = name_of(&f.path);
            let folder = f.path.strip_suffix(&name).map(|s| s.trim_end_matches(['/', '\\']).to_owned()).unwrap_or_default();
            let group = SharedString::from(format!("file {item} {n}"));
            let back = c.undone || c.back.contains(&f.path);
            let (kind, at) = (f.kind.clone(), std::path::Path::new(&c.folder).join(&f.path));
            // Inside of the card and with the corners it leaves: what lights never reaches its edge.
            div().id(group.clone()).group(group.clone()).h(px(28.0)).mx(px(4.0)).px(px(7.0)).rounded(crate::look::corner::ROW).flex().items_center().gap(px(6.0)).hover(|s| s.bg(l.ink.opacity(0.06)))
                .opacity(if back { 0.6 } else { 1.0 })
                .child(brand::badge(&f.path, 15.0, cx))
                .child(div().flex_none().max_w(relative(0.6)).truncate().font_weight(FontWeight::MEDIUM).when(back || kind == "D", |d| d.line_through()).child(name))
                .child(div().min_w_0().truncate().text_color(l.soft).child(folder))
                .when(back, |d| d.child(div().flex_none().text_color(l.soft).child(t!("Deshecho"))))
                .when(!back && kind == "A", |d| d.child(div().flex_none().text_color(l.good).child(t!("Nuevo"))))
                .when(!back && kind == "D", |d| d.child(div().flex_none().text_color(l.bad).child(t!("Borrado"))))
                .child(div().flex_1().min_w(px(4.0)))
                .child(count(f.added, f.removed, cx))
                .says(tf!("Ver los cambios de {}", f.path), "")
                .on_click(cx.listener(move |room, _, _, cx| room.see_changes(&item, Some(&path), cx)))
                .on_mouse_down(MouseButton::Right, cx.listener(move |_, e: &MouseDownEvent, window, cx| {
                    let at = at.clone();
                    let show = crate::typing::menu::Entry::row(if cfg!(windows) { t!("Mostrar en el Explorador") } else { t!("Mostrar en Finder") }, move |_, cx| cx.reveal_path(&at)).icon("folder-open");
                    crate::typing::menu::open(vec![show], Bounds::new(e.position, gpui::size(px(1.0), px(1.0))), true, window, cx);
                }))
        }).collect::<Vec<_>>();
        let more = (files > shown || open).then(|| {
            let (key, rest) = (open_key.clone(), files - shown);
            let words = if open { t!("Ver menos").to_owned() } else { tf!("Ver {rest} más", rest = rest) };
            // Past what the card holds, the rest is seen in the review.
            let (all, item) = (!open && files > 60, item.to_owned());
            div().id(SharedString::from(open_key.clone())).h(px(26.0)).px(px(11.0)).flex().items_center().text_color(l.soft).child(words)
                .on_click(cx.listener(move |room, _, _, cx| { if all { return room.see_changes(&item, None, cx); } if !room.parts.speech.opened.remove(&key) { room.parts.speech.opened.insert(key.clone()); } room.remeasure(); cx.notify(); }))
        });
        div().w_full().flex().flex_col().rounded(px(14.0)).overflow_hidden().bg(l.ink.opacity(0.045)).border_1().border_color(l.ink.opacity(0.07)).text_size(px(12.0))
            .child(crate::feel::stir(SharedString::from(format!("head {item}")), head))
            .when(c.mixed && !folded, |d| d.child(div().px(px(11.0)).pb(px(7.0)).text_color(l.wait).child(if c.own { t!("Otra conversación trabajó a la vez aquí: estos archivos pueden llevar también cambios suyos.") } else { t!("Otra conversación trabajó a la vez aquí, así que no sé de quién es cada cambio.") })))
            .children(failed.map(|why| div().px(px(11.0)).pb(px(7.0)).text_color(l.wait).child(why)))
            .child(drawer(SharedString::from(format!("files {item}")), !folded, move |_, _| div().w_full().child(div().h(px(1.0)).bg(l.ink.opacity(0.06))).child(div().py(px(4.0)).flex().flex_col().children(list).children(more)).into_any_element()))
            .into_any_element()
    }

    /// The turn at work: what it has said so far, the line that waits and what it asks. Nothing when there is none.
    pub(crate) fn working(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let live = speech::playing(self, id);
        let (asks, engine) = self.desk.read(|s| (s.approvals.iter().filter(|a| crate::crew::asked_in(s, a, id)).cloned().collect::<Vec<_>>(), s.live.get(id).map(|l| l.engine.clone()).or_else(|| s.chat(id).map(|c| c.engine.clone())).unwrap_or_default()));
        let mut all: Vec<AnyElement> = vec![];
        // Part of it can become a message while it goes on: what is left is another thing.
        let turn = live.as_ref().map(|l| format!("{} {}", l.turn, self.desk.read(|s| s.chat(id).map_or(0, |c| c.items.len()))));
        if let Some(live) = live {
            let t = self.entrance(&live.turn, window, cx);
            let (parts, rest) = split(&live.steps, &live.draft, true);
            // With all in one line, what may be only a word before the next step waits there until it is known.
            let one = self.in_one();
            let worked = parts.iter().any(|p| matches!(p, Passage::Work(_)));
            let waits = one && !rest.is_empty() && !speech::answers(&rest);
            let word = if waits && worked { Some(speech::sentence(&rest)) } else { None };
            let written = !rest.is_empty() && word.is_none();
            let began = match parts.last() { Some(Passage::Work(steps)) if rest.is_empty() => steps.first().map(|s| s.began), _ => None };
            // Its time is the one of what it does: with an answer being written, or a question waiting for you, there is none.
            let since = if one && asks.is_empty() { Some(live.started) } else if !rest.is_empty() || !asks.is_empty() { None } else { Some(began.unwrap_or(live.started)) };
            let now = Instant::now();
            let shown = match self.parts.speech.reveals.get_mut(&live.turn) { _ if waits => String::new(), Some(r) => { r.step(now); r.buffer.visible.clone() } None => rest };
            let webs = crate::speech::webs::behind(&live.steps, &live.draft, cx);
            let phase = live.phase.trim_matches(['…', ' ']);
            let doing = if !asks.is_empty() { t!("Esperando tu respuesta").into() } else if !phase.is_empty() && phase != "Pensando" && phase != t!("Pensando") { phase.to_owned() } else if !written { t!("Pensando").into() } else { t!("Escribiendo la respuesta").into() };
            // The step of the plan says more than the word for what it does, but not that it stopped to leave room.
            let doing = if live.compacting { doing } else { self.desk.read(|s| s.todos.get(id).and_then(|l| l.iter().find(|t| t.state == bruh_core::todo::Stage::Doing)).map(|t| t.text.clone())).unwrap_or(doing) };
            let doing = word.flatten().filter(|_| asks.is_empty() && !live.compacting).unwrap_or(doing);
            let shape = crate::speech::matrix::Shape::from_activity(&live.steps, if written { &live.draft } else { "" }, &doing, live.compacting, !asks.is_empty());
            // Its client asking again is all there is to know meanwhile.
            let doing = self.desk.read(|s| s.live.get(id).filter(|l| asks.is_empty() && !l.trying.is_empty()).map(|l| l.trying.trim_end_matches('…').to_owned())).unwrap_or(doing);
            let doing = Doing { key: format!("{}:wait", live.turn), doing, shape, open: self.body.prefs.on("verbose", false), since, writes: one && !shown.is_empty() };
            let (client, name) = if engine.model.is_empty() { (Some(engine.client), engine.client.name().to_owned()) } else { who(Some(engine.client), &engine.model) };
            // What it does now is told by the line of its steps, where they are; with none yet, or while it writes, by one of its own.
            let stretch = if one { worked } else { shown.is_empty() && matches!(parts.last(), Some(Passage::Work(_))) };
            let mut column = self.passages(&live.turn, parts, &name, stretch.then(|| doing.clone()), None, &webs, window, cx);
            let key = format!("w{}", live.turn);
            self.author(&key, &name, cx);
            if !shown.is_empty() { self.sourced(&key, &webs); column.push(self.reply(&key, &shown, Some(&live.turn), window, cx)); }
            if !stretch { column.push(self.step_list(List { key: doing.key, owner: &live.turn, steps: &[], working: true, faced: false, doing: doing.doing, shape: Some(shape), listed: false, quiet: true, open: false, since, whole: None, slides: &Default::default() }, window, cx)); }
            all.push(div().relative().top(px((1.0 - t) * 12.0)).opacity(t).w_full().flex().flex_col().gap(px(7.0)).px(px(4.0)).child(byline(client, name)).children(column).into_any_element());
            // What it has handed over so far, small.
            // The pictures among it are already where they were shown.
            let handed: Vec<String> = self.desk.read(|s| s.handed.get(id).cloned().unwrap_or_default()).into_iter().filter(|f| !live.steps.iter().flat_map(|s| &s.pictures).any(|p| p.path == *f)).collect();
            let offers = self.desk.read(|s| s.offers.get(id).cloned().unwrap_or_default());
            all.extend(crate::threads::cards(self, id, &offers, window, cx).map(|w| div().w_full().px(px(4.0)).opacity(t).child(w).into_any_element()));
            all.extend(crate::cards::work(&handed, cx).map(|w| div().w_full().px(px(4.0)).opacity(t).child(w).into_any_element()));
            if !waits && self.parts.speech.reveals.get(&live.turn).is_some_and(|r| r.busy(now)) { bruh_ui::beat::step(window, cx); }
        }
        for a in asks {
            // It comes from below.
            let t = self.entrance(&a.id, window, cx);
            all.push(div().relative().top(px((1.0 - t) * 12.0)).opacity(t).child(self.asks(&a, window, cx)).into_any_element());
        }
        all.extend(crate::crew::helpers::progress(self, id, window, cx));
        // And what was answered fades where it was.
        let leaving: Vec<(Approval, Instant)> = self.parts.speech.leaving.iter().filter(|(a, at)| a.chat == id && at.elapsed().as_millis() < 200).cloned().collect();
        for (a, at) in leaving {
            if cx.reduce_motion() { break; }
            window.request_animation_frame();
            let t = ease_out((at.elapsed().as_secs_f32() / 0.2).min(1.0));
            all.push(div().relative().opacity(1.0 - t).child(self.asks(&a, window, cx)).child(div().absolute().inset_0().occlude()).into_any_element());
        }
        // What was written while he works: quick read-only answers, what goes into the task (with parallel quick ack), and what waits for the end.
        let (adding, queue, quick) = self.desk.read(|s| (
            s.adding.get(id).cloned().unwrap_or_default(),
            s.queue.get(id).cloned().unwrap_or_default(),
            s.quick.get(id).cloned().unwrap_or_default(),
        ));
        let held_ids: std::collections::HashSet<&str> = adding.iter().chain(&queue).map(|e| e.id.as_str()).collect();
        for q in quick.iter().filter(|q| q.kind == bruh_core::quick::QuickKind::Answer && !held_ids.contains(q.extra_id.as_str())) {
            all.push(quick_card(id, q, cx));
        }
        for one in adding {
            let ack = quick.iter().find(|q| q.extra_id == one.id);
            all.push(held(id, one, None, false, true, t!("Lo leerá en el siguiente paso"), ack, cx));
        }
        // With nothing at work it was kept because the one before could not finish: it can be sent whenever the user wants.
        let (live, dry) = self.desk.read(|s| (s.live.contains_key(id), s.chat(id).and_then(|c| c.items.iter().rev().find(|i| !i.mine && !i.auto)).is_some_and(|i| i.halted)));
        let count = queue.len();
        for (n, one) in queue.into_iter().enumerate() {
            let now = !live || self.desk.may_go(id, &one);
            let ack = quick.iter().find(|q| q.extra_id == one.id);
            let status = if live { t!("Se envía al terminar") } else if dry { t!("Se envía cuando haya un modelo con cuota") } else { t!("En espera: la tarea anterior falló") };
            all.push(held(id, one, Some((n > 0, n + 1 < count)), now, live, status, ack, cx));
        }
        all.extend(crate::waits::claimed(self, id, cx));
        all.extend(crate::waits::waiting(self, id, window, cx));
        if all.is_empty() { return self.cold_line(id, cx); }
        let all = div().w_full().flex().flex_col().gap(px(10.0)).children(all).into_any_element();
        Some(match turn { Some(turn) => self.steady(id, &turn, all, cx).into_any_element(), None => all })
    }

    /// Back in a long conversation that nobody used for a while: going on reads all of it again, and it can be summed up before. Only
    /// where nothing else is said, and closed it does not come back.
    fn cold_line(&mut self, id: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let used = self.desk.read(|s| s.chat(id).and_then(|c| bruh_core::compact::cold(c, bruh_core::model::now())))?;
        let l = Look::of(cx);
        let (chat, shut) = (id.to_owned(), id.to_owned());
        let key = SharedString::from(format!("cold-shut {id}"));
        Some(div().w_full().flex().flex_wrap().items_center().gap(px(8.0)).px(px(4.0)).py(px(4.0))
            .child(div().min_w_0().flex().items_center().gap(px(7.0)).child(glyph("fold-vertical", 14.0, l.soft)).child(div().min_w_0().text_size(px(12.5)).line_height(px(17.0)).text_color(l.soft).child(tf!("Seguir aquí volverá a leer {} mil tokens.", used / 1000))))
            .child(button(SharedString::from(format!("cold {id}")), t!("Compactar"), false, cx).on_click(cx.listener(move |room, _, _, cx| { let done = room.desk.compact(&chat); room.say(done, cx); cx.notify(); })))
            .child(tip("tip cold-shut", t!("Cerrar")).child(tap(key, move |p, _, _| div().size(px(18.0)).relative().flex().items_center().justify_center().child(glyph("x", 12.0 * p.scale, l.soft)).child(crate::typing::controls::glow(p, l.ink))).size(px(18.0)).flex_none().aria_label(t!("Cerrar"))
                .on_click(cx.listener(move |room, _, _, cx| { room.desk.edit(&shut, |c| c.hushed = true); cx.notify(); }))))
            .into_any_element())
    }

    /// Collapsible summary of read-only quick checks that completed while this turn was running.
    fn quick_notes(&mut self, item_id: &str, notes: &[bruh_core::model::QuickNote], cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let key = format!("quick-notes {item_id}");
        let open = self.parts.speech.opened.contains(&key);
        let count = notes.len();
        let label = if count == 1 { t!("1 consulta rápida durante el turno").to_owned() } else { tf!("{} consultas rápidas durante el turno", count) };
        let toggle = key.clone();
        let chev_id = format!("qc {item_id}");
        let head = tap(SharedString::from(format!("qhead {item_id}")), move |p, _, _| {
            div().flex().items_center().gap(px(6.0)).py(px(2.0)).text_size(px(11.5)).line_height(px(15.0)).font_weight(FontWeight::MEDIUM)
                .text_color(if p.light > 0.0 { l.ink } else { l.soft })
                .child(glyph("zap", 13.0, l.soft))
                .child(label.clone())
                .child(speech::chevron(chev_id.clone(), open, 9.5, l.soft, -90.0, 0.0))
        }).on_click(cx.listener(move |room, _, _, cx| {
            if !room.parts.speech.opened.remove(&toggle) { room.parts.speech.opened.insert(toggle.clone()); }
            room.remeasure();
            cx.notify();
        }));
        let rows: Vec<AnyElement> = notes.iter().enumerate().map(|(idx, n)| {
            let author = match n.client {
                Some(c) => who(Some(c), &n.model).1,
                None => t!("Resumen en vivo").to_owned(),
            };
            div().w_full().flex().flex_col().gap(px(4.0)).px(px(10.0)).py(px(8.0))
                .when(idx > 0, |d| d.border_t_1().border_color(l.ink.opacity(0.07)))
                .child(div().text_size(px(11.5)).line_height(px(15.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(format!("“{}”", n.question)))
                .child(div().flex().items_center().gap(px(5.0)).text_size(px(11.0)).line_height(px(14.0)).text_color(l.soft)
                    .child(if n.client.is_some() { brand::maker(n.client, &n.model, 12.0).into_any_element() } else { glyph("zap", 12.0, l.soft).into_any_element() })
                    .child(author))
                .child(div().text_size(px(12.5)).line_height(px(17.5)).text_color(l.ink).child(n.answer.clone()))
                .into_any_element()
        }).collect();
        div().w_full().flex().flex_col().child(head)
            .child(drawer(SharedString::from(format!("qdrawer {item_id}")), open, move |_, _| {
                div().w_full().pt(px(4.0)).child(
                    div().w_full().flex().flex_col().rounded(px(10.0)).overflow_hidden().bg(l.ink.opacity(0.028)).border_1().border_color(l.ink.opacity(0.08)).children(rows)
                ).into_any_element()
            })).into_any_element()
    }
}
/// Live mid-turn quick exchange shown while the main agent works, without interrupting it.
fn quick_card(chat: &str, q: &bruh_core::quick::QuickReply, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let author = match q.client {
        Some(c) => Some(who(Some(c), &q.model).1),
        None if q.pending => None,
        None => Some(t!("Resumen en vivo").to_owned()),
    };
    let can_promote = !q.pending && q.kind == bruh_core::quick::QuickKind::Answer;
    let promote = can_promote.then(|| {
        let (chat, qid) = (chat.to_owned(), q.id.clone());
        tap(SharedString::from(format!("qpromote {}", q.id)), move |p, _, _| {
            div().h(px(21.0)).px(px(7.0)).flex().items_center().gap(px(4.0)).rounded(crate::look::corner::SMALL)
                .bg(l.ink.opacity(0.05 + 0.06 * p.light)).text_size(px(10.5)).line_height(px(13.0)).font_weight(FontWeight::MEDIUM)
                .text_color(if p.light > 0.0 { l.ink } else { l.soft })
                .child(glyph("corner-down-right", 12.0, l.soft))
                .child(t!("Pasar a la tarea"))
        }).on_click(cx.listener(move |room, _, _, cx| {
            room.desk.promote_quick(&chat, &qid);
            cx.notify();
        }))
    });
    let body: AnyElement = if q.pending && q.answer.is_empty() {
        speech::shimmer(t!("Respondiendo…").to_owned()).into_any_element()
    } else {
        div().text_color(l.ink).child(q.answer.clone()).into_any_element()
    };
    let question = div().w_full().pl(px(28.0)).flex().flex_col().items_end().child(
        div().min_w_0().max_w_full().px(px(13.0)).py(px(10.0)).rounded(px(18.0)).bg(l.ink.opacity(0.07)).text_size(px(14.0)).line_height(px(19.0)).child(q.question.clone())
    );
    let head = div().w_full().flex().items_center().gap(px(6.0)).text_size(px(12.0)).line_height(px(19.0))
        .children(author.map(|name| div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(name))).child(div().flex_1()).children(promote);
    div().w_full().flex().flex_col().gap(px(10.0)).child(question).child(aloud(q, Some(head), body, &l)).into_any_element()
}
/// What is answered without stopping the work: on the side of who answers, in words and with no box, as any other answer.
fn aloud(q: &bruh_core::quick::QuickReply, head: Option<Div>, body: AnyElement, l: &Look) -> Div {
    let sign = if q.client.is_some() { brand::maker(q.client, &q.model, 14.0).into_any_element() } else { glyph("zap", 14.0, l.soft).into_any_element() };
    div().w_full().px(px(4.0)).flex().items_start().gap(px(8.0))
        .child(div().h(px(19.0)).flex_none().flex().items_center().child(sign))
        .child(div().flex_1().min_w_0().flex().flex_col().text_size(px(13.0)).line_height(px(19.0)).text_color(l.soft).children(head).child(body))
}
/// Something said and not read yet. It `waits` for the end, where it can be changed, taken out, moved to where there is a place, before
/// or after, or, when it `may`, sent now; if not, it is already on its way, optionally accompanied by an instant mid-turn acknowledgment.
fn held(chat: &str, one: Extra, waits: Option<(bool, bool)>, may: bool, live: bool, status: &'static str, ack: Option<&bruh_core::quick::QuickReply>, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let words = match Quote::unwrap(&one.text).or_else(|| crate::canvas::pointed_sent(&one.text)) { Some((q, rest)) => if rest.is_empty() { q.text } else { rest }, None => one.text.clone() };
    let key = one.id.clone();
    let button = move |what: &str, sign: &'static str, side: f32, says: &'static str| {
        let key = SharedString::from(format!("{what} {key}"));
        (key.clone(), says, tap(key, move |p, _, _| div().size(px(18.0)).relative().flex().items_center().justify_center().child(glyph(sign, side * p.scale, l.soft)).child(crate::typing::controls::glow(p, l.ink))).size(px(18.0)).flex_none().aria_label(says))
    };
    let mut tools: Vec<AnyElement> = vec![];
    if let Some((before, after)) = waits {
        for (there, what, sign, says, up) in [(before, "up", "chevron-up", t!("Subir en la cola"), true), (after, "down", "chevron-down", t!("Bajar en la cola"), false)] {
            if !there { continue; }
            let (chat, id) = (chat.to_owned(), one.id.clone());
            let (key, says, face) = button(what, sign, 14.0, says);
            tools.push(tip(format!("tip {key}"), says).child(face.on_click(cx.listener(move |room, _, _, cx| { room.desk.move_queued(&chat, &id, up); cx.notify(); }))).into_any_element());
        }
        if may {
            let (chat, id) = (chat.to_owned(), one.id.clone());
            let (key, says, face) = button("now", "corner-down-right", 14.0, if live { t!("Añadir a la tarea") } else { t!("Enviar") });
            tools.push(tip(format!("tip {key}"), says).child(face.on_click(cx.listener(move |room, _, _, cx| { room.desk.send_now(&chat, &id); cx.notify(); }))).into_any_element());
        }
        let (place, id) = (chat.to_owned(), one.id.clone());
        let (key, says, face) = button("change", "pencil", 14.0, t!("Editar"));
        tools.push(tip(format!("tip {key}"), says).child(face.on_click(cx.listener(move |room, _, window, cx| if let Some(one) = room.desk.unqueue(&place, &id) { room.rewrite(vec![one], window, cx) }))).into_any_element());
        let (chat, id) = (chat.to_owned(), one.id.clone());
        let (key, says, face) = button("unqueue", "x", 12.0, t!("Quitar de la cola"));
        tools.push(tip(format!("tip {key}"), says).edge(Edge::Trailing).child(face.on_click(cx.listener(move |room, _, _, cx| { room.desk.unqueue(&chat, &id); cx.notify(); }))).into_any_element());
    }
    let waits = waits.is_some();
    let ground = if waits { Hsla::from(rgb(0x0A84FF)).opacity(0.18) } else { l.ink.opacity(0.05) };
    let message = div().id("queued-message").min_w_0().flex_1().flex().items_start().gap(px(7.0))
        // The sign stays by the first line, however many there are.
        .child(div().h(px(19.0)).flex_none().flex().items_center().gap(px(6.0)).child(glyph(if waits { "clock" } else { "corner-down-right" }, 15.0, l.soft)).when(!one.files.is_empty(), |d| d.child(glyph("paperclip", 14.0, l.soft))))
        .child(div().min_w_0().flex_1().line_clamp(3).when(!waits, |d| d.text_color(l.soft)).child(words))
        .says(status, "");
    // The bubble of what is sent, held to the width of the column: without it a long line goes out by the left.
    let pill = div().id(SharedString::from(format!("held {}", one.id))).min_w_0().max_w_full().flex().items_start().gap(px(7.0)).px(px(13.0)).py(px(10.0)).rounded(px(18.0)).bg(ground).text_size(px(14.0)).line_height(px(19.0))
        .child(message)
        .when(!tools.is_empty(), |d| d.child(div().flex_none().h(px(19.0)).flex().items_center().gap(px(2.0)).mr(px(-5.0)).children(tools)));
    let held = div().w_full().pl(px(28.0)).flex().flex_col().items_end().child(pill);
    let answer = ack.map(|q| {
        let body: AnyElement = if q.pending && q.answer.is_empty() { speech::shimmer(t!("Anotando…").to_owned()).into_any_element() } else { div().child(q.answer.clone()).into_any_element() };
        aloud(q, None, body, &l)
    });
    div().w_full().flex().flex_col().gap(px(10.0)).child(held).children(answer).into_any_element()
}
/// Says that the conversation is of one project (`ProjectNotice`).
pub(crate) fn project_notice(path: &str, cx: &App) -> Div {
    let l = Look::of(cx);
    div().flex().items_center().gap(px(6.0)).text_size(px(11.5)).line_height(px(14.0)).text_color(l.soft).child(glyph("folder", 14.0, l.ink))
        .child(div().flex().min_w_0().whitespace_nowrap().child(t!("Este chat trabaja solo en ")).child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).text_color(l.ink).child(name_of(path))))
}
/// Whether a changed file is source or config code that belongs in the in-chat changes card,
/// rather than a PDF, document, image, audio, video, or other non-code artifact.
pub(crate) fn is_code_path(path: &std::path::Path) -> bool {
    if bruh_core::outputs::is_result(path) {
        return matches!(
            path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
            Some("html" | "htm")
        );
    }
    matches!(bruh_code::language(path), Some(lang) if lang != "log")
}
/// Keeps only code files from a turn's changes for in-chat display.
/// Returns `None` when the turn only touched non-code files (PDFs, docs, images, audio, video, etc.).
/// Asked on every frame, so only what stays is copied: a turn that renders a film leaves thousands of files.
pub(crate) fn code_changes(c: &Changes) -> Option<Changes> {
    let files: Vec<_> = c.files.iter().filter(|f| is_code_path(std::path::Path::new(&f.path))).cloned().collect();
    (!files.is_empty()).then(|| Changes { files, folder: c.folder.clone(), before: c.before.clone(), after: c.after.clone(), undone: c.undone, mixed: c.mixed, made: c.made.clone(), back: c.back.clone(), own: c.own })
}

/// Whether a file of the user shows as a small picture.
fn pictured(path: &str) -> bool { crate::typing::tray::is_image(path) }
/// A file of the user: a small picture, which opens large among the others of its message, or its name. `message` tells
/// this message apart from any other drawn.
pub(crate) fn attached(message: &str, files: &[String], n: usize, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    let path = files[n].as_str();
    if crate::sound::is_audio(path) { return crate::sound::player(SharedString::from(format!("{message}·{n}")), path, l.ink, cx); }
    if !pictured(path) { return crate::cards::files::offered(std::path::Path::new(path), l.ink, cx).into_any_element(); }
    let spot = |n: usize| SharedString::from(format!("{message}·{n}"));
    let here = spot(n);
    let away = crate::cards::out(&here, cx);
    let all: Vec<(usize, std::path::PathBuf, SharedString)> = files.iter().enumerate().filter(|f| pictured(f.1)).map(|(n, f)| (n, f.into(), spot(n))).collect();
    let name = crate::remote::name_of(path);
    div().id(SharedString::from(format!("own {here}"))).relative().flex_none().cursor_pointer().aria_label(SharedString::from(tf!("Imagen: {name}", name = name)))
        .child(img(crate::shown::at(path, 160.0, 74.0)).h(px(74.0)).max_w(px(160.0)).rounded(px(12.0)).when(away, |d| d.opacity(0.0)).id(SharedString::from(path.to_owned())))
        .child(crate::cards::placed_whole(here, 12.0))
        .on_click(move |_, window, cx| {
            // Their shapes are read from their first bytes, when they are asked for.
            let slides = all.iter().map(|(_, path, spot)| crate::cards::Slide { path: path.clone(), ratio: image::image_dimensions(path).map_or(1.0, |(w, h)| w.max(1) as f32 / h.max(1) as f32), spot: spot.clone() }).collect();
            let at = all.iter().position(|a| a.0 == n).unwrap_or(0);
            crate::cards::enlarge(crate::cards::Slides { all: slides, at, by: t!("Tus adjuntos").into(), follow: None }, window, cx)
        })
        .into_any_element()
}
pub(super) fn count(added: u64, removed: u64, cx: &App) -> impl IntoElement { let (more, less) = crate::coding::inks(&Look::of(cx)); div().flex().flex_none().gap(px(5.0)).text_size(px(12.0))
    // What did not happen is not said: no «−0».
    .when(added > 0, |d| d.child(div().text_color(more).child(format!("+{added}")))).when(removed > 0, |d| d.child(div().text_color(less).child(format!("−{removed}")))) }
/// The plan proposed waits for the yes (`AnswerRow`): with the access that was chosen, or looking at each change.
fn accept(item: &str, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let one = |id: &str, main: bool, says: &'static str| {
        let ink = if main { white() } else { l.ink };
        tap(SharedString::from(format!("{id} {item}")), move |p, _, _| div().h(px(26.0 * p.scale)).px(px(11.0 * p.scale)).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::ROW)
            .bg(if main { Hsla::from(rgb(0x0A84FF)).opacity(1.0 - 0.15 * p.light) } else { l.ink.opacity(0.07 + 0.05 * p.light) }).text_color(ink).text_size(px(12.0 * p.scale)).font_weight(FontWeight::MEDIUM)
            .when(main, |d| d.child(glyph("check", 14.0, ink))).child(says)).h(px(26.0)).aria_label(says)
    };
    let (now, slow) = (item.to_owned(), item.to_owned());
    let go = |room: &mut Room, item: &str, level: Access, cx: &mut Context<Room>| if let Some(chat) = room.chat.clone() { room.desk.apply(&chat, item, level); room.new.access = level; cx.notify(); };
    div().flex().flex_wrap().items_center().gap(px(7.0))
        .child(one("apply", true, t!("Aplicar el plan")).on_click(cx.listener(move |room, _, _, cx| { let level = room.level(); go(room, &now, level, cx) })))
        .child(one("apply-asking", false, t!("Aplicar preguntando cada cambio")).on_click(cx.listener(move |room, _, _, cx| go(room, &slow, Access::Ask, cx))))
        .child(div().text_size(px(11.0)).text_color(l.soft).child(t!("o escribe qué cambiarías")))
}

#[cfg(test)]
mod hands {
    use super::{Client, Item, handed_to};
    use bruh_core::model::{Chat, Engine};
    #[test]
    fn the_line_is_only_where_another_model_takes_over() {
        let say = |client, model: &str| Item { client: Some(client), model: model.into(), ..Item::note("Hecho", false) };
        let mut chat = Chat::default();
        chat.items = vec![Item::mine("uno"), say(Client::Claude, "claude-opus-5-6"), Item::mine("dos"), say(Client::Claude, "claude-opus-5-6"), Item::mine("tres"), say(Client::Codex, "gpt-5.6"), Item::mine("cuatro")];
        let name = |at, live: Option<&Engine>| handed_to(&chat, at, live).map(|h| h.1);
        assert_eq!((name(0, None), name(2, None), name(6, None)), (None, None, None));
        assert_eq!(name(4, None), Some("GPT-5.6".into()));
        // As soon as the new one starts, before it says anything; the same one again says nothing.
        assert_eq!(name(6, Some(&Engine::new(Client::Claude, "claude-opus-5-6", ""))), Some("Claude Opus 5.6".into()));
        assert_eq!(name(6, Some(&Engine::new(Client::Codex, "gpt-5.6", ""))), None);
    }
    #[test]
    fn changes_in_chat_are_only_shown_for_code_files() {
        use super::{code_changes, is_code_path};
        use bruh_core::model::{Changed, Changes};
        use std::path::Path;

        for code in ["src/main.rs", "App.swift", "web/index.ts", "index.html", "style.css", "Cargo.toml", "package.json", "Makefile", "Dockerfile", "script.py"] {
            assert!(is_code_path(Path::new(code)), "expected code: {code}");
        }
        for non_code in [
            "output/pdf/Referencia - Figura 1.png",
            "docs/02 - QLoRA.pdf",
            "informe.docx",
            "datos.xlsx",
            "presentacion.pptx",
            "resumen.md",
            "notas.txt",
            "tabla.csv",
            "logo.svg",
            "foto.jpg",
            "clip.mp4",
            "grabacion.mov",
            "audio.mp3",
            "nota.wav",
            "server.log",
            "archivo.bin",
        ] {
            assert!(!is_code_path(Path::new(non_code)), "expected non-code: {non_code}");
        }

        let changed = |path: &str| Changed { path: path.into(), kind: "A".into(), added: 10, removed: 0 };
        let non_code_only = Changes {
            folder: "/p".into(),
            files: vec![changed("output/fig1.png"), changed("output/paper.pdf"), changed("output/audio.mp3"), changed("output/video.mp4")],
            ..Default::default()
        };
        assert!(code_changes(&non_code_only).is_none());

        let mixed = Changes {
            folder: "/p".into(),
            files: vec![changed("output/fig1.png"), changed("src/lib.rs"), changed("notes.pdf")],
            ..Default::default()
        };
        let filtered = code_changes(&mixed).expect("code file should remain");
        assert_eq!(filtered.files.len(), 1);
        assert_eq!(filtered.files[0].path, "src/lib.rs");
    }
}
