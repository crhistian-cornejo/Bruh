//! What opens from the bar (`UsagePanel`): only what is left and what has been used, and the credit of Claude Duet.
use crate::speech::tip::Named as _;
use super::{back, of};
use crate::{look::{Look, Progress, glyph, plain_input}, room::Room, scenery::dither::bayer};
use bruh_core::{catalog, model};
use bruh_system::{ccusage, perplexity::{Account, Standing, grouped}, usage::{self, Client, DuetCredit, Quota, Spent, Tone}};
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};

pub const WIDTH: f32 = 286.0;
/// How many models are listed at most.
const ROWS: usize = 5;

pub struct Panel { room: Entity<Room>, week: bool,
    /// Whose models are the only ones listed, picked by its logo.
    only: Option<Client>, field: Option<Entity<InputState>>, wrong: bool, was_active: bool,
    /// How tall the popover under it was last asked to be.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    hung: f32, hanging: bool, bars: std::collections::HashMap<String, crate::feel::Moving>, focus: FocusHandle,
    #[cfg(target_os = "macos")]
    _outside: Option<super::bar::Outside>,
    _watch: Vec<Subscription> }

/// How tall it comes out: every line has its own height.
pub fn height(room: &Room) -> f32 {
    let data = &room.parts.usage.data;
    let limits: f32 = Client::REPORTING.iter().map(|c| {
        let lines = data.plans.get(c).map_or(14.0, |p| p.quotas.len() as f32 * 19.0 - 4.0);
        // The section, the gap after it, the line and its gap.
        16.0 + 4.0 + lines + 9.0 + 1.0 + 9.0
    }).sum();
    let duet = if DuetCredit::shown(bruh_system::words::now(), &room.body.prefs) { 35.0 + 9.0 + 1.0 + 9.0 } else { 0.0 };
    let perplexity = if room.body.perplexity.connected() { 16.0 + 4.0 + perplexity_lines(&room.body.perplexity.standing()) as f32 * 19.0 - 4.0 + 9.0 + 1.0 + 9.0 } else { 0.0 };
    let models = models_height(room);
    let footer = 9.0 + 1.0 + 9.0 + 18.0;
    24.0 + limits + duet + perplexity + models + footer
}
/// What its plan includes and the credits, or one line that says why there is neither.
fn perplexity_lines(standing: &Standing) -> usize { (standing.included.is_some() as usize + standing.credits.is_some() as usize + standing.gift.is_some() as usize).max(1) }
/// The models keep the height of the longest list, whatever is picked: the footer never moves under the pointer.
fn models_height(room: &Room) -> f32 {
    let data = &room.parts.usage.data;
    let rows = data.bar_rows(1, ROWS).len().max(data.bar_rows(7, ROWS).len());
    18.0 + 3.0 + if rows == 0 { 14.0 } else { rows as f32 * 16.0 - 3.0 }
}
/// The models of one client, or of all, as many as fit.
fn listed(all: Vec<(String, Spent, bool)>, only: Option<Client>, fit: usize) -> Vec<(String, Spent, bool)> {
    all.into_iter().filter(|r| only.is_none_or(|c| r.1.client == c)).take(fit).collect()
}
fn colour(used: f64) -> Hsla { rgb(match usage::tone(used) { Tone::Red => 0xff453a, Tone::Orange => 0xff9f0a, Tone::Green => 0x32d74b }).into() }
/// The colour of its logo, for small charts.
fn hue(client: Client, l: &Look) -> Hsla {
    let base: Hsla = match client {
        Client::Claude => rgb(0xd97857).into(),
        Client::Codex => rgb(0x7a80fa).into(),
        Client::Antigravity => rgb(0x4294f5).into(),
        Client::Grok => rgb(0xf59e0b).into(),
        Client::Opencode => rgb(0x10b981).into(),
        Client::Cursor => rgb(0x06b6d4).into(),
        Client::Devin => rgb(0xec4899).into(),
    };
    base.opacity(if l.paper.l < 0.5 { 1.0 } else { 0.95 })
}
/// Here each one goes by the program whose limits these are, not by the brand its models have in the rest of Bruh.
pub(super) fn label(client: Client) -> &'static str {
    if client == of(model::Client::Codex) { "Codex" } else if client == of(model::Client::Antigravity) { "Antigravity" } else { client.brand() }
}
fn logo(client: Client, size: f32) -> Div { crate::speech::brand::logo(Some(back(client)), size) }
fn title(words: &str) -> Div { div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(words.to_owned()) }
/// A name, a strip and two figures: one limit, or the credit.
fn gauge(name: &str, used: f64, figure: String, rest: String, l: &Look) -> Div {
    let fill = colour(used);
    div().h(px(15.0)).flex().items_center().gap(px(8.0)).text_size(px(11.0))
        .child(div().w(px(88.0)).flex_none().truncate().child(name.to_owned()))
        .child(div().flex_1().child(Progress::new((used / 100.0) as f32).ink(fill).track(l.ink.opacity(0.10)).least(5.0).h(px(5.0))))
        .child(div().w(px(74.0)).flex_none().flex().justify_end().whitespace_nowrap().child(div().font_weight(FontWeight::SEMIBOLD).child(figure)).child(div().text_color(l.soft).child(rest)))
}
/// An amount as a strip of dots that thins out towards its end.
fn dither(value: f64, colour: Hsla, l: &Look) -> impl IntoElement {
    const CELL: f32 = 2.5;
    let (dim, ground) = (l.ink.opacity(0.13), l.paper.opacity(0.6));
    div().flex_1().h(px(CELL * 3.0 + 3.0)).px(px(3.0)).py(px(1.5)).rounded(px(3.0)).bg(ground).child(canvas(|_, _, _| {}, move |b, _, window, _| {
        let columns = ((f32::from(b.size.width) / CELL) as usize).max(1);
        // Any amount shows.
        let full = if value <= 0.0 { 0 } else { ((value * columns as f64).round() as usize).clamp(2.min(columns), columns) };
        for row in 0..3 {
            for column in 0..columns {
                let light = if column < full { 1.1 - 0.55 * (column as f32 / full as f32).powi(2) } else { 0.0 };
                let at = point(b.origin.x + px(column as f32 * CELL + 0.35), b.origin.y + px(row as f32 * CELL + 0.35));
                window.paint_quad(fill(Bounds::new(at, size(px(CELL - 0.7), px(CELL - 0.7))), if light > bayer(column, row) { colour } else { dim }));
            }
        }
    }).size_full())
}

impl Panel {
    pub fn new(room: Entity<Room>, window: &mut Window, cx: &mut Context<Self>) -> Panel {
        let watch = vec![cx.observe(&room, |_, _, cx| cx.notify()), cx.observe_window_activation(window, |panel, window, cx| {
            // A click anywhere else closes it.
            // While the popover opens under it the keyboard comes and goes.
            if panel.hanging { return; }
            #[cfg(target_os = "macos")]
            if !window.is_window_active() { if let Some(n) = crate::float::native(window).filter(|n| crate::stage::under::keyed(*n)) { cx.spawn(async move |_, _| crate::stage::key(n)).detach(); return; } }
            if window.is_window_active() { panel.was_active = true; } else if panel.was_active && panel.field.is_none() {
                // The icon closes it when the button is let go.
                #[cfg(target_os = "macos")]
                if super::bar::over_icon() { return; }
                panel.leave(window, cx);
            }
        })];
        #[cfg(target_os = "macos")]
        let watch = { let mut watch = watch; if let Some(n) = crate::float::native(window) { watch.push(cx.on_release(move |_, cx| cx.spawn(async move |_| crate::stage::under::close(n)).detach())); } watch };
        // The keyboard may never have been here, so the clicks are what closes it.
        #[cfg(target_os = "macos")]
        let outside = crate::float::native(window).map(|n| {
            let (tell, mut told) = futures::channel::mpsc::unbounded();
            let me = cx.weak_entity();
            window.spawn(cx, async move |cx| while futures::StreamExt::next(&mut told).await.is_some() {
                if cx.update(|window, cx| me.update(cx, |panel, cx| panel.leave(window, cx))).is_err() { return; }
            }).detach();
            super::bar::outside(move |x, y| crate::stage::under::holds(n, x, y), tell)
        });
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Panel {
            #[cfg(target_os = "macos")]
            _outside: outside,
            room, week: false, only: None, field: None, wrong: false, was_active: false, hung: 0.0, hanging: false, bars: Default::default(), focus, _watch: watch }
    }
    /// Closes it and says so, unless it is the one inside the window for the photos.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.window_handle().downcast::<Panel>().is_none() { return; }
        window.remove_window();
        self.room.update(cx, |room, _| (room.parts.usage.panel, room.parts.usage.closed) = (None, Some(std::time::Instant::now())));
    }
    #[cfg(not(target_os = "macos"))]
    fn hang(&mut self, _: f32, _: &mut Window, _: &mut Context<Self>) -> bool { false }
    #[cfg(target_os = "macos")]
    fn hang(&mut self, tall: f32, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((n, view)) = crate::float::native(window).zip(super::bar::button()) else { return false };
        if self.hung == tall { return true; }
        (self.hung, self.hanging) = (tall, true);
        let (view, still) = (view as usize, cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            let r = crate::stage::under::hang(n, view as *mut _, (WIDTH, tall), !still);
            crate::stage::put(n, r);
            // What the system says of the keyboard comes a moment after.
            cx.background_executor().timer(std::time::Duration::from_millis(60)).await;
            let _ = this.update(cx, |panel, _| panel.hanging = false);
        }).detach();
        true
    }
    fn write(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Lo usado, por ejemplo 81,52")));
        cx.subscribe(&field, |panel, _, e: &InputEvent, cx| if matches!(e, InputEvent::PressEnter { .. }) { panel.save(cx) }).detach();
        field.update(cx, |f, cx| f.focus(window, cx));
        (self.field, self.wrong) = (Some(field), false);
        cx.notify();
    }
    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(field) = &self.field else { return };
        let text = field.read(cx).value().to_string();
        if text.trim().is_empty() { self.field = None; return cx.notify(); }
        let room = self.room.read(cx);
        self.wrong = DuetCredit::note(&text, room.parts.usage.data.week(), &room.body.prefs).is_none();
        if !self.wrong { self.field = None; self.room.update(cx, |room, _| room.parts.usage.credit = super::Credit::Idle); }
        cx.notify();
    }
    /// A logo that leaves only its models in the list, and brings back the rest when pressed again.
    fn sieve(&self, id: SharedString, client: Client, face: impl IntoElement, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.only == Some(client);
        let words = if on { t!("Ver todos los modelos").to_owned() } else { tf!("Ver solo los modelos de {}", label(client)) };
        div().id(id).flex_none().cursor_pointer().active(|s| s.opacity(0.6)).child(face)
            .role(Role::Button).aria_label(SharedString::from(words.clone())).aria_selected(on).says(words, "")
            .on_click(cx.listener(move |panel, _, _, cx| { panel.only = if panel.only == Some(client) { None } else { Some(client) }; cx.notify(); }))
    }
    fn limits(&self, client: Client, l: &Look, cx: &mut Context<Self>) -> Div {
        let sieve = self.sieve(format!("{} logo", label(client)).into(), client, logo(client, 14.0), cx);
        let room = self.room.read(cx);
        let (data, state) = (&room.parts.usage.data, &room.parts.usage);
        let plan = data.plans.get(&client);
        let next = plan.and_then(|p| p.tightest()).and_then(|q| usage::renewal(q.resets));
        // While it is being read, or with nothing to ask, a press would do nothing: it does not look as if it did.
        let can = room.parts.clients.installed(back(client)) && !state.reading.contains(&client);
        let again = |d: Stateful<Div>| d.when(can, |d| { let room = self.room.clone(); d.cursor_pointer().active(|s| s.opacity(0.6)).on_click(move |_, _, cx| room.update(cx, |room, cx| super::reread(room, client, cx))) });
        let name = div().id(SharedString::from(format!("{} head", label(client)))).flex_1().min_w_0().h_full().flex().items_center().gap(px(6.0)).child(title(label(client)))
            .child(div().text_size(px(10.5)).text_color(l.soft).child(plan.map(|p| p.name.clone()).unwrap_or_default())).child(div().flex_1().min_w(px(4.0)))
            .map(|d| if state.reading.contains(&client) { d.child(bruh_ui::components::Spinner::new(l.soft).sized(10.0, 1.4)) }
                else { d.children(next.map(|r| div().text_size(px(10.5)).text_color(l.soft).truncate().child(tf!("se renueva {r}", r = r)))) });
        let name = again(name).when(can, |d| { let words = tf!("Actualizar los límites de {}", label(client)); d.role(Role::Button).aria_label(SharedString::from(words.clone())).says(words, "") });
        let head = div().h(px(16.0)).flex().items_center().gap(px(6.0)).child(sieve).child(name);
        let body = div().flex().flex_col().gap(px(4.0));
        let body = match plan {
            Some(plan) => body.children(plan.quotas.iter().enumerate().map(|(i, quota): (usize, &Quota)| {
                let used = if quota.current() { quota.used } else { 0.0 };
                let words = usage::renewal(quota.resets).map_or_else(|| usage::quota_title(&quota.name), |r| tf!("Se renueva {r}", r = r));
                let words = if can { tf!("{} · Actualizar", words) } else { words };
                again(gauge(&usage::quota_title(&quota.name), used, format!("{} %", used.round()), t!(" usado").into(), l).id(SharedString::from(format!("{} {i}", label(client))))).says(words, "")
            })),
            None => body.child(div().text_size(px(11.0)).line_height(px(14.0)).text_color(l.soft).child(data.problems.get(&client).cloned().unwrap_or_else(|| if room.parts.clients.installed(back(client)) { t!("Leyendo su límite…").into() } else { t!("Sin instalar").into() }))),
        };
        div().flex().flex_col().gap(px(4.0)).child(head).child(body)
    }
    fn duet(&mut self, room_week: Option<f64>, credit: Option<DuetCredit>, state: super::Credit, l: &Look, cx: &mut Context<Self>) -> Div {
        let now = bruh_system::words::now();
        let credit = credit.filter(|c| c.current(now));
        let renewal = usage::renewal(credit.as_ref().and_then(|c| c.resets).or(room_week));
        let head = div().h(px(16.0)).flex().items_center().gap(px(6.0)).child(logo(Client::Claude, 14.0)).child(title("Claude Duet")).child(div().flex_1().min_w(px(4.0)))
            .map(|d| if state == super::Credit::Reading { d.child(bruh_ui::components::Spinner::new(l.soft).sized(10.0, 1.4)) }
                else { d.children(renewal.map(|r| div().text_size(px(10.5)).text_color(l.soft).truncate().child(tf!("se renueva {r}", r = r)))) });
        let read = |room: &Entity<Room>| { let room = room.clone(); move |_: &ClickEvent, _: &mut Window, cx: &mut App| room.update(cx, super::read_credit) };
        let button = |id: &'static str, words: &'static str, strong: bool| div().id(id).cursor_pointer().active(|s| s.opacity(0.6)).when(strong, |d| d.font_weight(FontWeight::SEMIBOLD)).child(words);
        let line = div().h(px(15.0)).flex().items_center().gap(px(8.0)).text_size(px(11.0));
        let body = if let Some(field) = self.field.clone() {
            line.child(div().flex_1().min_w_0().child(plain_input(&field)))
                .when(self.wrong, |d| d.child(div().text_color(rgb(0xff9f0a)).child(t!("No lo entiendo"))))
                .child(button("duet-page", t!("Ver en claude.ai"), false).text_color(l.soft).on_click(|_, _, cx| cx.open_url(DuetCredit::PAGE)))
                .child(button("duet-save", t!("Guardar"), true).on_click(cx.listener(|panel, _, _, cx| panel.save(cx))))
                .into_any_element()
        } else if state == super::Credit::Lost {
            line.child(div().flex_1().min_w_0().truncate().text_color(l.soft).child(t!("No lo encontré")))
                .child(button("duet-write", t!("Anotar"), false).text_color(l.soft).on_click(cx.listener(|panel, _, window, cx| panel.write(window, cx))))
                .child(button("duet-read", t!("Reintentar"), true).on_click(read(&self.room))).into_any_element()
        } else if let Some(credit) = credit {
            let words = tf!("Leído {}. Haz clic para leerlo de tu página de claude.ai", written(credit.read));
            gauge(t!("Crédito"), credit.percent(), DuetCredit::money(credit.used), tf!(" de {}", DuetCredit::money(credit.total)), l)
                .id("duet-credit").cursor_pointer().active(|s| s.opacity(0.6)).says(words, "").on_click(read(&self.room)).into_any_element()
        } else {
            line.child(div().flex_1().text_color(l.soft).child(if state == super::Credit::Reading { t!("Leyendo claude.ai…") } else { t!("Sin leer esta semana") }))
                .when(state != super::Credit::Reading, |d| d
                    .child(button("duet-write", t!("Anotar"), false).text_color(l.soft).on_click(cx.listener(|panel, _, window, cx| panel.write(window, cx))))
                    .child(button("duet-read", t!("Leer"), true).on_click(read(&self.room)))).into_any_element()
        };
        div().flex().flex_col().gap(px(4.0)).child(head).child(body)
    }
    fn models(&mut self, entity: &Entity<Room>, l: &Look, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let days = if self.week { 7 } else { 1 };
        let (rows, lists, has_cc, period_cost) = {
            let room = entity.read(cx);
            let data = &room.parts.usage.data;
            let has_cc = data.cc.has_data();
            let cost = has_cc.then(|| data.cc.period_totals(days).1).filter(|&c| c > 0.0);
            (data.bar_rows(days, usize::MAX), room.parts.clients.lists().clone(), has_cc, cost)
        };
        // Each family once, the most used first. All of them stay in sight while one is picked, to go to another.
        let mut families: Vec<Client> = vec![];
        for row in rows.iter().take(ROWS) { if !families.contains(&row.1.client) { families.push(row.1.client); } }
        let tall = models_height(entity.read(cx));
        let rows = listed(rows, self.only, ROWS.min(((tall - 18.0) / 16.0).round() as usize));
        let fill = usage::fill(&rows.iter().map(|r| r.1).collect::<Vec<_>>(), days);
        // Each strip goes to its new length; a model that was not there comes with its own.
        self.bars.retain(|name, _| rows.iter().any(|r| r.0 == *name));
        let mut fill = fill;
        for (row, value) in rows.iter().zip(&mut fill) {
            let fresh = !self.bars.contains_key(&row.0);
            let bar = self.bars.entry(row.0.clone()).or_default();
            if fresh || cx.reduce_motion() { bar.jump(*value as f32) } else if bar.goal() != *value as f32 { bar.to(*value as f32, crate::feel::smooth(0.2)) }
            if bar.moving() { window.request_animation_frame(); *value = bar.value() as f64; }
        }
        // Laid out from the right so that the first one stays on top of the next.
        let stack = div().flex().flex_row_reverse().children(families.into_iter().enumerate().rev().map(|(i, client)| {
            let face = div().size(px(17.0)).rounded_full().bg(l.paper).border(px(0.5)).border_color(l.ink.opacity(0.16)).flex().items_center().justify_center().child(logo(client, 11.0));
            // Only here do the others fade: over its limits, a faded logo would say that they do not count.
            self.sieve(label(client).into(), client, face, cx).when(self.only.is_some_and(|c| c != client), |d| d.opacity(0.35)).when(i > 0, |d| d.ml(px(-5.0)))
        }));
        let head = div().h(px(18.0)).flex().items_center().gap(px(6.0))
            .child(title(if has_cc { t!("Uso") } else { t!("Con Bruh") }))
            .children(period_cost.map(|c| div().text_size(px(10.5)).text_color(l.soft).child(ccusage::format_usd(c))))
            .child(stack).child(div().flex_1())
            .children([(false, t!("Hoy")), (true, t!("7 días"))].map(|(week, words)| {
                let on = self.week == week;
                div().id(words).cursor_pointer().active(|s| s.opacity(0.6)).text_size(px(10.5)).when(on, |d| d.font_weight(FontWeight::SEMIBOLD)).when(!on, |d| d.text_color(l.soft)).child(words)
                    .on_click(cx.listener(move |panel, _, _, cx| { panel.week = week; cx.notify(); }))
            }));
        let empty = rows.is_empty();
        div().h(px(tall)).flex().flex_col().gap(px(3.0)).child(head).when(empty, |d| d.child(div().text_size(px(11.0)).line_height(px(14.0)).text_color(l.soft).child(t!("Nada todavía"))))
            .children(rows.into_iter().zip(fill).enumerate().map(|(i, ((model, spent, live), fill))| {
                let client = back(spent.client);
                let amount = if spent.tokens() == 0 { if live { t!("en uso").to_owned() } else { tf!("{} resp.", spent.turns) } } else { ccusage::format_tokens(spent.tokens().max(0) as u64) };
                let name = catalog::short(&model, client, &lists);
                let words = format!("{}{}", if live { t!("En uso ahora. ") } else { "" }, detail(&model, &spent, &lists));
                div().id(("model", i)).h(px(13.0)).flex().items_center().gap(px(8.0)).text_size(px(10.5)).text_color(l.soft)
                    .child(div().w(px(88.0)).flex_none().flex().items_center().gap(px(4.0)).child(div().min_w_0().truncate().when(live, |d| d.text_color(l.ink)).child(name)).when(live, |d| d.child(div().size(px(5.0)).flex_none().rounded_full().bg(rgb(0x32d74b)))))
                    .child(dither(fill, hue(spent.client, l), l))
                    .child(div().w(px(48.0)).flex_none().flex().justify_end().whitespace_nowrap().child(amount))
                    .says(words, "")
            }))
    }
}
/// The user's own Perplexity, while it is signed in. It keeps no tokens nor windows like the other clients.
pub(super) fn perplexity(account: &Account, l: &Look) -> Option<Div> {
    let account = account.clone();
    if !account.connected() { return None; }
    let (standing, reading) = (account.standing(), account.reading());
    let next = usage::renewal(standing.included.and_then(|i| i.1).or(standing.credits.and_then(|c| c.1)));
    let head = div().id("perplexity head").h(px(16.0)).flex().items_center().gap(px(6.0)).child(crate::links::logo("Perplexity", 14.0, l)).child(title("Perplexity")).child(div().flex_1().min_w(px(4.0)))
        .map(|d| if reading { d.child(bruh_ui::components::Spinner::new(l.soft).sized(10.0, 1.4)) }
            else { d.children(next.map(|r| div().text_size(px(10.5)).text_color(l.soft).truncate().child(tf!("se renueva {r}", r = r)))) })
        .when(!reading, |d| { let words = tf!("Actualizar los límites de {}", "Perplexity"); let account = account.clone(); d.cursor_pointer().active(|s| s.opacity(0.6)).role(Role::Button).aria_label(SharedString::from(words.clone())).says(words, "").on_click(move |_, _, _| account.refresh(0.0)) });
    let line = || div().h(px(15.0)).flex().items_center().gap(px(8.0)).text_size(px(11.0));
    let mut body = div().flex().flex_col().gap(px(4.0));
    if let Some((used, resets)) = standing.included {
        // A limit that has renewed since it was read says nothing.
        let used = if resets.is_none_or(|r| r > bruh_system::words::now()) { used } else { 0.0 };
        body = body.child(gauge(t!("Uso incluido"), used, format!("{} %", used.round()), t!(" usado").into(), l));
    }
    if let Some((left, _)) = standing.credits {
        body = body.child(line().child(div().flex_1().min_w_0().truncate().child(t!("Créditos"))).child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(grouped(left))));
    }
    if let Some((left, _)) = standing.gift {
        body = body.child(line().child(div().flex_1().min_w_0().truncate().child(t!("Créditos para programas"))).child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(grouped(left))));
    }
    if standing.included.is_none() && standing.credits.is_none() && standing.gift.is_none() {
        let words = if reading { t!("Leyendo su límite…").to_owned() } else { Some(account.problem()).filter(|p| !p.is_empty()).unwrap_or_else(|| t!("Sin datos de uso").into()) };
        body = body.child(line().text_color(l.soft).child(div().min_w_0().truncate().child(words)));
    }
    Some(div().flex().flex_col().gap(px(4.0)).child(head).child(body))
}
fn detail(model: &str, spent: &Spent, lists: &catalog::Lists) -> String {
    let answers = if spent.turns == 1 { t!("1 respuesta").to_owned() } else { tf!("{} respuestas", spent.turns) };
    let tokens = if spent.tokens() == 0 { t!("sin cuenta de tokens").to_owned() } else { tf!("{} tokens nuevos, {} en caché y {} escritos", ccusage::format_tokens(spent.input.max(0) as u64), ccusage::format_tokens(spent.cached.max(0) as u64), ccusage::format_tokens(spent.output.max(0) as u64)) };
    let name = if spent.client == of(model::Client::Antigravity) { catalog::display(model, model::Client::Antigravity, lists) } else { usage::title(model) };
    let cost = if spent.cost > 0.0 { format!(" · {}", ccusage::format_usd(spent.cost)) } else { String::new() };
    format!("{name}: {answers} · {tokens}{cost}")
}
/// «lunes 9:30», of when the credit was written down.
fn written(at: f64) -> String {
    use chrono::{DateTime, Datelike, Local, Timelike};
    let at = DateTime::from_timestamp(at as i64, 0).unwrap_or_default().with_timezone(&Local);
    let day = bruh_lang::weekday(at.weekday().num_days_from_monday() as usize);
    format!("{day}, {}:{:02}", at.hour(), at.minute())
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = Look::of(cx);
        let entity = self.room.clone();
        let limits: Vec<(Client, Div)> = Client::REPORTING.iter().map(|c| (*c, self.limits(*c, &l, cx))).collect();
        let (credit, state, week, shown, alerts, reading, tall) = {
            let room = entity.read(cx);
            (DuetCredit::load(&room.body.prefs), room.parts.usage.credit, room.parts.usage.data.week(), DuetCredit::shown(bruh_system::words::now(), &room.body.prefs), room.body.prefs.on(super::ALERTS_PREF, true), !room.parts.usage.reading.is_empty(), height(room))
        };
        let line = || div().h(px(1.0)).flex_none().bg(l.ink.opacity(0.10));
        let mut all: Vec<AnyElement> = vec![];
        for (client, section) in limits {
            all.push(section.into_any_element());
            all.push(line().into_any_element());
            if client == Client::Claude && shown {
                all.push(self.duet(week, credit.clone(), state, &l, cx).into_any_element());
                all.push(line().into_any_element());
            }
        }
        let account = entity.read(cx).body.perplexity.clone();
        if let Some(section) = perplexity(&account, &l) {
            all.push(section.into_any_element());
            all.push(line().into_any_element());
        }
        all.push(self.models(&entity, &l, window, cx).into_any_element());
        all.push(line().into_any_element());
        let room_toggle = entity.clone();
        let room_refresh = entity.clone();
        let bell_tint = if alerts { l.ink } else { l.soft };
        let alert_btn = div().id("usage-alerts").h(px(18.0)).flex().items_center().gap(px(5.0)).cursor_pointer().active(|s| s.opacity(0.6))
            .text_size(px(10.5)).text_color(bell_tint).when(alerts, |d| d.font_weight(FontWeight::MEDIUM))
            .child(glyph("bell-dot", 12.0, bell_tint))
            .child(if alerts { t!("Avisos activos") } else { t!("Avisos apagados") })
            .says(t!("Avisar cuando se renueve una cuota o haya reserva disponible").to_owned(), "")
            .on_click(move |_, _, cx| {
                let _ = room_toggle.update(cx, |room, cx| {
                    let on = room.body.prefs.on(super::ALERTS_PREF, true);
                    room.body.prefs.set(super::ALERTS_PREF, !on);
                    super::draw(room, cx);
                    cx.notify();
                });
            });
        let dashboard_btn = div().id("usage-dashboard").h(px(18.0)).flex().items_center().gap(px(4.0)).cursor_pointer().active(|s| s.opacity(0.6))
            .text_size(px(10.5)).font_weight(FontWeight::MEDIUM).text_color(l.ink)
            .child(glyph("gauge", 11.5, l.ink))
            .child(t!("Panel"))
            .says(t!("Abrir el panel general de uso y tokens").to_owned(), "")
            .on_click(cx.listener(|panel, _, window, cx| {
                panel.leave(window, cx);
                super::open_dashboard_from_panel(cx);
            }));
        let refresh_btn = div().id("usage-refresh").h(px(18.0)).flex().items_center().gap(px(4.0)).cursor_pointer().active(|s| s.opacity(0.6))
            .text_size(px(10.5)).text_color(l.soft).when(reading, |d| d.opacity(0.45))
            .child(glyph("rotate-cw", 11.0, l.soft))
            .child(t!("Actualizar"))
            .says(t!("Volver a leer los límites ahora").to_owned(), "")
            .on_click(move |_, _, cx| {
                let _ = room_refresh.update(cx, |room, cx| {
                    super::refresh_smart(room, 0.0, 0.0, true, cx);
                    super::refresh_cc(room, 7, false, true, cx);
                    room.body.perplexity.refresh(0.0);
                });
            });
        all.push(div().h(px(18.0)).flex().items_center().justify_between().child(alert_btn).child(dashboard_btn).child(refresh_btn).into_any_element());
        let alone = window.window_handle().downcast::<Panel>().is_some();
        // On the Mac it hangs from his face in a popover of the system, that brings the glass, the arrow and the edge.
        let hangs = alone && self.hang(tall, window, cx);
        if alone && !hangs && f32::from(window.viewport_size().height) != tall { window.resize(size(px(WIDTH), px(tall))); }
        div().key_context("UsagePanel").track_focus(&self.focus).w(px(WIDTH)).p(px(12.0)).flex().flex_col().gap(px(9.0)).when(!hangs, |d| d.rounded(px(10.0)).bg(l.paper.opacity(0.92)).border_1().border_color(l.ink.opacity(0.12))).text_color(l.ink)
            .on_key_down(cx.listener(|panel, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" {
                if panel.field.take().is_some() { cx.notify(); } else { panel.leave(window, cx); }
            }))
            .children(all)
    }
}

#[cfg(test)]
mod tests {
    // By name: all of gpui would bring its own `test`.
    use super::{Client, Spent, listed};
    #[test]
    fn a_logo_leaves_only_its_models_and_none_leaves_all() {
        let row = |name: &str, client| (name.to_owned(), Spent { client, ..Spent::default() }, false);
        let all = vec![row("a", Client::Claude), row("b", Client::Codex), row("c", Client::Claude), row("d", Client::Claude)];
        let names = |only, fit| listed(all.clone(), only, fit).into_iter().map(|r| r.0).collect::<Vec<_>>();
        assert_eq!(names(None, 3), ["a", "b", "c"]);
        // One past what fits among all of them is still found on its own.
        assert_eq!(names(Some(Client::Claude), 3), ["a", "c", "d"]);
        assert!(names(Some(Client::Grok), 3).is_empty());
    }
}
