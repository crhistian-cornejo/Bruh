//! Browser access is independent of the user's own browsing.
use super::{kit, *};

impl Room {
    fn block_domain(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.parts.sides.nav.domain_field.as_ref() else { return };
        let input = field.read(cx).value();
        self.parts.sides.nav.domain_error = match bruh_hands::browser::domain(&input) {
            None => Some(t!("Escribe un dominio o una dirección web válida.")),
            Some(site) if !self.body.hands.browser().block(&site, true) => Some(t!("No pude guardar el cambio.")),
            Some(_) => { field.update(cx, |f, cx| f.set_value("", window, cx)); None }
        };
        cx.notify();
    }

    pub(super) fn browser_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.parts.sides.nav.domain_field.is_none() {
            let field = cx.new(|cx| InputState::new(window, cx).placeholder("ejemplo.com"));
            cx.subscribe_in(&field, window, |room, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => room.block_domain(window, cx),
                InputEvent::Change => { room.parts.sides.nav.domain_error = None; cx.notify(); }
                _ => {}
            }).detach();
            self.parts.sides.nav.domain_field = Some(field);
            let hands = self.body.hands.clone();
            let home = self.desk.home.clone();
            let installed = cx.background_executor().spawn(async move {
                let mut found = hands.browsers();
                if bruh_computer::machine::installed() && bruh_computer::machine::prepared(&home) {
                    found.push(("Chromium · Linux".into(), "bruh.linux.chromium".into()));
                }
                found
            });
            cx.spawn(async move |room, cx| {
                let browsers = installed.await;
                let _ = room.update(cx, |room, cx| { room.parts.sides.nav.browsers = browsers; cx.notify(); });
            }).detach();
        }
        let policy = self.body.hands.browser();
        let allow = kit::switch("browser-access", policy.enabled(), window, cx, |room, on, _, cx| {
            if !room.body.hands.browser().enable(on) { room.parts.sides.nav.domain_error = Some(t!("No pude guardar el cambio.")); }
            cx.notify();
        });
        let title = t!("Permitir el uso del navegador");
        let access = kit::row(title, t!("Los agentes pueden leer páginas y controlar pestañas."), None, Some(allow), self.lit("Permitir el uso del navegador"), cx);
        let mut browsers = vec![kit::row(t!("Navegador de Bruh"), t!("Los agentes solo pueden usar páginas de este equipo."), None, None, false, cx)];
        for (name, id) in &self.parts.sides.nav.browsers {
            if !self.body.hands.computer().excluded(id) {
                browsers.push(kit::row(name.clone(), "", None, None, false, cx));
            }
        }
        let permission = if browsers.len() > 1 { t!("Requiere permiso para controlar el ordenador.") } else { "" };
        let field = self.parts.sides.nav.domain_field.as_ref().unwrap();
        let empty = field.read(cx).value().trim().is_empty();
        let add = kit::button("block-site", t!("Añadir"), false, cx).when(empty, |b| b.opacity(0.45))
            .when(!empty, |b| b.on_click(cx.listener(|room, _, window, cx| room.block_domain(window, cx))));
        let mut rows = vec![div().w_full().min_h(px(52.0)).flex().items_center().gap(px(8.0)).px(px(16.0)).child(div().flex_1().min_w_0().child(kit::field(field, 100.0, cx).w_full())).child(add).into_any_element()];
        for (index, site) in policy.blocked().into_iter().enumerate() {
            let key = site.clone();
            let remove = kit::button(("allow-site", index), t!("Quitar"), false, cx).on_click(cx.listener(move |room, _, _, cx| {
                room.parts.sides.nav.domain_error = (!room.body.hands.browser().block(&key, false)).then(|| t!("No pude guardar el cambio."));
                cx.notify();
            })).into_any_element();
            rows.push(kit::row(site, "", None, Some(remove), false, cx));
        }
        if rows.len() == 1 { rows.push(kit::row(t!("No hay sitios bloqueados"), "", None, None, false, cx)); }
        let note = self.parts.sides.nav.domain_error.unwrap_or_else(|| t!("El bloqueo incluye todos los subdominios. Solo se aplica a los agentes."));
        vec![
            kit::group("", None, vec![access], "", cx).into_any_element(),
            kit::group(t!("Navegadores disponibles"), None, browsers, permission, cx).into_any_element(),
            kit::group(t!("Sitios bloqueados"), None, rows, note, cx).into_any_element(),
        ]
    }
}
