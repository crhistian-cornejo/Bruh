//! When a message was sent or answered. With agents it is always in sight, beside who speaks; in a conversation with a model, while the
//! pointer is on the message.
use crate::look::*;
use gpui::{prelude::*, *};

/// «18:05» today, and with its day before it any other.
pub fn words(at: f64) -> String {
    let clock = bruh_core::routine::at_hour(at);
    if at >= bruh_core::routine::midnight() { clock } else { format!("{} {clock}", crate::inbox::day_words(at)) }
}
pub fn mark(at: f64, l: &Look) -> Div {
    div().flex_none().whitespace_nowrap().text_size(px(11.0)).line_height(px(14.0)).font_weight(FontWeight::NORMAL).text_color(l.soft).font_features(crate::cards::tabular()).child(words(at))
}
