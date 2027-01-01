//! What waits for a yes, in the card: `ApprovalRow` of `Sources/Live/CallPanel.swift` for a yes or a no, and `ApprovalCard` of
//! `Sources/Chat/ApprovalCards.swift` for a question, with «Otra respuesta».
use super::view::{Card, rounded};
use crate::{feel::tap, look::{Look, icon}, speech::{joined, sign}};
use bruh_core::model::{Answer, Approval};
use gpui::{prelude::*, *};
use gpui_component::{Sizable, input::{InputEvent, InputState}};

pub(crate) fn detail(a: &Approval, size: f32, pad: f32, most: f32, ground: Hsla, radius: f32) -> impl IntoElement {
    div().id(SharedString::from(format!("callcard-detail {}", a.id))).max_h(px(most)).overflow_y_scroll().p(px(pad)).rounded(px(radius)).bg(ground)
        .font_family(if cfg!(windows) { "Consolas" } else { "Menlo" }).text_size(px(size)).line_height(px((size * 1.25).round())).text_color(white().opacity(0.85)).child(a.detail.clone())
}
/// A button of words: it dims and sinks while pressed.
pub(crate) fn word(id: impl Into<ElementId>, label: String, ink: Hsla, ground: Option<Hsla>, x: f32, radius: f32) -> crate::feel::Tap {
    let name = label.clone();
    tap(id, move |press, _, _| {
        div().min_w_0().px(px(x * press.scale)).py(px(4.0 * press.scale)).rounded(px(radius)).when_some(ground, |d, g| d.bg(g))
            .text_size(px(11.5 * press.scale)).line_height(px(14.0 * press.scale)).text_color(ink).child(label)
    }).aria_label(name)
}

impl Card {
    /// The fields for «Otra respuesta», one for each question in sight.
    pub fn ensure_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted: Vec<(String, String, bool)> = self.scene.asks.iter().flat_map(|a| a.questions.iter().map(move |q| (a.id.clone(), q.id.clone(), q.many))).collect();
        for (ask, question, many) in wanted {
            let key = (ask, question);
            if self.others.contains_key(&key) { continue; }
            let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Otra respuesta")));
            let mine = key.clone();
            let sub = cx.subscribe(&field, move |card: &mut Card, field, event: &InputEvent, cx| if matches!(event, InputEvent::Change) {
                // Writing another answer takes the place of the one picked, unless many may be given.
                if !many && !field.read(cx).value().is_empty() { card.picked.retain(|(a, q, _)| !(*a == mine.0 && *q == mine.1)); }
                cx.notify();
            });
            self.others.insert(key, (field, sub));
        }
    }
    pub fn asked(&mut self, a: &Approval, staged: bool, cx: &mut Context<Self>) -> AnyElement {
        if a.questions.is_empty() { self.row(a, staged, cx) } else { self.questions(a, cx) }
    }
    fn row(&mut self, a: &Approval, staged: bool, cx: &mut Context<Self>) -> AnyElement {
        let (yes, no, always) = (a.id.clone(), a.id.clone(), a.id.clone());
        let allow = if a.yes.is_empty() { t!("Permitir").to_owned() } else { a.yes.clone() };
        // A key is only written in the chat: from here it can be left for later.
        let secret = !a.secrets.is_empty();
        div().flex().flex_col().gap(px(6.0)).pr(px(4.0))
            .child(div().flex().items_start().gap(px(7.0))
                .child(div().w(px(14.0)).h(px(15.0)).flex_none().flex().items_center().justify_center().child(icon(if secret { "key" } else { sign(&a.title) }).bold(true).size(px(14.0)).text_color(white())))
                .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
                    .child(div().font_family(rounded()).text_size(px(12.5)).line_height(px(15.0)).font_weight(FontWeight::SEMIBOLD).text_color(white()).child(a.title.clone()))
                    .when(!a.reason.is_empty(), |d| d.child(div().text_size(px(11.0)).line_height(px(14.0)).text_color(white().opacity(0.6)).child(a.reason.clone())))))
            // What is going to be written or opened is always whole.
            .when(!a.detail.is_empty() && !secret, |d| d.child(detail(a, 11.0, 6.0, 74.0, white().opacity(0.08), 8.0)))
            .child(div().flex().items_center().justify_end().gap(px(6.0)).font_family(rounded()).font_weight(FontWeight::SEMIBOLD)
                .child(word("callcard-deny", t!("Ahora no").into(), white().opacity(0.75), None, 9.0, 99.0).flex_none().on_click(cx.listener(move |card, _, _, cx| card.answer(&no, Answer::Deny, cx))))
                .when(a.lasting, |d| d.child(word("callcard-always", t!("Siempre").into(), white(), Some(white().opacity(0.16)), 10.0, 99.0).flex_none().on_click(cx.listener(move |card, _, _, cx| card.answer(&always, Answer::Always, cx)))))
                // In the island, with the three of them, the yes is the one that gives way and wraps, as SwiftUI lays it out.
                .when(!secret, |d| d.child(word("callcard-allow", allow, black(), Some(white()), 11.0, 99.0).when(a.lasting && staged, |t| t.flex_none().w(px(70.0))).on_click(cx.listener(move |card, _, _, cx| card.answer(&yes, Answer::Allow, cx))))))
            .into_any_element()
    }
    fn questions(&mut self, a: &Approval, cx: &mut Context<Self>) -> AnyElement {
        let answers: Vec<(String, Vec<String>)> = a.questions.iter().map(|q| {
            let picked = self.picked.iter().filter(|(ask, id, _)| *ask == a.id && *id == q.id).map(|(.., label)| label.clone()).collect();
            let other = self.others.get(&(a.id.clone(), q.id.clone())).map(|f| f.0.read(cx).value().to_string()).unwrap_or_default();
            (q.id.clone(), joined(picked, &other, q.many))
        }).collect();
        let ready = answers.iter().all(|x| !x.1.is_empty());
        let secondary = white().opacity(0.55);
        // The field is the system's: on the light theme its caret is ink, so it gets a light ground.
        let light = Look::of(cx).ink.l < 0.5;
        let (ground, ink) = if light { (white().opacity(0.92), black()) } else { (white().opacity(0.045), white()) };
        let questions: Vec<AnyElement> = a.questions.iter().enumerate().map(|(i, q)| {
            let options: Vec<AnyElement> = q.options.iter().enumerate().map(|(j, (label, about))| {
                let on = self.picked.iter().any(|(ask, id, l)| *ask == a.id && *id == q.id && l == label);
                let (many, key, value) = (q.many, (a.id.clone(), q.id.clone()), label.clone());
                let (label, about) = (label.clone(), about.clone());
                let said = label.clone();
                tap(("callcard-option", i * 100 + j), move |press, _, _| {
                    let mark = match (on, many) { (true, true) => "square-check", (true, false) => "circle-dot", (false, true) => "square", (false, false) => "circle" };
                    div().w_full().px(px(8.0)).py(px(6.0)).rounded(px(9.0)).bg(white().opacity(if on { 0.1 } else { 0.045 + 0.025 * press.light })).flex().items_start().gap(px(7.0))
                        .child(div().h(px(16.0)).flex().items_center().child(icon(mark).size(px(16.0 * press.scale)).text_color(if on { white() } else { secondary })))
                        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
                            .child(div().text_size(px(12.5 * press.scale)).line_height(px(15.0)).font_weight(FontWeight::MEDIUM).text_color(white()).child(label))
                            .when(!about.is_empty(), |d| d.child(div().text_size(px(11.0)).line_height(px(13.0)).text_color(secondary).child(about))))
                }).w_full().aria_label(said).on_click(cx.listener(move |card, _, window, cx| {
                    let same = |(a, q, _): &(String, String, String)| *a == key.0 && *q == key.1;
                    let was = card.picked.iter().any(|p| same(p) && p.2 == value);
                    card.picked.retain(|p| !same(p) || (many && p.2 != value));
                    if !was { card.picked.push((key.0.clone(), key.1.clone(), value.clone())); }
                    if !many { if let Some(f) = card.others.get(&key) { f.0.update(cx, |f, cx| f.set_value("", window, cx)); } }
                    cx.notify();
                })).into_any_element()
            }).collect();
            let field = self.others.get(&(a.id.clone(), q.id.clone())).map(|f| f.0.clone());
            div().flex().flex_col().gap(px(5.0)).child(div().text_size(px(12.5)).line_height(px(15.0)).text_color(white()).child(q.text.clone())).children(options)
                // Only a click here takes the keyboard from the app in front.
                .when_some(field, |d, f| d.child(div().id(("callcard-other", i)).capture_any_mouse_down(|_, window, _| window.activate_window())
                    .px(px(3.0)).py(px(1.0)).rounded(px(9.0)).bg(ground).text_size(px(12.0)).child(bruh_ui::components::plain_input(&f).small().text_color(ink))))
                .into_any_element()
        }).collect();
        let (no, yes) = (a.id.clone(), a.id.clone());
        div().p(px(12.0)).flex().flex_col().gap(px(8.0)).rounded(px(16.0)).bg(white().opacity(0.06)).border_1().border_color(white().opacity(0.18))
            .child(div().flex().items_start().gap(px(7.0))
                .child(div().h(px(16.0)).flex().items_center().child(icon("message-circle-question-mark").size(px(16.0)).text_color(white())))
                .child(div().flex_1().min_w_0().text_size(px(13.0)).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).text_color(white()).child(a.title.clone())))
            .when(!a.reason.is_empty(), |d| d.child(div().text_size(px(12.0)).line_height(px(15.0)).text_color(secondary).child(a.reason.clone())))
            .when(!a.detail.is_empty(), |d| d.child(detail(a, 11.5, 8.0, 130.0, black().opacity(0.16), 9.0)))
            .children(questions)
            .child(div().flex().items_center().justify_end().gap(px(7.0))
                .child(word("callcard-skip", t!("Omitir").into(), white(), Some(white().opacity(0.12)), 9.0, 6.0).on_click(cx.listener(move |card, _, _, cx| card.answer(&no, Answer::Deny, cx))))
                .child(word("callcard-reply", t!("Responder").into(), if ready { black() } else { white().opacity(0.25) }, Some(if ready { white() } else { white().opacity(0.06) }), 9.0, 6.0)
                    .on_click(cx.listener(move |card, _, _, cx| if ready { card.answer(&yes, Answer::Chosen(answers.clone()), cx) }))))
            .into_any_element()
    }
}
