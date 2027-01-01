//! A permission or a question (`ApprovalCards.swift`). The exact text is always whole: one decides on what it says.
use super::words::MONO;
use crate::{feel::tap, look::*, quiz::{self, Act, Turn}, room::Room};
use bruh_core::model::{Answer, Approval};
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};

/// The fields for «Otra respuesta», one for each question in sight.
pub fn fields(room: &mut Room, asks: &[Approval], window: &mut Window, cx: &mut Context<Room>) {
    for a in asks { for q in &a.questions {
        let key = (a.id.clone(), q.id.clone());
        if room.parts.speech.others.contains_key(&key) { continue; }
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Otra respuesta")));
        let (many, mine) = (q.many, key.clone());
        let sub = cx.subscribe(&field, move |room: &mut Room, field, event: &InputEvent, cx| if matches!(event, InputEvent::Change) {
            // Writing another answer takes the place of the one picked, unless many may be given.
            if !many && !field.read(cx).value().is_empty() { room.chosen.remove(&mine); }
            cx.notify();
        });
        room.parts.speech.others.insert(key, (field, sub));
    } }
}
/// What was picked and what was written, for the questions that have something.
pub fn joined(picked: Vec<String>, other: &str, many: bool) -> Vec<String> {
    let other = other.trim();
    if other.is_empty() { return picked; }
    let mut all = if many { picked } else { vec![] };
    all.push(other.to_owned());
    all
}

/// The symbol Swift gives to each kind of permission. The engine only says it in the title.
pub fn sign(title: &str) -> &'static str {
    use bruh_lang::{Lang, in_lang};
    // A title is written in the language it was asked in.
    let is = |es: &'static str| [Lang::Es, Lang::En, Lang::Zh].iter().any(|&l| title == in_lang(l, es));
    let tool = || bruh_core::clients::used(title).is_some() || [Lang::Es, Lang::En, Lang::Zh].iter().any(|&l| {
        in_lang(l, mark!("¿Uso {}?")).split_once("{}").is_some_and(|(head, tail)| title.starts_with(head) && title.ends_with(tail))
    });
    if is(mark!("¿Dejo que el comando se conecte a internet?")) { "globe" }
    else if is(mark!("¿Ejecuto este comando delicado?")) || is(mark!("¿Ejecuto este comando?")) || is(mark!("¿Ejecuto este comando fuera de la zona segura?")) { "terminal" }
    else if is(mark!("¿Edito este archivo?")) || is(mark!("¿Aplico estos cambios de archivos?")) { "pencil" }
    else if is(mark!("¿Leo este archivo?")) || is(mark!("¿Leo lo que tienes copiado?")) { "file-text" }
    else if is(mark!("¿Abro esta página?")) { "globe" }
    else if is(mark!("¿Abro este enlace?")) || is(mark!("¿Abro este enlace en tu navegador?")) { "globe" }
    else if tool() { "wrench" }
    else { "hand" }
}
/// A permission as it is shown: the titles stay in Spanish where they are made, since the inbox and the symbols read them.
pub(crate) fn asked(title: &str) -> String {
    const KNOWN: [&str; 8] = [mark!("¿Ejecuto este comando delicado?"), mark!("¿Ejecuto este comando?"), mark!("¿Dejo que el comando se conecte a internet?"), mark!("¿Edito este archivo?"),
        mark!("¿Leo este archivo?"), mark!("¿Ejecuto este comando fuera de la zona segura?"), mark!("¿Aplico estos cambios de archivos?"), mark!("¿Leo lo que tienes copiado?")];
    if let Some(known) = KNOWN.iter().find(|k| **k == title) { return bruh_lang::tr(known).into(); }
    let between = |from: &'static str| title.strip_prefix(from).and_then(|rest| rest.strip_suffix('?'));
    if let Some(name) = between("¿Dejo que Bruh use el ratón y el teclado en ") { return tf!("¿Dejo que Bruh use el ratón y el teclado en {name}?", name = name); }
    if let Some(app) = between("¿Dejo que ").and_then(|rest| rest.strip_suffix(" siga")) { return tf!("¿Dejo que {app} siga?", app = app); }
    if let Some(what) = between("¿Uso ") {
        return match what.rsplit_once(" de ") { Some((tool, app)) => tf!("¿Uso {tool} de {app}?", tool = tool, app = app), None => tf!("¿Uso {tool}?", tool = what) };
    }
    title.into()
}
/// The small buttons of a card: bordered, or prominent for the one expected.
pub(crate) fn small(id: impl Into<ElementId>, words: impl Into<SharedString>, strong: bool, ready: bool, cx: &App) -> crate::feel::Tap {
    let (l, words) = (Look::of(cx), words.into());
    let said = words.clone();
    tap(id, move |p, _, _| div().h(px(22.0 * p.scale)).px(px(11.0 * p.scale)).flex().items_center().justify_center().rounded(px(6.0)).text_size(px(12.0 * p.scale)).font_weight(FontWeight::MEDIUM)
        .map(|d| if strong { d.bg(l.ink.opacity(0.92 - 0.1 * p.light)).text_color(l.paper) } else { d.bg(l.ink.opacity(0.1 + 0.05 * p.light)).text_color(l.ink) })
        .when(!ready, |d| d.opacity(0.45)).child(words)).h(px(22.0)).aria_label(said)
}

impl Room {
    pub(crate) fn asks(&mut self, a: &Approval, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        if !a.secrets.is_empty() { return super::secret::card(self, a, window, cx); }
        let questions = !a.questions.is_empty();
        let answers: Vec<(String, Vec<String>)> = a.questions.iter().map(|q| {
            let key = (a.id.clone(), q.id.clone());
            let other = self.parts.speech.others.get(&key).map(|f| f.0.read(cx).value().to_string()).unwrap_or_default();
            (q.id.clone(), joined(self.chosen.get(&key).cloned().unwrap_or_default(), &other, q.many))
        }).collect();
        let whole = questions && answers.iter().all(|a| !a.1.is_empty());
        if questions { return self.quiz(a, answers, whole, window, cx); }
        let (no, always, yes) = (a.id.clone(), a.id.clone(), a.id.clone());
        let word = if a.yes.is_empty() || a.yes == mark!("Permitir") { t!("Permitir").to_owned() } else { a.yes.clone() };
        let sign = sign(&a.title);
        let detail = (!a.detail.is_empty()).then(|| div().id(SharedString::from(format!("detail {}", a.id))).max_h(px(130.0)).overflow_y_scroll().p(px(8.0)).rounded(px(9.0)).bg(black().opacity(0.16))
            .font_family(MONO).text_size(px(11.5)).line_height(px(16.0)).child(a.detail.clone()));
        let buttons = div().flex().items_center().gap(px(7.0)).justify_end()
            .child(small(SharedString::from(format!("no {}", a.id)), t!("No permitir"), false, true, cx).on_click(cx.listener(move |room, _, _, cx| room.decide(&no, Answer::Deny, cx))))
            .when(a.lasting, |d| d.child(crate::speech::tip(format!("always {}", a.id), t!("No volver a preguntar")).child(small(SharedString::from(format!("always {}", a.id)), t!("Siempre"), false, true, cx).on_click(cx.listener(move |room, _, _, cx| room.decide(&always, Answer::Always, cx))))))
            .child(small(SharedString::from(format!("yes {}", a.id)), word, true, true, cx).on_click(cx.listener(move |room, _, _, cx| room.decide(&yes, Answer::Allow, cx))));
        asking(&l, false)
            .child(div().flex().items_start().gap(px(7.0)).child(div().h(px(18.0)).flex().items_center().child(glyph(sign, 18.0, orange(&l)))).child(div().flex_1().min_w_0().text_size(px(13.0)).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(asked(&a.title))))
            .when(!a.reason.is_empty(), |d| d.child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(l.soft).child(a.reason.clone())))
            .children(detail).child(buttons).into_any_element()
    }

    /// The questions of a client, one at a time. Omitting says nothing was answered.
    fn quiz(&mut self, a: &Approval, answers: Vec<(String, Vec<String>)>, whole: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let turn = self.parts.speech.turns.entry(a.id.clone()).or_insert_with(|| Turn::new(cx));
        let count = a.questions.len();
        let page = turn.page.min(count - 1);
        let ((light, away), under, focus) = (turn.place(window, cx), turn.cursor, turn.focus.clone());
        let q = &a.questions[page];
        let key = (a.id.clone(), q.id.clone());
        let picked = self.chosen.get(&key).cloned().unwrap_or_default();
        let field = self.parts.speech.others.get(&key).map(|f| f.0.clone());
        let written = field.as_ref().is_some_and(|f| !f.read(cx).value().trim().is_empty());
        let rows = q.options.iter().enumerate().map(|(n, (label, about))| {
            let (id, last) = (a.id.clone(), count);
            quiz::row(SharedString::from(format!("q{}{}{n}", a.id, q.id)), n, label, about, picked.contains(label), q.many, under == Some(n), l)
                .on_click(cx.listener(move |room, _, window, cx| room.pick(&id, page, n, last, window, cx)))
        }).collect::<Vec<_>>();
        let last = page + 1 == count;
        let ready = if last { whole } else { !answers[page].1.is_empty() };
        let go = |to: usize, id: String| cx.listener(move |room: &mut Room, _: &ClickEvent, _, cx| if let Some(t) = room.parts.speech.turns.get_mut(&id) { t.go(to); cx.notify(); });
        let back = quiz::arrow(SharedString::from(format!("back {}", a.id)), false, page > 0, l).on_click(go(page.saturating_sub(1), a.id.clone()));
        let on = quiz::arrow(SharedString::from(format!("on {}", a.id)), true, !last, l).on_click(go((page + 1).min(count - 1), a.id.clone()));
        let (no, send, keys, grab) = (a.id.clone(), a.id.clone(), a.clone(), focus.clone());
        // With what it is about on top, the reason goes with it.
        let over = (!a.reason.is_empty() && a.detail.is_empty()).then_some(a.reason.as_str());
        // One that shows first what the answer is about says what its buttons do with it.
        let whole_card = !a.detail.is_empty();
        let done = if whole_card && !a.yes.is_empty() { a.yes.clone() } else { t!("Responder").to_owned() };
        let about = whole_card.then(|| div().w_full().flex().flex_col().gap(px(6.0)).px(px(8.0)).pt(px(4.0)).pb(px(12.0))
            .child(div().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child(a.title.clone()))
            .child(div().id(SharedString::from(format!("about {}", a.id))).max_h(px(200.0)).overflow_y_scroll().flex().flex_col().gap(px(5.0)).text_size(px(13.0)).line_height(px(18.0))
                .children(a.detail.lines().map(|line| match line.split_once(". ").filter(|(n, _)| n.parse::<u32>().is_ok()) {
                    Some((n, words)) => div().flex().items_start().gap(px(8.0)).child(div().flex_none().w(px(14.0)).text_color(l.soft).font_features(crate::cards::tabular()).child(n.to_owned())).child(div().flex_1().min_w_0().child(words.to_owned())),
                    None => div().child(line.to_owned()),
                })))
            .when(!a.reason.is_empty(), |d| d.child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(l.soft).child(a.reason.clone()))));
        let buttons = div().w_full().flex().items_center().gap(px(7.0)).justify_end().px(px(4.0))
            .child(small(SharedString::from(format!("no {}", a.id)), if whole_card { t!("Cancelar") } else { t!("Omitir") }, false, true, cx).on_click(cx.listener(move |room, _, _, cx| room.decide(&no, Answer::Deny, cx))))
            .child(small(SharedString::from(format!("yes {}", a.id)), if last { done } else { t!("Siguiente").to_owned() }, true, ready, cx).on_click(cx.listener(move |room, _, _, cx| room.onward(&send, page, count, cx))));
        div().id(SharedString::from(format!("quiz {}", a.id))).w_full().track_focus(&focus)
            .on_key_down(cx.listener(move |room, e: &KeyDownEvent, window, cx| {
                let Some(t) = room.parts.speech.turns.get_mut(&keys.id) else { return };
                if !t.focus.is_focused(window) || e.keystroke.modifiers.modified() { return; }
                let q = &keys.questions[page];
                let Some(act) = quiz::act(&e.keystroke.key, t.cursor, q.options.len()) else { return };
                cx.stop_propagation();
                match act {
                    Act::Pick(n) => { t.cursor = Some(n); room.pick(&keys.id, page, n, count, window, cx) }
                    Act::To(n) => t.cursor = Some(n),
                    Act::Back => t.go(page.saturating_sub(1)),
                    Act::On => t.go((page + 1).min(count - 1)),
                    Act::Other => if let Some(f) = room.parts.speech.others.get(&(keys.id.clone(), q.id.clone())) { f.0.clone().update(cx, |f, cx| f.focus(window, cx)) },
                    Act::Go => room.onward(&keys.id, page, count, cx),
                    Act::Leave => window.blur(cx),
                }
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Left, move |_, window, cx| if !grab.contains_focused(window, cx) { grab.focus(window, cx) })
            .child(asking(&l, true).p(px(8.0)).gap(px(6.0)).overflow_hidden().children(about).child(quiz::head(over, &q.text, page, count, Some(back), Some(on), l))
                .child(div().w_full().relative().left(px(away)).opacity(light).flex().flex_col().gap(px(2.0)).children(rows)
                    .children(field.map(|f| quiz::other(q.options.len(), &f, written || under == Some(q.options.len()), q.many, l))))
                .child(buttons)).into_any_element()
    }
    /// Chooses or takes back an option. With only one to choose, the next question comes by itself.
    fn pick(&mut self, id: &str, page: usize, n: usize, count: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(q) = self.desk.read(|s| s.approvals.iter().find(|a| a.id == id).and_then(|a| a.questions.get(page).cloned())) else { return };
        let Some((value, _)) = q.options.get(n).cloned() else { return };
        let key = (id.to_owned(), q.id.clone());
        let all = self.chosen.entry(key.clone()).or_default();
        let on = !all.contains(&value);
        if !on { all.retain(|v| *v != value); } else if q.many { all.push(value); } else { *all = vec![value]; }
        if !q.many { if let Some(f) = self.parts.speech.others.get(&key) { f.0.clone().update(cx, |f, cx| if !f.value().is_empty() { f.set_value("", window, cx) }); } }
        cx.notify();
        if q.many || !on || page + 1 >= count { return; }
        let id = id.to_owned();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(180)).await;
            let _ = this.update(cx, |room, cx| if room.chosen.get(&key).is_some_and(|c| !c.is_empty()) && let Some(t) = room.parts.speech.turns.get_mut(&id) && t.page == page { t.go(page + 1); cx.notify(); });
        }).detach();
    }
    /// The next question, or the first one without an answer, or all of them go out.
    pub(super) fn onward(&mut self, id: &str, page: usize, count: usize, cx: &mut Context<Self>) {
        let Some(a) = self.desk.read(|s| s.approvals.iter().find(|a| a.id == id).cloned()) else { return };
        let answers: Vec<(String, Vec<String>)> = a.questions.iter().map(|q| {
            let key = (a.id.clone(), q.id.clone());
            let other = self.parts.speech.others.get(&key).map(|f| f.0.read(cx).value().to_string()).unwrap_or_default();
            (q.id.clone(), joined(self.chosen.get(&key).cloned().unwrap_or_default(), &other, q.many))
        }).collect();
        if answers[page.min(count - 1)].1.is_empty() { return; }
        let missing = answers.iter().position(|x| x.1.is_empty());
        if let Some(to) = if page + 1 < count { Some(page + 1) } else { missing } { if let Some(t) = self.parts.speech.turns.get_mut(id) { t.go(to); } return cx.notify(); }
        for (q, _) in &answers { self.chosen.remove(&(id.to_owned(), q.clone())); }
        self.decide(id, Answer::Chosen(answers), cx);
    }
}

/// The card that waits for an answer (`ApprovalCard`): a wash of ink, edged in orange when it asks for a permission.
pub(crate) fn asking(l: &Look, questions: bool) -> Div {
    div().w_full().flex().flex_col().gap(px(8.0)).p(px(12.0)).rounded(px(16.0)).bg(l.ink.opacity(0.06)).border_1().border_color(if questions { l.ink.opacity(0.18) } else { orange(l).opacity(0.45) })
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{joined, sign};
    #[test]
    fn each_permission_has_its_symbol() {
        assert_eq!(sign("¿Ejecuto este comando delicado?"), "terminal");
        assert_eq!(sign("¿Dejo que el comando se conecte a internet?"), "globe");
        assert_eq!(sign("Ejecutar otra cosa"), "hand");
    }
    #[test]
    fn another_answer_takes_the_place_of_one_or_joins_many() {
        assert_eq!(joined(vec!["a".into()], "  ", false), ["a"]);
        assert_eq!(joined(vec!["a".into()], "b", false), ["b"]);
        assert_eq!(joined(vec!["a".into()], "b", true), ["a", "b"]);
    }
}
