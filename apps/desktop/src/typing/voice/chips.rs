//! The chip of a technical term: the same while it is dictated and once it is written in the field, where it is one
//! piece that is erased whole. The message keeps only its words.
use crate::{look::Look, speech::brand};
use bruh_voice::technical::Kind;
use gpui::{prelude::*, *};
use gpui_component::input::{InlineToken, InlineTokenContext, InputContent, TextareaState};
use std::ops::Range;

/// The box of a chip with its sign. The words go inside.
pub(super) fn face(kind: Kind, text: &str, l: &Look, cx: &App) -> Div {
    let face = div().flex().items_center().gap(px(4.0)).h(px(23.0)).px(px(5.0)).rounded(px(6.0))
        .bg(l.ink.opacity(0.065)).border_1().border_color(l.ink.opacity(0.055)).text_size(px(12.5))
        .when(kind != Kind::File, |d| d.font(font(crate::cards::code::mono())));
    let sign = |words: &'static str, size: f32| div().text_size(px(size)).text_color(l.soft).child(words);
    match kind {
        Kind::File => face.font_weight(FontWeight::MEDIUM).text_size(px(13.5)).child(brand::badge(text, 16.0, cx)),
        Kind::Symbol => face.child(sign("ƒ", 14.0)),
        Kind::Parameter => face.child(sign("{}", 11.0)),
        Kind::Command => face.child(sign(">_", 11.0)),
        Kind::Value => face,
    }
}

/// How the field paints one of its chips.
pub fn token(context: &InlineTokenContext, _: &mut Window, cx: &mut App) -> AnyElement {
    let l = Look::of(cx);
    let words = context.token().label().clone();
    let chip = face(kind(context.token().id()), &words, &l, cx)
        .h(context.line_height() - px(2.0)).max_w(context.available_width()).overflow_hidden().text_color(l.ink)
        .when(context.is_selected(), |d| d.bg(l.ink.opacity(0.18)).border_color(l.ink.opacity(0.35)))
        .child(div().min_w_0().truncate().child(words));
    // A point of air above and below, so the chips of two rows do not touch.
    div().h(context.line_height()).flex().items_center().child(chip).into_any_element()
}

fn name(kind: Kind) -> &'static str {
    match kind { Kind::File => "file", Kind::Symbol => "symbol", Kind::Parameter => "parameter", Kind::Command => "command", Kind::Value => "value" }
}
fn kind(name: &str) -> Kind {
    match name { "file" => Kind::File, "symbol" => Kind::Symbol, "parameter" => Kind::Parameter, "command" => Kind::Command, _ => Kind::Value }
}

/// New words for the field keep the chips of what did not change, at their start or at their end.
pub fn kept(old: &InputContent, words: SharedString) -> InputContent {
    let (was, now) = (old.text().as_bytes(), words.as_bytes());
    let head = was.iter().zip(now).take_while(|(a, b)| a == b).count();
    let tail = was[head..].iter().rev().zip(now[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    old.tokens().iter().fold(InputContent::new(words.clone()), |content, span| {
        let range = span.range();
        let at = if range.end <= head {
            range
        } else if range.start >= was.len() - tail {
            now.len() - (was.len() - range.start)..now.len() - (was.len() - range.end)
        } else {
            return content;
        };
        content.clone().with_token(at, span.token().clone()).unwrap_or(content)
    })
}

/// The dictated words end the draft: each of their terms, told by where it is in them, becomes a chip there.
fn chipped(content: InputContent, words: &str, chips: &[(Range<usize>, Kind)]) -> InputContent {
    let Some(before) = content.text().strip_suffix(words.trim()).map(str::len) else { return content };
    let lead = words.len() - words.trim_start().len();
    chips.iter().fold(content, |content, (range, kind)| {
        let at = before + range.start - lead..before + range.end - lead;
        let Some(text) = content.text().get(at.clone()).map(str::to_owned) else { return content };
        content.clone().with_token(at, InlineToken::new(name(*kind), text)).unwrap_or(content)
    })
}

/// Puts those chips over the words just written in the field.
pub fn place(field: &Entity<TextareaState>, words: &str, chips: &[(Range<usize>, Kind)], cx: &mut App) {
    field.update(cx, |f, cx| {
        let content = chipped(f.content(), words, chips);
        // It only refuses while an accent is being composed: the words stay, without their chips.
        let _ = f.set_tokens(content, cx);
    });
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings its own `test` attribute with it.
    use super::{chipped, kept};
    use bruh_voice::technical::Kind;
    use gpui_component::input::InputContent;

    fn chips(content: &InputContent) -> Vec<(&str, &str)> {
        content.tokens().iter().map(|t| (&content.text()[t.range()], t.token().id().as_ref())).collect()
    }

    #[test]
    fn dictated_terms_become_chips_and_stay_while_the_draft_grows() {
        let words = "En voice.rs espera 2 ms.";
        let written = chipped(InputContent::new(format!("Mira. {words}")), words, &[(3..11, Kind::File), (19..23, Kind::Value)]);
        let both = [("voice.rs", "file"), ("2 ms", "value")];
        assert_eq!(chips(&written), both);
        for now in [format!("{} Y prueba.", written.text()), format!("Antes. {}", written.text())] {
            assert_eq!(chips(&kept(&written, now.into())), both);
        }
        // What changes loses its chip, and only that one.
        assert_eq!(chips(&kept(&written, "Mira. En meter.rs espera 2 ms.".into())), [("2 ms", "value")]);
        assert!(chips(&kept(&written, "".into())).is_empty());
    }
}
