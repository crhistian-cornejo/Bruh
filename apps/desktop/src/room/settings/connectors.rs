//! What Bruh is connected to, and the skills he can use (`ConnectorSettings.swift`).
use super::{kit, *};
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
        let linked: Vec<AnyElement> = said.connectors.iter().filter(|c| c.id != "local.flow").map(|c| {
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
        vec![
            if linked.is_empty() { kit::group(t!("Conectados"), Some(update), vec![kit::empty("puzzle", if said.loading { t!("Buscando…") } else { t!("Todavía no hay ninguno") }, "", cx)], how, cx).into_any_element() }
                else { kit::section(t!("Conectados"), Some(update), kit::cards(if kit::column(window, 660.0) < 440.0 { 1 } else { 2 }, linked), how, cx).into_any_element() },
            kit::group("", None, vec![kit::row(t!("Skills"), write, None, Some(small(count)), self.lit("Skills"), cx)], "", cx).into_any_element(),
            // It may stop working any day: it does not go before what does work.
            kit::group(t!("Experimental"), None, vec![kit::row("Google Flow", note, Some(art), Some(control), self.lit("Google Flow"), cx)], "", cx).into_any_element(),
        ]
    }
}
