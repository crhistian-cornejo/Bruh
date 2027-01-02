//! The film on top, what can be done with it and the line of the music.
use super::*;
use crate::{canvas::view::{Paint, paint}, look::{Look, glyph}, speech::tip::Named as _};
use gpui::prelude::*;

/// A round button of one icon.
fn button(id: &'static str, symbol: &'static str, tip: &'static str, keys: &'static str, on: bool, p: Paint, cx: &mut Context<Room>, run: impl Fn(&mut Room, &mut Context<Room>) + 'static) -> crate::feel::Stir {
    let ink = p.primary;
    crate::feel::stir(id, div().id(id).size(px(30.0)).flex_none().flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).cursor_pointer().when(on, |d| d.bg(ink.opacity(0.10)))
        .hover(move |s| s.bg(ink.opacity(0.12))).active(move |s| s.bg(ink.opacity(0.20))).child(glyph(symbol, 16.0, ink))
        .says(tip, keys).on_click(cx.listener(move |room, _, _, cx| run(room, cx))))
}

/// The picture of the film, as big as fits.
fn screen(room: &Room, ratio: f32, cx: &mut Context<Room>) -> Div {
    let state = &room.parts.canvas.ui.film;
    let shown = state.reel.as_ref().and_then(|r| r.shown.clone());
    let trouble = state.trouble.clone();
    let painted = canvas(|_, _, _| {}, move |b, _, window, _| {
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let (vw, vh) = if w / h.max(1.0) > ratio { (h * ratio, h) } else { (w, w / ratio) };
        let at = Bounds::new(b.origin + point(px((w - vw) / 2.0), px((h - vh) / 2.0)), size(px(vw), px(vh)));
        window.paint_quad(fill(at, black()).corner_radii(px(10.0)));
        if let Some(shown) = &shown { let _ = window.paint_image(at, at, Corners::all(px(10.0)), shown.clone(), 0, false); }
    }).size_full();
    div().flex_1().min_h_0().px(px(24.0)).pt(px(6.0)).pb(px(12.0))
        .child(div().id("film-screen").relative().size_full().cursor_pointer().child(painted).on_click(cx.listener(|room, _, _, cx| toggle(room, cx)))
            .when(!trouble.is_empty(), |d| d.child(div().absolute().inset_0().flex().items_center().justify_center()
                .child(div().p(px(10.0)).rounded(px(10.0)).bg(black().opacity(0.6)).text_color(white()).text_size(px(12.0)).child(trouble)))))
}

fn controls(room: &Room, shots: &[(Shot, PathBuf, bool)], spans: &[Span], wide: f32, cx: &mut Context<Room>) -> Div {
    let p = paint(cx);
    let soft = Look::of(cx).soft;
    let state = &room.parts.canvas.ui.film;
    let (playing, time, length) = (state.playing(), state.time(), state.cut.as_ref().map_or(0.0, |c| c.length));
    let picked = state.picked.as_ref().and_then(|id| shots.iter().position(|s| &s.0.id == id));
    // While it exports in a narrow panel the progress takes the place of the clock.
    let clock = if wide < 440.0 && state.exporting().is_some() { String::new() } else if wide < 380.0 { math::clock(time) } else { format!("{} / {}", math::clock(time), math::clock(length)) };
    let mut row = div().flex_none().h(px(40.0)).px(px(if wide < 380.0 { 10.0 } else { 16.0 })).flex().items_center().gap(px(2.0))
        .child(button("film-play", if playing { "pause" } else { "play" }, if playing { t!("Pausa") } else { t!("Reproducir") }, t!("espacio"), false, p, cx, toggle))
        .child(div().pl(px(4.0)).min_w_0().overflow_hidden().whitespace_nowrap().text_size(px(11.5)).font_weight(FontWeight::MEDIUM).font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)]))).text_color(soft).child(clock))
        .child(div().flex_1().min_w(px(8.0)));
    let can = math::here(spans, time).is_some();
    row = row.child(div().when(!can, |d| d.opacity(0.35)).child(button("film-split", "scissors", t!("Partir el clip aquí"), "S", false, p, cx, split)));
    if let Some(i) = picked {
        let (shot, _, still) = &shots[i];
        let id = shot.id.clone();
        if FADES && i > 0 {
            let (of, on) = (id.clone(), shot.fade.is_some());
            row = row.child(button("film-fade", if on { "square.2.layers.3d.fill" } else { "layers" }, if on { t!("Quitar el fundido") } else { t!("Entrar con un fundido") }, "", on, p, cx, move |room, cx| fade(room, &of, cx)));
        }
        if !*still {
            let (of, on) = (id.clone(), shot.mute);
            row = row.child(button("film-mute", if on { "volume-x" } else { "volume-2" }, if on { t!("Devolverle el sonido") } else { t!("Quitarle el sonido") }, "", on, p, cx, move |room, cx| mute(room, &of, cx)));
        }
        row = row.child(button("film-trash", "trash", t!("Quitar del montaje"), "⌫", false, p, cx, move |room, cx| remove(room, &id, cx)));
    }
    if let Some(done) = state.exporting() {
        let bar = if wide < 440.0 { 44.0 } else { 90.0 };
        return row.child(div().pl(px(8.0)).flex().flex_none().items_center().gap(px(8.0))
            .child(div().w(px(bar)).h(px(4.0)).rounded_full().bg(p.primary.opacity(0.12)).child(div().h_full().w(px(bar * done as f32)).rounded_full().bg(p.accent)))
            .child(div().text_size(px(11.5)).text_color(soft).child(format!("{} %", (done * 100.0) as u32)))
            .child(div().id("film-cancel").cursor_pointer().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(p.accent).child(t!("Cancelar")).on_click(cx.listener(|room, _, _, cx| cancel(room, cx)))));
    }
    let ready = state.cut.is_some();
    row.child(div().id("film-export").ml(px(8.0)).flex_none().h(px(28.0)).px(px(12.0)).flex().items_center().rounded(crate::look::corner::BUTTON).bg(p.accent).text_color(white()).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap()
        .map(|d| if ready { d.cursor_pointer().active(|s| s.opacity(0.8)) } else { d.opacity(0.4) })
        .child(if wide < 440.0 { t!("Exportar") } else { t!("Exportar vídeo…") })
        .says(t!("Guardarlo como MP4"), "").on_click(cx.listener(|room, _, _, cx| save(room, cx))))
}

fn foot(film: &Piece, waiting: usize, cx: &mut Context<Room>) -> Div {
    let p = paint(cx);
    let soft = Look::of(cx).soft;
    let mut row = div().flex_none().h(px(38.0)).px(px(16.0)).flex().items_center().gap(px(8.0)).text_size(px(11.5)).text_color(soft).whitespace_nowrap();
    let ink = p.primary;
    if let Some(song) = &film.song {
        let loud = film.loud.unwrap_or(0.6) as f32;
        let me = cx.entity().downgrade();
        let measure = canvas(move |b, _, cx| { let _ = me.update(cx, |room, _| room.parts.canvas.ui.film.volume = b); }, |_, _, _, _| {}).absolute().inset_0();
        row = row.child(glyph("music", 14.0, ink)).child(div().min_w_0().truncate().child(song.clone()))
            .child(div().id("film-loud").relative().flex_none().w(px(90.0)).h(px(20.0)).flex().items_center().cursor_pointer().child(measure)
                .child(div().w_full().h(px(3.0)).rounded_full().bg(ink.opacity(0.14)).child(div().h_full().w(px(90.0 * loud)).rounded_full().bg(p.accent)))
                .child(div().absolute().left(px(82.0 * loud)).top(px(6.0)).size(px(8.0)).rounded_full().bg(ink))
                .says(t!("Volumen de la música"), "")
                .on_mouse_down(MouseButton::Left, cx.listener(|room, e: &MouseDownEvent, _, cx| { room.parts.canvas.ui.film.drag = Some(Drag::Loud); dragged(room, e.position, 1.0, cx); cx.notify(); })))
            .child(crate::feel::stir("film-nosong", div().id("film-nosong").flex_none().size(px(20.0)).flex().items_center().justify_center().rounded(crate::look::corner::SMALL).cursor_pointer().hover(move |s| s.bg(ink.opacity(0.12))).child(glyph("x", 12.0, soft).bold(true))
                .says(t!("Quitar la música"), "").on_click(cx.listener(|room, _, _, cx| drop_song(room, cx)))));
    } else {
        row = row.child(crate::feel::stir("film-song", div().id("film-song").flex_none().h(px(26.0)).px(px(9.0)).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON).cursor_pointer().hover(move |s| s.bg(ink.opacity(0.12)))
            .child(glyph("music", 14.0, soft)).child(t!("Añadir música"))
            .says(if cfg!(target_os = "macos") { t!("Una canción de tu Mac, debajo de todo") } else { t!("Una canción de tu PC, debajo de todo") }, "")
            .on_click(cx.listener(|room, _, _, cx| choose_song(room, cx)))));
    }
    row = row.child(div().flex_1());
    if waiting > 0 { row = row.child(div().min_w_0().truncate().child(if waiting == 1 { t!("Falta crear 1 clip").into() } else { tf!("Falta crear {n} clips", n = waiting) })); }
    else if !FADES { row = row.child(div().min_w_0().truncate().child(t!("En Windows, sin fundidos"))); }
    row
}

pub fn draw(room: &mut Room, film: &Piece, cx: &mut Context<Room>) -> AnyElement {
    let shots = shots(room, film);
    let waiting = film.shots.len() - shots.len();
    let soft = Look::of(cx).soft;
    let mut all = div().size_full().flex().flex_col().on_mouse_down(MouseButton::Left, cx.listener(|room, _, window, cx| { if let Some(f) = &room.parts.canvas.ui.focus { window.focus(f, cx); } }));
    if shots.is_empty() {
        return all.items_center().justify_center().px(px(24.0)).gap(px(6.0)).text_center()
            .child(div().pb(px(4.0)).child(glyph("clapperboard", 30.0, soft)))
            .child(div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).child(if waiting > 0 { t!("Sus vídeos aún no están creados") } else { t!("Conecta aquí tus vídeos") }))
            .child(div().max_w(px(440.0)).text_size(px(12.0)).text_color(soft).child(if waiting > 0 { t!("Créalos en el lienzo y aparecerán en orden") } else { t!("En el lienzo, arrastra desde el borde de un vídeo o de una imagen hasta el montaje") }))
            .into_any_element();
    }
    let spans = spans(room, &shots);
    let wide = f32::from(room.parts.canvas.ui.bounds.size.width);
    let each = math::each(f64::from(wide), math::length(&spans));
    all = all.child(screen(room, (film.w / film.h.max(1.0)) as f32, cx)).child(controls(room, &shots, &spans, wide, cx))
        .child(line::draw(room, &shots, &spans, each, cx)).child(foot(film, waiting, cx));
    if room.parts.canvas.ui.film.drag.is_some() {
        // Held, the hand is followed wherever it goes.
        let me = cx.entity().downgrade();
        all = all.child(canvas(|_, _, _| {}, move |_, _, window, _| {
            let held = me.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = held.update(cx, |room, cx| dragged(room, e.position, each, cx)); });
            let done = me.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = done.update(cx, |room, cx| dropped(room, each, cx)); });
        }).absolute().size_0());
    }
    all.into_any_element()
}
