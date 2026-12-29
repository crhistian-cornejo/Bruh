//! What Bruh remembers of the user and the ways it learned, to read and to erase (`MemorySettings.swift`).
use crate::speech::tip::Named as _;
use super::{kit, *};

impl Room {
    /// Keeps the fact written by hand. What it cannot keep stays in the field, with why.
    pub(crate) fn remember(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.fields.fact.read(cx).value().trim().to_owned();
        if text.is_empty() { return; }
        match self.body.hands.memory().keep(&text) {
            Ok(_) => self.fields.fact.update(cx, |f, cx| f.set_value("", window, cx)),
            Err(why) => self.notice = Some(why.into()),
        }
        cx.notify();
    }
    pub(super) fn memory(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let facts = self.body.hands.memory().all();
        let routes = self.body.hands.routes().all().len();
        let lit = self.lit("Lo que recuerda de ti");
        let wipe = (!facts.is_empty()).then(|| kit::button("forget-all", t!("Olvidar todo"), true, cx).on_click(cx.listener(|room, _, _, cx| { room.body.hands.memory().clear(); cx.notify(); })).into_any_element());
        let mut rows: Vec<AnyElement> = facts.into_iter().rev().enumerate().map(|(n, fact)| {
            let id = fact.id;
            let trash = kit::remove(SharedString::from(format!("forget{id}")), "trash", cx).says(t!("Olvidar"), "").on_click(cx.listener(move |room, _, _, cx| { room.body.hands.memory().drop_one(id); cx.notify(); }))
                .into_any_element();
            kit::row(fact.text, "", None, Some(trash), lit && n == 0, cx)
        }).collect();
        if rows.is_empty() { rows.push(kit::empty("brain", t!("Todavía nada"), t!("Bruh guarda solo lo que le cuentas de ti. También puedes decirle «recuerda que…»."), cx)); }
        let empty = self.fields.fact.read(cx).value().trim().is_empty();
        let save = kit::button("remember", t!("Guardar"), false, cx).when(empty, |b| b.opacity(0.45)).when(!empty, |b| b.on_click(cx.listener(|room, _, window, cx| room.remember(window, cx))));
        rows.insert(0, div().w_full().min_h(px(52.0)).flex().items_center().gap(px(8.0)).px(px(16.0)).child(div().flex_1().min_w_0().child(kit::field(&self.fields.fact, 100.0, cx).w_full())).child(save).into_any_element());
        let learned = match routes { 0 => t!("Aún no hay.").to_owned(), 1 => t!("Hay 1.").to_owned(), n => tf!("Hay {n}.", n = n) };
        let forget = kit::button("forget-routes", t!("Olvidar"), false, cx).when(routes == 0, |b| b.opacity(0.45))
            .when(routes > 0, |b| b.on_click(cx.listener(|room, _, _, cx| { room.body.hands.routes().clear(); cx.notify(); }))).into_any_element();
        vec![
            kit::group(t!("Lo que recuerda de ti"), wipe, rows, t!("Se guarda sin cifrar en tu equipo y va al modelo de cada conversación, y a Phonic al empezar una charla."), cx).into_any_element(),
            kit::group("", None, vec![kit::row(t!("Caminos aprendidos"), tf!("Los pasos que ya funcionaron en cada app. {learned}", learned = learned), None, Some(forget), self.lit("Caminos aprendidos"), cx)], "", cx).into_any_element(),
        ]
    }
}
