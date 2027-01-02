//! The timeline: the ruler, the clips one after another and the line of where it plays.
use super::*;
use crate::{canvas::view::{Paint, paint}, look::{Look, glyph}};
use gpui::prelude::*;

fn ruler(length: f64, each: f64, soft: Hsla, cx: &mut Context<Room>) -> impl IntoElement {
    let step = math::step(each);
    let mut all = div().id("film-ruler").absolute().left_0().top(px(6.0)).w(px((length * each) as f32)).h(px(20.0)).cursor_pointer().text_size(px(10.0)).text_color(soft).whitespace_nowrap();
    let mut at = 0.0;
    while at <= length {
        let x = (at * each) as f32;
        all = all.child(div().absolute().top(px(1.0)).map(|d| if at == 0.0 { d.left_0() } else { d.left(px(x - 24.0)).w(px(48.0)).flex().justify_center() }).child(math::brief(at)));
        at += step;
    }
    all.on_mouse_down(MouseButton::Left, cx.listener(move |room, e: &MouseDownEvent, _, cx| {
        room.parts.canvas.ui.film.drag = Some(Drag::Scrub);
        dragged(room, e.position, each, cx);
        cx.notify();
    }))
}

/// The corner a clip comes in through while the one before goes out.
fn wedge(wide: f32) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        let mut path = PathBuilder::fill();
        path.move_to(b.origin);
        path.line_to(b.origin + point(px(wide), px(0.0)));
        path.line_to(b.origin + point(px(0.0), b.size.height));
        path.close();
        if let Ok(path) = path.build() { window.paint_path(path, white().opacity(0.55)); }
    }).absolute().left_0().top_0().w(px(wide)).h_full()
}

fn clip(room: &Room, shot: &Shot, path: &PathBuf, still: bool, span: &Span, each: f64, p: Paint, cx: &mut Context<Room>) -> impl IntoElement {
    let state = &room.parts.canvas.ui.film;
    let on = state.picked.as_deref() == Some(&shot.id);
    let by = match &state.drag { Some(Drag::Move { id, by, moved: true, .. }) if *id == shot.id => Some(*by), _ => None };
    let wide = ((span.length * each) as f32 - 2.0).max(18.0);
    let name = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(&shot.piece)).map_or_else(String::new, |c| c.name.clone());
    let pictures = strip(room, &shot.id);
    let many = pictures.len();
    let mut film = div().absolute().inset_0().flex().rounded(px(9.0)).overflow_hidden().bg(p.primary.opacity(0.08));
    for (i, one) in pictures.into_iter().enumerate() {
        let corners = |d: Img| d.when(i == 0, |d| d.rounded_tl(px(9.0)).rounded_bl(px(9.0))).when(i + 1 == many, |d| d.rounded_tr(px(9.0)).rounded_br(px(9.0)));
        film = film.child(div().flex_1().min_w_0().h_full().overflow_hidden().child(corners(img(one).size_full().object_fit(ObjectFit::Cover))));
    }
    let start = (span.start * each) as f32 + by.unwrap_or(0.0);
    let id = shot.id.clone();
    let mut all = div().id(SharedString::from(format!("film-clip-{}", shot.id))).absolute().left(px(start)).top(px(32.0)).w(px(wide)).h(px(72.0)).cursor_pointer()
        .when(by.is_some(), |d| d.opacity(0.85)).child(film);
    if span.fade > 0.0 { all = all.child(wedge((span.fade * each) as f32)); }
    if wide > 64.0 {
        let mut label = div().max_w_full().flex().items_center().gap(px(4.0)).px(px(6.0)).py(px(2.0)).rounded(crate::look::corner::SMALL).bg(black().opacity(0.5)).text_color(white()).text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap();
        if shot.mute { label = label.child(glyph("volume-x", 12.0, white()).flex_none()); }
        label = label.child(div().min_w_0().truncate().child(name)).child(div().flex_none().opacity(0.8).child(math::brief(span.length)));
        all = all.child(div().absolute().left(px(5.0 + (span.fade * each) as f32)).right(px(5.0)).bottom(px(5.0)).flex().overflow_hidden().child(label));
    }
    all = all.child(div().absolute().inset_0().rounded(px(9.0)).border(px(if on { 2.0 } else { 1.0 })).border_color(if on { p.accent } else { p.primary.opacity(0.14) }));
    all = all.on_mouse_down(MouseButton::Left, cx.listener(move |room, e: &MouseDownEvent, _, cx| {
        let film = &mut room.parts.canvas.ui.film;
        film.picked = Some(id.clone());
        film.drag = Some(Drag::Move { id: id.clone(), x: f32::from(e.position.x), by: 0.0, moved: false });
        cx.notify();
    }));
    if on {
        for first in [true, false] {
            // A picture has no beginning to cut.
            if first && still { continue; }
            let (id, shot, path) = (shot.id.clone(), shot.clone(), path.clone());
            all = all.child(div().id(if first { "film-trim-in" } else { "film-trim-out" }).absolute().top_0().h_full().w(px(11.0)).map(|d| if first { d.left_0() } else { d.right_0() })
                .rounded(px(3.0)).bg(p.accent).cursor(CursorStyle::ResizeLeftRight).flex().items_center().justify_center().child(div().w(px(2.0)).h(px(20.0)).rounded_full().bg(white().opacity(0.9)))
                .on_mouse_down(MouseButton::Left, cx.listener(move |room, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let old = range(room, &shot, &path, still);
                    room.parts.canvas.ui.film.drag = Some(Drag::Trim { id: id.clone(), first, x: f32::from(e.position.x), old, now: old });
                    cx.notify();
                })));
        }
    }
    all
}

pub fn draw(room: &Room, shots: &[(Shot, PathBuf, bool)], spans: &[Span], each: f64, cx: &mut Context<Room>) -> impl IntoElement + use<> {
    let p = paint(cx);
    let soft = Look::of(cx).soft;
    let length = math::length(spans).max(1.0);
    let total = (length * each) as f32;
    let me = cx.entity().downgrade();
    // Where its zero is, however far it has been slid.
    let zero = canvas(move |b, _, cx| { let x = f32::from(b.origin.x); let _ = me.update(cx, |room, _| room.parts.canvas.ui.film.zero = x); }, |_, _, _, _| {}).absolute().top_0().left_0().size_full();
    let mut content = div().relative().flex_none().w(px(total)).h(px(124.0)).child(zero).child(ruler(length, each, soft, cx));
    // The chosen one over its neighbours, and the one being carried over all.
    let film = &room.parts.canvas.ui.film;
    let carried = match &film.drag { Some(Drag::Move { id, moved: true, .. }) => Some(id.clone()), _ => None };
    let rank = |id: &str| if carried.as_deref() == Some(id) { 2 } else if film.picked.as_deref() == Some(id) { 1 } else { 0 };
    let mut order: Vec<usize> = (0..shots.len()).collect();
    order.sort_by_key(|i| rank(&shots[*i].0.id));
    for i in order {
        let (shot, path, still) = &shots[i];
        content = content.child(clip(room, shot, path, *still, &spans[i], each, p, cx));
    }
    let at = (room.parts.canvas.ui.film.time() * each) as f32;
    content = content.child(div().absolute().left(px(at - 5.0)).top(px(20.0)).w(px(10.0)).flex().flex_col().items_center()
        .child(div().size(px(10.0)).rounded_full().bg(p.accent)).child(div().w(px(1.6)).h(px(88.0)).bg(p.accent)));
    div().flex_none().w_full().h(px(126.0)).bg(p.primary.opacity(0.035))
        .child(div().id("film-line").size_full().overflow_x_scroll().track_scroll(&room.parts.canvas.ui.film.line)
            .child(div().flex().flex_none().w(px(total + 32.0)).px(px(16.0)).child(content)))
}
