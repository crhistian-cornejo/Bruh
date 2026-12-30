//! What Bruh is connected to, and the skills he can use (`ConnectorSettings.swift`).
use super::{kit, *};
use bruh_system::perplexity::{Account, CHOICE};
use std::sync::Arc;

impl Room {
    pub(super) fn connectors(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = Look::of(cx);
        // Asked again when it is looked at after a while; the lookup itself keeps the pace.
        self.desk.connections.refresh(false);
        let said = self.desk.connections.said();
        let flow = self.body.prefs.on("flow", false);
        let toggle = self.kept("flow", false, window, cx);
        let control = div().flex().items_center().gap(px(8.0)).when(flow, |d| d.child(kit::button("check-flow", t!("Comprobar"), false, cx).on_click(cx.listener(|room, _, _, cx| room.check_flow(cx))))).child(toggle).into_any_element();
        let said_flow = self.parts.canvas.flow.clone().filter(|_| flow);
        let note: String = if let Some(said) = said_flow { if said.is_empty() { t!("Comprobando…").into() } else { said } } else if flow { t!("Activado. Elígelo con el botón + del mensaje, o en el lienzo.").into() } else { t!("Imágenes y vídeos con tu cuenta de Google. Google no ofrece una vía oficial, así que puede dejar de funcionar.").into() };
        static FLOW: std::sync::OnceLock<Arc<Image>> = std::sync::OnceLock::new();
        let flow_logo = FLOW.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!("../../../assets/services/Google Flow.png").to_vec()))).clone();
        let art = img(flow_logo).size(px(26.0)).flex_none().rounded(px(6.0)).into_any_element();

        let small = |words: String| div().text_size(px(12.0)).text_color(l.soft).child(words).into_any_element();
        let linked: Vec<AnyElement> = said.connectors.iter().filter(|c| !c.is_own()).map(|c| {
            let whose = if c.claude_only() { t!("Solo en Claude") } else if c.server() { t!("Servidor de Codex") } else { "" };
            div().w_full().min_h(px(56.0)).px(px(16.0)).py(px(12.0)).flex().items_center().gap(px(12.0)).rounded(px(12.0)).bg(l.ink.opacity(0.035)).child(crate::links::logo(&c.name, 24.0, &l))
                .child(div().min_w_0().flex_1().flex().flex_col().gap(px(2.0)).child(div().truncate().text_size(px(13.0)).line_height(px(16.0)).child(c.name.clone()))
                    .when(!whose.is_empty(), |d| d.child(div().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(whose)))).into_any_element()
        }).collect();
        let update = kit::button("refresh-connectors", if said.loading { t!("Buscando…") } else { t!("Actualizar") }, false, cx).when(said.loading, |b| b.opacity(0.45))
            .on_click(cx.listener(|room, _, _, cx| room.refresh_connectors(cx))).into_any_element();
        let how = if said.error.is_empty() { t!("Se conectan en claude.ai → Ajustes → Conectores, o como apps en ChatGPT.") } else { &said.error };

        // The same ones «/» offers.
        let skills = self.desk.skills().len();
        let count = if self.parts.clients.loading_skills() { t!("Buscando…").into() } else if skills == 1 { t!("1 instalada").into() } else { tf!("{skills} instaladas", skills = skills) };
        let write = if self.parts.clients.skills_failed() { t!("No se pudieron consultar las skills de Codex.") } else { t!("Escribe / en el chat para usar una.") };
        let mut trials = self.perplexity(cx);
        trials.push(kit::row("Google Flow", note, Some(art), Some(control), self.lit("Google Flow"), cx));
        vec![
            if linked.is_empty() { kit::group(t!("Conectados"), Some(update), vec![kit::empty("puzzle", if said.loading { t!("Buscando…") } else { t!("Todavía no hay ninguno") }, "", cx)], how, cx).into_any_element() }
                else { kit::section(t!("Conectados"), Some(update), kit::cards(if kit::column(window, 660.0) < 440.0 { 1 } else { 2 }, linked), how, cx).into_any_element() },
            kit::group("", None, vec![kit::row(t!("Skills"), write, None, Some(small(count)), self.lit("Skills"), cx)], "", cx).into_any_element(),
            // It may stop working any day: it does not go before what does work.
            kit::group(t!("Experimental"), None, trials, "", cx).into_any_element(),
        ]
    }
    /// The user's own Perplexity: its sign-in, what is left of the plan and what answers when nobody says which.
    fn perplexity(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = Look::of(cx);
        let account = self.body.perplexity.clone();
        account.refresh(300.0);
        let (on, waiting, problem) = (account.connected(), account.waiting(), account.problem());
        let standing = account.standing();
        let button = |id: &'static str, words: &'static str, act: fn(&Account), cx: &mut Context<Self>| { let account = account.clone(); kit::button(id, words, false, cx).on_click(cx.listener(move |_, _, _, cx| { act(&account); cx.notify(); })).into_any_element() };
        let control = if waiting { button("perplexity-stop", t!("Cancelar"), Account::cancel, cx) } else if on { button("perplexity-out", t!("Desconectar"), Account::leave, cx) } else { button("perplexity-in", t!("Iniciar sesión"), Account::connect, cx) };
        let note: SharedString = if waiting { t!("Termina en el navegador").into() } else if !problem.is_empty() { problem.into() }
            else if on { t!("Investiga con fuentes y hace tareas en su nube. Cada encargo gasta de tu plan.").into() } else { t!("Con tu cuenta y tu plan, sin claves.").into() };
        let mut rows = vec![kit::row("Perplexity", note, Some(crate::links::logo("Perplexity", 26.0, &l).into_any_element()), Some(control), self.lit("Perplexity"), cx)];
        if on {
            let small = |words: String| div().text_size(px(12.0)).text_color(l.soft).child(words).into_any_element();
            let renews = |at: Option<f64>| bruh_system::usage::renewal(at).map(|r| tf!("Se renueva {r}", r = r)).unwrap_or_default();
            if let Some((used, at)) = standing.included { rows.push(kit::row(t!("Uso incluido"), renews(at), None, Some(small(tf!("{n} % usado", n = used.round()))), false, cx)); }
            if let Some((left, at)) = standing.credits { rows.push(kit::row(t!("Créditos de Perplexity"), renews(at), None, Some(small(bruh_system::perplexity::grouped(left))), false, cx)); }
            if let Some((left, total)) = standing.gift { rows.push(kit::row(t!("Créditos para programas"), t!("Valen desde programas, como Bruh, y no en su web."), None, Some(small(tf!("{a} de {b}", a = bruh_system::perplexity::grouped(left), b = bruh_system::perplexity::grouped(total)))), false, cx)); }
            if standing.read == 0.0 && account.reading() { rows.push(kit::row(t!("Créditos de Perplexity"), "", None, Some(small(t!("Leyendo…").into())), false, cx)); }
            if !standing.models.is_empty() || !standing.modes.is_empty() {
                let kept = self.body.prefs.text(CHOICE);
                let mode = bruh_core::connectors::perplexity::mode;
                let mut options: Vec<(SharedString, SharedString)> = vec![("".into(), t!("Automático").into())];
                options.extend(standing.modes.iter().map(|(m, _)| (m.clone().into(), SharedString::from(mode(m).to_owned()))));
                options.extend(standing.models.iter().map(|m| (m.id.clone().into(), m.label.clone().into())));
                // One that left the plan is not asked for either.
                let now = if options.iter().any(|o| o.0.as_ref() == kept) { kept } else { String::new() };
                let pick = kit::menu("perplexity-model", CHOICE, options, now.into(), cx, |room, key, value, _| room.body.prefs.set(key, value));
                rows.push(kit::row(t!("Modelo de Perplexity"), t!("El que usan los demás modelos cuando le encargan algo."), None, Some(pick), false, cx));
            }
        }
        rows
    }
}
