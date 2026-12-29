//! «Permisos» (`TrustSettings.swift`): how freely he acts, what was already allowed for good and what the system lets him do.
use super::{kit, *};
use bruh_core::model::Access;
use bruh_hands::Keep;

/// The ones Bruh cannot ask about: they are only opened in the settings of the Mac.
const PANES: [(&str, &str, &str); 5] = [(mark!("Audio del sistema"), mark!("Para bailar con lo que suena."), "ScreenCapture"), (mark!("Reproductores"), mark!("Para manejar Música, Spotify y otras apps."), "Automation"), (mark!("Micrófono"), mark!("Para que me hables."), "Microphone"), (mark!("Reconocimiento de voz"), mark!("Para entender «Hey Bro» y el dictado."), "SpeechRecognition"), (mark!("Acceso total al disco"), mark!("Opcional. Para buscar también en carpetas protegidas."), "AllFiles")];

impl Room {
    pub(super) fn window_grants(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.body.hands.grants().into_iter().map(|need| {
            let grant = need.grant;
            let control = if need.has { kit::done(t!("Autorizado"), cx) } else { kit::button(need.name, t!("Autorizar…"), false, cx).on_click(cx.listener(move |room, _, _, cx| { room.body.hands.request(grant); cx.notify(); })).into_any_element() };
            // This page says more about each than the card that asks for them.
            kit::row(bruh_lang::tr(need.name), if grant == bruh_hands::Grant::Accessibility { t!("Para señalar, pulsar controles y mover ventanas.") } else { t!("Para leer la ventana que tienes delante.") }, None, Some(control), false, cx)
        }).collect()
    }

    pub(super) fn trust(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = Look::of(cx);
        let now = self.level();
        let mark = |symbol: &str, size: f32, color: Hsla| div().size(px(size)).flex_none().flex().items_center().justify_center().child(glyph(symbol, size * 0.68, color)).into_any_element();
        let levels: Vec<AnyElement> = Access::LEVELS.into_iter().enumerate().map(|(n, level)| {
            let on = level == now;
            let full = level == Access::Full;
            let ink = if full { l.bad } else { l.ink };
            let symbol = crate::typing::additions::symbol_of(level);
            kit::choice(("access", n), symbol, bruh_lang::tr(level.name()), tf!("{}.", bruh_lang::tr(level.help())), on, ink, cx)
                .on_click(cx.listener(move |room, _, _, cx| if !on { room.body.chimes.play(Chime::Pick); room.settle_access(level, cx) })).into_any_element()
        }).collect();
        let quick = self.kept("quickPlan", true, window, cx);
        let quick = kit::row(t!("Plan rápido"), t!("Un modelo pequeño planifica las tareas cortas."), None, Some(quick), self.lit("Plan rápido"), cx);
        // Side by side they are compared; where they would be a column of two words, one under the other.
        let across = if kit::column(window, 660.0) < 520.0 { 1 } else { levels.len() };
        let detail = match now { Access::Ask => t!("Con «Siempre» no vuelve a preguntar lo mismo."), Access::Full => t!("Los clientes trabajan sin zona segura."), _ => t!("También pregunta antes de usar sudo y, si en la conversación ya leyó tu correo, antes de ir a internet.") };

        let all = self.body.hands.trust().all();
        let nothing = all.is_empty();
        let mut kept: Vec<AnyElement> = all.into_iter().enumerate().map(|(n, k)| {
            let (title, note, symbol): (SharedString, &str, &str) = match &k {
                Keep::App(app) => (app.clone().into(), t!("Usar el ratón y el teclado."), "app.dashed"),
                Keep::Command(command) => (format!("{command} …").into(), t!("Ejecutar este comando."), "terminal"),
                Keep::Flag(flag) => (match flag.strip_prefix("atajo:") { _ if flag == "clipboard" => t!("Leer lo copiado").into(), Some(name) => tf!("Atajo «{name}»", name = name).into(), None => flag.clone().into() }, "", "checkmark.seal"),
            };
            let forget = crate::speech::tip(format!("forget {n}"), t!("Volver a preguntar")).child(kit::remove(("forget", n), "x", cx)
                .on_click(cx.listener(move |room, _, _, cx| { room.body.hands.trust().forget(&k); cx.notify(); }))).into_any_element();
            kit::row(title, note, Some(mark(symbol, 26.0, l.ink)), Some(forget), false, cx)
        }).collect();
        if nothing { kept.push(kit::empty("shield-check", t!("Nada todavía"), t!("Lo que apruebes con «Siempre» aparecerá aquí."), cx)); }
        let clear = (!nothing).then(|| kit::button("forget-all", t!("Volver a preguntar todo"), true, cx).on_click(cx.listener(|room, _, _, cx| { room.body.hands.trust().clear(); cx.notify(); })).into_any_element());

        let mut out = vec![
            kit::section(t!("Cuánto hace sin preguntar"), None, kit::cards(across, levels), &tf!("Vale para todos los clientes, tus agentes y las llamadas. {detail}", detail = detail), cx).into_any_element(),
            kit::group("", None, vec![quick], "", cx).into_any_element(),
            kit::group(t!("Permitido para siempre"), clear, kept, "", cx).into_any_element(),
        ];
        if cfg!(target_os = "macos") {
            let mut grants = self.window_grants(cx);
            #[cfg(target_os = "macos")]
            {
                use bruh_system::here::{self, Leave};
                let control = match here::leave() {
                    Leave::Given => kit::done(t!("Autorizado"), cx),
                    // macOS asks only once: after a no it is changed in its settings.
                    Leave::Refused => kit::button("place-open", t!("Abrir…"), false, cx).on_click(|_, _, cx| cx.open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_LocationServices")).into_any_element(),
                    Leave::Unasked => kit::button("place-ask", t!("Autorizar…"), false, cx).on_click(cx.listener(|_, _, _, cx| { here::request(); cx.notify(); })).into_any_element(),
                };
                grants.push(kit::row(t!("Ubicación"), t!("Para buscar cerca y trazar rutas."), None, Some(control), false, cx));
            }
            for (name, why, pane) in PANES {
                let open = crate::speech::tip(pane, t!("Ajustes del Sistema")).child(kit::button(pane, t!("Abrir…"), false, cx).on_click(move |_, _, cx| cx.open_url(&format!("x-apple.systempreferences:com.apple.preference.security?Privacy_{pane}")))).into_any_element();
                grants.push(kit::row(bruh_lang::tr(name), bruh_lang::tr(why), None, Some(open), false, cx));
            }
            out.push(kit::group(t!("Permisos de macOS"), None, grants, "", cx).into_any_element());
        }
        out
    }
}
