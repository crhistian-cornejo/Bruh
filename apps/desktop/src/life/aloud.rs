//! «Leer respuestas en voz alta»: what answers the conversation on screen is said, as `Brain.answer` does, and stops with the same.
use crate::room::Room;
use gpui::*;

#[derive(Default)]
pub struct State { heard: Heard }
/// Which conversation was being looked at, and whether it was working.
#[derive(Default)]
struct Heard { chat: Option<String>, live: bool }
impl Heard {
    /// Whether, with what is on screen now, an answer has just arrived.
    fn arrived(&mut self, chat: Option<&str>, live: bool) -> bool {
        let same = chat.is_some() && self.chat.as_deref() == chat;
        let ended = same && self.live && !live;
        (self.chat, self.live) = (chat.map(str::to_owned), live);
        ended
    }
    /// It was stopped by hand: what it leaves behind is not said.
    fn dropped(&mut self) { self.live = false; }
}

pub fn changed(room: &mut Room, _: &mut Context<Room>) {
    let chat = room.chat.clone();
    let live = chat.as_deref().is_some_and(|id| room.desk.read(|s| s.live.contains_key(id)));
    if !room.parts.life.aloud.heard.arrived(chat.as_deref(), live) || !room.body.prefs.on("readAloud", false) { return; }
    let last = room.front().and_then(|c| c.items.iter().rev().find(|i| !i.mine).map(|i| (i.text.clone(), i.id.clone())));
    if let Some((text, id)) = last { room.body.voice().say(text, Some(id)); }
}
/// What was being said is no longer wanted: the task was stopped or another conversation came.
pub fn hush(room: &mut Room, stopped: bool) {
    if stopped { room.parts.life.aloud.heard.dropped(); }
    if let Some(voice) = room.body.awake_voice() { voice.stop_reading(); }
}

#[cfg(test)]
mod tests {
    use super::Heard;
    #[test]
    fn only_what_answers_the_conversation_on_screen() {
        let mut heard = Heard::default();
        assert!(!heard.arrived(Some("a"), true) && heard.arrived(Some("a"), false) && !heard.arrived(Some("a"), false));
        // Another conversation on screen, or one stopped by hand, says nothing.
        assert!(!heard.arrived(Some("a"), true) && !heard.arrived(Some("b"), false));
        heard.arrived(Some("b"), true);
        heard.dropped();
        assert!(!heard.arrived(Some("b"), false));
    }
}
