//! General Usage Dashboard (`Page::Usage`): real multi-agent token & API-equivalent USD analytics
//! powered by `ccusage` (with local fallback) plus live subscription quotas, styled with Bayer 8×8 dither visualizations.
use std::{cell::Cell, rc::Rc, sync::Arc};

use bruh_core::catalog;
use bruh_system::{
    ccusage::{
        self, AgentSummary, DayRecord, ModelEntry, ModelSummary, Report, Summary, agent_brand,
        agent_of, client_of, format_pages, format_pct, format_tokens, format_usd,
    },
    usage::{self, Client, DuetCredit, Tone},
};
use chrono::Local;
use gpui::{prelude::*, *};

use super::{
    back,
    dither_viz::{
        agent_color, corner_glow, dither_bar, dither_heatmap, dither_ribbon, dither_timeline_chart,
        token_colors,
    },
    of,
};
use crate::{
    look::*,
    room::Room,
    sides,
    speech::tip::{Edge, Named as _, tip},
    stage::{self, Page},
};

const HEAD: f32 = 44.0;
const PAD: f32 = 14.0;
const MAX_WIDTH: f32 = 1140.0;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Range {
    Day,
    Week,
    #[default]
    Month,
    Quarter,
}
impl Range {
    pub const ALL: [Self; 4] = [Self::Day, Self::Week, Self::Month, Self::Quarter];
    pub fn days(self) -> u32 {
        match self {
            Self::Day => 1,
            Self::Week => 7,
            Self::Month => 30,
            Self::Quarter => 90,
        }
    }
    /// Fetch twice the selected window (capped at 120d) so previous-period deltas and the 12-week heatmap have real data.
    pub fn fetch_days(self) -> u32 {
        match self {
            Self::Day | Self::Week => 84,
            Self::Month => 84,
            Self::Quarter => 120,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Day => t!("Hoy"),
            Self::Week => t!("7d"),
            Self::Month => t!("30d"),
            Self::Quarter => t!("90d"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Metric {
    #[default]
    Tokens,
    Cost,
}

#[derive(Default)]
pub struct State {
    pub range: Range,
    pub metric: Metric,
    pub agent: Option<String>,
    pub hover_day: Option<usize>,
    pub hover_heat: Option<usize>,
    pub show_all_models: bool,
    pub focus: Option<FocusHandle>,
    pub width: Rc<Cell<f32>>,
}

/// Tabular numerals helper so numbers align cleanly vertically.
fn tnum(d: Div) -> Div {
    d.font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
}

fn card(l: &Look) -> Div {
    let dark = l.paper.l < 0.5;
    div()
        .rounded(px(14.0))
        .bg(l.ink.opacity(if dark { 0.045 } else { 0.032 }))
        .border_1()
        .border_color(l.ink.opacity(if dark { 0.10 } else { 0.09 }))
}

fn quota_tone_color(used: f64) -> Hsla {
    rgb(match usage::tone(used) {
        Tone::Red => 0xff453a,
        Tone::Orange => 0xff9f0a,
        Tone::Green => 0x32d74b,
    })
    .into()
}

/// Builds a fallback `ccusage::Report` from Bruh's local `uso.json` when `ccusage` has not returned data yet.
fn local_fallback_report(data: &usage::Usage) -> Report {
    let mut days = Vec::new();
    for (date, bill) in &data.days {
        let mut d_in = 0u64;
        let mut d_out = 0u64;
        let mut d_cache = 0u64;
        let mut d_cost = 0.0f64;
        let mut by_agent: std::collections::BTreeMap<String, (u64, u64, u64, f64, Vec<ModelEntry>)> =
            std::collections::BTreeMap::new();
        let mut all_models = Vec::new();
        for (model, spent) in bill {
            let agent = agent_of(spent.client).to_owned();
            let input = spent.input.max(0) as u64;
            let output = spent.output.max(0) as u64;
            let cached = spent.cached.max(0) as u64;
            let cost = spent.cost.max(0.0);
            let entry = ModelEntry {
                model: model.clone(),
                agent: agent.clone(),
                input,
                output,
                cache_create: 0,
                cache_read: cached,
                cost,
            };
            d_in += input;
            d_out += output;
            d_cache += cached;
            d_cost += cost;
            all_models.push(entry.clone());
            let a = by_agent.entry(agent).or_default();
            a.0 += input;
            a.1 += output;
            a.2 += cached;
            a.3 += cost;
            a.4.push(entry);
        }
        let agents = by_agent
            .into_iter()
            .map(|(agent, (input, output, cache_read, cost, models))| ccusage::AgentDay {
                agent,
                input,
                output,
                cache_create: 0,
                cache_read,
                total_tokens: input + output + cache_read,
                cost,
                models,
            })
            .collect();
        days.push(DayRecord {
            date: date.clone(),
            input: d_in,
            output: d_out,
            cache_create: 0,
            cache_read: d_cache,
            total_tokens: d_in + d_out + d_cache,
            cost: d_cost,
            agents,
            models: all_models,
        });
    }
    Report {
        version: String::new(),
        fetched_at: 0.0,
        range_days: 35,
        days,
        blocks: vec![],
        available: false,
    }
}

/// Called when `Page::Usage` opens: focuses the dashboard and kicks off fresh real `ccusage` + quota reads.
pub fn shown(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let focus = room
        .parts
        .usage
        .dashboard
        .focus
        .get_or_insert_with(|| cx.focus_handle())
        .clone();
    focus.focus(window, cx);
    let fetch_days = room.parts.usage.dashboard.range.fetch_days();
    super::refresh_cc(room, fetch_days, true, false, cx);
    super::refresh_smart(room, 180.0, 21_600.0, false, cx);
    room.body.perplexity.refresh(180.0);
}

fn set_range(room: &mut Room, range: Range, cx: &mut Context<Room>) {
    let s = &mut room.parts.usage.dashboard;
    if s.range == range {
        return;
    }
    s.range = range;
    s.hover_day = None;
    let fetch_days = range.fetch_days();
    super::refresh_cc(room, fetch_days, true, false, cx);
    cx.notify();
}

fn set_metric(room: &mut Room, metric: Metric, cx: &mut Context<Room>) {
    let s = &mut room.parts.usage.dashboard;
    if s.metric == metric {
        return;
    }
    s.metric = metric;
    cx.notify();
}

fn toggle_agent(room: &mut Room, agent: Option<String>, cx: &mut Context<Room>) {
    let s = &mut room.parts.usage.dashboard;
    if s.agent == agent {
        s.agent = None;
    } else {
        s.agent = agent;
    }
    s.hover_day = None;
    s.hover_heat = None;
    cx.notify();
}

fn delta_badge(current: f64, previous: Option<f64>, l: &Look) -> Option<Div> {
    let prev = previous.filter(|&p| p > 0.0)?;
    let pct = (current - prev) / prev * 100.0;
    if !pct.is_finite() {
        return None;
    }
    let sign = if pct >= 0.0 { "+" } else { "" };
    let text = if bruh_lang::now() == bruh_lang::Lang::Es {
        format!("{sign}{:.1} %", pct).replace('.', ",")
    } else {
        format!("{sign}{:.1}%", pct)
    };
    let tint = if pct.abs() < 1.0 {
        l.soft
    } else if pct > 0.0 {
        rgb(0xd97857).into()
    } else {
        rgb(0x22c58b).into()
    };
    Some(
        tnum(div())
            .px(px(6.0))
            .py(px(1.5))
            .rounded(crate::look::corner::SMALL)
            .bg(tint.opacity(0.14))
            .text_size(px(10.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(tint)
            .child(text),
    )
}

fn kpi_card(
    id: &'static str,
    label: &'static str,
    value: String,
    subtitle: String,
    badge: Option<Div>,
    accent: Hsla,
    extra: Option<AnyElement>,
    l: &Look,
) -> Stateful<Div> {
    card(l)
        .id(id)
        .relative()
        .overflow_hidden()
        .flex_1()
        .min_w(px(195.0))
        .p(px(14.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        // Subtle Bayer-dither halftone glow tucked into the top-right corner.
        .child(
            div()
                .absolute()
                .top_0()
                .right_0()
                .w(px(120.0))
                .h(px(66.0))
                .child(corner_glow(accent, l)),
        )
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().size(px(6.0)).rounded_full().bg(accent))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(l.soft)
                                .child(label),
                        ),
                )
                .children(badge),
        )
        .child(
            tnum(div())
                .relative()
                .text_size(px(23.0))
                .line_height(px(27.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(l.ink)
                .child(value),
        )
        .children(extra)
        .child(
            div()
                .relative()
                .text_size(px(11.0))
                .line_height(px(14.0))
                .text_color(l.soft)
                .truncate()
                .child(subtitle),
        )
}

fn provider_logo_or_dot(agent: &str, size: f32, l: &Look) -> AnyElement {
    if let Some(client) = client_of(agent) {
        crate::speech::brand::logo(Some(back(client)), size).into_any_element()
    } else {
        div()
            .size(px(size * 0.65))
            .rounded_full()
            .bg(agent_color(agent, l))
            .into_any_element()
    }
}

fn header(room: &mut Room, roomy: bool, using_cc: bool, l: &Look, cx: &mut Context<Room>) -> AnyElement {
    let (left, _) = crate::crew::margins(room, roomy);
    let u = &room.parts.usage;
    let range = u.dashboard.range;
    let metric = u.dashboard.metric;
    let loading = u.cc_loading || !u.reading.is_empty();
    let version = u.data.cc.version.clone();
    let age_label = if using_cc {
        if version.is_empty() {
            "ccusage".to_owned()
        } else {
            version
        }
    } else {
        t!("Registro local").to_owned()
    };

    let back_btn = tip("tip usage-back", t!("Volver al chat"))
        .edge(Edge::Leading)
        .below()
        .child(
            div()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    sides::back("usage-back", t!("Volver al chat"), cx)
                        .on_click(cx.listener(|room, _, window, cx| stage::open(room, Page::Chat, window, cx))),
                ),
        );

    let range_choices = Choices::new(
        Range::ALL
            .into_iter()
            .map(|r| (SharedString::from(format!("usage-r-{}", r.days())), SharedString::from(r.label()), r == range))
            .collect(),
    )
    .framed(true)
    .on_change(cx.listener(|room, i: &usize, _, cx| {
        if let Some(&r) = Range::ALL.get(*i) {
            set_range(room, r, cx);
        }
    }));

    let metric_choices = Choices::new(vec![
        ("usage-m-tokens".into(), t!("Tokens").into(), metric == Metric::Tokens),
        ("usage-m-cost".into(), t!("Coste").into(), metric == Metric::Cost),
    ])
    .framed(true)
    .on_change(cx.listener(|room, i: &usize, _, cx| {
        set_metric(room, if *i == 1 { Metric::Cost } else { Metric::Tokens }, cx);
    }));

    let refresh_btn = div()
        .size(px(30.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .map(|d| {
            if loading {
                d.child(Spinner::new(l.soft))
            } else {
                d.child(
                    sides::bare("usage-dash-refresh", "refresh-cw", t!("Actualizar"), false, cx)
                        .says(t!("Actualizar uso y cuotas"), "R")
                        .on_click(cx.listener(|room, _, _, cx| {
                            let days = room.parts.usage.dashboard.range.fetch_days();
                            super::refresh_cc(room, days, true, true, cx);
                            super::refresh_smart(room, 0.0, 0.0, true, cx);
                        })),
                )
            }
        });

    let badge_dot = if using_cc { rgb(0x28c78d).into() } else { l.soft };
    let source_pill = div()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(crate::look::corner::SMALL)
        .bg(l.ink.opacity(0.06))
        .flex()
        .items_center()
        .gap(px(5.0))
        .text_size(px(10.5))
        .text_color(l.soft)
        .child(div().size(px(5.5)).rounded_full().bg(badge_dot))
        .child(age_label);

    let line = div()
        .id("usage-head")
        .h(px(HEAD))
        .flex_none()
        .w_full()
        .flex()
        .items_center()
        .gap(px(10.0))
        .pl(px(PAD + left))
        .pr(px(PAD))
        .border_b_1()
        .border_color(l.ink.opacity(0.08))
        .when(!sides::trail::alone(room), |d| d.child(back_btn))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().text_size(text::LEAD).font_weight(FontWeight::SEMIBOLD).child(t!("Uso")))
                .child(source_pill),
        )
        .child(div().flex_1())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(range_choices)
                .child(metric_choices)
                .child(refresh_btn),
        );

    if roomy {
        line.window_control_area(WindowControlArea::Drag)
            .on_mouse_down(MouseButton::Left, |e, window, _| {
                if e.click_count == 2 {
                    window.titlebar_double_click();
                } else {
                    window.start_window_move();
                }
            })
            .into_any_element()
    } else {
        line.into_any_element()
    }
}

fn provider_filter_bar(
    agents: &[AgentSummary],
    selected: Option<&str>,
    cost_mode: bool,
    l: &Look,
    cx: &mut Context<Room>,
) -> AnyElement {
    let dark = l.paper.l < 0.5;
    let pill = |id: SharedString, active: bool, accent: Option<Hsla>| {
        let base = div()
            .id(id)
            .h(px(28.0))
            .px(px(10.0))
            .rounded(crate::look::corner::BUTTON)
            .flex()
            .items_center()
            .gap(px(6.0))
            .cursor_pointer()
            .text_size(px(11.5))
            .border_1()
            .active(|s| s.opacity(0.75));
        if active {
            let border = accent.unwrap_or(l.ink).opacity(0.45);
            let fill = accent.map(|c| c.opacity(if dark { 0.16 } else { 0.11 })).unwrap_or_else(|| l.ink.opacity(if dark { 0.16 } else { 0.09 }));
            base.bg(fill).border_color(border).font_weight(FontWeight::SEMIBOLD).text_color(l.ink)
        } else {
            base.bg(l.ink.opacity(if dark { 0.04 } else { 0.03 }))
                .border_color(l.ink.opacity(0.09))
                .text_color(l.soft)
                .hover(|s| s.bg(l.ink.opacity(0.08)))
        }
    };

    let all_pill = pill("usage-f-all".into(), selected.is_none(), None)
        .child(t!("Todos"))
        .on_click(cx.listener(|room, _, _, cx| toggle_agent(room, None, cx)));

    div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(all_pill)
        .children(agents.iter().map(|a| {
            let key = a.agent.clone();
            let active = selected == Some(a.agent.as_str());
            let col = agent_color(&a.agent, l);
            let figure = if cost_mode { format_usd(a.cost) } else { format_tokens(a.total_tokens) };
            pill(SharedString::from(format!("usage-f-{}", a.agent)), active, Some(col))
                .child(provider_logo_or_dot(&a.agent, 13.0, l))
                .child(agent_brand(&a.agent))
                .child(tnum(div()).text_size(px(10.5)).text_color(if active { l.ink.opacity(0.8) } else { l.soft.opacity(0.85) }).child(figure))
                .on_click(cx.listener(move |room, _, _, cx| toggle_agent(room, Some(key.clone()), cx)))
        }))
        .into_any_element()
}

fn token_translation_card(summary: &Summary, l: &Look) -> AnyElement {
    let colors = token_colors(l);
    let total = summary.total_tokens.max(1) as f64;
    let items = [
        (t!("Lectura caché"), summary.cache_read, colors[0]),
        (t!("Escritura caché"), summary.cache_create, colors[1]),
        (t!("Entrada nueva"), summary.input, colors[2]),
        (t!("Salida generada"), summary.output, colors[3]),
    ];
    let segments: Vec<(f64, Hsla)> = items.iter().map(|(_, v, c)| (*v as f64, *c)).collect();
    let out_ratio = if summary.input > 0 {
        summary.output as f64 / summary.input as f64
    } else {
        0.0
    };

    card(l)
        .flex_1()
        .min_w(px(300.0))
        .p(px(15.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Traducción en tokens")))
                        .child(div().text_size(px(11.0)).text_color(l.soft).child(t!("Composición del tráfico y escala humana"))),
                )
                .child(
                    tnum(div())
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(crate::look::corner::SMALL)
                        .bg(l.ink.opacity(0.06))
                        .text_size(px(10.5))
                        .text_color(l.soft)
                        .child(format_pages(summary.total_tokens)),
                ),
        )
        .child(dither_ribbon(segments, 22.0, l))
        .child(
            div().flex().flex_col().gap(px(7.0)).children(items.into_iter().map(|(name, count, col)| {
                let pct = count as f64 / total * 100.0;
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(11.5))
                    .child(div().size(px(8.0)).rounded(px(2.0)).flex_none().bg(col))
                    .child(div().flex_1().min_w_0().truncate().child(name))
                    .child(
                        tnum(div())
                            .w(px(76.0))
                            .flex_none()
                            .text_right()
                            .text_size(px(10.5))
                            .text_color(l.soft)
                            .child(format_pages(count)),
                    )
                    .child(
                        tnum(div())
                            .w(px(48.0))
                            .flex_none()
                            .text_right()
                            .text_size(px(11.0))
                            .text_color(l.soft)
                            .child(format_pct(pct)),
                    )
                    .child(
                        tnum(div())
                            .w(px(68.0))
                            .flex_none()
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format_tokens(count)),
                    )
            })),
        )
        .child(div().h(px(1.0)).bg(l.ink.opacity(0.08)))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(11.0))
                .text_color(l.soft)
                .child(tnum(div()).child(tf!(
                    "Tarifa efectiva: {rate} / 1M tokens",
                    rate = format_usd(summary.cost_per_million)
                )))
                .child(tnum(div()).child(tf!("Salida / entrada: {ratio}×", ratio = format!("{out_ratio:.2}")))),
        )
        .into_any_element()
}

fn heatmap_card(
    summary: &Summary,
    hover_heat: Option<usize>,
    accent: Hsla,
    l: &Look,
    cx: &mut Context<Room>,
) -> AnyElement {
    let me = cx.entity().downgrade();
    let on_hover: Rc<dyn Fn(Option<usize>, &mut App)> = Rc::new(move |idx, cx| {
        let _ = me.update(cx, |room, cx| {
            if room.parts.usage.dashboard.hover_heat != idx {
                room.parts.usage.dashboard.hover_heat = idx;
                cx.notify();
            }
        });
    });

    let readout = hover_heat
        .and_then(|i| summary.heatmap.get(i))
        .filter(|c| !c.future)
        .map(|c| {
            if c.tokens == 0 {
                tf!("{date} · sin uso", date = c.date)
            } else {
                format!("{} · {} · {}", c.date, format_tokens(c.tokens), format_usd(c.cost))
            }
        })
        .unwrap_or_else(|| tf!("{n} días activos en el rango", n = summary.active_days));

    let legend_steps = [0.0f32, 0.28, 0.56, 0.82, 1.0];

    card(l)
        .flex_none()
        .min_w(px(280.0))
        .p(px(15.0))
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Mapa de actividad")))
                        .child(tnum(div()).text_size(px(11.0)).text_color(l.soft).child(readout)),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .justify_center()
                .py(px(2.0))
                .child(dither_heatmap(summary.heatmap.clone(), hover_heat, accent, *l, on_hover)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(10.5))
                .text_color(l.soft)
                .child(t!("Últimas 12 semanas"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(t!("Menos"))
                        .children(legend_steps.into_iter().map(|v| {
                            let bg = if v <= 0.0 {
                                l.ink.opacity(0.07)
                            } else {
                                accent.opacity(0.22 + 0.78 * v)
                            };
                            div().size(px(9.0)).rounded(px(2.0)).bg(bg)
                        }))
                        .child(t!("Más")),
                ),
        )
        .into_any_element()
}

fn live_quotas_section(room: &Room, wide: bool, l: &Look, cx: &mut Context<Room>) -> AnyElement {
    let data = &room.parts.usage.data;
    let reading = &room.parts.usage.reading;
    let duet = DuetCredit::shown(bruh_system::words::now(), &room.body.prefs)
        .then(|| DuetCredit::load(&room.body.prefs))
        .flatten()
        .filter(|c| c.current(bruh_system::words::now()));

    let cards = Client::REPORTING.into_iter().map(|client| {
        let plan = data.plans.get(&client);
        let is_reading = reading.contains(&client);
        let can = room.parts.clients.installed(back(client)) && !is_reading;
        let renewal = plan.and_then(|p| p.tightest()).and_then(|q| usage::renewal(q.resets));

        let head = div()
            .flex()
            .items_center()
            .gap(px(7.0))
            .child(crate::speech::brand::logo(Some(back(client)), 15.0))
            .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(client.brand()))
            .children(plan.filter(|p| !p.name.is_empty()).map(|p| {
                div()
                    .px(px(6.0))
                    .py(px(1.0))
                    .rounded(crate::look::corner::SMALL)
                    .bg(l.ink.opacity(0.07))
                    .text_size(px(10.0))
                    .text_color(l.soft)
                    .child(p.name.clone())
            }))
            .child(div().flex_1())
            .map(|d| {
                if is_reading {
                    d.child(Spinner::new(l.soft).sized(11.0, 1.5))
                } else {
                    d.children(renewal.map(|r| {
                        div()
                            .text_size(px(10.5))
                            .text_color(l.soft)
                            .truncate()
                            .child(tf!("se renueva {r}", r = r))
                    }))
                }
            });

        let body = match plan {
            Some(plan) => div()
                .flex()
                .flex_col()
                .gap(px(7.0))
                .children(plan.quotas.iter().map(|q| {
                    let used = if q.current() { q.used } else { 0.0 };
                    let col = quota_tone_color(used);
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_size(px(11.0))
                                .child(div().text_color(l.soft).child(usage::quota_title(&q.name)))
                                .child(
                                    tnum(div())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(l.ink)
                                        .child(format!("{} %", used.round() as i64)),
                                ),
                        )
                        .child(dither_bar(used / 100.0, col, 3, 2.5, false, l))
                }))
                .when(client == Client::Claude, |d| {
                    d.children(duet.clone().map(|c| {
                        let col = quota_tone_color(c.percent());
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .pt(px(2.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(11.0))
                                    .child(div().text_color(l.soft).child("Claude Duet"))
                                    .child(
                                        tnum(div())
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(format!("{} / {}", DuetCredit::money(c.used), DuetCredit::money(c.total))),
                                    ),
                            )
                            .child(dither_bar(c.percent() / 100.0, col, 3, 2.5, false, l))
                    }))
                })
                .into_any_element(),
            None => div()
                .text_size(px(11.5))
                .text_color(l.soft)
                .child(data.problems.get(&client).cloned().unwrap_or_else(|| {
                    if room.parts.clients.installed(back(client)) {
                        t!("Leyendo su límite…").into()
                    } else {
                        t!("Sin instalar").into()
                    }
                }))
                .into_any_element(),
        };

        card(l)
            .id(SharedString::from(format!("usage-q-{}", client.brand())))
            .flex_1()
            .min_w(px(220.0))
            .p(px(13.0))
            .flex()
            .flex_col()
            .gap(px(9.0))
            .when(can, |d| {
                d.cursor_pointer()
                    .hover(|s| s.border_color(l.ink.opacity(0.20)))
                    .on_click(cx.listener(move |room, _, _, cx| super::reread(room, client, cx)))
            })
            .says(tf!("Actualizar los límites de {}", client.brand()), "")
            .child(head)
            .child(body)
    });

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Cuotas en vivo")))
                .child(div().text_size(px(11.0)).text_color(l.soft).child(t!("Haz clic en una tarjeta para actualizar"))),
        )
        .child(
            div()
                .w_full()
                .flex()
                .when(!wide, |d| d.flex_col())
                .gap(px(10.0))
                .children(cards),
        )
        // Below the others: it is a service of the user and none of the clients that spend the tokens above.
        .children(super::panel::perplexity(&room.body.perplexity, l).map(|section| card(l).w_full().px(px(15.0)).py(px(13.0)).child(section)))
        .into_any_element()
}

fn providers_card(
    agents: &[AgentSummary],
    selected: Option<&str>,
    cost_mode: bool,
    l: &Look,
    cx: &mut Context<Room>,
) -> AnyElement {
    let mut rows: Vec<AgentSummary> = agents.to_vec();
    if cost_mode {
        rows.sort_by(|a, b| b.cost.total_cmp(&a.cost).then_with(|| b.total_tokens.cmp(&a.total_tokens)));
    }
    let peak = rows
        .iter()
        .map(|a| if cost_mode { a.cost } else { a.total_tokens as f64 })
        .fold(0.0f64, f64::max)
        .max(1.0);

    card(l)
        .flex_1()
        .min_w(px(280.0))
        .p(px(15.0))
        .flex()
        .flex_col()
        .gap(px(11.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Por proveedor")))
                .child(div().text_size(px(11.0)).text_color(l.soft).child(t!("Clic para filtrar"))),
        )
        .when(rows.is_empty(), |d| {
            d.child(div().py(px(16.0)).text_size(px(12.0)).text_color(l.soft).child(t!("Sin actividad en este rango")))
        })
        .children(rows.into_iter().map(|a| {
            let key = a.agent.clone();
            let active = selected == Some(a.agent.as_str());
            let col = agent_color(&a.agent, l);
            let value = if cost_mode { a.cost } else { a.total_tokens as f64 };
            let frac = (value / peak).sqrt().clamp(0.0, 1.0);
            let share = if cost_mode { a.share_cost } else { a.share_tokens } * 100.0;
            let primary = if cost_mode { format_usd(a.cost) } else { format_tokens(a.total_tokens) };
            let secondary = if cost_mode { format_tokens(a.total_tokens) } else { format_usd(a.cost) };

            div()
                .id(SharedString::from(format!("usage-prov-{}", a.agent)))
                .px(px(8.0))
                .py(px(7.0))
                .mx(px(-8.0))
                .rounded(px(9.0))
                .cursor_pointer()
                .when(active, |d| d.bg(col.opacity(0.11)))
                .hover(|s| s.bg(l.ink.opacity(0.05)))
                .flex()
                .flex_col()
                .gap(px(5.0))
                .on_click(cx.listener(move |room, _, _, cx| toggle_agent(room, Some(key.clone()), cx)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .child(provider_logo_or_dot(&a.agent, 15.0, l))
                        .child(div().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(agent_brand(&a.agent)))
                        .child(
                            tnum(div())
                                .text_size(px(10.5))
                                .text_color(l.soft)
                                .child(tf!("caché {pct}", pct = format_pct(a.cache_hit_rate))),
                        )
                        .child(div().flex_1())
                        .child(tnum(div()).text_size(px(11.0)).text_color(l.soft).child(secondary))
                        .child(tnum(div()).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(primary)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().flex_1().child(dither_bar(frac, col, 3, 2.5, true, l)))
                        .child(tnum(div()).w(px(40.0)).text_right().text_size(px(10.5)).text_color(l.soft).child(format_pct(share))),
                )
        }))
        .into_any_element()
}

fn models_card(
    models: &[ModelSummary],
    lists: &catalog::Lists,
    cost_mode: bool,
    show_all: bool,
    l: &Look,
    cx: &mut Context<Room>,
) -> AnyElement {
    let mut rows: Vec<ModelSummary> = models.to_vec();
    if cost_mode {
        rows.sort_by(|a, b| b.cost.total_cmp(&a.cost).then_with(|| b.total_tokens.cmp(&a.total_tokens)));
    }
    let total_count = rows.len();
    let visible = if show_all { rows.len() } else { rows.len().min(8) };
    let peak = rows
        .iter()
        .map(|m| if cost_mode { m.cost } else { m.total_tokens as f64 })
        .fold(0.0f64, f64::max)
        .max(1.0);

    card(l)
        .flex_1()
        .min_w(px(320.0))
        .p(px(15.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Por modelo")))
                .child(
                    tnum(div())
                        .text_size(px(11.0))
                        .text_color(l.soft)
                        .child(if total_count == 1 { t!("1 modelo").to_owned() } else { tf!("{n} modelos", n = total_count) }),
                ),
        )
        .when(rows.is_empty(), |d| {
            d.child(div().py(px(16.0)).text_size(px(12.0)).text_color(l.soft).child(t!("Sin modelos registrados todavía")))
        })
        .children(rows.into_iter().take(visible).enumerate().map(|(i, m)| {
            let col = agent_color(&m.agent, l);
            let value = if cost_mode { m.cost } else { m.total_tokens as f64 };
            let frac = (value / peak).sqrt().clamp(0.0, 1.0);
            let name = if let Some(client) = client_of(&m.agent) {
                let c = back(client);
                if client == of(bruh_core::model::Client::Antigravity) {
                    catalog::display(&m.model, c, lists)
                } else {
                    catalog::short(&m.model, c, lists)
                }
            } else {
                usage::title(&m.model)
            };
            let primary = if cost_mode { format_usd(m.cost) } else { format_tokens(m.total_tokens) };
            let secondary = if cost_mode { format_tokens(m.total_tokens) } else { format_usd(m.cost) };
            let sub = format!(
                "In {} · Caché {} · Out {}",
                format_tokens(m.input),
                format_tokens(m.cache_read.saturating_add(m.cache_create)),
                format_tokens(m.output),
            );

            div()
                .id(("usage-model-row", i))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .py(px(3.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .child(provider_logo_or_dot(&m.agent, 13.0, l))
                        .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).child(name))
                        .child(tnum(div()).text_size(px(10.5)).text_color(l.soft).child(secondary))
                        .child(tnum(div()).w(px(64.0)).text_right().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(primary)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().w(px(130.0)).flex_none().child(dither_bar(frac, col, 3, 2.5, true, l)))
                        .child(tnum(div()).flex_1().min_w_0().truncate().text_size(px(10.0)).text_color(l.soft).child(sub)),
                )
        }))
        .when(total_count > 8, |d| {
            d.child(
                div()
                    .id("usage-models-more")
                    .pt(px(2.0))
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(l.soft)
                    .hover(|s| s.text_color(l.ink))
                    .child(if show_all { t!("Ver menos").to_owned() } else { tf!("Ver todos ({n})", n = total_count) })
                    .on_click(cx.listener(|room, _, _, cx| {
                        room.parts.usage.dashboard.show_all_models ^= true;
                        cx.notify();
                    })),
            )
        })
        .into_any_element()
}

pub fn page(room: &mut Room, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let kept = room.parts.usage.dashboard.width.clone();
    let width = if kept.get() > 0.0 { kept.get() } else { 960.0 };
    let wide = width >= 780.0;

    let using_cc = room.parts.usage.data.cc.has_data();
    let report = if using_cc {
        room.parts.usage.data.cc.clone()
    } else {
        local_fallback_report(&room.parts.usage.data)
    };
    let range = room.parts.usage.dashboard.range;
    let metric = room.parts.usage.dashboard.metric;
    let cost_mode = metric == Metric::Cost;
    let selected_agent = room.parts.usage.dashboard.agent.clone();
    let hover_day = room.parts.usage.dashboard.hover_day;
    let hover_heat = room.parts.usage.dashboard.hover_heat;
    let show_all_models = room.parts.usage.dashboard.show_all_models;
    let lists = room.parts.clients.lists().clone();
    let cc_missing = room.parts.usage.cc_missing;
    let cc_error = room.parts.usage.cc_error.clone();

    let summary = report.summarize(range.days(), selected_agent.as_deref(), Local::now().date_naive());

    let accent = selected_agent
        .as_deref()
        .map(|a| agent_color(a, &l))
        .unwrap_or_else(|| agent_color("claude", &l));

    let agent_order: Vec<String> = summary.agents.iter().map(|a| a.agent.clone()).collect();

    // Hero KPI cards
    let kpi_tokens = kpi_card(
        "kpi-tokens",
        t!("Tokens totales"),
        format_tokens(summary.total_tokens),
        format!("{} · {}/día", format_pages(summary.total_tokens), format_tokens(summary.avg_daily_tokens)),
        delta_badge(summary.total_tokens as f64, summary.prev_tokens.map(|v| v as f64), &l),
        agent_color("claude", &l),
        None,
        &l,
    );

    let kpi_cost = kpi_card(
        "kpi-cost",
        t!("Equivalente API"),
        format_usd(summary.total_cost),
        format!("{}/día · {} / 1M tok", format_usd(summary.avg_daily_cost), format_usd(summary.cost_per_million)),
        delta_badge(summary.total_cost, summary.prev_cost, &l),
        agent_color("codex", &l),
        None,
        &l,
    );

    let kpi_cache = kpi_card(
        "kpi-cache",
        t!("Caché aprovechada"),
        format_pct(summary.cache_hit_rate),
        tf!(
            "{read} leídos · {fresh} nuevos",
            read = format_tokens(summary.cache_read),
            fresh = format_tokens(summary.input)
        ),
        None,
        token_colors(&l)[0],
        Some(dither_bar(summary.cache_hit_rate / 100.0, token_colors(&l)[0], 2, 2.5, false, &l)),
        &l,
    );

    let kpi_fourth = if let Some(ref b) = summary.active_block {
        let rate_str = if b.cost_per_hour > 0.0 || b.tokens_per_min > 0.0 {
            format!("{}/h · {}/min", format_usd(b.cost_per_hour), format_tokens(b.tokens_per_min.round() as u64))
        } else {
            tf!("{} eventos en el bloque", b.entries)
        };
        kpi_card(
            "kpi-block",
            t!("Bloque activo (5h)"),
            if cost_mode { format_usd(b.cost) } else { format_tokens(b.total_tokens) },
            rate_str,
            Some(
                div()
                    .px(px(6.0))
                    .py(px(1.5))
                    .rounded(crate::look::corner::SMALL)
                    .bg(rgb(0x28c78d).opacity(0.16))
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(0x28c78d))
                    .child(t!("En vivo")),
            ),
            agent_color("antigravity", &l),
            None,
            &l,
        )
    } else if let Some((ref date, tok, cost)) = summary.peak_day {
        kpi_card(
            "kpi-peak",
            t!("Día pico"),
            if cost_mode { format_usd(cost) } else { format_tokens(tok) },
            format!("{} · {}", date, if cost_mode { format_tokens(tok) } else { format_usd(cost) }),
            None,
            agent_color("grok", &l),
            None,
            &l,
        )
    } else {
        kpi_card(
            "kpi-days",
            t!("Días activos"),
            summary.active_days.to_string(),
            tf!("de {n} días en el rango", n = summary.days),
            None,
            agent_color("antigravity", &l),
            None,
            &l,
        )
    };

    // Timeline hover callback and inline readout
    let me_chart = cx.entity().downgrade();
    let on_hover_day: Rc<dyn Fn(Option<usize>, &mut App)> = Rc::new(move |idx, cx| {
        let _ = me_chart.update(cx, |room, cx| {
            if room.parts.usage.dashboard.hover_day != idx {
                room.parts.usage.dashboard.hover_day = idx;
                cx.notify();
            }
        });
    });

    let timeline_readout = if let Some(day) = hover_day.and_then(|i| summary.timeline.get(i)) {
        let top_split = day
            .by_agent
            .iter()
            .take(3)
            .map(|(a, tok, cost)| {
                format!(
                    "{}: {}",
                    agent_brand(a),
                    if cost_mode { format_usd(*cost) } else { format_tokens(*tok) }
                )
            })
            .collect::<Vec<_>>()
            .join(" · ");
        if top_split.is_empty() {
            format!("{} · {}", day.date, t!("sin actividad"))
        } else {
            format!(
                "{} · {} ({}) — {}",
                day.date,
                format_tokens(day.total_tokens),
                format_usd(day.total_cost),
                top_split
            )
        }
    } else {
        tf!(
            "Total del rango: {tok} · {usd}",
            tok = format_tokens(summary.total_tokens),
            usd = format_usd(summary.total_cost)
        )
    };

    let chart_card = card(&l)
        .w_full()
        .p(px(15.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(if cost_mode { t!("Coste equivalente por día") } else { t!("Tokens por día") }),
                        )
                        .child(tnum(div()).text_size(px(11.0)).text_color(l.soft).child(timeline_readout)),
                )
                .child(
                    div().flex().flex_wrap().items_center().gap(px(10.0)).children(
                        agent_order.iter().take(6).map(|a| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_size(px(10.5))
                                .text_color(l.soft)
                                .child(div().size(px(7.0)).rounded(px(2.0)).bg(agent_color(a, &l)))
                                .child(agent_brand(a))
                        }),
                    ),
                ),
        )
        .child(dither_timeline_chart(
            summary.timeline.clone(),
            agent_order,
            cost_mode,
            hover_day,
            l,
            on_hover_day,
        ));

    // Optional install / error banner when ccusage is missing or returned an error
    let banner = if cc_missing && !using_cc {
        Some(
            card(&l)
                .w_full()
                .px(px(14.0))
                .py(px(11.0))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(9.0))
                        .child(glyph("sparkles", 15.0, l.soft))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(1.0))
                                .child(div().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).child(t!("Instala ccusage para ver todos tus agentes y costes en USD")))
                                .child(div().text_size(px(11.0)).text_color(l.soft).child(t!("Mientras tanto, Bruh muestra su propio registro local."))),
                        ),
                )
                .child(
                    Button::new("usage-copy-brew", t!("Copiar brew install ccusage"))
                        .icon("copy")
                        .frame(Frame::TOOL)
                        .tone(bruh_ui::components::Tone::Outline)
                        .reached(cx)
                        .on_click(|_, _, cx| crate::shortcuts::copy("brew install ccusage", cx)),
                ),
        )
    } else {
        cc_error.map(|err| {
            card(&l)
                .w_full()
                .px(px(14.0))
                .py(px(9.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(11.5))
                .text_color(l.soft)
                .child(glyph("triangle-alert", 14.0, rgb(0xff9f0a).into()))
                .child(div().flex_1().truncate().child(err))
        })
    };

    let head = header(room, roomy, using_cc, &l, cx);
    let providers_pills = (!summary.agents.is_empty()).then(|| provider_filter_bar(&summary.agents, selected_agent.as_deref(), cost_mode, &l, cx));
    let quotas = live_quotas_section(room, wide, &l, cx);
    let prov_card = providers_card(&summary.agents, selected_agent.as_deref(), cost_mode, &l, cx);
    let mod_card = models_card(&summary.models, &lists, cost_mode, show_all_models, &l, cx);

    let kpi_row = if wide {
        div().w_full().flex().flex_wrap().gap(px(10.0)).child(kpi_tokens).child(kpi_cost).child(kpi_cache).child(kpi_fourth)
    } else {
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(div().flex().flex_wrap().gap(px(10.0)).child(kpi_tokens).child(kpi_cost))
            .child(div().flex().flex_wrap().gap(px(10.0)).child(kpi_cache).child(kpi_fourth))
    };

    let mid_row = div()
        .w_full()
        .flex()
        .when(!wide, |d| d.flex_col())
        .gap(px(10.0))
        .child(token_translation_card(&summary, &l))
        .child(heatmap_card(&summary, hover_heat, accent, &l, cx));

    let bottom_row = div()
        .w_full()
        .flex()
        .when(!wide, |d| d.flex_col())
        .gap(px(10.0))
        .child(prov_card)
        .child(mod_card);

    let content = div()
        .w_full()
        .max_w(px(MAX_WIDTH))
        .mx_auto()
        .px(px(18.0))
        .py(px(16.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .children(banner)
        .children(providers_pills)
        .child(kpi_row)
        .child(chart_card)
        .child(mid_row)
        .child(quotas)
        .child(bottom_row);

    let body = bruh_ui::components::faded(
        "usage-dashboard-scroll",
        div().id("usage-dashboard-body").w_full().child(content),
        window,
        cx,
    );

    let focus = room
        .parts
        .usage
        .dashboard
        .focus
        .get_or_insert_with(|| cx.focus_handle())
        .clone();

    div()
        .id("usage-page")
        .track_focus(&focus)
        .size_full()
        .relative()
        .flex()
        .flex_col()
        .text_color(l.ink)
        .on_key_down(cx.listener(|room, e: &KeyDownEvent, _, cx| {
            if e.keystroke.modifiers.modified() {
                return;
            }
            match e.keystroke.key.as_str() {
                "1" => set_range(room, Range::Day, cx),
                "2" => set_range(room, Range::Week, cx),
                "3" => set_range(room, Range::Month, cx),
                "4" => set_range(room, Range::Quarter, cx),
                "t" => set_metric(room, Metric::Tokens, cx),
                "c" => set_metric(room, Metric::Cost, cx),
                "r" => {
                    let days = room.parts.usage.dashboard.range.fetch_days();
                    super::refresh_cc(room, days, true, true, cx);
                    super::refresh_smart(room, 0.0, 0.0, true, cx);
                }
                _ => return,
            }
            cx.stop_propagation();
        }))
        .child(
            canvas(
                move |b, window, _| {
                    let w = f32::from(b.size.width);
                    if (kept.get() - w).abs() > 0.5 {
                        kept.set(w);
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .child(head)
        .child(body)
        .into_any_element()
}
