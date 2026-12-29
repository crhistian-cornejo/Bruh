//! The small card next to a selection (`ReplyPopup`): write and send, take the quote to the field or dictate the rest.
use super::{Quote, tip};
use crate::{feel::{smooth, tap}, look::*, room::Room};
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use gpui_component::{input::Input, Sizable};
use std::{cell::Cell, rc::Rc, time::Instant};

const WIDE: f32 = 290.0;
const TALL: f32 = 92.0;

/// Over the selection when it fits, under it when not, and never out of the window.
pub fn place(spot: (f32, f32), window: (f32, f32)) -> (f32, f32) {
    ((spot.0 - WIDE / 2.0).clamp(2.0, (window.0 - WIDE - 2.0).max(2.0)), if spot.1 > TALL + 14.0 { spot.1 - TALL - 14.0 } else { (spot.1 + 16.0).min(window.1 - TALL) })
}

/// The agent whose chat is in front.
fn agent(room: &Room) -> Option<String> {
    if room.parts.stage.page != crate::stage::Page::Agents { return None; }
    match &room.parts.crew.at { crate::crew::At::Chat(id) => Some(id.clone()), _ => None }
}

fn taken(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<(Quote, String)> {
    let pick = room.parts.speech.pick();
    let quote = { let p = pick.read(cx); Quote { text: p.selected()?, author: p.author() } };
    let field = room.parts.speech.answer.clone()?;
    let words = field.read(cx).value().trim().to_string();
    field.update(cx, |f, cx| f.set_value("", window, cx));
    pick.update(cx, |p, _| p.clear());
    Some((quote, words))
}
pub fn send(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    // A document may be open with no conversation yet: it begins with what is written in the field.
    if agent(room).is_none() && room.chat.is_none() { return hold(room, window, cx); }
    let Some((quote, words)) = taken(room, window, cx) else { return };
    // Said in the chat of an agent, it goes to that agent.
    if let Some(id) = agent(room) {
        let working = room.desk.read(|s| s.crew.live.contains_key(&id));
        let workspace = room.of(|c| c.project.clone()).unwrap_or_else(|| room.new.project.clone());
        room.body.chimes.play(if working { Chime::Queue } else { Chime::Send });
        room.desk.agent_say(&id, &quote.wrap(&words), vec![], workspace);
        return cx.notify();
    }
    let Some(chat) = room.chat.clone() else { return };
    room.body.chimes.play(if room.live() { Chime::Queue } else { Chime::Send });
    room.desk.send(&chat, &quote.wrap(&words));
    room.parts.speech.follow = true;
    room.fields.text.update(cx, |f, cx| f.focus(window, cx));
    cx.notify();
}
/// The quote goes over the field, to be sent with what is written there.
fn hold(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some((quote, words)) = taken(room, window, cx) else { return };
    room.parts.speech.quote = Some(quote);
    if agent(room).is_some() { crate::stage::open(room, crate::stage::Page::Chat, window, cx); }
    let field = room.fields.text.clone();
    let old = field.read(cx).value().to_string();
    field.update(cx, |f, cx| { if !words.is_empty() { f.set_value(if old.is_empty() { words.clone() } else { format!("{old} {words}") }, window, cx); } f.focus(window, cx); });
    cx.notify();
}

pub fn card(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if room.parts.stage.page == crate::stage::Page::Archived { return None; }
    let pick = room.parts.speech.pick.clone()?;
    let (spot, quote) = { let p = pick.read(cx); (p.popup?, Quote { text: p.selected()?, author: p.author() }) };
    let l = Look::of(cx);
    // It comes in from 94 % in 0.16 s.
    let born = window.use_keyed_state(ElementId::Name(format!("popup {} {:?}", quote.text.len(), spot).into()), cx, |_, _| (Instant::now(), false));
    let spring = smooth(0.16);
    let t = if cx.reduce_motion() { 1.0 } else {
        let state = spring.step(SpringState { position: 0.0, velocity: 0.0 }, 1.0, born.read(cx).0.elapsed().as_secs_f32());
        if spring.is_settled(state, 1.0, 0.002) { 1.0 } else { window.request_animation_frame(); state.position.clamp(0.0, 1.0) }
    };
    let s = 0.94 + 0.06 * t;
    let view = window.viewport_size();
    let of_paper = pick.read(cx).key.starts_with(super::PDF);
    let (x, y) = place((spot.x.into(), spot.y.into()), (view.width.into(), view.height.into()));
    // A passage of a paper has several lines over the pointer, and one goes on reading them: under it when it fits.
    let under = f32::from(spot.y) + 16.0;
    let y = if of_paper && under + TALL < f32::from(view.height) { under } else { y };
    let field = room.parts.speech.answer.clone()?;
    // Ready to be written in from the first frame it is up.
    if !born.update(cx, |b, _| std::mem::replace(&mut b.1, true)) { 
        let to = agent(room).and_then(|id| room.desk.read(|s| s.crew.member(&id).map(|m| m.profile.name.clone()))).unwrap_or_else(|| "Bruh".into());
        field.update(cx, |f, cx| { f.set_placeholder(if of_paper { t!("Pregunta, o ↩ y lo explica").to_owned() } else { tf!("Responder a {to}", to = to) }, window, cx); f.focus(window, cx) });
    }
    let rect: Rc<Cell<Bounds<Pixels>>> = Rc::default();
    let (seen, outside, me) = (rect.clone(), pick.clone(), cx.weak_entity());
    // A click anywhere else puts it away.
    let watch = canvas(move |b, _, _| seen.set(b), move |_, _, window, _| {
        window.on_mouse_event(move |e: &MouseDownEvent, phase, _, cx| if phase == DispatchPhase::Capture && !rect.get().contains(&e.position) { outside.update(cx, |p, _| p.clear()); let _ = me.update(cx, |_, cx| cx.notify()); });
    }).absolute().inset_0();
    let action = |id: &'static str, icon: &'static str, name: &'static str| {
        // `.buttonStyle(.press)`: no face of its own, only what is in it sinks.
        let face = tap(id, move |p, _, _| div().w(px(26.0 * p.scale)).h(px(24.0 * p.scale)).flex().items_center().justify_center().child(glyph(icon, 16.0 * p.scale, l.soft))).w(px(26.0)).h(px(24.0));
        (tip(id, name), face)
    };
    let (quote_tip, quote_face) = action("popup-quote", "text-quote", t!("Llevar al mensaje"));
    let (mic_tip, mic_face) = action("popup-mic", "mic", t!("Dictar"));
    let (send_tip, send_face) = action("popup-send", "corner-down-left", t!("Enviar"));
    let card = floating(&l, 16.0, 0.12).relative().w(px(WIDE * s)).flex().flex_col().gap(px(8.0 * s)).px(px(12.0 * s)).py(px(10.0 * s)).shadow(vec![shadow(0.22, 12.0, 4.0)]).opacity(t).occlude()
        .child(watch)
        .child(div().flex().gap(px(8.0)).child(div().w(px(3.0)).flex_none().rounded_full().bg(l.ink.opacity(0.2))).child(div().flex_1().min_w_0().text_size(px(12.0 * s)).line_height(px(16.0 * s)).text_color(l.soft).line_clamp(2).child(quote.plain())))
        .child(div().flex().items_center().gap(px(2.0)).text_size(px(13.5 * s)).child(div().flex_1().min_w_0().child(Input::new(&field).appearance(false).small()))
            .child(quote_tip.child(quote_face.on_click(cx.listener(|room, _, window, cx| hold(room, window, cx)))))
            .child(mic_tip.child(mic_face.on_click(cx.listener(|room, _, window, cx| { hold(room, window, cx); room.dictate(cx); }))))
            .child(send_tip.child(send_face.on_click(cx.listener(|room, _, window, cx| send(room, window, cx))))));
    Some(deferred(anchored().position(point(px(x + WIDE * (1.0 - s) / 2.0), px(y + TALL * (1.0 - s) / 2.0))).snap_to_window_with_margin(px(2.0)).child(card)).with_priority(2).into_any_element())
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::place;
    #[test]
    fn it_stays_in_the_window() {
        assert_eq!(place((500.0, 400.0), (1180.0, 780.0)), (355.0, 294.0));
        assert_eq!(place((10.0, 50.0), (1180.0, 780.0)), (2.0, 66.0));
        assert_eq!(place((1175.0, 500.0), (1180.0, 780.0)), (888.0, 394.0));
    }
}
