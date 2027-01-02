//! What a message answers and the emoji on it, the same for the user, the models and the agents. A long piece is cut with «…» in
//! one line and never pushes the message; a click on it goes to where it was said, which lights up for a moment.
use super::{Entry, blocks, tip};
use crate::{feel::{ease_out, tap}, look::{Look, glyph}, room::Room};
use bruh_core::{model::Item, reply::{self, Reaction}};
use gpui::{prelude::*, *};
use std::time::Instant;

/// How long the message that was gone to stays lit.
const LIT: f32 = 1.4;

/// A piece in one breath: without marks nor breaks, and never longer than what a line holds.
pub fn brief(text: &str) -> String {
    let head: String = text.chars().take(600).collect();
    let flat = blocks::plain(&head).split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= 180 { return flat; }
    flat.chars().take(179).collect::<String>().trim_end().to_owned() + "…"
}
/// The piece over the words of a message: a bar, who said it and what.
pub fn piece(id: impl Into<ElementId>, author: String, text: &str, ink: Hsla, go: bool) -> Stateful<Div> {
    div().id(id).max_w(px(440.0)).min_w_0().flex().gap(px(8.0)).pl(px(7.0)).pr(px(10.0)).py(px(6.0)).rounded(px(10.0)).bg(ink.opacity(0.05)).overflow_hidden()
        .when(go, |d| d.cursor_pointer().hover(|s| s.bg(ink.opacity(0.09))))
        .child(div().w(px(3.0)).flex_none().rounded_full().bg(ink.opacity(0.3)))
        .child(div().min_w_0().flex().flex_col().gap(px(1.0))
            .child(div().flex().items_center().gap(px(4.0)).min_w_0().when(author == "Lienzo", |d| d.child(glyph("square.on.circle", 12.0, ink))).child(div().min_w_0().truncate().text_size(px(11.0)).line_height(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(match author.as_str() { "Lienzo" => t!("Lienzo").to_owned(), "Tú" => t!("Tú").into(), _ => author })))
            .child(div().min_w_0().truncate().text_size(px(12.0)).line_height(px(15.5)).opacity(0.78).child(brief(text))))
}
/// Who reacted, said under the pointer.
fn who(r: &Reaction) -> String { if r.by.is_empty() { t!("Quitar").into() } else { r.by.clone() } }
/// The emoji on a message. The user's own goes away with a click.
pub fn pills(item: &Item, over: Option<Hsla>, cx: &mut Context<Room>) -> Option<Div> {
    if item.reactions.is_empty() { return None; }
    let l = Look::of(cx);
    let still = cx.reduce_motion();
    let dark = l.paper.l < 0.5;
    Some(div().flex().items_center().gap(px(4.0)).children(item.reactions.iter().map(|r| {
        let (id, emoji, own) = (item.id.clone(), r.emoji.clone(), r.by.is_empty());
        let key = SharedString::from(format!("felt {} {} {}", item.id, r.by, r.emoji));
        // Exact half-height radius (23 / 2 = 11.5) keeps the 1px border smooth on Metal and D3D11.
        let face = div().id(key.clone()).h(px(23.0)).min_w(px(26.0)).px(px(7.0)).flex().items_center().justify_center().rounded(px(11.5)).text_size(px(13.0)).line_height(px(16.0)).bg(l.ink.opacity(0.085))
            // Over a bubble it is cut out of it, as a sticker.
            .when_some(over, |d, ground| d.bg(ground).border_1().border_color(l.ink.opacity(0.14)).shadow(vec![crate::look::shadow(if dark { 0.35 } else { 0.08 }, 4.0, 1.5)]))
            .child(r.emoji.clone())
            .when(own, |d| d.cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.15))).on_click(cx.listener(move |room, _, _, cx| { room.desk.react(&id, &emoji); room.remeasure(); cx.notify(); })));
        let face = if still {
            face.into_any_element()
        } else {
            div().child(face).with_animation(key.clone(), Animation::new(std::time::Duration::from_millis(280)).with_easing(ease_out), |d, t| {
                // Crisp pop-in with gentle overshoot feel on vertical lift.
                let lift = (1.0 - t) * 7.0;
                d.relative().top(px(lift)).opacity((t * 1.4).min(1.0))
            }).into_any_element()
        };
        tip(SharedString::from(format!("tip {key}")), who(r)).child(face)
    })))
}
/// The row of emoji at hand, for the top of a menu.
pub fn row(room: &Room, item: &str, light: Hsla, cx: &mut Context<Room>) -> Div {
    let chosen = room.desk.read(|s| s.chats.iter().flat_map(|c| &c.items).chain(s.crew.members.iter().flat_map(|m| m.everything())).find(|i| i.id == item).and_then(|i| i.reactions.iter().find(|r| r.by.is_empty()).map(|r| r.emoji.clone())));
    div().h(px(36.0)).px(px(6.0)).flex().items_center().justify_between().children(reply::EMOJI.iter().map(|e| {
        let (item, on) = (item.to_owned(), chosen.as_deref() == Some(*e));
        tap(SharedString::from(format!("react {e}")), move |p, _, _| div().size(px(30.0)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(light.opacity(if on { 0.16 } else { 0.10 * p.light })).text_size(px(17.0 * p.scale * (1.0 + 0.14 * p.light))).line_height(px(22.0)).child(*e)).size(px(30.0))
            .on_click(cx.listener(move |room, _, _, cx| { room.close_menu(cx); room.desk.react(&item, e); room.body.chimes.play(bruh_system::chime::Chime::React); room.remeasure(); cx.notify(); }))
    }))
}

impl Room {
    /// The emoji alone, from the button under an answer.
    pub(crate) fn react_at(&mut self, item: &str, at: Point<Pixels>, cx: &mut Context<Self>) { self.menu(at, vec![Entry::Emoji(item.to_owned())], cx); }
    /// To where a piece was said, by its message or by its words, and lights it.
    pub(crate) fn go_to_piece(&mut self, before: &str, to: &str, text: &str, cx: &mut Context<Self>) {
        let Some(chat) = self.chat.clone() else { return };
        let text = brief(text);
        let found = self.desk.read(|s| s.chat(&chat).and_then(|c| {
            let end = c.items.iter().position(|i| i.id == before).unwrap_or(c.items.len());
            let at = c.items.iter().position(|i| !to.is_empty() && i.id == to).or_else(|| reply::source(&c.items[..end], text.trim_end_matches('…'), |_| true).map(|f| f.0))?;
            Some((at, c.items[at].id.clone()))
        }));
        let Some((at, id)) = found else { return };
        self.parts.speech.lit = Some((id, Instant::now()));
        self.go_to(at, cx);
    }
    /// How lit a message is: whole at once, and it goes out slowly.
    pub(crate) fn glint(&mut self, id: &str, window: &mut Window) -> f32 {
        let Some((of, at)) = &self.parts.speech.lit else { return 0.0 };
        if of != id { return 0.0; }
        let t = at.elapsed().as_secs_f32() / LIT;
        if t >= 1.0 { self.parts.speech.lit = None; return 0.0; }
        window.request_animation_frame();
        1.0 - ease_out(((t - 0.35) / 0.65).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::brief;
    #[test]
    fn a_long_piece_is_cut() {
        assert_eq!(brief("No hay **captura**\n\nnueva: `x.png`"), "No hay captura nueva: x.png");
        let cut = brief(&"palabra ".repeat(80));
        assert!(cut.ends_with('…') && cut.chars().count() <= 180);
    }
}
