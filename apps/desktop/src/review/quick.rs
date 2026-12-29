//! What is asked about some lines, answered under them: a run apart that only reads. The conversation beside it neither waits nor
//! hears of it, unless the user takes it there.
use super::{Note, Pick, fragment, list::{Ink, field, shut, under}, picked, write};
use crate::{look::*, room::{BackIn as _, Room}, speech::{Quote, tip::Named as _}};
use bruh_core::{hand::Hand, quick::{About, first}};
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::FluentBuilder, *};
use std::{path::Path, sync::Arc, time::Duration};

pub struct Turn { asked: String, said: String, wrong: bool }
pub struct Quick {
    id: u64, pick: Pick, quote: Quote, folder: String, pub line: u32, pub gone: bool, place: String,
    turns: Vec<Turn>, hand: Option<Arc<Hand>>, session: Option<String>,
}
impl Quick { pub fn path(&self) -> &str { &self.pick.path } }
impl Drop for Quick { fn drop(&mut self) { if let Some(hand) = &self.hand { hand.stop(); } } }

/// Opens it under the selected lines, in the place of the one there was.
pub fn ask(room: &mut Room, text: String, window: &mut Window, cx: &mut Context<Room>) {
    let s = &room.parts.review;
    let (Some(source), Some(quote), Some(pick), Some(picked)) = (s.source.clone(), fragment(room), s.pick.clone(), picked(s)) else { return };
    let place = Note { id: 0, path: pick.path.clone(), line: picked.from, last: (picked.to > picked.from).then_some(picked.to), gone: picked.gone, code: String::new(), text: String::new() }.place();
    let s = &mut room.parts.review;
    s.last_note += 1;
    s.quick = Some(Quick { id: s.last_note, pick, quote, folder: source.folder, line: picked.to, gone: picked.gone, place, turns: vec![], hand: None, session: None });
    s.pick = None;
    write(room, None, window, cx);
    begin(room, text, window, cx);
    // The field of the answer is ready for the next one.
    if let Some(draft) = room.parts.review.draft.clone() { draft.update(cx, |f, cx| f.focus(window, cx)); }
}
/// One more about the same lines.
pub fn again(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let text = super::drafted(room, cx);
    if text.is_empty() || room.parts.review.quick.as_ref().is_none_or(|q| q.hand.is_some()) { return; }
    if let Some(draft) = room.parts.review.draft.clone() { draft.update(cx, |f, cx| f.set_value("", window, cx)); }
    begin(room, text, window, cx);
}

fn grown(room: &mut Room, cx: &mut Context<Room>) {
    let s = &room.parts.review;
    if let Some(at) = s.rows.iter().position(|r| matches!(r, super::Row::Quick(_))) { s.list.remeasure_items(at..at + 1); }
    cx.notify();
}

fn begin(room: &mut Room, text: String, window: &mut Window, cx: &mut Context<Room>) {
    let (desk, chat) = (room.desk.clone(), room.chat.clone());
    let s = &mut room.parts.review;
    s.stale = true;
    let Some(q) = s.quick.as_mut() else { return };
    // Without a session to go on with, what was said goes again with the lines.
    let before: String = if q.session.is_some() { String::new() } else { q.turns.iter().filter(|t| !t.wrong).map(|t| format!("Antes preguntó: {}\nLe respondiste: {}\n\n", t.asked, t.said)).collect() };
    let prompt = if q.session.is_some() { text.clone() } else { first(&About { path: &q.pick.path, place: &q.place, code: &q.quote.text }, &format!("{before}{text}")) };
    let hand = Arc::new(Hand::default());
    q.hand = Some(hand.clone());
    q.turns.push(Turn { asked: text, said: String::new(), wrong: false });
    let (id, session, folder) = (q.id, q.session.clone(), q.folder.clone());
    let (tell, mut told) = mpsc::unbounded::<String>();
    let mine = hand.clone();
    let run = cx.background_executor().spawn(async move { desk.quick(chat.as_deref(), Path::new(&folder), session, prompt, &hand, &mut |text| { let _ = tell.unbounded_send(text); }) });
    cx.spawn_in(window, async move |this, cx| {
        let still = move |q: &Quick| q.id == id;
        while let Some(mut text) = told.next().await {
            // Several pieces of a moment are one.
            while let Ok(newer) = told.try_recv() { text = newer; }
            let kept = this.update(cx, |room, cx| {
                let Some(turn) = room.parts.review.quick.as_mut().filter(|q| still(q)).and_then(|q| q.turns.last_mut()) else { return false };
                turn.said = text;
                grown(room, cx);
                true
            });
            if !kept.unwrap_or(false) { return; }
            cx.background_executor().timer(Duration::from_millis(45)).await;
        }
        let end = run.await;
        let _ = this.back_in(cx, |room, _, cx| {
            let Some(q) = room.parts.review.quick.as_mut().filter(|q| still(q) && q.hand.as_ref().is_some_and(|h| Arc::ptr_eq(h, &mine))) else { return };
            q.hand = None;
            q.session = if end.lost { None } else { end.session.or(q.session.take()) };
            if let Some(turn) = q.turns.last_mut() {
                if end.ok || end.stopped { if !end.text.trim().is_empty() { turn.said = end.text; } }
                else { turn.wrong = true; turn.said = if end.quota.is_some() { t!("Tu plan se quedó sin cupo por ahora.").into() } else if end.text.trim().is_empty() { t!("No pude responder. Vuelve a intentarlo.").into() } else { end.text }; }
                // Stopped before it said anything: there is nothing to keep.
                if turn.said.trim().is_empty() { q.turns.pop(); }
            }
            if q.turns.is_empty() { room.parts.review.quick = None; }
            room.parts.review.stale = true;
            cx.notify();
        });
    }).detach();
    cx.notify();
}

fn stop(room: &mut Room, cx: &mut Context<Room>) {
    if let Some(hand) = room.parts.review.quick.as_ref().and_then(|q| q.hand.as_ref()) { hand.stop(); }
    cx.notify();
}
fn close(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let s = &mut room.parts.review;
    (s.quick, s.stale) = (None, true);
    if s.writing.is_none() { write(room, None, window, cx); }
    cx.notify();
}
/// Takes to the chat the lines with what was said of them. What is written goes with them at once; without it, the field waits.
pub fn onward(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let text = super::drafted(room, cx);
    let Some(q) = room.parts.review.quick.as_ref() else { return };
    let said: String = q.turns.iter().filter(|t| !t.wrong && !t.said.is_empty()).map(|t| format!("\n\nPregunta: {}\nRespuesta: {}", t.asked, t.said)).collect();
    let (quote, folder) = (Quote { text: format!("{}{said}", q.quote.text), author: q.quote.author.clone() }, q.folder.clone());
    close(room, window, cx);
    if !text.is_empty() && !room.live() { return super::ask(room, &folder, &quote.wrap(&text), true, vec![], window, cx); }
    super::enter(room, &folder, window, cx);
    room.parts.review.seen.0 = room.chat.clone();
    room.parts.speech.quote = Some(quote);
    room.fields.text.update(cx, |f, cx| { if !text.is_empty() { f.set_value(text, window, cx); } f.focus(window, cx); });
    cx.notify();
}

pub fn row(room: &mut Room, ink: &Ink, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = ink.l;
    let Some(q) = room.parts.review.quick.as_ref() else { return div().into_any_element() };
    let (id, busy) = (q.id, q.hand.is_some());
    let turns: Vec<(String, String, bool)> = q.turns.iter().map(|t| (t.asked.clone(), t.said.clone(), t.wrong)).collect();
    let last = turns.len().saturating_sub(1);
    let copied = turns.last().filter(|t| !t.2 && !t.1.is_empty()).map(|t| t.1.clone());
    let mut all = Vec::new();
    for (n, (asked, said, wrong)) in turns.into_iter().enumerate() {
        let key = format!("quick·{id}·{n}");
        let writing = busy && n == last;
        let answer = if wrong { div().text_color(l.bad).line_height(px(18.0)).child(said).into_any_element() }
            else if said.is_empty() { div().flex().items_center().gap(px(7.0)).text_color(l.soft).child(crate::scenery::loops::spinner("quick-wait", l.soft)).child(t!("Leyendo el código…")).into_any_element() }
            else if writing { room.writing(&key, &said, window, cx) } else { room.reply(&key, &said, None, window, cx) };
        all.push(div().w_full().min_w_0().flex().flex_col().gap(px(5.0))
            .child(div().when(n == 0, |d| d.pr(px(24.0))).text_color(l.soft).line_height(px(17.0)).child(asked))
            .child(answer));
    }
    let act = |id: &'static str, icon: &'static str, words: &'static str| div().id(id).flex().flex_none().items_center().gap(px(4.0)).cursor_pointer().text_color(l.soft).hover(|s| s.text_color(l.ink)).child(glyph(icon, 14.0, l.soft)).child(words);
    let shut = crate::feel::stir("quick-close", shut("quick-close", t!("Cerrar"), &l).on_click(cx.listener(|room, _, window, cx| close(room, window, cx))));
    // While a note is being written elsewhere the field is there.
    let place = room.parts.review.draft.clone().filter(|_| room.parts.review.writing.is_none());
    under(ink, div().relative().w_full().min_w_0().flex().flex_col().gap(px(9.0)).children(all)
        .children(place.map(|draft| div().w_full().pt(px(6.0)).border_t_1().border_color(l.ink.opacity(0.08))
            .capture_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" { cx.stop_propagation(); if room.parts.review.quick.as_ref().is_some_and(|q| q.hand.is_some()) { stop(room, cx) } else { close(room, window, cx) } }))
            .child(field(&draft))))
        .child(div().flex().flex_wrap().items_center().gap(px(14.0)).text_size(px(12.0))
            .child(crate::feel::stir("quick-chat", act("quick-chat", "text.quote", t!("Enviar al chat")).says(t!("Sigue en la conversación con estas líneas y la respuesta"), crate::speech::tip::hot("⌘↩")).on_click(cx.listener(|room, _, window, cx| onward(room, window, cx)))))
            .children(copied.filter(|_| !busy).map(|text| crate::feel::stir("quick-copy", act("quick-copy", "doc.on.doc", t!("Copiar")).on_click(cx.listener(move |_, _, _, cx| crate::shortcuts::copy(text.clone(), cx))))))
            .when(busy, |d| d.child(crate::feel::stir("quick-stop", act("quick-stop", "circle-stop", t!("Detener")).on_click(cx.listener(|room, _, _, cx| stop(room, cx)))))))
        .child(shut))
}

/// An answer that nobody gave, for the photographs.
#[cfg(feature = "puppet")]
pub fn sample(room: &mut Room, said: &str, window: &mut Window, cx: &mut Context<Room>) {
    let asked = super::drafted(room, cx);
    let (busy, said) = (said.is_empty(), said.replace("\\n", "\n"));
    let s = &room.parts.review;
    let (Some(source), Some(quote), Some(pick), Some(picked)) = (s.source.clone(), fragment(room), s.pick.clone(), picked(s)) else { return };
    let s = &mut room.parts.review;
    s.quick = Some(Quick { id: 7, pick, quote, folder: source.folder, line: picked.to, gone: picked.gone, place: String::new(), turns: vec![Turn { asked, said, wrong: false }], hand: busy.then(Default::default), session: None });
    s.pick = None;
    write(room, None, window, cx);
}
