//! The card of a notice of the company: what failed, the step, going on in the chat, not being looked at, and closing.
use crate::speech::tip::Named as _;
use super::{balloon::{Act, WIDTH, ground}, hub::Hub};
use crate::{life::Press, look::{icon, press}};
use bruh_system::companion::Remark;
use gpui::{prelude::*, *};

/// About how tall it comes out, to choose above or below before it is drawn.
pub fn height(r: &Remark) -> f32 {
    let lines = [&r.problem, &r.step].iter().map(|t| if t.is_empty() { 0 } else { t.chars().count().div_ceil(33).max(1) }).sum::<usize>() as f32;
    8.0 * 2.0 + 8.0 + 18.0 + 5.0 + lines * 16.0 + 22.0
}

/// A button of the card: what was said is closed, and then what it asks.
fn does(hub: &Entity<Hub>, what: Option<Press>) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let hub = hub.clone();
    move |_, _, cx| hub.update(cx, |h, cx| {
        match what.clone() { Some(what) => h.act(Act::Company(what), cx), None => h.bubble_hush(cx) }
        h.flush(cx);
        cx.notify();
    })
}

pub fn card(hub: &Entity<Hub>, r: Remark, more: bool, k: f32) -> Div {
    let (white, ink, line) = (hsla(0.0, 0.0, 1.0, 1.0), hsla(0.0, 0.0, 0.0, 0.88), hsla(0.0, 0.0, 1.0, 0.17));
    let font = if cfg!(windows) { "Segoe UI" } else { ".AppleSystemUIFontRounded" };
    let accent: Hsla = rgb(0x0A84FF).into();
    let words = |text: &str| div().text_size(px(13.0 * k)).line_height(px(16.0 * k)).child(text.to_owned());
    let small = |id: &'static str, symbol: &'static str, tip: &'static str| press(div().id(id).w(px(25.0 * k)).h(px(22.0 * k)).flex().items_center().justify_center())
        .aria_label(tip).says(tip, "").child(icon(symbol).size(px(14.0 * k)).text_color(white.opacity(0.75)));
    let mut card = div().relative().flex().flex_col().gap(px(5.0 * k)).w(px(WIDTH * k)).px(px(12.0 * k)).py(px(9.0 * k)).font_family(font).text_color(white).child(ground(17.0 * k, ink, line));
    card = if r.step.is_empty() { card.child(words(&r.problem).font_weight(FontWeight::MEDIUM)) }
        else { card.child(words(&r.problem).font_weight(FontWeight::BOLD)).child(words(&r.step).text_color(white.opacity(0.9))) };
    let open = hub.clone();
    let reply = press(div().id("reply").flex().items_center().gap(px(5.0 * k)).h(px(22.0 * k)).text_size(px(12.0 * k)).font_weight(FontWeight::SEMIBOLD).text_color(accent))
        .child(icon("reply").size(px(14.0 * k)).text_color(white)).child(t!("Seguir en el chat")).on_click(does(hub, Some(Press::Answer(r.text()))));
    let dots = small("more", "ellipsis", t!("Más opciones")).on_click(move |_, _, cx| open.update(cx, |h, cx| { if let Some(b) = &mut h.bubble { b.more = !b.more; } cx.notify(); }));
    card = card.child(div().flex().items_center().gap(px(1.0 * k)).mr(px(-5.0 * k)).child(reply).child(div().flex_1()).child(dots)
        .child(small("close", "x", t!("Cerrar")).on_click(does(hub, None))));
    if more {
        let row = |id: &'static str, symbol: &'static str, text: String, what: Press| press(div().id(id).flex().items_center().gap(px(7.0 * k)).h(px(24.0 * k)).px(px(8.0 * k)).rounded(px(6.0 * k)).whitespace_nowrap())
            .child(icon(symbol).size(px(14.0 * k)).text_color(white)).child(text).on_click(does(hub, Some(what)));
        let mut menu = div().absolute().right(px(8.0 * k)).bottom(px(32.0 * k)).flex().flex_col().p(px(4.0 * k)).rounded(px(10.0 * k)).bg(rgb(0x2a2a2c)).border_1().border_color(line).text_size(px(12.0 * k)).shadow(vec![crate::look::shadow(0.24, 16.0, 5.0)]);
        if !r.bundle.is_empty() { menu = menu.child(row("mute", "eye-off", tf!("No mirar {}", r.app), Press::Mute { bundle: r.bundle.clone(), app: r.app.clone() })); }
        card = card.child(menu.child(row("pause", "moon", t!("Pausar avisos una hora").into(), Press::Pause)));
    }
    card
}
