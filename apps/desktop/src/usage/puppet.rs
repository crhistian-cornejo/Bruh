//! Orders for the photos: the panel with figures of example, inside the window. Nothing is read and nothing goes in the bar.
use super::{panel, State};
use crate::room::Room;
use bruh_system::{usage::{Client, DuetCredit, Plan, Quota, Reserve, Spent}, words::now};
use gpui::*;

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
