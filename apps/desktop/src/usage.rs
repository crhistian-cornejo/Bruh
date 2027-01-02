//! What is left of each subscription and what Bruh has spent (`Sources/Usage`): the figures, his face in the menu bar with the
//! limit around it, and the panel it opens. Asking for the limits asks no model anything.
mod bar;
mod dashboard;
mod dither_viz;
mod icon;
mod panel;
#[cfg(feature = "puppet")]
mod puppet;

use crate::room::BackIn as _;
use crate::{room::Room, stage};
use bruh_core::{model, process};
use bruh_figure::Mood;
use bruh_system::{
    ccusage,
    usage::{self, Alert, AlertKind, DuetCredit, RefreshNeed, Spent, Unread, Usage},
};
use futures::{StreamExt, channel::{mpsc, oneshot}};
use gpui::*;
use std::{collections::{HashSet, VecDeque}, time::{Duration, Instant}};
pub use dashboard::{page, shown};
#[cfg(feature = "puppet")]
pub use puppet::order;

pub const ALERTS_PREF: &str = "barAlerts";

#[derive(Default)]
pub struct State {
    pub data: Usage,
    pub reading: HashSet<usage::Client>,
    /// Clients whose weekly quota is already cached and are queued for sequential 5-hour refresh.
    pending: VecDeque<usage::Client>,
    bar: Option<bar::Bar>,
    faces: Option<std::sync::mpsc::Sender<icon::Want>>,
    /// What the bar shows: it is only drawn again when this changes.
    drawn: Option<(icon::Want, String, String)>,
    /// What the menu of the face was made from, and whether Bruh opens with the session: asking the system is not free.
    menu: Option<([bool; 6], bruh_lang::Lang)>,
    login: bool,
    /// Under the face in the bar, where the panel opens.
    anchor: Option<(f32, f32)>,
    panel: Option<WindowHandle<panel::Panel>>,
    /// One is on its way: a second click does not bring another.
    opening: bool,
    /// When it closed for a click outside it: that click may be on the face, which must not open it again.
    closed: Option<Instant>,
    credit: Credit,
    /// What the limits have just said, over the field until it is read.
    pub told: Vec<Told>,
    /// The same panel inside the window, only for the photos.
    inline: Option<Entity<panel::Panel>>,
    /// Real multi-agent token & USD sync state via `ccusage`.
    pub cc_loading: bool,
    pub cc_missing: bool,
    pub cc_error: Option<String>,
    cc_days_loaded: u32,
    cc_last: Option<Instant>,
    pub dashboard: dashboard::State,
}

/// A notice of the limits: of whom it is and what it says.
#[derive(Clone, PartialEq, Debug)]
pub struct Told { pub client: model::Client, pub text: String, born: Instant }
impl Told { pub fn new(client: model::Client, text: impl Into<String>) -> Told { Told { client, text: text.into(), born: Instant::now() } } }

/// How long after the last one each letter starts to show, and how long it takes to.
const LETTER: (f32, f32) = (0.022, 0.14);
/// What it takes to go.
const LEAVES: f32 = 0.3;
/// When a notice has finished writing itself.
pub fn written(text: &str) -> f32 { LETTER.0 * text.chars().count() as f32 + LETTER.1 }
/// How long these are seen: what they take to be written and to be read.
pub fn stay(news: &[Told]) -> f32 { news.iter().map(|n| written(&n.text)).fold(0.0, f32::max) + 5.0 + news.len() as f32 }
/// The words at that age. The ones still to come already have their place, so nothing around them moves.
pub fn writing(text: &str, age: f32, ink: Hsla) -> AnyElement {
    if age >= written(text) { return div().text_color(ink).child(text.to_owned()).into_any_element(); }
    let marks: Vec<_> = text.char_indices().enumerate().map(|(n, (at, c))| {
        let t = ((age - LETTER.0 * n as f32) / LETTER.1).clamp(0.0, 1.0);
        (at..at + c.len_utf8(), HighlightStyle { fade_out: Some(1.0 - t), ..Default::default() })
    }).collect();
    // A colour with alpha would be mixed with the one below it, which is already the ink: what fades is the ink itself.
    div().text_color(ink).child(StyledText::new(text.to_owned()).with_highlights(marks)).into_any_element()
}

/// How the last reading of the credit of Duet went.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Credit { #[default] Idle, Reading, Lost }

/// Whose limits those are. Perplexity tells its own apart (`panel::perplexity`).
pub fn reported(client: model::Client) -> Option<usage::Client> { (client != model::Client::Perplexity).then(|| of(client)) }
/// Only for the ones with a program: see `reported`.
pub fn of(client: model::Client) -> usage::Client {
    use model::Client as C;
    match client { C::Perplexity => usage::Client::default(), C::Codex => usage::Client::Codex, C::Claude => usage::Client::Claude, C::Devin => usage::Client::Devin, C::Cursor => usage::Client::Cursor, C::Grok => usage::Client::Grok, C::Antigravity => usage::Client::Antigravity, C::Opencode => usage::Client::Opencode }
}
pub fn back(client: usage::Client) -> model::Client { model::Client::ALL.into_iter().find(|c| of(*c) == client).unwrap_or_default() }

/// Where his face is in the bar, while it is there.
pub fn middle() -> Option<(f32, f32)> { bar::middle() }

fn sync_desk(room: &mut Room, client: usage::Client) {
    let Some(plan) = room.parts.usage.data.plans.get(&client).cloned() else { return };
    let windows: Vec<(String, f64, f64)> = plan.quotas.iter().filter(|q| q.current() && !q.scoped).map(|q| (q.name.clone(), q.used / 100.0, q.resets.unwrap_or(0.0))).collect();
    if !windows.is_empty() { room.desk.stand(move |s| { s.plans.insert(back(client), bruh_core::model::Plan { windows }); }); }
    // Those of only some models do not stop anybody here, but the phone tells them too.
    let apart = plan.quotas.iter().filter(|q| q.current() && q.scoped).map(|q| (q.name.clone(), q.used / 100.0, q.resets.unwrap_or(0.0))).collect();
    room.remote.plan(back(client), &plan.name, apart);
}

fn alerts_enabled(room: &Room) -> bool { room.body.prefs.on(ALERTS_PREF, true) }

pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.usage.data.keep(room.desk.home.join("uso.json"));
    // Cached weekly and 5-hour plans load immediately so the bar and desk have data from frame one.
    for client in usage::Client::REPORTING { sync_desk(room, client); }
    // A script brings its own figures and puts nothing in the bar unless it asks.
    if cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some() { return; }
    install(room, window, cx);
    cx.spawn(async move |this, cx| {
        // Short breather so the first frame paints before spawning background limit checks.
        cx.background_executor().timer(Duration::from_secs(1)).await;
        let mut first = true;
        loop {
            let saving = crate::scenery::power::saving();
            let wake = this.update(cx, |room, cx| {
                let now = bruh_system::words::now();
                if alerts_enabled(room) {
                    let resets = room.parts.usage.data.check_resets(now);
                    deliver(room, resets, cx);
                }
                // Always fetch missing weekly plans or freshly passed resets; skip routine 5h polls while saving power.
                if first || !saving {
                    refresh_smart(room, if first { 300.0 } else { 900.0 }, 21_600.0, false, cx);
                    refresh_cc(room, if first { 7 } else { 7 }, false, false, cx);
                } else {
                    for client in usage::Client::REPORTING {
                        if matches!(room.parts.usage.data.need(client, now, 900.0, 21_600.0), RefreshNeed::Initial | RefreshNeed::Reset) {
                            spawn_fetch(room, client, cx);
                        }
                    }
                }
                room.parts.usage.data.next_wake(now, 900.0, 3600.0)
            });
            let Ok(seconds) = wake else { return };
            first = false;
            cx.background_executor().timer(Duration::from_secs_f64(seconds)).await;
        }
    }).detach();
}

/// A copy that follows a script leaves the bar alone, or it would look as if there were two of him. `BRUH_BAR` puts it there.
fn shy() -> bool { cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some() && std::env::var_os("BRUH_BAR").is_none() }
/// His face in the bar, and what hears it.
fn install(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.usage.bar.is_some() { return; }
    let (tell, mut heard) = mpsc::unbounded();
    let (drawn, mut pictures) = mpsc::unbounded::<(icon::Want, Vec<u8>)>();
    bar::listen(tell);
    let s = &mut room.parts.usage;
    (s.bar, s.faces, s.drawn, s.menu) = (if shy() { None } else { bar::Bar::new() }, Some(icon::worker(drawn)), None, None);
    ask_login(cx);
    cx.spawn_in(window, async move |this, cx| {
        while let Some(event) = heard.next().await {
            if this.back_in(cx, |room, window, cx| pressed(room, event, window, cx)).is_err() { return; }
        }
    }).detach();
    cx.spawn(async move |this, cx| {
        while let Some((want, picture)) = pictures.next().await {
            let shown = this.update(cx, |room, _| {
                let s = &room.parts.usage;
                if let (Some(bar), Some((now, title, tip))) = (&s.bar, &s.drawn) { if *now == want { bar.show(&picture, icon::SIDE, !want.colour, title, tip); } }
            });
            if shown.is_err() { return; }
        }
    }).detach();
    draw(room, cx);
}

/// Whether Bruh opens with the session. The system takes a tenth of a second to say it, and neither a window nor a click waits for it.
fn ask_login(cx: &mut Context<Room>) {
    let asked = cx.background_spawn(async { bruh_system::login::state() != bruh_system::login::Login::Off });
    cx.spawn(async move |this, cx| { let on = asked.await; let _ = this.update(cx, |room, cx| if room.parts.usage.login != on { room.parts.usage.login = on; draw(room, cx); cx.notify(); }); }).detach();
}

fn pressed(room: &mut Room, event: bar::Event, window: &mut Window, cx: &mut Context<Room>) {
    match event {
        bar::Event::Click(x, y) => {
            // It may have been changed in the settings since the menu was made.
            ask_login(cx);
            room.parts.usage.anchor = Some((x, y));
            // Put away in the bar, a click brings him back.
            if crate::float::hidden(room, cx) && room.body.prefs.text("hideout") == "bar" { crate::float::reveal(room, cx); } else { toggle(room, cx) }
        }
        bar::Event::Pick(tag) => match tag {
            1 => crate::float::reveal(room, cx),
            2 => crate::float::put_away(room, cx),
            3 => toggle(room, cx),
            4 => { close(room, cx); crate::float::reveal(room, cx); stage::open(room, stage::Page::Chat, window, cx) }
            5 => { close(room, cx); crate::review::open(room, None, None, cx); stage::grow(room, window, cx) }
            6 => { close(room, cx); room.configure(None, window, cx) }
            7 => flip(room, "barPercent", false),
            8 => flip(room, "barColour", false),
            9 => flip(room, "duetCreditShown", true),
            10 => { let done = bruh_system::login::set(!room.parts.usage.login).map(|_| ()); room.parts.usage.login = bruh_system::login::state() != bruh_system::login::Login::Off; room.say(done, cx); }
            11 => cx.quit(),
            12 => flip(room, ALERTS_PREF, true),
            13 => open_dashboard(room, window, cx),
            _ => {}
        },
    }
    draw(room, cx);
    cx.notify();
}
fn flip(room: &mut Room, key: &str, usual: bool) { let on = room.body.prefs.on(key, usual); room.body.prefs.set(key, !on); }

/// The bar and its menu, as things are now. Nothing is drawn when they are the same.
fn draw(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.usage.bar.is_none() { return; }
    let hidden = crate::float::hidden(room, cx);
    let prefs = &room.body.prefs;
    let (percent, colour, alerts) = (prefs.on("barPercent", false), prefs.on("barColour", false), prefs.on(ALERTS_PREF, true));
    let duet = bruh_system::words::now() < DuetCredit::ENDS;
    let now = [hidden, percent, colour, alerts, duet && prefs.on("duetCreditShown", true), room.parts.usage.login];
    if room.parts.usage.menu != Some((now, bruh_lang::now())) {
        room.parts.usage.menu = Some((now, bruh_lang::now()));
        let mut rows: Vec<bar::Row> = vec![(if hidden { t!("Mostrar a Bruh") } else { t!("Traer a Bruh aquí") }, 1, false), if hidden { (t!("Uso de los modelos"), 3, false) } else { (t!("Esconder a Bruh"), 2, false) }, ("", 0, false),
            (t!("Abrir el chat"), 4, false), (t!("Panel de uso"), 13, false), (t!("Revisar cambios"), 5, false), (t!("Ajustes…"), 6, false), ("", 0, false), (t!("Mostrar el % en la barra"), 7, percent), (t!("Icono en color"), 8, colour), (t!("Avisar de reinicios y reservas"), 12, alerts)];
        if duet { rows.push((t!("Mostrar el crédito de Claude Duet"), 9, now[4])); }
        rows.extend([(t!("Abrir al iniciar sesión"), 10, now[5]), ("", 0, false), (t!("Salir de Bruh"), 11, false)]);
        bar::rows(rows);
    }
    // Only its engine: a whole conversation is not copied on every frame.
    let engine = room.chat.as_ref().and_then(|id| room.desk.read(|s| s.chat(id).map(|c| c.engine.clone()))).unwrap_or_else(|| room.new.engine.clone());
    let client = room.desk.expected(&engine).client;
    let busy = room.desk.read(|s| !s.live.is_empty());
    let s = &mut room.parts.usage;
    let quota = reported(client).and_then(|c| s.data.plans.get(&c)).and_then(|p| p.tightest());
    let used = quota.map(|q| q.used);
    let mood = match usage::mood(used, busy) { "thinking" => Mood::Thinking, "deflated" => Mood::Deflated, "unsure" => Mood::Unsure, "warm" => Mood::Warm, _ => Mood::Calm };
    let doing = room.desk.read(|s| crate::float::doing(s, room.chat.as_deref().unwrap_or_default()));
    let want = icon::Want { mood, colour, used, activity: doing.map(crate::float::acting) };
    let title = used.filter(|_| percent).map_or_else(String::new, |u| format!(" {} %", u.round()));
    let name = doing.map_or_else(|| "Bruh".to_owned(), |d| format!("Bruh · {}", bruh_lang::tr(d)));
    let tip = match quota { Some(q) => tf!("{name} · {brand}: {used} % de {quota}", name = name, brand = panel::label(of(client)), used = q.used.round(), quota = usage::quota_title(&q.name).to_lowercase()), None => name };
    let now = Some((want, title, tip));
    if s.drawn != now { s.drawn = now; if let Some(faces) = &s.faces { let _ = faces.send(want); } }
}

/// Opens the full general Usage dashboard inside the main Bruh window.
pub fn open_dashboard(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    close(room, cx);
    crate::float::reveal(room, cx);
    stage::open(room, stage::Page::Usage, window, cx);
    if room.parts.stage.shape != stage::Shape::Room {
        stage::grow(room, window, cx);
    }
}

/// Opens the Usage dashboard from the separate menu-bar popover window.
pub fn open_dashboard_from_panel(cx: &mut App) {
    crate::shortcuts::ask(cx, |room, window, cx| open_dashboard(room, window, cx));
}

/// Refreshes real multi-agent token and USD analytics via `ccusage` off the UI thread.
pub fn refresh_cc(room: &mut Room, days: u32, with_blocks: bool, force: bool, cx: &mut Context<Room>) {
    if cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some() { return; }
    let s = &mut room.parts.usage;
    let fresh = s.cc_last.is_some_and(|t| t.elapsed() < Duration::from_secs(60));
    let enough_days = s.cc_days_loaded >= days && s.data.cc.range_days >= days;
    let blocks_ok = !with_blocks || !s.data.cc.blocks.is_empty();
    if s.cc_loading && enough_days { return; }
    if !force && fresh && enough_days && blocks_ok { return; }
    s.cc_loading = true;
    s.cc_error = None;
    let (tell, told) = oneshot::channel();
    std::thread::spawn(move || {
        let daily = ccusage::fetch_daily(days);
        let blocks = if with_blocks && daily.is_ok() { ccusage::fetch_blocks().ok() } else { None };
        let _ = tell.send((daily, blocks));
    });
    cx.spawn(async move |this, cx| {
        let Ok((daily, blocks)) = told.await else { return };
        let _ = this.update(cx, |room, cx| {
            let s = &mut room.parts.usage;
            s.cc_loading = false;
            match daily {
                Ok(report) => {
                    s.cc_missing = false;
                    s.cc_error = None;
                    s.cc_last = Some(Instant::now());
                    s.cc_days_loaded = s.cc_days_loaded.max(days);
                    s.data.cc.merge_daily(report);
                    if let Some(blocks) = blocks {
                        s.data.cc.blocks = blocks;
                    }
                    s.data.save_cc();
                }
                Err(ccusage::FetchError::Missing) => {
                    s.cc_missing = true;
                }
                Err(ccusage::FetchError::Failed(msg)) => {
                    s.cc_error = Some(msg);
                }
            }
            cx.notify();
        });
    }).detach();
    cx.notify();
}

/// Active reporting client for the current conversation, so 5-hour refreshes prioritize it first.
fn active_client(room: &Room) -> usage::Client {
    let engine = room.chat.as_ref().and_then(|id| room.desk.read(|s| s.chat(id).map(|c| c.engine.clone()))).unwrap_or_else(|| room.new.engine.clone());
    of(room.desk.expected(&engine).client)
}

/// Refreshes limits smartly: clients missing weekly data or past a 5-hour reset fetch right away;
/// clients that already have a valid weekly quota cached iterate their 5-hour refresh one by one,
/// starting with the active provider.
pub fn refresh_smart(room: &mut Room, short_age: f64, week_age: f64, force: bool, cx: &mut Context<Room>) {
    if cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some() { return; }
    let now = bruh_system::words::now();
    let lead = active_client(room);
    let mut order: Vec<usage::Client> = usage::Client::REPORTING.into_iter().collect();
    order.sort_by_key(|&c| c != lead);
    for client in order {
        if !room.parts.clients.installed(back(client)) || room.parts.usage.reading.contains(&client) { continue; }
        let need = if force { RefreshNeed::Initial } else { room.parts.usage.data.need(client, now, short_age, week_age) };
        match need {
            RefreshNeed::Initial | RefreshNeed::Reset => {
                room.parts.usage.pending.retain(|&c| c != client);
                spawn_fetch(room, client, cx);
            }
            RefreshNeed::Short => {
                if !room.parts.usage.pending.contains(&client) { room.parts.usage.pending.push_back(client); }
            }
            RefreshNeed::Fresh => {}
        }
    }
    pump_pending(room, cx);
    cx.notify();
}

/// Starts the next queued 5-hour refresh if none of the queued ones is currently running.
fn pump_pending(room: &mut Room, cx: &mut Context<Room>) {
    if !room.parts.usage.reading.is_empty() { return; }
    while let Some(client) = room.parts.usage.pending.pop_front() {
        if room.parts.clients.installed(back(client)) && !room.parts.usage.reading.contains(&client) {
            spawn_fetch(room, client, cx);
            return;
        }
    }
}

/// Reads the limits again unless they were read less than `age` seconds ago.
pub fn refresh(room: &mut Room, age: f64, only: Option<usage::Client>, cx: &mut Context<Room>) {
    if cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some() { return; }
    for client in usage::Client::REPORTING {
        let s = &room.parts.usage;
        if only.is_some_and(|o| o != client) || s.reading.contains(&client) || !room.parts.clients.installed(back(client)) || !s.data.stale(client, age) { continue; }
        spawn_fetch(room, client, cx);
    }
    cx.notify();
}

/// One client asked again because the user pressed it: it does not wait its turn, nor is it asked twice.
fn reread(room: &mut Room, client: usage::Client, cx: &mut Context<Room>) {
    room.parts.usage.pending.retain(|&c| c != client);
    // A script reads nothing: it only shows that the press arrived.
    #[cfg(feature = "puppet")]
    if std::env::var_os("BRUH_SCRIPT").is_some() { room.parts.usage.reading.insert(client); }
    refresh(room, 0.0, Some(client), cx);
}

/// Another account of that client answers now: what is known is of the one before.
pub fn forget(room: &mut Room, client: model::Client, cx: &mut Context<Room>) {
    let Some(client) = reported(client) else { return };
    if !usage::Client::REPORTING.contains(&client) { return; }
    room.parts.usage.data.plans.remove(&client);
    refresh(room, 0.0, Some(client), cx);
}
fn account(room: &Room, client: usage::Client) -> Option<String> { room.desk.people(back(client)).into_iter().find(|a| a.on).map(|a| a.id) }

fn spawn_fetch(room: &mut Room, client: usage::Client, cx: &mut Context<Room>) {
    room.parts.usage.reading.insert(client);
    let whose = account(room, client);
    let (tell, told) = oneshot::channel();
    std::thread::spawn(move || {
        let mut models = vec![];
        let models_told = std::cell::RefCell::new(&mut models);
        let plan = back(client).find().filter(|p| !process::sealed(p)).and_then(|program| usage::fetch(client, &program, &process::path().to_string_lossy(), |all| models_told.borrow_mut().extend_from_slice(all)));
        let _ = tell.send((plan, models));
    });
    cx.spawn(async move |this, cx| {
        let Ok((plan, models)) = told.await else { return };
        let _ = this.update(cx, |room, cx| {
            if !models.is_empty() { room.parts.clients.learn_claude(&models); crate::clients::tell_desk(room); }
            room.parts.usage.reading.remove(&client);
            // It was asked of an account that no longer answers.
            if account(room, client) != whose { return spawn_fetch(room, client, cx); }
            let extras = alerts_enabled(room);
            let alerts = room.parts.usage.data.take_alerts(plan, client, extras);
            sync_desk(room, client);
            deliver(room, alerts, cx);
            pump_pending(room, cx);
            draw(room, cx);
            cx.notify();
        });
    }).detach();
}

/// Reads the credit of Duet from the page of the user, only when they press it: it opens a tab of their browser.
fn read_credit(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.usage.credit == Credit::Reading { return; }
    if cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some() { return; }
    room.parts.usage.credit = Credit::Reading;
    cx.notify();
    let (tell, told) = oneshot::channel();
    std::thread::spawn(move || { let _ = tell.send(DuetCredit::look(&*bruh_hands::platform())); });
    cx.spawn(async move |this, cx| {
        let found = told.await.unwrap_or(Err(Unread::Lost));
        let _ = this.update(cx, |room, cx| {
            room.parts.usage.credit = if found.is_ok() { Credit::Idle } else { Credit::Lost };
            // The panel closed when the browser came to the front, so it is also said.
            let text = match found {
                Ok(found) => { let c = DuetCredit::take(found, room.parts.usage.data.week(), &room.body.prefs); tf!("Crédito de Claude Duet: {} de {} usados.", DuetCredit::money(c.used), DuetCredit::money(c.total)) }
                Err(Unread::Grant) => t!("Para leer el crédito de Duet, dale a Bruh el permiso de Grabación de pantalla o de Accesibilidad.").into(),
                Err(Unread::Lost) => t!("No encontré el crédito de Duet en claude.ai. Mira si tienes la sesión abierta, o anótalo a mano.").into(),
            };
            announce(room, vec![Told::new(model::Client::Claude, text)], found.is_ok(), cx);
            cx.notify();
        });
    }).detach();
}

fn deliver(room: &mut Room, alerts: Vec<Alert>, cx: &mut Context<Room>) {
    if alerts.is_empty() { return; }
    let good = alerts.iter().all(|a| a.kind != AlertKind::Limit);
    announce(room, alerts.into_iter().map(|a| Told::new(back(a.client), a.text)).collect(), good, cx);
}
/// He says it himself, wherever he is: loose, put away or hung from the edge of the big chat. Written over the field it only
/// stays for when he cannot, because he is not on the desktop or is in a conversation.
fn announce(room: &mut Room, news: Vec<Told>, good: bool, cx: &mut Context<Room>) {
    if crate::float::tell_usage(room, news.clone(), good, cx) || room.parts.stage.shape == stage::Shape::Away { return; }
    let front = cx.active_window().is_some();
    // Without him on the desktop nobody else would tell it behind another app.
    if !front && !crate::float::on(room, cx) && !room.desk.read(|s| s.prefs.quiet) && crate::life::native_notices() {
        let text = news.iter().map(|n| n.text.as_str()).collect::<Vec<_>>().join("\n");
        cx.show_system_notification(SystemNotification { tag: "usage".into(), title: "Bruh".into(), body: text.into(), actions: vec![] });
    }
    // The last word of each one: a newer notice takes the place of the one before.
    let told = &mut room.parts.usage.told;
    told.retain(|old| news.iter().all(|n| n.client != old.client));
    let long = stay(&news);
    told.extend(news);
    cx.notify();
    // They go by themselves.
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_secs_f32(long)).await;
        let _ = this.update(cx, |_, cx| cx.notify());
        cx.background_executor().timer(Duration::from_secs_f32(LEAVES)).await;
        let _ = this.update(cx, |room, cx| { room.parts.usage.told.retain(|t| t.born.elapsed().as_secs_f32() < long); cx.notify(); });
    }).detach();
}

/// What the limits said, over the field: a line for each, with the logo of whose it is, that writes itself and goes by itself.
pub fn told(room: &Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let told = &room.parts.usage.told;
    if told.is_empty() { return None; }
    let (l, still, long) = (crate::look::Look::of(cx), cx.reduce_motion(), stay(told));
    let mut moving = false;
    let pills = told.iter().map(|one| {
        let age = one.born.elapsed().as_secs_f32();
        let gone = if still { 0.0 } else { ((age - long) / LEAVES).clamp(0.0, 1.0) };
        moving |= !still && (age < written(&one.text) || gone > 0.0 && gone < 1.0);
        div().max_w_full().min_h(px(26.0)).flex().items_center().gap(px(6.0)).px(px(10.0)).py(px(4.0)).rounded(px(13.0)).opacity(1.0 - gone)
            .bg(crate::scenery::field(0.06, cx)).border_1().border_color(l.ink.opacity(0.09))
            .child(crate::speech::brand::logo(Some(one.client), 13.0))
            .child(div().min_w_0().text_size(px(12.0)).line_height(px(16.0)).child(writing(&one.text, if still { f32::MAX } else { age }, l.ink)))
    }).collect::<Vec<_>>();
    if moving { window.request_animation_frame(); }
    Some(crate::look::rise("usage-told", div().w_full().pr(px(room.parts.typing.cover.reach)).flex().flex_wrap().gap(px(6.0)).children(pills), cx))
}

/// What ended since the last look goes into the day, with the limits its answer brought.
pub fn changed(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) {
    for (client, used) in room.desk.bills() {
        // It does not say its tokens, and what is left of its plan it reads by itself when it ends.
        if client == model::Client::Perplexity { continue; }
        let lead = used.iter().max_by_key(|(_, n)| n[2]).map(|(m, _)| m.clone());
        let bill = used.into_iter().map(|(model, [input, cached, output])| {
            let turns = i64::from(Some(&model) == lead.as_ref());
            (model, Spent { client: of(client), turns, input: input as i64, cached: cached as i64, output: output as i64, cost: 0.0 })
        }).collect();
        room.parts.usage.data.note(bill);
        if let Some(plan) = room.desk.read(|s| s.plans.get(&client).cloned()) {
            let quotas = plan.windows.iter().map(|(name, used, reset)| usage::Quota { name: name.clone(), used: (used * 100.0).round(), resets: (*reset > 0.0).then_some(*reset), scoped: false }).collect();
            let extras = alerts_enabled(room);
            let alerts = room.parts.usage.data.merge_alerts(usage::Plan { quotas, ..usage::Plan::default() }, of(client), extras);
            deliver(room, alerts, cx);
        }
        // Gemini's answers do not bring their limits.
        if client == model::Client::Antigravity { refresh(room, 60.0, Some(usage::Client::Antigravity), cx); }
        // Refresh today's ccusage snapshot quickly when a turn completes so the bar panel stays live.
        refresh_cc(room, 1, false, false, cx);
    }
    let working: Vec<(String, model::Engine)> = room.desk.read(|s| s.live.iter().map(|(chat, l)| (chat.clone(), l.engine.clone())).collect());
    room.parts.usage.data.live = working.into_iter().filter(|(_, e)| e.client != model::Client::Perplexity).map(|(chat, engine)| {
        let name = if engine.model.is_empty() { engine.client.command().to_owned() } else { engine.model };
        (chat, [(name, Spent { client: of(engine.client), ..Spent::default() })].into())
    }).collect();
    draw(room, cx);
}
pub fn over(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    draw(room, cx);
    let panel = room.parts.usage.inline.clone()?;
    Some(div().absolute().top(px(8.0)).right(px(8.0)).occlude().child(panel).into_any_element())
}

fn close(room: &mut Room, cx: &mut Context<Room>) {
    if let Some(panel) = room.parts.usage.panel.take() { cx.defer(move |cx| { let _ = panel.update(cx, |_, window, _| window.remove_window()); }); }
}
/// Opens the panel under his face in the bar, or closes it.
pub fn toggle(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.usage.opening { return; }
    if room.parts.usage.panel.is_some() { return close(room, cx); }
    if room.parts.usage.closed.take().is_some_and(|t| t.elapsed() < Duration::from_millis(400)) { return; }
    let screen = crate::float::screens().first().copied();
    let usable = screen.map_or((0.0, 25.0, 1440.0), |s| (s.usable.x / s.unit, s.usable.y / s.unit, (s.usable.x + s.usable.w) / s.unit));
    let unit = screen.map_or(1.0, |s| s.unit);
    let (x, y) = room.parts.usage.anchor.map_or((usable.2 - 160.0, usable.1), |(x, y)| (x / unit, y / unit));
    let tall = panel::height(room);
    // On Windows the bar is at the bottom: the panel goes over the click.
    let top = if cfg!(windows) { (y - tall - 16.0).max(usable.1) } else { y.max(usable.1) + 4.0 };
    let left = (x - panel::WIDTH / 2.0).clamp(usable.0 + 6.0, usable.2 - panel::WIDTH - 6.0);
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(left), px(top)), size(px(panel::WIDTH), px(tall))))), titlebar: None, kind: WindowKind::PopUp, is_movable: false, is_resizable: false, is_minimizable: false, window_background: if cfg!(target_os = "macos") { WindowBackgroundAppearance::Transparent } else { WindowBackgroundAppearance::Blurred }, ..WindowOptions::default() };
    let me = cx.entity();
    room.parts.usage.opening = true;
    let opening = cx.open_window(options, |window, cx| cx.new(|cx| panel::Panel::new(me, window, cx)));
    cx.spawn(async move |this, cx| {
        let panel = opening.await.ok();
        let _ = this.update(cx, |room, _| (room.parts.usage.panel, room.parts.usage.opening) = (panel, false));
    }).detach();
    refresh_smart(room, 180.0, 21_600.0, false, cx);
    refresh_cc(room, 7, false, false, cx);
    room.body.perplexity.refresh(180.0);
}
