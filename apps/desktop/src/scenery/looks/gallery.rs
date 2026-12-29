//! The collection open in Settings is independent of the background in use.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Gallery { Places, Gradients, Themes, Prints, Picture }

impl Gallery {
    const ALL: [Self; 5] = [Self::Places, Self::Gradients, Self::Themes, Self::Prints, Self::Picture];

    fn title(self) -> &'static str {
        match self {
            Self::Places => t!("Paisajes"), Self::Gradients => t!("Gradientes"), Self::Themes => t!("Temas"),
            Self::Prints => t!("Arte ASCII"), Self::Picture => t!("Imagen"),
        }
    }
    pub(super) fn current(backdrop: Backdrop) -> Self {
        match backdrop {
            Backdrop::Palette(_) | Backdrop::Theme(_) => Self::Themes,
            Backdrop::Place(p) if p.gradient() => Self::Gradients,
            Backdrop::Picture(_) => Self::Picture, Backdrop::Natural | Backdrop::Place(_) => Self::Places,
        }
    }
    fn result(name: &str) -> Self {
        match name {
            "Temas" | "Material" | "Letras en las esquinas" => Self::Themes,
            "Gradientes" => Self::Gradients,
            "Arte ASCII" | "Mantener en el chat" | "Celebraciones" => Self::Prints,
            "Imagen propia" => Self::Picture,
            _ => Self::Places,
        }
    }
}

impl Looks {
    fn open(&mut self, gallery: Gallery) {
        self.gallery = gallery;
        self.hovered = None;
        self.hovered_material = None;
        self.theme_hot = None;
        self.scroll.set_offset(point(px(0.0), px(0.0)));
    }

    pub(in crate::scenery) fn find(&mut self, found: Option<&'static str>, cx: &mut Context<Self>) {
        if self.found == found { return; }
        self.found = found;
        if let Some(name) = found {
            self.open(Gallery::result(name));
            if matches!(name, "Material" | "Letras en las esquinas" | "Mantener en el chat" | "Celebraciones") { self.scroll.scroll_to_bottom(); }
        }
        cx.notify();
    }

    pub(super) fn tabs(&self, cx: &mut Context<Self>) -> Div {
        let l = Look::of(cx);
        // In a narrow window they come closer, so that the last one does not go alone to a second line.
        let aside = if f32::from(self.frames[0].width) < 540.0 { 8.0 } else { 12.0 };
        div().w_full().flex().items_center().flex_wrap().gap_x(px(4.0)).children(Gallery::ALL.map(|gallery| {
            let on = gallery == self.gallery;
            div().id(("gallery", gallery as usize)).focusable().tab_stop(true).aria_label(gallery.title()).aria_selected(on)
                .cursor_pointer().rounded(px(8.0)).h(px(32.0)).px(px(aside)).flex().items_center()
                .text_size(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(if on { l.ink } else { l.soft })
                .when(on, |d| d.bg(l.ink.opacity(0.09)))
                .when(!on, |d| d.hover(move |s| s.bg(l.ink.opacity(0.05)).text_color(l.ink)))
                .focus_visible(move |s| s.bg(l.ink.opacity(0.15))).child(gallery.title())
                .on_click(cx.listener(move |me, _, _, cx| { me.open(gallery); cx.notify(); }))
        }))
    }
}

fn columns(width: f32) -> usize { (((width + 12.0) / 156.0) as usize).clamp(1, 5) }

/// Leave incomplete rows aligned with the row above. The preview has the same width as this grid.
pub(super) fn grid(width: f32, cells: Vec<AnyElement>) -> Div {
    let across = columns(width);
    let mut all = div().w_full().flex().flex_col().gap(px(12.0));
    let mut cells = cells.into_iter().peekable();
    while cells.peek().is_some() {
        let mut line = div().w_full().flex().items_start().gap(px(12.0));
        for _ in 0..across { line = line.child(div().flex_1().min_w_0().children(cells.next())); }
        all = all.child(line);
    }
    all
}

/// A label and a check stay legible even on a very bright print.
pub(super) fn card(id: SharedString, title: &'static str, on: bool, face: Div, cx: &App) -> Stateful<Div> {
    let l = Look::of(cx);
    div().id(id).focusable().tab_stop(true).aria_label(title).aria_selected(on).cursor_pointer()
        .w_full().p(px(4.0)).flex().flex_col().gap(px(4.0)).rounded(px(12.0))
        .bg(l.ink.opacity(if on { 0.10 } else { 0.035 }))
        .hover(move |s| s.bg(l.ink.opacity(if on { 0.13 } else { 0.07 })))
        .focus_visible(move |s| s.bg(l.ink.opacity(0.18))).active(move |s| s.bg(l.ink.opacity(0.14)))
        .child(face)
        .child(div().h(px(24.0)).px(px(8.0)).flex().items_center().gap(px(4.0))
            .child(div().min_w_0().flex_1().truncate().text_size(px(12.0)).line_height(px(16.0)).child(title))
            .when(on, |d| d.child(crate::look::glyph("check", 16.0, l.ink))))
}

#[cfg(test)]
mod tests {
    use super::{columns, Backdrop, Choice, Gallery, Photo};
    #[test]
    fn image_gallery_keeps_the_import_while_switching_pictures() {
        let prefs = bruh_system::prefs::Prefs::memory();
        prefs.set("backdrop", "image");
        prefs.set("picture", 17);
        let mut choice = Choice::read(&prefs);
        assert_eq!(choice.backdrop, Backdrop::OWN);
        for backdrop in Photo::GALLERY.map(Backdrop::Picture).into_iter().chain([Backdrop::OWN]) {
            choice.backdrop = backdrop;
            choice.write(&prefs);
            let saved = Choice::read(&prefs);
            assert_eq!((saved.backdrop, saved.picture, Gallery::current(saved.backdrop)), (backdrop, 17, Gallery::Picture));
        }
    }
    #[test]
    fn cards_keep_their_width_and_search_opens_the_right_collection() {
        assert_eq!([0.0, 300.0, 360.0, 520.0, 660.0, 848.0].map(columns), [1, 2, 2, 3, 4, 5]);
        assert_eq!(Gallery::result("Arte ASCII"), Gallery::Prints);
        assert_eq!(Gallery::result("Celebraciones"), Gallery::Prints);
        assert_eq!(Gallery::result("Imagen propia"), Gallery::Picture);
        assert_eq!(Gallery::result("Temas"), Gallery::Themes);
        assert_eq!(Gallery::result("Gradientes"), Gallery::Gradients);
        assert_eq!(Gallery::result("Material"), Gallery::Themes);
    }
}
