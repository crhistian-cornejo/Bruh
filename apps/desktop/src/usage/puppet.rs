//! Orders for the photos: the panel with figures of example, inside the window. Nothing is read and nothing goes in the bar.
use super::{dashboard, panel, State};
use crate::{room::Room, stage};
use bruh_system::{
    ccusage::{AgentDay, BlockRecord, DayRecord, ModelEntry, Report},
    usage::{Client, DuetCredit, Plan, Quota, Reserve, Spent},
    words::now,
};
use chrono::{Days, Local};
use gpui::*;

fn sample_cc_report() -> Report {
    let today = Local::now().date_naive();
    let mut days = Vec::new();
    // Deterministic 75-day synthetic activity across 5 providers (zero personal data).
    for offset in (0..75u64).rev() {
        let d = today.checked_sub_days(Days::new(offset)).unwrap_or(today);
        let ds = d.format("%Y-%m-%d").to_string();
        // Skip occasional weekends/rest days for a realistic heatmap cadence.
        let wave = ((offset * 17 + 5) % 11) as u64;
        if wave == 0 && offset > 2 {
            continue;
        }
        let scale = 1 + (wave % 6) + if offset < 7 { 2 } else { 0 };
        let c_in = 140_000 * scale;
        let c_out = 48_000 * scale;
        let c_cc = 520_000 * scale;
        let c_cr = 14_500_000 * scale;
        let c_cost = 4.6 * scale as f64;

        let x_in = 70_000 * scale;
        let x_out = 26_000 * scale;
        let x_cc = 110_000 * scale;
        let x_cr = 6_200_000 * scale;
        let x_cost = 1.9 * scale as f64;

        let g_in = 55_000 * scale;
        let g_out = 18_000 * scale;
        let g_cc = 40_000 * scale;
        let g_cr = 3_400_000 * scale;
        let g_cost = 0.85 * scale as f64;

        let k_in = if offset % 2 == 0 { 22_000 * scale } else { 0 };
        let k_out = if offset % 2 == 0 { 9_000 * scale } else { 0 };
        let k_cr = if offset % 2 == 0 { 950_000 * scale } else { 0 };
        let k_cost = if offset % 2 == 0 { 0.42 * scale as f64 } else { 0.0 };

        let o_in = if offset % 3 == 0 { 30_000 * scale } else { 0 };
        let o_out = if offset % 3 == 0 { 11_000 * scale } else { 0 };
        let o_cr = if offset % 3 == 0 { 1_300_000 * scale } else { 0 };
        let o_cost = if offset % 3 == 0 { 0.55 * scale as f64 } else { 0.0 };

        let mut agents = vec![
            AgentDay {
                agent: "claude".into(),
                input: c_in,
                output: c_out,
                cache_create: c_cc,
                cache_read: c_cr,
                total_tokens: c_in + c_out + c_cc + c_cr,
                cost: c_cost,
                models: vec![
                    ModelEntry { model: "claude-opus-5".into(), agent: "claude".into(), input: c_in * 3 / 4, output: c_out * 3 / 4, cache_create: c_cc * 3 / 4, cache_read: c_cr * 3 / 4, cost: c_cost * 0.82 },
                    ModelEntry { model: "claude-sonnet-4-6".into(), agent: "claude".into(), input: c_in / 4, output: c_out / 4, cache_create: c_cc / 4, cache_read: c_cr / 4, cost: c_cost * 0.18 },
                ],
            },
            AgentDay {
                agent: "codex".into(),
                input: x_in,
                output: x_out,
                cache_create: x_cc,
                cache_read: x_cr,
                total_tokens: x_in + x_out + x_cc + x_cr,
                cost: x_cost,
                models: vec![
                    ModelEntry { model: "gpt-6.3-astra".into(), agent: "codex".into(), input: x_in, output: x_out, cache_create: x_cc, cache_read: x_cr, cost: x_cost },
                ],
            },
            AgentDay {
                agent: "antigravity".into(),
                input: g_in,
                output: g_out,
                cache_create: g_cc,
                cache_read: g_cr,
                total_tokens: g_in + g_out + g_cc + g_cr,
                cost: g_cost,
                models: vec![
                    ModelEntry { model: "gemini-4-neon-high".into(), agent: "antigravity".into(), input: g_in, output: g_out, cache_create: g_cc, cache_read: g_cr, cost: g_cost },
                ],
            },
        ];
        if k_in > 0 {
            agents.push(AgentDay {
                agent: "grok".into(),
                input: k_in,
                output: k_out,
                cache_create: 0,
                cache_read: k_cr,
                total_tokens: k_in + k_out + k_cr,
                cost: k_cost,
                models: vec![ModelEntry { model: "grok-4.7".into(), agent: "grok".into(), input: k_in, output: k_out, cache_create: 0, cache_read: k_cr, cost: k_cost }],
            });
        }
        if o_in > 0 {
            agents.push(AgentDay {
                agent: "opencode".into(),
                input: o_in,
                output: o_out,
                cache_create: 0,
                cache_read: o_cr,
                total_tokens: o_in + o_out + o_cr,
                cost: o_cost,
                models: vec![ModelEntry { model: "deepseek-v4.1".into(), agent: "opencode".into(), input: o_in, output: o_out, cache_create: 0, cache_read: o_cr, cost: o_cost }],
            });
        }
        let models: Vec<ModelEntry> = agents.iter().flat_map(|a| a.models.clone()).collect();
        let input: u64 = agents.iter().map(|a| a.input).sum();
        let output: u64 = agents.iter().map(|a| a.output).sum();
        let cache_create: u64 = agents.iter().map(|a| a.cache_create).sum();
        let cache_read: u64 = agents.iter().map(|a| a.cache_read).sum();
        let total_tokens: u64 = agents.iter().map(|a| a.total_tokens).sum();
        let cost: f64 = agents.iter().map(|a| a.cost).sum();
        days.push(DayRecord { date: ds, input, output, cache_create, cache_read, total_tokens, cost, agents, models });
    }
    let blocks = vec![BlockRecord {
        id: "demo-active".into(),
        start: "2026-12-29T18:00:00Z".into(),
        end: "2026-12-29T23:00:00Z".into(),
        active: true,
        gap: false,
        entries: 128,
        input: 420_000,
        output: 135_000,
        cache_create: 880_000,
        cache_read: 25_340_000,
        total_tokens: 26_775_000,
        cost: 17.38,
        tokens_per_min: 148_700.0,
        cost_per_hour: 5.79,
        projected_cost: 28.95,
        models: vec!["claude-opus-5".into()],
    }];
    Report { version: "ccusage 20.1.7".into(), fetched_at: now(), range_days: 90, days, blocks, available: true }
}

fn sample(s: &mut State, with_reserves: bool) {
    s.data = Default::default();
    let quota = |name: &str, used: f64, hours: f64| Quota { name: name.into(), used, resets: Some(now() + hours * 3600.0), scoped: false };
    let claude_reserves = if with_reserves { vec![Reserve { label: "Uso extra".into(), detail: "80 % libre".into(), extra: true }] } else { vec![] };
    let codex_reserves = if with_reserves { vec![Reserve { label: "Pases de reinicio".into(), detail: "2".into(), extra: true }] } else { vec![] };
    let agy_plan = Plan { name: String::new(), quotas: vec![quota("5 horas", 4.0, 3.5), quota("Semana", 12.0, 44.0)], reserves: vec![Reserve { label: "Otros modelos".into(), detail: "100 % libre".into(), extra: false }], ..Plan::default() };
    s.data.plans = [(Client::Claude, Plan { name: "Max".into(), quotas: vec![quota("5 horas", 23.0, 3.0), quota("Semana", 61.0, 70.0), quota("Semana Opus", 8.0, 70.0)], reserves: claude_reserves, ..Plan::default() }),
        (Client::Codex, Plan { name: "Plus".into(), quotas: vec![quota("5 horas", 82.0, 2.0), quota("Semana", 94.0, 90.0)], reserves: codex_reserves, ..Plan::default() })].into();
    if with_reserves {
        s.data.plans.insert(Client::Antigravity, agy_plan);
    } else {
        s.data.problems = [(Client::Antigravity, "Sin sesión".to_owned())].into();
    }
    let spent = |client, turns, input, cached, output| Spent { client, turns, input, cached, output, cost: 0.0 };
    s.data.note([("claude-opus-5".to_owned(), spent(Client::Claude, 14, 420_000, 2_100_000, 96_000)), ("gpt-6-codex".to_owned(), spent(Client::Codex, 6, 180_000, 610_000, 41_000)),
        ("claude-haiku-4".to_owned(), spent(Client::Claude, 9, 22_000, 40_000, 3_000)), ("grok".to_owned(), spent(Client::Grok, 2, 0, 0, 0))].into());
    s.data.live = [("sample".to_owned(), [("gpt-6-codex".to_owned(), spent(Client::Codex, 0, 0, 0, 0))].into())].into();
}

pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "usage" { return false; }
    match rest {
        "close" => room.parts.usage.inline = None,
        // What the limits say over the field, one and three at once, and in his balloon.
        "told" | "told all" => {
            use bruh_core::model::Client as C;
            let one = |client, text: &str| super::Told::new(client, text);
            let mut all = vec![one(C::Antigravity, "Gemini renovó su límite de 5 horas")];
            if rest == "told all" { all.extend([one(C::Codex, "Ojo: llevas el 82 % del límite de semana de ChatGPT."), one(C::Claude, "Claude ya renovó su límite de 5 horas")]); }
            room.parts.usage.told = all; cx.notify();
        }
        "balloon" => { crate::float::tell_usage(room, vec![super::Told::new(bruh_core::model::Client::Antigravity, "Gemini renovó su límite de 5 horas")], true, cx); }
        // The whole way of a notice, from the limits to whoever says it.
        "alert" | "alert all" => {
            use bruh_system::usage::{Alert, AlertKind};
            let mut all = vec![Alert { kind: AlertKind::Reset, client: Client::Claude, text: "Claude ya renovó su límite de 5 horas".into() }];
            if rest == "alert all" { all.push(Alert { kind: AlertKind::Limit, client: Client::Codex, text: "ChatGPT agotó su límite de 5 horas. Se renueva a las 23:10.".into() }); }
            super::deliver(room, all, cx);
        }
        "bar" => super::install(room, window, cx),
        "middle" => println!("usage middle: {:?}", super::middle()),
        "window" => super::toggle(room, cx),
        // Outside of this turn: the press comes back here.
        #[cfg(target_os = "macos")]
        "press" => cx.spawn(async move |_, _| super::bar::poke()).detach(),
        #[cfg(target_os = "macos")]
        "elsewhere" => super::bar::elsewhere(),
        #[cfg(target_os = "macos")]
        "sight" => println!("usage sight: {:?} open: {}", super::bar::sight(), room.parts.usage.panel.is_some()),
        "where" => println!("usage panel: {} high, open: {}", panel::height(room), room.parts.usage.panel.is_some()),
        "dashboard" | "dashboard cost" => {
            sample(&mut room.parts.usage, true);
            room.parts.usage.data.cc = sample_cc_report();
            room.parts.usage.dashboard.range = dashboard::Range::Month;
            room.parts.usage.dashboard.metric = if rest == "dashboard cost" { dashboard::Metric::Cost } else { dashboard::Metric::Tokens };
            stage::open(room, stage::Page::Usage, window, cx);
        }
        "cc" => {
            sample(&mut room.parts.usage, true);
            room.parts.usage.data.cc = sample_cc_report();
            if room.parts.usage.inline.is_none() {
                let me = cx.entity();
                cx.defer_in(window, move |room, window, cx| { room.parts.usage.inline = Some(cx.new(|cx| panel::Panel::new(me, window, cx))); cx.notify(); });
            }
        }
        _ => {
            match rest {
                "empty" => room.parts.usage.data = Default::default(),
                "credit" => room.body.prefs.set("duetCredit", DuetCredit { used: 81.52, total: 500.0, read: now(), resets: Some(now() + 70.0 * 3600.0) }),
                "reading" => room.parts.usage.credit = super::Credit::Reading,
                "lost" => room.parts.usage.credit = super::Credit::Lost,
                "idle" => room.parts.usage.credit = super::Credit::Idle,
                "nocredit" => room.body.prefs.set("duetCredit", serde_json::Value::Null),
                "reserves" => sample(&mut room.parts.usage, true),
                _ => sample(&mut room.parts.usage, false),
            }
            if room.parts.usage.inline.is_none() {
                let me = cx.entity();
                cx.defer_in(window, move |room, window, cx| { room.parts.usage.inline = Some(cx.new(|cx| panel::Panel::new(me, window, cx))); cx.notify(); });
            }
        }
    }
    cx.notify();
    true
}
