//! Contextual inline ghost prompt shown directly inside the empty composer input.
//! Mirrors the exact language spoken in the thread: `Tab` inserts it as real editable text
//! (with native atomic undo), and `⌘Z` (`Ctrl+Z` on Windows) removes or undoes it cleanly.
use crate::{
    feel::{Moving, ease_out, tap, tint},
    look::{Look, text},
    room::{BackIn as _, Room},
    speech::tip::Named as _,
    typing::{menu, picker},
};
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use std::time::Duration;

/// User preference key controlling whether inline prompt suggestions are enabled (default on).
pub const PREF: &str = "promptSuggestions";
/// Delay before requesting a suggestion after switching into another idle chat, so fast sidebar navigation stays silent.
const SWITCH_DEBOUNCE: Duration = Duration::from_millis(260);
/// Minimum height of the single-line composer input (`room/field.rs`).
const MIN_HEIGHT: f32 = 29.0;

#[derive(Default)]
pub struct State {
    /// Whether `fields.text`'s placeholder is currently blanked out so our ghost text replaces «Escribe a Bruh».
    pub hiding_placeholder: bool,
    /// What the placeholder says, when it was put here.
    said: &'static str,
    /// Last accepted `(chat_id, text)` so `⌘Z` / `Ctrl+Z` removes it cleanly in one keystroke.
    pub accepted: Option<(String, String)>,
    /// Previous `(chat_id, was_live)` so finishing a turn in the open chat triggers immediately.
    last_live: (Option<String>, bool),
    /// Pending debounced generation task when switching between existing idle threads.
    pending: Option<Task<()>>,
}

#[derive(Default)]
struct Kept {
    rev: u64,
    shown: Moving,
    rows: f32,
}

pub fn enabled(room: &Room) -> bool {
    room.body.prefs.on(PREF, true)
}

/// Restores «Escribe a Bruh» when voice/dictation replaces the text field.
pub fn restore_placeholder(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    sync_placeholder(room, false, window, cx);
}

/// Keeps `fields.text`'s native placeholder hidden while the inline ghost prompt is visible,
/// and restores «Escribe a Bruh» as soon as it disappears.
fn sync_placeholder(room: &mut Room, hide: bool, window: &mut Window, cx: &mut Context<Room>) {
    let next = if hide { "" } else { crate::canvas::asking(room).unwrap_or_else(|| if crate::crew::bands::speaking(room) { t!("Escribe al grupo") } else { t!("Escribe a Bruh") }) };
    let state = &mut room.parts.typing.prompts;
    if state.hiding_placeholder == hide && state.said == next {
        return;
    }
    (state.hiding_placeholder, state.said) = (hide, next);
    room.fields
        .text
        .update(cx, |f, cx| f.set_placeholder(next, window, cx));
}

/// Whether the composer is in a clean, idle, empty state where an inline ghost prompt can appear.
fn ready_in_composer(room: &Room, cx: &App) -> bool {
    if !enabled(room) {
        return false;
    }
    if room.goal
        || room.dictated.is_some()
        || room.body.calling()
        || room.line.phase.is_some()
        || room.parts.speech.quote.is_some()
        || !room.files.is_empty()
        || !room.parts.typing.coming.is_empty()
        || room.parts.social.has_pending()
        || !room.parts.typing.suggest.items.is_empty()
        || crate::canvas::pointed(room).is_some()
    {
        return false;
    }
    if !room.fields.text.read(cx).value().is_empty() {
        return false;
    }
    let Some(chat) = room.chat.as_deref() else {
        return false;
    };
    room.desk.read(|s| {
        if s.live.contains_key(chat)
            || s.approvals.iter().any(|a| a.chat == chat)
            || s.queue.get(chat).is_some_and(|q| !q.is_empty())
        {
            return false;
        }
        s.chat(chat).is_some_and(|c| {
            c.aside.is_none()
                && c.automation.is_none()
                && c.items
                    .last()
                    .is_some_and(|i| !i.mine && !i.part && !i.cut && !i.compacted && !i.text.trim().is_empty())
        })
    })
}

/// Active inline ghost prompt for the currently open chat, if ready to show or accept.
fn current(room: &Room, cx: &App) -> Option<(String, u64, String)> {
    if !ready_in_composer(room, cx) {
        return None;
    }
    let chat = room.chat.as_deref()?;
    room.desk.read(|s| {
        let last_id = s.chat(chat)?.items.last()?.id.clone();
        let entry = s.prompts.get(chat)?;
        if entry.dismissed || entry.item_id != last_id {
            return None;
        }
        let text = entry.text.as_ref().filter(|t| !t.trim().is_empty())?.clone();
        Some((chat.to_owned(), entry.rev, text))
    })
}

/// Keeps suggestion generation in sync with the open thread whenever `Desk` or the active chat changes.
pub fn changed(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let chat = room.chat.clone();
    let live = room.live();
    let (prev_chat, prev_live) = std::mem::replace(&mut room.parts.typing.prompts.last_live, (chat.clone(), live));

    if prev_chat != chat {
        room.parts.typing.prompts.accepted = None;
    }
    let Some(id) = chat else {
        room.parts.typing.prompts.pending = None;
        sync_placeholder(room, false, window, cx);
        return;
    };

    if !enabled(room) || live {
        room.parts.typing.prompts.pending = None;
        if live {
            room.parts.typing.prompts.accepted = None;
        }
        sync_placeholder(room, false, window, cx);
        return;
    }

    let last_id = room.desk.read(|s| {
        s.chat(&id)
            .and_then(|c| c.items.last())
            .filter(|i| !i.mine && !i.part && !i.cut && !i.compacted && !i.text.trim().is_empty())
            .map(|i| i.id.clone())
    });
    let Some(last_id) = last_id else {
        room.parts.typing.prompts.pending = None;
        sync_placeholder(room, false, window, cx);
        return;
    };

    let needs = room.desk.read(|s| {
        if s.live.contains_key(&id)
            || s.approvals.iter().any(|a| a.chat == id)
            || s.queue.get(&id).is_some_and(|q| !q.is_empty())
        {
            return false;
        }
        let eligible = s.chat(&id).is_some_and(|c| {
            c.aside.is_none() && c.automation.is_none() && c.items.last().is_some_and(|i| i.id == last_id)
        });
        eligible && s.prompts.get(&id).is_none_or(|p| p.item_id != last_id)
    });
    if !needs {
        return;
    }

    let just_finished = prev_chat.as_deref() == Some(id.as_str()) && prev_live && !live;
    if just_finished {
        room.parts.typing.prompts.pending = None;
        room.desk.suggest_prompts(&id);
        return;
    }

    // Switched into an idle chat without a cached suggestion: debounce slightly so rapid sidebar navigation never spams calls.
    let target = id.clone();
    room.parts.typing.prompts.pending = Some(cx.spawn_in(window, async move |this, cx| {
        cx.background_executor().timer(SWITCH_DEBOUNCE).await;
        let _ = this.back_in(cx, |room, _, _| {
            if room.chat.as_deref() == Some(target.as_str()) && enabled(room) && !room.live() {
                room.desk.suggest_prompts(&target);
            }
        });
    }));
}

/// Inserts the ghost prompt as real editable text (with atomic undo) and consumes the suggestion.
fn accept(room: &mut Room, chat: &str, prompt: String, window: &mut Window, cx: &mut Context<Room>) {
    room.body.chimes.play(Chime::Pick);
    room.desk.dismiss_prompts(chat);
    room.parts.typing.prompts.accepted = Some((chat.to_owned(), prompt.clone()));
    room.parts.typing.prompts.hiding_placeholder = false;
    room.parts.typing.prompts.said = "";
    room.fields.text.update(cx, |f, cx| {
        f.set_placeholder(t!("Escribe a Bruh"), window, cx);
        f.focus(window, cx);
        f.insert(prompt, window, cx);
    });
    super::touch::align();
    cx.notify();
}

/// Clears a pending ghost suggestion or undoes an accepted one back to a clean empty composer.
fn dismiss(room: &mut Room, chat: &str, window: &mut Window, cx: &mut Context<Room>) {
    room.desk.dismiss_prompts(chat);
    sync_placeholder(room, false, window, cx);
    cx.notify();
}

/// Handles `Tab` (accept inline ghost prompt), `⌘Z` / `Ctrl+Z` (undo accepted prompt or dismiss ghost),
/// and `Escape` (dismiss ghost) while the composer is focused.
pub fn key(room: &mut Room, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let m = &stroke.modifiers;
    if menu::is_open(cx)
        || picker::is_open(room)
        || crate::parts::covered(room, cx)
        || !room.fields.text.focus_handle(cx).is_focused(window)
    {
        return false;
    }

    let is_undo = if cfg!(target_os = "macos") {
        m.platform && !m.control && !m.alt && !m.shift && stroke.key.eq_ignore_ascii_case("z")
    } else {
        m.control && !m.platform && !m.alt && !m.shift && stroke.key.eq_ignore_ascii_case("z")
    };

    if is_undo {
        // Case 1: user just pressed Tab and now hits Cmd+Z / Ctrl+Z -> remove the accepted prompt cleanly.
        if let Some((accepted_chat, accepted_text)) = room.parts.typing.prompts.accepted.clone()
            && room.chat.as_deref() == Some(accepted_chat.as_str())
            && room.fields.text.read(cx).value().as_str() == accepted_text.as_str()
        {
            room.parts.typing.prompts.accepted = None;
            room.parts.typing.rage.reset("");
            room.parts.typing.scene.reset("");
            room.fields.text.update(cx, |f, cx| {
                f.set_placeholder(t!("Escribe a Bruh"), window, cx);
                f.set_value("", window, cx);
                f.focus(window, cx);
            });
            room.parts.typing.prompts.hiding_placeholder = false;
            room.parts.typing.prompts.said = "";
            cx.notify();
            return true;
        }
        // Case 2: ghost suggestion is visible in the empty composer -> Cmd+Z / Ctrl+Z removes it immediately.
        if let Some((chat, _, _)) = current(room, cx) {
            dismiss(room, &chat, window, cx);
            return true;
        }
        return false;
    }

    if m.platform || m.control || m.alt || m.shift {
        return false;
    }

    let Some((chat, _, prompt)) = current(room, cx) else {
        return false;
    };
    match stroke.key.as_str() {
        "tab" => {
            accept(room, &chat, prompt, window, cx);
            true
        }
        "escape" => {
            dismiss(room, &chat, window, cx);
            true
        }
        _ => false,
    }
}

/// Wraps the composer textarea with the inline ghost suggestion directly inside the input field.
/// When no suggestion is active, returns the untouched single-line container with zero extra elements or frames.
pub fn wrap_field(
    room: &mut Room,
    textarea: Div,
    wide: f32,
    written: bool,
    window: &mut Window,
    cx: &mut Context<Room>,
) -> Div {
    let active = (!written).then(|| current(room, cx)).flatten();
    sync_placeholder(room, active.is_some(), window, cx);

    let Some((chat, rev, prompt)) = active else {
        return div()
            .min_h(px(MIN_HEIGHT))
            .flex()
            .flex_col()
            .justify_center()
            .child(textarea);
    };

    let still = cx.reduce_motion();
    let kept = window.use_keyed_state(
        ElementId::Name(format!("prompt-ghost {chat}").into()),
        cx,
        |_, _| Kept {
            rev,
            shown: Moving::new(if still { 1.0 } else { 0.0 }),
            rows: MIN_HEIGHT,
        },
    );

    let (fade, rows, moving) = kept.update(cx, |k, _| {
        if k.rev != rev {
            k.rev = rev;
            k.rows = MIN_HEIGHT;
            if still {
                k.shown.jump(1.0);
            } else {
                k.shown.jump(0.0);
                k.shown.ease(1.0, 0.22, ease_out);
            }
        } else if still {
            k.shown.jump(1.0);
        } else if k.shown.goal() < 1.0 {
            k.shown.ease(1.0, 0.22, ease_out);
        }
        (k.shown.value().clamp(0.0, 1.0), k.rows.max(MIN_HEIGHT), k.shown.moving())
    });
    if moving {
        window.request_animation_frame();
    }

    let l = Look::of(cx);
    let tight = wide > 0.0 && wide < 360.0;
    let accept_chat = chat.clone();
    let accept_prompt = prompt.clone();
    let hint = if cfg!(target_os = "macos") {
        t!("Aceptar sugerencia · ⌘Z quitar")
    } else {
        t!("Aceptar sugerencia · Ctrl+Z quitar")
    };

    // Compact inline keycap on the trailing edge: signals Tab acceptance at a glance and also works with click.
    let badge = tap(SharedString::from(format!("prompt-tab-{chat}")), move |p, _, _| {
        div()
            .h(px(20.0 * p.scale))
            .px(px(if tight { 5.0 } else { 6.0 }))
            .rounded(px(6.0))
            .bg(l.ink.opacity(0.065 + 0.055 * p.light))
            .border_1()
            .border_color(l.ink.opacity(0.09 + 0.08 * p.light))
            .flex()
            .items_center()
            .gap(px(3.0))
            .text_size(px(10.5 * p.scale))
            .line_height(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(tint(l.soft, l.ink, p.light))
            .child(if tight { "⇥" } else { "⇥ Tab" })
    })
    .h(px(20.0))
    .flex_none()
    .says(hint, "")
    .aria_label(t!("Aceptar sugerencia"))
    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    .on_click(cx.listener(move |room, _, window, cx| {
        accept(room, &accept_chat, accept_prompt.clone(), window, cx);
    }));

    let measure = kept.clone();
    let ghost = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .px(px(4.0))
        .py(px(4.5))
        .opacity(fade)
        .on_children_prepainted(move |all, _, cx| {
            if let Some(b) = all.first() {
                let high = (f32::from(b.size.height) + 9.0).max(MIN_HEIGHT);
                measure.update(cx, |k, cx| {
                    if (k.rows - high).abs() > 0.5 {
                        k.rows = high;
                        cx.notify();
                    }
                });
            }
        })
        .child(
            div()
                .w_full()
                .flex()
                .items_start()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .relative()
                        .left(px((1.0 - fade) * 3.0))
                        .text_size(text::LEAD)
                        .line_height(px(20.0))
                        .text_color(l.soft.opacity(0.78))
                        .line_clamp(3)
                        .child(prompt),
                )
                .child(div().flex_none().pt(px(0.5)).child(badge)),
        );

    div()
        .relative()
        .min_h(px(rows))
        .flex()
        .flex_col()
        .justify_start()
        .child(
            div()
                .w_full()
                .min_h(px(MIN_HEIGHT))
                .flex()
                .flex_col()
                .justify_center()
                .child(textarea),
        )
        .child(ghost)
}
