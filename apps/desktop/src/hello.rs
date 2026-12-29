//! The entrance of the greeting of a new chat: its words one after another. Only when it appears.
use crate::{feel::ease_out, room::Room, stage::Shape};
use gpui::{prelude::*, *};
use std::time::Instant;

/// When the first one starts, how much later each next one does and how long each takes. All over in 0.3 s.
const WORD: (f32, f32, f32) = (0.0, 0.03, 0.2);
const OVER: f32 = 0.3;

/// How many times the chat was put away: coming back to it is a new appearance.
#[derive(Default)]
struct Gone(u32);
impl Global for Gone {}
pub fn gone(cx: &mut App) { cx.default_global::<Gone>().0 += 1; }

struct Born(Instant);

#[cfg(feature = "puppet")]
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);
/// `hello 0.1` holds the entrance at that second to take a picture half way; `hello` alone lets it run.
#[cfg(feature = "puppet")]
pub fn order(what: &str, rest: &str) -> bool {
    if what != "hello" { return false; }
    HELD.store(rest.parse::<f32>().map_or(u32::MAX, f32::to_bits), std::sync::atomic::Ordering::Relaxed);
    true
}
fn since(from: Instant) -> f32 {
    #[cfg(feature = "puppet")]
    { let bits = HELD.load(std::sync::atomic::Ordering::Relaxed); if bits != u32::MAX { return f32::from_bits(bits); } }
    from.elapsed().as_secs_f32()
}

pub struct Hello { age: f32 }
impl Hello {
    /// Call it once each time the empty chat is drawn. The clock lives only while it is drawn, so leaving and coming back starts over.
    pub fn now(room: &Room, window: &mut Window, cx: &mut Context<Room>) -> Hello {
        // Put away nobody sees it: the clock must not start yet.
        if room.parts.stage.shape == Shape::Away { return Hello { age: OVER }; }
        let key = ElementId::NamedInteger("hello".into(), cx.default_global::<Gone>().0 as u64);
        let born = window.use_keyed_state(key, cx, |_, _| Born(Instant::now()));
        let age = if cx.reduce_motion() { OVER } else { since(born.read(cx).0) };
        if age < OVER { window.request_animation_frame(); }
        Hello { age }
    }
    fn enter(&self, (start, step, long): (f32, f32, f32), n: usize, rise: f32, what: Div) -> Div {
        let t = ease_out(((self.age - start - step * n as f32) / long).clamp(0.0, 1.0));
        what.relative().opacity(t).top(px((1.0 - t) * rise))
    }
    /// A word of the greeting.
    pub fn word(&self, n: usize, what: Div) -> Div { self.enter(WORD, n, 7.0, what) }
}

#[cfg(test)]
mod tests {
    use super::{OVER, WORD};
    #[test]
    fn the_entrance_is_short() {
        // Four words.
        assert!(WORD.0 + WORD.1 * 3.0 + WORD.2 < OVER);
    }
}
