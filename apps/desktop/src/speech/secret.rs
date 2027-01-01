//! The card where a key or a password is written (`request_secret`). What is written is only in its fields, hidden, until it is saved:
//! it is never a message of the conversation, and the notch, the call and the phone only say that it is asked for.
use super::{ask::{asking, small}, tip::tip};
use crate::{feel::tap, look::*, room::Room};
use bruh_core::model::{Answer, Approval, Hidden};
use bruh_ui::components::plain_input;
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};

/// The place of a page, which is what one looks at before giving anything.
fn host(url: &str) -> Option<&str> {
    let place = url.strip_prefix("https://")?.split(['/', '?', '#', '\\']).next()?;
    // What goes before an at sign is there to look like another place.
    (!place.is_empty() && !place.contains('@')).then_some(place.strip_prefix("www.").unwrap_or(place))
}

/// The fields of a card, made when it is first seen. One that is leaving has none.
fn fields(room: &mut Room, a: &Approval, window: &mut Window, cx: &mut Context<Room>) -> Vec<Entity<InputState>> {
    let waits = room.desk.read(|s| s.approvals.iter().any(|b| b.id == a.id));
    a.secrets.iter().enumerate().filter_map(|(n, blank)| {
        let key = (a.id.clone(), blank.name.clone());
        if let Some(f) = room.parts.speech.others.get(&key) { return Some(f.0.clone()); }
        if !waits { return None; }
        let field = cx.new(|cx| InputState::new(window, cx).masked(true));
        let card = a.clone();
        let sub = cx.subscribe_in(&field, window, move |room: &mut Room, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => cx.notify(),
            // To the next one, and from the last one it is saved.
            InputEvent::PressEnter { .. } => match card.secrets.get(n + 1).and_then(|b| room.parts.speech.others.get(&(card.id.clone(), b.name.clone()))) {
                Some(next) => next.0.clone().update(cx, |f, cx| f.focus(window, cx)),
                None => save(room, &card, window, cx),
            },
            _ => {}
        });
        room.parts.speech.others.insert(key, (field.clone(), sub));
        Some(field)
    }).collect()
}
fn save(room: &mut Room, a: &Approval, window: &mut Window, cx: &mut Context<Room>) {
    let all: Vec<_> = a.secrets.iter().filter_map(|b| room.parts.speech.others.get(&(a.id.clone(), b.name.clone())).map(|f| (b.name.clone(), f.0.clone()))).collect();
    let said: Vec<(String, Hidden)> = all.iter().map(|(name, f)| (name.clone(), Hidden(f.read(cx).value().to_string()))).collect();
    if said.len() != a.secrets.len() || said.iter().any(|s| s.1.0.trim().is_empty()) { return; }
    room.decide(&a.id, Answer::Secret(said), cx);
    clear(room, a, window, cx);
}
/// Nothing of it is left in the window.
fn clear(room: &mut Room, a: &Approval, window: &mut Window, cx: &mut Context<Room>) {
    for b in &a.secrets { if let Some((f, _)) = room.parts.speech.others.remove(&(a.id.clone(), b.name.clone())) { f.update(cx, |f, cx| f.set_value("", window, cx)); } }
}

pub(super) fn card(room: &mut Room, a: &Approval, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let all = fields(room, a, window, cx);
    let ready = all.len() == a.secrets.len() && all.iter().all(|f| !f.read(cx).value().trim().is_empty());
    let several = a.secrets.len() > 1;
    let head = div().flex().items_start().gap(px(7.0))
        .child(div().h(px(18.0)).flex_none().flex().items_center().child(glyph("key", 18.0, l.ink)))
        .child(div().flex_1().min_w_0().text_size(px(13.0)).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(a.title.clone()))
        .child(tip(format!("private {}", a.id), t!("El modelo no la ve ni queda en la conversación.")).child(div().h(px(18.0)).flex_none().flex().items_center().gap(px(4.0)).text_size(px(11.0)).text_color(l.soft).child(glyph("shield-check", 14.0, l.soft)).child(t!("Privado"))));
    let link = host(&a.detail).map(|host| {
        let url = a.detail.clone();
        div().flex().child(tap(SharedString::from(format!("page {}", a.id)), { let host = host.to_owned(); move |p, _, _| div().flex().items_center().gap(px(4.0)).text_size(px(12.0)).line_height(px(17.0)).text_color(l.ink.opacity(0.75 + 0.25 * p.light)).child(div().underline().child(host.clone())).child(glyph("external-link", 12.0, l.soft)) })
            .aria_label(tf!("Abrir {page}", page = host)).on_click(move |_, _, cx| cx.open_url(&url)))
    });
    let rows = a.secrets.iter().enumerate().map(|(n, blank)| {
        let field = all.get(n).cloned();
        let seen = window.use_keyed_state(SharedString::from(format!("seen {} {n}", a.id)), cx, |_, _| false);
        let hidden = !*seen.read(cx);
        let eye = field.clone().map(|f| tip(format!("tip eye {} {n}", a.id), if hidden { t!("Mostrar") } else { t!("Ocultar") }).edge(super::tip::Edge::Trailing).child(
            tap(SharedString::from(format!("eye {} {n}", a.id)), move |p, _, _| div().size(px(24.0 * p.scale)).flex().items_center().justify_center().rounded(px(7.0)).bg(l.ink.opacity(0.08 * p.light)).child(glyph(if hidden { "eye" } else { "eye-off" }, 15.0 * p.scale, l.soft))).size(px(24.0))
                .on_click(cx.listener(move |_, _, window, cx| { seen.update(cx, |s, _| *s = hidden); f.update(cx, |f, cx| f.set_masked(!hidden, window, cx)); cx.notify(); }))));
        div().w_full().flex().flex_col().gap(px(4.0))
            .when(several, |d| d.child(div().text_size(px(11.5)).line_height(px(15.0)).text_color(l.soft).child(blank.label.clone())))
            .child(div().w_full().h(px(32.0)).pl(px(6.0)).pr(px(4.0)).flex().items_center().gap(px(4.0)).rounded(px(9.0)).bg(l.ink.opacity(0.06)).border_1().border_color(l.ink.opacity(0.12))
                .child(div().flex_1().min_w_0().children(field.map(|f| plain_input(&f).text_size(px(13.0)).aria_label(blank.label.clone())))).children(eye))
    }).collect::<Vec<_>>();
    let (no, yes) = (a.clone(), a.clone());
    let buttons = div().flex().items_center().gap(px(7.0)).justify_end()
        .child(small(SharedString::from(format!("no {}", a.id)), t!("Ahora no"), false, true, cx).on_click(cx.listener(move |room, _, window, cx| { room.decide(&no.id, Answer::Deny, cx); clear(room, &no, window, cx); })))
        .child(small(SharedString::from(format!("yes {}", a.id)), t!("Guardar"), true, ready, cx).on_click(cx.listener(move |room, _, window, cx| save(room, &yes, window, cx))));
    asking(&l, true).child(head)
        .when(!a.reason.is_empty(), |d| d.child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(l.soft).child(a.reason.clone())))
        .children(link).children(rows).child(buttons).into_any_element()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_page_says_its_true_place() {
        assert_eq!(super::host("https://www.acme.dev/keys?x=1"), Some("acme.dev"));
        assert_eq!(super::host("https://dashboard.instabox.sh"), Some("dashboard.instabox.sh"));
        assert!(super::host("http://acme.dev").is_none() && super::host("https://acme.dev@otro.com/").is_none() && super::host("").is_none());
    }
}
