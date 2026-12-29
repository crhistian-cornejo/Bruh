//! The small pieces the pages share.
use super::*;

/// Frosted overlay pill shared by the hero controls so siblings match in fill, scale and height.
pub(super) fn hero_pill(id: &'static str, symbol: Option<&'static str>, label: &'static str, dark: bool) -> crate::feel::Tap {
    tap(id, move |p, _, _| {
        let (bg, text) = if dark {
            (white().opacity(0.14 + 0.08 * p.light), Hsla::from(rgb(0xf2f2f2)))
        } else {
            (white().opacity(0.82 + 0.12 * p.light), Hsla::from(rgb(0x1a1a1a)))
        };
        div()
            .h(px(28.0))
            .px(px(12.0))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .rounded_full()
            .bg(bg)
            .when(!dark, |d| d.shadow(vec![shadow(0.06, 6.0, 1.5)]))
            .text_color(text)
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .when_some(symbol, |d, sym| d.child(glyph(sym, 13.0, text.opacity(0.88))))
            .child(label)
    })
    .h(px(28.0))
}

pub(super) fn resolve_dark(window: &Window, cx: &mut App) -> bool {
    let system = match std::env::var("BRUH_LOOK").as_deref() {
        Ok("claro") => false,
        Ok("oscuro") => true,
        _ => matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
    };
    super::super::dark(system, cx)
}

pub(super) fn client_mark(client: Client, ink: Hsla) -> Div {
    let drawn = if matches!(client, Client::Codex | Client::Cursor | Client::Claude) { 22.0 } else { 18.0 };
    let at = px((20.0 - drawn) / 2.0);
    let seat = div().relative().size(px(20.0));
    let data = crate::speech::brand::drawing(client);
    if crate::speech::brand::mono(client) {
        seat.child(svg().data(data).absolute().left(at).top(at).size(px(drawn)).text_color(ink))
    } else {
        seat.child(img(ImageSource::Image(crate::speech::brand::image(client))).absolute().left(at).top(at).size(px(drawn)))
    }
}

/// What each row offers. Quiet, in the ink of the text: the one that goes on is the only strong one.
pub(super) fn action_pill(id: impl Into<ElementId>, words: &'static str, ink: Hsla) -> crate::feel::Tap {
    tap(id, move |p, _, _| {
        div()
            .h(px(26.0))
            .px(px(11.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(ink.opacity(0.08 + 0.06 * p.light))
            .text_color(ink)
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .child(words)
    })
    .h(px(26.0))
    .aria_label(words)
}

pub(super) fn heading(title: &'static str, note: impl Into<SharedString>, ink: Hsla, soft: Hsla) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(div().text_size(px(20.0)).line_height(px(26.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(title))
        .child(div().text_size(px(13.0)).line_height(px(18.0)).text_color(soft).child(note.into()))
}

/// How the accounts are, in a few words. It never says that none is installed when one only waits for its session.
pub(super) fn accounts_status(accounts: &[Account]) -> SharedString {
    match accounts.iter().filter(|a| **a == Account::Ready).count() {
        0 if accounts.contains(&Account::Checking) => t!("Buscando tus cuentas…").into(),
        0 if accounts.contains(&Account::SignedOut) => Account::SignedOut.note().into(),
        0 => Account::Missing.note().into(),
        1 => t!("1 lista").into(),
        n => tf!("{n} listas", n = n).into(),
    }
}

/// Compact native-feeling pill switch harmonized with the chosen backdrop accent.
pub(super) fn switch_control(at: f32, accent: Hsla, dark: bool) -> Div {
    let off = if dark { white().opacity(0.18) } else { black().opacity(0.15) };
    div()
        .flex_none()
        .relative()
        .w(px(38.0))
        .h(px(22.0))
        .rounded_full()
        .bg(tint(off, accent, at.clamp(0.0, 1.0)))
        .child(
            div()
                .absolute()
                .top(px(2.0))
                .left(px(2.0 + 16.0 * at))
                .size(px(18.0))
                .rounded_full()
                .bg(white())
                .shadow(vec![BoxShadow {
                    color: black().opacity(0.22),
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(3.0),
                    spread_radius: px(0.0),
                    inset: false,
                }]),
        )
}

pub(super) fn tick(size: f32, dark: bool) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .bg(rgb(if dark { 0x30d158 } else { 0x34c759 }))
        .flex()
        .items_center()
        .justify_center()
        .child(icon("check").bold(false).size(px(size * 0.6)).text_color(rgb(0x14301b)))
}

pub(super) fn spokes(turn: f32, ink: Hsla) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        let mid = b.origin + point(px(8.0), px(8.0));
        let step = (turn * 8.0) as usize % 8;
        for i in 0..8 {
            let angle = i as f32 / 8.0 * std::f32::consts::TAU;
            let at = |r: f32| mid + point(px(r * angle.cos()), px(r * angle.sin()));
            let mut path = PathBuilder::stroke(px(1.6));
            path.move_to(at(3.6));
            path.line_to(at(7.2));
            let age = (step + 8 - i) % 8;
            if let Ok(path) = path.build() {
                window.paint_path(path, ink.opacity(0.85 - 0.09 * age as f32));
            }
        }
    })
    .size(px(16.0))
}
