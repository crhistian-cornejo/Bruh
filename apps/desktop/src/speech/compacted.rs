//! The line across a conversation where it was compacted. It says «Nuevo» for a moment, so it is seen when it happens by itself, and
//! then only the line stays.
use crate::{feel::ease_out, look::*};
use gpui::{prelude::FluentBuilder, *};
use std::time::Duration;

/// How long it is new, and how long that takes to leave, in seconds.
const NEW: f64 = 6.0;
const LEAVE: f64 = 0.45;
/// The most the mark takes, with the air before it.
const MARK: f32 = 72.0;

/// How much of the mark is seen `age` seconds after it happened.
fn seen(age: f64) -> f32 { if age < 0.0 { 1.0 } else { 1.0 - ease_out(((age - NEW) / LEAVE).clamp(0.0, 1.0) as f32) } }

pub(crate) fn line(id: &str, words: &str, at: f64, window: &mut Window, cx: &mut App) -> Div {
    let l = Look::of(cx);
    let age = bruh_core::model::now() - at;
    let mut mark = seen(age);
    if cx.reduce_motion() { mark = mark.ceil(); }
    if age < NEW {
        // Nothing is drawn again while it waits: one timer wakes it when it has to go.
        window.use_keyed_state(SharedString::from(format!("compacted {id}")), cx, |_, cx| {
            cx.spawn(async move |this: WeakEntity<()>, cx| {
                cx.background_executor().timer(Duration::from_secs_f64((NEW - age).clamp(0.0, NEW) + 0.02)).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            }).detach();
        });
    } else if mark > 0.0 { window.request_animation_frame(); }
    let rule = || div().flex_1().min_w(px(12.0)).h(px(1.0)).bg(l.ink.opacity(0.12));
    div().w_full().flex().items_center().gap(px(10.0)).py(px(6.0)).child(rule())
        .child(div().flex_none().max_w(relative(0.85)).flex().items_center().text_size(px(11.5)).line_height(px(16.0)).text_color(l.soft)
            .child(glyph("fold-vertical", 12.5, l.soft)).child(div().min_w_0().ml(px(6.0)).truncate().child(words.to_owned()))
            .when(mark > 0.0, |d| d.child(div().flex_none().max_w(px(MARK * mark)).pl(px(8.0 * mark)).overflow_hidden().opacity(mark).flex()
                .child(div().flex_none().px(px(6.0)).rounded(px(6.0)).bg(l.ink.opacity(0.09)).text_size(px(10.5)).font_weight(FontWeight::MEDIUM).text_color(l.ink.opacity(0.8)).child(t!("Nuevo"))))))
        .child(rule())
}

#[cfg(test)]
mod tests {
    use super::{LEAVE, NEW, seen};
    #[test]
    fn it_is_new_only_for_a_moment() {
        assert_eq!((seen(0.0), seen(NEW - 0.1), seen(NEW + LEAVE), seen(90_000.0)), (1.0, 1.0, 0.0, 0.0));
        let half = seen(NEW + LEAVE / 3.0);
        assert!(half > 0.0 && half < 1.0);
    }
}
