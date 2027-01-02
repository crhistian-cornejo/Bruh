//! `/swarm` in the window: compact limit controls inside the composer, live swarm telemetry bar over the field,
//! and `/swarm` slash command dispatch. All limits and runtime enforcement live in `bruh_core::crew::swarm` and `helpers`.
use crate::{
    feel::tap,
    look::*,
    room::Room,
    speech::tip::Named as _,
    typing::{controls, menu::{self, Entry}},
};
use bruh_core::{
    crew::swarm::{self, Parsed, Swarm},
    pace::list_of,
};
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use gpui_component::input::Input;

/// Composer draft settings before launching a `/swarm` run.
#[derive(Clone, Debug)]
pub struct State {
    pub active: bool,
    pub max_concurrent: usize,
    pub max_total: usize,
    pub budget: u64,
    pub allowed_models: Vec<String>,
    pub blind_verify: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            active: false,
            max_concurrent: swarm::DEFAULT_CONCURRENT,
            max_total: swarm::DEFAULT_TOTAL,
            budget: swarm::DEFAULT_BUDGET,
            allowed_models: Vec::new(),
            blind_verify: true,
        }
    }
}

impl State {
    pub fn to_swarm(&self, goal: String, check: String, approved: bool) -> Swarm {
        Swarm {
            active: true,
            goal,
            check,
            max_concurrent: self.max_concurrent,
            max_total: self.max_total.max(self.max_concurrent),
            budget: self.budget,
            allowed_models: self.allowed_models.clone(),
            blind_verify: self.blind_verify,
            approved,
            ..Swarm::default()
        }
    }
}

/// Parses `/swarm` or `/enjambre` from the composer input.
pub fn told(words: &str) -> Option<Parsed> {
    swarm::parse_command(words)
}

/// Toggles the `/swarm` limits bar inside the composer.
pub fn toggle(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let on = !room.parts.swarm.active;
    room.parts.swarm.active = on;
    if on {
        (room.goal, room.dig, room.comparing) = (false, false, false);
        room.fields.text.update(cx, |f, cx| f.focus(window, cx));
    }
    cx.notify();
}

/// Launches `/swarm` from the composer (either via `/swarm ...` slash command or via the Swarm composer bar).
pub fn launch(
    room: &mut Room,
    parsed: Option<Parsed>,
    words: String,
    files: Vec<String>,
    window: &mut Window,
    cx: &mut Context<Room>,
) {
    let from_bar = room.parts.swarm.active;
    let check_field = if from_bar { room.fields.check.read(cx).value().trim().to_owned() } else { String::new() };

    let (swarm_cfg, prompt) = match parsed {
        Some(p) => {
            // Bare `/swarm` (or flags only, with no goal): open the composer limits bar instead of sending empty.
            if p.goal.is_empty() && files.is_empty() {
                if p.has_flags {
                    room.parts.swarm.max_concurrent = p.swarm.max_concurrent;
                    room.parts.swarm.max_total = p.swarm.max_total;
                    room.parts.swarm.budget = p.swarm.budget;
                    room.parts.swarm.allowed_models = p.swarm.allowed_models;
                    room.parts.swarm.blind_verify = p.swarm.blind_verify;
                    if !p.swarm.check.is_empty() {
                        room.fields.check.update(cx, |f, cx| f.set_value(p.swarm.check, window, cx));
                    }
                }
                room.parts.swarm.active = true;
                (room.goal, room.dig, room.comparing) = (false, false, false);
                room.clean(window, cx);
                room.fields.text.update(cx, |f, cx| f.focus(window, cx));
                cx.notify();
                return;
            }
            let mut sw = if from_bar && !p.has_flags {
                room.parts.swarm.to_swarm(p.goal.clone(), check_field, true)
            } else {
                let mut sw = p.swarm;
                if sw.check.is_empty() && !check_field.is_empty() { sw.check = check_field; }
                // Pre-confirmed only when the user opened and submitted the Swarm limits bar; direct `/swarm`
                // triggers the Capy-style pre-spend approval card on first wave dispatch.
                sw.approved = from_bar;
                sw
            };
            if sw.goal.is_empty() { sw.goal = words.clone(); }
            let prompt = if p.goal.is_empty() { words } else { format!("/swarm {}", p.goal) };
            (sw, prompt)
        }
        None => {
            let sw = room.parts.swarm.to_swarm(words.clone(), check_field, true);
            let prompt = format!("/swarm {words}");
            (sw, prompt)
        }
    };

    let id = match &room.chat {
        Some(id) => id.clone(),
        None => {
            let key = room.new.project.as_deref().unwrap_or("").to_owned();
            if room.parts.sides.marks.folded.remove(&key) { room.parts.sides.keep(); }
            let id = room.desk.start(room.new.clone());
            room.chat = Some(id.clone());
            crate::stage::talks(room, cx);
            crate::simulator::born(room, &id);
            id
        }
    };
    room.notice = None;
    room.parts.usage.told.clear();
    crate::typing::scene::leaves(room, cx);
    room.body.chimes.play(if room.live() { Chime::Queue } else { Chime::Send });
    room.desk.start_swarm(&id, swarm_cfg, &prompt, files);
    room.parts.swarm.active = false;
    room.fields.check.update(cx, |f, cx| f.set_value("", window, cx));
    room.clean(window, cx);
    room.list.scroll_to_end();
    room.changed(window, cx);
}

const CONC_OPTIONS: [usize; 6] = [1, 2, 3, 4, 6, 8];
const BUDGET_OPTIONS: [u64; 5] = [200_000, 500_000, 1_000_000, 3_000_000, 0];

fn model_presets() -> Vec<(&'static str, Vec<String>)> {
    vec![
        (t!("Todos"), vec![]),
        ("Claude", vec!["claude".into()]),
        ("GPT", vec!["gpt".into()]),
        ("Gemini", vec!["gemini".into()]),
        ("Claude + GPT", vec!["claude".into(), "gpt".into()]),
    ]
}

fn pill_face(label: String, icon_name: &'static str, l: &Look) -> Div {
    div()
        .h(px(22.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .gap(px(4.0))
        .rounded(crate::look::corner::BUTTON)
        .bg(l.ink.opacity(0.065))
        .hover({
            let ink = l.ink;
            move |s| s.bg(ink.opacity(0.11))
        })
        .cursor_pointer()
        .text_size(px(11.5))
        .line_height(px(14.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(l.ink.opacity(0.86))
        .child(glyph(icon_name, 12.0, l.soft))
        .child(label)
        .child(glyph("chevron-down", 10.0, l.soft))
}

/// Compact limits strip rendered inside the composer when `/swarm` draft mode is active.
pub fn composer_bar(room: &mut Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    if !room.parts.swarm.active {
        return None;
    }
    let l = Look::of(cx);
    let st = room.parts.swarm.clone();
    let me = cx.entity().downgrade();

    let conc_menu = {
        let me = me.clone();
        let now = st.max_concurrent;
        menu::trigger("swarm-draft-conc", false, move |_, _| {
            CONC_OPTIONS.into_iter().map(|n| {
                let me = me.clone();
                Entry::row(tf!("{n} a la vez", n = n), move |_, cx| {
                    let _ = me.update(cx, |room, cx| { room.parts.swarm.max_concurrent = n; cx.notify(); });
                }).on(n == now)
            }).collect()
        }, pill_face(tf!("Máx: {n}", n = st.max_concurrent), "users", &l))
    };

    let budget_menu = {
        let me = me.clone();
        let now = st.budget;
        menu::trigger("swarm-draft-budget", false, move |_, _| {
            BUDGET_OPTIONS.into_iter().map(|b| {
                let me = me.clone();
                Entry::row(swarm::format_tokens(b), move |_, cx| {
                    let _ = me.update(cx, |room, cx| { room.parts.swarm.budget = b; cx.notify(); });
                }).on(b == now)
            }).collect()
        }, pill_face(tf!("Tope: {cap}", cap = swarm::format_tokens(st.budget)), "gauge", &l))
    };

    let models_label = if st.allowed_models.is_empty() { t!("Todos").to_owned() } else { st.allowed_models.join(", ") };
    let models_menu = {
        let me = me.clone();
        let now = st.allowed_models.clone();
        menu::trigger("swarm-draft-models", false, move |_, _| {
            model_presets().into_iter().map(|(label, list)| {
                let me = me.clone();
                let active = list == now;
                Entry::row(label, move |_, cx| {
                    let list = list.clone();
                    let _ = me.update(cx, |room, cx| { room.parts.swarm.allowed_models = list; cx.notify(); });
                }).on(active)
            }).collect()
        }, pill_face(models_label, "sparkles", &l))
    };

    let blind_on = st.blind_verify;
    let blind_pill = tap("swarm-draft-blind", move |p, _, _| {
        div()
            .h(px(22.0))
            .px(px(8.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .rounded(crate::look::corner::BUTTON)
            .bg(l.ink.opacity(if blind_on { 0.11 } else { 0.055 } + 0.04 * p.light))
            .text_size(px(11.5 * p.scale))
            .line_height(px(14.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if blind_on { l.ink } else { l.soft })
            .child(glyph("shield-check", 12.0, if blind_on { l.ink } else { l.soft }))
            .child(if blind_on { t!("Verificación ciega") } else { t!("Revisión normal") })
    })
    .h(px(22.0))
    .on_click(cx.listener(|room, _, _, cx| {
        room.parts.swarm.blind_verify = !room.parts.swarm.blind_verify;
        cx.notify();
    }));

    let check_input: Input = bruh_ui::components::plain_input(&room.fields.check).text_size(text::BODY);

    Some(rise(
        "swarm-fields",
        div()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(5.0))
                    .px(px(4.0))
                    .child(conc_menu)
                    .child(budget_menu)
                    .child(models_menu)
                    .child(blind_pill),
            )
            .child(check_input)
            .child(div().mx(px(4.0)).h(px(1.0)).bg(l.ink.opacity(0.10))),
        cx,
    ).into_any_element())
}

/// Live `/swarm` bar rendered above the composer while a swarm contract is active on the chat.
pub fn status_bar(room: &mut Room, id: &str, sw: Swarm, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let (running, queued, done_helpers, spent, open, claimed, q_done) = room.desk.read(|s| {
        let (running, queued, _, done_helpers) = s.crew.helpers.counts(id);
        let (live_spent, _) = s.crew.helpers.spending(id);
        let (open, claimed, q_done) = s.pace.queue_counts(&list_of(id));
        (running, queued, done_helpers, live_spent.max(sw.spent), open, claimed, q_done)
    });

    let mut stats = vec![tf!("{active}/{max} activos", active = running, max = sw.effective_concurrent())];
    if queued > 0 { stats.push(tf!("{n} en cola", n = queued)); }
    let q_total = open + claimed + q_done;
    if q_total > 0 {
        stats.push(tf!("Cola {done}/{total}", done = q_done, total = q_total));
    } else if done_helpers > 0 {
        stats.push(tf!("{n} hechos", n = done_helpers));
    }
    if sw.budget > 0 {
        stats.push(format!("{}/{}", swarm::format_tokens(spent), sw.budget_label()));
    } else if spent > 0 {
        stats.push(swarm::format_tokens(spent));
    }
    if sw.coalesced_turns > 0 {
        stats.push(tf!("{n} lotes", n = sw.coalesced_turns));
    }
    let line = stats.join(" · ");

    let chat_id = id.to_owned();
    let me = cx.entity().downgrade();
    let sw_menu = sw.clone();
    let limits_btn = menu::trigger(
        "swarm-live-limits",
        false,
        move |_, _| {
            let mut rows = vec![Entry::header(t!("Concurrencia"))];
            for n in CONC_OPTIONS {
                let (me, chat_id) = (me.clone(), chat_id.clone());
                rows.push(Entry::row(tf!("{n} a la vez", n = n), move |_, cx| {
                    let _ = me.update(cx, |room, cx| {
                        room.desk.update_swarm(&chat_id, |s| { s.max_concurrent = n; s.max_total = s.max_total.max(n); });
                        cx.notify();
                    });
                }).on(n == sw_menu.effective_concurrent()));
            }
            rows.push(Entry::line());
            rows.push(Entry::header(t!("Presupuesto")));
            for b in BUDGET_OPTIONS {
                let (me, chat_id) = (me.clone(), chat_id.clone());
                rows.push(Entry::row(swarm::format_tokens(b), move |_, cx| {
                    let _ = me.update(cx, |room, cx| {
                        room.desk.update_swarm(&chat_id, |s| s.budget = b);
                        cx.notify();
                    });
                }).on(b == sw_menu.budget));
            }
            rows.push(Entry::line());
            rows.push(Entry::header(t!("Modelos")));
            for (label, list) in model_presets() {
                let (me, chat_id) = (me.clone(), chat_id.clone());
                let active = list == sw_menu.allowed_models;
                rows.push(Entry::row(label, move |_, cx| {
                    let list = list.clone();
                    let _ = me.update(cx, |room, cx| {
                        room.desk.update_swarm(&chat_id, |s| s.allowed_models = list.clone());
                        cx.notify();
                    });
                }).on(active));
            }
            rows.push(Entry::line());
            let (me, chat_id, next_blind) = (me.clone(), chat_id.clone(), !sw_menu.blind_verify);
            rows.push(Entry::row(t!("Verificación ciega"), move |_, cx| {
                let _ = me.update(cx, |room, cx| {
                    room.desk.update_swarm(&chat_id, |s| s.blind_verify = next_blind);
                    cx.notify();
                });
            }).on(sw_menu.blind_verify));
            rows
        },
        div()
            .h(px(24.0))
            .px(px(9.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .rounded(crate::look::corner::BUTTON)
            .bg(l.ink.opacity(0.08))
            .hover({
                let ink = l.ink;
                move |s| s.bg(ink.opacity(0.13))
            })
            .cursor_pointer()
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(l.ink)
            .child(t!("Límites"))
            .child(glyph("chevron-down", 10.0, l.soft)),
    );

    let stop_id = id.to_owned();
    let close = controls::hover("swarm-off", 24.0, transparent_black(), move |p| controls::sym("x", 13.0 * p.scale, l.soft), cx)
        .says(t!("Detener el enjambre"), "")
        .aria_label(t!("Detener el enjambre"))
        .on_click(cx.listener(move |room, _, _, cx| {
            room.desk.stop_swarm(&stop_id);
            cx.notify();
        }));

    let title = if sw.goal.is_empty() { t!("Enjambre").to_owned() } else { sw.goal.clone() };
    div()
        .flex()
        .items_center()
        .gap(px(7.0))
        .px(px(12.0))
        .py(px(7.0))
        .rounded(corner::PANEL)
        .bg(crate::scenery::field(0.06, cx))
        .border_1()
        .border_color(l.ink.opacity(0.10))
        .text_size(text::NOTE)
        .child(glyph("layers", 16.0, l.ink))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().truncate().font_weight(FontWeight::MEDIUM).child(title))
                .child(
                    div()
                        .truncate()
                        .text_color(l.soft)
                        .font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
                        .child(line),
                ),
        )
        .child(limits_btn)
        .child(close)
        .into_any_element()
}
