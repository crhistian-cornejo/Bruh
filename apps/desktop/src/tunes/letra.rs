//! The lyrics at the side of the page: the line that is sung with the ones around it, and the adjustment of its time.
use crate::speech::tip::Named as _;
use super::{karaoke, kit::{Act, order}, now::Now, stage::again};
use crate::look::glyph;
use gpui::{prelude::*, *};

/// The adjustment, as the Mac writes it.
pub fn offset(seconds: f64) -> String { let tenth = (seconds * 10.0).round() / 10.0; format!("{:+.1} s", if tenth == 0.0 { 0.0 } else { tenth }) }

fn step(id: &'static str, ink: Hsla, face: AnyElement, help: &'static str, room: &Act, by: Option<f64>) -> AnyElement {
    let room = room.clone();
    div().id(id).h(px(26.0)).min_w(px(28.0)).px(px(7.0)).flex().items_center().justify_center().rounded_full().cursor_pointer()
        .hover(|s| s.bg(ink.opacity(0.14))).active(|s| s.opacity(0.7)).child(face)
        .says(help, "").on_click(move |_, _, cx| order(&room, cx, |m| m.nudge(by))).into_any_element()
}

pub fn panel(id: &'static str, now: &Now, size: f32, room: &Act, window: &mut Window, cx: &mut App) -> AnyElement {
    let all = div().size_full().flex().flex_col().items_center().text_center().font_family(super::cabin::display()).gap(px(10.0));
    if !now.lyrics.cues.is_empty() {
        // The adjustment comes with the pointer, and stays while there is one.
        let group = SharedString::from(id);
        let nudge = div().flex_none().when(now.offset.abs() < 0.05, |d| d.opacity(0.0)).group_hover(group.clone(), |d| d.opacity(1.0)).flex().items_center().gap(px(2.0)).px(px(4.0)).h(px(32.0)).rounded_full().bg(now.ink.opacity(0.1))
            .child(step("earlier", now.ink, glyph("minus", 16.0, now.ink).into_any_element(), t!("Retrasar 0,1 s"), room, Some(-0.1)))
            .child(step("reset", now.ink, div().min_w(px(44.0)).text_center().text_size(px(12.0)).child(offset(now.offset)).into_any_element(), t!("Restablecer"), room, None))
            .child(step("later", now.ink, glyph("plus", 16.0, now.ink).into_any_element(), t!("Adelantar 0,1 s"), room, Some(0.1)));
        return all.id(id).group(group).relative().child(div().size_full().child(karaoke::view(id, now, size, window, cx))).child(div().absolute().bottom_0().left_0().right_0().flex().justify_center().child(nudge)).into_any_element()
    }
    if !now.lyrics.plain.is_empty() {
        let mut lines = div().id("plain-lyrics").flex_1().min_h_0().w_full().overflow_y_scroll().flex().flex_col().gap(px(6.0)).text_size(px(size * 0.6)).line_height(px(size * 0.8)).font_weight(FontWeight::SEMIBOLD);
        for line in now.lyrics.plain.lines() {
            if line.is_empty() { lines = lines.child(div().h(px(10.0)).flex_none()); continue }
            lines = lines.child(div().w_full().flex_none().child(line.to_owned()));
            if let Some(other) = now.translation.get(line) { lines = lines.child(div().flex_none().text_size(px(13.0)).line_height(px(17.0)).text_color(now.ink.opacity(0.74)).child(other.clone())); }
        }
        return all.child(lines).into_any_element()
    }
    if now.playing() { again("waiting-lyrics", 200, window, cx); }
    let words = if now.lyrics.status.is_empty() { t!("Esperando una canción").to_string() } else { now.lyrics.status.clone() };
    all.justify_center().child(div().w_full().text_size(px(20.0)).line_height(px(25.0)).text_color(now.ink.opacity(0.8)).child(words)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::offset;
    #[test]
    fn the_adjustment_is_written_with_its_sign() { assert_eq!((offset(0.0), offset(0.3000001), offset(-1.2), offset(-0.0001)), ("+0.0 s".into(), "+0.3 s".into(), "-1.2 s".into(), "+0.0 s".into())); }
}
