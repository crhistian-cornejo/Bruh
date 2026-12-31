//! What agents may see and use of this computer: its apps, the browser and the window in front. The system permissions belong to the user; these are narrower limits.
use super::{kit, *};
use crate::typing::menu::{self, Entry};
use bruh_hands::computer::PROTECTED;

impl Room {
    pub(super) fn computer_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let hands = self.body.hands.clone();
        let policy = hands.computer().clone();
        let allow = kit::switch("computer-control", policy.enabled(), window, cx, |room, on, _, cx| {
            let saved = room.body.hands.computer().enable(on);
            room.say(saved, cx);
        });
        let first = kit::row(t!("Permitir el control del ordenador"), t!("Los agentes pueden leer ventanas, hacer clic y escribir en tus aplicaciones."), None, Some(allow), self.lit("Permitir el control del ordenador"), cx);
        let me = cx.entity().downgrade();
        let add = menu::trigger("block-app", true, move |_, _| {
            let mut apps = hands.installed();
            apps.retain(|a| !a.id.is_empty() && !bruh_hands::discretion::own(&a.id) && !hands.computer().excluded(&a.id));
            apps.sort_by_cached_key(|a| a.name.to_lowercase());
            if apps.is_empty() { return vec![Entry::header(t!("No hay más aplicaciones disponibles."))]; }
            apps.into_iter().map(|app| {
                let me = me.clone();
                Entry::row(app.name.clone(), move |_, cx| {
                    let _ = me.update(cx, |room, cx| {
                        let saved = room.body.hands.computer().block(&app.id, &app.name);
                        room.say(saved, cx);
                    });
                })
            }).collect()
        }, kit::chosen("computer-add", t!("Añadir").into(), cx));
        let mut rows = vec![];
        for &(id, name) in PROTECTED {
            let art = kit::tile(if id.contains("keychain") { "key" } else { "lock" }, cx);
            rows.push(kit::row(bruh_lang::tr(name), "", Some(art.into_any_element()), None, false, cx));
        }
        for (n, (id, name)) in policy.blocked().into_iter().enumerate() {
            let remove = kit::button(("unblock-app", n), t!("Quitar"), false, cx).on_click(cx.listener(move |room, _, _, cx| {
                let saved = room.body.hands.computer().unblock(&id);
                room.say(saved, cx);
            }));
            let art = crate::links::app_icon(&name.to_lowercase(), cx)
                .map(|image| img(ImageSource::Image(image)).size(px(22.0)).into_any_element())
                .unwrap_or_else(|| kit::tile("app-window", cx).into_any_element());
            rows.push(kit::row(name, "", Some(art), Some(remove.into_any_element()), false, cx));
        }
        let [web, sites, browsers] = self.browser_settings(window, cx);
        let capture = self.hotkey_row(crate::hotkeys::Act::Capture, cx);
        let mut access = vec![first, web];
        if cfg!(target_os = "macos") {
            // Given in «Permisos», with the rest of them: here, only whether one is missing.
            let given = self.body.hands.grants().iter().all(|g| g.has);
            let control = if given { kit::done(t!("Autorizado"), cx) } else { kit::button("screen-grants", t!("Abrir"), false, cx).on_click(cx.listener(|room, _, _, cx| room.find_setting("Permisos de macOS", Page::Trust, cx))).into_any_element() };
            access.push(kit::row(t!("Permisos de macOS"), t!("Accesibilidad y grabación de pantalla."), None, Some(control), false, cx));
        }
        vec![
            kit::group("", None, access, "", cx).into_any_element(),
            kit::group(t!("Pantalla"), None, vec![capture], t!("Añade una captura al borrador del chat. Tú decides cuándo enviarla."), cx).into_any_element(),
            sites,
            kit::group(t!("Aplicaciones bloqueadas"), Some(add.into_any_element()), rows, t!("Los agentes no pueden ver ni controlar estas aplicaciones. Los gestores de contraseñas siempre están protegidos."), cx).into_any_element(),
            browsers,
        ]
    }
}
