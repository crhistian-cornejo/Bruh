//! What the notch draws: its black body, he at the left end and the song at the right one. Everything follows the island's own
//! spring, so half way through a change there is nothing of its own to stop or to jump. Adapted from monoBOT's `notch/mod.rs` (MIT).
use super::{feed::Tune, island::Notch, lyric::lyric_flow, paint::*, rules::*};
use bruh_figure::CANVAS;
use gpui::{prelude::*, *};

/// How much of his canvas the round head fills, across: what is seen, and so what the margins and the gaps are taken from.
const HEAD_INK: f32 = 0.565;

/// How far the wings are out and how far the player is open, from 0 to 1, and where the island's middle lines are.
#[derive(Clone, Copy)]
pub struct Stage { pub spread: f32, pub open: f32, pub island: Frame, pub top: f32 }

impl Notch {
    fn stage(&self, island: Frame) -> Stage {
        let screen = &self.display.screen;
        let at = |shape| frame(screen, shape);
        let (gone, wings, open) = (at(Shape::Gone), at(Shape::Playing), at(Shape::Open));
        Stage {
            spread: along(gone.width, island.width.min(wings.width), wings.width).max(along(wings.height, island.height, open.height)), open: along(wings.height, island.height, open.height).max(0.0),
            island, top: camera(screen).map_or(PANEL_PAD, |c| c.height + PANEL_TOP),
        }
    }
    /// His head and, on the other side, the wave that becomes the cover: on one line and as far from their edges, at any moment of the way.
    /// His head is in the middle of its canvas and narrower than the wave, so it is placed by what is seen of it.
    fn ends(&self, s: Stage, tune: &Tune, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let side = lerp(GLYPH, END, s.open);
        let inset = lerp(INSET, PANEL_PAD, s.open);
        let bar = frame(&self.display.screen, Shape::Playing).height;
        let middle = lerp(bar.min(s.island.height) / 2.0, s.top + END / 2.0, s.open);
        // Out of the camera they come with the wing's edge.
        let shown = s.spread.clamp(0.0, 1.0);
        let head = self.head(side);
        let mut all = vec![];
        if let Some(picture) = self.face.as_ref().and_then(|f| f.read(cx).picture()) {
            all.push(img(ImageSource::Render(picture)).absolute().left(px(inset + head * (HEAD_INK - 1.0) / 2.0)).top(px(middle - head * CANVAS.1 / CANVAS.0 / 2.0)).w(px(head)).h(px(head * CANVAS.1 / CANVAS.0)).opacity(shown).into_any_element());
        }
        let right = s.island.width - inset - side;
        let (wave, art) = (wings_ink(1.0, s.open), player_ink(s.open));
        if wave > 0.0 { all.push(div().absolute().left(px(s.island.width - INSET - GLYPH)).top(px(middle - 8.0)).opacity(wave * shown).child(equalizer(self.heard, tune.playing(), tune.tones)).into_any_element()); }
        // Asked for before it is needed, so that it is there from the first opening.
        if art <= 0.0 && let Some(image) = &tune.cover { all.push(img(ImageSource::Image(image.clone())).absolute().size(px(1.0)).opacity(0.0).into_any_element()); }
        if art > 0.0 {
            all.push(div().id("notch-cover").absolute().left(px(right)).top(px(middle - side / 2.0)).opacity(art).cursor_pointer().child(cover(tune.cover.as_ref(), Source::of(&tune.song.app), side))
                .on_click(cx.listener(|notch, _, _, cx| { cx.stop_propagation(); notch.visit(cx); })).into_any_element());
        }
        all
    }
    /// Who sings beside him, and the song, or its line, beside the wave.
    fn wings(&self, s: Stage, tune: &Tune) -> Div {
        let bar = frame(&self.display.screen, Shape::Playing);
        let room = |d: Div| d.absolute().top(px((bar.height - 22.0) / 2.0)).h(px(22.0)).w(px(WING - INSET - GLYPH - 9.0 - 8.0)).flex().items_center();
        let who = if tune.song.artist.trim().is_empty() { tune.song.album.clone() } else { tune.song.artist.clone() };
        let edge = px(INSET + GLYPH + 9.0);
        div().absolute().size_full().top_0().left_0()
            .child(room(div()).left(px(INSET + self.head(GLYPH) * HEAD_INK + 9.0)).child(glide(who, 11.5, FontWeight::MEDIUM, ink(0.72), TextAlign::Left)))
            .child(room(div()).right(edge).child(lyric_flow(self, tune).unwrap_or_else(|| glide(tune.song.title.clone(), 11.5, FontWeight::SEMIBOLD, ink(0.95), TextAlign::Right).into_any_element())))
            .opacity(wings_ink(s.spread, s.open))
    }
}

impl Render for Notch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let target = self.target();
        let island = self.animate(target, window, cx);
        self.dancer(window, cx);
        let room = self.place(window, cx);
        let shape = self.shape();
        let floating = self.floating();
        let mut s = self.stage(island);
        // How far down it has come for what is asked. The player keeps out of it: what plays only folds or comes back at its sides.
        let (bar, tall) = (frame(&self.display.screen, Shape::Playing).height, frame(&self.display.screen, Shape::Asking(self.asked.height())).height);
        let asking = self.asked.worn.is_some();
        let out = if asking { along(bar, island.height, tall).max(0.0) } else { 0.0 };
        if asking { s.open = 0.0; }
        let grown = s.open.max(out);
        // Who works has shorter wings and comes down by its own measure.
        let resting = self.motion.is_none() && matches!(shape, Shape::Quiet | Shape::Gone);
        let work = self.work_ink(shape, resting, window, cx);
        let (gone, busy) = (frame(&self.display.screen, Shape::Gone).width, frame(&self.display.screen, Shape::Busy).width);
        let down = ((island.height - bar) / WORK_DROP).clamp(0.0, 1.0);
        let spread = lerp(s.spread, along(gone, island.width, busy).max(down), work);
        let grown = lerp(grown, down, work);
        // The files come over what plays, and what plays leaves for them.
        let filed = if shape == Shape::Tray { 1.0 } else { 0.0 };
        if cx.reduce_motion() || self.freeze.is_some() { self.tray.ink.jump(filed) } else { self.tray.ink.to(filed, crate::feel::smooth(0.2)) }
        if self.tray.ink.moving() { window.request_animation_frame(); }
        let filed = self.tray.ink.value().clamp(0.0, 1.0);
        self.follow_drag(cx);
        let contour = Contour::new(island, floating, self.scale, spread, grown);
        let shoulder = contour.shoulder;
        let (left, top) = (island.x - room.x - shoulder, island.y - room.y);
        if let Some(watch) = &self.watch {
            let visible = shape != Shape::Gone || self.tune.is_some();
            watch.set_area(visible.then_some((Frame { x: left + shoulder, y: top, ..island }, contour)), self.scrub.is_some() || cx.has_active_drag());
        }
        // The clock may have to start again for what this draw shows.
        self.tick(cx);
        // Over the camera at rest there is nothing to draw: the glass is black already.
        let drawn = island.height > 0.5 && !(resting && (!floating || shape == Shape::Gone));
        let eyes = floating && shape == Shape::Quiet;
        // Down to the foot of the cover: the line of the song under it needs the black.
        let (woven, housing, hangs) = (self.woven, camera(&self.display.screen).map(|c| c.width), if asking { if floating { 0.0 } else { s.top - 2.0 } } else { lerp(s.top + END + 8.0, s.top - 2.0, filed) });
        // With nothing but files its letters come as it opens: closed, they would run under the count.
        let hangs = if self.tune.is_none() && shape != Shape::Quiet && !asking && !self.tray.files.is_empty() { hangs * grown.clamp(0.0, 1.0) } else { hangs };
        // Who works weaves it with its own colours. Open, the letters stay beside the camera and go down the edge: the rows need the black.
        let cloth = self.cloth.toward(self.work.cloth, work);
        let wings = (lerp(s.spread, spread, work), lerp(s.open, down, work));
        let hangs = lerp(hangs, if floating { bar } else { s.top + 8.0 }, work);
        let body = canvas(|_, _, _| {}, move |bounds, _, window, cx| {
            super::paint::body(bounds, contour, eyes, window);
            // Anchor to the straight walls. The gradient also follows the shoulder.
            let inner = Bounds::new(bounds.origin + point(px(shoulder), px(0.0)), size(bounds.size.width - px(2.0 * shoulder), bounds.size.height));
            super::weave::paint(inner, contour, housing, wings, hangs, (woven, cloth), window, cx);
        }).absolute().top_0().left_0().size_full();
        let tune = self.tune.clone().or_else(|| self.worn.clone()).filter(|_| !resting);
        if resting && self.tune.is_none() { self.worn = None; }
        let inner = tune.filter(|_| filed < 1.0 && work < 1.0).map(|tune| {
            let mut all: Vec<AnyElement> = vec![];
            // Under a permission nothing of what plays is left once it is down.
            if asking { let left = wings_ink(1.0, out); if left > 0.0 { all.push(div().absolute().top_0().left_0().size_full().opacity(left).child(self.wings(s, &tune)).children(self.ends(s, &tune, cx)).into_any_element()); } return all; }
            if wings_ink(s.spread, s.open) > 0.0 { all.push(self.wings(s, &tune).into_any_element()); }
            if player_ink(s.open) > 0.0 { all.push(self.player(s, &tune, window, cx)); }
            all.extend(self.ends(s, &tune, cx));
            all
        });
        // Under a permission or the files it leaves as what plays does.
        let crew = (work > 0.0 && !resting).then(|| { let span = Stage { open: down, ..s }; self.working(span, window, cx).opacity(work) });
        let kept = (shape == Shape::Kept || self.tray.ink.moving() && self.tune.is_none()).then(|| self.keeping(s).opacity(1.0 - row_ink(grown * 30.0)));
        let tray = (filed > 0.0 && !asking).then(|| self.tray(s, filed * player_ink(grown), window, cx));
        let asked = (asking && !resting).then(|| self.asking(s, out, window, cx));
        div().size_full().relative().font_family(".SystemUIFont").text_color(white())
            // A click around the open player folds it, where the window hears it.
            .when(self.open || self.tray.open || self.work.open, |d| d.child(div().id("notch-room").absolute().top_0().left_0().size_full().on_click(cx.listener(|notch, _, _, cx| notch.fold(cx)))))
            .child(self.catches(div().id("notch"), cx).occlude().absolute().left(px(left)).top(px(top)).w(px(island.width + 2.0 * shoulder)).h(px(island.height))
                // Where the system's pointer is watched, GPUI's hover is stale while another app is in front.
                .when(self.watch.is_none() && !self.staged, |d| d.on_hover(cx.listener(|notch, on: &bool, _, cx| notch.hover_changed(*on, cx))))
                .when(!self.open && !matches!(shape, Shape::Gone | Shape::Asking(_) | Shape::Tray | Shape::Working(_)), |d| d.cursor_pointer().on_click(cx.listener(|notch, _, _, cx| notch.press(cx))))
                .when(self.open || self.work.open, |d| d.on_scroll(cx.listener(|notch, event: &ScrollEvent, _, cx| notch.swiped(event, cx))))
                .when(drawn, |d| d.child(body))
                .child(div().absolute().left(px(shoulder)).top_0().w(px(island.width)).h(px(island.height)).overflow_hidden().child(div().absolute().inset_0().opacity((1.0 - filed) * (1.0 - work)).children(inner.into_iter().flatten())).children(crew).children(kept).children(tray).children(asked)))
    }
}
