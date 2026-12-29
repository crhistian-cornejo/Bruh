//! A notice of the limits said from his mouth: beside his head and at the height of his mouth, it grows away from him as it is typed.
use super::place::{Rect, Screen};
use crate::{feel::ease_out, usage::Told};
use gpui::{prelude::*, *};

/// Where his words come out. To the left, unless they do not fit there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side { Left, Right }

/// Seconds between two letters, what the pill takes to open and how long the caret stays after the last letter.
const LETTER: f32 = 0.045;
const OPENS: f32 = 0.18;
const RESTS: f32 = 0.6;
/// The most letters of a line: a longer notice goes on below.
const LINE: usize = 64;
/// How wide the window is, in points: the longest line, with room for its logo and its margins.
const WIDE: f32 = 560.0;
/// How low the mouth is from the middle of the head and how far the cheek is, in radii of the head.
const MOUTH: f32 = 0.27;
const CHEEK: f32 = 0.9;

/// The notice in lines, cut between words.
fn lines(text: &str) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    for word in text.split_whitespace() {
        match all.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= LINE => { line.push(' '); line.push_str(word); }
            _ => all.push(word.to_owned()),
        }
    }
    all
}
fn typed(text: &str) -> f32 { OPENS + LETTER * lines(text).iter().map(|l| l.chars().count()).sum::<usize>() as f32 }
/// Until everything is still.
pub fn done(news: &[Told]) -> f32 { news.iter().map(|n| typed(&n.text)).fold(0.0, f32::max) + RESTS }
/// How long it is seen: what it takes to be typed and to be read.
pub fn stay(news: &[Told]) -> f32 { done(news) + 5.0 + news.len() as f32 }

/// The side it goes to and its window, for a head with its middle at `head`.
pub fn place(news: &[Told], head: (f32, f32), radius: f32, screen: Screen) -> (Side, Rect) {
    let (u, usable) = (screen.unit, screen.usable);
    let rows: Vec<String> = news.iter().flat_map(|n| lines(&n.text)).collect();
    let needs = (rows.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * 7.0 + 60.0) * u;
    let (left, right) = (head.0 - radius * CHEEK, head.0 + radius * CHEEK);
    let side = if left - usable.x >= needs || left - usable.x >= usable.right() - right { Side::Left } else { Side::Right };
    let (w, h) = (WIDE * u, (44.0 + 18.0 * rows.len().saturating_sub(1) as f32) * u);
    let y = (head.1 + radius * MOUTH - h / 2.0).min(screen.full.bottom() - h).max(usable.y);
    (side, Rect { x: if side == Side::Left { left - w } else { right }.round(), y: y.round(), w: w.round(), h: h.round() })
}

/// The pill at that age. Its end by the mouth stays still and the other one moves with each letter.
pub fn pill(news: &[Told], side: Side, age: f32, measure: AnyElement, window: &mut Window) -> AnyElement {
    let open = ease_out((age / OPENS).clamp(0.0, 1.0));
    let k = 0.8 + 0.2 * open;
    let family = if cfg!(windows) { "Segoe UI" } else { ".AppleSystemUIFontRounded" };
    let (white, ink, edge) = (hsla(0.0, 0.0, 1.0, 1.0), hsla(0.0, 0.0, 0.0, 0.88), hsla(0.0, 0.0, 1.0, 0.17));
    let mut font = window.text_style().font();
    (font.family, font.weight) = (family.into(), FontWeight::SEMIBOLD);
    let rows = news.iter().map(|one| {
        let mut left = ((age - OPENS) / LETTER).max(0.0);
        let mut said = div().flex().flex_col();
        let all = lines(&one.text);
        let last = all.len().saturating_sub(1);
        for (n, line) in all.into_iter().enumerate() {
            if n > 0 && left <= 0.0 { break; }
            let count = line.chars().count() as f32;
            let shaped = window.text_system().shape_line(line.clone().into(), px(12.0 * k), &[TextRun { len: line.len(), font: font.clone(), color: white, background_color: None, underline: None, strikethrough: None }], None);
            // The letter on its way shows little by little, so the pill grows without jumps.
            let at = |letters: usize| shaped.x_for_index(line.char_indices().nth(letters).map_or(line.len(), |(i, _)| i));
            let whole = left.min(count).floor();
            let wide = if left >= count { shaped.width.ceil() } else { at(whole as usize) + (at(whole as usize + 1) - at(whole as usize)) * (left - whole) };
            let writes = if n == last { left < count + RESTS / LETTER } else { left <= count };
            said = said.child(div().flex().items_center().h(px(15.0 * k)).child(div().w(wide).overflow_hidden().child(line))
                .when(writes, |d| d.child(div().flex_none().ml(px(1.0 * k)).w(px(1.5 * k)).h(px(12.0 * k)).rounded_full().bg(white.opacity(0.85)))));
            left -= count;
        }
        div().flex().gap(px(6.0 * k)).child(crate::notch::crew::logo(one.client, 14.0 * k, 1.0)).child(said)
    }).collect::<Vec<_>>();
    let pill = div().relative().flex_none().flex().flex_col().gap(px(3.0 * k)).px(px(11.0 * k)).py(px(6.0 * k)).rounded(px(14.0 * k)).bg(ink).border_1().border_color(edge)
        .font_family(family).text_size(px(12.0 * k)).line_height(px(15.0 * k)).font_weight(FontWeight::SEMIBOLD).text_color(white).whitespace_nowrap().children(rows).child(measure);
    div().size_full().flex().items_center().px(px(8.0)).when(side == Side::Left, |d| d.justify_end()).opacity(open).child(pill).into_any_element()
}

#[cfg(test)]
mod tests {
    // By name: with everything of GPUI comes its own `test`.
    use super::{LINE, Rect, Screen, Side, Told, lines, place, stay, typed};
    fn told(text: &str) -> Vec<Told> { vec![Told::new(bruh_core::model::Client::Claude, text)] }
    fn screen() -> Screen { Screen::new(Rect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 }, Rect { x: 0.0, y: 32.0, w: 1440.0, h: 800.0 }, 1.0) }
    #[test]
    fn it_comes_out_of_his_mouth_to_the_left_unless_it_does_not_fit() {
        let news = told("Claude renovó su límite de 5 horas");
        let (side, at) = place(&news, (1324.0, 785.0), 66.0, screen());
        assert_eq!(side, Side::Left);
        assert!(at.right() < 1324.0 - 50.0 && at.y < 803.0 && at.bottom() > 803.0, "{at:?}");
        let (side, at) = place(&news, (116.0, 785.0), 66.0, screen());
        assert_eq!(side, Side::Right);
        assert!(at.x > 116.0 + 50.0, "{at:?}");
    }
    #[test]
    fn a_long_notice_goes_on_below_and_loses_no_word() {
        let text = "Para leer el crédito de Duet, dale a Bruh el permiso de Grabación de pantalla o de Accesibilidad.";
        let all = lines(text);
        assert!(all.len() == 2 && all.iter().all(|l| l.chars().count() <= LINE));
        assert_eq!(all.join(" "), text);
        assert!(stay(&told(text)) > typed(text) + 5.0);
    }
}
