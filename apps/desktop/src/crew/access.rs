//! How much an agent does without asking: its own level, or that of the conversation that calls it. It is chosen in its card and
//! beside the field of its chat, and full access is explained the first time, as for the rest of Bruh.
use super::At;
use crate::{feel::tap, look::*, room::Room, speech::ask::{asking, small}, typing::{additions::symbol_of, menu::{self, Entry}}};
use bruh_core::{crew::Profile, model::Access};
use gpui::{prelude::*, *};

/// Whose level it is: the one of the card being written, or an agent that is already there.
#[derive(Clone, Debug, PartialEq)]
pub enum Whose { Draft, Agent(String) }

/// What its card says, in one level. None follows whoever calls it.
pub fn level(p: &Profile) -> Option<Access> { if p.can_edit { p.access } else { Some(Access::Read) } }
pub fn title(level: Option<Access>) -> &'static str { level.map_or(t!("Según el chat"), Access::name) }
fn symbol(level: Option<Access>) -> &'static str { level.map_or("message-circle", symbol_of) }

/// The levels, with the one of now marked. `reads` offers also to only read, where no switch does.
pub fn entries(me: &WeakEntity<Room>, now: Option<Access>, whose: Whose, reads: bool) -> Vec<Entry> {
    let row = |one: Option<Access>, note: &'static str| {
        let (me, whose) = (me.clone(), whose.clone());
        Entry::row(title(one), move |_, cx| { let _ = me.update(cx, |room, cx| choose(room, whose.clone(), one, cx)); }).symbol(symbol(one)).note(note).on(now == one).danger(one == Some(Access::Full))
    };
    let mut all = vec![row(None, t!("Lo mismo que la conversación que lo llama")), Entry::line()];
    all.extend(Access::LEVELS.map(|one| row(Some(one), one.brief())));
    if reads { all.extend([Entry::line(), row(Some(Access::Read), Access::Read.brief())]); }
    all
}

pub(super) fn choose(room: &mut Room, whose: Whose, level: Option<Access>, cx: &mut Context<Room>) {
    room.parts.crew.daring = None;
    if level == Some(Access::Full) && !room.body.prefs.on("fullKnown", false) { room.parts.crew.daring = Some(whose); return cx.notify(); }
    settle(room, &whose, level, cx);
}
fn settle(room: &mut Room, whose: &Whose, level: Option<Access>, cx: &mut Context<Room>) {
    let set = |p: &mut Profile| { p.can_edit = level != Some(Access::Read); if p.can_edit { p.access = level; } };
    match whose {
        Whose::Draft => set(&mut room.parts.crew.draft),
        Whose::Agent(id) => if let Some(mut p) = room.desk.read(|s| s.crew.member(id).map(|m| m.profile.clone())) { set(&mut p); let _ = room.desk.put_agent(p); },
    }
    cx.notify();
}

/// Full access, explained once. Only on the page where it was asked for.
pub fn warning(room: &mut Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let whose = room.parts.crew.daring.clone()?;
    let here = match (&whose, &room.parts.crew.at) { (Whose::Draft, At::Form) => true, (Whose::Agent(id), At::Chat(who)) => bruh_core::crew::owner(who) == id, _ => false };
    if !here { return None; }
    let l = Look::of(cx);
    let buttons = div().flex().items_center().gap(px(7.0)).justify_end()
        .child(small("agent-no-full", t!("No permitir"), false, true, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.crew.daring = None; cx.notify(); })))
        .child(small("agent-yes-full", t!("Activar"), true, true, cx).on_click(cx.listener(move |room, _, _, cx| {
            room.body.prefs.set("fullKnown", true);
            room.parts.crew.daring = None;
            settle(room, &whose, Some(Access::Full), cx);
        })));
    let card = asking(&l, false).bg(crate::feel::tint(l.paper, l.ink, 0.06)).border_color(l.bad.opacity(0.45))
        .child(div().flex().items_start().gap(px(7.0)).child(div().h(px(18.0)).flex().items_center().child(glyph(symbol_of(Access::Full), 18.0, l.bad)))
            .child(div().flex_1().min_w_0().text_size(px(13.0)).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).text_color(l.bad).child(t!("¿Activar el acceso total?"))))
        .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(l.soft).child(t!("Este agente hará todo sin preguntarte: ejecutar comandos, borrar, enviar mensajes o subir código. Solo preguntará antes de pagar. Puedes cambiarlo aquí cuando quieras.")))
        .child(buttons);
    Some(rise("agent-full-warning", card, cx))
}

/// Beside the field of its chat, as the one of Bruh. Only full access is tinted: it is a warning.
pub fn button(room: &Room, who: &str, p: &Profile, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let (now, id, me) = (level(p), p.id.clone(), cx.weak_entity());
    // What it may do here, also when it follows the one that calls it.
    let real = room.desk.read(|s| s.agent_access(who));
    let full = real == Access::Full;
    let (ink, ground) = if full { (l.bad, l.bad.opacity(if l.paper.l < 0.5 { 0.18 } else { 0.12 })) } else { (l.ink, l.ink.opacity(0.08)) };
    let icon = symbol_of(real);
    let face = tap("agent-access-face", move |t, _, _| div().size(px(29.0 * t.scale)).flex().items_center().justify_center().rounded_full().bg(ground).child(glyph(icon, 18.0 * t.scale, ink))).size(px(29.0));
    let name = tf!("Permisos: {name}", name = if now.is_none() { format!("{} · {}", title(now), real.name()) } else { title(now).to_owned() });
    let open = menu::is_open(cx);
    let trigger = menu::trigger("agent-access", false, move |_, _| {
        let mut all = vec![Entry::header(t!("Qué puede hacer sin preguntar"))];
        all.extend(entries(&me, now, Whose::Agent(id.clone()), true));
        all
    }, face).aria_label(SharedString::from(name.clone()));
    if open { trigger.into_any_element() } else { crate::speech::tip::tip("tip agent-access", name).child(trigger).into_any_element() }
}

#[cfg(test)]
mod tests {
    use super::{level, title};
    use bruh_core::{crew::Profile, model::Access};
    #[test]
    fn its_level_is_said_in_one_word() {
        let p = Profile::default();
        assert_eq!((level(&p), title(level(&p))), (None, "Según el chat"));
        let p = Profile { access: Some(Access::Full), ..p };
        assert_eq!(title(level(&p)), "Acceso total");
        // Who cannot change anything only reads, whatever was chosen before.
        assert_eq!(level(&Profile { can_edit: false, ..p }), Some(Access::Read));
    }
}
