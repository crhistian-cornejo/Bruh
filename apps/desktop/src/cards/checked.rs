//! Under an answer, what came out of reviewing its citations (`bruh_papers::review`): how many hold and which do not. It is only
//! done with Bruh Ciencia on, away from the window and one answer at a time, since it reads whole documents.
use super::{Answer, blocks::Block};
use crate::{feel::{arrive, drawer, ease_out, tap, tint}, look::*, outputs::find};
use bruh_papers::review::{self, Check, Place, Verdict};
use gpui::{prelude::*, *};
use std::{rc::Rc, sync::LazyLock};

static GATE: LazyLock<futures::lock::Mutex<()>> = LazyLock::new(Default::default);

#[derive(Default)]
pub struct State { /** The words to look at, until they are. */ text: Option<String>, all: Option<Rc<Vec<Check>>>, pub open: bool, turn: u64, born: Option<std::time::Instant> }
impl State {
    pub fn of(text: &str, blocks: &[Block], before: &State) -> State {
        let loose = blocks.iter().any(|b| matches!(b, Block::Chart(c) if c.spec.origin.is_none()));
        State { text: (loose || review::worth(text)).then(|| text.to_owned()), turn: before.turn + 1, open: before.open, ..State::default() }
    }
}
impl State {
    /// The links whose citation does not agree, in the order of the answer.
    pub fn failed(&self) -> Vec<&str> { self.all.iter().flat_map(|a| a.iter()).filter(|c| matches!(c.verdict, Verdict::Wrong(_))).map(|c| c.url.as_str()).collect() }
}
/// Starts it the first time the answer is drawn with Ciencia on.
pub fn start(a: &mut Answer, cx: &mut Context<Answer>) {
    if a.review.text.is_none() { return; }
    let Some(desk) = super::shelf(cx).desk.clone().filter(|d| d.read(|s| s.prefs.science.on)) else { return };
    let Some(text) = a.review.text.take() else { return };
    // The numbers of a chart that a model wrote have no file to compare them with.
    let loose: Vec<Check> = a.blocks.iter().filter_map(|b| if let Block::Chart(c) = b { c.spec.origin.is_none().then(|| c.spec.title.clone().unwrap_or(t!("Gráfica").into())) } else { None })
        .map(|label| Check { label, url: String::new(), verdict: Verdict::Unknown(t!("Sus números los escribió el modelo: no salen de un archivo.").into()) }).collect();
    let turn = a.review.turn;
    cx.spawn(async move |this, cx| {
        let _one = GATE.lock().await;
        // Nobody waits for an answer that is no longer there.
        if this.upgrade().is_none() { return; }
        let mut all = cx.background_executor().spawn(async move {
            let (known, cards) = (crate::scholar::works(&desk.home), crate::bases::records(&desk.home));
            review::review(&text, &known, &cards, &|url| find::place(url).map(|(path, t)| (path, Place { page: t.page, find: t.find, sheet: t.sheet, cell: t.cell })))
        }).await;
        all.extend(loose);
        let _ = this.update(cx, |a, cx| if a.review.turn == turn { (a.review.all, a.review.born) = (Some(Rc::new(all)), Some(std::time::Instant::now())); cx.notify(); });
    }).detach();
}
/// «3 citas comprobadas», «1 de 3 citas no coincide · 1 sin comprobar».
fn summary(all: &[Check]) -> String {
    let wrong = all.iter().filter(|c| matches!(c.verdict, Verdict::Wrong(_))).count();
    let unknown = all.iter().filter(|c| matches!(c.verdict, Verdict::Unknown(_))).count();
    let looked = all.len() - unknown;
    let mut said = match (wrong, looked) {
        (0, 0) => String::new(), (0, 1) => t!("1 cita comprobada").into(), (0, n) => tf!("{n} citas comprobadas", n = n),
        (1, 1) => t!("1 cita no coincide").into(), (1, n) => tf!("1 de {n} citas no coincide", n = n), (w, n) => tf!("{w} de {n} citas no coinciden", w = w, n = n),
    };
    if unknown > 0 { if !said.is_empty() { said += " · "; } said += &tf!("{unknown} sin comprobar", unknown = unknown); }
    said
}
fn sign(v: &Verdict) -> &'static str { match v { Verdict::Right => "check", Verdict::Wrong(_) => "triangle-alert", Verdict::Unknown(_) => "circle-dashed" } }

pub fn row(a: &Answer, cx: &mut Context<Answer>) -> Option<AnyElement> {
    let all = a.review.all.clone().filter(|all| !all.is_empty())?;
    let l = Look::of(cx);
    let wrong = all.iter().any(|c| matches!(c.verdict, Verdict::Wrong(_)));
    let icon = if wrong { "triangle-alert" } else if all.iter().any(|c| c.verdict == Verdict::Right) { "check" } else { "circle-dashed" };
    let words = SharedString::from(summary(&all));
    let (said, open, id) = (words.clone(), a.review.open, a.id.clone());
    let chev = crate::speech::chevron(format!("check-c-{id}"), open, 10.0, l.soft, 0.0, 90.0);
    // One that fails is read at once; the rest waits to be looked for.
    let rest = if wrong { l.ink } else { l.soft };
    let head = tap(SharedString::from(format!("check-head-{id}")), move |p, _, _| { let ink = tint(rest, l.ink, p.light); div().h(px(28.0)).flex().items_center().gap(px(7.0)).text_size(text::NOTE).line_height(px(16.0)).text_color(ink).child(glyph(icon, 14.0, ink)).child(said).child(chev) })
        .aria_label(words).on_click(cx.listener(|a, _, _, cx| { a.review.open = !a.review.open; cx.notify(); }));
    let key = id.clone();
    let list = drawer(SharedString::from(format!("check-in-{id}")), open, move |_, _| {
        // The ones to look at go first.
        let mut order: Vec<&Check> = all.iter().collect();
        order.sort_by_key(|c| match c.verdict { Verdict::Wrong(_) => 0, Verdict::Unknown(_) => 1, Verdict::Right => 2 });
        div().w_full().pt(px(2.0)).pb(px(4.0)).flex().flex_col().gap(px(1.0)).children(order.into_iter().enumerate().map(|(n, c)| {
            let (why, ink) = match &c.verdict { Verdict::Right => (None, l.soft), Verdict::Wrong(w) => (Some(w.clone()), l.ink), Verdict::Unknown(w) => (Some(w.clone()), l.soft) };
            let url = c.url.clone();
            // Two citations of the same page are told apart by what they look for.
            let find = c.url.rsplit_once('#').map(|(_, a)| find::Target::read(a).find).filter(|f| !f.is_empty()).map_or(String::new(), |f| format!(" · {}", tf!("«{t}»", t = f)));
            div().id(SharedString::from(format!("check-{key}-{n}"))).w_full().flex().items_start().gap(px(8.0)).px(px(6.0)).py(px(4.0)).rounded(corner::SMALL)
                .when(!url.is_empty(), |d| d.cursor_pointer().hover(|d| d.bg(l.ink.opacity(0.05))).on_click(move |click, window, cx| super::follow(&url, click, window, cx)))
                .child(div().h(px(16.0)).flex().items_center().flex_none().child(glyph(sign(&c.verdict), 13.0, ink)))
                .child(div().flex_1().min_w_0().flex().flex_col().text_size(text::NOTE).line_height(px(16.0)).child(div().truncate().child(format!("{}{find}", c.label))).children(why.map(|w| div().text_size(text::SMALL).line_height(px(15.0)).text_color(l.soft).child(w))))
        })).child(div().px(px(6.0)).pt(px(3.0)).text_size(text::SMALL).line_height(px(15.0)).text_color(l.soft).child(t!("Bruh busca cada frase y cada cifra en la fuente citada. No juzga si la conclusión es correcta."))).into_any_element()
    });
    let whole = div().w_full().mt(px(3.0)).flex().flex_col().items_start().child(head).child(list);
    let fresh = a.review.born.is_some_and(|b| b.elapsed().as_millis() < 600) && !cx.reduce_motion();
    Some(if fresh { arrive(SharedString::from(format!("check-foot-{id}")), whole, 0.3, point(0.0, 8.0), ease_out).into_any_element() } else { whole.into_any_element() })
}

#[cfg(test)]
mod tests {
    use super::{Check, Verdict, summary};
    #[test]
    fn the_line_says_what_fails_first() {
        let of = |r: usize, w: usize, u: usize| { let one = |v: Verdict| Check { label: "a".into(), url: String::new(), verdict: v }; summary(&[vec![one(Verdict::Right); r], vec![one(Verdict::Wrong("x".into())); w], vec![one(Verdict::Unknown("x".into())); u]].concat()) };
        assert_eq!([of(3, 0, 0), of(1, 0, 0), of(2, 1, 0), of(1, 2, 1), of(0, 0, 2), of(0, 1, 0)], ["3 citas comprobadas", "1 cita comprobada", "1 de 3 citas no coincide", "2 de 3 citas no coinciden · 1 sin comprobar", "2 sin comprobar", "1 cita no coincide"]);
    }
}
