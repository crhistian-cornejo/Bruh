//! Ajustes › Compañía, as `CompanionSettings.swift`.
use super::kit;
use crate::{life::company, room::Room};
use bruh_system::companion::{Companion, Eye, Pace};
use gpui::{prelude::*, *};


impl Room {
    pub(super) fn companion(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(company::View { on, eye, pace, status, looking, sent, muted }) = company::view(self) else { return vec![] };
        let screen = self.body.hands.grants().into_iter().find(|g| g.grant == bruh_hands::Grant::Screen);
        let has = screen.as_ref().is_none_or(|g| g.has);
        let errors = kit::switch("companion", on, window, cx, |room, on, window, cx| company::enable(room, on, window, cx));
        // On Windows there is no model of the computer: only Claude is offered.
        let eyes: Vec<Eye> = Eye::ALL.into_iter().filter(|e| !cfg!(windows) || *e == Eye::Haiku).collect();
        let help = if eye == Eye::Haiku { tf!("{help} Hoy, {sent} de {limit}.", help = bruh_lang::tr(eye.help()), sent = sent, limit = Companion::LIMIT) } else { bruh_lang::tr(eye.help()).to_owned() };
        let eye = kit::menu("companion.eye", "companion.eye", eyes.iter().map(|e| (e.title().into(), e.title().into())).collect(), eye.title().into(), cx, |room, _, title, _| {
            if let Some(eye) = Eye::ALL.into_iter().find(|e| e.title() == title) { company::set_eye(room, eye); }
        });
        let pace = kit::menu("companion.pace", "companion.pace", Pace::ALL.iter().map(|p| (p.title().into(), p.title().into())).collect(), pace.title().into(), cx, |room, _, title, _| {
            if let Some(pace) = Pace::ALL.into_iter().find(|p| p.title() == title) { company::set_pace(room, pace); }
        });
        let aloud = self.kept("companionVoice", false, window, cx);
        let button = kit::button("review-now", if looking { t!("Revisando…") } else { t!("Revisar ahora") }, false, cx);
        let button = if looking || !has { button.opacity(0.4).into_any_element() } else { button.on_click(cx.listener(|room, _, window, cx| company::look(room, window, cx))).into_any_element() };
        // What only matters while it watches steps back while it does not. The model stays: «Revisar ahora» uses it too.
        let quiet = |control: AnyElement| div().when(!on, |d| d.opacity(0.45)).child(control).into_any_element();
        let mut out = vec![kit::group("", None, vec![
            kit::row(t!("Avisar de errores en pantalla"), t!("Mira la ventana activa y avisa solo si sabe cómo resolverlo."), None, Some(errors), self.lit("Avisar de errores en pantalla"), cx),
            kit::row(t!("Ventana activa"), status, None, Some(button), self.lit("Ventana activa"), cx)], "", cx).into_any_element(),
        kit::group(t!("Cómo revisa"), None, vec![
            kit::row(t!("Modelo que mira"), help, None, Some(eye), self.lit("Modelo que mira"), cx),
            kit::row(t!("Cada cuánto revisa"), t!("Espera a que dejes de escribir."), None, Some(quiet(pace)), self.lit("Cada cuánto revisa"), cx),
            kit::row(t!("Leer avisos en voz alta"), "", None, Some(quiet(aloud)), self.lit("Leer avisos en voz alta"), cx)], "", cx).into_any_element()];
        let mut privacy: Vec<AnyElement> = screen.filter(|_| cfg!(target_os = "macos")).map(|need| {
            let grant = need.grant;
            let control = if need.has { kit::done(t!("Autorizado"), cx) } else { kit::button("screen", t!("Autorizar…"), false, cx).on_click(cx.listener(move |room, _, _, cx| { room.body.hands.request(grant); cx.notify(); })).into_any_element() };
            kit::row(t!("Grabación de pantalla"), t!("No guarda imágenes."), None, Some(control), false, cx).into_any_element()
        }).into_iter().collect();
        for (at, (bundle, name)) in muted.into_iter().enumerate() {
            let again = kit::button(("unmute", at), t!("Volver a mirar"), false, cx).on_click(cx.listener(move |room, _, _, cx| { company::unmute(room, &bundle); cx.notify(); })).into_any_element();
            privacy.push(kit::row(name, t!("No la mira."), None, Some(again), false, cx).into_any_element());
        }
        out.push(kit::group(t!("Privacidad"), None, privacy, t!("No mira gestores de contraseñas, ventanas privadas, bancos ni pagos que reconozca por su título. Con Claude Haiku tampoco mira correo, mensajes, notas ni fotos."), cx).into_any_element());
        out
    }
}
