//! The phone that can follow the agents. Only here: the Swift has no phone, so it goes after what it does have.
use super::super::{kit, *};
use crate::{remote::LinkPrompt, typing::menu::{self, Entry}};
use bruh_link::{Device, DeviceKind, words::{Access, Health, Reason}};
use chrono::{Datelike, Local, TimeZone, Timelike};

const ACCESS: [(Access, &str, &str); 3] = [(Access::View, mark!("Solo ver"), mark!("Lee las conversaciones y sus cambios")), (Access::Write, mark!("Escribir"), mark!("También escribe y para tareas")), (Access::All, mark!("Todo"), mark!("También da permisos y cambia ajustes"))];
const DAYS: [(u32, &str); 4] = [(0, mark!("No caduca")), (1, mark!("1 día")), (7, mark!("7 días")), (30, mark!("30 días"))];

impl Room {
    pub(in crate::room::settings) fn phone_group(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = Look::of(cx);
        self.remote.tidy();
        let (on, code) = (self.remote.on(), self.remote.code.lock().unwrap().clone());
        // It goes over at once and the rest comes behind: the keychain may ask the user first, and the window goes on drawing.
        let allow = kit::switch("remote", self.remote.wished(), window, cx, |room, on, _, cx| {
            room.say(Ok(()), cx);
            room.remote.wish(on);
            let remote = room.remote.clone();
            cx.background_executor().spawn(async move { remote.settle() }).detach();
        });
        let mut rows = vec![kit::row(t!("Seguir a tus agentes desde el móvil"), t!("Cifrado y directo: en la misma red o con Tailscale."), None, Some(allow), self.lit("Acceso remoto"), cx)];
        if on { rows.extend(self.relay_row(window, cx)); }
        let mut groups = vec![kit::group(t!("iPhone y Android"), None, rows, &self.remote.trouble().unwrap_or_default(), cx).into_any_element()];
        let mut rows = Vec::new();
        let mut add = None;
        if on {
            match code {
                Some(c) => {
                    let text = c.code.clone();
                    let copy = kit::button("copy-code", t!("Copiar el código"), false, cx).on_click(move |_, _, cx| crate::shortcuts::copy(text.clone(), cx));
                    rows.push(div().p(px(12.0)).flex().flex_col().items_center().gap(px(8.0)).child(crate::look::square(c.qr)).child(div().text_size(px(11.0)).text_color(l.soft).child(t!("Léelo con la app Bruh. Vale una vez, cinco minutos."))).child(copy).into_any_element());
                }
                None => {
                    let pair = kit::button("pair", t!("Emparejar…"), false, cx).on_click(cx.listener(|room, _, _, cx| { let done = room.remote.invite(); room.say(done, cx); })).into_any_element();
                    add = Some(pair);
                }
            }
        }
        // Where the code was a moment ago.
        rows.extend(self.phone_offer(cx).map(|(title, note, [no, yes])| {
            let answers = div().flex().items_center().gap(px(6.0)).child(no).child(yes).into_any_element();
            rise("phone-offer-row", div().child(kit::row(title, note, None, Some(answers), false, cx)), cx)
        }));
        // Only on a Mac with a simulator running: whoever makes the app of the phone tries it there.
        let desk = self.desk.clone();
        if on && self.remote.simulator.booted(move || desk.prefer(|_| {})) {
            let connect = kit::button("simulator", t!("Conectar el simulador"), false, cx).on_click(cx.listener(|room, _, _, cx| {
                let remote = room.remote.clone();
                // `simctl` takes a moment: the window goes on drawing meanwhile.
                let paired = cx.background_executor().spawn(async move { remote.pair_simulator() });
                cx.spawn(async move |room, cx| { let done = paired.await; let _ = room.update(cx, |room, cx| room.say(done, cx)); }).detach();
                cx.notify();
            })).into_any_element();
            rows.push(kit::row(t!("Simulador de iPhone"), "", None, Some(connect), false, cx));
        }
        let now = bruh_link::now();
        for (n, (p, here)) in self.remote.devices().into_iter().enumerate() {
            let health = p.health(here, now);
            let id = p.id.clone();
            let renew = matches!(health, Health::Expired | Health::Expiring).then(|| {
                let (id, days) = (p.id.clone(), p.days);
                kit::button(("phone-renew", n), t!("Renovar"), false, cx).on_click(cx.listener(move |room, _, _, cx| {
                    let done = room.remote.renew(&id, days);
                    if done.is_ok() { room.body.chimes.play(Chime::Allow); }
                    room.say(done, cx);
                }))
            });
            let drop = kit::button(("phone", n), t!("Revocar"), true, cx).on_click(cx.listener(move |room, _, _, cx| { let done = room.remote.remove(&id); room.say(done, cx); }));
            let controls = div().flex().items_center().gap(px(6.0)).children(renew).child(access(n, &p, cx)).child(lent(n, &p, cx)).child(drop).into_any_element();
            let note = state(&p, here);
            rows.push(kit::row(p.name, note, Some(health_dot(health, cx)), Some(controls), false, cx));
        }
        if rows.is_empty() {
            rows.push(kit::row(t!("No hay dispositivos vinculados"), "", None, None, false, cx));
        }
        groups.push(kit::group(t!("Dispositivos vinculados"), add, rows, "", cx).into_any_element());
        groups.push(self.peers_group(cx));
        groups
    }
    /// Outbound computer-to-computer peer links (`maquinas.json`): pair another Mac or headless `bruh-native dock`.
    fn peers_group(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows: Vec<AnyElement> = Vec::new();
        let field = self.fields.peer_code.clone();
        let empty = field.read(cx).value().trim().is_empty();
        let pair_controls = div().flex().items_center().gap(px(6.0))
            .child(kit::field(&field, 210.0, cx))
            .child(kit::button("peer-pair", t!("Enlazar"), false, cx).when(empty, |b| b.opacity(0.4)).on_click(cx.listener(|room, _, window, cx| {
                let code = room.fields.peer_code.read(cx).value().trim().to_owned();
                if code.is_empty() { return; }
                let peers = room.peers.clone();
                let task = cx.background_executor().spawn(async move { peers.pair(&code) });
                cx.spawn_in(window, async move |room, cx| {
                    let result = task.await;
                    let _ = room.update_in(cx, |room, window, cx| {
                        match result {
                            Ok(_) => {
                                room.fields.peer_code.update(cx, |f, cx| f.set_value("", window, cx));
                                room.body.chimes.play(Chime::Allow);
                                room.say(Ok(()), cx);
                            }
                            Err(why) => room.say(Err(why), cx),
                        }
                    });
                }).detach();
                cx.notify();
            })))
            .into_any_element();
        rows.push(kit::row(t!("Enlazar otro ordenador"), t!("Pega un código de Bruh Desktop o de «bruh-native dock»."), None, Some(pair_controls), false, cx));

        for (n, p) in self.peers.list().into_iter().enumerate() {
            let id_refresh = p.id.clone();
            let id_ask = p.id.clone();
            let id_drop = p.id.clone();
            let mut details = vec![match p.health {
                Health::Online => t!("Conectado").to_owned(),
                Health::Expiring => t!("Por caducar").to_owned(),
                Health::Expired => t!("Caducado").to_owned(),
                Health::Idle => t!("Enlazado").to_owned(),
            }];
            if let Some(acc) = p.access {
                let label = ACCESS.iter().find(|a| a.0 == acc).map(|a| bruh_lang::tr(a.1)).unwrap_or("");
                if !label.is_empty() { details.push(label.to_owned()); }
            }
            if p.talks > 0 { details.push(tf!("{} hilos", p.talks)); }
            if let Some(ms) = p.rtt_ms { details.push(format!("{ms} ms")); }
            if let Some(err) = p.last_error { details.push(err); }

            let refresh = kit::button(("peer-refresh", n), t!("Actualizar"), false, cx).on_click(cx.listener(move |room, _, window, cx| {
                let peers = room.peers.clone();
                let id = id_refresh.clone();
                let task = cx.background_executor().spawn(async move { peers.refresh(&id).map(|_| ()).map_err(|f| f.error) });
                cx.spawn_in(window, async move |room, cx| {
                    let result = task.await;
                    let _ = room.update_in(cx, |room, _, cx| room.say(result, cx));
                }).detach();
            }));
            let mint = (p.access == Some(Access::All) && p.capabilities.mint_invite).then(|| {
                let id = p.id.clone();
                kit::button(("peer-mint", n), t!("Nuevo código"), false, cx).on_click(cx.listener(move |room, _, window, cx| {
                    let peers = room.peers.clone();
                    let id = id.clone();
                    let task = cx.background_executor().spawn(async move { peers.mint_invite(&id, DeviceKind::Computer).map(|(c, _)| c).map_err(|f| f.error) });
                    cx.spawn_in(window, async move |room, cx| {
                        let result = task.await;
                        let _ = room.update_in(cx, |room, _, cx| match result {
                            Ok(code) => {
                                crate::shortcuts::copy(code, cx);
                                room.body.chimes.play(Chime::Allow);
                                room.notice = Some(t!("Código copiado.").into());
                                cx.notify();
                            }
                            Err(why) => room.say(Err(why), cx),
                        });
                    }).detach();
                }))
            });
            let ask = (matches!(p.health, Health::Expired | Health::Expiring) || p.access.is_some_and(|a| a < Access::All)).then(|| {
                let want = if p.access.is_some_and(|a| a < Access::All) { Access::All } else { Access::Write };
                kit::button(("peer-ask", n), t!("Pedir acceso"), false, cx).on_click(cx.listener(move |room, _, window, cx| {
                    let peers = room.peers.clone();
                    let id = id_ask.clone();
                    let task = cx.background_executor().spawn(async move { peers.request_access(&id, want, "").map_err(|f| f.error) });
                    cx.spawn_in(window, async move |room, cx| {
                        let result = task.await;
                        let _ = room.update_in(cx, |room, _, cx| room.say(result, cx));
                    }).detach();
                }))
            });
            let drop = kit::button(("peer-drop", n), t!("Revocar"), true, cx).on_click(cx.listener(move |room, _, _, cx| {
                if room.target_peer.as_deref() == Some(id_drop.as_str()) { room.target_peer = None; }
                let done = room.peers.remove(&id_drop);
                room.say(done, cx);
            }));
            let controls = div().flex().items_center().gap(px(6.0)).children(mint).children(ask).child(refresh).child(drop).into_any_element();
            rows.push(kit::row(p.name, details.join(" · "), Some(health_dot(p.health, cx)), Some(controls), false, cx));
        }
        kit::group(t!("Otros ordenadores"), None, rows, "", cx).into_any_element()
    }
    /// Pending one-click recovery, renewal, pairing or elevation card with explicit scope notice.
    fn phone_offer(&mut self, cx: &mut Context<Self>) -> Option<(String, String, [AnyElement; 2])> {
        let prompt = self.remote.prompt()?;
        let (title, note, accept) = match &prompt {
            LinkPrompt::Enable { reason } => (
                t!("Enlazar el teléfono").to_owned(),
                reason.clone().unwrap_or_else(|| t!("Enciende el acceso remoto y muestra el código para emparejar.").to_owned()),
                t!("Emparejar…"),
            ),
            LinkPrompt::Renew { name, reason, .. } => (
                tf!("El acceso de «{name}» caducó", name = name),
                reason.clone().unwrap_or_else(|| t!("Renuévalo en un clic sin volver a emparejar.").to_owned()),
                t!("Renovar"),
            ),
            LinkPrompt::Elevate { name, want, reason, .. } => match want {
                Access::All => {
                    let risk = t!("Con acceso total podrá aprobar permisos, cambiar ajustes y dirigir agentes como si estuvieras aquí.");
                    let note = match reason {
                        Some(why) => format!("{why} · {risk}"),
                        None => risk.to_owned(),
                    };
                    (tf!("¿Dar acceso total a «{name}»?", name = name), note, t!("Permitir"))
                }
                Access::Write => (
                    tf!("¿Permitir escribir a «{name}»?", name = name),
                    reason.clone().unwrap_or_else(|| t!("Podrá enviar mensajes, iniciar conversaciones y detener tareas.").to_owned()),
                    t!("Permitir"),
                ),
                Access::View => (
                    tf!("¿Permitir ver a «{name}»?", name = name),
                    reason.clone().unwrap_or_else(|| t!("Podrá ver las conversaciones y sus cambios.").to_owned()),
                    t!("Permitir"),
                ),
            },
        };
        let needs_enable = matches!(prompt, LinkPrompt::Enable { .. });
        let no = button("phone-offer-no", t!("Ahora no"), false, cx).on_click(cx.listener(|room, _, _, cx| {
            let done = room.remote.answer_prompt(false).map(|_| ());
            room.say(done, cx);
        })).into_any_element();
        let yes = button("phone-offer-yes", accept, true, cx).on_click(cx.listener(move |room, _, window, cx| {
            if needs_enable && !room.remote.on() {
                // Turning on remote access may touch the keychain; keep the window responsive while it settles.
                room.remote.wish(true);
                let remote = room.remote.clone();
                let done = cx.background_executor().spawn(async move { remote.answer_prompt(true) });
                cx.spawn_in(window, async move |room, cx| {
                    let result = done.await;
                    let _ = room.update_in(cx, |room, window, cx| {
                        match result {
                            Ok(true) => { room.body.chimes.play(Chime::Allow); room.configure(Some(Page::Phone), window, cx); }
                            Ok(false) => { room.body.chimes.play(Chime::Allow); }
                            Err(why) => room.say(Err(why), cx),
                        }
                    });
                }).detach();
                cx.notify();
                return;
            }
            match room.remote.answer_prompt(true) {
                Ok(open) => {
                    room.body.chimes.play(Chime::Allow);
                    if open { room.configure(Some(Page::Phone), window, cx); }
                    room.say(Ok(()), cx);
                }
                Err(why) => room.say(Err(why), cx),
            }
        })).into_any_element();
        Some((title, note, [no, yes]))
    }
    /// The same over the field, for who has left the settings by the time the phone pairs, or when a peer link needs 1-click recovery.
    pub(in crate::room) fn phone_card(&mut self, wide: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some((title, note, [no, yes])) = self.phone_offer(cx) else {
            return self.peer_card(wide, cx);
        };
        let l = Look::of(cx);
        let narrow = wide > 0.0 && wide < 560.0;
        let tile = div().size(px(36.0)).flex_none().flex().items_center().justify_center().rounded(corner::ROW).bg(l.ink.opacity(0.07)).child(glyph("smartphone", 20.0, l.ink));
        let words = div().flex_1().min_w_0().flex().flex_col()
            .child(div().text_size(text::BODY).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(title))
            .child(div().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(note));
        let buttons = div().flex_none().flex().items_center().justify_end().gap(px(6.0)).child(no).child(yes);
        let head = div().flex().items_center().gap(px(10.0)).min_w_0().child(tile).child(words);
        let card = div().p(px(10.0)).rounded(corner::PANEL).bg(crate::scenery::field(0.06, cx)).border_1().border_color(l.ink.opacity(0.10))
            .map(|d| if narrow { d.flex().flex_col().gap(px(8.0)).child(head).child(buttons) } else { d.child(head.child(buttons)) });
        Some(rise("phone-offer", card, cx))
    }
    /// One-click recovery card over the composer when an outbound peer link is missing, expired or needs higher access.
    fn peer_card(&mut self, wide: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let prompt = self.peers.prompt()?;
        let l = Look::of(cx);
        let narrow = wide > 0.0 && wide < 560.0;
        let (title, note, accept, open_settings) = match prompt.reason {
            Reason::LinkMissing => (
                tf!("«{name}» ya no está enlazado", name = prompt.peer_name),
                t!("Abre Acceso remoto para volver a emparejar este equipo.").to_owned(),
                t!("Abrir ajustes"),
                true,
            ),
            Reason::LinkExpired => (
                tf!("Caducó el acceso en «{name}»", name = prompt.peer_name),
                t!("Pide a ese equipo que muestre la tarjeta de renovación en un clic.").to_owned(),
                t!("Pedir renovación"),
                false,
            ),
            Reason::LinkAccess => {
                let risk = t!("Pedir acceso total permite a los agentes de este equipo actuar como tú en el otro.");
                (
                    tf!("Falta permiso en «{name}»", name = prompt.peer_name),
                    if prompt.needed == Some(Access::All) { format!("{} · {risk}", prompt.detail) } else { prompt.detail.clone() },
                    t!("Pedir permiso"),
                    false,
                )
            }
            _ => return None,
        };
        let no = button("peer-offer-no", t!("Ahora no"), false, cx).on_click(cx.listener(|room, _, _, cx| {
            room.peers.dismiss_prompt();
            cx.notify();
        })).into_any_element();
        let peer_id = prompt.peer_id.clone();
        let want = prompt.needed.unwrap_or(Access::Write);
        let yes = button("peer-offer-yes", accept, true, cx).on_click(cx.listener(move |room, _, window, cx| {
            if open_settings {
                room.peers.dismiss_prompt();
                room.configure(Some(Page::Phone), window, cx);
                return;
            }
            let peers = room.peers.clone();
            let id = peer_id.clone();
            let task = cx.background_executor().spawn(async move { peers.request_access(&id, want, "").map_err(|f| f.error) });
            cx.spawn_in(window, async move |room, cx| {
                let res = task.await;
                let _ = room.update_in(cx, |room, _, cx| {
                    if res.is_ok() { room.body.chimes.play(Chime::Allow); }
                    room.say(res, cx);
                });
            }).detach();
        })).into_any_element();
        let tile = div().size(px(36.0)).flex_none().flex().items_center().justify_center().rounded(corner::ROW).bg(l.ink.opacity(0.07)).child(glyph("laptop", 20.0, l.ink));
        let words = div().flex_1().min_w_0().flex().flex_col()
            .child(div().text_size(text::BODY).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(title))
            .child(div().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(note));
        let buttons = div().flex_none().flex().items_center().justify_end().gap(px(6.0)).child(no).child(yes);
        let head = div().flex().items_center().gap(px(10.0)).min_w_0().child(tile).child(words);
        let card = div().p(px(10.0)).rounded(corner::PANEL).bg(crate::scenery::field(0.06, cx)).border_1().border_color(l.ink.opacity(0.10))
            .map(|d| if narrow { d.flex().flex_col().gap(px(8.0)).child(head).child(buttons) } else { d.child(head.child(buttons)) });
        Some(rise("peer-offer", card, cx))
    }
    /// The server of the user's own that joins the two from different networks (`relay/`).
    fn relay_row(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let field = self.parts.sides.nav.relay.clone()?;
        let (server, afar) = (self.remote.relay(), self.remote.relayed());
        let note = match afar {
            None => t!("Sin la misma red ni Tailscale, a través de tu propio relevo en Cloudflare. Solo pasa datos cifrados que no puede leer.").to_owned(),
            Some(true) => tf!("Listo en {}. El teléfono llega desde cualquier red.", server),
            // The line says nothing when it opens: it is looked at while it is not there.
            Some(false) => { crate::scenery::beat::again("relay".into(), 1.0, window, cx); tf!("Conectando con {}… Si no responde, comprueba que tu sala está en su lista.", server) }
        };
        let room = self.remote.room();
        let copy = room.map(|room| kit::button("copy-room", t!("Copiar la sala"), false, cx).on_click(move |_, _, cx| crate::shortcuts::copy(room.clone(), cx)));
        let control = div().flex().items_center().gap(px(6.0)).children(copy);
        let control = if server.is_empty() {
            let empty = field.read(cx).value().trim().is_empty();
            control.child(kit::field(&field, 170.0, cx)).child(kit::button("save-relay", t!("Guardar"), false, cx).when(empty, |b| b.opacity(0.4)).on_click(cx.listener(|room, _, _, cx| room.save_relay(cx))))
        } else {
            control.child(kit::button("drop-relay", t!("Revocar"), true, cx).on_click(cx.listener(|room, _, _, cx| { let done = room.remote.set_relay(""); room.say(done, cx); })))
        };
        Some(kit::row(t!("Fuera de casa"), note, None, Some(control.into_any_element()), self.lit("Fuera de casa"), cx))
    }
    pub fn save_relay(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.parts.sides.nav.relay.as_ref().map(|f| f.read(cx).value().to_string()).filter(|t| !t.trim().is_empty()) else { return };
        let done = self.remote.set_relay(&text);
        self.say(done, cx);
    }
}
/// Whether it is here, and until when it may come in.
fn state(p: &Device, here: bool) -> String {
    let mut details = vec![];
    if p.kind == DeviceKind::Computer {
        details.push(t!("Ordenador").to_owned());
    }
    details.push(connection(p, here));
    let stamp = |at: u64| Local.timestamp_opt(at as i64, 0).single().filter(|_| at > 0);
    if let Some(seen) = stamp(p.seen).filter(|_| !here) {
        details.push(tf!("Última conexión {}", seen.format("%d/%m/%Y %H:%M").to_string()));
    }
    if let Some(on) = p.notices {
        details.push(if on { t!("Avisos activados") } else { t!("Avisos desactivados") }.to_owned());
    }
    if let Some(since) = stamp(p.since) {
        details.push(tf!("Vinculado el {}", since.format("%d/%m/%Y").to_string()));
    }
    details.join(" · ")
}
fn connection(p: &Device, here: bool) -> String {
    let now = bruh_link::now();
    if p.over(now) { return t!("Caducado").into(); }
    let place = if here { t!("Conectado") } else { t!("Lejos") };
    let Some(until) = p.until.and_then(|at| Local.timestamp_opt(at as i64, 0).single()) else { return place.into() };
    let date = bruh_lang::day_month(until.day(), until.month());
    let time = format!("{}:{:02}", until.hour(), until.minute());
    if p.expiring(now) {
        return tf!("{place} · Por caducar ({date}, {time})", place = place, date = date, time = time);
    }
    tf!("{place} · Hasta el {date}, {time}", place = place, date = date, time = time)
}
/// Traffic-light health dot for a paired phone or the Acceso remoto sidebar item.
pub(in crate::room::settings) fn health_dot(health: Health, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    let color = match health {
        Health::Online => l.good,
        Health::Idle => l.soft.opacity(0.45),
        Health::Expiring => l.wait,
        Health::Expired => l.bad,
    };
    div().size(px(8.0)).flex_none().rounded_full().bg(color).into_any_element()
}
/// What it may do. The computer is who keeps to it: the phone is only told no.
fn access(n: usize, p: &Device, cx: &mut Context<Room>) -> Stateful<Div> {
    let (me, id, now) = (cx.entity().downgrade(), p.id.clone(), p.access);
    let words = ACCESS.iter().find(|a| a.0 == now).map(|a| bruh_lang::tr(a.1)).unwrap_or_default();
    menu::trigger(("phone-access", n), true, move |_, _| ACCESS.iter().map(|&(access, title, note)| {
        let (me, id) = (me.clone(), id.clone());
        Entry::row(bruh_lang::tr(title), move |_, cx| { let _ = me.update(cx, |room, cx| { let done = room.remote.limit(&id, |p| p.access = access); room.say(done, cx); }); }).note(bruh_lang::tr(note)).on(access == now)
    }).collect(), kit::chosen("phone-access", words.into(), cx))
}
/// For how long. Choosing the same again counts from now, which is how one that ran out comes back.
fn lent(n: usize, p: &Device, cx: &mut Context<Room>) -> Stateful<Div> {
    let (me, id, now) = (cx.entity().downgrade(), p.id.clone(), p.days);
    let words = DAYS.iter().find(|d| d.0 == now).map(|d| bruh_lang::tr(d.1)).unwrap_or_default();
    menu::trigger(("phone-days", n), true, move |_, _| DAYS.iter().map(|&(days, title)| {
        let (me, id) = (me.clone(), id.clone());
        Entry::row(bruh_lang::tr(title), move |_, cx| { let _ = me.update(cx, |room, cx| { let done = room.remote.limit(&id, |p| p.lend(days)); room.say(done, cx); }); }).on(days == now)
    }).collect(), kit::chosen("phone-days", words.into(), cx))
}
