//! Where an automation tells what it found, and what happens with the computer closed (`AddressRow`, `AwakeGroup`, `CloudGroup`). Nothing is read or sent on the thread of the window.
use super::super::{kit, *};
use super::cloud;
use bruh_system::{awake, courier::{self, Way}, daily};
use futures::channel::oneshot;

#[derive(Default)]
pub struct Places {
    address_said: String, sending: bool,
    /// The field to empty at the next drawing, which is when it can be.
    clear: bool,
    lid: bool, asking: bool, warning: bool, lid_said: String,
    spots: cloud::Spots, looking: bool, cloud_said: String,
    /// What is on this computer was already asked for.
    read: bool,
}
impl Places {
    /// Leaving the page: what was said goes with it.
    pub fn leave(&mut self) { *self = Places::default(); }
}
/// Runs it on a thread of its own: some of these wait for minutes.
fn aside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> oneshot::Receiver<T> {
    let (done, said) = oneshot::channel();
    std::thread::spawn(move || { let _ = done.send(work()); });
    said
}

impl Room {
    fn places_mut(&mut self) -> &mut Places { &mut self.parts.sides.nav.auto.places }
    pub(super) fn look_around(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.places_mut().read, true) { return; }
        let desk = self.desk.clone();
        let asked = aside(move || (awake::lid(), desk.spots()));
        cx.spawn(async move |this, cx| if let Ok((lid, spots)) = asked.await {
            let _ = this.update(cx, |room, cx| { let p = room.places_mut(); (p.lid, p.spots) = (lid, spots); cx.notify(); });
        }).detach();
    }

    /// What all of them share: where they write to, and what happens when nobody is at the computer.
    pub(super) fn places(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mac = cfg!(target_os = "macos");
        let mut out = vec![];
        if mac { let row = self.address_row(t!("Mensajes"), window, cx); out.push(kit::group(t!("Avisos"), None, vec![row], "", cx).into_any_element()); }
        let mut rows = vec![];

        let awake = kit::switch("awake", self.body.awake.on(), window, cx, |room, on, _, _| { room.body.awake.turn(on); room.keep_reachable(); });
        let p = &self.parts.sides.nav.auto.places;
        let (lid, asking, warning) = (p.lid, p.asking, p.warning);
        let note: String = if !p.lid_said.is_empty() { p.lid_said.clone() }
            else if warning { if mac { t!("Vale para todo el sistema y también con batería: gasta y se calienta dentro de una mochila. macOS te pedirá la contraseña y sigue así hasta que lo apagues aquí.") } else { t!("Vale para el plan de energía, con el cargador puesto: se calienta dentro de una mochila. Sigue así hasta que lo apagues aquí.") }.into() }
            else if lid { if mac { t!("Activado. La Mac no duerme ni cerrada, tampoco con batería. Apágalo antes de guardarla.") } else { t!("Activado. El PC no duerme con la tapa cerrada. Apágalo antes de guardarlo.") }.into() }
            else if mac { t!("Al cerrarla, la Mac duerme y nada se ejecuta. Es mejor usar la nube.").into() } else { t!("Al cerrarla, el PC duerme y nada se ejecuta. Es mejor usar la nube.").into() };
        let turn = if warning {
            div().flex().items_center().gap(px(6.0))
                .child(kit::button("lid-no", t!("No"), false, cx).on_click(cx.listener(|room, _, _, cx| { room.places_mut().warning = false; cx.notify(); })))
                .child(kit::button("lid-yes", t!("Activar"), false, cx).on_click(cx.listener(|room, _, _, cx| { room.places_mut().warning = false; room.change_lid(true, cx); })))
                .into_any_element()
        } else {
            kit::button("lid", if asking { t!("Esperando…") } else if lid { t!("Desactivar") } else { t!("Activar…") }, false, cx).when(asking, |b| b.opacity(0.4)).on_click(cx.listener(|room, _, _, cx| room.turn_lid(cx))).into_any_element()
        };
        let keep = if mac { t!("Con el cargador puesto, si hay automatizaciones activas o el teléfono está encendido. La pantalla sí se apaga.") } else { t!("Con el cargador puesto, si hay automatizaciones activas o el teléfono está encendido. La pantalla sí se apaga.") };
        rows.push(kit::row(if mac { t!("Mantener la Mac despierta") } else { t!("Mantener el PC despierto") }, keep, None, Some(awake), self.lit("Mantener la Mac despierta"), cx));
        rows.push(kit::row(t!("Seguir con la tapa cerrada"), note, None, Some(turn), self.lit("Seguir con la tapa cerrada"), cx));
        rows.push(self.cloud_row(cx));
        out.push(kit::group(t!("Cuando no estás"), None, rows, "", cx).into_any_element());
        out
    }

    /// The number it writes to: here, and inside the form while there is none.
    pub(super) fn address_row(&mut self, title: &'static str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.ensure_address_fields(window, cx);
        let Some(number) = self.parts.sides.nav.number.clone() else { return div().into_any_element() };
        if std::mem::take(&mut self.places_mut().clear) { number.update(cx, |f, cx| f.set_value("", window, cx)); }
        let saved = self.body.courier.address();
        let p = &self.parts.sides.nav.auto.places;
        let note: String = if !p.address_said.is_empty() { p.address_said.clone() }
            else if saved.is_empty() { t!("Tu número o el correo de tu cuenta de Apple. Sale de la app Mensajes de esta Mac.").into() }
            else { tf!("Envía a {saved}. Como te escribes a ti mismo, Mensajes muestra cada aviso dos veces: enviado y recibido.", saved = saved) };
        let sending = p.sending;
        let control = if saved.is_empty() {
            let empty = number.read(cx).value().is_empty();
            div().flex().items_center().gap(px(6.0)).child(kit::field(&number, 150.0, cx)).child(kit::button("save-messages", t!("Guardar"), false, cx).when(empty, |b| b.opacity(0.4)).on_click(cx.listener(|room, _, _, cx| room.save_messages(cx))))
        } else {
            div().flex().items_center().gap(px(6.0))
                .child(kit::button("test-messages", if sending { t!("Enviando…") } else { t!("Enviar prueba") }, false, cx).when(sending, |b| b.opacity(0.4)).on_click(cx.listener(|room, _, _, cx| room.test_messages(cx))))
                .child(kit::button("drop-messages", t!("Quitar"), true, cx).on_click(cx.listener(|room, _, _, cx| { room.body.courier.set_address(""); room.places_mut().address_said.clear(); cx.notify(); })))
        };
        kit::row(title, note, None, Some(control.into_any_element()), self.lit("Mensajes"), cx)
    }
    pub fn save_messages(&mut self, cx: &mut Context<Self>) {
        let Some(number) = &self.parts.sides.nav.number else { return };
        let text = number.read(cx).value().to_string();
        if text.is_empty() { return; }
        match courier::clean(&text, &daily::region()) {
            Some(good) => { self.body.courier.set_address(&good); let p = self.places_mut(); p.address_said.clear(); p.clear = true; }
            None => self.places_mut().address_said = t!("Escribe un número con su país, como +34 600 000 000, o el correo de tu cuenta de Apple.").into(),
        }
        cx.notify();
    }
    fn test_messages(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.places_mut().sending, true) { return; }
        self.places_mut().address_said.clear();
        let courier = self.body.courier.clone();
        let sent = aside(move || courier.send(t!("Prueba de Bruh: los avisos de tus automatizaciones llegarán aquí."), Way::Messages));
        cx.spawn(async move |this, cx| if let Ok(sent) = sent.await {
            let _ = this.update(cx, |room, cx| {
                let p = room.places_mut();
                p.sending = false;
                p.address_said = match sent { Ok(()) => t!("Mensajes lo aceptó. Mira si llegó y si sonó: como sale de tu propia cuenta, el iPhone puede no sonar, y lo verás dos veces, enviado y recibido.").into(), Err(why) => why };
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    /// Off at once; on only after the user read what it does.
    pub fn turn_lid(&mut self, cx: &mut Context<Self>) {
        let p = self.places_mut();
        if p.asking { return; }
        if p.lid { return self.change_lid(false, cx); }
        p.lid_said.clear();
        p.warning = true;
        cx.notify();
    }
    fn change_lid(&mut self, on: bool, cx: &mut Context<Self>) {
        let p = self.places_mut();
        (p.asking, p.lid_said) = (true, String::new());
        let asked = aside(move || awake::set_lid(on).map_err(|why| (why, awake::lid())));
        cx.spawn(async move |this, cx| if let Ok(said) = asked.await {
            let _ = this.update(cx, |room, cx| {
                let p = room.places_mut();
                p.asking = false;
                let (now, why) = match said { Ok(now) => (now, None), Err((why, now)) => (now, Some(why)) };
                p.lid = now;
                if now != on { p.lid_said = if cfg!(windows) { why.unwrap_or_else(|| t!("No cambió: este PC no lo permite.").into()) } else { t!("No cambió: macOS no aceptó la contraseña o este Mac no lo permite.").into() }; }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn cloud_row(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = &self.parts.sides.nav.auto.places;
        let (spots, looking, said) = (p.spots.clone(), p.looking, p.cloud_said.clone());
        let found = (!spots.all.is_empty()).then(|| {
            let options = spots.all.iter().map(|s| (s.id.clone().into(), s.name.clone().into())).collect();
            kit::menu("cloud-spot", "cloud-spot", options, spots.spot().into(), cx, |room, _, id, _| { room.desk.choose_spot(id); room.places_mut().spots.chosen = id.into(); })
        });
        let find = div().flex().items_center().gap(px(6.0)).children(found)
            .child(kit::button("cloud", if looking { t!("Buscando…") } else if spots.all.is_empty() { t!("Buscar") } else { t!("Actualizar") }, false, cx).when(looking, |b| b.opacity(0.4)).on_click(cx.listener(|room, _, _, cx| room.find_cloud(cx))))
            .into_any_element();
        let note = if !said.is_empty() { said } else { t!("Donde corren las tareas programadas de tu cuenta de Claude.").into() };
        kit::row(t!("Entorno en la nube"), note, None, Some(find), self.lit("Entorno en la nube"), cx)
    }
    pub fn find_cloud(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.places_mut().looking, true) { return; }
        self.places_mut().cloud_said.clear();
        let desk = self.desk.clone();
        let asked = aside(move || desk.find_spots().map(|()| desk.spots()));
        cx.spawn(async move |this, cx| if let Ok(found) = asked.await {
            let _ = this.update(cx, |room, cx| {
                let p = room.places_mut();
                p.looking = false;
                match found { Ok(spots) => p.spots = spots, Err(why) => p.cloud_said = why }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }
}
