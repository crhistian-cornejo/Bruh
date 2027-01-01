//! Around the cells: what the chosen one has, over them; where what is proposed for it comes from; and, at the end, how many are
//! proposed and what to do with them.
use super::{*, edit::Spot};
use bruh_ui::components::Tone;
use gpui_component::input::InputState;

/// A link inside what a model says of its source: its words and its address.
fn linked(source: &str) -> Option<(String, String)> {
    let (_, rest) = source.split_once('[')?;
    let (words, rest) = rest.split_once("](")?;
    // The address of a file may have brackets of its own: it ends at the last one.
    let url = rest.rsplit_once(')').map_or(rest, |r| r.0);
    (!url.is_empty()).then(|| (words.to_owned(), url.to_owned()))
}
fn small(key: &'static str, words: &'static str, main: bool, off: bool) -> Button {
    Button::new(key, words).frame(Frame { tall: 26.0, pad: 9.0, words: 12.0, ..Frame::REGULAR }).tone(if main { Tone::Main } else { Tone::Soft }).dim(off)
}
impl BookView {
    /// The name of the cell and what it has inside, that can be changed.
    pub(super) fn line(&self, name: String, said: String, copy: String, field: &Entity<InputState>, cx: &mut Context<Self>) -> Div {
        let (l, done, one) = (Look::of(cx), self.copied, self.one().is_some());
        let empty = name.is_empty();
        div().flex_none().min_h(px(34.0)).pl(px(12.0)).pr(px(6.0)).py(px(3.0)).flex().items_center().gap(px(9.0)).border_t_1().border_color(l.ink.opacity(0.08)).text_size(px(12.0)).font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
            .child(div().flex_none().min_w(px(34.0)).font_weight(FontWeight::SEMIBOLD).child(name))
            .map(|d| if one && self.edits.writable {
                d.child(div().flex_1().min_w_0().child(TextField::new(field, cx).words(12.0).px_0().h(px(26.0)).bg(transparent_black()).label(t!("Contenido de la celda")).on_escape(cx.listener(|v, _, window, cx| { cx.stop_propagation(); v.leave(window, cx) }))))
            } else { d.child(div().flex_1().min_w_0().text_color(l.soft).line_clamp(3).child(if empty { t!("Elige una celda para ver lo que tiene").to_owned() } else { said })) })
            .when(!empty, |d| d.child(action("cell-copy", if done { "check" } else { "copy" }, if done { t!("Copiado") } else { t!("Copiar") }, false, cx).size(px(26.0)).on_click(cx.listener(move |v, _, _, cx| {
                crate::shortcuts::copy(copy.clone(), cx);
                v.copied = true;
                cx.notify();
                cx.spawn(async move |this, cx| { cx.background_executor().timer(std::time::Duration::from_millis(1600)).await; let _ = this.update(cx, |v, cx| { v.copied = false; cx.notify(); }); }).detach();
            }))))
    }
    /// What there is to say of the chosen cell: why it could not be, where it comes from, or what is missing.
    pub(super) fn note(&self, cx: &mut Context<Self>) -> Option<Div> {
        let l = Look::of(cx);
        let strip = |ground: Hsla| div().flex_none().min_h(px(38.0)).pl(px(12.0)).pr(px(8.0)).py(px(5.0)).flex().items_center().gap(px(8.0)).bg(ground).border_t_1().border_color(l.ink.opacity(0.06)).text_size(px(12.0)).line_height(px(16.0));
        if let Some(why) = &self.edits.why {
            return Some(strip(l.wait.opacity(0.14)).child(glyph("circle-alert", 14.0, l.wait)).child(div().flex_1().min_w_0().child(why.clone()))
                .child(action("why-off", "x", t!("Cerrar"), false, cx).size(px(26.0)).on_click(cx.listener(|v, _, _, cx| { v.edits.why = None; cx.notify(); }))));
        }
        let one: Spot = self.one()?;
        if let Some(p) = self.proposed(one) {
            let from: AnyElement = match linked(&p.source) {
                Some((words, url)) => crate::feel::stir("cell-source", div().id("cell-source").min_w_0().truncate().cursor_pointer().underline().child(words).on_click(move |_, window, cx| match super::find::place(&url) {
                    Some((path, target)) => { if !super::super::beside_at(&path, target, window, cx) { crate::cards::files::open(&path, cx); } }
                    None if url.starts_with("https://") || url.starts_with("http://") => crate::pulls::links::follow(&url, window, cx),
                    None => {}
                })).into_any_element(),
                None => div().min_w_0().line_clamp(2).child(if p.mine { t!("Lo escribiste tú. Aún no está en el archivo").to_owned() } else if p.source.is_empty() { t!("No dice de dónde sale").to_owned() } else { p.source.clone() }).into_any_element(),
            };
            let many = self.edits.plan.cells.len() > 1;
            return Some(strip(l.good.opacity(0.13)).child(div().flex_1().min_w_0().flex().child(from))
                .child(small("cell-off", t!("Descartar"), false, self.edits.busy).on_click(cx.listener(move |v, _, _, cx| v.discard(Some(one), cx))))
                // Alone, the button of below says the same.
                .when(many, |d| d.child(small("cell-on", t!("Aplicar"), true, self.edits.busy).on_click(cx.listener(move |v, _, _, cx| v.apply(Some(one), cx))))));
        }
        if let Some(m) = self.missing(one) {
            return Some(strip(l.wait.opacity(0.14)).child(glyph("circle-alert", 14.0, l.wait)).child(div().flex_1().min_w_0().child(if m.why.is_empty() { t!("Falta este dato").to_owned() } else { m.why.clone() }))
                .child(small("cell-seen", t!("Quitar aviso"), false, self.edits.busy).on_click(cx.listener(move |v, _, _, cx| v.discard(Some(one), cx)))));
        }
        self.edits.unknown.contains(&one).then(|| strip(l.ink.opacity(0.05)).child(div().flex_1().min_w_0().text_color(l.soft).child(t!("Esta fórmula se calculará al abrir el libro en Excel"))))
    }
    /// How many there are, and to put them all in the file or none.
    pub(super) fn verdict(&self, cx: &mut Context<Self>) -> Option<Div> {
        let l = Look::of(cx);
        let e = &self.edits;
        let row = || div().flex_none().min_h(px(44.0)).pl(px(12.0)).pr(px(8.0)).py(px(6.0)).flex().flex_wrap().items_center().justify_end().gap(px(6.0)).border_t_1().border_color(l.ink.opacity(0.08)).text_size(px(12.0)).line_height(px(16.0));
        let (n, lost) = (e.plan.cells.len(), e.plan.missing.len());
        if n + lost > 0 {
            let words = [(n > 0).then(|| if n == 1 { t!("1 propuesta").to_owned() } else { tf!("{} propuestas", n) }), (lost > 0).then(|| if lost == 1 { t!("1 sin dato").to_owned() } else { tf!("{} sin dato", lost) })].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            let count = crate::feel::stir("cells-next", div().id("cells-next").min_w_0().h(px(28.0)).flex().items_center().gap(px(5.0)).cursor_pointer().child(div().min_w_0().truncate().child(words)).child(glyph("chevron-right", 11.0, l.soft)).on_click(cx.listener(|v, _, _, cx| v.next(cx))));
            return Some(row().child(div().flex_auto().flex().child(crate::speech::tip::tip("tip cells-next", t!("Ir a la siguiente")).child(count)))
                .when(e.busy, |d| d.child(Spinner::new(l.soft)))
                .child(div().flex().flex_none().gap(px(6.0)).child(small("cells-off", t!("Descartar"), false, e.busy).on_click(cx.listener(|v, _, _, cx| v.discard(None, cx))))
                    .when(n > 0, |d| d.child(small("cells-on", if n == 1 { t!("Aplicar") } else { t!("Aplicar todo") }, true, e.busy).on_click(cx.listener(|v, _, _, cx| v.apply(None, cx)))))));
        }
        e.done.map(|_| row().child(glyph("check", 14.0, l.good)).child(div().flex_1().min_w(px(120.0)).child(t!("Guardado. Se conserva la versión anterior")))
            .child(small("cells-undo", t!("Deshacer"), false, e.busy).on_click(cx.listener(|v, _, _, cx| v.undo(cx)))))
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn the_source_of_a_cell_is_its_link() {
        let at = |s: &str| super::linked(s);
        assert_eq!(at("[Pedidos, fila 743](file:///x/Pedidos%20(1).csv#find=743)"), Some(("Pedidos, fila 743".into(), "file:///x/Pedidos%20(1).csv#find=743".into())));
        assert_eq!((at("lo dijo Ana"), at("[a]()"), at("")), (None, None, None));
    }
}
