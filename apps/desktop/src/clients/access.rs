//! How much is done without asking (`Trust.Access`, «Planificar antes») and the explanation full access gets the first time.
use crate::look::{Look, glyph, rise};
use crate::room::Room;
use crate::speech::ask::{asking, small};
use bruh_core::model::Access;
use gpui::{prelude::*, *};

const WARNING: &str = mark!("Bruh y sus agentes harán todo sin preguntarte: ejecutar comandos fuera del proyecto, borrar, enviar mensajes o subir código. Solo preguntará antes de pagar. Puedes cambiarlo aquí cuando quieras.");

impl Room {
    /// The level chosen. While it only plans, the one that will come back after.
    pub(crate) fn level(&self) -> Access {
        let now = self.of(|c| c.access).unwrap_or(self.new.access);
        if !now.looks() { return now; }
        match self.body.hands.trust().access() { bruh_hands::Access::Ask => Access::Ask, bruh_hands::Access::Auto => Access::Auto, bruh_hands::Access::Full => Access::Full }
    }
    /// For every conversation and for the next one.
    fn allow_all(&mut self, access: Access, cx: &mut Context<Self>) {
        self.body.set_access(access);
        self.new.access = access;
        cx.notify();
    }
    /// From the button by the field: full access is explained before the first time.
    pub(crate) fn choose_access(&mut self, access: Access, cx: &mut Context<Self>) {
        if access == Access::Full && !self.body.prefs.on("fullKnown", false) { self.parts.clients.warning = true; cx.notify(); return; }
        self.parts.clients.warning = false;
        self.allow_all(access, cx);
    }
    pub(crate) fn plan_first(&mut self, on: bool, level: Access, cx: &mut Context<Self>) {
        self.allow_all(if on { Access::Plan } else { level }, cx);
    }
    /// From Ajustes › Permisos, where it says what each one does. A plan that is on stays on.
    pub(crate) fn settle_access(&mut self, access: Access, cx: &mut Context<Self>) {
        if self.front().map_or(self.new.access, |c| c.access) != Access::Plan { return self.allow_all(access, cx); }
        let hands = match access { Access::Ask => bruh_hands::Access::Ask, Access::Full => bruh_hands::Access::Full, _ => bruh_hands::Access::Auto };
        self.body.hands.trust().set_access(hands);
        cx.notify();
    }
    fn warned(&mut self, yes: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.parts.clients.warning = false;
        if yes { self.body.prefs.set("fullKnown", true); self.allow_all(Access::Full, cx); }
        self.fields.text.update(cx, |f, cx| f.focus(window, cx));
        cx.notify();
    }
    /// The card over the composer, as the ones that ask for a permission.
    pub(crate) fn full_warning(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.parts.clients.warning { return None; }
        let l = Look::of(cx);
        let buttons = div().flex().items_center().gap(px(7.0)).justify_end()
            .child(small("no-full", t!("No permitir"), false, true, cx).on_click(cx.listener(|room, _, window, cx| room.warned(false, window, cx))))
            .child(small("yes-full", t!("Activar"), true, true, cx).on_click(cx.listener(|room, _, window, cx| room.warned(true, window, cx))));
        // Over the project tab it stands on a ground of its own, as with `Plate`.
        let card = asking(&l, false).bg(crate::feel::tint(l.paper, l.ink, 0.06)).border_color(l.bad.opacity(0.45))
            .child(div().flex().items_start().gap(px(7.0)).child(div().h(px(18.0)).flex().items_center().child(glyph(crate::typing::additions::symbol_of(Access::Full), 18.0, l.bad))).child(div().flex_1().min_w_0().text_size(px(13.0)).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).text_color(l.bad).child(t!("¿Activar el acceso total?"))))
            .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(l.soft).child(bruh_lang::tr(WARNING)))
            .child(buttons);
        Some(rise("full-warning", card, cx))
    }
}
