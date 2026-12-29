//! The phone that can follow the agents. Only here: the Swift has no phone, so it goes after what it does have.
use super::super::{kit, *};
use crate::typing::menu::{self, Entry};
use bruh_link::{Device, words::Access};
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
        for (n, (p, here)) in self.remote.devices().into_iter().enumerate() {
            let id = p.id.clone();
            let drop = kit::button(("phone", n), t!("Revocar"), true, cx).on_click(cx.listener(move |room, _, _, cx| { let done = room.remote.remove(&id); room.say(done, cx); }));
            let controls = div().flex().items_center().gap(px(6.0)).child(access(n, &p, cx)).child(lent(n, &p, cx)).child(drop).into_any_element();
            let note = state(&p, here);
            rows.push(kit::row(p.name, note, None, Some(controls), false, cx));
        }
        if rows.is_empty() {
            rows.push(kit::row(t!("No hay dispositivos vinculados"), "", None, None, false, cx));
        }
        groups.push(kit::group(t!("Dispositivos vinculados"), add, rows, "", cx).into_any_element());
        groups
    }
    /// What is asked of the user when a phone has just been paired: it starts without approving, and one click lets it.
    fn phone_offer(&mut self, cx: &mut Context<Self>) -> Option<(String, &'static str, [AnyElement; 2])> {
        let phone = self.remote.offered()?;
        let answer = |yes: bool| { let id = phone.id.clone(); move |room: &mut Room, _: &ClickEvent, _: &mut Window, cx: &mut Context<Room>| {
            let done = room.remote.answer_offer(&id, yes);
            if yes && done.is_ok() { room.body.chimes.play(Chime::Allow); }
            room.say(done, cx);
        } };
        let no = button("phone-offer-no", t!("Ahora no"), false, cx).on_click(cx.listener(answer(false))).into_any_element();
        let yes = button("phone-offer-yes", t!("Permitir"), true, cx).on_click(cx.listener(answer(true))).into_any_element();
        Some((tf!("¿Permitir que «{name}» apruebe permisos?", name = phone.name), t!("Ya puede leer y escribir. Con esto también cambia ajustes y agentes."), [no, yes]))
    }
    /// The same over the field, for who has left the settings by the time the phone pairs. `wide` is what the field measures.
    pub(in crate::room) fn phone_card(&mut self, wide: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (title, note, [no, yes]) = self.phone_offer(cx)?;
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
    let mut details = vec![connection(p, here)];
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
    if p.over(bruh_link::now()) { return t!("Caducado. Elige un plazo para renovarlo.").into(); }
    let place = if here { t!("Conectado") } else { t!("Lejos") };
    let Some(until) = p.until.and_then(|at| Local.timestamp_opt(at as i64, 0).single()) else { return place.into() };
    tf!("{place} · Hasta el {date}, {time}", place = place, date = bruh_lang::day_month(until.day(), until.month()), time = format!("{}:{:02}", until.hour(), until.minute()))
}
/// What it may do. The computer is who keeps to it: the phone is only told no.
fn access(n: usize, p: &Device, cx: &mut Context<Room>) -> Stateful<Div> {
    let (me, id, now) = (cx.entity().downgrade(), p.id.clone(), p.access);
    let words = ACCESS.iter().find(|a| a.0 == now).map(|a| bruh_lang::tr(a.1)).unwrap_or_default();
    menu::trigger(("phone-access", n), true, move |_, _| ACCESS.iter().map(|&(access, title, note)| {
        let (me, id) = (me.clone(), id.clone());
        Entry::row(bruh_lang::tr(title), move |_, cx| { let _ = me.update(cx, |room, cx| { let done = room.remote.limit(&id, |p| p.access = access); room.say(done, cx); }); }).note(bruh_lang::tr(note)).on(access == now)
    }).collect(), kit::chosen("phone-access", words.into(), Look::of(cx)))
}
/// For how long. Choosing the same again counts from now, which is how one that ran out comes back.
fn lent(n: usize, p: &Device, cx: &mut Context<Room>) -> Stateful<Div> {
    let (me, id, now) = (cx.entity().downgrade(), p.id.clone(), p.days);
    let words = DAYS.iter().find(|d| d.0 == now).map(|d| bruh_lang::tr(d.1)).unwrap_or_default();
    menu::trigger(("phone-days", n), true, move |_, _| DAYS.iter().map(|&(days, title)| {
        let (me, id) = (me.clone(), id.clone());
        Entry::row(bruh_lang::tr(title), move |_, cx| { let _ = me.update(cx, |room, cx| { let done = room.remote.limit(&id, |p| p.lend(days)); room.say(done, cx); }); }).on(days == now)
    }).collect(), kit::chosen("phone-days", words.into(), Look::of(cx)))
}
