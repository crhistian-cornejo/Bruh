//! The threads of what is in front: of an agent, the conversations where it works, and of a conversation, those that came out of
//! it. First what waits for the user, then what is under way and then what is over.
use super::super::*;
use crate::{pulls::kit, sides::{list::{ago, place}, state_mark_shape}, speech::matrix::Shape};
use bruh_core::{desk::{State, Status}, model::now};

pub(super) struct Line { pub(super) id: String, pub(super) title: String, pub(super) status: Status, pub(super) shape: Shape, pub(super) under: String, pub(super) when: String }

fn all<'a>(s: &'a State, agent: Option<&str>, chat: Option<&'a str>) -> Vec<&'a Chat> {
    match (agent, chat) { (Some(agent), _) => s.talks_of(agent), (None, Some(chat)) => s.threads(chat).collect(), _ => vec![] }
}
/// Whether they have a tab: an agent always does, and a conversation once something came out of it.
pub(super) fn any(room: &Room) -> bool {
    room.parts.sides.agent.is_some() || room.chat.as_ref().is_some_and(|chat| room.desk.read(|s| s.threads(chat).next().is_some()))
}
/// Grouped thread entries for both the `Hilos` view and the `+ New tab` launcher (`[needs, working, done]`).
pub(super) fn grouped(room: &Room) -> [Vec<Line>; 3] {
    let agent = room.parts.sides.agent.as_deref();
    let time = now();
    let mut groups: [Vec<Line>; 3] = Default::default();
    room.desk.read(|s| for c in all(s, agent, room.chat.as_deref()) {
        let status = s.status_of(c);
        let shape = if status == Status::Working { Shape::from_chat(s, &c.id) } else { Shape::Thinking };
        let mut under = if agent.is_some() { vec![place(c.project.as_deref())] } else { vec![] };
        under.push(c.engine.name());
        under.extend(c.ship.pull["number"].as_u64().map(|n| format!("#{n}")));
        groups[group(&status)].push(Line { id: c.id.clone(), title: c.title.clone(), status, shape, under: under.join(" · "), when: ago(c.updated, time) });
    });
    groups
}
fn group(status: &Status) -> usize { match status { Status::Waiting | Status::Failed => 0, Status::Working => 1, Status::Ready | Status::Idle => 2 } }

impl Room {
    pub(super) fn threads(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let agent = self.parts.sides.agent.clone();
        let time = now();
        // An agent has no environment: what it has pending goes before where it works.
        let left = agent.is_some().then(|| crate::crew::pending::place(self, cx)).flatten().map(|d| div().flex_none().w_full().pb(px(10.0)).child(d));
        let mut groups: [Vec<Line>; 3] = Default::default();
        self.desk.read(|s| for c in all(s, agent.as_deref(), self.chat.as_deref()) {
            let status = s.status_of(c);
            let shape = if status == Status::Working { Shape::from_chat(s, &c.id) } else { Shape::Thinking };
            // Those of a conversation are all of its project: only an agent goes from one to another.
            let mut under = if agent.is_some() { vec![place(c.project.as_deref())] } else { vec![] };
            under.push(c.engine.name());
            under.extend(c.ship.pull["number"].as_u64().map(|n| format!("#{n}")));
            groups[group(&status)].push(Line { id: c.id.clone(), title: c.title.clone(), status, shape, under: under.join(" · "), when: ago(c.updated, time) });
        });
        if groups.iter().all(Vec::is_empty) {
            let name = agent.and_then(|id| self.desk.read(|s| s.crew.member(&id).map(|m| m.profile.name.clone())));
            let note = match name { Some(name) => tf!("Cuando {name} trabaje en una conversación, saldrá aquí.", name = name), None => t!("Los que salgan de esta conversación se verán aquí.").into() };
            let none = div().flex_1().w_full().flex().flex_col().items_center().justify_center().gap(px(8.0)).px(px(24.0)).text_center()
                .child(glyph("git-fork", 26.0, l.soft)).child(div().text_size(text::BODY).font_weight(FontWeight::SEMIBOLD).child(t!("Sin hilos")))
                .child(div().max_w(px(280.0)).text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft).child(note));
            return div().id("panel-threads-none").size_full().overflow_y_scroll().flex().flex_col().children(left.map(|d| d.px(px(kit::PAD)).pt(px(8.0)))).child(none).into_any_element();
        }
        let mut list: Vec<AnyElement> = Vec::new();
        for ((key, words), lines) in [("needs", t!("Te necesita")), ("working", t!("Trabajando")), ("done", t!("Hechos"))].into_iter().zip(groups) {
            if lines.is_empty() { continue; }
            let shut = self.parts.sides.shut.contains(key);
            let gap = if list.is_empty() { 0.0 } else { 8.0 };
            list.push(div().w_full().flex_none().pt(px(gap)).pb(px(2.0)).child(kit::group(SharedString::from(format!("threads-{key}")), words.into(), lines.len(), shut, cx)
                .on_click(cx.listener(move |room, _, _, cx| { let s = &mut room.parts.sides.shut; if !s.remove(key) { s.insert(key); } cx.notify(); }))).into_any_element());
            if shut { continue; }
            for line in lines {
                let id = line.id;
                let key = format!("panel thread {id}");
                // What is over and was already seen has nothing to say in its mark, but the titles keep their edge.
                let mark = if line.status == Status::Idle { glyph("circle-check", 14.0, l.faint).into_any_element() } else { state_mark_shape(&key, &line.status, line.shape, cx) };
                list.push(kit::line(SharedString::from(key), line.title.clone().into(), false, cx).h(px(kit::PAIR)).items_start().pt(px(6.0))
                    .child(div().w(px(kit::ICON + 10.0)).h(px(18.0)).flex_none().flex().items_center().child(mark))
                    .child(div().flex_1().min_w_0().flex().flex_col()
                        .child(div().w_full().flex().items_center().gap(px(10.0)).line_height(px(18.0))
                            .child(div().flex_1().min_w_0().truncate().text_size(text::BODY).font_weight(FontWeight::MEDIUM).child(line.title))
                            .child(kit::figures(div()).flex_none().text_size(text::NOTE).text_color(l.soft).child(line.when)))
                        .child(div().truncate().text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft).child(line.under)))
                    .on_click(cx.listener(move |room, _, window, cx| {
                        room.show(Some(id.clone()), window, cx);
                        if room.parts.stage.page != crate::stage::Page::Chat { crate::stage::open(room, crate::stage::Page::Chat, window, cx); }
                    })).into_any_element());
            }
        }
        div().id("panel-threads").size_full().overflow_y_scroll().child(div().w_full().flex().flex_col().px(px(kit::PAD)).pt(px(8.0)).pb(px(kit::PAD)).children(left).children(list)).into_any_element()
    }
}
