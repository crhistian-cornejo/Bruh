//! How much is done without asking (`Trust.Access`, «Planificar antes») and the explanation full access gets the first time.
use crate::look::{Look, rise};
use crate::room::Room;
use bruh_core::model::Access;
use bruh_ui::components::{Cut, Key, Question, key};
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
        let card = Question::new(crate::typing::additions::symbol_of(Access::Full), t!("¿Activar el acceso total?")).ink(l.bad).says(bruh_lang::tr(WARNING))
            .key(key("no-full", t!("No permitir"), Key::Keep, Cut::FULL, cx).on_click(cx.listener(|room, _, window, cx| room.warned(false, window, cx))))
            .key(key("yes-full", t!("Activar"), Key::Loses, Cut::FULL, cx).on_click(cx.listener(|room, _, window, cx| room.warned(true, window, cx))));
        let card = div().w_full().child(card);
        Some(rise("full-warning", card, cx))
    }
}
