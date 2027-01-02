//! The button that sends (`SendGlyph` in `Feel.swift`, `launch` in `ChatBubble.swift`): it comes up to the finger when there is
//! something to send, on sending the arrow leaves by the top and another one takes its place from below, and with a task at work
//! and nothing written it turns into the stop.
use crate::speech::tip::Named as _;
use super::{controls, since};
use crate::feel::{Moving, ease_in, ease_out, spring, tap, tint};
use crate::look::Look;
use gpui::{prelude::*, *};
use std::time::Instant;

pub struct Send { pub sent: Option<Instant>, /** The disc and its arrow, where they are of the app that is answered. */ pub tone: Option<(Hsla, Hsla)>, morph: Moving, ready: Moving, born: bool }
impl Default for Send { fn default() -> Self { Send { sent: None, tone: None, morph: Moving::new(0.0), ready: Moving::new(0.0), born: false } } }

/// Where the arrow is, and how much it is seen, `t` seconds after leaving.
pub fn flight(t: f32) -> (f32, f32) {
    if t < 0.13 { return (-20.0 * ease_in(t / 0.13), 1.0 - t / 0.13); }
    if t >= 0.49 { return (0.0, 1.0); }
    let s = spring(0.3, 0.35).step(SpringState { position: 18.0, velocity: 0.0 }, 0.0, t - 0.13);
    (s.position, ((t - 0.13) / 0.12).clamp(0.0, 1.0))
}

impl Send {
    /// `ready` is that there is something to send; `stop`, that the press would end the task.
    pub fn button(&mut self, ready: bool, stop: bool, words: String, keys: impl Into<String>, window: &mut Window, cx: &App) -> Stateful<Div> {
        let keys = keys.into();
        let l = Look::of(cx);
        let still = cx.reduce_motion();
        let lit = ready || stop;
        let (m, r) = (if stop { 1.0 } else { 0.0 }, if lit { 1.0 } else { 0.0 });
        if still || !std::mem::replace(&mut self.born, true) { self.morph.jump(m); self.ready.jump(r); } else { self.morph.ease(m, 0.22, ease_out); self.ready.to(r, spring(0.32, 0.5)); }
        let (y, light) = match self.sent { Some(at) if !still && since(at) < 0.49 => flight(since(at)), _ => (0.0, 1.0) };
        if self.morph.moving() || self.ready.moving() || self.sent.is_some_and(|at| since(at) < 0.49) { window.request_animation_frame(); }
        let (morph, up) = (self.morph.value(), self.ready.value());
        // It takes the colour of the landscape; the one that stops stays in the ink.
        let (fill, on_fill) = if stop { (l.ink, l.paper) } else { self.tone.unwrap_or_else(|| crate::scenery::main_colours(cx)) };
        let ink = tint(l.soft, on_fill, up);
        let ground = tint(l.ink.opacity(0.12), fill, up);
        let grown = if still { 1.0 } else { 0.9 + 0.1 * up };
        let face = tap("send-face", move |p, _, _| {
            let s = p.scale * grown;
            let hover_y = if still || !lit || stop { 0.0 } else { -1.2 * p.light };
            // One picture goes as the other comes.
            let mark = |art: &'static str, side: f32, share: f32, y: f32, alpha: f32| {
                let k = s / grown * (0.6 + 0.4 * share);
                div().absolute().inset_0().flex().items_center().justify_center().child(controls::sym(art, side * k, ink.opacity(share * alpha)).fixed(true).relative().top(px((y + hover_y) * s)))
            };
            div().relative().size(px(28.0 * s)).rounded(crate::look::corner::BUTTON).bg(ground).overflow_hidden()
                .child(mark("arrow-up", 18.0, 1.0 - morph, y, light))
                .child(mark("square-stop", 16.0, morph, y, light))
                .child(controls::glow(p, if up > 0.5 { on_fill } else { l.ink }))
        }).size(px(28.0));
        div().id("send").flex().flex_none().child(face).when(lit, |d| d.says(words.clone(), keys)).aria_label(SharedString::from(words))
    }
}

#[cfg(test)]
mod tests {
    use super::flight;
    #[test]
    fn the_arrow_leaves_by_the_top_and_comes_back_from_below() {
        assert_eq!(flight(0.0), (0.0, 1.0));
        assert!(flight(0.1).0 < -8.0 && flight(0.1).1 < 0.3);
        assert!(flight(0.131).0 > 17.0 && flight(0.131).1 < 0.05);
        // The spring goes a little past its place before it settles.
        assert!((0..30).map(|i| flight(0.13 + i as f32 * 0.012).0).any(|y| y < -0.3));
        assert_eq!(flight(0.5), (0.0, 1.0));
    }
}
