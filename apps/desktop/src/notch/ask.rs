//! What waits for a yes, hanging from the notch: while he is not on the desktop there is nobody else for it to come out of. The
//! same words as the card beside him (`callcard::asks`); a question with more to it than one choice is answered in the chat.
use super::{draw::Stage, island::Notch, paint::*, rules::*};
use crate::{callcard::{detail, word}, feel::ease_out, look::icon, speech::sign};
use bruh_core::model::{Answer, Approval, Question};
use gpui::{prelude::*, *};
use std::time::Instant;

/// How long one takes to appear over what was there.
const COMES: f32 = 0.18;

/// The question that can be answered with one click: a single one, with a single choice.
pub fn quick(a: &Approval) -> Option<&Question> { match a.questions.as_slice() { [q] if !q.many && !q.options.is_empty() => Some(q), _ => None } }

/// What is being asked, the one before it while it folds, and how tall it came out.
#[derive(Default)]
pub struct Asked { pub all: Vec<Approval>, pub worn: Option<Approval>, pub tall: f32, since: Option<Instant> }

impl Asked {
    pub fn height(&self) -> f32 { if self.tall > 0.0 { self.tall } else { ASK_USUAL } }
}

impl Notch {
    pub fn asks(&mut self, all: Vec<Approval>, cx: &mut Context<Self>) {
        if self.asked.all == all { return; }
        let new = all.first().map(|a| &a.id) != self.asked.all.first().map(|a| &a.id);
        if let Some(first) = all.first() {
            self.asked.worn = Some(first.clone());
            if new {
                self.asked.since = Some(Instant::now());
                self.fold(cx);
            }
        }
        self.asked.all = all;
        self.settle(cx);
    }
    fn answer(&mut self, ask: &str, answer: Answer, cx: &mut Context<Self>) {
        let ask = ask.to_owned();
        let _ = self.room.update(cx, |room, cx| room.decide(&ask, answer, cx));
    }
    /// To its conversation, where the whole of it is.
    fn reply(&mut self, chat: String, cx: &mut Context<Self>) {
        let (room, main) = (self.room.clone(), self.main);
        cx.defer(move |cx| { let _ = main.update(cx, |_, window, cx| { let _ = room.update(cx, |room, cx| { room.show(Some(chat), window, cx); crate::stage::open(room, crate::stage::Page::Chat, window, cx) }); }); });
    }
    fn measured(&mut self, tall: f32, cx: &mut Context<Self>) {
        let tall = tall.ceil().min(ASK_TALLEST);
        if (tall - self.asked.tall).abs() < 0.5 { return; }
        self.asked.tall = tall;
        cx.notify();
    }
    /// `out` is how far down the island has come for it.
    pub fn asking(&mut self, s: Stage, out: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(a) = self.asked.worn.clone() else { return div().into_any_element() };
        let born = self.asked.since.filter(|_| self.freeze.is_none() && !cx.reduce_motion()).map_or(1.0, |t| (t.elapsed().as_secs_f32() / COMES).min(1.0));
        if born < 1.0 { window.request_animation_frame(); }
        // Measure unseen on the first pass. Wait for the options and buttons
        // to fit above the bottom padding before bringing them into view.
        let room = s.island.height - s.top - self.asked.height() + 13.0;
        let shown = if self.asked.tall > 0.0 { player_ink(out) * ease_out(born) * row_ink(room) } else { 0.0 };
        let width = frame(&self.display.screen, Shape::Asking(0.0)).width;
        let more = self.asked.all.len();
        let (yes, no, always, chat) = (a.id.clone(), a.id.clone(), a.id.clone(), a.chat.clone());
        let allow = if a.yes.is_empty() { t!("Permitir").to_owned() } else { a.yes.clone() };
        let buttons = div().flex().items_center().justify_end().gap(px(6.0)).font_weight(FontWeight::SEMIBOLD);
        let deny = move |label: &str| word("notch-deny", label.into(), ink(0.75), None, 9.0, 99.0).flex_none();
        // A key is only written in the chat, where its card hides it.
        let buttons = if a.questions.is_empty() && a.secrets.is_empty() {
            buttons.child(deny(t!("Ahora no")).on_click(cx.listener(move |n, _, _, cx| { cx.stop_propagation(); n.answer(&no, Answer::Deny, cx) })))
                .when(a.lasting, |d| d.child(word("notch-always", t!("Siempre").into(), white(), Some(ink(0.16)), 10.0, 99.0).flex_none().on_click(cx.listener(move |n, _, _, cx| { cx.stop_propagation(); n.answer(&always, Answer::Always, cx) }))))
                .child(word("notch-allow", allow, black(), Some(white()), 11.0, 99.0).flex_none().on_click(cx.listener(move |n, _, _, cx| { cx.stop_propagation(); n.answer(&yes, Answer::Allow, cx) })))
        } else {
            buttons.child(deny(if a.secrets.is_empty() { t!("Omitir") } else { t!("Ahora no") }).on_click(cx.listener(move |n, _, _, cx| { cx.stop_propagation(); n.answer(&no, Answer::Deny, cx) })))
                .child(word("notch-reply", t!("Abrir el chat").into(), if quick(&a).is_some() { white() } else { black() }, Some(if quick(&a).is_some() { ink(0.16) } else { white() }), 11.0, 99.0).flex_none().on_click(cx.listener(move |n, _, _, cx| { cx.stop_propagation(); n.reply(chat.clone(), cx) })))
        };
        let options: Vec<AnyElement> = quick(&a).into_iter().flat_map(|q| q.options.iter().map(|o| (q.id.clone(), o.clone()))).enumerate().map(|(i, (question, (label, about)))| {
            let (ask, value) = (a.id.clone(), label.clone());
            div().id(("notch-option", i)).aria_label(label.clone()).w_full().px(px(10.0)).py(px(6.0)).rounded(px(9.0)).bg(ink(0.08)).hover(|s| s.bg(ink(0.15))).active(|s| s.bg(ink(0.22))).cursor_pointer().flex().flex_col().gap(px(1.0))
                .child(div().text_size(px(12.0)).line_height(px(15.0)).font_weight(FontWeight::MEDIUM).child(label))
                .when(!about.is_empty(), |d| d.child(div().text_size(px(11.0)).line_height(px(13.0)).text_color(ink(0.5)).child(about)))
                .on_click(cx.listener(move |n, _, _, cx| { cx.stop_propagation(); n.answer(&ask, Answer::Chosen(vec![(question.clone(), vec![value.clone()])]), cx) })).into_any_element()
        }).collect();
        let mark = if !a.secrets.is_empty() { "key" } else if a.questions.is_empty() { sign(&a.title) } else { "message-circle-question-mark" };
        let asked = a.questions.iter().map(|q| q.text.clone()).collect::<Vec<_>>().join("\n");
        let words = div().flex().items_start().gap(px(8.0))
            .child(div().h(px(17.0)).flex_none().flex().items_center().child(icon(mark).bold(true).size(px(16.0)).text_color(white())))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
                .child(div().text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::SEMIBOLD).child(a.title.clone()))
                .when(!a.reason.is_empty(), |d| d.child(div().line_clamp(3).text_size(px(11.5)).line_height(px(15.0)).text_color(ink(0.6)).child(a.reason.clone())))
                .when(!asked.is_empty(), |d| d.child(div().line_clamp(4).text_size(px(12.0)).line_height(px(16.0)).text_color(ink(0.85)).child(asked))))
            .when(more > 1, |d| d.child(div().flex_none().h(px(17.0)).text_size(px(11.0)).line_height(px(17.0)).text_color(ink(0.45)).child(tf!("1 de {more}", more = more))));
        let content = div().w_full().px(px(PANEL_PAD)).pt(px(4.0)).pb(px(13.0)).flex().flex_col().gap(px(9.0)).child(words)
            .when(!a.detail.is_empty() && a.secrets.is_empty(), |d| d.child(detail(&a, 11.0, 8.0, 74.0, ink(0.09), 9.0)))
            .when(!options.is_empty(), |d| d.child(div().id("notch-options").max_h(px(150.0)).overflow_y_scroll().flex().flex_col().gap(px(5.0)).children(options)))
            .child(buttons);
        let me = cx.entity();
        // At the width it rests at and held by the middle, as the player.
        div().absolute().left(px((s.island.width - width) / 2.0)).top(px(s.top + (1.0 - shown) * 7.0)).w(px(width)).opacity(shown)
            .on_children_prepainted(move |bounds, _, cx| {
                let Some(tall) = bounds.first().map(|b| f32::from(b.size.height)) else { return };
                let me = me.clone();
                cx.defer(move |cx| me.update(cx, |n, cx| n.measured(tall, cx)));
            })
            .child(content).into_any_element()
    }
}
