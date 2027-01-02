//! What is read at the right: one pull request, with what can be done with it over it, and its summary or its lines.
use bruh_ui::components::{Cut, Key, Question, key};
use super::*;
use crate::{sides::list::ago, typing::menu::{self, Entry}};
use bruh_core::{model::now, pulls::{Checks, State as Life}};
use gpui_component::input::Textarea;

/// How wide what is read gets, however wide the page is.
const PAGE: f32 = 760.0;

pub(super) fn read(room: &mut Room, width: f32, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let s = &room.parts.pulls;
    let Some(at) = s.chosen.clone() else { return div().into_any_element() };
    let kept = s.details.get(&at);
    let trouble = kept.and_then(|k| k.trouble.clone());
    let Some(d) = kept.and_then(|k| k.value.clone()) else {
        return match trouble {
            Some(why) => stuck(&why, (at.0.host == "github.com").then(|| field::address(&at.0, at.1)), cx),
            None => div().size_full().flex().items_center().justify_center().child(bruh_ui::components::Spinner::new(l.soft)).into_any_element(),
        };
    };
    let tab = room.parts.pulls.tab;
    let bar = bar(&d, tab, width, cx);
    let body = match tab {
        Tab::Summary => {
            let inside = div().w_full().flex().justify_center().child(div().w_full().max_w(px(PAGE)).flex().flex_col().gap(px(20.0)).px(px(PAD + 2.0)).pt(px(12.0)).pb(px(24.0))
                .child(title(&at, &d, cx)).children(overview::parts(room, &at, &d, cx)));
            scrolled(room, inside, cx)
        }
        Tab::Changes => diff::changes(room, &at, width, cx),
    };
    let notice = trouble.map(|why| div().flex_none().px(px(PAD)).pb(px(6.0)).flex().items_center().gap(px(7.0)).text_size(text::SMALL).line_height(px(15.0))
        .child(glyph("triangle-alert", 13.0, l.wait)).child(div().flex_1().min_w_0().line_clamp(2).child(why.words())));
    let foot = foot(room, &at, &d, cx);
    div().size_full().flex().flex_col().child(bar).children(notice).child(div().flex_1().min_h_0().w_full().child(body)).children(foot).into_any_element()
}
fn scrolled(room: &Room, inside: Div, cx: &mut Context<Room>) -> AnyElement {
    let scroll = room.parts.pulls.read_scroll.clone();
    let off = scroll.clone();
    crate::frost::fade_edges(
        div().id("pull-read").size_full().overflow_y_scroll().track_scroll(&scroll).on_scroll(cx.listener(|_, _, _, cx| cx.notify())).child(inside),
        move |_| {
            let at = f32::from(-off.offset().y);
            (px(if at > 2.0 { 14.0 } else { 0.0 }), px(if f32::from(off.max_offset().y) - at > 2.0 { 18.0 } else { 0.0 }))
        },
    ).size_full().into_any_element()
}
fn title(at: &At, d: &Detail, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let p = &d.pull;
    let rule = || div().w(px(1.0)).h(px(12.0)).flex_none().bg(l.ink.opacity(0.14));
    div().w_full().flex().flex_col().gap(px(8.0))
        .child(div().text_size(px(20.0)).line_height(px(26.0)).font_weight(FontWeight::SEMIBOLD).child(p.title.clone()))
        .child(div().flex().flex_wrap().items_center().gap_x(px(9.0)).gap_y(px(3.0)).text_size(text::BODY).line_height(px(18.0)).text_color(l.soft)
            .child(div().flex().items_center().gap(px(7.0)).child(face(&p.author, &p.picture, 18.0, cx)).child(div().text_color(l.ink).child(p.author.clone())))
            .child(rule()).child(format!("{}#{}", at.0.name, p.number)).child(rule()).child(ago(p.updated, now())))
}

/// Where it goes and what is done with it, in one line. When the words do not fit, those of the review go first and then those of the last step.
fn bar(d: &Detail, tab: Tab, width: f32, cx: &mut Context<Room>) -> Div {
    let p = &d.pull;
    let own = p.author.eq_ignore_ascii_case(&d.viewer);
    let open = p.state == Life::Open;
    let pages = [t!("Resumen"), t!("Cambios")];
    let next = if !open { None } else if p.draft && (own || !d.methods.is_empty()) { Some((Kind::Ready, "circle-check", t!("Marcar como lista"))) }
        else if !p.draft && !p.conflict && !d.methods.is_empty() { Some((Kind::Merge, "git-merge", t!("Fusionar"))) } else { None };
    let review = t!("Revisar");
    let fixed = 2.0 * PAD + pages.iter().map(|w| takes(w, false) + 6.0).sum::<f32>() + BUTTON + 24.0;
    let step = next.map_or(0.0, |n| takes(n.2, true) + 6.0);
    let review_words = fixed + step + takes(review, true) <= width;
    let step_words = fixed + step + BUTTON <= width;
    let named = |id: &'static str, icon: &'static str, words: &'static str, spoken: bool, strong: bool, cx: &mut Context<Room>| button(id, icon, if spoken { words } else { "" }, strong, cx).aria_label(words);
    let look = tip("tip pull-review", review).below().quiet(review_words).child(named("pull-review", "eye", review, review_words, false, cx).on_click(cx.listener(|room, e: &ClickEvent, window, cx| reviews(room, e.position(), window, cx))));
    let step = next.map(|(kind, icon, words)| tip("tip pull-step", words).edge(Edge::Trailing).below().quiet(step_words)
        .child(named("pull-step", icon, words, step_words, true, cx).on_click(cx.listener(move |room, _, window, cx| super::ask(room, kind, window, cx)))));
    div().flex_none().w_full().h(px(kit::TOOLS)).flex().items_center().gap(px(6.0)).px(px(PAD))
        .child(choices(vec![("pull-summary".into(), pages[0].into(), tab == Tab::Summary), ("pull-changes".into(), pages[1].into(), tab == Tab::Changes)], true, cx, |room, i, cx| turn(room, [Tab::Summary, Tab::Changes][i], cx)))
        .child(div().flex_1()).child(look).children(step)
        .child(sides::bare("pull-more", "ellipsis", t!("Más"), false, cx).says(t!("Más"), "").on_click(cx.listener(|room, e: &ClickEvent, window, cx| more(room, e.position(), window, cx))))
}
/// Who looks at it: an agent, or the user with their name on it.
pub(super) fn reviews(room: &mut Room, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    let Some(d) = room.parts.pulls.detail() else { return };
    let me = cx.weak_entity();
    let (open, own) = (d.pull.state == Life::Open, d.pull.author.eq_ignore_ascii_case(&d.viewer));
    let agent = |fix: bool| { let me = me.clone(); move |window: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| hand_over(room, fix, window, cx)); } };
    let does = |kind: Kind| { let me = me.clone(); move |window: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| super::ask(room, kind, window, cx)); } };
    let mut entries = vec![Entry::row(t!("Revisar con un agente"), agent(false)).icon("eye")];
    if open { entries.push(Entry::row(t!("Corregir con un agente"), agent(true)).icon("wrench")); }
    entries.push(Entry::line());
    // GitHub does not let anyone review their own.
    if open && !own { entries.push(Entry::row(t!("Aprobar"), does(Kind::Approve)).icon("check")); entries.push(Entry::row(t!("Pedir cambios"), does(Kind::Changes)).icon("pencil")); }
    entries.push(Entry::row(t!("Comentar"), does(Kind::Comment)).icon("message-square"));
    menu::open(entries, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx);
}
fn more(room: &mut Room, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    let Some(d) = room.parts.pulls.detail() else { return };
    let me = cx.weak_entity();
    let url = d.pull.url.clone();
    let mut entries = vec![];
    if overview::web(&url) { let there = url.clone(); entries.push(Entry::row(t!("Abrir en GitHub"), move |_, cx| cx.open_url(&there)).icon("external-link")); }
    entries.push(Entry::row(t!("Copiar enlace"), move |_, cx| crate::shortcuts::copy(url.clone(), cx)).icon("copy"));
    if d.pull.state == Life::Open && (!d.methods.is_empty() || d.pull.author.eq_ignore_ascii_case(&d.viewer)) {
        entries.push(Entry::line());
        entries.push(Entry::row(t!("Cerrar sin fusionar"), move |window, cx| { let _ = me.update(cx, |room, cx| super::ask(room, Kind::Close, window, cx)); }).icon("circle-x").danger(true));
    }
    menu::open(entries, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx);
}
/// Only while something is asked, or was just done.
fn foot(room: &mut Room, at: &At, d: &Detail, cx: &mut Context<Room>) -> Option<Div> {
    let l = Look::of(cx);
    let s = &room.parts.pulls;
    let frame = div().flex_none().w_full().px(px(PAD)).py(px(12.0)).border_t_1().border_color(l.ink.opacity(0.09));
    if let Some(ask) = s.ask.as_ref().filter(|a| a.at == *at) { return Some(frame.child(question(ask, d, cx))); }
    s.done.as_ref().filter(|d| d.0 == *at).map(|d| frame.flex().items_center().gap(px(6.0)).text_size(text::NOTE).child(glyph("circle-check", 14.0, l.good)).child(d.1))
}
fn question(ask: &Ask, d: &Detail, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let p = &d.pull;
    let title = match ask.kind { Kind::Comment => t!("¿Publicar el comentario?"), Kind::Approve => t!("¿Aprobar la pull request?"), Kind::Changes => t!("¿Pedir cambios?"), Kind::Ready => t!("¿Marcar como lista?"), Kind::Merge => t!("¿Fusionar la pull request?"), Kind::Close => t!("¿Cerrar sin fusionar?") };
    let (says, yes, icon) = match ask.kind {
        Kind::Comment => (t!("El comentario se publica en GitHub con tu cuenta.").to_owned(), t!("Publicar comentario"), "message-square"),
        Kind::Approve => (tf!("Apruebas la #{n} en GitHub con tu cuenta.", n = p.number), t!("Aprobar"), "check"),
        Kind::Changes => (tf!("Pides cambios a la #{n} en GitHub con tu cuenta.", n = p.number), t!("Pedir cambios"), "pencil"),
        Kind::Ready => (tf!("La #{n} deja de ser borrador y se avisa a quien revisa.", n = p.number), t!("Marcar como lista"), "circle-check"),
        Kind::Merge => (tf!("Se fusiona {branch} en {base} en GitHub. Desde aquí no se puede deshacer.", branch = p.branch, base = p.base), t!("Fusionar"), "git-merge"),
        Kind::Close => (tf!("La #{n} se cierra sin fusionar.", n = p.number), t!("Cerrar sin fusionar"), "circle-x"),
    };
    let failing = ask.kind == Kind::Merge && p.checks == Checks::Failed;
    let field = ask.field.as_ref().map(|field| div().w_full().px(px(2.0)).py(px(3.0)).rounded(corner::TILE).bg(l.ink.opacity(0.055)).text_size(text::BODY)
        .capture_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" { cx.stop_propagation(); super::back(room, window, cx); }
            else if e.keystroke.key == "enter" && e.keystroke.modifiers.secondary(cx) { cx.stop_propagation(); send(room, cx) }))
        .child(Textarea::new(field).appearance(false)));
    let methods = (ask.kind == Kind::Merge && ask.methods.len() > 1).then(|| {
        let all = ask.methods.iter().enumerate().map(|(i, m)| (SharedString::from(format!("merge-{i}")), m.title().into(), ask.method == Some(*m))).collect();
        div().flex().child(choices(all, false, cx, |room, i, cx| {
            if let Some(ask) = room.parts.pulls.ask.as_mut().filter(|a| !a.sending) { ask.method = ask.methods.get(i).copied(); }
            cx.notify();
        }).flex_wrap())
    });
    let sending = ask.sending;
    let (loses, warns) = (ask.kind == Kind::Close, failing || ask.kind == Kind::Changes);
    let card = Question::new(icon, title).ink(if loses { l.bad } else if warns { l.wait } else { l.ink }).says(says)
        .when(sending, |q| q.aside(bruh_ui::components::Spinner::new(l.soft)))
        .key(key("pull-cancel", t!("Cancelar"), Key::Keep, Cut::FULL, cx).when(sending, |d| d.opacity(0.4)).on_click(cx.listener(|room, _, window, cx| if room.parts.pulls.ask.as_ref().is_some_and(|a| !a.sending) { super::back(room, window, cx); })))
        .key(key("pull-yes", yes, if loses { Key::Loses } else { Key::Yes }, Cut::FULL, cx).when(sending, |d| d.opacity(0.4)).on_click(cx.listener(|room, _, _, cx| send(room, cx))));
    div().w_full().child(card.when(failing, |d| d.with(div().flex().items_center().gap(px(6.0)).text_size(text::NOTE).child(glyph("triangle-alert", 13.0, l.wait)).child(t!("Hay comprobaciones que fallan."))))
        .when_some(field, Question::with).when_some(methods, Question::with)
        .when_some(ask.why.clone(), |q, why| q.with(div().flex().items_start().gap(px(6.0)).text_size(text::NOTE).line_height(px(17.0)).child(glyph("triangle-alert", 13.0, l.bad)).child(div().flex_1().min_w_0().line_clamp(4).child(why)))))
}
