//! «Cuentas» (`AccountSettings.swift`): who the user is and each client, installed and signed in or what to do about it.
use super::{kit, *};
use crate::speech::brand;
use bruh_core::model::Client;

impl Room {
    pub(super) fn accounts(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = Look::of(cx);
        let owner = crate::owner::name();
        let head = div().flex().items_center().gap(px(14.0)).px(px(12.0)).child(kit::owner(56.0, cx))
            .child(div().flex().flex_col().gap(px(3.0)).child(div().text_size(px(17.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child(owner)).child(div().text_size(px(12.0)).line_height(px(14.0)).text_color(l.soft).child(if cfg!(windows) { t!("El nombre y la foto son los de tu cuenta de Windows, y no salen de este PC.") } else { t!("El nombre y la foto son los de tu Mac, y no salen de él.") })));
        // Those that are here go first; the others wait under them, so as not to stand between the ones in use.
        let (mut rows, mut away) = (Vec::new(), Vec::new());
        for client in Client::ALL {
            let words = self.parts.clients.accounts.get(&client).cloned().unwrap_or_else(|| "Pendiente".into());
            let tip = |id: &'static str, words: String, button: crate::feel::Tap| crate::speech::tip(format!("{id} {}", client.command()), words).child(button).into_any_element();
            let control = match words.as_str() {
                "Revisar sesión" | "Sin sesión" => tip("enter", tf!("Entrar en {}", client.name()),
                    kit::button(("enter", client as usize), t!("Iniciar sesión…"), false, cx).on_click(cx.listener(move |room, _, _, cx| crate::clients::sign_in(room, client, cx)))),
                "Sin instalar" => tip("how", t!("Ver instrucciones").into(), kit::button(("how", client as usize), t!("Cómo instalar…"), false, cx).on_click(move |_, _, cx| cx.open_url(client.website()))),
                "Disponible" => kit::done(t!("Disponible"), cx),
                other => {
                    let said = match other { "Pendiente" => t!("Pendiente").to_owned(), "Verificando sesión" => t!("Verificando sesión").to_owned(), _ => words.clone() };
                    div().text_size(px(12.0)).text_color(l.soft).child(said).into_any_element()
                }
            };
            use crate::clients::fresh::{self, Step};
            let fresh = &self.parts.clients.fresh;
            // A newer version goes before the state, which it takes for granted.
            let control = match fresh.steps.get(&client) {
                Some(Step::Waiting) => div().text_size(px(12.0)).text_color(l.soft).child(t!("Al terminar la respuesta")).into_any_element(),
                Some(Step::Updating) => div().text_size(px(12.0)).text_color(l.soft).child(t!("Actualizando…")).into_any_element(),
                step if fresh.of(client).is_some_and(|k| k.newer.is_some()) => kit::button(("fresh", client as usize), if step.is_some() { t!("Reintentar") } else { t!("Actualizar") }, false, cx).on_click(cx.listener(move |room, _, _, cx| fresh::update(room, client, cx))).into_any_element(),
                _ => control,
            };
            let logo = div().size(px(26.0)).flex_none().flex().items_center().justify_center().child(brand::logo(Some(client), 22.0)).into_any_element();
            let row = kit::row(client.name(), crate::clients::fresh::note(self, client), Some(logo), Some(control), self.lit("Sesiones"), cx);
            if words == "Sin instalar" { away.push(row) } else { rows.push(row) }
        }
        let check = crate::speech::tip("verify", t!("Volver a comprobar"))
            .child(kit::button("verify", t!("Verificar"), false, cx).on_click(cx.listener(|room, _, _, cx| { crate::clients::refresh(room, cx); crate::clients::load_skills(room, true, cx); crate::clients::fresh::look(room, cx); cx.notify(); }))).into_any_element();
        let mut all = vec![head.into_any_element(), kit::group(t!("Sesiones"), Some(check), rows, t!("Escribe /comando en el chat para elegir una. En automático responde GPT-6.3 Astra y, si no tiene cupo, Claude Fable."), cx).into_any_element(), self.more_accounts(window, cx)];
        if !away.is_empty() { all.push(kit::group(t!("Sin instalar"), None, away, "", cx).into_any_element()); }
        all
    }
}
