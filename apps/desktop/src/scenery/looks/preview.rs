//! The pinned sample shows the paper, ink and print together, without touching the saved choice.
use super::*;
use crate::look::glyph;

impl Looks {
    // Fade only the ink. Covering the left edge with opaque paper leaves a seam on glass.
    fn vignette(&mut self, source: Arc<RenderImage>, window: &mut Window) -> Arc<RenderImage> {
        if let Some((_, image)) = self.vignette.as_ref().filter(|(id, _)| *id == source.id) { return image.clone(); }
        let size = source.size(0);
        let (w, h) = (size.width.0 as u32, size.height.0 as u32);
        let mut pixels = source.as_bytes(0).expect("a print has one frame").to_vec();
        let fade = (w as usize / 4).max(1);
        for row in pixels.chunks_exact_mut(w as usize * 4) {
            for (x, a) in row.iter_mut().skip(3).step_by(4).take(fade).enumerate() {
                *a = (*a as usize * x / fade) as u8;
            }
        }
        let sheet = image::RgbaImage::from_raw(w, h, pixels).expect("same size as the print");
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(sheet)]));
        if let Some((_, old)) = self.vignette.replace((source.id, image.clone())) { let _ = window.drop_image(old); }
        image
    }

    /// The sample out of focus as the window is, as far as the switch has gone.
    fn misted(&mut self, of: Backdrop, picture: u64, dark: bool, size: (f32, f32), amount: u8, make: impl FnOnce() -> Option<(Arc<press::Mist>, (f32, f32))>, window: &mut Window) -> Option<Img> {
        let much = self.switches[5].value();
        if much <= 0.0 || size.0 <= 0.0 { return None; }
        let key = (of, picture, dark, [size.0.round() as i32, size.1.round() as i32], amount);
        if self.mist.as_ref().is_none_or(|(k, _)| *k != key) {
            let (mist, sheet) = make()?;
            if let Some((_, old)) = self.mist.replace((key, mist.spread(size, size.0 / 2.0, sheet, 0.0, 0.0, amount))) { let _ = window.drop_image(old); }
        }
        let image = self.mist.as_ref()?.1.clone();
        Some(img(ImageSource::Render(image)).absolute().size_full().rounded(px(16.0)).object_fit(ObjectFit::Fill).opacity(much))
    }
    pub(super) fn preview(&mut self, choice: Choice, dark: bool, scale: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let print = self.theme_hot.map(|h| h.0).unwrap_or_else(|| choice.land(engraving::feast::today()));
        let backdrop = match self.hovered {
            Some(b) => b,
            None if self.theme_hot.is_some() && whole(choice.backdrop) => Backdrop::Natural,
            None => choice.backdrop,
        };
        let solid = self.hovered_material.unwrap_or(choice.solid);
        let mut sample = Look::new(dark);
        super::super::tone(&mut sample, backdrop, dark, solid);
        let ink = sample.ink;
        let short = f32::from(window.viewport_size().height) < 680.0;
        let height = if short { 124.0 } else { 168.0 };
        let mut frame = div().relative().w_full().h(px(height)).rounded(px(16.0)).overflow_hidden().text_color(ink);
        if let Some(p) = backdrop.place() {
            let sight = Sight { kind: p.kind(), dark };
            let alive = !p.gradient() && choice.motion && !cx.reduce_motion() && window.is_visible() && !super::super::power::saving();
            self.tickets += 1;
            self.preview.want(sight, self.frames[0], scale, alive, self.tickets, &self.reply);
            if alive { super::super::beat::again(("previa", cx.entity_id()).into(), 24.0, window, cx); }
            // The temporary thumbnail has not had its highlights and shadows compressed.
            let rendered = self.preview.shows(sight);
            let veil = if rendered.is_some() { choice.veil() } else { choice.veil().max(0.52) };
            let tint = p.focus(dark, veil, 1.0);
            let size = (f32::from(self.frames[0].width), height);
            let mist = rendered.as_ref().and_then(|i| self.misted(backdrop, 0, dark, size, choice.blur_amount, || Some((Arc::new(press::Mist::seen(i)?), size)), window));
            // The card is available while the full frame for this hover is being drawn.
            let scene = rendered.map(|i| (i, ObjectFit::Fill)).or_else(|| {
                self.cards[dark as usize].get(&super::PLACES[sight.kind as usize]).cloned().map(|i| (i, ObjectFit::Cover))
            });
            frame = frame.bg(hsla(p.haze(dark)))
                .children(scene.map(|(i, fit)| img(ImageSource::Render(i)).absolute().size_full().rounded(px(16.0)).object_fit(fit)))
                .children(mist)
                .child(div().absolute().inset_0().rounded(px(16.0)).bg(tint))
                .children(super::super::grain::paper(backdrop, dark, choice.grain, 16.0));
        } else if let Backdrop::Picture(photo) = backdrop {
            let key = (photo, choice.picture, dark);
            let size = (f32::from(self.frames[0].width), height);
            let mist = self.misted(backdrop, choice.picture, dark, size, choice.blur_amount, || super::super::backdrop::picture_mist(key).map(|m| { let tall = size.0 / m.shape(); (m, (size.0, tall)) }), window);
            frame = frame.bg(hsla(place::plain(dark)))
                .child(img(photo.preview(dark, 848.0, height)).absolute().size_full().rounded(px(16.0)).object_fit(ObjectFit::Cover))
                .children(mist)
                .child(div().absolute().inset_0().rounded(px(16.0)).bg(super::super::backdrop::picture_veil(key, choice.dim)));
        } else {
            let [top, foot] = backdrop.wash(dark).unwrap_or(place::plain_wash(dark));
            let opacity = if solid { 1.0 } else if matches!(backdrop, Backdrop::Theme(_)) { 0.90 } else if dark { 0.80 } else { 0.74 };
            let paper = |c| faded(c, opacity);
            frame = frame.bg(linear_gradient(150.0, linear_color_stop(paper(top), 0.0), linear_color_stop(paper(foot), 1.0)))
                .children(super::super::grain::paper(backdrop, dark, choice.grain, 16.0));
            let image = self.print(print, ink, dark, scale, window);
            let width = (height * 1.55).min(f32::from(self.frames[0].width) * 0.55);
            // Keep the first texel outside the clip. Filtering at the atlas edge can pick up a neighbouring image.
            frame = frame.child(div().absolute().bottom_0().right_0().w(px((width - 2.0).max(0.0))).h(px(width / 1.55)).overflow_hidden()
                .child(img(ImageSource::Render(self.vignette(image, window))).absolute().right_0().w(px(width)).h_full().rounded_br(px(16.0)).object_fit(ObjectFit::Fill)));
        }
        let title = if self.gallery == Gallery::Prints && !whole(backdrop) { print.title() } else { backdrop.title() };
        // The note occupies the subtitle, so choosing a print never moves the cards under the pointer.
        let subtitle = match (self.gallery, whole(backdrop)) {
            (Gallery::Prints, true) => Some(t!("Al elegir un grabado, el fondo cambia a Natural")),
            (Gallery::Prints, false) => Some(backdrop.title()),
            (_, false) => Some(print.title()),
            _ => None,
        };
        let panel = if dark { 0x1E1E1E } else { 0xFFFFFF };
        let field = div().w_full().max_w(px(280.0)).h(px(36.0)).px(px(12.0)).flex().gap(px(8.0)).items_center()
            .bg(if backdrop.place().is_some() { sample.card } else { faded(panel, if whole(backdrop) { 0.94 } else { 0.64 }) })
            .rounded(px(12.0)).border_1().border_color(ink.opacity(0.08))
            .child(div().min_w_0().flex_1().truncate().text_size(px(12.0)).text_color(ink.opacity(0.78)).child(t!("Escribe a Bruh")))
            .child(glyph("mic", 16.0, ink));
        let bottom = div().w_full().flex().items_center().justify_between().gap(px(12.0))
            .child(div().min_w_0().w(relative(0.60)).child(field));
        #[cfg(target_os = "macos")]
        let bottom = bottom.child(desktop::button(cx));
        let content = div().absolute().inset_0().p(px(if short { 16.0 } else { 20.0 })).flex().flex_col().items_start()
            .child(div().flex().flex_col().gap(px(4.0))
                .when(matches!(backdrop, Backdrop::Picture(_)), |d| d.px(px(8.0)).rounded(px(8.0)).bg(faded(panel, 0.92)))
                .child(div().text_size(px(20.0)).line_height(px(24.0)).font_weight(FontWeight::MEDIUM).child(title))
                .children(subtitle.map(|s| div().text_size(px(13.0)).line_height(px(16.0)).text_color(ink.opacity(0.78)).child(s))))
            .child(div().flex_1()).child(bottom);
        frame.child(content).child(div().absolute().inset_0().rounded(px(16.0)).border_1().border_color(Look::of(cx).ink.opacity(0.08)))
            .child(measure(cx.weak_entity(), 0, self.frames[0]))
    }
}
